//! The client side of `hyprforge-powerd`'s session-bus interface.
//!
//! The service lives in its own repository; what a reader needs to talk to
//! it (Settings, the process manager, the tray) lives here, so none of
//! them depends on the component. The constants and the proxy are the
//! interface; [`service_state`] is the one decision about it.
//!
//! "Running or not" is the bus name having an owner, and a failed read is
//! never cached: ask again next time. A reader built against a newer
//! interface gets `UnknownProperty` or `UnknownMethod` from an older
//! daemon, which is the third state beside "there" and "not there" — it
//! answers but cannot do what is asked — and is reported as
//! [`ServiceState::Older`] so the screen can say to restart it.

pub const BUS_NAME: &str = "dev.hyprforge.Power";
pub const OBJECT_PATH: &str = "/dev/hyprforge/Power";
pub const INTERFACE: &str = "dev.hyprforge.Power1";

#[zbus::proxy(
    interface = "dev.hyprforge.Power1",
    default_service = "dev.hyprforge.Power",
    default_path = "/dev/hyprforge/Power"
)]
pub trait PowerService {
    /// The crate version of the running service, e.g. `0.1.16`.
    #[zbus(property)]
    fn version(&self) -> zbus::Result<String>;
    /// Jobs running now: `battery`, `controller`, `games`, `sleep-record`,
    /// `keyboard-lights`.
    #[zbus(property)]
    fn jobs(&self) -> zbus::Result<Vec<String>>;
    /// `(job, sentence)` for each job that could not start or lost its
    /// service.
    #[zbus(property)]
    fn problems(&self) -> zbus::Result<Vec<(String, String)>>;
    /// `""`, `low` or `critical`.
    #[zbus(property)]
    fn battery_warning(&self) -> zbus::Result<String>;
    /// The idle block is held now because of a controller.
    #[zbus(property)]
    fn controller_in_use(&self) -> zbus::Result<bool>;
    /// Names of what counts as a game now; empty when none.
    #[zbus(property)]
    fn games(&self) -> zbus::Result<Vec<String>>;
    /// `held`, `overridden` (the person chose a mode during a game) or `""`.
    #[zbus(property)]
    fn performance(&self) -> zbus::Result<String>;
    /// `(id, name)` of boards found and probed as lightable.
    #[zbus(property)]
    fn keyboard_lights(&self) -> zbus::Result<Vec<(String, String)>>;
    /// Names of boards found without access.
    #[zbus(property)]
    fn keyboard_lights_need_access(&self) -> zbus::Result<Vec<String>>;

    /// One flash, `low` or `critical`, for checking by hand.
    fn test_flash(&self, pattern: &str) -> zbus::Result<()>;

    /// What a state pop-up draws: `(kind, summary, body, icon)`.
    #[zbus(signal)]
    fn announced(&self, kind: &str, summary: &str, body: &str, icon: &str) -> zbus::Result<()>;
}

/// What a failed (or successful) read of the service says about it.
///
/// `#[non_exhaustive]`: a reader that matches on it must keep an arm for
/// states added later.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ServiceState {
    Running,
    /// The name has an owner but the bus gave up waiting for it
    /// (`NoReply`, `Timeout`, `TimedOut`, `Disconnected`). Not the same as
    /// answering with an error, and not the same as not running.
    NotAnswering,
    /// Nobody owns the name: the service is not running, or is not
    /// installed. A state with a message, never a failure.
    NotRunning,
    /// It answered, but does not know what was asked: older than this
    /// reader. Restart it after an upgrade.
    Older {
        what: String,
    },
}

/// Classifies a D-Bus error name from a failed read or call. Errors the
/// bus raises on the service's behalf because it did not answer are
/// [`ServiceState::NotAnswering`]; any other error name is one the service
/// itself raised, so it did answer and is `Running` — the caller reports
/// that error as itself.
pub fn service_state(error_name: &str) -> ServiceState {
    let ends = |suffix: &str| error_name.ends_with(suffix);
    if ends(".ServiceUnknown") || ends(".NameHasNoOwner") {
        ServiceState::NotRunning
    } else if ends(".NoReply") || ends(".Timeout") || ends(".TimedOut") || ends(".Disconnected") {
        ServiceState::NotAnswering
    } else if ends(".UnknownProperty") || ends(".UnknownMethod") || ends(".InvalidArgs") {
        ServiceState::Older {
            what: error_name
                .rsplit('.')
                .next()
                .unwrap_or(error_name)
                .to_string(),
        }
    } else {
        ServiceState::Running
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_with_no_owner_is_not_running_and_an_unknown_property_is_an_older_one() {
        assert_eq!(
            service_state("org.freedesktop.DBus.Error.ServiceUnknown"),
            ServiceState::NotRunning
        );
        assert_eq!(
            service_state("org.freedesktop.DBus.Error.NameHasNoOwner"),
            ServiceState::NotRunning
        );
        assert!(matches!(
            service_state("org.freedesktop.DBus.Error.UnknownProperty"),
            ServiceState::Older { .. }
        ));
        assert!(matches!(
            service_state("org.freedesktop.DBus.Error.UnknownMethod"),
            ServiceState::Older { .. }
        ));
        assert!(matches!(
            service_state("org.freedesktop.DBus.Error.InvalidArgs"),
            ServiceState::Older { .. }
        ));
    }

    #[test]
    fn a_bus_that_gave_up_waiting_is_not_an_answer() {
        for name in [
            "org.freedesktop.DBus.Error.NoReply",
            "org.freedesktop.DBus.Error.Timeout",
            "org.freedesktop.DBus.Error.TimedOut",
            "org.freedesktop.DBus.Error.Disconnected",
        ] {
            assert_eq!(service_state(name), ServiceState::NotAnswering, "{name}");
        }
    }

    #[test]
    fn an_error_the_service_raised_itself_means_it_answered() {
        assert_eq!(
            service_state("org.freedesktop.DBus.Error.Failed"),
            ServiceState::Running
        );
    }

    #[test]
    fn the_names_match_what_the_service_publishes() {
        assert_eq!(BUS_NAME, "dev.hyprforge.Power");
        assert_eq!(OBJECT_PATH, "/dev/hyprforge/Power");
        assert_eq!(INTERFACE, "dev.hyprforge.Power1");
    }
}
