//! Idle steps that run even while a video, a game or anything else is
//! asking to keep the screen on.
//!
//! hypridle skips its timers while anything blocks idle, which is how a
//! film keeps the screen lit. A listener with `ignore_inhibit = true` opts
//! out of that, and so dims, locks or blanks the screen mid-film. The flag
//! is only ever written by the Idle & lock page's "Even while something is
//! blocking idle" switch (setup never sets it, and nor does the
//! generator), so this repairs a choice made there — which is why it is an
//! item that asks, with an undo, and not something the generator quietly
//! stops doing.
//!
//! Listeners are recorded by what they run — `(timeout, on_timeout)` —
//! and not by index: the user may add or reorder steps before undoing.

use super::idle::{load, write};
use super::{Applied, Cx};
use crate::record::{self, Change};
use crate::state::State;

pub(super) fn check(cx: &Cx<'_>) -> State {
    match load(cx) {
        Err(why) => State::Unknown { why },
        Ok(s) if s.ignoring_inhibitors().is_empty() => State::Done,
        Ok(_) => State::Todo { what: "Let videos, games and other apps keep the screen on".to_string() },
    }
}

pub(super) fn apply(cx: &Cx<'_>) -> Result<Applied, String> {
    let mut settings = load(cx)?;
    let (mut changed, mut resumes) = earlier(cx)?;
    let before = changed.len();
    for l in settings.listeners.iter_mut().filter(|l| l.ignore_inhibit) {
        l.ignore_inhibit = false;
        changed.push((l.timeout, l.on_timeout.clone()));
        resumes.push(Some(l.on_resume.clone()));
    }
    if changed.len() == before {
        return Err("no idle step ignores what keeps the screen on".to_string());
    }
    let note = write(cx, &settings)?;
    Ok(Applied { change: Change::IdleInhibitors { listeners: changed, resumes }, note })
}

/// What an earlier apply of this item recorded and has not been undone:
/// applying again replaces the record, so what it held must be carried
/// into the new one or the steps it changed can never be put back.
/// `(timeout, on_timeout)` of each, and each one's `on_resume`.
type Recorded = (Vec<(u32, String)>, Vec<Option<String>>);

fn earlier(cx: &Cx<'_>) -> Result<Recorded, String> {
    let record = record::load(&cx.env.setup_toml()).map_err(|e| e.to_string())?;
    Ok(match record.items.get("idle-inhibitors").map(|e| &e.change) {
        Some(Change::IdleInhibitors { listeners, resumes }) => {
            let mut resumes = resumes.clone();
            // An old record has none: those entries stay "not recorded"
            // (`None`), which matches on timeout and command alone.
            resumes.resize(listeners.len(), None);
            (listeners.clone(), resumes)
        }
        _ => (Vec::new(), Vec::new()),
    })
}

/// Turns the flag back on for each recorded listener that is still there
/// and still off. A listener the user has since changed or removed is
/// theirs, and is counted rather than touched; so is one the user added
/// that differs from it in its resume command.
pub(super) fn undo(cx: &Cx<'_>, recorded: &[(u32, String)], resumes: &[Option<String>]) -> Result<Option<String>, String> {
    let mut settings = load(cx)?;
    let mut left = 0;
    let mut flipped = 0;
    for (n, (timeout, on_timeout)) in recorded.iter().enumerate() {
        // One listener per record: two identical steps were two records.
        // The resume command, when the record has it, tells this step from
        // one the user added with the same timeout and command.
        let resume = resumes.get(n).and_then(Option::as_ref);
        let found = settings.listeners.iter_mut().find(|l| {
            !l.ignore_inhibit
                && l.timeout == *timeout
                && l.on_timeout == *on_timeout
                && resume.is_none_or(|r| l.on_resume == *r)
        });
        match found {
            Some(l) => {
                l.ignore_inhibit = true;
                flipped += 1;
            }
            None => left += 1,
        }
    }
    let note = if flipped > 0 { write(cx, &settings)? } else { None };
    let says = (left > 0).then(|| {
        let which = if left == 1 { "1 step was" } else { &format!("{left} steps were") };
        format!("{which} changed or removed since, so left as it is now")
    });
    Ok(match (says, note) {
        (Some(a), Some(b)) => Some(format!("{a}; {b}")),
        (a, b) => a.or(b),
    })
}
