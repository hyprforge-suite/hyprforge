//! The boundary between this crate's logic and `systemd-logind`.
//!
//! Exactly the arrangement `hyprforge-network` uses for NetworkManager,
//! and for the same reason: the machine running tier 1 has a guaranteed
//! logind (it is part of systemd), but no test may actually hold a
//! system-wide inhibit while it runs unattended, so the seam has to exist
//! before the D-Bus client does.
//!
//! # The one fact this whole module exists to respect
//!
//! An inhibit lasts exactly as long as the file descriptor `Inhibit`
//! returns stays open. A backend that returns `Ok(())` from
//! [`InhibitBackend::take`] and then drops that descriptor has inhibited
//! nothing — and nothing anywhere reports an error when that happens, the
//! machine just sleeps. So the descriptor is not a return value here at
//! all: it is state the backend holds for as long as the caller wants to
//! stay awake, released only by [`InhibitBackend::release`] or by the
//! backend itself going away.

use crate::types::{
    BatteryError, BatteryHealth, BatteryInfo, HistoryPoint, HoldCookie, InhibitError, InhibitorInfo, MachineAction,
    MachineError, Permission, PowerProfile, ProfileError, ProfileHold, WhatSet,
};

#[async_trait::async_trait]
pub trait InhibitBackend: Send + Sync {
    /// Takes an inhibit covering `what`, holding it internally.
    ///
    /// - Holding exactly this set: a no-op — not an error, and not a
    ///   second file descriptor. The "keep awake" toggle this crate is for
    ///   has one state, and a second lock on top of the first would only
    ///   make releasing it take two closes.
    /// - Holding a *different* set: the new hold is taken first and the
    ///   old one let go after, so there is never a moment with nothing
    ///   held in which the machine could sleep.
    /// - Holding nothing: take it.
    async fn take(&self, what: WhatSet, who: &str, why: &str) -> Result<(), InhibitError>;

    /// Releases the inhibit this backend holds, if any.
    ///
    /// A no-op, not an error, when nothing is held — a "keep awake"
    /// toggle turned off twice is not a bug report.
    async fn release(&self) -> Result<(), InhibitError>;

    /// What this backend currently holds, if anything.
    async fn held(&self) -> Result<Option<WhatSet>, InhibitError>;

    /// Everyone else — every other process — currently holding an
    /// inhibit, as logind reports it. Read-only: this never takes or
    /// releases anything on another process's behalf.
    async fn list_inhibitors(&self) -> Result<Vec<InhibitorInfo>, InhibitError>;
}

/// The boundary between this crate's logic and UPower.
///
/// A separate trait from [`InhibitBackend`], not a method added to it:
/// UPower and `systemd-logind` are different daemons with independent
/// lifetimes — one can be down while the other answers fine — and a
/// caller asking "what's the battery doing" has no need to also depend on
/// logind being reachable, or vice versa.
#[async_trait::async_trait]
pub trait BatteryBackend: Send + Sync {
    /// `Ok(None)` when this machine has no system battery — a desktop
    /// with only `AC` is a normal machine, not a failure. `Err(..)` is
    /// reserved for UPower itself not answering; the two must never be
    /// confused, which is the whole reason this returns an `Option`
    /// inside a `Result` rather than an empty/default `BatteryInfo`.
    async fn battery(&self) -> Result<Option<BatteryInfo>, BatteryError>;

    /// How worn the battery is. `Ok(None)` when there is no system
    /// battery, or it does not report its capacity — "not known" and never
    /// a made-up 100%. `Err(..)` is UPower not answering.
    ///
    /// The default says "not known": a backend written before this method
    /// existed keeps compiling and keeps saying nothing.
    async fn health(&self) -> Result<Option<BatteryHealth>, BatteryError> {
        Ok(None)
    }

    /// The battery's charge over the last `span`, at most `points`
    /// samples, oldest first. An empty list means the machine has no
    /// battery or UPower has recorded nothing yet; a failure is `Err`, so
    /// the two are never the same on screen. Both arguments are capped
    /// ([`crate::upower::MAX_HISTORY_POINTS`], [`crate::upower::MAX_HISTORY_SPAN`]).
    ///
    /// The default is an empty history, for the same reason as
    /// [`BatteryBackend::health`].
    async fn history(
        &self,
        span: std::time::Duration,
        points: u32,
    ) -> Result<Vec<HistoryPoint>, BatteryError> {
        let _ = (span, points);
        Ok(Vec::new())
    }
}

/// The boundary between this crate's logic and `power-profiles-daemon`.
///
/// Also its own trait, for the same reason [`BatteryBackend`] is: this is
/// a third daemon, independent of both `systemd-logind` and UPower.
#[async_trait::async_trait]
pub trait PowerProfilesBackend: Send + Sync {
    /// The profiles this machine can be switched between — normally all
    /// three, but read rather than assumed, since a machine could in
    /// principle offer fewer.
    async fn profiles(&self) -> Result<Vec<PowerProfile>, ProfileError>;

    async fn active_profile(&self) -> Result<PowerProfile, ProfileError>;

    /// Changes the active profile. A write, and the one call in this
    /// crate a live test must never make — see the doc comment on
    /// `tests/live_power_profiles.rs`.
    async fn set_active_profile(&self, profile: PowerProfile) -> Result<(), ProfileError>;

    /// Who holds a profile now. Read-only.
    ///
    /// The three methods that follow have default bodies so a backend
    /// written before holds existed (Settings has one) keeps compiling:
    /// one that cannot hold says so, and never pretends there are none.
    async fn holds(&self) -> Result<Vec<ProfileHold>, ProfileError> {
        Err(ProfileError::Refused(
            "this backend can't list profile holds".into(),
        ))
    }

    /// Holds `profile` (Performance or PowerSaver only; the daemon refuses
    /// Balanced) for as long as this backend's connection lives, or until
    /// it is released or the person picks a mode by hand. A write; no test
    /// may call it on the real daemon.
    async fn hold_profile(
        &self,
        _profile: PowerProfile,
        _reason: &str,
        _application_id: &str,
    ) -> Result<HoldCookie, ProfileError> {
        Err(ProfileError::Refused(
            "this backend can't hold a profile".into(),
        ))
    }

    /// Lets go of a hold this backend took. A write, like
    /// [`PowerProfilesBackend::hold_profile`].
    async fn release_profile(&self, _cookie: HoldCookie) -> Result<(), ProfileError> {
        Err(ProfileError::Refused(
            "this backend can't hold a profile".into(),
        ))
    }
}

/// The boundary between this crate's logic and logind's power verbs:
/// restarting, shutting down, suspending, hibernating.
///
/// Its own trait, not methods on [`InhibitBackend`]: a lock or login screen
/// asks only this, and has no use for holding a file descriptor.
#[async_trait::async_trait]
pub trait MachineBackend: Send + Sync {
    /// Whether this caller may take `action` — logind's own answer, kept
    /// as one of its seven words.
    async fn can(&self, action: MachineAction) -> Result<Permission, MachineError>;

    /// Asks logind to do it, `interactive = false`. The one call no test
    /// may make against the real logind.
    async fn perform(&self, action: MachineAction) -> Result<(), MachineError>;

    /// Our own session's `Class` ("user", "greeter", "lock-screen", ...),
    /// via `GetSession("auto")`, falling back to `GetSessionByPID(own pid)`.
    async fn session_class(&self) -> Result<String, MachineError>;
}

// The settings/tray code that drives the "keep awake" toggle is generic
// over `InhibitBackend` so its own tests can use this instead of a real
// D-Bus connection. That means the mock has to compile as ordinary
// (non-test) code under this crate's `mock` feature, not just under
// `#[cfg(test)]` inside this one — see `hyprforge-network::backend::mock`
// for the same arrangement.
#[cfg(any(test, feature = "mock"))]
pub mod mock {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// Real answers from a real logind, for tests that must not be built
    /// from memory of what the bus returns.
    pub mod fixtures {
        use crate::types::InhibitorInfo;

        /// `busctl call org.freedesktop.login1 /org/freedesktop/login1
        /// org.freedesktop.login1.Manager ListInhibitors`, read on
        /// 2026-12-01 (what, who, why, mode, uid, pid). All six are
        /// `delay`; none is `block` and none names `idle`.
        pub const LIST_INHIBITORS_2026_12_01: [(&str, &str, &str, &str, u32, u32); 6] = [
            ("sleep", "NetworkManager", "NetworkManager needs to turn off networks", "delay", 0, 755),
            ("sleep", "claude-desktop", "Application cleanup before suspend", "delay", 1000, 46915),
            ("sleep", "UPower", "Pause device polling", "delay", 0, 2592),
            ("shutdown", "Google Chrome", "Saving browser state", "delay", 1000, 3424),
            (
                "sleep",
                "hypridle",
                "Hypridle wants to delay sleep until it's before_sleep handling is done.",
                "delay",
                1000,
                2237,
            ),
            ("sleep", "Realtime Kit", "Demote realtime scheduling and stop canary.", "delay", 0, 1102),
        ];

        /// This user's own keep awake holder as `ListInhibitors` listed it
        /// on 2026-12-01 (what, who, why, mode, uid, pid), started by an
        /// older tray: it blocks `sleep:idle`.
        pub const KEEP_AWAKE_HOLDER_2026_12_01: (&str, &str, &str, &str, u32, u32) =
            ("sleep:idle", "Hyprforge keep awake", "Keep awake is on", "block", 1000, 931789);

        /// That holder's `/proc/<pid>/cmdline`, read the same day.
        pub const KEEP_AWAKE_HOLDER_CMDLINE_2026_12_01: &[u8] =
            b"/usr/local/bin/hyprforge-trayd\0--hold-keep-awake\0";

        /// [`KEEP_AWAKE_HOLDER_2026_12_01`] as `list_inhibitors` returns it.
        pub fn keep_awake_holder_2026_12_01() -> InhibitorInfo {
            let (what, who, why, mode, uid, pid) = KEEP_AWAKE_HOLDER_2026_12_01;
            InhibitorInfo {
                what: what.into(),
                who: who.into(),
                why: why.into(),
                mode: mode.into(),
                uid,
                pid,
            }
        }

        /// [`LIST_INHIBITORS_2026_12_01`] as `list_inhibitors` returns it.
        pub fn list_inhibitors_2026_12_01() -> Vec<InhibitorInfo> {
            LIST_INHIBITORS_2026_12_01
                .iter()
                .map(|&(what, who, why, mode, uid, pid)| InhibitorInfo {
                    what: what.into(),
                    who: who.into(),
                    why: why.into(),
                    mode: mode.into(),
                    uid,
                    pid,
                })
                .collect()
        }
    }

    /// A logind that does what the test says.
    #[derive(Default)]
    pub struct MockBackend {
        held: Mutex<Option<WhatSet>>,
        /// Set to make every call fail, for the "logind isn't there" path.
        pub unavailable: Mutex<bool>,
        /// What `list_inhibitors` reports — other processes' locks, not
        /// this backend's own.
        pub others: Mutex<Vec<InhibitorInfo>>,
        /// How many times `take` actually opened a new lock, as opposed
        /// to finding one already held. A test asserting the first
        /// handle was not lost checks this stays at 1 across repeated
        /// calls.
        pub takes: Mutex<usize>,
    }

    impl MockBackend {
        pub fn new() -> Self {
            Self::default()
        }

        fn guard(&self) -> Result<(), InhibitError> {
            if *self.unavailable.lock().unwrap() {
                return Err(InhibitError::Unavailable);
            }
            Ok(())
        }
    }

    #[async_trait::async_trait]
    impl InhibitBackend for MockBackend {
        async fn take(&self, what: WhatSet, _who: &str, _why: &str) -> Result<(), InhibitError> {
            self.guard()?;
            let mut held = self.held.lock().unwrap();
            if held.as_ref() == Some(&what) {
                // The same set again: this must not open a second lock,
                // because replacing one with itself is exactly the "drop
                // the fd, lose the inhibit" bug this module exists to
                // prevent.
                return Ok(());
            }
            // A different set replaces it. The real backends take the new
            // hold before letting the old go; here the swap is one step.
            *held = Some(what);
            *self.takes.lock().unwrap() += 1;
            Ok(())
        }

        async fn release(&self) -> Result<(), InhibitError> {
            self.guard()?;
            *self.held.lock().unwrap() = None;
            Ok(())
        }

        async fn held(&self) -> Result<Option<WhatSet>, InhibitError> {
            self.guard()?;
            Ok(self.held.lock().unwrap().clone())
        }

        async fn list_inhibitors(&self) -> Result<Vec<InhibitorInfo>, InhibitError> {
            self.guard()?;
            Ok(self.others.lock().unwrap().clone())
        }
    }

    /// A logind's power verbs that does what the test says, and never
    /// switches anything off.
    #[derive(Default)]
    pub struct MockMachine {
        /// What `can` answers. An action with no entry is answered with
        /// `Refused` (logind answered, just not usefully), so a test can
        /// tell it apart from `error`, which is "logind is not there".
        pub answers: Mutex<HashMap<MachineAction, Permission>>,
        /// Set to make every call fail with this.
        pub error: Mutex<Option<MachineError>>,
        /// How many times `can` was asked.
        pub asked: Mutex<usize>,
        /// Every action `perform` was asked to carry out.
        pub performed: Mutex<Vec<MachineAction>>,
        /// What `session_class` answers; `None` is `Unavailable`.
        pub class: Mutex<Option<String>>,
    }

    impl MockMachine {
        pub fn new() -> Self {
            Self::default()
        }

        fn guard(&self) -> Result<(), MachineError> {
            match self.error.lock().unwrap().clone() {
                Some(e) => Err(e),
                None => Ok(()),
            }
        }
    }

    #[async_trait::async_trait]
    impl MachineBackend for MockMachine {
        async fn can(&self, action: MachineAction) -> Result<Permission, MachineError> {
            *self.asked.lock().unwrap() += 1;
            self.guard()?;
            self.answers.lock().unwrap().get(&action).cloned().ok_or_else(|| {
                MachineError::Refused(format!("no answer set for {}", action.can_method()))
            })
        }

        async fn perform(&self, action: MachineAction) -> Result<(), MachineError> {
            self.guard()?;
            self.performed.lock().unwrap().push(action);
            Ok(())
        }

        async fn session_class(&self) -> Result<String, MachineError> {
            self.guard()?;
            self.class.lock().unwrap().clone().ok_or(MachineError::Unavailable)
        }
    }

    /// A UPower that does what the test says.
    #[derive(Default)]
    pub struct BatteryMockBackend {
        pub battery: Mutex<Option<BatteryInfo>>,
        /// Set to make every call fail, for the "UPower isn't there"
        /// path — kept entirely separate from `battery` being `None`,
        /// which means "no battery on this machine".
        pub unavailable: Mutex<bool>,
        /// What `health` answers; `None` is "no battery, or it does not
        /// say".
        pub health: Mutex<Option<BatteryHealth>>,
        /// What `history` answers, oldest first.
        pub history: Mutex<Vec<HistoryPoint>>,
    }

    impl BatteryMockBackend {
        pub fn new() -> Self {
            Self::default()
        }

        fn guard(&self) -> Result<(), BatteryError> {
            if *self.unavailable.lock().unwrap() {
                return Err(BatteryError::Unavailable);
            }
            Ok(())
        }
    }

    #[async_trait::async_trait]
    impl BatteryBackend for BatteryMockBackend {
        async fn battery(&self) -> Result<Option<BatteryInfo>, BatteryError> {
            self.guard()?;
            Ok(*self.battery.lock().unwrap())
        }

        async fn health(&self) -> Result<Option<BatteryHealth>, BatteryError> {
            self.guard()?;
            Ok(*self.health.lock().unwrap())
        }

        async fn history(
            &self,
            _span: std::time::Duration,
            _points: u32,
        ) -> Result<Vec<HistoryPoint>, BatteryError> {
            self.guard()?;
            Ok(self.history.lock().unwrap().clone())
        }
    }

    /// A `power-profiles-daemon` that does what the test says.
    #[derive(Default)]
    pub struct PowerProfilesMockBackend {
        pub profiles: Mutex<Vec<PowerProfile>>,
        pub active: Mutex<Option<PowerProfile>>,
        /// Set to make every call fail, for the "daemon isn't there"
        /// path.
        pub unavailable: Mutex<bool>,
        /// Every profile `set_active_profile` was actually asked to
        /// switch to — a test asserting the live tier never writes reads
        /// this on the real backend's mock stand-in, not the daemon.
        pub set_calls: Mutex<Vec<PowerProfile>>,
        /// Every hold taken and not yet released, with its cookie. One
        /// list, so a release finds exactly its own row even when two
        /// applications hold the same profile for the same reason.
        pub held: Mutex<Vec<(HoldCookie, ProfileHold)>>,
        /// Cookies the daemon cancelled because the person chose a mode
        /// by hand: what each holder would be told by `ProfileReleased`.
        pub released: Mutex<Vec<HoldCookie>>,
        /// The last cookie handed out; the next is one more.
        pub next_cookie: Mutex<u32>,
    }

    impl PowerProfilesMockBackend {
        pub fn new() -> Self {
            Self::default()
        }

        /// The usual case: all three profiles offered, one active.
        pub fn with_active(active: PowerProfile) -> Self {
            let backend = Self::new();
            *backend.profiles.lock().unwrap() = vec![
                PowerProfile::PowerSaver,
                PowerProfile::Balanced,
                PowerProfile::Performance,
            ];
            *backend.active.lock().unwrap() = Some(active);
            backend
        }

        /// Plays the person choosing a mode by hand. The daemon documents
        /// that holds "will be automatically canceled if the user manually
        /// switches to another profile" — every one of them, not just one.
        /// The cancelled cookies are recorded in `released`.
        pub fn release_by_user(&self) {
            let mut held = self.held.lock().unwrap();
            self.released
                .lock()
                .unwrap()
                .extend(held.drain(..).map(|(cookie, _)| cookie));
        }

        fn guard(&self) -> Result<(), ProfileError> {
            if *self.unavailable.lock().unwrap() {
                return Err(ProfileError::Unavailable);
            }
            Ok(())
        }
    }

    #[async_trait::async_trait]
    impl PowerProfilesBackend for PowerProfilesMockBackend {
        async fn profiles(&self) -> Result<Vec<PowerProfile>, ProfileError> {
            self.guard()?;
            Ok(self.profiles.lock().unwrap().clone())
        }

        async fn active_profile(&self) -> Result<PowerProfile, ProfileError> {
            self.guard()?;
            self.active
                .lock()
                .unwrap()
                .ok_or_else(|| ProfileError::Refused("no active profile set".to_string()))
        }

        async fn set_active_profile(&self, profile: PowerProfile) -> Result<(), ProfileError> {
            self.guard()?;
            self.set_calls.lock().unwrap().push(profile);
            *self.active.lock().unwrap() = Some(profile);
            self.release_by_user();
            Ok(())
        }

        async fn holds(&self) -> Result<Vec<ProfileHold>, ProfileError> {
            self.guard()?;
            Ok(self.held.lock().unwrap().iter().map(|(_, hold)| hold.clone()).collect())
        }

        async fn hold_profile(
            &self,
            profile: PowerProfile,
            reason: &str,
            application_id: &str,
        ) -> Result<HoldCookie, ProfileError> {
            self.guard()?;
            // The daemon's own rule, kept so a test cannot lean on a hold
            // the real one would refuse.
            if profile == PowerProfile::Balanced {
                return Err(ProfileError::Refused(
                    "only power-saver and performance can be held".to_string(),
                ));
            }
            let cookie = {
                let mut next = self.next_cookie.lock().unwrap();
                *next += 1;
                HoldCookie(*next)
            };
            self.held.lock().unwrap().push((
                cookie,
                ProfileHold {
                    profile,
                    reason: reason.to_string(),
                    application_id: application_id.to_string(),
                },
            ));
            Ok(cookie)
        }

        async fn release_profile(&self, cookie: HoldCookie) -> Result<(), ProfileError> {
            self.guard()?;
            let mut held = self.held.lock().unwrap();
            let Some(at) = held.iter().position(|(c, _)| *c == cookie) else {
                return Err(ProfileError::Refused(format!(
                    "no hold with cookie {} to release",
                    cookie.0
                )));
            };
            held.remove(at);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mock::MockBackend;
    use super::*;
    use crate::types::What;

    #[tokio::test]
    async fn taking_a_different_set_replaces_the_one_held_and_the_same_set_does_not() {
        let backend = MockBackend::new();
        backend.take(WhatSet::new([What::Sleep]), "hyprforge", "x").await.unwrap();
        backend.take(WhatSet::keep_awake(), "hyprforge", "x").await.unwrap();
        assert_eq!(backend.held().await.unwrap(), Some(WhatSet::keep_awake()));
        assert_eq!(*backend.takes.lock().unwrap(), 2);
        backend.take(WhatSet::keep_awake(), "hyprforge", "x").await.unwrap();
        assert_eq!(*backend.takes.lock().unwrap(), 2);
    }

    #[tokio::test]
    async fn taking_the_same_set_twice_opens_one_lock_not_two() {
        let backend = MockBackend::new();
        backend.take(WhatSet::keep_awake(), "hyprforge", "keep awake").await.unwrap();
        backend.take(WhatSet::keep_awake(), "hyprforge", "a second request").await.unwrap();

        // Only one lock was ever actually opened — the second `take`
        // found the same set already held and left it alone, rather than
        // taking a second descriptor. (A *different* set replaces it; see
        // the next test.)
        assert_eq!(*backend.takes.lock().unwrap(), 1);
        assert_eq!(backend.held().await.unwrap(), Some(WhatSet::keep_awake()));
    }

    #[tokio::test]
    async fn releasing_an_inhibit_that_was_never_taken_is_a_no_op_not_an_error() {
        let backend = MockBackend::new();
        assert!(backend.held().await.unwrap().is_none());
        backend.release().await.expect("releasing nothing is not an error");
        assert!(backend.held().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn taking_then_releasing_leaves_nothing_held() {
        let backend = MockBackend::new();
        backend.take(WhatSet::keep_awake(), "hyprforge", "keep awake").await.unwrap();
        assert!(backend.held().await.unwrap().is_some());
        backend.release().await.unwrap();
        assert!(backend.held().await.unwrap().is_none());
    }

    /// The distinction this crate exists to keep, exercised through the
    /// trait rather than just the error type: a daemon that is not there
    /// must fail every call, not report an empty inhibitor list.
    #[tokio::test]
    async fn an_unavailable_logind_is_an_error_on_every_call_not_an_empty_list() {
        let backend = MockBackend::new();
        *backend.unavailable.lock().unwrap() = true;

        assert!(matches!(backend.held().await, Err(InhibitError::Unavailable)));
        assert!(matches!(
            backend.list_inhibitors().await,
            Err(InhibitError::Unavailable)
        ));
        assert!(matches!(
            backend.take(WhatSet::keep_awake(), "hyprforge", "why").await,
            Err(InhibitError::Unavailable)
        ));
    }

    #[tokio::test]
    async fn list_inhibitors_reports_other_holders_without_touching_our_own_state() {
        let backend = MockBackend::new();
        *backend.others.lock().unwrap() = vec![InhibitorInfo {
            what: "sleep:handle-lid-switch".to_string(),
            who: "systemd-inhibit".to_string(),
            why: "working".to_string(),
            mode: "block".to_string(),
            uid: 1000,
            pid: 4242,
        }];

        let others = backend.list_inhibitors().await.unwrap();
        assert_eq!(others.len(), 1);
        assert_eq!(others[0].why, "working");
        // Reading who else holds a lock must not be mistaken for holding
        // one ourselves.
        assert!(backend.held().await.unwrap().is_none());
    }

    // --- BatteryBackend --------------------------------------------------

    use super::mock::{BatteryMockBackend, PowerProfilesMockBackend};
    use crate::types::{BatteryHealth, BatteryState, HistoryPoint};

    /// A backend written before `health` and `history` existed: it
    /// implements `battery` and nothing else, which is what a pinned
    /// component's own implementation looks like.
    struct BatteryOnlyBackend;

    #[async_trait::async_trait]
    impl BatteryBackend for BatteryOnlyBackend {
        async fn battery(&self) -> Result<Option<BatteryInfo>, BatteryError> {
            Ok(None)
        }
    }

    #[tokio::test]
    async fn a_machine_with_no_battery_has_no_health_and_no_history_and_that_is_not_an_error() {
        let day = std::time::Duration::from_secs(86_400);
        // The defaults a backend gets for free, and the mock with nothing set.
        assert_eq!(BatteryOnlyBackend.health().await.unwrap(), None);
        assert!(BatteryOnlyBackend.history(day, 96).await.unwrap().is_empty());
        let mock = BatteryMockBackend::new();
        assert_eq!(mock.health().await.unwrap(), None);
        assert!(mock.history(day, 96).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn an_unavailable_upower_fails_health_and_history_rather_than_reporting_none() {
        let backend = BatteryMockBackend::new();
        *backend.unavailable.lock().unwrap() = true;
        assert!(matches!(backend.health().await, Err(BatteryError::Unavailable)));
        assert!(matches!(
            backend.history(std::time::Duration::from_secs(60), 1).await,
            Err(BatteryError::Unavailable)
        ));
    }

    #[tokio::test]
    async fn the_mock_hands_back_the_health_and_history_it_was_given() {
        let backend = BatteryMockBackend::new();
        let health = BatteryHealth { capacity_percent: 86, charge_cycles: Some(207) };
        let point = HistoryPoint {
            at: std::time::UNIX_EPOCH,
            percent: Some(50.0),
            state: BatteryState::Charging,
        };
        *backend.health.lock().unwrap() = Some(health);
        *backend.history.lock().unwrap() = vec![point];
        assert_eq!(backend.health().await.unwrap(), Some(health));
        assert_eq!(
            backend.history(std::time::Duration::from_secs(60), 1).await.unwrap(),
            vec![point]
        );
    }

    #[tokio::test]
    async fn a_machine_with_no_battery_is_not_confused_with_upower_being_down() {
        let backend = BatteryMockBackend::new();
        // Nothing set: this is the "desktop, no battery" case, and it
        // must read as `Ok(None)`, not as an error.
        assert_eq!(backend.battery().await.unwrap(), None);
    }

    #[tokio::test]
    async fn an_unavailable_upower_is_an_error_not_a_missing_battery() {
        let backend = BatteryMockBackend::new();
        *backend.unavailable.lock().unwrap() = true;
        assert!(matches!(backend.battery().await, Err(BatteryError::Unavailable)));
    }

    #[tokio::test]
    async fn a_present_battery_is_reported_as_read() {
        let info = BatteryInfo {
            percentage: 90,
            state: BatteryState::FullyCharged,
            time_to_empty: None,
            time_to_full: None,
        };
        let backend = BatteryMockBackend::new();
        *backend.battery.lock().unwrap() = Some(info);
        assert_eq!(backend.battery().await.unwrap(), Some(info));
    }

    // --- PowerProfilesBackend --------------------------------------------

    #[tokio::test]
    async fn an_unavailable_power_profiles_daemon_is_an_error_on_every_call() {
        let backend = PowerProfilesMockBackend::new();
        *backend.unavailable.lock().unwrap() = true;
        assert!(matches!(backend.profiles().await, Err(ProfileError::Unavailable)));
        assert!(matches!(backend.active_profile().await, Err(ProfileError::Unavailable)));
        assert!(matches!(
            backend.set_active_profile(PowerProfile::Balanced).await,
            Err(ProfileError::Unavailable)
        ));
    }

    #[tokio::test]
    async fn the_active_profile_is_always_one_of_the_offered_profiles() {
        let backend = PowerProfilesMockBackend::with_active(PowerProfile::Performance);
        let offered = backend.profiles().await.unwrap();
        let active = backend.active_profile().await.unwrap();
        assert!(offered.contains(&active));
    }

    #[tokio::test]
    async fn setting_the_active_profile_changes_what_is_read_back() {
        let backend = PowerProfilesMockBackend::with_active(PowerProfile::Balanced);
        backend.set_active_profile(PowerProfile::PowerSaver).await.unwrap();
        assert_eq!(backend.active_profile().await.unwrap(), PowerProfile::PowerSaver);
        assert_eq!(*backend.set_calls.lock().unwrap(), vec![PowerProfile::PowerSaver]);
    }

    /// A backend written before holds existed: only the three old methods.
    /// This is what keeps Settings' own impl compiling.
    struct OldBackend;

    #[async_trait::async_trait]
    impl PowerProfilesBackend for OldBackend {
        async fn profiles(&self) -> Result<Vec<PowerProfile>, ProfileError> {
            Ok(vec![])
        }
        async fn active_profile(&self) -> Result<PowerProfile, ProfileError> {
            Ok(PowerProfile::Balanced)
        }
        async fn set_active_profile(&self, _: PowerProfile) -> Result<(), ProfileError> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn a_backend_that_cannot_hold_says_so_instead_of_pretending() {
        let backend = OldBackend;
        assert!(matches!(
            backend.holds().await,
            Err(ProfileError::Refused(_))
        ));
        assert!(matches!(
            backend
                .hold_profile(PowerProfile::Performance, "r", "a")
                .await,
            Err(ProfileError::Refused(_))
        ));
        assert!(matches!(
            backend.release_profile(HoldCookie(1)).await,
            Err(ProfileError::Refused(_))
        ));
    }

    #[tokio::test]
    async fn the_mock_lists_what_was_held_and_forgets_it_on_release() {
        let backend = PowerProfilesMockBackend::with_active(PowerProfile::Balanced);
        assert!(backend.holds().await.unwrap().is_empty());
        let cookie = backend
            .hold_profile(
                PowerProfile::Performance,
                "A game is running",
                "hyprforge-powerd",
            )
            .await
            .unwrap();
        assert_eq!(
            backend.holds().await.unwrap(),
            vec![ProfileHold {
                profile: PowerProfile::Performance,
                reason: "A game is running".into(),
                application_id: "hyprforge-powerd".into(),
            }]
        );
        backend.release_profile(cookie).await.unwrap();
        assert!(backend.holds().await.unwrap().is_empty());
        assert!(
            backend.release_profile(cookie).await.is_err(),
            "a cookie can be released once"
        );
    }

    #[tokio::test]
    async fn balanced_cannot_be_held_as_in_the_real_daemon() {
        let backend = PowerProfilesMockBackend::with_active(PowerProfile::Balanced);
        assert!(backend
            .hold_profile(PowerProfile::Balanced, "r", "a")
            .await
            .is_err());
        assert!(backend.holds().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_person_changing_the_mode_cancels_every_hold_as_ppd_does() {
        let backend = PowerProfilesMockBackend::with_active(PowerProfile::Balanced);
        let first = backend
            .hold_profile(PowerProfile::Performance, "one", "a")
            .await
            .unwrap();
        let second = backend
            .hold_profile(PowerProfile::PowerSaver, "two", "a")
            .await
            .unwrap();
        assert_ne!(first, second);
        backend
            .set_active_profile(PowerProfile::Balanced)
            .await
            .unwrap();
        assert!(backend.holds().await.unwrap().is_empty());
        assert_eq!(*backend.released.lock().unwrap(), vec![first, second]);
    }

    #[tokio::test]
    async fn releasing_one_hold_leaves_another_app_holding_the_same_profile_for_the_same_reason() {
        let backend = PowerProfilesMockBackend::with_active(PowerProfile::Balanced);
        let ours = backend
            .hold_profile(PowerProfile::Performance, "same", "ours")
            .await
            .unwrap();
        backend
            .hold_profile(PowerProfile::Performance, "same", "theirs")
            .await
            .unwrap();
        backend.release_profile(ours).await.unwrap();
        let left = backend.holds().await.unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].application_id, "theirs");
        assert!(
            backend.released.lock().unwrap().is_empty(),
            "our own release is not the person's"
        );
    }
}
