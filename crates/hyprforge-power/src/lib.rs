//! Keeping the machine awake, restarting and shutting it down, what the
//! battery is doing, and which power profile is active — over
//! `systemd-logind`, UPower and `power-profiles-daemon`.
//!
//! All three are already daemons, so this crate is a client and never a
//! second one — the same choice `hyprforge-network` and
//! `hyprforge-bluetooth` made for NetworkManager and BlueZ. They are also
//! three *independent* daemons, so each gets its own backend trait
//! ([`backend::InhibitBackend`], [`backend::BatteryBackend`],
//! [`backend::PowerProfilesBackend`]) rather than one trait with three
//! kinds of methods on it: one can be down while the others answer fine,
//! and nothing above the trait should have to depend on a daemon it never
//! asked about.
//!
//! Each trait has a real implementation and a mock. The logic above that
//! line — what "keep awake" means as a [`types::WhatSet`], whether a
//! battery reading counts as low, which duration applies to which state,
//! whether a profile name is one of the three the daemon has ever
//! documented — is testable on a machine with none of these three
//! reachable, which is every machine this project's tier 1 runs on.
//!
//! # Restarting and shutting down
//!
//! [`backend::MachineBackend`] asks logind whether this caller may reboot,
//! power off, suspend or hibernate, and does it. A lock or login screen
//! offers an action only when logind answers `yes` — see
//! [`machine::allowed`] — because nobody there can answer a prompt, and a
//! logind that is not answering offers nothing rather than an error.
//!
//! # What does not live here
//!
//! The tray items and Settings screens that show and drive all of this.
//! Those are wired up against this crate separately; this crate is the
//! backend only.
//!
//! # The one fact `InhibitBackend` follows from
//!
//! `Inhibit` hands back a file descriptor, and the inhibit lasts exactly
//! as long as that descriptor is open. Dropping it releases the inhibit
//! silently — nothing on the bus reports an error, the machine simply
//! sleeps. [`backend::InhibitBackend`]'s doc comment explains how this
//! shapes the trait; [`logind::LogindBackend`] is where the descriptor is
//! actually held.
//!
//! Which process holds it decides how long keep awake lasts. Held by the
//! Settings window it ended when the window closed, and held by the tray
//! daemon it ended whenever the daemon restarted — "keep awake does
//! nothing", with nothing anywhere saying why. [`keep_awake`] gives the
//! descriptor a process of its own, found again through logind's own list
//! of inhibitors, so it lasts until it is turned off and every program
//! that shows it agrees whether it is on. Which mode it is in — plain,
//! which only stops sleep, or with the screen too — is the holder's own
//! `what` in that list, read back by `keep_awake::held`.
//!
//! # The one fact the battery and profile backends follow from
//!
//! A daemon that is not running is never allowed to look like a specific,
//! plausible answer: not an empty inhibitor list, not "no battery
//! present", not a made-up active profile. Each of
//! [`types::InhibitError`], [`types::BatteryError`] and
//! [`types::ProfileError`] keeps an `Unavailable` variant exactly so that
//! distinction survives all the way to a screen. The other side of it is
//! named too: a machine can genuinely have no battery
//! ([`backend::BatteryBackend::battery`] returning `Ok(None)`), and that
//! is a normal machine, not an error.
//!
//! # The battery's health and history
//!
//! [`backend::BatteryBackend`] also answers `health` (what the battery holds
//! now as a whole percent of when it was new, and its charge cycles) and
//! `history` (the charge over a span, oldest first, with the stretches the
//! machine was asleep kept as gaps rather than 0%). Both have default bodies
//! that say "not known", so a backend written before them still compiles.

pub mod backend;
#[cfg(feature = "config")]
pub mod config;
pub mod keep_awake;
pub mod logind;
pub mod machine;
pub mod power_profiles;
pub mod service;
pub mod types;
pub mod upower;

pub use backend::{BatteryBackend, InhibitBackend, MachineBackend, PowerProfilesBackend};
pub use keep_awake::DetachedBackend;
pub use logind::LogindBackend;
pub use power_profiles::PowerProfilesDaemonBackend;
pub use types::{
    BatteryError, BatteryHealth, BatteryInfo, BatteryState, HistoryPoint,
    InhibitError, InhibitorInfo, MachineAction, HoldCookie, MachineError, Permission, PowerProfile, ProfileError, ProfileHold, What, WhatSet,
    LOW_BATTERY_PERCENT,
};
pub use upower::UPowerBackend;
