//! An idle step that dims a light this machine does not have.
//!
//! The imported hyprland sample dims `smc::kbd_backlight`, an Apple
//! keyboard light; on a machine without one `brightnessctl` fails and
//! nothing is dimmed. Whether the light exists is asked of the kernel's
//! own listing (`/sys/class/{backlight,leds}`, the places `brightnessctl`
//! looks), never assumed from the name — and a listing that cannot be read
//! is [`State::Unknown`], never "it is absent", because that would call
//! every light absent and offer to delete the user's real dimming.
//!
//! "Nothing to repair" is [`State::Unavailable`] while the step has done
//! nothing here: the machine has the light, or the step does not name one.
//! After this item removed a step it reads [`State::Done`], so the page
//! shows it as done with its undo, not as something that does not apply.

use super::idle::{load, write};
use super::{Applied, Cx};
use crate::record::{self, Change};
use crate::state::State;
use hyprforge_ecosystem::idle;

const NONE_NAMED: &str = "no idle step names a missing light";

/// The lights present, or why that could not be told.
fn present(cx: &Cx<'_>) -> Result<Vec<String>, String> {
    idle::present_lights(&cx.env.sys_dir)
        .map_err(|e| format!("couldn't list this machine's lights under {}: {e}", cx.env.sys_dir.display()))
}

pub(super) fn check(cx: &Cx<'_>) -> State {
    let settings = match load(cx) {
        Ok(s) => s,
        Err(why) => return State::Unknown { why },
    };
    // With nothing present, every named light would be absent: so this
    // empty answer is only "does any step name a light at all", and costs
    // no look at sysfs when none does.
    let names_a_light = !settings.absent_devices(&[]).is_empty();
    let absent = if names_a_light {
        match present(cx) {
            Ok(lights) => settings.absent_light_names(&lights),
            Err(why) => return State::Unknown { why },
        }
    } else {
        Vec::new()
    };
    if absent.is_empty() {
        return match record::load(&cx.env.setup_toml()) {
            Ok(r) if r.items.contains_key("idle-absent-light") => State::Done,
            Ok(_) => State::Unavailable { why: NONE_NAMED.to_string() },
            Err(e) => State::Unknown { why: e.to_string() },
        };
    }
    // "Keyboard light" only when every name says so: the same step would
    // match a screen backlight copied from another laptop's config.
    let what = if absent.iter().all(|n| n.contains("kbd")) {
        "Stop dimming a keyboard light this machine doesn't have"
    } else {
        "Stop changing a light this machine doesn't have"
    };
    State::Todo { what: format!("{what} ({})", absent.join(", ")) }
}

pub(super) fn apply(cx: &Cx<'_>) -> Result<Applied, String> {
    let mut settings = load(cx)?;
    let lights = present(cx)?;
    let gone: Vec<usize> = settings.absent_devices(&lights).into_iter().map(|(i, _)| i).collect();
    if gone.is_empty() {
        return Err(NONE_NAMED.to_string());
    }
    // Back to front, so removing one does not move the next.
    let mut removed: Vec<(usize, idle::Listener)> = gone.iter().rev().map(|&i| (i, settings.listeners.remove(i))).collect();
    removed.reverse();
    // What an earlier apply took out and has not been undone comes first:
    // applying again replaces the record, and the user's own text in it
    // would exist nowhere.
    let (mut listeners, mut positions) = earlier(cx)?;
    for (i, l) in removed {
        positions.push(i);
        listeners.push(l);
    }
    let note = write(cx, &settings)?;
    Ok(Applied { change: Change::IdleRemoved { listeners, positions }, note })
}

fn earlier(cx: &Cx<'_>) -> Result<(Vec<idle::Listener>, Vec<usize>), String> {
    let record = record::load(&cx.env.setup_toml()).map_err(|e| e.to_string())?;
    Ok(match record.items.get("idle-absent-light").map(|e| &e.change) {
        Some(Change::IdleRemoved { listeners, positions }) => {
            let mut positions = positions.clone();
            positions.resize(listeners.len(), usize::MAX);
            (listeners.clone(), positions)
        }
        _ => (Vec::new(), Vec::new()),
    })
}

/// Puts each removed listener back where it stood, unless an identical one
/// is already there. Both files are the user's own, so restoring a command
/// from `setup.toml` grants nothing it did not have. Writes, and so
/// restarts hypridle, only if something came back.
pub(super) fn undo(cx: &Cx<'_>, removed: &[idle::Listener], positions: &[usize]) -> Result<Option<String>, String> {
    let mut settings = load(cx)?;
    let mut put_back = false;
    for (n, l) in removed.iter().enumerate() {
        if !settings.listeners.contains(l) {
            let at = positions.get(n).copied().unwrap_or(usize::MAX).min(settings.listeners.len());
            settings.listeners.insert(at, l.clone());
            put_back = true;
        }
    }
    if put_back { write(cx, &settings) } else { Ok(None) }
}
