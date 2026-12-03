//! Which kinds of input device are plugged in, from the udev database.
//!
//! Settings draws a touchpad's rows only on a machine that has a touchpad,
//! so it has to be able to ask. `hyprctl devices -j` cannot say: a touchpad
//! is listed among the `mice` with no type field, and only its *name* says
//! "touchpad" — and deciding by a name is a guess (a pad called "Synaptics
//! TM3145" is one, a mouse called "Touchpad Pro" is not).
//!
//! udev types them. When a device appears, systemd's `input_id` builtin
//! reads the kernel's capability bits and writes `ID_INPUT_*` properties,
//! and `udevd` keeps every device's properties in `/run/udev/data`, one
//! file per device, named `c<major>:<minor>` for a character device — and
//! `13` is the major of the input subsystem. libudev (and so libinput and
//! every desktop that asks "is this a touchpad") reads this same database,
//! so this crate agrees with them by construction. It needs no compositor
//! and no subprocess, and reading it changes nothing.
//!
//! The keys read are the ones `input_id` sets, listed in the header of
//! `/usr/lib/udev/hwdb.d/60-input-id.hwdb` ("Allowed properties are:
//! `ID_INPUT_ACCELEROMETER`, `ID_INPUT_MOUSE`, `ID_INPUT_POINTINGSTICK`,
//! `ID_INPUT_TOUCHSCREEN`, `ID_INPUT_TOUCHPAD`, `ID_INPUT_TABLET`,
//! `ID_INPUT_TABLET_PAD`, ..., `ID_INPUT_KEYBOARD`"); `70-touchpad.rules`
//! also names `ID_INPUT_TOUCHPAD`. The same header
//! says `ID_INPUT_TABLET` "MUST be set when setting `ID_INPUT_TABLET_PAD`":
//! a tablet's button pad is also flagged a tablet, so it is not counted as
//! one here.
//!
//! "Could not read the database" and "there is no touchpad" are different
//! answers: [`plugged`] returns an error for the first, and a caller must
//! not draw the second from it.

use std::io::Read;
use std::path::Path;

/// `/run/udev/data`: what libudev itself reads.
pub const UDEV_DATA: &str = "/run/udev/data";

/// The input subsystem's character-device major: its records are `c13:*`.
const INPUT_PREFIX: &str = "c13:";

/// A record is a few dozen short lines. A file larger than this is not one
/// udev wrote, and reading all of it would be allocating on a stranger's say.
const MAX_RECORD: u64 = 64 * 1024;

/// Every `ID_INPUT_*` key [`read_record`] matches on. Only the tests read
/// it, to hold the parser and this list to each other; it is private
/// because a fixed-length array in public API would make adding a key a
/// breaking change.
#[cfg(test)]
const KEYS_READ: [&str; 6] = [
    "ID_INPUT_KEYBOARD",
    "ID_INPUT_MOUSE",
    "ID_INPUT_TOUCHPAD",
    "ID_INPUT_TOUCHSCREEN",
    "ID_INPUT_TABLET",
    "ID_INPUT_TABLET_PAD",
];

/// Which kinds of input device are plugged in, from the udev database.
///
/// Build it with `Default` and, where a test needs one, struct-update
/// (`Plugged { touchpad: true, ..Plugged::default() }`) or [`read_record`].
/// A field may be added later; code that does that keeps compiling. It is
/// deliberately not `#[non_exhaustive]`, which would forbid that
/// struct-update form outside this crate.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Plugged {
    pub keyboard: bool,
    /// A pointer udev types a mouse (`ID_INPUT_MOUSE`). That includes the
    /// separate mouse interface many built-in touchpads expose beside the
    /// touchpad itself, so it is true on most laptops with no external
    /// mouse: it does **not** mean one is plugged in.
    pub mouse: bool,
    pub touchpad: bool,
    pub touchscreen: bool,
    /// A drawing tablet (`ID_INPUT_TABLET`, without `_PAD`).
    pub tablet: bool,
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum DevicesError {
    /// The database directory could not be read: unknown, never "none".
    #[error("couldn't read the udev database: {0}")]
    Unreadable(#[source] std::io::Error),
}

/// Reads every `c13:*` record (the input major) under [`UDEV_DATA`].
pub fn plugged() -> Result<Plugged, DevicesError> {
    plugged_in(Path::new(UDEV_DATA))
}

/// The same, under `dir` — the seam the tests use.
///
/// Only the directory itself failing is an error. A record that cannot be
/// read is skipped: it may have vanished between the listing and the read
/// (a device unplugged), and one device's absence says nothing about the
/// others.
pub fn plugged_in(dir: &Path) -> Result<Plugged, DevicesError> {
    let entries = std::fs::read_dir(dir).map_err(DevicesError::Unreadable)?;
    let mut out = Plugged::default();
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_str().is_some_and(|n| n.starts_with(INPUT_PREFIX)) {
            continue;
        }
        let Ok(file) = std::fs::File::open(entry.path()) else {
            continue;
        };
        // Bytes, then lossy: one stray byte, or a cut inside a multibyte
        // character at the size cap, must not drop the whole record.
        let mut bytes = Vec::new();
        if file.take(MAX_RECORD).read_to_end(&mut bytes).is_err() {
            continue;
        }
        read_record(&String::from_utf8_lossy(&bytes), &mut out);
    }
    Ok(out)
}

/// Pure: one record's text (`E:KEY=VALUE` lines) folded into `into`.
///
/// Only `=1` counts: udev writes `ID_INPUT_MOUSE=0` and
/// `ID_INPUT_POINTINGSTICK=0` explicitly. Nothing is ever cleared, so
/// records can be folded in any order.
pub fn read_record(text: &str, into: &mut Plugged) {
    let (mut tablet, mut pad) = (false, false);
    for line in text.lines() {
        let Some((key, value)) = line.strip_prefix("E:").and_then(|l| l.split_once('=')) else {
            continue;
        };
        if value != "1" {
            continue;
        }
        match key {
            "ID_INPUT_KEYBOARD" => into.keyboard = true,
            "ID_INPUT_MOUSE" => into.mouse = true,
            "ID_INPUT_TOUCHPAD" => into.touchpad = true,
            "ID_INPUT_TOUCHSCREEN" => into.touchscreen = true,
            "ID_INPUT_TABLET" => tablet = true,
            "ID_INPUT_TABLET_PAD" => pad = true,
            _ => {}
        }
    }
    if tablet && !pad {
        into.tablet = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOUCHPAD: &str = include_str!("../tests/fixtures/udev-c13-touchpad.txt");
    const KEYBOARD: &str = include_str!("../tests/fixtures/udev-c13-keyboard.txt");
    const MOUSE: &str = include_str!("../tests/fixtures/udev-c13-mouse.txt");

    fn read(text: &str) -> Plugged {
        let mut p = Plugged::default();
        read_record(text, &mut p);
        p
    }

    #[test]
    fn a_touchpad_is_known_by_udevs_own_type_and_never_by_its_name() {
        // Nothing in the capture says "touchpad" except the type key itself.
        let without_the_key: String = TOUCHPAD
            .lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with("E:ID_INPUT_TOUCHPAD"))
            .collect();
        assert!(
            !without_the_key.to_lowercase().contains("touchpad"),
            "the fixture must not name the device a touchpad"
        );
        assert_eq!(
            read(TOUCHPAD),
            Plugged {
                touchpad: true,
                ..Plugged::default()
            }
        );
        // And a device that *is* named a touchpad but is typed a mouse is a mouse.
        let named = "E:NAME=\"Touchpad Pro\"\nE:ID_INPUT_MOUSE=1\n";
        assert_eq!(
            read(named),
            Plugged {
                mouse: true,
                ..Plugged::default()
            }
        );
    }

    #[test]
    fn a_tablets_button_pad_is_not_a_drawing_tablet() {
        let pad = "E:ID_INPUT_TABLET=1\nE:ID_INPUT_TABLET_PAD=1\n";
        assert!(!read(pad).tablet);
        // In either order: the rule is about the record, not its line order.
        let pad_first = "E:ID_INPUT_TABLET_PAD=1\nE:ID_INPUT_TABLET=1\n";
        assert!(!read(pad_first).tablet);
        assert!(read("E:ID_INPUT_TABLET=1\n").tablet);
    }

    #[test]
    fn a_pad_record_does_not_cancel_a_tablet_found_in_another_record() {
        let mut p = Plugged::default();
        read_record("E:ID_INPUT_TABLET=1\n", &mut p);
        read_record("E:ID_INPUT_TABLET=1\nE:ID_INPUT_TABLET_PAD=1\n", &mut p);
        assert!(p.tablet);
    }

    #[test]
    fn a_record_that_vanishes_between_listing_and_reading_is_skipped_not_fatal() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("c13:1"), TOUCHPAD).unwrap();
        // Listed, but gone when opened: a dangling link stands for it.
        std::os::unix::fs::symlink(dir.path().join("nowhere"), dir.path().join("c13:2")).unwrap();
        let p = plugged_in(dir.path()).expect("one vanished record is not an unreadable database");
        assert!(p.touchpad);
    }

    #[test]
    fn an_unreadable_database_is_an_error_and_never_no_devices() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("absent");
        assert!(matches!(
            plugged_in(&missing),
            Err(DevicesError::Unreadable(_))
        ));
        // A file where the directory should be is no better.
        let file = dir.path().join("file");
        std::fs::write(&file, "").unwrap();
        assert!(plugged_in(&file).is_err());
        // While an empty directory is an honest "nothing plugged in".
        assert_eq!(plugged_in(dir.path()).unwrap(), Plugged::default());
    }

    #[test]
    fn only_input_records_are_read() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("c13:1"), MOUSE).unwrap();
        let before = plugged_in(dir.path()).unwrap();
        // A disk, and a record of another character device that claims to be input.
        std::fs::write(
            dir.path().join("b8:0"),
            "E:ID_INPUT_KEYBOARD=1\nE:ID_INPUT_TOUCHPAD=1\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("c4:1"), "E:ID_INPUT_TOUCHSCREEN=1\n").unwrap();
        assert_eq!(plugged_in(dir.path()).unwrap(), before);
        assert_eq!(
            before,
            Plugged {
                mouse: true,
                ..Plugged::default()
            }
        );
    }

    #[test]
    fn every_key_the_parser_reads_is_in_a_record_udev_wrote() {
        // The header of /usr/lib/udev/hwdb.d/60-input-id.hwdb (systemd),
        // quoted: it lists what `input_id` is allowed to set.
        const HWDB_HEADER: &str = "Allowed properties are:\n\
            #    ID_INPUT, ID_INPUT_ACCELEROMETER, ID_INPUT_MOUSE, ID_INPUT_POINTINGSTICK,\n\
            #    ID_INPUT_TOUCHSCREEN, ID_INPUT_TOUCHPAD, ID_INPUT_TABLET,\n\
            #    ID_INPUT_TABLET_PAD, ID_INPUT_JOYSTICK, ID_INPUT_KEY, ID_INPUT_KEYBOARD,\n\
            #    ID_INPUT_SWITCH, ID_INPUT_TRACKBALL";
        let captures = [TOUCHPAD, KEYBOARD, MOUSE].join("\n");
        for key in KEYS_READ {
            let in_capture = captures.lines().any(|l| {
                l.strip_prefix("E:")
                    .and_then(|l| l.split_once('='))
                    .is_some_and(|(k, _)| k == key)
            });
            let in_header = HWDB_HEADER
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .any(|w| w == key);
            assert!(
                in_capture || in_header,
                "{key} is in no capture and not in udev's own list"
            );
        }
    }

    #[test]
    fn every_key_listed_as_read_changes_the_answer() {
        // The list above is only worth checking if it is the list the parser uses.
        for key in KEYS_READ {
            let mut text = format!("E:{key}=1\n");
            if key == "ID_INPUT_TABLET_PAD" {
                // A pad alone is nothing; with its tablet flag it must still not count.
                text.push_str("E:ID_INPUT_TABLET=1\n");
                assert_eq!(read(&text), Plugged::default());
                continue;
            }
            assert_ne!(
                read(&text),
                Plugged::default(),
                "{key} is listed but read nowhere"
            );
        }
    }

    #[test]
    fn a_touchpads_companion_pointer_interface_counts_as_a_mouse() {
        // The "mouse" capture is the built-in touchpad chip's own mouse
        // interface, not an external mouse. udev types it a mouse, so `mouse`
        // is true on a touchpad-only laptop. Do not make it mean "an external
        // mouse is plugged in" without a design for telling them apart.
        assert_eq!(
            read(MOUSE),
            Plugged {
                mouse: true,
                ..Plugged::default()
            }
        );
    }

    #[test]
    fn a_record_with_a_stray_non_utf8_byte_is_still_read() {
        let dir = tempfile::tempdir().unwrap();
        let mut rec = b"E:ID_MODEL_ENC=\xff\xfe\n".to_vec();
        rec.extend_from_slice(b"E:ID_INPUT_KEYBOARD=1\n");
        std::fs::write(dir.path().join("c13:1"), rec).unwrap();
        // And a cut inside a multibyte character at the cap.
        let mut cut = b"E:ID_INPUT_MOUSE=1\nE:X=".to_vec();
        cut.resize(MAX_RECORD as usize - 1, b'a');
        cut.extend_from_slice("é".as_bytes());
        std::fs::write(dir.path().join("c13:2"), cut).unwrap();
        let p = plugged_in(dir.path()).unwrap();
        assert!(p.keyboard && p.mouse);
    }

    #[test]
    fn the_real_captures_each_say_what_they_are() {
        assert!(read(KEYBOARD).keyboard && !read(KEYBOARD).touchpad);
        assert!(read(MOUSE).mouse && !read(MOUSE).touchpad);
        // `ID_INPUT_MOUSE=0` is a statement that it is not one.
        assert!(!read("E:ID_INPUT_MOUSE=0\n").mouse);
    }

    #[test]
    fn a_record_larger_than_a_record_is_cut_off_not_swallowed() {
        let dir = tempfile::tempdir().unwrap();
        let mut big = "E:X=".to_string();
        big.push_str(&"a".repeat(MAX_RECORD as usize));
        big.push_str("\nE:ID_INPUT_KEYBOARD=1\n");
        std::fs::write(dir.path().join("c13:1"), big).unwrap();
        assert!(!plugged_in(dir.path()).unwrap().keyboard);
    }
}
