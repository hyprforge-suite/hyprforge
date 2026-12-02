//! Idle behaviour, via hypridle.
//!
//! A `general` block of session commands, plus a `listener` block per
//! idle timeout: wait N seconds, run something, and optionally run
//! something else when the user comes back.
//!
//! **hypridle has no IPC.** `hyprctl hypridle` answers "unknown request",
//! so unlike every other module here a saved change does not take effect
//! until the daemon restarts. The screen has to say so rather than
//! implying the change is live — this is exactly the "reports a save that
//! did nothing" failure, and the only defence is honesty about it.
//!
//! Every value here is a **shell command**. Hyprforge stores and writes
//! them verbatim and never runs them itself; the daemon does, via
//! `/bin/sh -c`.

use hyprforge_core::hyprlang;
use serde::{Deserialize, Serialize};

/// The canonical `idle.toml` behind the Idle & lock page.
///
/// Public, like [`crate::wallpaper::settings_path`], because two writers
/// share it: the Settings page and `hyprforge-setup`'s "lock when idle"
/// item. Two private copies of a path are two places for it to drift.
pub fn settings_path() -> std::path::PathBuf {
    hyprforge_core::paths::hyprforge_config_dir().join("idle.toml")
}

/// The generated `idle.conf` the settings are rendered into.
pub fn generated_path() -> std::path::PathBuf {
    hyprforge_core::paths::hypr_hyprforge_dir().join("idle.conf")
}

/// hypridle's own config, which sources [`generated_path`].
pub fn hypridle_conf_path() -> std::path::PathBuf {
    hyprforge_core::paths::hypr_config_dir().join("hypridle.conf")
}

/// Session-wide commands and inhibitor handling.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct General {
    /// Run when something asks the session to lock over D-Bus.
    #[serde(default)]
    pub lock_cmd: String,
    #[serde(default)]
    pub unlock_cmd: String,
    #[serde(default)]
    pub before_sleep_cmd: String,
    #[serde(default)]
    pub after_sleep_cmd: String,
    #[serde(default)]
    pub on_lock_cmd: String,
    #[serde(default)]
    pub on_unlock_cmd: String,
    #[serde(default)]
    pub ignore_dbus_inhibit: bool,
    #[serde(default)]
    pub ignore_systemd_inhibit: bool,
    #[serde(default)]
    pub ignore_wayland_inhibit: bool,
}

impl General {
    pub fn is_empty(&self) -> bool {
        *self == General::default()
    }

    /// `(field, label, value)` for every command, in editor order.
    pub fn commands(&self) -> [(&'static str, &'static str, &String); 6] {
        [
            ("lock_cmd", "On lock request", &self.lock_cmd),
            ("unlock_cmd", "On unlock request", &self.unlock_cmd),
            ("before_sleep_cmd", "Before sleep", &self.before_sleep_cmd),
            ("after_sleep_cmd", "After waking", &self.after_sleep_cmd),
            ("on_lock_cmd", "Once locked", &self.on_lock_cmd),
            ("on_unlock_cmd", "Once unlocked", &self.on_unlock_cmd),
        ]
    }

    pub fn set_command(&mut self, field: &str, value: String) {
        match field {
            "lock_cmd" => self.lock_cmd = value,
            "unlock_cmd" => self.unlock_cmd = value,
            "before_sleep_cmd" => self.before_sleep_cmd = value,
            "after_sleep_cmd" => self.after_sleep_cmd = value,
            "on_lock_cmd" => self.on_lock_cmd = value,
            "on_unlock_cmd" => self.on_unlock_cmd = value,
            _ => {}
        }
    }
}

/// One `listener { … }` block.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Listener {
    /// Seconds of inactivity before `on_timeout` runs.
    pub timeout: u32,
    #[serde(default)]
    pub on_timeout: String,
    #[serde(default)]
    pub on_resume: String,
    /// Fire even while something is inhibiting idle (a video playing,
    /// say).
    #[serde(default)]
    pub ignore_inhibit: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub general: General,
    #[serde(default, rename = "listener")]
    pub listeners: Vec<Listener>,
}

impl Settings {
    pub fn is_empty(&self) -> bool {
        self.general.is_empty() && self.listeners.is_empty()
    }

    /// Listeners that can't be written, with the reason.
    pub fn invalid(&self) -> Vec<(usize, String)> {
        let mut out = Vec::new();
        for (i, l) in self.listeners.iter().enumerate() {
            if l.timeout == 0 {
                out.push((i, "a timeout of 0 seconds would fire immediately".to_string()));
            } else if l.on_timeout.trim().is_empty() {
                // A listener with nothing to run is a timer that does
                // nothing — hypridle accepts it and it silently wastes
                // the slot.
                out.push((i, "needs a command to run".to_string()));
            } else if hyprlang::breaks_line(&l.on_timeout) || hyprlang::breaks_line(&l.on_resume) {
                // hyprlang cannot carry a line break; written, it would
                // end the line and start another assignment.
                out.push((i, "a command has to fit on one line".to_string()));
            }
        }
        out
    }
}

/// A listener or `general` command rewritten from hyprlang-era
/// `hyprctl dispatch` syntax to the form a Lua Hyprland config accepts,
/// or `None` when it needs nothing.
///
/// Under a Lua config, `hyprctl dispatch` takes Lua: `hyprctl dispatch
/// dpms off` is evaluated as `hl.dispatch(dpms off)`, which is a syntax
/// error, and hyprctl exits 7 — inside a hypridle listener, where nobody
/// sees it. A `hypridle.conf` written for a hyprlang Hyprland and
/// imported unchanged left screen-off on idle silently doing nothing
/// (2026-10-10). The form this writes was checked against Hyprland
/// 0.56.2: `hyprctl dispatch 'hl.dsp.dpms({ action = "on" })'` answers
/// `ok`.
///
/// Only `dpms`, the one dispatcher an idle config uses in practice — the
/// catalogue in hyprforge-shortcuts has its Lua shape. Anything else is
/// left as written and reported by [`old_dispatches`], so a command this
/// does not understand is shown to the user rather than guessed at.
pub fn lua_dispatch(command: &str) -> Option<String> {
    const OLD: &str = "hyprctl dispatch dpms";
    if !command.contains(OLD) {
        return None;
    }
    let mut out = String::new();
    let mut rest = command;
    while let Some(at) = rest.find(OLD) {
        out.push_str(&rest[..at]);
        let after = &rest[at + OLD.len()..];
        // Words up to the next shell separator are the arguments.
        let end = after.find(['&', '|', ';', '\n']).unwrap_or(after.len());
        let mut words = after[..end].split_whitespace();
        let action = words.next().unwrap_or("toggle");
        if !matches!(action, "on" | "off" | "toggle") {
            // Not a form this knows; keep the whole command as written.
            return None;
        }
        let call = match words.next() {
            Some(monitor) => format!("{{ action = \"{action}\", monitor = \"{monitor}\" }}"),
            None => format!("{{ action = \"{action}\" }}"),
        };
        out.push_str(&format!("hyprctl dispatch 'hl.dsp.dpms({call})'"));
        // Keep the separator's spacing as the user wrote it.
        let trailing = &after[..end];
        let kept = &trailing[trailing.trim_end().len()..];
        out.push_str(kept);
        rest = &after[end..];
    }
    out.push_str(rest);
    Some(out)
}

/// Commands that still call `hyprctl dispatch` in hyprlang syntax after
/// [`lua_dispatch`] — something only a person can translate. Empty when
/// every dispatch is Lua.
pub fn old_dispatches(settings: &Settings) -> Vec<String> {
    let mut out = Vec::new();
    for command in settings.commands() {
        let fixed = lua_dispatch(command).unwrap_or_else(|| command.to_string());
        for (at, _) in fixed.match_indices("hyprctl dispatch ") {
            let arg = fixed[at + "hyprctl dispatch ".len()..].trim_start();
            if !(arg.starts_with('\'') || arg.starts_with('"') || arg.starts_with("hl.")) {
                out.push(command.to_string());
                break;
            }
        }
    }
    out
}

impl Settings {
    /// Every command string these settings hold: `general`'s and each
    /// listener's.
    pub fn commands(&self) -> Vec<&str> {
        let mut out: Vec<&str> = self.general.commands().into_iter().map(|(_, _, v)| v.as_str()).collect();
        for l in &self.listeners {
            out.push(&l.on_timeout);
            out.push(&l.on_resume);
        }
        out.retain(|c| !c.trim().is_empty());
        out
    }

    /// These settings with every command passed through [`lua_dispatch`],
    /// or `None` when none needed it.
    pub fn with_lua_dispatch(&self) -> Option<Settings> {
        let mut out = self.clone();
        let mut changed = false;
        let mut fix = |s: &mut String| {
            if let Some(new) = lua_dispatch(s) {
                *s = new;
                changed = true;
            }
        };
        for (field, _, value) in self.general.commands() {
            let mut v = value.clone();
            fix(&mut v);
            out.general.set_command(field, v);
        }
        for l in &mut out.listeners {
            fix(&mut l.on_timeout);
            fix(&mut l.on_resume);
        }
        changed.then_some(out)
    }
}

// --- A second brightness save ----------------------------------------------
//
// `brightnessctl -s` saves the current level to one file per device
// (`$XDG_RUNTIME_DIR/brightnessctl/<class>/<device>`) and `-r` puts it
// back. hypridle fires every listener in order through one idle spell, so
// a common pair — dim to 10 at 150s, off at 300s, both with `-s` — has
// the second save run *after* the first dim: it saves 10 over the user's
// level, and every `-r` on resume restores 10. The screen came back dim
// after every long idle (2026-11-08), and the file held `10`.
//
// This is a warning and never part of [`Settings::invalid`]: `invalid`
// doubles as the filter `generate` uses, and dropping the later listener
// would turn the screen off never — a worse failure than a dim return.
// The fix is to keep the first save and drop the later one's
// ([`Settings::without_second_save`]).

/// Which backlight a `brightnessctl` call acts on: `(class, device)`, each
/// as written, `None` for brightnessctl's default. Two calls that name a
/// device differently (one by name, one by default) may be the same
/// device; they are not treated as one, so the check can miss a clash but
/// never invents one.
type Backlight = (Option<String>, Option<String>);

/// One `brightnessctl` call inside a command: what it acts on, and the
/// byte ranges of its save flag — a whole word (`-s`, `--save`), or one
/// letter inside a cluster (the `s` of `-sd x`).
struct Call {
    target: Backlight,
    saves: Vec<std::ops::Range<usize>>,
}

/// The words of a shell command as `(start, end)` byte ranges, grouped by
/// the simple command each belongs to. Not a shell parser: see
/// [`brightnessctl_calls`].
fn segments(command: &str) -> Vec<Vec<(usize, usize)>> {
    // (start, end) of each word, grouped by the command it belongs to.
    let mut segments: Vec<Vec<(usize, usize)>> = vec![Vec::new()];
    let mut start = None;
    for (at, c) in command.char_indices().chain(std::iter::once((command.len(), ' '))) {
        let separator = matches!(c, ';' | '|' | '&' | '\n');
        if c.is_whitespace() || separator {
            if let Some(s) = start.take() {
                segments.last_mut().expect("never empty").push((s, at));
            }
            if separator && !segments.last().expect("never empty").is_empty() {
                segments.push(Vec::new());
            }
        } else if start.is_none() {
            start = Some(at);
        }
    }

    segments
}

/// Every `brightnessctl` call in a shell command.
///
/// Not a shell parser: words split on whitespace, and `;`, `|` and `&`
/// start a new command. Quoting is not understood, which can only make a
/// call unrecognisable (a quoted `'brightnessctl` is not the program) and
/// so unflagged — the safe direction for a warning.
fn brightnessctl_calls(command: &str) -> Vec<Call> {
    let segments = segments(command);
    let mut out = Vec::new();
    for words in segments {
        let Some(&(s, e)) = words.first() else { continue };
        let program = &command[s..e];
        if program.rsplit('/').next() != Some("brightnessctl") {
            continue;
        }
        let mut call = Call { target: (None, None), saves: Vec::new() };
        let mut rest = words[1..].iter();
        while let Some(&(s, e)) = rest.next() {
            let word = &command[s..e];
            let mut next_word = || rest.next().map(|&(s, e)| command[s..e].to_string());
            if word == "--save" {
                call.saves.push(s..e);
            } else if let Some(v) = word.strip_prefix("--device=") {
                call.target.1 = Some(v.to_string());
            } else if word == "--device" {
                call.target.1 = next_word();
            } else if let Some(v) = word.strip_prefix("--class=") {
                call.target.0 = Some(v.to_string());
            } else if word == "--class" {
                call.target.0 = next_word();
            } else if word.starts_with("--") {
                // Another long option: none of them names the device.
            } else if let Some(cluster) = word.strip_prefix('-') {
                for (i, letter) in cluster.char_indices() {
                    let attached = &cluster[i + 1..];
                    match letter {
                        's' => call.saves.push(s + 1 + i..s + 2 + i),
                        'd' | 'c' => {
                            let value =
                                if attached.is_empty() { next_word() } else { Some(attached.to_string()) };
                            if letter == 'd' {
                                call.target.1 = value;
                            } else {
                                call.target.0 = value;
                            }
                            break;
                        }
                        // Optional arguments, attached only: the rest of
                        // the cluster is theirs.
                        'e' | 'n' => break,
                        _ => {}
                    }
                }
            }
        }
        out.push(call);
    }
    out
}

/// The backlights a listener's `on_timeout` saves.
fn saved(listener: &Listener) -> Vec<Backlight> {
    brightnessctl_calls(&listener.on_timeout)
        .into_iter()
        .filter(|c| !c.saves.is_empty())
        .map(|c| c.target)
        .collect()
}

impl Settings {
    /// Listeners that save a backlight's level after an earlier listener
    /// has already changed it, so a resume restores the earlier
    /// listener's level instead of the user's — with what to say about
    /// it. A warning, never a filter: see the note above.
    ///
    /// "Earlier" means it fires first in the same idle spell: a shorter
    /// timeout (or the same one, listed before), and not one that waits
    /// out an inhibitor the later one ignores — if the later one can fire
    /// alone, its save is the only one and is right.
    pub fn second_saves(&self) -> Vec<(usize, String)> {
        let mut out = Vec::new();
        for j in 0..self.listeners.len() {
            let mine = saved(&self.listeners[j]);
            let first = self.saves_before(j).find(|(_, theirs)| mine.iter().any(|t| theirs.contains(t)));
            if let Some((i, _)) = first {
                out.push((
                    j,
                    format!(
                        "Saves the brightness again after the {}s timeout has already changed it, \
                         so coming back restores that level instead of yours",
                        self.listeners[i].timeout
                    ),
                ));
            }
        }
        out
    }

    /// The listeners that fire before listener `j` whenever `j` fires,
    /// with the backlights each one saves. Empty for a listener that is
    /// not written at all.
    fn saves_before(&self, j: usize) -> impl Iterator<Item = (usize, Vec<Backlight>)> + '_ {
        let unwritten: Vec<usize> = self.invalid().into_iter().map(|(i, _)| i).collect();
        let later = &self.listeners[j];
        let written = !unwritten.contains(&j);
        self.listeners.iter().enumerate().filter_map(move |(i, earlier)| {
            let first = written
                && i != j
                && !unwritten.contains(&i)
                && (earlier.timeout, i) < (later.timeout, j)
                && !(later.ignore_inhibit && !earlier.ignore_inhibit);
            first.then(|| (i, saved(earlier)))
        })
    }

    /// These settings with listener `index`'s second save dropped —
    /// `brightnessctl -s set 0` becomes `brightnessctl set 0` — or `None`
    /// when [`Settings::second_saves`] does not report it. Only the save
    /// flag goes; the rest of the command stays exactly as written.
    pub fn without_second_save(&self, index: usize) -> Option<Settings> {
        if !self.second_saves().iter().any(|(i, _)| *i == index) {
            return None;
        }
        let earlier: Vec<Backlight> = self.saves_before(index).flat_map(|(_, t)| t).collect();
        let command = &self.listeners[index].on_timeout;
        let mut cut: Vec<std::ops::Range<usize>> = brightnessctl_calls(command)
            .into_iter()
            .filter(|c| earlier.contains(&c.target))
            .flat_map(|c| c.saves)
            .collect();
        cut.sort_by_key(|r| std::cmp::Reverse(r.start));
        let mut fixed = command.clone();
        for range in cut {
            let word_start = fixed[..range.start].rfind(char::is_whitespace).map_or(0, |w| w + 1);
            let word_end = fixed[range.end..].find(char::is_whitespace).map_or(fixed.len(), |w| range.end + w);
            let whole = &fixed[word_start..word_end];
            if whole == "--save" || whole == "-s" {
                // The whole word, and the space after it (or before it,
                // at the end) so no double space is left.
                let after = fixed[word_end..].len() - fixed[word_end..].trim_start().len();
                if after > 0 {
                    fixed.replace_range(word_start..word_end + after, "");
                } else {
                    let before = fixed[..word_start].len() - fixed[..word_start].trim_end().len();
                    fixed.replace_range(word_start - before..word_end, "");
                }
            } else {
                fixed.replace_range(range, "");
            }
        }
        let mut out = self.clone();
        out.listeners[index].on_timeout = fixed;
        Some(out)
    }
}

// --- Steps that ignore what keeps the screen on, and a light that is not here ----
//
// Two more warnings, with the same rule as the one above: never part of
// [`Settings::invalid`], because `invalid` doubles as the filter `generate`
// uses and a listener dropped from the file is a step that silently stops
// happening. Setup's items repair them, with the user's say-so, and record
// what they changed.

impl Settings {
    /// Listeners that run even while a video, a game or anything else is
    /// keeping the screen on, with what to say about it. A warning, never
    /// a filter: see the note above.
    ///
    /// hypridle skips every timer while something blocks idle, so a
    /// listener that ignores that fires through a film anyway — dimming,
    /// locking, switching the screen off. The flag is for a cosmetic step
    /// nobody watching would mind, and nothing here generates one.
    pub fn ignoring_inhibitors(&self) -> Vec<(usize, String)> {
        self.listeners
            .iter()
            .enumerate()
            .filter(|(_, l)| l.ignore_inhibit)
            .map(|(i, _)| {
                (
                    i,
                    "Runs even while a video, a game or anything else is keeping the screen on".to_string(),
                )
            })
            .collect()
    }

    /// Listeners that do nothing but change a light which `present` does
    /// not list — `brightnessctl`'s `-d`/`--device` names it, shell-glob
    /// matched as brightnessctl does — with what to say about it. Again a
    /// warning, never a filter.
    ///
    /// Only a listener whose whole job is `brightnessctl` is reported: one
    /// that also runs something else is not "the keyboard light", and
    /// removing it would remove the something else. A device pattern this
    /// cannot match with certainty (`[` classes), or a class other than
    /// `backlight` and `leds`, is left alone: "cannot tell" is never
    /// "absent".
    pub fn absent_devices(&self, present: &[String]) -> Vec<(usize, String)> {
        self.absent_names(present)
            .into_iter()
            .map(|(i, names)| {
                let which = names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ");
                (i, format!("Changes the light {which}, which this machine doesn't have"))
            })
            .collect()
    }

    /// The light names behind [`Settings::absent_devices`], each once, in
    /// the order they are first met — for a sentence that names them.
    pub fn absent_light_names(&self, present: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (_, names) in self.absent_names(present) {
            for n in names {
                if !out.contains(&n) {
                    out.push(n);
                }
            }
        }
        out
    }

    fn absent_names(&self, present: &[String]) -> Vec<(usize, Vec<String>)> {
        let mut out = Vec::new();
        for (i, l) in self.listeners.iter().enumerate() {
            if !only_brightnessctl(&l.on_timeout) || !(l.on_resume.trim().is_empty() || only_brightnessctl(&l.on_resume)) {
                continue;
            }
            let mut absent: Vec<String> = Vec::new();
            let mut judgeable = true;
            for call in brightnessctl_calls(&l.on_timeout).into_iter().chain(brightnessctl_calls(&l.on_resume)) {
                let (class, device) = call.target;
                // A call naming no device (or `--device` with no value)
                // acts on brightnessctl's default light, which is here: the
                // listener is not only about the absent one.
                let Some(device) = device else {
                    judgeable = false;
                    break;
                };
                let known_class = matches!(class.as_deref(), None | Some("backlight") | Some("leds"));
                match glob_matches_any(&device, present) {
                    Some(false) if known_class => {
                        if !absent.contains(&device) {
                            absent.push(device);
                        }
                    }
                    // Present, or not something this can judge.
                    _ => {
                        judgeable = false;
                        break;
                    }
                }
            }
            if judgeable && !absent.is_empty() {
                out.push((i, absent));
            }
        }
        out
    }
}

/// Whether every simple command in `command` is `brightnessctl`, and
/// there is at least one. A command that substitutes, redirects or groups
/// (`$`, a backtick, parentheses, `<`, `>`) can run something the first
/// word of each segment does not show, so it is never "only" anything.
fn only_brightnessctl(command: &str) -> bool {
    if command.contains(['$', '`', '(', ')', '<', '>']) {
        return false;
    }
    let segments: Vec<_> = segments(command).into_iter().filter(|w| !w.is_empty()).collect();
    !segments.is_empty()
        && segments.iter().all(|words| {
            let (s, e) = words[0];
            command[s..e].rsplit('/').next() == Some("brightnessctl")
        })
}

/// Whether `pattern` matches any of `names`, with `*` and `?` as in a
/// shell; `None` for a pattern this does not fully understand (a `[`
/// class, a quote, an escape or an expansion), so the caller can leave it alone.
fn glob_matches_any(pattern: &str, names: &[String]) -> Option<bool> {
    if pattern.contains(['[', '\\', '\'', '"', '$', '`']) {
        return None;
    }
    let pattern: Vec<char> = pattern.chars().collect();
    Some(names.iter().any(|n| glob(&pattern, &n.chars().collect::<Vec<_>>())))
}

fn glob(pattern: &[char], name: &[char]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some(('*', rest)) => (0..=name.len()).any(|skip| glob(rest, &name[skip..])),
        Some(('?', rest)) => name.split_first().is_some_and(|(_, tail)| glob(rest, tail)),
        Some((c, rest)) => name.split_first().is_some_and(|(n, tail)| n == c && glob(rest, tail)),
    }
}

/// The names of the lights this machine has: what is under
/// `<sys>/class/backlight` and `<sys>/class/leds`, which is where
/// `brightnessctl` looks.
///
/// A class directory that does not exist is an empty class (a machine
/// with no screen backlight has no `backlight`), and a machine with
/// neither has no lights. `<sys>/class` itself missing is different: that
/// is a `sys` which is not sysfs, and so is every other read error
/// (a file where a directory should be, a permission). The caller must
/// never read "could not look" as "nothing is there", which would call
/// every light absent.
pub fn present_lights(sys: &std::path::Path) -> std::io::Result<Vec<String>> {
    let class_dir = sys.join("class");
    std::fs::read_dir(&class_dir)?;
    let mut names = Vec::new();
    for class in ["backlight", "leds"] {
        match std::fs::read_dir(class_dir.join(class)) {
            Ok(entries) => {
                for entry in entries {
                    names.push(entry?.file_name().to_string_lossy().into_owned());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    names.sort();
    Ok(names)
}

/// Renders the generated `idle.conf`.
///
/// Every command goes out in the Lua dispatch form ([`lua_dispatch`]):
/// whatever `idle.toml` still holds, the file hypridle reads is one a Lua
/// Hyprland accepts.
pub fn generate(settings: &Settings) -> String {
    let fixed = settings.with_lua_dispatch();
    let settings = fixed.as_ref().unwrap_or(settings);
    let bad: Vec<usize> = settings.invalid().into_iter().map(|(i, _)| i).collect();
    let mut out = hyprlang::header("idle settings");

    let mut general = Vec::new();
    for (field, _, value) in settings.general.commands() {
        if !value.trim().is_empty() {
            general.push((field, value.trim().to_string()));
        }
    }
    for (field, set) in [
        ("ignore_dbus_inhibit", settings.general.ignore_dbus_inhibit),
        ("ignore_systemd_inhibit", settings.general.ignore_systemd_inhibit),
        ("ignore_wayland_inhibit", settings.general.ignore_wayland_inhibit),
    ] {
        if set {
            general.push((field, "true".to_string()));
        }
    }
    if !general.is_empty() {
        out.push('\n');
        out.push_str(&hyprlang::block("general", &general));
    }

    for (i, listener) in settings.listeners.iter().enumerate() {
        if bad.contains(&i) {
            continue;
        }
        out.push('\n');
        out.push_str(&render_one(listener));
    }
    out
}

/// One `listener` block, exactly as [`generate`] writes it.
///
/// Note the hyphens: hypridle spells these `on-timeout` and `on-resume`,
/// not `on_timeout`, even though every key in `general` uses underscores.
pub fn render_one(listener: &Listener) -> String {
    let mut fields = vec![("timeout", listener.timeout.to_string())];
    if !listener.on_timeout.trim().is_empty() {
        fields.push(("on-timeout", listener.on_timeout.trim().to_string()));
    }
    if !listener.on_resume.trim().is_empty() {
        fields.push(("on-resume", listener.on_resume.trim().to_string()));
    }
    if listener.ignore_inhibit {
        fields.push(("ignore_inhibit", "true".to_string()));
    }
    hyprlang::block("listener", &fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_dpms_dispatch_becomes_the_lua_form() {
        assert_eq!(
            lua_dispatch("hyprctl dispatch dpms off").as_deref(),
            Some("hyprctl dispatch 'hl.dsp.dpms({ action = \"off\" })'")
        );
        assert_eq!(
            lua_dispatch("hyprctl dispatch dpms on eDP-1").as_deref(),
            Some("hyprctl dispatch 'hl.dsp.dpms({ action = \"on\", monitor = \"eDP-1\" })'")
        );
    }

    #[test]
    fn the_rest_of_a_compound_command_is_kept_exactly() {
        assert_eq!(
            lua_dispatch("hyprctl dispatch dpms on && brightnessctl -r").as_deref(),
            Some("hyprctl dispatch 'hl.dsp.dpms({ action = \"on\" })' && brightnessctl -r")
        );
    }

    #[test]
    fn a_command_already_in_lua_form_is_left_alone() {
        assert_eq!(lua_dispatch("hyprctl dispatch 'hl.dsp.dpms({ action = \"off\" })'"), None);
        assert_eq!(lua_dispatch("loginctl lock-session"), None);
    }

    #[test]
    fn a_dpms_form_this_does_not_know_is_not_guessed_at() {
        assert_eq!(lua_dispatch("hyprctl dispatch dpms sideways"), None);
    }

    #[test]
    fn generated_idle_conf_never_carries_the_old_syntax() {
        let settings = Settings {
            listeners: vec![Listener {
                timeout: 330,
                on_timeout: "hyprctl dispatch dpms off".into(),
                on_resume: "hyprctl dispatch dpms on".into(),
                ..Listener::default()
            }],
            ..Settings::default()
        };
        let text = generate(&settings);
        assert!(!text.contains("dispatch dpms"), "{text}");
        assert!(text.contains("hl.dsp.dpms({ action = \"off\" })"), "{text}");
        assert!(old_dispatches(&settings).is_empty());
    }

    #[test]
    fn a_dispatch_only_a_person_can_translate_is_reported() {
        let settings = Settings {
            listeners: vec![listener(60, "hyprctl dispatch exec kitty")],
            ..Settings::default()
        };
        assert_eq!(old_dispatches(&settings), vec!["hyprctl dispatch exec kitty".to_string()]);
    }

    #[test]
    fn a_command_with_a_line_break_is_refused() {
        let mut s = Settings::default();
        s.listeners.push(listener(60, "loginctl lock-session\nrm -rf ~"));
        assert_eq!(s.invalid().len(), 1, "{:?}", s.invalid());
    }

    fn listener(timeout: u32, on_timeout: &str) -> Listener {
        Listener {
            timeout,
            on_timeout: on_timeout.to_string(),
            ..Listener::default()
        }
    }

    /// hypridle spells these with hyphens while every `general` key uses
    /// underscores — getting it wrong is a listener that silently never
    /// runs anything.
    /// The pair that left the screen dim: dim at 150s, off at 300s, both
    /// saving. A full idle spell runs both saves, so the file holds 10.
    fn dim_then_off() -> Settings {
        let mut dim = listener(150, "brightnessctl -s set 10");
        dim.on_resume = "brightnessctl -r".to_string();
        let mut off = listener(300, "brightnessctl -s set 0");
        off.on_resume = "brightnessctl -r".to_string();
        Settings { listeners: vec![dim, off], ..Settings::default() }
    }

    #[test]
    fn a_second_save_of_the_same_backlight_is_reported_on_the_later_listener() {
        let found = dim_then_off().second_saves();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, 1, "the 300s save is the one that overwrites");
        assert!(found[0].1.contains("150s"), "{}", found[0].1);
    }

    #[test]
    fn which_save_is_second_follows_the_timeouts_not_the_order_listed() {
        let mut s = dim_then_off();
        s.listeners.reverse();
        assert_eq!(s.second_saves().iter().map(|(i, _)| *i).collect::<Vec<_>>(), vec![0]);
    }

    /// The rule about `invalid()` doubling as a filter: reporting the
    /// clash there would drop the screen-off listener altogether.
    #[test]
    fn a_second_save_is_a_warning_and_its_listener_is_still_written() {
        let s = dim_then_off();
        assert!(s.invalid().is_empty(), "{:?}", s.invalid());
        assert!(generate(&s).contains("on-timeout = brightnessctl -s set 0"), "{}", generate(&s));
    }

    #[test]
    fn saves_of_two_different_backlights_do_not_clash() {
        let mut s = dim_then_off();
        s.listeners[1].on_timeout = "brightnessctl -sd '*::kbd_backlight' set 0".to_string();
        assert!(s.second_saves().is_empty(), "{:?}", s.second_saves());
    }

    #[test]
    fn a_later_listener_that_can_fire_alone_is_not_second() {
        // While a video inhibits idle only the 300s listener fires, so
        // its save is the only one and is the user's level.
        let mut s = dim_then_off();
        s.listeners[1].ignore_inhibit = true;
        assert!(s.second_saves().is_empty(), "{:?}", s.second_saves());
    }

    #[test]
    fn a_listener_that_is_not_written_neither_clashes_nor_is_clashed_with() {
        let mut s = dim_then_off();
        s.listeners[0].timeout = 0;
        assert!(s.second_saves().is_empty(), "{:?}", s.second_saves());
    }

    #[test]
    fn the_fix_drops_only_the_later_save_and_the_first_level_is_restored() {
        let fixed = dim_then_off().without_second_save(1).expect("reported, so fixable");
        assert_eq!(fixed.listeners[0].on_timeout, "brightnessctl -s set 10", "the first save stays");
        assert_eq!(fixed.listeners[1].on_timeout, "brightnessctl set 0");
        assert_eq!(fixed.listeners[1].on_resume, "brightnessctl -r");
        assert!(fixed.second_saves().is_empty());
        let out = generate(&fixed);
        assert!(out.contains("on-timeout = brightnessctl set 0"), "{out}");
    }

    #[test]
    fn the_fix_keeps_every_other_flag_and_command_exactly() {
        for (before, after) in [
            ("brightnessctl --save set 0", "brightnessctl set 0"),
            ("brightnessctl -s -q set 0", "brightnessctl -q set 0"),
            ("brightnessctl -qs set 0", "brightnessctl -q set 0"),
            ("brightnessctl set 0 -s", "brightnessctl set 0"),
            ("brightnessctl -s set 0 && notify-send -s x", "brightnessctl set 0 && notify-send -s x"),
            ("/usr/bin/brightnessctl -s set 0;true", "/usr/bin/brightnessctl set 0;true"),
        ] {
            let mut s = dim_then_off();
            s.listeners[1].on_timeout = before.to_string();
            let fixed = s.without_second_save(1).unwrap_or_else(|| panic!("{before} not reported"));
            assert_eq!(fixed.listeners[1].on_timeout, after, "from {before}");
        }
    }

    #[test]
    fn a_named_device_is_one_backlight_and_its_flags_are_read_in_every_spelling() {
        for (first, second) in [
            ("brightnessctl -s -d intel_backlight set 10", "brightnessctl -sd intel_backlight set 0"),
            ("brightnessctl --save --device=intel_backlight set 10", "brightnessctl -d intel_backlight -s set 0"),
            ("brightnessctl -s --device intel_backlight set 10", "brightnessctl -dintel_backlight -s set 0"),
        ] {
            let mut s = dim_then_off();
            s.listeners[0].on_timeout = first.to_string();
            s.listeners[1].on_timeout = second.to_string();
            assert_eq!(s.second_saves().len(), 1, "{first} / {second}");
            let fixed = s.without_second_save(1).expect("fixable");
            assert!(saved(&fixed.listeners[1]).is_empty(), "{:?}", fixed.listeners[1].on_timeout);
            assert!(fixed.listeners[1].on_timeout.contains("intel_backlight"), "the device stays");
        }
    }

    #[test]
    fn a_word_that_only_mentions_brightnessctl_is_not_a_call() {
        let mut s = dim_then_off();
        s.listeners[1].on_timeout = "notify-send brightnessctl -s".to_string();
        assert!(s.second_saves().is_empty());
        assert!(s.without_second_save(1).is_none());
    }

    #[test]
    fn a_listener_uses_hyphenated_keys() {
        let mut l = listener(150, "brightnessctl -s set 10");
        l.on_resume = "brightnessctl -r".to_string();
        let out = render_one(&l);
        assert!(out.contains("on-timeout = brightnessctl -s set 10"), "{out}");
        assert!(out.contains("on-resume = brightnessctl -r"), "{out}");
        assert!(!out.contains("on_timeout"), "{out}");
    }

    #[test]
    fn general_uses_underscored_keys() {
        let mut s = Settings::default();
        s.general.before_sleep_cmd = "loginctl lock-session".to_string();
        let out = generate(&s);
        assert!(out.contains("before_sleep_cmd = loginctl lock-session"), "{out}");
    }

    /// A command is written verbatim: it is shell, and quoting or
    /// escaping it here would change what runs.
    #[test]
    fn a_command_is_written_verbatim() {
        let l = listener(300, "pidof hyprlock || hyprlock");
        assert!(render_one(&l).contains("on-timeout = pidof hyprlock || hyprlock"));
    }

    /// A listener with nothing to run is a timer that does nothing —
    /// hypridle accepts it and it silently wastes the slot.
    #[test]
    fn a_listener_without_a_command_is_reported_and_skipped() {
        let mut s = Settings::default();
        s.listeners.push(listener(150, ""));
        s.listeners.push(listener(300, "loginctl lock-session"));
        assert_eq!(s.invalid().len(), 1);
        let out = generate(&s);
        assert_eq!(out.matches("listener {").count(), 1, "{out}");
    }

    #[test]
    fn a_zero_timeout_is_refused() {
        let mut s = Settings::default();
        s.listeners.push(listener(0, "echo hi"));
        assert_eq!(s.invalid().len(), 1);
        assert!(s.invalid()[0].1.contains("immediately"));
    }

    #[test]
    fn unset_commands_and_flags_are_not_written() {
        let out = generate(&Settings::default());
        assert!(!out.contains("general {"), "{out}");
        assert!(!out.contains("ignore_"), "{out}");
    }

    #[test]
    fn inhibit_flags_are_written_only_when_set() {
        let mut s = Settings::default();
        s.general.ignore_dbus_inhibit = true;
        let out = generate(&s);
        assert!(out.contains("ignore_dbus_inhibit = true"), "{out}");
        assert!(!out.contains("ignore_systemd_inhibit"), "{out}");
    }

    #[test]
    fn every_command_field_round_trips_through_its_name() {
        let mut g = General::default();
        for (field, _, _) in General::default().commands() {
            g.set_command(field, format!("run-{field}"));
        }
        for (field, _, value) in g.commands() {
            assert_eq!(value, &format!("run-{field}"));
        }
    }

    #[test]
    fn an_empty_set_is_still_a_loadable_file() {
        let out = generate(&Settings::default());
        assert!(out.starts_with("# Generated by Hyprforge"));
        assert!(!out.contains("listener {"));
    }

    // --- ignoring inhibitors and absent lights ------------------------------

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_listener_that_ignores_what_keeps_the_screen_on_is_reported_and_still_written() {
        let mut dim = listener(150, "brightnessctl -s set 10%");
        dim.ignore_inhibit = true;
        let s = Settings { listeners: vec![dim, listener(300, "loginctl lock-session")], ..Settings::default() };
        let found = s.ignoring_inhibitors();
        assert_eq!(found.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0]);
        assert!(found[0].1.contains("video"), "{}", found[0].1);
        assert!(s.invalid().is_empty(), "a warning, never a filter");
        assert!(generate(&s).contains("ignore_inhibit = true"));
    }

    #[test]
    fn a_light_the_machine_does_not_have_is_found_by_its_name() {
        let s = Settings {
            listeners: vec![
                listener(150, "brightnessctl -sd smc::kbd_backlight set 0"),
                listener(150, "brightnessctl -s set 10%"),
            ],
            ..Settings::default()
        };
        let present = names(&["nvidia_wmi_ec_backlight", "chromeos:white:power", "phy0-led"]);
        let found = s.absent_devices(&present);
        assert_eq!(found.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0]);
        assert!(found[0].1.contains("smc::kbd_backlight"), "{}", found[0].1);
        assert_eq!(s.absent_light_names(&present), ["smc::kbd_backlight"]);
        assert!(s.invalid().is_empty(), "a warning, never a filter");
    }

    #[test]
    fn a_light_that_is_here_is_not_absent_and_a_glob_matches_as_a_shell_does() {
        let s = Settings {
            listeners: vec![
                listener(10, "brightnessctl -d nvidia_wmi_ec_backlight set 5%"),
                listener(20, "brightnessctl --device=nvidia* set 0"),
                listener(30, "brightnessctl -d smc::?bd_backlight set 0"),
            ],
            ..Settings::default()
        };
        let present = names(&["nvidia_wmi_ec_backlight", "chromeos:white:power", "phy0-led"]);
        assert_eq!(s.absent_devices(&present).iter().map(|(i, _)| *i).collect::<Vec<_>>(), [2]);
        assert!(glob_matches_any("smc::?bd_backlight", &names(&["smc::kbd_backlight"])) == Some(true));
        assert!(glob_matches_any("smc::*", &names(&["smc::kbd_backlight"])) == Some(true));
        assert!(glob_matches_any("kbd", &names(&["smc::kbd_backlight"])) == Some(false));
    }

    #[test]
    fn what_cannot_be_judged_is_left_alone() {
        let present = names(&["nvidia_wmi_ec_backlight"]);
        for command in [
            // Also does something else: not "the light".
            "brightnessctl -d smc::kbd_backlight set 0 && notify-send dimmed",
            // A bracket class this does not match.
            "brightnessctl -d 'smc::[a-z]bd' set 0",
            // A class brightnessctl knows and this does not.
            "brightnessctl -c input -d smc::kbd_backlight set 0",
            // A call that names a light that is here beside one that is not.
            "brightnessctl -d nvidia_wmi_ec_backlight set 5% && brightnessctl -d smc::kbd_backlight set 0",
            // A quoted name: the shell would strip the quotes, this does not.
            "brightnessctl -d 'smc::kbd_backlight' set 0",
            // No device named at all.
            "brightnessctl set 0",
            // A call with no device acts on the default light, which is here.
            "brightnessctl -sd smc::kbd_backlight set 0; brightnessctl -s set 10%",
            "brightnessctl -sd smc::kbd_backlight set 0; brightnessctl -c leds set 0",
            "brightnessctl -sd smc::kbd_backlight set 0; brightnessctl --device",
            // Something the first word of each command does not show.
            "brightnessctl -d smc::kbd_backlight set 0 $(loginctl lock-session)",
            "brightnessctl -d smc::kbd_backlight set 0 `loginctl lock-session`",
            "brightnessctl -d smc::kbd_backlight set 0 > >(loginctl lock-session)",
            "brightnessctl -d smc::kbd_backlight set 0 > /tmp/out",
            "brightnessctl -d smc::kbd_backlight set 0 < /tmp/in",
            "(brightnessctl -d smc::kbd_backlight set 0)",
        ] {
            let s = Settings { listeners: vec![listener(60, command)], ..Settings::default() };
            assert!(s.absent_devices(&present).is_empty(), "{command}");
        }
    }

    #[test]
    fn present_lights_lists_both_classes_and_a_machine_with_neither_has_no_lights() {
        let dir = tempfile::tempdir().unwrap();
        assert!(present_lights(dir.path()).is_err(), "no class directory at all is not 'no lights'");
        std::fs::create_dir_all(dir.path().join("class")).unwrap();
        assert_eq!(present_lights(dir.path()).unwrap(), Vec::<String>::new());
        std::fs::create_dir_all(dir.path().join("class/leds/chromeos:white:power")).unwrap();
        assert_eq!(present_lights(dir.path()).unwrap(), ["chromeos:white:power"]);
        std::fs::create_dir_all(dir.path().join("class/backlight/nvidia_wmi_ec_backlight")).unwrap();
        assert_eq!(present_lights(dir.path()).unwrap(), ["chromeos:white:power", "nvidia_wmi_ec_backlight"]);
    }

    #[test]
    fn a_light_list_that_cannot_be_read_is_an_error_not_an_empty_machine() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("class/backlight")).unwrap();
        // A file where the directory should be: ENOTDIR, not "nothing here".
        std::fs::write(dir.path().join("class/leds"), "").unwrap();
        assert!(present_lights(dir.path()).is_err());
    }
}
