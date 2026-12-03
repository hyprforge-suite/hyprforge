//! The boundary between this crate's logic and NetworkManager.
//!
//! Exactly the arrangement `hyprforge-displayd` uses for
//! `wlr-output-management-v1`, and for the same reason: the machine
//! running the tests has no guaranteed NetworkManager, no guaranteed
//! Wi-Fi adapter, and certainly no access point to join. Everything above
//! this trait — classification, sorting, the screen's state machine — is
//! then testable without any of that, and only [`nm`] has to be believed
//! on the strength of a live test.
//!
//! [`nm`]: crate::nm

use crate::types::{AccessPoint, NetworkError, RadioState, Ssid};
use crate::secret::Psk;

/// A saved network. NetworkManager owns these; this crate never stores
/// credentials of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedNetwork {
    pub ssid: Ssid,
    /// NetworkManager's connection path, as the handle to forget it by.
    pub id: String,
    pub autoconnect: bool,
}

/// What the screen is looking at right now.
#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub radio: RadioState,
    /// The SSID currently associated, if any.
    pub connected_to: Option<Ssid>,
}

/// Where one wired interface stands.
///
/// Four states rather than connected-or-not, because the two ways of not
/// being connected want different things done about them: an unplugged
/// cable is fixed at the desk, and a cable that is in with nothing
/// active is fixed from a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WiredState {
    Connected,
    /// NetworkManager is bringing a connection up — DHCP, mostly.
    Connecting,
    /// No carrier: nothing at the other end of the cable, or no cable.
    CableUnplugged,
    /// A carrier, and no connection active on it.
    Disconnected,
}

/// One Ethernet interface NetworkManager manages.
///
/// Its own list rather than more fields on [`Status`]: a machine can have
/// several (a laptop's port and a dock's), and none at all is the
/// ordinary case for a laptop without a dock — so "no wired interfaces"
/// is an empty list, never an error.
#[derive(Debug, Clone, PartialEq)]
pub struct WiredStatus {
    /// The kernel's name for it — `enp3s0`, `eth0`. Also the handle to
    /// connect and disconnect it by, since it is stable while the device
    /// exists and needs no D-Bus type in this model.
    pub interface: String,
    pub state: WiredState,
    /// The active connection's name, as NetworkManager lists it, while
    /// connected or connecting.
    pub connection: Option<String>,
    /// Negotiated link speed in Mb/s, when there is a link to have one.
    pub speed_mbps: Option<u32>,
}

/// One address on an interface, with its prefix length (`/24`, `/64`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Address {
    pub ip: std::net::IpAddr,
    pub prefix: u8,
}

/// One IP family's configuration, as NetworkManager applied it.
/// Every list empty and `gateway` `None` is a real state: a family
/// that is not configured on this connection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IpConfig {
    /// In NetworkManager's order, link-local included — the model
    /// keeps what was reported; [`IpConfig::shown_addresses`] decides
    /// what a person sees.
    pub addresses: Vec<Address>,
    pub gateway: Option<std::net::IpAddr>,
    pub dns: Vec<std::net::IpAddr>,
}

impl IpConfig {
    /// The addresses worth showing: every one but IPv6 link-local
    /// (`fe80::/10`), which every IPv6 interface has, nobody types, and
    /// which would otherwise be the only IPv6 line on most networks.
    ///
    /// Only the IPv6 rule was decided: an IPv4 `169.254.x.x` address is
    /// shown, because it says DHCP failed, which is worth seeing.
    pub fn shown_addresses(&self) -> impl Iterator<Item = &Address> + '_ {
        self.addresses.iter().filter(|a| match a.ip {
            std::net::IpAddr::V6(v6) => (v6.segments()[0] & 0xffc0) != 0xfe80,
            std::net::IpAddr::V4(_) => true,
        })
    }
}

/// The addresses of the connection the Wi-Fi device has up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConnectionDetails {
    pub ipv4: IpConfig,
    pub ipv6: IpConfig,
}

#[async_trait::async_trait]
pub trait NetworkBackend: Send + Sync {
    async fn status(&self) -> Result<Status, NetworkError>;

    /// Every Ethernet interface NetworkManager manages, in its own order.
    /// Empty on a machine with none. Read-only.
    async fn wired(&self) -> Result<Vec<WiredStatus>, NetworkError>;

    /// Brings `interface` up with whichever saved connection
    /// NetworkManager judges best for it — the same choice it makes on
    /// its own when a cable is plugged in, which is why nothing here
    /// picks one.
    async fn wired_connect(&self, interface: &str) -> Result<(), NetworkError>;

    /// Takes `interface` down, and keeps it down: NetworkManager does not
    /// autoconnect a device someone disconnected until it is asked to or
    /// the cable is replugged.
    async fn wired_disconnect(&self, interface: &str) -> Result<(), NetworkError>;

    /// Access points currently visible. Does **not** trigger a scan —
    /// [`NetworkBackend::request_scan`] does, and it is separate because
    /// scanning briefly drops throughput on some adapters and should not
    /// happen every time a screen repaints.
    async fn access_points(&self) -> Result<Vec<AccessPoint>, NetworkError>;

    async fn request_scan(&self) -> Result<(), NetworkError>;

    async fn saved_networks(&self) -> Result<Vec<SavedNetwork>, NetworkError>;

    /// Joins a network, saving it so it reconnects on its own.
    ///
    /// `psk` is `None` for open and OWE networks. Implementations must
    /// not log it, and must not include it in an error message — a failed
    /// activation reports [`NetworkError::BadPassphrase`], which says the
    /// password was wrong without repeating it.
    async fn connect(
        &self,
        ap: &AccessPoint,
        psk: Option<&Psk>,
    ) -> Result<(), NetworkError>;

    /// Brings up a connection NetworkManager has already saved, using
    /// the secret it already holds.
    ///
    /// Separate from [`NetworkBackend::connect`] because that one *adds*
    /// a connection and needs a passphrase to build it with. Without this
    /// there is no way to rejoin a known network at all: the only path
    /// was to type the password again, which a tray menu cannot do and a
    /// settings screen should not ask for. `id` is the handle
    /// [`SavedNetwork`] carries.
    async fn connect_saved(&self, id: &str) -> Result<(), NetworkError>;

    async fn disconnect(&self) -> Result<(), NetworkError>;

    /// The Wi-Fi connection's addresses, router and DNS servers. Read-only.
    ///
    /// `Ok(None)` while the Wi-Fi device is not fully connected (an address
    /// is only meaningful once NetworkManager reports it activated), and on
    /// a machine with no Wi-Fi device — the same answer `status` gives,
    /// so a desktop on a cable gets no warning for it.
    ///
    /// The default fails rather than answering `None`: it exists so adding
    /// this method did not break implementors outside this crate, and a
    /// wrapper that forgot to forward it must say so instead of quietly
    /// showing no address.
    async fn wifi_details(&self) -> Result<Option<ConnectionDetails>, NetworkError> {
        Err(NetworkError::Refused(
            "This network backend can't read connection addresses.".to_string(),
        ))
    }

    /// Deletes a saved network, so it stops reconnecting.
    async fn forget(&self, id: &str) -> Result<(), NetworkError>;

    async fn set_radio(&self, on: bool) -> Result<(), NetworkError>;

    /// Whether a saved network connects on its own. `id` is
    /// [`SavedNetwork::id`]. Changes nothing but that one setting.
    ///
    /// The default refuses rather than pretending, as
    /// [`NetworkBackend::wifi_details`] does: it exists so adding this
    /// method did not break implementors outside this crate, and a wrapper
    /// that forgot to forward it must be heard instead of seeming to have
    /// saved a choice it never made.
    async fn set_autoconnect(&self, id: &str, on: bool) -> Result<(), NetworkError> {
        let _ = (id, on);
        Err(NetworkError::Refused(
            "This network backend can't change whether a network connects on its own.".to_string(),
        ))
    }

    /// When the Wi-Fi adapter last *finished* a scan, as an opaque stamp to
    /// compare, or `None` when it never has.
    ///
    /// [`NetworkBackend::request_scan`] answers at once and the scan ends some
    /// seconds later, so "the list after my scan" cannot be told from "the
    /// list before it" by waiting: read this before asking, and a list read
    /// after the stamp has moved ([`ScanStamp::is_after`]) is the scan's.
    ///
    /// The default refuses, like `wifi_details`: a wrapper that forgot to
    /// forward it must be heard, and a caller that cannot learn this must
    /// not claim anything the scan would have settled.
    async fn last_scan(&self) -> Result<Option<ScanStamp>, NetworkError> {
        Err(NetworkError::Refused(
            "This network backend can't say when a scan last finished.".to_string(),
        ))
    }
}

/// When a Wi-Fi scan last finished: NetworkManager's `LastScan`, which is
/// milliseconds on the machine's boot clock (`CLOCK_BOOTTIME`).
///
/// Opaque on purpose. It is only ever compared with another stamp from the
/// same adapter, and is never turned into a wall-clock time — it is not one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScanStamp(i64);

impl ScanStamp {
    /// From the property's raw value. `-1` is NetworkManager's "never scanned",
    /// and any other negative number is not a time either: both are `None`,
    /// which is "no scan has finished", never a stamp.
    pub fn from_boottime_ms(raw: i64) -> Option<ScanStamp> {
        (raw >= 0).then_some(ScanStamp(raw))
    }

    /// Whether a scan finished after `before` was read: this stamp exists and
    /// is later than it, or `before` said none ever had.
    pub fn is_after(self, before: Option<ScanStamp>) -> bool {
        before.is_none_or(|before| self > before)
    }
}

/// The refusal for a wired interface that is not there — unplugged USB
/// adapter, undocked laptop — shared so the mock and NetworkManager say
/// the same thing.
pub fn no_such_wired_interface(interface: &str) -> NetworkError {
    NetworkError::Refused(format!("There's no wired interface called {interface} any more."))
}

/// Sorts access points the way the list shows them: strongest first, and
/// one row per SSID.
///
/// Deduplication is the point. A mesh or a dual-band router publishes the
/// same SSID from several BSSIDs, and listing each one gives a user five
/// rows called "home" that all do the same thing. The strongest is kept
/// because it is the one NetworkManager will pick anyway.
///
/// Hidden networks are dropped rather than collapsed into one anonymous
/// row: they cannot be joined by name from this screen, so a list of
/// identical "(hidden network)" entries is noise.
pub fn for_display(mut points: Vec<AccessPoint>) -> Vec<AccessPoint> {
    points.retain(|ap| !ap.ssid.is_hidden());
    // Strongest first, then by name so equal-strength rows don't shuffle
    // between refreshes — a list that reorders under the cursor is its
    // own bug.
    points.sort_by(|a, b| {
        b.strength
            .cmp(&a.strength)
            .then_with(|| a.ssid.cmp(&b.ssid))
            .then_with(|| a.bssid.cmp(&b.bssid))
    });
    let mut seen = std::collections::HashSet::new();
    points.retain(|ap| seen.insert(ap.ssid.clone()));
    points
}

// The settings app's Network screen is generic over `NetworkBackend` so its
// tests can drive it with this mock instead of a real D-Bus connection —
// see `hyprforge-settings/src/modules/network.rs`. That means the mock has
// to compile as ordinary (non-test) code for that crate's `mock` feature,
// not just under `#[cfg(test)]` inside this one.
#[cfg(any(test, feature = "mock"))]
pub mod mock {
    use super::*;
    use std::sync::Mutex;

    /// A NetworkManager that does what the test says.
    #[derive(Default)]
    pub struct MockBackend {
        pub points: Mutex<Vec<AccessPoint>>,
        pub saved: Mutex<Vec<SavedNetwork>>,
        pub status: Mutex<Option<Status>>,
        /// Set to make every call fail, for the "daemon isn't there" path.
        pub unavailable: Mutex<bool>,
        pub scans: Mutex<usize>,
        /// What `last_scan` answers. A scan the mock takes finishes at once
        /// and moves it on a second, unless `scans_stall` says otherwise.
        pub last_scan: Mutex<Option<ScanStamp>>,
        /// Set to make a taken scan never finish: `last_scan` stays where it is.
        pub scans_stall: Mutex<bool>,
        /// What `connect` was called with — the passphrase is recorded so
        /// a test can assert it was passed through, which is the one
        /// place that is legitimate.
        pub connect_calls: Mutex<Vec<(Ssid, Option<String>)>>,
        pub forgotten: Mutex<Vec<String>>,
        /// When set, `connect` reports a rejected passphrase.
        pub reject_psk: Mutex<bool>,
        pub wired: Mutex<Vec<WiredStatus>>,
        /// Set for a machine with no Wi-Fi adapter: the Wi-Fi calls
        /// answer [`NetworkError::NoWifiDevice`], as NetworkManager does.
        pub no_wifi: Mutex<bool>,
        /// What `wifi_details` reports while the mock is connected.
        pub details: Mutex<Option<ConnectionDetails>>,
        /// What `set_autoconnect` was asked, in order: `(id, on)`.
        pub autoconnect_calls: Mutex<Vec<(String, bool)>>,
    }

    impl MockBackend {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn with_points(points: Vec<AccessPoint>) -> Self {
            let backend = Self::new();
            *backend.points.lock().unwrap() = points;
            backend
        }

        fn guard(&self) -> Result<(), NetworkError> {
            if *self.unavailable.lock().unwrap() {
                return Err(NetworkError::Unavailable);
            }
            Ok(())
        }

        fn set_wired(
            &self,
            interface: &str,
            change: impl FnOnce(&mut WiredStatus) -> Result<(), NetworkError>,
        ) -> Result<(), NetworkError> {
            self.guard()?;
            let mut wired = self.wired.lock().unwrap();
            let Some(w) = wired.iter_mut().find(|w| w.interface == interface) else {
                return Err(no_such_wired_interface(interface));
            };
            change(w)
        }
    }

    #[async_trait::async_trait]
    impl NetworkBackend for MockBackend {
        async fn status(&self) -> Result<Status, NetworkError> {
            self.guard()?;
            Ok(self.status.lock().unwrap().clone().unwrap_or(Status {
                radio: RadioState::On,
                connected_to: None,
            }))
        }

        async fn access_points(&self) -> Result<Vec<AccessPoint>, NetworkError> {
            self.guard()?;
            if *self.no_wifi.lock().unwrap() {
                return Err(NetworkError::NoWifiDevice);
            }
            Ok(self.points.lock().unwrap().clone())
        }

        async fn wired(&self) -> Result<Vec<WiredStatus>, NetworkError> {
            self.guard()?;
            Ok(self.wired.lock().unwrap().clone())
        }

        async fn wired_connect(&self, interface: &str) -> Result<(), NetworkError> {
            self.set_wired(interface, |w| {
                if w.state == WiredState::CableUnplugged {
                    return Err(NetworkError::Refused("The cable is unplugged.".to_string()));
                }
                w.state = WiredState::Connected;
                w.connection = Some("Wired connection 1".to_string());
                Ok(())
            })
        }

        async fn wired_disconnect(&self, interface: &str) -> Result<(), NetworkError> {
            self.set_wired(interface, |w| {
                if w.state != WiredState::CableUnplugged {
                    w.state = WiredState::Disconnected;
                }
                w.connection = None;
                Ok(())
            })
        }

        async fn request_scan(&self) -> Result<(), NetworkError> {
            self.guard()?;
            if *self.no_wifi.lock().unwrap() {
                return Err(NetworkError::NoWifiDevice);
            }
            *self.scans.lock().unwrap() += 1;
            if !*self.scans_stall.lock().unwrap() {
                let mut last = self.last_scan.lock().unwrap();
                let next = last.map_or(1_000, |ScanStamp(ms)| ms + 1_000);
                *last = ScanStamp::from_boottime_ms(next);
            }
            Ok(())
        }

        async fn last_scan(&self) -> Result<Option<ScanStamp>, NetworkError> {
            self.guard()?;
            if *self.no_wifi.lock().unwrap() {
                return Err(NetworkError::NoWifiDevice);
            }
            Ok(*self.last_scan.lock().unwrap())
        }

        async fn saved_networks(&self) -> Result<Vec<SavedNetwork>, NetworkError> {
            self.guard()?;
            Ok(self.saved.lock().unwrap().clone())
        }

        async fn connect(&self, ap: &AccessPoint, psk: Option<&Psk>) -> Result<(), NetworkError> {
            self.guard()?;
            self.connect_calls
                .lock()
                .unwrap()
                .push((ap.ssid.clone(), psk.map(|p| p.expose().to_string())));
            if *self.reject_psk.lock().unwrap() {
                return Err(NetworkError::BadPassphrase);
            }
            self.saved.lock().unwrap().push(SavedNetwork {
                ssid: ap.ssid.clone(),
                id: format!("mock-{}", ap.ssid),
                autoconnect: true,
            });
            *self.status.lock().unwrap() = Some(Status {
                radio: RadioState::On,
                connected_to: Some(ap.ssid.clone()),
            });
            Ok(())
        }

        async fn connect_saved(&self, id: &str) -> Result<(), NetworkError> {
            self.guard()?;
            let saved = self.saved.lock().unwrap();
            let Some(network) = saved.iter().find(|s| s.id == id) else {
                return Err(NetworkError::Refused(
                    "That network is no longer saved.".to_string(),
                ));
            };
            let ssid = network.ssid.clone();
            drop(saved);
            self.connect_calls.lock().unwrap().push((ssid.clone(), None));
            if *self.reject_psk.lock().unwrap() {
                return Err(NetworkError::BadPassphrase);
            }
            *self.status.lock().unwrap() = Some(Status {
                radio: RadioState::On,
                connected_to: Some(ssid),
            });
            Ok(())
        }

        async fn disconnect(&self) -> Result<(), NetworkError> {
            self.guard()?;
            *self.status.lock().unwrap() = Some(Status {
                radio: RadioState::On,
                connected_to: None,
            });
            Ok(())
        }

        async fn wifi_details(&self) -> Result<Option<ConnectionDetails>, NetworkError> {
            self.guard()?;
            if *self.no_wifi.lock().unwrap() {
                return Ok(None);
            }
            let connected = self
                .status
                .lock()
                .unwrap()
                .as_ref()
                .is_some_and(|s| s.connected_to.is_some());
            if !connected {
                return Ok(None);
            }
            Ok(self.details.lock().unwrap().clone())
        }

        async fn forget(&self, id: &str) -> Result<(), NetworkError> {
            self.guard()?;
            self.forgotten.lock().unwrap().push(id.to_string());
            self.saved.lock().unwrap().retain(|s| s.id != id);
            Ok(())
        }

        async fn set_autoconnect(&self, id: &str, on: bool) -> Result<(), NetworkError> {
            self.guard()?;
            self.autoconnect_calls.lock().unwrap().push((id.to_string(), on));
            let mut saved = self.saved.lock().unwrap();
            let Some(network) = saved.iter_mut().find(|s| s.id == id) else {
                return Err(NetworkError::Refused(
                    "That network is no longer saved.".to_string(),
                ));
            };
            network.autoconnect = on;
            Ok(())
        }

        async fn set_radio(&self, on: bool) -> Result<(), NetworkError> {
            self.guard()?;
            let mut status = self.status.lock().unwrap();
            let connected = status.as_ref().and_then(|s| s.connected_to.clone());
            *status = Some(Status {
                radio: if on { RadioState::On } else { RadioState::Off },
                connected_to: if on { connected } else { None },
            });
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mock::MockBackend;
    use super::*;
    use crate::types::Security;

    fn ap(ssid: &str, bssid: &str, strength: u8) -> AccessPoint {
        AccessPoint {
            ssid: Ssid::new(ssid),
            bssid: bssid.to_string(),
            strength,
            frequency_mhz: 2412,
            security: Security::Wpa2Personal,
        }
    }

    /// A dual-band router is one network to a person and several access
    /// points to the protocol. Showing the protocol's view gives five
    /// rows called "home", all of which do the same thing.
    #[test]
    fn one_network_published_from_several_radios_is_a_single_row() {
        let listed = for_display(vec![
            ap("home", "aa", 40),
            ap("home", "bb", 82),
            ap("cafe", "cc", 55),
        ]);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].ssid.to_display_string(), "home");
        assert_eq!(
            listed[0].strength, 82,
            "the row should carry the strongest radio's signal, which is the one \
             NetworkManager will associate with"
        );
    }

    /// Equal signal is common — two APs both pegged at 100 — and a list
    /// that reorders itself under the pointer between refreshes is its
    /// own bug.
    #[test]
    fn equally_strong_networks_keep_a_stable_order() {
        let once = for_display(vec![ap("beta", "aa", 70), ap("alpha", "bb", 70)]);
        let twice = for_display(vec![ap("alpha", "bb", 70), ap("beta", "aa", 70)]);
        let names = |v: Vec<AccessPoint>| {
            v.iter().map(|a| a.ssid.to_display_string()).collect::<Vec<_>>()
        };
        assert_eq!(names(once), names(twice));
    }

    #[test]
    fn hidden_networks_are_left_out_rather_than_listed_as_a_row_of_blanks() {
        let listed = for_display(vec![ap("home", "aa", 60), ap("", "bb", 90)]);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].ssid.to_display_string(), "home");
    }

    fn port(interface: &str, state: WiredState) -> WiredStatus {
        WiredStatus { interface: interface.to_string(), state, connection: None, speed_mbps: None }
    }

    /// No Ethernet at all is a laptop without a dock — an empty list —
    /// and NetworkManager being down is still its own error, here as
    /// everywhere else in this crate.
    #[tokio::test]
    async fn no_wired_interfaces_is_an_empty_list_and_a_stopped_daemon_is_not() {
        let backend = MockBackend::new();
        assert_eq!(backend.wired().await.unwrap(), vec![]);
        *backend.unavailable.lock().unwrap() = true;
        assert!(matches!(backend.wired().await, Err(NetworkError::Unavailable)));
    }

    #[tokio::test]
    async fn connecting_an_unplugged_port_is_refused_and_says_why() {
        let backend = MockBackend::new();
        *backend.wired.lock().unwrap() = vec![port("enp3s0", WiredState::CableUnplugged)];
        let err = backend.wired_connect("enp3s0").await.unwrap_err();
        assert!(err.to_string().contains("unplugged"), "{err}");
    }

    #[tokio::test]
    async fn an_interface_that_has_gone_is_refused_by_name() {
        let backend = MockBackend::new();
        let err = backend.wired_connect("enx001122").await.unwrap_err();
        assert!(err.to_string().contains("enx001122"), "{err}");
    }

    #[tokio::test]
    async fn a_port_disconnected_and_reconnected_ends_up_connected() {
        let backend = MockBackend::new();
        *backend.wired.lock().unwrap() = vec![port("enp3s0", WiredState::Connected)];
        backend.wired_disconnect("enp3s0").await.unwrap();
        assert_eq!(backend.wired().await.unwrap()[0].state, WiredState::Disconnected);
        backend.wired_connect("enp3s0").await.unwrap();
        assert_eq!(backend.wired().await.unwrap()[0].state, WiredState::Connected);
    }

    #[tokio::test]
    async fn an_unavailable_daemon_is_an_error_on_every_call_not_an_empty_list() {
        let backend = MockBackend::with_points(vec![ap("home", "aa", 60)]);
        *backend.unavailable.lock().unwrap() = true;

        assert!(matches!(
            backend.access_points().await,
            Err(NetworkError::Unavailable)
        ));
        assert!(matches!(
            backend.saved_networks().await,
            Err(NetworkError::Unavailable)
        ));
        assert!(matches!(backend.status().await, Err(NetworkError::Unavailable)));
        assert!(matches!(backend.wifi_details().await, Err(NetworkError::Unavailable)));
    }

    fn addr(ip: &str, prefix: u8) -> Address {
        Address { ip: ip.parse().unwrap(), prefix }
    }

    /// `169.254.x` IPv4 is *not* filtered: only the IPv6 link-local rule
    /// was decided, and an IPv4 self-assigned address says DHCP failed.
    #[test]
    fn ipv6_link_local_addresses_are_kept_but_not_shown() {
        let config = IpConfig {
            addresses: vec![addr("2001:db8::11", 64), addr("fe80::1", 64)],
            ..IpConfig::default()
        };
        assert_eq!(config.addresses.len(), 2);
        let shown: Vec<_> = config.shown_addresses().map(|a| a.ip.to_string()).collect();
        assert_eq!(shown, ["2001:db8::11"]);

        let v4 = IpConfig { addresses: vec![addr("169.254.3.4", 16)], ..IpConfig::default() };
        assert_eq!(v4.shown_addresses().count(), 1);
    }

    #[tokio::test]
    async fn the_mock_reports_addresses_only_while_connected() {
        let backend = MockBackend::new();
        let details = ConnectionDetails {
            ipv4: IpConfig { addresses: vec![addr("192.0.2.11", 24)], ..IpConfig::default() },
            ipv6: IpConfig::default(),
        };
        *backend.details.lock().unwrap() = Some(details.clone());
        assert_eq!(backend.wifi_details().await.unwrap(), None);

        backend.connect(&ap("home", "aa", 80), Some(&Psk::new("correcthorse"))).await.unwrap();
        assert_eq!(backend.wifi_details().await.unwrap(), Some(details));

        backend.disconnect().await.unwrap();
        assert_eq!(backend.wifi_details().await.unwrap(), None);
    }

    #[tokio::test]
    async fn no_wifi_adapter_means_no_details_rather_than_an_error() {
        let backend = MockBackend::new();
        *backend.no_wifi.lock().unwrap() = true;
        assert_eq!(backend.wifi_details().await.unwrap(), None);
    }

    /// A backend written before `wifi_details` existed, or a wrapper that
    /// forgot to forward it, must be heard from — not read as "no address".
    #[tokio::test]
    async fn a_backend_that_does_not_implement_details_says_so_rather_than_reporting_none() {
        struct Old;
        #[async_trait::async_trait]
        impl NetworkBackend for Old {
            async fn status(&self) -> Result<Status, NetworkError> { unimplemented!() }
            async fn wired(&self) -> Result<Vec<WiredStatus>, NetworkError> { unimplemented!() }
            async fn wired_connect(&self, _: &str) -> Result<(), NetworkError> { unimplemented!() }
            async fn wired_disconnect(&self, _: &str) -> Result<(), NetworkError> { unimplemented!() }
            async fn access_points(&self) -> Result<Vec<AccessPoint>, NetworkError> { unimplemented!() }
            async fn request_scan(&self) -> Result<(), NetworkError> { unimplemented!() }
            async fn saved_networks(&self) -> Result<Vec<SavedNetwork>, NetworkError> { unimplemented!() }
            async fn connect(&self, _: &AccessPoint, _: Option<&Psk>) -> Result<(), NetworkError> { unimplemented!() }
            async fn connect_saved(&self, _: &str) -> Result<(), NetworkError> { unimplemented!() }
            async fn disconnect(&self) -> Result<(), NetworkError> { unimplemented!() }
            async fn forget(&self, _: &str) -> Result<(), NetworkError> { unimplemented!() }
            async fn set_radio(&self, _: bool) -> Result<(), NetworkError> { unimplemented!() }
        }
        assert!(matches!(Old.wifi_details().await, Err(NetworkError::Refused(_))));
    }

    /// Same reason as the `wifi_details` test above: a wrapper that did
    /// not forward `set_autoconnect` must not look as though it saved.
    #[tokio::test]
    async fn a_backend_that_does_not_implement_autoconnect_says_so_rather_than_pretending() {
        struct Old;
        #[async_trait::async_trait]
        impl NetworkBackend for Old {
            async fn status(&self) -> Result<Status, NetworkError> { unimplemented!() }
            async fn wired(&self) -> Result<Vec<WiredStatus>, NetworkError> { unimplemented!() }
            async fn wired_connect(&self, _: &str) -> Result<(), NetworkError> { unimplemented!() }
            async fn wired_disconnect(&self, _: &str) -> Result<(), NetworkError> { unimplemented!() }
            async fn access_points(&self) -> Result<Vec<AccessPoint>, NetworkError> { unimplemented!() }
            async fn request_scan(&self) -> Result<(), NetworkError> { unimplemented!() }
            async fn saved_networks(&self) -> Result<Vec<SavedNetwork>, NetworkError> { unimplemented!() }
            async fn connect(&self, _: &AccessPoint, _: Option<&Psk>) -> Result<(), NetworkError> { unimplemented!() }
            async fn connect_saved(&self, _: &str) -> Result<(), NetworkError> { unimplemented!() }
            async fn disconnect(&self) -> Result<(), NetworkError> { unimplemented!() }
            async fn forget(&self, _: &str) -> Result<(), NetworkError> { unimplemented!() }
            async fn set_radio(&self, _: bool) -> Result<(), NetworkError> { unimplemented!() }
        }
        assert!(matches!(Old.set_autoconnect("x", false).await, Err(NetworkError::Refused(_))));
    }

    /// What NetworkManager's `LastScan` (type `x`, boot-clock milliseconds,
    /// read off a real device with `busctl introspect`) means: -1 is "never".
    #[test]
    fn a_last_scan_of_minus_one_is_no_scan_and_only_a_later_stamp_is_after_one() {
        assert_eq!(ScanStamp::from_boottime_ms(-1), None, "NetworkManager's \"never scanned\"");
        assert_eq!(ScanStamp::from_boottime_ms(-5), None, "and no negative number is a time");
        let early = ScanStamp::from_boottime_ms(1_000);
        let late = ScanStamp::from_boottime_ms(2_000).unwrap();
        assert!(late.is_after(early), "moved on");
        assert!(!late.is_after(Some(late)), "the same stamp is the same scan");
        assert!(!early.unwrap().is_after(Some(late)), "an earlier one is not after");
        assert!(late.is_after(None), "a first scan is after none");
        assert!(ScanStamp::from_boottime_ms(0).is_some(), "zero is a time");
    }

    #[tokio::test]
    async fn the_mock_moves_last_scan_on_when_a_scan_is_taken_unless_it_stalls() {
        let backend = MockBackend::new();
        assert_eq!(backend.last_scan().await.unwrap(), None, "never scanned");
        backend.request_scan().await.unwrap();
        let first = backend.last_scan().await.unwrap();
        assert!(first.is_some_and(|s| s.is_after(None)));
        *backend.scans_stall.lock().unwrap() = true;
        backend.request_scan().await.unwrap();
        assert_eq!(backend.last_scan().await.unwrap(), first, "a stalled scan has not finished");
        *backend.unavailable.lock().unwrap() = true;
        assert!(matches!(backend.last_scan().await, Err(NetworkError::Unavailable)));
    }

    /// A backend written before `last_scan` existed, or a wrapper that forgot
    /// to forward it, must be heard from: "never scanned" would be a claim.
    #[tokio::test]
    async fn a_backend_that_does_not_implement_last_scan_says_so_rather_than_reporting_none() {
        struct Old;
        #[async_trait::async_trait]
        impl NetworkBackend for Old {
            async fn status(&self) -> Result<Status, NetworkError> { unimplemented!() }
            async fn wired(&self) -> Result<Vec<WiredStatus>, NetworkError> { unimplemented!() }
            async fn wired_connect(&self, _: &str) -> Result<(), NetworkError> { unimplemented!() }
            async fn wired_disconnect(&self, _: &str) -> Result<(), NetworkError> { unimplemented!() }
            async fn access_points(&self) -> Result<Vec<AccessPoint>, NetworkError> { unimplemented!() }
            async fn request_scan(&self) -> Result<(), NetworkError> { unimplemented!() }
            async fn saved_networks(&self) -> Result<Vec<SavedNetwork>, NetworkError> { unimplemented!() }
            async fn connect(&self, _: &AccessPoint, _: Option<&Psk>) -> Result<(), NetworkError> { unimplemented!() }
            async fn connect_saved(&self, _: &str) -> Result<(), NetworkError> { unimplemented!() }
            async fn disconnect(&self) -> Result<(), NetworkError> { unimplemented!() }
            async fn forget(&self, _: &str) -> Result<(), NetworkError> { unimplemented!() }
            async fn set_radio(&self, _: bool) -> Result<(), NetworkError> { unimplemented!() }
        }
        assert!(matches!(Old.last_scan().await, Err(NetworkError::Refused(_))));
    }

    #[tokio::test]
    async fn the_mock_records_autoconnect_and_the_saved_list_reads_it_back() {
        let backend = MockBackend::new();
        backend.connect(&ap("home", "aa", 80), Some(&Psk::new("correcthorse"))).await.unwrap();
        let id = backend.saved_networks().await.unwrap()[0].id.clone();
        assert!(backend.saved_networks().await.unwrap()[0].autoconnect);

        backend.set_autoconnect(&id, false).await.unwrap();
        assert!(!backend.saved_networks().await.unwrap()[0].autoconnect);
        backend.set_autoconnect(&id, true).await.unwrap();
        assert!(backend.saved_networks().await.unwrap()[0].autoconnect);
        assert_eq!(
            *backend.autoconnect_calls.lock().unwrap(),
            [(id.clone(), false), (id, true)]
        );

        // A network that is gone is refused, not silently "changed".
        assert!(matches!(
            backend.set_autoconnect("/nope", true).await,
            Err(NetworkError::Refused(_))
        ));
    }

    #[tokio::test]
    async fn joining_a_network_saves_it_so_it_comes_back_on_its_own() {
        let backend = MockBackend::new();
        let home = ap("home", "aa", 80);
        backend
            .connect(&home, Some(&Psk::new("correcthorse")))
            .await
            .unwrap();

        let saved = backend.saved_networks().await.unwrap();
        assert_eq!(saved.len(), 1);
        assert!(saved[0].autoconnect);
        assert_eq!(backend.status().await.unwrap().connected_to, Some(Ssid::new("home")));
    }

    /// Rejoining a known network must not require the password again.
    /// NetworkManager already holds the secret; asking for it is
    /// something a tray menu cannot do at all and a settings screen
    /// should not do.
    #[tokio::test]
    async fn a_saved_network_is_rejoined_without_being_asked_for_the_password() {
        let backend = MockBackend::new();
        let home = ap("home", "aa", 80);
        backend.connect(&home, Some(&Psk::new("correcthorse"))).await.unwrap();
        backend.disconnect().await.unwrap();
        let id = backend.saved_networks().await.unwrap()[0].id.clone();

        backend.connect_saved(&id).await.expect("a saved network rejoins");
        assert_eq!(
            backend.status().await.unwrap().connected_to,
            Some(Ssid::new("home"))
        );
        let calls = backend.connect_calls.lock().unwrap();
        assert_eq!(
            calls.last().unwrap().1,
            None,
            "rejoining must not carry a passphrase — NetworkManager has it"
        );
    }

    #[tokio::test]
    async fn turning_the_radio_off_reports_nothing_connected() {
        let backend = MockBackend::new();
        backend.connect(&ap("home", "aa", 80), Some(&Psk::new("correcthorse"))).await.unwrap();
        backend.set_radio(false).await.unwrap();

        let status = backend.status().await.unwrap();
        assert_eq!(status.radio, RadioState::Off);
        assert_eq!(status.connected_to, None);
    }

    #[tokio::test]
    async fn forgetting_a_network_stops_it_reconnecting() {
        let backend = MockBackend::new();
        backend.connect(&ap("home", "aa", 80), Some(&Psk::new("correcthorse"))).await.unwrap();
        let id = backend.saved_networks().await.unwrap()[0].id.clone();

        backend.forget(&id).await.unwrap();
        assert!(backend.saved_networks().await.unwrap().is_empty());
    }
}
