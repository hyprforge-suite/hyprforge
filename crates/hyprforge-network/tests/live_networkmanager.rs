//! Does **NetworkManager** agree?
//!
//! The unit tests check this crate against its own idea of the D-Bus
//! interface. That is the same trap the option catalogues were in before
//! tier 2 existed: code can be internally consistent and wrong about the
//! service it talks to. A renamed property or a changed type is invisible
//! here until something asks the real thing.
//!
//! **Every test in this file is read-only.** Nothing joins a network,
//! forgets one, disconnects, or touches the radio — this runs on a
//! machine somebody is using, quite possibly over the connection being
//! inspected. A test that can drop your Wi-Fi is not worth the coverage.
//!
//! Run with `cargo test -p hyprforge-network -- --ignored`.

use hyprforge_network::backend::NetworkBackend;
use hyprforge_network::nm::NetworkManagerBackend;
use hyprforge_network::types::NetworkError;

/// Same convention as the ecosystem parse tests: libtest has no skipped
/// state, so a check that could not run announces itself rather than
/// returning early and printing `ok` like one that passed.
const SKIP_MARKER: &str = "HYPRFORGE-SKIP:";

/// Connects, or says why it could not.
async fn backend() -> Option<NetworkManagerBackend> {
    match NetworkManagerBackend::connect().await {
        Ok(backend) => Some(backend),
        Err(e) => {
            eprintln!("{SKIP_MARKER} no system bus to reach NetworkManager on ({e})");
            None
        }
    }
}

/// The claim every other call rests on: NetworkManager is on the system
/// bus under this name, and answers a property read.
#[tokio::test]
#[ignore = "live (NetworkManager): changes nothing"]
async fn networkmanager_answers_on_the_system_bus() {
    let Some(backend) = backend().await else { return };
    match backend.status().await {
        Ok(status) => {
            // Nothing is asserted about *which* state: a machine with the
            // radio off is a legitimate machine. What is asserted is that
            // the properties exist and have the types this crate claims.
            println!("radio: {:?}, connected: {:?}", status.radio, status.connected_to);
        }
        Err(NetworkError::Unavailable) => {
            eprintln!("{SKIP_MARKER} NetworkManager is not running");
        }
        Err(e) => panic!("NetworkManager answered, but not in the shape this crate expects: {e}"),
    }
}

/// `GetAllAccessPoints`, `Ssid` as `ay`, `Strength` as `y`, `Frequency`
/// as `u`, and the three flag words — all read in one pass, because the
/// point is the property names and types rather than any value.
#[tokio::test]
#[ignore = "live (NetworkManager): changes nothing"]
async fn every_access_point_property_this_crate_reads_exists_and_has_the_type_it_expects() {
    let Some(backend) = backend().await else { return };
    match backend.access_points().await {
        Ok(points) => {
            if points.is_empty() {
                eprintln!("{SKIP_MARKER} no access points are visible to check properties against");
                return;
            }
            for ap in &points {
                assert!(
                    ap.strength <= 100,
                    "Strength is documented as a percentage; got {} for {:?}",
                    ap.strength,
                    ap.ssid
                );
                assert!(
                    !ap.bssid.is_empty(),
                    "every access point has a HwAddress to identify it by"
                );
            }
            println!("{} access points read", points.len());
        }
        Err(NetworkError::Unavailable) => eprintln!("{SKIP_MARKER} NetworkManager is not running"),
        Err(NetworkError::NoWifiDevice) => {
            eprintln!("{SKIP_MARKER} this machine has no Wi-Fi device")
        }
        Err(e) => panic!("reading access points failed: {e}"),
    }
}

/// `NM_DEVICE_TYPE_WIFI` is 2. A hard-coded protocol constant is exactly
/// the kind of claim that is right until it isn't, and the symptom would
/// be "this machine has no Wi-Fi adapter" on a machine holding one.
#[tokio::test]
#[ignore = "live (NetworkManager): changes nothing"]
async fn a_machine_with_a_wifi_adapter_is_not_reported_as_having_none() {
    let Some(backend) = backend().await else { return };
    let has_wireless_interface = std::path::Path::new("/sys/class/net")
        .read_dir()
        .map(|entries| {
            entries.flatten().any(|e| e.path().join("wireless").exists())
        })
        .unwrap_or(false);
    if !has_wireless_interface {
        eprintln!("{SKIP_MARKER} the kernel reports no wireless interface to find");
        return;
    }
    match backend.access_points().await {
        Err(NetworkError::NoWifiDevice) => panic!(
            "the kernel reports a wireless interface but NetworkManager's device scan found \
             none — NM_DEVICE_TYPE_WIFI is probably no longer 2"
        ),
        Err(NetworkError::Unavailable) => eprintln!("{SKIP_MARKER} NetworkManager is not running"),
        _ => {}
    }
}

/// `ListConnections`, `GetSettings`, and the shape this crate reads out
/// of them — `802-11-wireless.ssid` as bytes and the `autoconnect`
/// default.
#[tokio::test]
#[ignore = "live (NetworkManager): changes nothing"]
async fn saved_networks_are_read_without_needing_their_secrets() {
    let Some(backend) = backend().await else { return };
    match backend.saved_networks().await {
        Ok(saved) => {
            // An empty list is a real answer here — a machine may have
            // joined nothing — so this asserts the call shape, not a count.
            for network in &saved {
                assert!(!network.id.is_empty(), "a saved network is addressed by its path");
            }
            println!("{} saved networks read", saved.len());
        }
        Err(NetworkError::Unavailable) => eprintln!("{SKIP_MARKER} NetworkManager is not running"),
        Err(e) => panic!("listing saved networks failed: {e}"),
    }
}

/// `Device.Ip4Config` / `Ip6Config`, and the `AddressData`, `Gateway`,
/// `NameserverData` (IPv4) and `Nameservers` (IPv6, `aay`) properties on
/// the config objects — read against the real service, which is the only
/// thing that can say they exist with the types this crate reads.
///
/// Prints counts only, never the addresses: the live tier's output is
/// kept in nextest's JUnit report.
#[tokio::test]
#[ignore = "live (NetworkManager): changes nothing"]
async fn a_connected_wifi_device_reports_at_least_one_address_and_sane_prefixes() {
    let Some(backend) = backend().await else { return };
    match backend.wifi_details().await {
        Ok(None) => eprintln!("{SKIP_MARKER} not connected to Wi-Fi"),
        Ok(Some(d)) => {
            // NetworkManager reports a device activated only once it has
            // an address.
            assert!(
                !d.ipv4.addresses.is_empty() || !d.ipv6.addresses.is_empty(),
                "an activated Wi-Fi device has at least one address"
            );
            for a in &d.ipv4.addresses {
                assert!(a.prefix <= 32, "IPv4 prefix out of range: {}", a.prefix);
                assert!(!a.ip.is_unspecified(), "an address of 0.0.0.0");
            }
            for a in &d.ipv6.addresses {
                assert!(a.prefix <= 128, "IPv6 prefix out of range: {}", a.prefix);
                assert!(!a.ip.is_unspecified(), "an address of ::");
            }
            println!(
                "ipv4: {} addresses, {} dns, router {}; ipv6: {} addresses, {} dns, router {}",
                d.ipv4.addresses.len(),
                d.ipv4.dns.len(),
                d.ipv4.gateway.is_some(),
                d.ipv6.addresses.len(),
                d.ipv6.dns.len(),
                d.ipv6.gateway.is_some(),
            );
        }
        Err(NetworkError::Unavailable) => eprintln!("{SKIP_MARKER} NetworkManager is not running"),
        Err(e) => panic!(
            "NetworkManager answered, but IP4Config/IP6Config were not in the shape this crate expects: {e}"
        ),
    }
}

/// `Device.Wired`'s `Carrier` and `Speed`, `Device`'s `Interface`,
/// `State` and `ActiveConnection`, and the active connection's `Id` —
/// every property the wired status reads, against the real service.
///
/// Read-only like everything here: it lists, and connects or
/// disconnects nothing.
#[tokio::test]
#[ignore = "live (NetworkManager): changes nothing"]
async fn every_wired_property_this_crate_reads_exists_and_has_the_type_it_expects() {
    use hyprforge_network::WiredState;
    let Some(backend) = backend().await else { return };
    match backend.wired().await {
        Ok(wired) if wired.is_empty() => {
            eprintln!("{SKIP_MARKER} no Ethernet interface NetworkManager manages on this machine");
        }
        Ok(wired) => {
            for port in &wired {
                println!("{port:?}");
                assert!(!port.interface.is_empty(), "every device has an interface name");
                if port.state != WiredState::Connected {
                    assert_eq!(port.speed_mbps, None, "a speed is only reported with a link");
                }
                if matches!(port.state, WiredState::CableUnplugged | WiredState::Disconnected) {
                    assert_eq!(port.connection, None, "no connection is named on a port with none active");
                }
            }
        }
        Err(NetworkError::Unavailable) => eprintln!("{SKIP_MARKER} NetworkManager is not running"),
        Err(e) => panic!("NetworkManager answered, but not in the shape this crate expects: {e}"),
    }
}

/// `GetSettings` on every saved Wi-Fi connection here, through the same
/// `with_autoconnect` a real `set_autoconnect` sends — in memory only.
/// **No `Update` is ever called**: the point is that the write this crate
/// would make differs from what NetworkManager holds in exactly the places
/// it should, on the connections NetworkManager really has, and nothing is
/// changed to find out.
///
/// Prints a count only, never a name: the live tier's output is kept in
/// nextest's JUnit report.
#[tokio::test]
#[ignore = "live (NetworkManager): changes nothing"]
async fn every_saved_wifi_connection_here_round_trips_through_with_autoconnect_without_writing() {
    use hyprforge_network::nm::with_autoconnect;
    use std::collections::HashMap;
    use std::time::Duration;
    use zbus::zvariant::{OwnedObjectPath, OwnedValue};

    type Settings = HashMap<String, HashMap<String, OwnedValue>>;
    const LIMIT: Duration = Duration::from_secs(5);

    let connection = match tokio::time::timeout(LIMIT, zbus::Connection::system()).await {
        Ok(Ok(c)) => c,
        _ => {
            eprintln!("{SKIP_MARKER} no system bus to reach NetworkManager on");
            return;
        }
    };
    let ask = |path: String, interface: &'static str, method: &'static str| {
        let connection = connection.clone();
        async move {
            tokio::time::timeout(
                LIMIT,
                connection.call_method(
                    Some("org.freedesktop.NetworkManager"),
                    path,
                    Some(interface),
                    method,
                    &(),
                ),
            )
            .await
        }
    };

    let listed = match ask(
        "/org/freedesktop/NetworkManager/Settings".to_string(),
        "org.freedesktop.NetworkManager.Settings",
        "ListConnections",
    )
    .await
    {
        Ok(Ok(reply)) => reply.body().deserialize::<Vec<OwnedObjectPath>>().expect("ListConnections is `ao`"),
        _ => {
            eprintln!("{SKIP_MARKER} NetworkManager is not answering");
            return;
        }
    };

    let mut checked = 0;
    for path in listed {
        let Ok(Ok(reply)) = ask(
            path.as_str().to_string(),
            "org.freedesktop.NetworkManager.Settings.Connection",
            "GetSettings",
        )
        .await
        else {
            continue; // Not readable by this user: not ours to check.
        };
        let read: Settings = reply.body().deserialize().expect("GetSettings is `a{sa{sv}}`");
        if !read.contains_key("802-11-wireless") {
            continue;
        }
        for on in [true, false] {
            let sent = with_autoconnect(read.clone(), on);
            assert_eq!(
                bool::try_from(sent["connection"]["autoconnect"].clone()).ok(),
                Some(on)
            );
            for (section, keys) in &read {
                for (key, value) in keys {
                    let removed = matches!(section.as_str(), "ipv4" | "ipv6")
                        && matches!(key.as_str(), "addresses" | "routes");
                    let changed = section == "connection" && key == "autoconnect";
                    if removed {
                        assert!(!sent[section].contains_key(key), "{section}.{key} was sent");
                    } else if !changed {
                        assert_eq!(
                            format!("{:?}", **value),
                            format!("{:?}", *sent[section][key]),
                            "{section}.{key} changed"
                        );
                    }
                }
            }
            assert!(
                sent.values().flat_map(|k| k.keys()).all(|k| !k.starts_with("psk")),
                "a secret appeared in what would be sent"
            );
        }
        checked += 1;
    }
    if checked == 0 {
        eprintln!("{SKIP_MARKER} no saved Wi-Fi connection");
        return;
    }
    println!("{checked} saved Wi-Fi connections round-tripped in memory");
}

/// `LastScan` is `x` (boot-clock milliseconds, `-1` for never) on the Wi-Fi
/// device. Only reads: `RequestScan` is never called, so nothing here
/// scans. Prints whether a scan has ever finished, never a value.
#[tokio::test]
#[ignore = "live (NetworkManager): changes nothing"]
async fn the_wifi_device_answers_when_it_last_finished_a_scan() {
    let Some(backend) = backend().await else { return };
    match backend.last_scan().await {
        Ok(stamp) => println!("a scan has finished since boot: {}", stamp.is_some()),
        Err(NetworkError::NoWifiDevice) => eprintln!("{SKIP_MARKER} no Wi-Fi device"),
        Err(NetworkError::Unavailable) => eprintln!("{SKIP_MARKER} NetworkManager is not running"),
        Err(e) => panic!("NetworkManager answered, but not in the shape this crate expects: {e}"),
    }
}
