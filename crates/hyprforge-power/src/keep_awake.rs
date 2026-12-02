//! Keep awake that outlives the window that turned it on.
//!
//! An inhibit lasts exactly as long as its file descriptor is open — see
//! [`crate::backend`]'s module doc — and the descriptor belongs to the
//! process that took it. Held by the Settings window, keep awake ended
//! the moment the window closed; held by the tray daemon, it ended
//! whenever the daemon restarted after an upgrade. Both looked like "keep
//! awake does nothing", because in each case nothing said the lock was
//! gone; the machine simply slept on its next idle timeout.
//!
//! So the descriptor gets a process of its own: a *holder*, started
//! detached by whichever program turned keep awake on. It is that
//! program's own executable run with [`HOLDER_ARG`], so nothing has to be
//! installed beside it, and it does one thing — take the inhibit, then
//! wait. Turning keep awake off stops it, which closes the descriptor.
//!
//! Nothing records the holder's pid. logind already lists every inhibitor
//! with its pid and its *who*, so the holder names itself [`HOLDER_WHO`]
//! and is found there — by Settings, by the tray, by a second copy of
//! either — which is also what makes every one of them agree on whether
//! keep awake is on. A pid is never signalled on the strength of that
//! list alone: it must belong to this user and its command line must
//! carry [`HOLDER_ARG`] ([`holders_to_stop`]), so a recycled pid or
//! another program that happened to pick the same name is left alone.
//!
//! The mode — plain, or with the screen too — is the holder's own `what`
//! in that same list, so it needs no file of its own either.

use crate::backend::InhibitBackend;
use crate::logind::LogindBackend;
use crate::types::{InhibitError, InhibitorInfo, What, WhatSet};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::time::Duration;

/// The *who* a holder gives logind, and how it is found again.
pub const HOLDER_WHO: &str = "Hyprforge keep awake";

/// The argument that makes a Hyprforge binary a holder instead of itself.
/// A program that offers keep awake checks for it first thing in `main`
/// and calls [`hold`].
pub const HOLDER_ARG: &str = "--hold-keep-awake";

/// The extra holder argument for [`Mode::MachineAndScreen`]. Not
/// `--screen`: Settings already has `--screen <name>`.
pub const HOLDER_SCREEN_ARG: &str = "--keep-screen-on";

const WHY: &str = "Keep awake is on";

/// What Keep awake blocks. Plain keep awake stops the machine sleeping and
/// leaves the screen to dim, lock and turn off: hypridle stops its
/// listeners only for a block on `idle` (`strings /usr/bin/hypridle`:
/// `:idle:` against `BlockInhibited`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Mode {
    /// `sleep`.
    #[default]
    Machine,
    /// `sleep:idle`, which is [`WhatSet::keep_awake`].
    MachineAndScreen,
}

impl Mode {
    pub fn what(self) -> WhatSet {
        match self {
            Mode::Machine => WhatSet::new([What::Sleep]),
            Mode::MachineAndScreen => WhatSet::keep_awake(),
        }
    }

    /// `MachineAndScreen` when the set names `idle`, else `Machine`, so an
    /// older caller's `WhatSet::keep_awake()` keeps the screen on as before.
    pub fn of(what: &WhatSet) -> Mode {
        if what.contains(What::Idle) {
            Mode::MachineAndScreen
        } else {
            Mode::Machine
        }
    }
}

/// The mode a holder was started in, from its own argv (after
/// [`HOLDER_ARG`]). A whole-argument match, like [`holders_to_stop`].
pub fn hold_mode(args: impl IntoIterator<Item = String>) -> Mode {
    if args.into_iter().any(|a| a == HOLDER_SCREEN_ARG) {
        Mode::MachineAndScreen
    } else {
        Mode::Machine
    }
}

/// A word of a `what` column. Private on purpose, mirroring
/// [`What::as_str`]: `types.rs` allows no `WhatSet` from a free string.
fn word(word: &str) -> Option<What> {
    Some(match word {
        "shutdown" => What::Shutdown,
        "sleep" => What::Sleep,
        "idle" => What::Idle,
        "handle-power-key" => What::HandlePowerKey,
        "handle-suspend-key" => What::HandleSuspendKey,
        "handle-hibernate-key" => What::HandleHibernateKey,
        "handle-lid-switch" => What::HandleLidSwitch,
        _ => return None,
    })
}

/// What this user's holders block, read from logind's list: the union of
/// every holder's `what`, word by word (unknown words dropped). `None`
/// when none is listed. Two holders exist only for the moment of a
/// switch, and the union is what is really blocked then. A holder whose
/// `what` has no word this crate knows reads as [`WhatSet::keep_awake`],
/// the set every older holder took.
pub fn held(inhibitors: &[InhibitorInfo], uid: u32) -> Option<WhatSet> {
    let mut any = false;
    let mut whats = Vec::new();
    for i in inhibitors.iter().filter(|i| i.who == HOLDER_WHO && i.uid == uid) {
        any = true;
        let known: Vec<What> = i.what.split(':').filter_map(word).collect();
        if known.is_empty() {
            whats.extend([What::Sleep, What::Idle]);
        } else {
            whats.extend(known);
        }
    }
    any.then(|| WhatSet::new(whats))
}

/// The holders a switch stops: those that existed when it was decided,
/// from the list read *before* the new holder was started.
///
/// Not "every holder but mine", read afterwards: two switches running at
/// once (a double click, or the tray and Settings in the same second)
/// would each find the other's new holder among "the rest", stop it, and
/// return Ok with nothing held at all. From the earlier list a holder
/// started meanwhile is never touched, and the worst case is two holders,
/// which `held` reads truthfully as their union.
fn replaced(
    before: &[InhibitorInfo],
    uid: u32,
    cmdline: impl Fn(u32) -> Option<Vec<u8>>,
) -> Vec<u32> {
    holders_to_stop(before, uid, cmdline)
}

/// How long a holder gets to show up in logind's list, or to leave it.
/// Taking an inhibit is one bus call; a holder that has not appeared in
/// this long failed to start or to take it.
const SETTLE: Duration = Duration::from_secs(3);
const POLL: Duration = Duration::from_millis(100);

/// Of these inhibitors, the pids that are this user's keep-awake holders
/// and safe to stop. `uid` is ours; `cmdline` reads a process's command
/// line, NUL-separated as `/proc/<pid>/cmdline` is, or `None` if it is
/// gone.
pub fn holders_to_stop(
    inhibitors: &[InhibitorInfo],
    uid: u32,
    cmdline: impl Fn(u32) -> Option<Vec<u8>>,
) -> Vec<u32> {
    inhibitors
        .iter()
        .filter(|i| i.who == HOLDER_WHO && i.uid == uid)
        .filter(|i| {
            cmdline(i.pid).is_some_and(|raw| raw.split(|b| *b == 0).any(|arg| arg == HOLDER_ARG.as_bytes()))
        })
        .map(|i| i.pid)
        .collect()
}

/// Whether one of these is this user's holder.
pub fn is_on(inhibitors: &[InhibitorInfo], uid: u32) -> bool {
    inhibitors.iter().any(|i| i.who == HOLDER_WHO && i.uid == uid)
}

/// Inhibitors that are not this user's keep awake and that really keep
/// the machine awake — what a screen lists under "also keeping this
/// machine awake". A `delay` lock (NetworkManager's, a browser's, even
/// hypridle's own) only postpones sleep for a few seconds and is never
/// listed; see [`InhibitorInfo::keeps_awake`].
pub fn others(inhibitors: Vec<InhibitorInfo>, uid: u32) -> Vec<InhibitorInfo> {
    inhibitors
        .into_iter()
        .filter(|i| !(i.who == HOLDER_WHO && i.uid == uid))
        .filter(InhibitorInfo::keeps_awake)
        .collect()
}

/// How a holder is started: in a transient systemd scope of its own when
/// the user has a systemd manager, directly otherwise.
///
/// A scope, because a child stays in its parent's cgroup, and the tray
/// runs as a systemd user service with the default
/// `KillMode=control-group`: restarting the tray — which
/// `./hyprforge --install` does whenever its binary changes — killed every
/// process in that cgroup, the holder with it. A new process group does
/// not leave the cgroup; `systemd-run --scope` does. `--collect` so a
/// holder that is stopped leaves no unit behind.
fn holder_command(program: &std::path::Path, mode: Mode) -> std::process::Command {
    if std::path::Path::new("/run/systemd/system").exists() && which("systemd-run") {
        let mut command = std::process::Command::new("systemd-run");
        command
            .args(["--user", "--scope", "--quiet", "--collect", "--unit"])
            .arg(unit_name())
            .arg("--")
            .arg(program)
            .arg(HOLDER_ARG);
        if mode == Mode::MachineAndScreen {
            command.arg(HOLDER_SCREEN_ARG);
        }
        command
    } else {
        let mut command = std::process::Command::new(program);
        command.arg(HOLDER_ARG);
        if mode == Mode::MachineAndScreen {
            command.arg(HOLDER_SCREEN_ARG);
        }
        command
    }
}

/// A scope name no earlier holder of this process still has. A switch
/// starts the new holder while the old one's scope is alive, and
/// `systemd-run` refuses a unit name that is taken — so the process id
/// alone, which was enough while a process started one holder, is not.
fn unit_name() -> String {
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("hyprforge-keep-awake-{}-{now}-{n}", std::process::id())
}

/// Of `old`, the pids a fresh read of the list still names as this user's
/// holders — safe to signal now, not merely when they were first read.
fn still_holders(
    old: &[u32],
    fresh: &[InhibitorInfo],
    uid: u32,
    cmdline: impl Fn(u32) -> Option<Vec<u8>>,
) -> Vec<u32> {
    let now = holders_to_stop(fresh, uid, cmdline);
    old.iter().copied().filter(|p| now.contains(p)).collect()
}

/// Whether `name` is a program on `$PATH`.
fn which(name: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(name).is_file()))
}

fn our_uid() -> u32 {
    std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(u32::MAX)
}

fn cmdline(pid: u32) -> Option<Vec<u8>> {
    std::fs::read(format!("/proc/{pid}/cmdline")).ok()
}

/// Keep awake as a detached holder process — an [`InhibitBackend`], so a
/// screen written against the trait uses it unchanged.
pub struct DetachedBackend {
    /// The program to run as the holder: the caller's own executable.
    program: PathBuf,
    /// For listing inhibitors. Connected on first use, so constructing
    /// this costs nothing on a machine where it is never asked.
    logind: tokio::sync::Mutex<Option<std::sync::Arc<LogindBackend>>>,
    /// Held across a whole `take` or `release`, so one process cannot
    /// interleave its own switches.
    switching: tokio::sync::Mutex<()>,
}

impl DetachedBackend {
    /// Holders are started as `program --hold-keep-awake`.
    pub fn new(program: PathBuf) -> DetachedBackend {
        DetachedBackend { program, logind: tokio::sync::Mutex::new(None), switching: tokio::sync::Mutex::new(()) }
    }

    /// The running executable as the holder — what every caller wants.
    pub fn this_binary() -> std::io::Result<DetachedBackend> {
        Ok(DetachedBackend::new(std::env::current_exe()?))
    }

    async fn logind(&self) -> Result<std::sync::Arc<LogindBackend>, InhibitError> {
        let mut slot = self.logind.lock().await;
        if let Some(backend) = slot.as_ref() {
            return Ok(backend.clone());
        }
        let backend = std::sync::Arc::new(LogindBackend::connect().await?);
        *slot = Some(backend.clone());
        Ok(backend)
    }

    /// Polls until keep awake reads `want`, or [`SETTLE`] passes.
    async fn settle(&self, want: bool) -> Result<bool, InhibitError> {
        let logind = self.logind().await?;
        let deadline = tokio::time::Instant::now() + SETTLE;
        loop {
            if is_on(&logind.list_inhibitors().await?, our_uid()) == want {
                return Ok(true);
            }
            if tokio::time::Instant::now() >= deadline {
                return Ok(false);
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// Polls until logind lists our holder with this pid, or [`SETTLE`]
    /// passes.
    async fn settle_listed(&self, pid: u32) -> Result<bool, InhibitError> {
        let logind = self.logind().await?;
        let deadline = tokio::time::Instant::now() + SETTLE;
        loop {
            let list = logind.list_inhibitors().await?;
            if list.iter().any(|i| i.who == HOLDER_WHO && i.uid == our_uid() && i.pid == pid) {
                return Ok(true);
            }
            if tokio::time::Instant::now() >= deadline {
                return Ok(false);
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// Polls until none of `pids` is listed, or [`SETTLE`] passes.
    async fn settle_gone(&self, pids: &[u32]) -> Result<bool, InhibitError> {
        let logind = self.logind().await?;
        let deadline = tokio::time::Instant::now() + SETTLE;
        loop {
            let list = logind.list_inhibitors().await?;
            if !list.iter().any(|i| i.who == HOLDER_WHO && i.uid == our_uid() && pids.contains(&i.pid)) {
                return Ok(true);
            }
            if tokio::time::Instant::now() >= deadline {
                return Ok(false);
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// Sends each pid SIGTERM, bounded.
    async fn stop(&self, pids: Vec<u32>) -> Result<(), InhibitError> {
        for pid in pids {
            // `output` blocks its thread for up to its timeout. On a
            // runtime thread that stalls every other task sharing it — the
            // tray's whole D-Bus side, for as long as `kill` takes — so it
            // runs where blocking is allowed.
            let stopped = tokio::task::spawn_blocking(move || {
                let mut kill = std::process::Command::new("kill");
                kill.args(["-TERM", &pid.to_string()]);
                hyprforge_process::output(&mut kill, hyprforge_process::TIMEOUT)
            })
            .await
            .map_err(std::io::Error::other)
            .and_then(|result| result);
            if let Err(e) = stopped {
                return Err(InhibitError::Refused(format!("keep awake could not be stopped: {e}")));
            }
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl InhibitBackend for DetachedBackend {
    /// Starts a holder in `what`'s mode, unless one in that mode is
    /// already running, and waits until logind lists it. A holder in the
    /// *other* mode is stopped only once the new one is listed, so there
    /// is never a moment with nothing held. `who` and `why` are ignored:
    /// the holder names itself [`HOLDER_WHO`], because that name is how it
    /// is found again.
    async fn take(&self, what: WhatSet, _who: &str, _why: &str) -> Result<(), InhibitError> {
        let _one_at_a_time = self.switching.lock().await;
        let mode = Mode::of(&what);
        // Read before anything is started: these, and only these, are the
        // holders this switch replaces. See [`replaced`].
        let before = self.logind().await?.list_inhibitors().await?;
        if held(&before, our_uid()).map(|w| Mode::of(&w)) == Some(mode) {
            return Ok(());
        }
        let old = replaced(&before, our_uid(), cmdline);
        let mut child = holder_command(&self.program, mode)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            // Its own process group: a Ctrl+C in the terminal that
            // started Settings must not take keep awake down with it.
            .process_group(0)
            .spawn()
            .map_err(|e| InhibitError::Refused(format!("keep awake could not start: {e}")))?;
        // Before the child moves into the reaper: `systemd-run --scope`
        // execs the holder in place, so this is the pid logind lists.
        let pid = child.id();
        let listed = self.settle_listed(pid).await;
        if !matches!(listed, Ok(true)) {
            // Through the handle, not by pid: a holder that appears late
            // must not be left as a stray. The old holder is untouched.
            let _ = child.kill();
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            listed?;
            return Err(InhibitError::Refused("keep awake started but never took hold".to_string()));
        }
        // Reaped when it ends, so a long-lived starter (the tray) never
        // collects zombies. The holder does not end with its starter.
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        if old.is_empty() {
            return Ok(());
        }
        // Checked by command line when the list was read, signalled
        // seconds later: a pid that died and was reused since must not be
        // sent a signal, so only those a fresh list still names.
        let fresh = self.logind().await?.list_inhibitors().await?;
        let old = still_holders(&old, &fresh, our_uid(), cmdline);
        if old.is_empty() {
            return Ok(());
        }
        self.stop(old.clone()).await?;
        if self.settle_gone(&old).await? {
            Ok(())
        } else {
            Err(InhibitError::Refused("Keep awake changed, but the earlier one is still on".to_string()))
        }
    }

    /// Stops every holder of this user's, wherever it was started from.
    async fn release(&self) -> Result<(), InhibitError> {
        let _one_at_a_time = self.switching.lock().await;
        let logind = self.logind().await?;
        let pids = holders_to_stop(&logind.list_inhibitors().await?, our_uid(), cmdline);
        self.stop(pids).await?;
        if self.settle(false).await? {
            Ok(())
        } else {
            Err(InhibitError::Refused("keep awake is still on after being stopped".to_string()))
        }
    }

    async fn held(&self) -> Result<Option<WhatSet>, InhibitError> {
        Ok(held(&self.logind().await?.list_inhibitors().await?, our_uid()))
    }

    async fn list_inhibitors(&self) -> Result<Vec<InhibitorInfo>, InhibitError> {
        self.logind().await?.list_inhibitors().await
    }
}

/// The holder itself: take the inhibit and keep it until stopped. Called
/// from `main` when [`HOLDER_ARG`] is the first argument; returns only if
/// the inhibit could not be taken.
pub async fn hold() -> Result<(), InhibitError> {
    let logind = LogindBackend::connect().await?;
    let mode = hold_mode(std::env::args().skip(2));
    logind.take(mode.what(), HOLDER_WHO, WHY).await?;
    // Stopped by SIGTERM, whose default action ends the process; the
    // kernel closes the descriptor, and logind ends the inhibit.
    std::future::pending::<()>().await;
    Ok(())
}

/// Turns keep awake on in `want`, switches its mode, or (`None`) turns it
/// off. A switch takes the new hold before the old one goes.
pub async fn set<I: InhibitBackend + ?Sized>(backend: &I, want: Option<Mode>) -> Result<(), InhibitError> {
    match want {
        Some(mode) => backend.take(mode.what(), HOLDER_WHO, WHY).await,
        None => backend.release().await,
    }
}

/// "Keep the screen on too". Switches the mode only while keep awake is on;
/// with keep awake off it does nothing and returns Ok, because a stale
/// menu row must not turn keep awake on.
pub async fn keep_screen_on<I: InhibitBackend + ?Sized>(backend: &I, on: bool) -> Result<(), InhibitError> {
    if backend.held().await?.is_none() {
        return Ok(());
    }
    let mode = if on { Mode::MachineAndScreen } else { Mode::Machine };
    backend.take(mode.what(), HOLDER_WHO, WHY).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inhibitor(who: &str, uid: u32, pid: u32) -> InhibitorInfo {
        InhibitorInfo {
            what: "sleep:idle".into(),
            who: who.into(),
            why: "x".into(),
            mode: "block".into(),
            uid,
            pid,
        }
    }

    fn holder_cmdline() -> Vec<u8> {
        b"/usr/bin/hyprforge-trayd\0--hold-keep-awake\0".to_vec()
    }

    #[test]
    fn only_this_users_holders_are_stopped() {
        let list = [inhibitor(HOLDER_WHO, 1000, 10), inhibitor(HOLDER_WHO, 1001, 11)];
        assert_eq!(holders_to_stop(&list, 1000, |_| Some(holder_cmdline())), vec![10]);
    }

    #[test]
    fn a_process_that_merely_borrowed_the_name_is_left_alone() {
        // Same name, same user — but not started as a holder: a recycled
        // pid, or someone else's program.
        let list = [inhibitor(HOLDER_WHO, 1000, 10)];
        assert!(holders_to_stop(&list, 1000, |_| Some(b"/usr/bin/firefox\0".to_vec())).is_empty());
        assert!(holders_to_stop(&list, 1000, |_| None).is_empty(), "a pid already gone");
    }

    #[test]
    fn the_flag_must_be_a_whole_argument_not_a_substring() {
        let list = [inhibitor(HOLDER_WHO, 1000, 10)];
        let sneaky = b"/bin/sh\0-c\0echo --hold-keep-awake-please\0".to_vec();
        assert!(holders_to_stop(&list, 1000, |_| Some(sneaky.clone())).is_empty());
    }

    #[test]
    fn other_holders_are_never_stopped() {
        let list = [inhibitor("NetworkManager", 0, 1), inhibitor("hypridle", 1000, 2)];
        assert!(holders_to_stop(&list, 1000, |_| Some(holder_cmdline())).is_empty());
    }

    #[test]
    fn keep_awake_is_on_when_this_users_holder_is_listed() {
        assert!(is_on(&[inhibitor(HOLDER_WHO, 1000, 10)], 1000));
        assert!(!is_on(&[inhibitor(HOLDER_WHO, 1001, 10)], 1000), "another user's is not ours");
        assert!(!is_on(&[inhibitor("hypridle", 1000, 2)], 1000));
    }

    #[test]
    fn the_holder_is_not_listed_among_the_others() {
        let list = vec![inhibitor(HOLDER_WHO, 1000, 10), inhibitor("hypridle", 1000, 2)];
        let rest = others(list, 1000);
        assert_eq!(rest.len(), 1);
        assert_eq!(rest[0].who, "hypridle");
    }

    #[test]
    fn this_machines_inhibitors_on_2026_12_01_list_nobody_as_keeping_it_awake() {
        let list = crate::backend::mock::fixtures::list_inhibitors_2026_12_01();
        assert_eq!(list.len(), 6);
        assert!(others(list, 1000).is_empty());
    }

    #[test]
    fn keep_awakes_own_holder_is_not_another_program_keeping_it_awake() {
        let list = vec![inhibitor(HOLDER_WHO, 1000, 10)];
        assert!(others(list, 1000).is_empty());
    }

    #[test]
    fn a_real_block_is_listed_beside_the_delays() {
        let mut list = crate::backend::mock::fixtures::list_inhibitors_2026_12_01();
        list.push(inhibitor("mpv", 1000, 99));
        let rest = others(list, 1000);
        assert_eq!(rest.len(), 1);
        assert_eq!(rest[0].who, "mpv");
    }

    fn row(what: &str, who: &str, uid: u32, pid: u32) -> InhibitorInfo {
        InhibitorInfo { what: what.into(), who: who.into(), why: "x".into(), mode: "block".into(), uid, pid }
    }

    #[test]
    fn plain_keep_awake_blocks_sleep_and_leaves_the_screen_to_dim_and_lock() {
        let what = Mode::default().what();
        assert_eq!(what.to_arg(), "sleep");
        assert!(!what.contains(What::Idle));
    }

    #[test]
    fn keeping_the_screen_on_too_adds_idle_and_nothing_else() {
        assert_eq!(Mode::MachineAndScreen.what(), WhatSet::keep_awake());
        assert_eq!(Mode::MachineAndScreen.what().to_arg(), "sleep:idle");
    }

    #[test]
    fn an_older_caller_asking_for_keep_awake_still_keeps_the_screen_on() {
        assert_eq!(Mode::of(&WhatSet::keep_awake()), Mode::MachineAndScreen);
        assert_eq!(Mode::of(&WhatSet::new([What::Sleep])), Mode::Machine);
    }

    #[test]
    fn the_holder_reads_its_mode_from_its_own_arguments_as_whole_words() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(hold_mode(args(&[])), Mode::Machine);
        assert_eq!(hold_mode(args(&["--keep-screen-on"])), Mode::MachineAndScreen);
        assert_eq!(hold_mode(args(&["--keep-screen-on-please"])), Mode::Machine);
    }

    #[test]
    fn a_holder_started_for_the_screen_is_still_stopped_by_release() {
        let list = [inhibitor(HOLDER_WHO, 1000, 10)];
        let raw = b"prog\0--hold-keep-awake\0--keep-screen-on\0".to_vec();
        assert_eq!(holders_to_stop(&list, 1000, |_| Some(raw.clone())), vec![10]);
    }

    #[test]
    fn what_keep_awake_holds_is_read_from_its_row_in_logind() {
        use crate::backend::mock::fixtures::{keep_awake_holder_2026_12_01, list_inhibitors_2026_12_01};
        let real = keep_awake_holder_2026_12_01();
        let mut list = list_inhibitors_2026_12_01();
        list.push(real.clone());
        assert_eq!(held(&list, 1000).map(|w| w.to_arg()), Some("sleep:idle".into()));

        let mut plain = real.clone();
        plain.what = "sleep".into();
        let mut list = list_inhibitors_2026_12_01();
        list.push(plain);
        assert_eq!(held(&list, 1000).map(|w| w.to_arg()), Some("sleep".into()));

        let mut list = list_inhibitors_2026_12_01();
        list.push(real);
        assert_eq!(held(&list, 1001), None, "another user's is not ours");
        assert_eq!(held(&list_inhibitors_2026_12_01(), 1000), None);
    }

    #[test]
    fn a_holder_whose_what_names_nothing_we_know_reads_as_the_set_older_holders_took() {
        let list = [row("something-new", HOLDER_WHO, 1000, 10)];
        assert_eq!(held(&list, 1000), Some(WhatSet::keep_awake()));
    }

    #[test]
    fn while_switching_two_holders_read_as_everything_either_blocks() {
        let list = [row("sleep", HOLDER_WHO, 1000, 10), row("sleep:idle", HOLDER_WHO, 1000, 11)];
        assert_eq!(held(&list, 1000).map(|w| w.to_arg()), Some("sleep:idle".into()));
    }

    #[test]
    fn switching_mode_stops_the_holders_that_were_there_and_no_one_elses() {
        let list = [
            row("sleep", HOLDER_WHO, 1000, 10),
            row("sleep", HOLDER_WHO, 1001, 12),
            row("sleep", "someone else", 1000, 13),
        ];
        let raw = |pid: u32| match pid {
            13 => Some(b"/usr/bin/firefox\0".to_vec()),
            _ => Some(holder_cmdline()),
        };
        assert_eq!(replaced(&list, 1000, raw), vec![10]);
    }

    #[test]
    fn a_pid_that_left_the_list_and_may_have_been_reused_is_not_signalled() {
        let fresh = [row("sleep:idle", HOLDER_WHO, 1000, 11)];
        let raw = |_| Some(holder_cmdline());
        // 10 was a holder when read; it is gone now, and its pid may be
        // someone else's. 11 is still listed.
        assert_eq!(still_holders(&[10, 11], &fresh, 1000, raw), vec![11]);
        // Listed under the pid but no longer a holder by command line.
        let fresh = [row("sleep", HOLDER_WHO, 1000, 10)];
        assert!(still_holders(&[10], &fresh, 1000, |_| Some(b"/usr/bin/firefox\0".to_vec())).is_empty());
    }

    /// Two switches at once: each reads the list before starting its own
    /// holder, so neither can see the other's as one to stop. Read after,
    /// "everyone but mine" stopped each other's and left nothing held.
    #[test]
    fn a_holder_that_appeared_while_switching_is_never_stopped_by_that_switch() {
        let before = [row("sleep", HOLDER_WHO, 1000, 10)];
        // 11 is another switch's new holder, listed only after `before`
        // was read, so it is not in what this switch stops.
        let raw = |_| Some(holder_cmdline());
        let stopped = replaced(&before, 1000, raw);
        assert_eq!(stopped, vec![10]);
        assert!(!stopped.contains(&11));
    }

    /// Records every call, so the *order* of a switch can be asserted: a
    /// switch that released first and took after would be correct in the
    /// end state and leave the machine free to sleep in between.
    #[derive(Default)]
    struct Recording {
        inner: crate::backend::mock::MockBackend,
        calls: std::sync::Mutex<Vec<String>>,
    }

    #[async_trait::async_trait]
    impl InhibitBackend for Recording {
        async fn take(&self, what: WhatSet, who: &str, why: &str) -> Result<(), InhibitError> {
            self.calls.lock().unwrap().push(format!("take {}", what.to_arg()));
            self.inner.take(what, who, why).await
        }
        async fn release(&self) -> Result<(), InhibitError> {
            self.calls.lock().unwrap().push("release".into());
            self.inner.release().await
        }
        async fn held(&self) -> Result<Option<WhatSet>, InhibitError> {
            self.inner.held().await
        }
        async fn list_inhibitors(&self) -> Result<Vec<InhibitorInfo>, InhibitError> {
            self.inner.list_inhibitors().await
        }
    }

    #[tokio::test]
    async fn switching_mode_takes_the_new_hold_and_never_releases_first() {
        let backend = Recording::default();
        set(&backend, Some(Mode::Machine)).await.unwrap();
        keep_screen_on(&backend, true).await.unwrap();
        set(&backend, Some(Mode::Machine)).await.unwrap();
        assert_eq!(
            *backend.calls.lock().unwrap(),
            ["take sleep", "take sleep:idle", "take sleep"],
            "a release in a switch is a gap in which the machine can sleep"
        );
        assert_eq!(backend.held().await.unwrap(), Some(Mode::Machine.what()));
    }

    #[tokio::test]
    async fn turning_keep_awake_on_holds_sleep_only() {
        let backend = crate::backend::mock::MockBackend::new();
        set(&backend, Some(Mode::Machine)).await.unwrap();
        assert_eq!(backend.held().await.unwrap().map(|w| w.to_arg()), Some("sleep".into()));
    }

    #[tokio::test]
    async fn the_screen_switch_does_nothing_while_keep_awake_is_off() {
        let backend = crate::backend::mock::MockBackend::new();
        keep_screen_on(&backend, true).await.unwrap();
        assert_eq!(backend.held().await.unwrap(), None);
        assert_eq!(*backend.takes.lock().unwrap(), 0);
    }

    #[tokio::test]
    async fn the_screen_switch_changes_what_is_held_without_turning_keep_awake_off() {
        let backend = crate::backend::mock::MockBackend::new();
        set(&backend, Some(Mode::Machine)).await.unwrap();
        keep_screen_on(&backend, true).await.unwrap();
        assert_eq!(backend.held().await.unwrap().map(|w| w.to_arg()), Some("sleep:idle".into()));
        keep_screen_on(&backend, false).await.unwrap();
        assert_eq!(backend.held().await.unwrap().map(|w| w.to_arg()), Some("sleep".into()));
    }

    #[tokio::test]
    async fn turning_keep_awake_off_ends_the_screen_too() {
        let backend = crate::backend::mock::MockBackend::new();
        set(&backend, Some(Mode::MachineAndScreen)).await.unwrap();
        set(&backend, None).await.unwrap();
        assert_eq!(backend.held().await.unwrap(), None);
    }
}
