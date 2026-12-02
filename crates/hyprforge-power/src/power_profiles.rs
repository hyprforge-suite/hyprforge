//! The real [`PowerProfilesBackend`], talking to `power-profiles-daemon`
//! on the system bus.
//!
//! # Which bus name
//!
//! `power-profiles-daemon` publishes its interface under two names: its
//! own `net.hadess.PowerProfiles`, and an alias,
//! `org.freedesktop.UPower.PowerProfiles`, that exists so desktop
//! environments already expecting everything power-related under the
//! `UPower` umbrella can find it there too. This crate uses
//! `net.hadess.PowerProfiles` — it is the daemon's own name rather than a
//! compatibility alias grafted on for someone else's convenience, so it
//! is the one guaranteed to keep working if the alias is ever dropped,
//! and it is what the daemon's own CLI, `powerprofilesctl`, talks to.
//!
//! # Nothing here writes during a test
//!
//! [`PowerProfilesBackend::set_active_profile`] is a real write — it
//! changes how the machine behaves for whoever is using it — and
//! `tests/live_power_profiles.rs` never calls it. See that file's module
//! doc for the read-only rule this crate's live tier follows everywhere.

use crate::backend::PowerProfilesBackend;
use crate::types::{HoldCookie, PowerProfile, ProfileError, ProfileHold};
use futures_util::{Stream, StreamExt};
use std::collections::HashMap;
use std::time::Duration;
use zbus::zvariant::OwnedValue;
use zbus::Connection;

pub const TIMEOUT: Duration = Duration::from_secs(5);

#[zbus::proxy(
    interface = "net.hadess.PowerProfiles",
    default_service = "net.hadess.PowerProfiles",
    default_path = "/net/hadess/PowerProfiles"
)]
trait PowerProfilesDbus {
    /// `aa{sv}`: one dict per offered profile, each carrying at least a
    /// `Profile` key. `Driver` and `PerformanceDegraded` also live in
    /// each dict but are not read here — this crate only needs the name.
    #[zbus(property)]
    fn profiles(&self) -> zbus::Result<Vec<HashMap<String, OwnedValue>>>;
    #[zbus(property)]
    fn active_profile(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn set_active_profile(&self, value: &str) -> zbus::Result<()>;

    /// `aa{sv}`: one dict per hold, keys `Profile`, `ApplicationId` and
    /// `Reason` (the ones `powerprofilesctl list-holds` reads).
    #[zbus(property)]
    fn active_profile_holds(&self) -> zbus::Result<Vec<HashMap<String, OwnedValue>>>;

    /// `HoldProfile(sss) -> u`. The hold lasts as long as the *connection*
    /// that asked.
    fn hold_profile(&self, profile: &str, reason: &str, application_id: &str) -> zbus::Result<u32>;

    fn release_profile(&self, cookie: u32) -> zbus::Result<()>;

    /// Emitted to the holder when the person switches mode by hand and the
    /// daemon cancels its hold.
    #[zbus(signal)]
    fn profile_released(&self, cookie: u32) -> zbus::Result<()>;
}

/// Bounds a call and turns a D-Bus failure into something a screen can
/// say out loud.
async fn bounded<T>(
    limit: Duration,
    call: impl std::future::Future<Output = zbus::Result<T>>,
) -> Result<T, ProfileError> {
    match tokio::time::timeout(limit, call).await {
        Err(_elapsed) => Err(ProfileError::TimedOut(limit)),
        Ok(Ok(value)) => Ok(value),
        Ok(Err(e)) => Err(classify(e)),
    }
}

/// Which failures mean "power-profiles-daemon isn't there" and which mean
/// "power-profiles-daemon said no". Collapsing the two would put a
/// specific-looking active profile on screen for a machine whose daemon
/// is simply not running — the mistake this project keeps finding in
/// every D-Bus-backed module.
fn classify(e: zbus::Error) -> ProfileError {
    if let zbus::Error::MethodError(name, _, _) = &e {
        let name = name.as_str();
        if name.ends_with(".ServiceUnknown") || name.ends_with(".NameHasNoOwner") {
            return ProfileError::Unavailable;
        }
        return ProfileError::Refused(e.to_string());
    }
    match e {
        zbus::Error::Address(_) | zbus::Error::InputOutput(_) => ProfileError::Unavailable,
        other => ProfileError::Refused(other.to_string()),
    }
}

/// Pulls the `Profile` name out of one entry of the `Profiles` property.
///
/// Kept free of `zbus::Connection` so it can be tested against a
/// hand-built dictionary without a bus — the one place in this file the
/// parsing is worth separating from the call that fetches it.
fn profile_name(entry: &HashMap<String, OwnedValue>) -> Option<String> {
    entry.get("Profile").and_then(|v| String::try_from(v.clone()).ok())
}

/// Reads one entry of `ActiveProfileHolds`. `None` when a key is missing
/// or the profile is one this crate has no variant for — a hold is never
/// guessed at. Pure, so it is tested against a hand-built dictionary.
pub fn hold_from_dict(entry: &HashMap<String, OwnedValue>) -> Option<ProfileHold> {
    let text = |key: &str| {
        entry
            .get(key)
            .and_then(|v| String::try_from(v.clone()).ok())
    };
    Some(ProfileHold {
        profile: PowerProfile::parse(&text("Profile")?)?,
        reason: text("Reason")?,
        application_id: text("ApplicationId")?,
    })
}

/// `power-profiles-daemon`, as this crate uses it.
pub struct PowerProfilesDaemonBackend {
    connection: Connection,
}

impl PowerProfilesDaemonBackend {
    /// Opens the system bus.
    ///
    /// Failing here is [`ProfileError::Unavailable`] rather than a panic:
    /// a machine without `power-profiles-daemon` running is a state the
    /// screen has to describe, not crash on.
    pub async fn connect() -> Result<Self, ProfileError> {
        let connection = tokio::time::timeout(TIMEOUT, Connection::system())
            .await
            .map_err(|_| ProfileError::TimedOut(TIMEOUT))?
            .map_err(classify)?;
        Ok(PowerProfilesDaemonBackend { connection })
    }

    async fn proxy(&self) -> Result<PowerProfilesDbusProxy<'_>, ProfileError> {
        bounded(TIMEOUT, PowerProfilesDbusProxy::new(&self.connection)).await
    }

    /// Each cookie the daemon releases on our behalf, which is how a hold
    /// learns the person chose a mode by hand. The stream ends on an error
    /// and the caller reconnects; nothing here is cached.
    ///
    /// Subscribing is bounded like every other call; waiting for the next
    /// signal is not, because a signal that never comes is the normal case.
    pub async fn released(&self) -> Result<impl Stream<Item = HoldCookie> + '_, ProfileError> {
        let proxy = self.proxy().await?;
        let stream = bounded(TIMEOUT, proxy.receive_profile_released()).await?;
        // A signal this code cannot read ends the stream — the caller
        // reconnects — rather than being dropped: a missed release would
        // leave it believing it still holds.
        Ok(stream.scan((), |_, signal| {
            std::future::ready(signal.args().ok().map(|args| HoldCookie(args.cookie)))
        }))
    }
}

#[async_trait::async_trait]
impl PowerProfilesBackend for PowerProfilesDaemonBackend {
    async fn profiles(&self) -> Result<Vec<PowerProfile>, ProfileError> {
        let proxy = self.proxy().await?;
        let raw = bounded(TIMEOUT, proxy.profiles()).await?;
        raw.iter()
            .map(|entry| {
                let name = profile_name(entry).ok_or_else(|| {
                    ProfileError::Refused("a profile entry had no Profile key".to_string())
                })?;
                PowerProfile::parse(&name).ok_or(ProfileError::UnknownProfile(name))
            })
            .collect()
    }

    async fn active_profile(&self) -> Result<PowerProfile, ProfileError> {
        let proxy = self.proxy().await?;
        let raw = bounded(TIMEOUT, proxy.active_profile()).await?;
        PowerProfile::parse(&raw).ok_or(ProfileError::UnknownProfile(raw))
    }

    async fn set_active_profile(&self, profile: PowerProfile) -> Result<(), ProfileError> {
        let proxy = self.proxy().await?;
        bounded(TIMEOUT, proxy.set_active_profile(profile.as_str())).await
    }

    async fn holds(&self) -> Result<Vec<ProfileHold>, ProfileError> {
        let proxy = self.proxy().await?;
        let raw = bounded(TIMEOUT, proxy.active_profile_holds()).await?;
        // An entry that cannot be read is an error, not a missing row:
        // "could not tell" must never read as "no holds".
        raw.iter()
            .map(|entry| {
                hold_from_dict(entry).ok_or_else(|| {
                    // Name the profile when that is what is unknown.
                    match entry.get("Profile").and_then(|v| String::try_from(v.clone()).ok()) {
                        Some(name) if PowerProfile::parse(&name).is_none() => {
                            ProfileError::UnknownProfile(name)
                        }
                        _ => ProfileError::Refused(
                            "a profile hold was not in the shape this version expects".to_string(),
                        ),
                    }
                })
            })
            .collect()
    }

    /// The hold belongs to this backend's connection: if the process dies,
    /// the daemon sees the connection vanish and releases it. A write, so
    /// no test may call it on the real daemon.
    async fn hold_profile(
        &self,
        profile: PowerProfile,
        reason: &str,
        application_id: &str,
    ) -> Result<HoldCookie, ProfileError> {
        let proxy = self.proxy().await?;
        let cookie = bounded(
            TIMEOUT,
            proxy.hold_profile(profile.as_str(), reason, application_id),
        )
        .await?;
        Ok(HoldCookie(cookie))
    }

    async fn release_profile(&self, cookie: HoldCookie) -> Result<(), ProfileError> {
        let proxy = self.proxy().await?;
        bounded(TIMEOUT, proxy.release_profile(cookie.0)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Value;

    fn entry(profile: &str) -> HashMap<String, OwnedValue> {
        let mut map = HashMap::new();
        map.insert(
            "Profile".to_string(),
            OwnedValue::try_from(Value::from(profile)).unwrap(),
        );
        map
    }

    #[test]
    fn a_profile_entrys_name_is_read_from_its_profile_key() {
        assert_eq!(profile_name(&entry("balanced")).as_deref(), Some("balanced"));
    }

    fn hold_entry(pairs: &[(&str, &str)]) -> HashMap<String, OwnedValue> {
        pairs
            .iter()
            .map(|(k, v)| {
                (
                    k.to_string(),
                    OwnedValue::try_from(Value::from(*v)).unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn a_hold_is_read_from_the_three_keys_ppds_own_client_reads() {
        let hold = hold_from_dict(&hold_entry(&[
            ("Profile", "performance"),
            ("Reason", "A game is running"),
            ("ApplicationId", "hyprforge-powerd"),
        ]))
        .unwrap();
        assert_eq!(hold.profile, PowerProfile::Performance);
        assert_eq!(hold.reason, "A game is running");
        assert_eq!(hold.application_id, "hyprforge-powerd");
    }

    #[test]
    fn a_hold_naming_a_profile_this_crate_does_not_know_is_not_guessed() {
        let unknown = hold_entry(&[
            ("Profile", "turbo"),
            ("Reason", "r"),
            ("ApplicationId", "a"),
        ]);
        assert_eq!(hold_from_dict(&unknown), None);
        let missing = hold_entry(&[("Profile", "performance"), ("Reason", "r")]);
        assert_eq!(hold_from_dict(&missing), None);
    }

    /// A dict with no `Profile` key is not something this crate invented
    /// a name for — it is a parse failure, reported as one.
    #[test]
    fn an_entry_with_no_profile_key_reports_nothing_rather_than_a_guess() {
        assert_eq!(profile_name(&HashMap::new()), None);
    }
}
