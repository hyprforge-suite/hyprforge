//! The udev database on this machine, as it actually is.
//!
//! The unit tests read three records this crate's author rewrote. This asks
//! whether the real database has the shape those assume: that `/run/udev/data`
//! is there, that input devices are filed as `c13:*`, and that a keyboard is
//! typed `ID_INPUT_KEYBOARD=1` — somebody else's data, which a fixture cannot
//! vouch for.
//!
//! Read-only: it lists and reads files and nothing else — it triggers no
//! udev event and starts no process. Prints counts, never a device's name.
//!
//! ```text
//! cargo test -p hyprforge-input --test live_devices -- --ignored --nocapture
//! ```

use hyprforge_input::devices::{plugged, UDEV_DATA};

const SKIP_MARKER: &str = "HYPRFORGE-SKIP:";

#[test]
#[ignore = "live (udev database): changes nothing"]
fn the_udev_database_here_answers_and_lists_a_keyboard() {
    let records = std::fs::read_dir(UDEV_DATA)
        .expect("the gate said /run/udev/data is a readable directory")
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("c13:"))
        .count();
    if records == 0 {
        eprintln!("{SKIP_MARKER} no input records (c13:*) under {UDEV_DATA}");
        return;
    }
    let found = plugged().expect("the database lists input records, so it must read");
    eprintln!(
        "{records} input records; keyboard {}, mouse {}, touchpad {}, touchscreen {}, tablet {}",
        found.keyboard, found.mouse, found.touchpad, found.touchscreen, found.tablet
    );
    assert!(
        found.keyboard,
        "{records} input records and not one is typed a keyboard"
    );
}
