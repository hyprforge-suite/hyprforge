//! The real [`BluetoothBackend`], talking to BlueZ on the system bus.
//!
//! Everything here is D-Bus mechanics. The decisions — what a device
//! looks like once read, how the list is ordered, what an unpaired
//! device is told — live in [`crate::types`] and [`crate::backend`],
//! where they can be tested on a machine with no `bluetoothd` at all.
//! What is left here is the part that can only be checked against the
//! service itself, which is what the `#[ignore]`d live test in
//! `tests/live_bluez.rs` is for.
//!
//! # Nothing waits forever
//!
//! Every call is wrapped in a timeout. BlueZ blocks on real radio
//! hardware: `Connect()` negotiates a link with a remote device that may
//! be out of range or busy pairing with something else. It is exactly
//! the class `hyprforge_process::output` exists for, one transport
//! further out.

use crate::backend::BluetoothBackend;
use crate::types::{Address, AdapterState, BluetoothError, Device, DeviceKind, Status};
use std::collections::HashMap;
use std::future::Future;
use std::time::Duration;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue};
use zbus::Connection;

/// Ordinary calls: a property read, a list, a method that does not touch
/// the radio.
pub const TIMEOUT: Duration = Duration::from_secs(5);

/// `Connect()`. Deliberately far longer than [`TIMEOUT`]: this covers a
/// real link negotiation with a remote radio, and a five-second cap
/// would report a working headset as broken on any slow pairing. It is
/// still a cap — a connect that never resolves is a spinner forever
/// otherwise.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// Pairing. Longer than everything else here because BlueZ does not
/// answer until the conversation finishes, and part of that conversation
/// is a person reading six digits off two screens. Still bounded: a far
/// end that walks away must not leave the screen waiting forever.
pub const PAIR_TIMEOUT: Duration = Duration::from_secs(120);

#[zbus::proxy(
    interface = "org.freedesktop.DBus.ObjectManager",
    default_service = "org.bluez",
    default_path = "/"
)]
trait ObjectManagerDbus {
    fn get_managed_objects(
        &self,
    ) -> zbus::Result<HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>>;
}

#[zbus::proxy(
    interface = "org.bluez.Adapter1",
    default_service = "org.bluez"
)]
trait AdapterDbus {
    fn start_discovery(&self) -> zbus::Result<()>;
    fn stop_discovery(&self) -> zbus::Result<()>;
    fn remove_device(&self, device: &ObjectPath<'_>) -> zbus::Result<()>;

    #[zbus(property)]
    fn powered(&self) -> zbus::Result<bool>;
    #[zbus(property)]
    fn set_powered(&self, powered: bool) -> zbus::Result<()>;
    #[zbus(property)]
    fn discovering(&self) -> zbus::Result<bool>;
    #[zbus(property)]
    fn alias(&self) -> zbus::Result<String>;
    /// Documented as experimental and readonly, and genuinely absent on
    /// some BlueZ builds — read through `GetManagedObjects`'s property
    /// map rather than this proxy method, so its absence is a `None`
    /// and not a failed call. Kept here only to name the property.
    #[allow(dead_code)]
    #[zbus(property)]
    fn power_state(&self) -> zbus::Result<String>;
}

#[zbus::proxy(
    interface = "org.bluez.Device1",
    default_service = "org.bluez"
)]
trait DeviceDbus {
    fn connect(&self) -> zbus::Result<()>;
    fn disconnect(&self) -> zbus::Result<()>;
    fn pair(&self) -> zbus::Result<()>;
    fn cancel_pairing(&self) -> zbus::Result<()>;

    #[zbus(property)]
    fn set_trusted(&self, trusted: bool) -> zbus::Result<()>;
}

/// Bounds a call and turns a D-Bus failure into something a screen can
/// say out loud.
async fn bounded<T>(
    limit: Duration,
    call: impl Future<Output = zbus::Result<T>>,
) -> Result<T, BluetoothError> {
    match tokio::time::timeout(limit, call).await {
        Err(_elapsed) => Err(BluetoothError::TimedOut(limit)),
        Ok(Ok(value)) => Ok(value),
        Ok(Err(e)) => Err(classify(e)),
    }
}

/// Which failures mean "BlueZ isn't there" and which mean "BlueZ said
/// no".
///
/// Collapsing the two would put "no devices nearby" on screen for a
/// machine whose `bluetooth.service` is stopped, which is the mistake
/// `hyprforge-network`'s equivalent function exists to avoid making
/// twice. Everything unrecognised stays [`BluetoothError::Refused`]
/// carrying the original text, because a message we did not anticipate
/// is still more use than one we invented.
fn classify(e: zbus::Error) -> BluetoothError {
    if let zbus::Error::MethodError(name, _, _) = &e {
        let name = name.as_str();
        if name.ends_with(".ServiceUnknown") || name.ends_with(".NameHasNoOwner") {
            return BluetoothError::Unavailable;
        }
        if name.starts_with("org.bluez.Error.") {
            return BluetoothError::Refused(e.to_string());
        }
        return BluetoothError::Refused(e.to_string());
    }
    match e {
        // No bus to talk to at all.
        zbus::Error::Address(_) | zbus::Error::InputOutput(_) => BluetoothError::Unavailable,
        other => BluetoothError::Refused(other.to_string()),
    }
}

/// Reads one property out of `GetManagedObjects`'s already-fetched map,
/// as a concrete type.
///
/// `TryFrom<&OwnedValue>` returning `Err` is treated the same as the key
/// being absent: BlueZ's own optional properties (`Name`, `Icon`,
/// `RSSI`) are simply missing from the map for a device that has never
/// reported them, rather than present with some placeholder value, but
/// reading defensively here means a surprising variant type degrades to
/// "not known" instead of failing the whole device.
fn prop<T>(props: &HashMap<String, OwnedValue>, key: &str) -> Option<T>
where
    T: TryFrom<OwnedValue>,
{
    props.get(key).and_then(|v| T::try_from(v.clone()).ok())
}

/// BlueZ, as this crate uses it.
pub struct BlueZBackend {
    connection: Connection,
}

impl BlueZBackend {
    /// Opens the system bus.
    ///
    /// Failing here is [`BluetoothError::Unavailable`] rather than a
    /// panic or an empty backend: a machine without `bluetoothd` is a
    /// supported machine, and the screen's job is to say so.
    pub async fn connect() -> Result<Self, BluetoothError> {
        let connection = tokio::time::timeout(TIMEOUT, Connection::system())
            .await
            .map_err(|_| BluetoothError::TimedOut(TIMEOUT))?
            .map_err(classify)?;
        Ok(BlueZBackend { connection })
    }

    async fn managed_objects(
        &self,
    ) -> Result<HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>, BluetoothError>
    {
        let manager = bounded(TIMEOUT, ObjectManagerDbusProxy::new(&self.connection)).await?;
        bounded(TIMEOUT, manager.get_managed_objects()).await
    }

    /// The path of the lowest-numbered `Adapter1` BlueZ reports.
    ///
    /// Resolved per call rather than cached, because a USB dongle can
    /// appear and disappear while the screen is open and a cached path
    /// would outlive the adapter it names. Chosen by [`first_adapter`]
    /// rather than whichever comes first: the objects arrive as a
    /// `HashMap`, so "first" was a different adapter from one call to the
    /// next on a machine with two.
    async fn adapter_path(&self) -> Result<OwnedObjectPath, BluetoothError> {
        let objects = self.managed_objects().await?;
        first_adapter(
            objects
                .into_iter()
                .filter(|(_, ifaces)| ifaces.contains_key("org.bluez.Adapter1"))
                .map(|(path, _)| path),
        )
        .ok_or(BluetoothError::NoAdapter)
    }

    async fn adapter(&self) -> Result<AdapterDbusProxy<'_>, BluetoothError> {
        let path = self.adapter_path().await?;
        bounded(
            TIMEOUT,
            AdapterDbusProxy::builder(&self.connection)
                .path(path)
                .map_err(classify)?
                .build(),
        )
        .await
    }

    async fn device_proxy(&self, address: &Address) -> Result<DeviceDbusProxy<'_>, BluetoothError> {
        let path = self.device_path(address).await?;
        bounded(
            TIMEOUT,
            DeviceDbusProxy::builder(&self.connection)
                .path(path)
                .map_err(classify)?
                .build(),
        )
        .await
    }

    /// The object path of the `Device1` with this address, under the
    /// current adapter.
    ///
    /// `Device` carries no D-Bus path on purpose — keeping the model
    /// free of bus types is what lets the mock exist — so the path is
    /// resolved again at the point it is needed. An address that has
    /// since vanished is a real outcome: BlueZ's object tree churns
    /// during discovery.
    async fn device_path(&self, address: &Address) -> Result<OwnedObjectPath, BluetoothError> {
        let adapter_path = self.adapter_path().await?;
        let objects = self.managed_objects().await?;
        for (path, ifaces) in objects {
            if !is_under(path.as_str(), adapter_path.as_str()) {
                continue;
            }
            let Some(dev) = ifaces.get("org.bluez.Device1") else {
                continue;
            };
            if prop::<String>(dev, "Address").as_deref() == Some(address.as_str()) {
                return Ok(path);
            }
        }
        Err(BluetoothError::Refused(
            "That device is no longer known to BlueZ.".to_string(),
        ))
    }

    /// Turns one `Device1` property map into a [`Device`].
    ///
    /// `Name`, `Icon` and `RSSI` are documented as optional and are
    /// genuinely absent for a device BlueZ has not yet resolved or is
    /// not currently advertising — reading them with [`prop`] rather
    /// than an infallible accessor is what keeps one such device from
    /// failing the whole list.
    fn read_device(props: &HashMap<String, OwnedValue>) -> Option<Device> {
        let address = prop::<String>(props, "Address")?;
        // `Alias` always exists — BlueZ falls back to `Name` and then to
        // the address itself — but is read defensively anyway, because a
        // device with a missing `Alias` is still worth listing under its
        // address rather than dropping.
        let alias = prop::<String>(props, "Alias").unwrap_or_else(|| address.clone());
        Some(Device {
            address: Address::new(address),
            alias,
            name: prop::<String>(props, "Name"),
            kind: DeviceKind::from_icon(prop::<String>(props, "Icon").as_deref()),
            paired: prop::<bool>(props, "Paired").unwrap_or(false),
            trusted: prop::<bool>(props, "Trusted").unwrap_or(false),
            connected: prop::<bool>(props, "Connected").unwrap_or(false),
            rssi: prop::<i16>(props, "RSSI"),
        })
    }
}

#[async_trait::async_trait]
impl BluetoothBackend for BlueZBackend {
    async fn status(&self) -> Result<Status, BluetoothError> {
        let adapter = self.adapter().await?;

        // `PowerState` is documented experimental and may not exist on
        // every BlueZ build, so its absence falls back to `Powered`
        // rather than being treated as an error.
        let state = match bounded(TIMEOUT, adapter.power_state()).await {
            Ok(power_state) => match power_state.as_str() {
                "off-blocked" => AdapterState::HardwareBlocked,
                "off-enabling" | "on-disabling" => AdapterState::Changing,
                "on" => AdapterState::On,
                _ => AdapterState::Off,
            },
            Err(_) => {
                if bounded(TIMEOUT, adapter.powered()).await? {
                    AdapterState::On
                } else {
                    AdapterState::Off
                }
            }
        };

        Ok(Status {
            state,
            discovering: bounded(TIMEOUT, adapter.discovering()).await?,
            alias: bounded(TIMEOUT, adapter.alias()).await?,
        })
    }

    async fn devices(&self) -> Result<Vec<Device>, BluetoothError> {
        let adapter_path = self.adapter_path().await?;
        let objects = self.managed_objects().await?;
        let mut devices = Vec::new();
        for (path, ifaces) in objects {
            if !is_under(path.as_str(), adapter_path.as_str()) {
                continue;
            }
            let Some(dev_props) = ifaces.get("org.bluez.Device1") else {
                continue;
            };
            // A device that vanished mid-enumeration, or whose required
            // fields are missing outright, is skipped rather than
            // failing the whole list — BlueZ's object tree churns
            // constantly during discovery. Optional fields are already
            // handled inside `read_device` via `prop`.
            if let Some(device) = Self::read_device(dev_props) {
                devices.push(device);
            }
        }
        Ok(devices)
    }

    async fn set_discovery(&self, on: bool) -> Result<(), BluetoothError> {
        let adapter = self.adapter().await?;
        if on {
            bounded(TIMEOUT, adapter.start_discovery()).await
        } else {
            bounded(TIMEOUT, adapter.stop_discovery()).await
        }
    }

    async fn set_powered(&self, on: bool) -> Result<(), BluetoothError> {
        let adapter = self.adapter().await?;
        bounded(TIMEOUT, adapter.set_powered(on)).await
    }

    async fn pair(&self, address: &Address) -> Result<(), BluetoothError> {
        let device = self.device_proxy(address).await?;
        // `PAIR_TIMEOUT`, not `CONNECT_TIMEOUT`: BlueZ does not answer
        // this until the pairing conversation is over, and that includes
        // however long a person takes to look at two screens and decide
        // the digits match. A radio's timeout is the wrong unit.
        bounded(PAIR_TIMEOUT, device.pair()).await
    }

    async fn cancel_pairing(&self, address: &Address) -> Result<(), BluetoothError> {
        let device = self.device_proxy(address).await?;
        // Short: this is the *abandon* path, and it must not itself wait
        // out a pairing that has already stopped answering.
        bounded(TIMEOUT, device.cancel_pairing()).await
    }

    async fn connect(&self, address: &Address) -> Result<(), BluetoothError> {
        let device = self.device_proxy(address).await?;
        bounded(CONNECT_TIMEOUT, device.connect()).await
    }

    async fn disconnect(&self, address: &Address) -> Result<(), BluetoothError> {
        let device = self.device_proxy(address).await?;
        bounded(TIMEOUT, device.disconnect()).await
    }

    async fn set_trusted(&self, address: &Address, trusted: bool) -> Result<(), BluetoothError> {
        let device = self.device_proxy(address).await?;
        bounded(TIMEOUT, device.set_trusted(trusted)).await
    }

    async fn battery(&self, address: &Address) -> Result<Option<u8>, BluetoothError> {
        // From the same `GetManagedObjects` answer `devices` reads, found
        // by `Address` as `device_path` does — no per-device call, and a
        // device that is gone is the same refusal it gives there.
        let adapter_path = self.adapter_path().await?;
        let objects = self.managed_objects().await?;
        for (path, ifaces) in &objects {
            if !is_under(path.as_str(), adapter_path.as_str()) {
                continue;
            }
            let Some(dev) = ifaces.get("org.bluez.Device1") else {
                continue;
            };
            if prop::<String>(dev, "Address").as_deref() == Some(address.as_str()) {
                return battery_of(ifaces);
            }
        }
        Err(BluetoothError::Refused(
            "That device is no longer known to BlueZ.".to_string(),
        ))
    }

    async fn forget(&self, address: &Address) -> Result<(), BluetoothError> {
        // Forgetting is `Adapter1.RemoveDevice(o)`, not a method on
        // `Device1` — BlueZ models "stop remembering this device" as
        // something the adapter does, not the device.
        let device_path = self.device_path(address).await?;
        let adapter = self.adapter().await?;
        bounded(TIMEOUT, adapter.remove_device(&device_path.as_ref())).await
    }
}

/// The battery one device reports, from its object's interfaces:
/// `org.bluez.Battery1` → `Percentage`, a byte.
///
/// `Ok(None)` is "this device has no `Battery1`" — most do not — and is not
/// zero. A `Battery1` that is there but whose `Percentage` is missing or
/// not a byte is an error, not `None`: a battery that could not be read is
/// not a device with none.
pub(crate) fn battery_of(
    ifaces: &HashMap<String, HashMap<String, OwnedValue>>,
) -> Result<Option<u8>, BluetoothError> {
    let Some(battery) = ifaces.get("org.bluez.Battery1") else {
        return Ok(None);
    };
    prop::<u8>(battery, "Percentage").map(Some).ok_or_else(|| {
        BluetoothError::Refused("This device reports a battery this client can't read.".to_string())
    })
}

/// The adapter to use out of several: `hci0` before `hci1` before
/// `hci10`. Shorter first, then by text, which is numeric order for
/// BlueZ's `/org/bluez/hciN` paths and a stable order for anything else.
fn first_adapter(paths: impl Iterator<Item = OwnedObjectPath>) -> Option<OwnedObjectPath> {
    paths.min_by(|a, b| {
        (a.as_str().len(), a.as_str()).cmp(&(b.as_str().len(), b.as_str()))
    })
}

/// Whether `path` is an object under `adapter` — a device of it.
///
/// With the separator, not a bare `starts_with`: `/org/bluez/hci1` is a
/// prefix of `/org/bluez/hci10/dev_…`, so the bare test listed the other
/// adapter's devices as this one's.
fn is_under(path: &str, adapter: &str) -> bool {
    path.strip_prefix(adapter).is_some_and(|rest| rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Value;

    fn path(p: &str) -> OwnedObjectPath {
        OwnedObjectPath::try_from(p).unwrap()
    }

    #[test]
    fn the_same_adapter_is_chosen_whatever_order_bluez_lists_them_in() {
        for order in [["/org/bluez/hci1", "/org/bluez/hci0"], ["/org/bluez/hci0", "/org/bluez/hci1"]] {
            let chosen = first_adapter(order.into_iter().map(path));
            assert_eq!(chosen.as_ref().map(|p| p.as_str()), Some("/org/bluez/hci0"));
        }
        let chosen = first_adapter(["/org/bluez/hci10", "/org/bluez/hci2"].into_iter().map(path));
        assert_eq!(chosen.as_ref().map(|p| p.as_str()), Some("/org/bluez/hci2"));
    }

    #[test]
    fn a_device_of_hci10_is_not_a_device_of_hci1() {
        assert!(is_under("/org/bluez/hci1/dev_AA_BB", "/org/bluez/hci1"));
        assert!(!is_under("/org/bluez/hci10/dev_AA_BB", "/org/bluez/hci1"));
        assert!(!is_under("/org/bluez/hci1", "/org/bluez/hci1"), "the adapter is not its own device");
    }

    fn owned(v: Value<'_>) -> OwnedValue {
        OwnedValue::try_from(v).expect("test value converts")
    }

    #[test]
    fn connecting_is_given_longer_than_a_property_read_but_is_still_bounded() {
        assert!(CONNECT_TIMEOUT > TIMEOUT);
        assert!(CONNECT_TIMEOUT <= Duration::from_secs(60));
    }

    /// The mechanical check for the single most likely bug in this file:
    /// an optional property missing from the map must read as `None`,
    /// not fail the whole device.
    #[test]
    fn a_device_missing_every_optional_property_still_reads() {
        let mut props: HashMap<String, OwnedValue> = HashMap::new();
        props.insert("Address".into(), owned(Value::from("AA:BB:CC:DD:EE:FF")));
        props.insert("Alias".into(), owned(Value::from("AA-BB-CC-DD-EE-FF")));
        props.insert("Paired".into(), OwnedValue::from(true));
        props.insert("Trusted".into(), OwnedValue::from(false));
        props.insert("Connected".into(), OwnedValue::from(false));
        // Deliberately no Name, Icon or RSSI.

        let device = BlueZBackend::read_device(&props).expect("a device with the required fields reads");
        assert_eq!(device.name, None);
        assert_eq!(device.kind, DeviceKind::Unknown);
        assert_eq!(device.rssi, None);
        assert!(device.paired);
    }

    /// A device with no `Address` cannot be identified at all, and is
    /// the one case `read_device` genuinely drops rather than defaulting.
    #[test]
    fn a_device_with_no_address_is_not_readable() {
        let props: HashMap<String, OwnedValue> = HashMap::new();
        assert!(BlueZBackend::read_device(&props).is_none());
    }

    // NOTE: no machine this was written on had a device reporting
    // `org.bluez.Battery1`, so there is no captured sample to build these
    // from (the spec forbids writing the fixture from the documentation).
    // They pin the decision; the live test asks the real service about the
    // type once a device reports a battery.

    fn ifaces(battery: Option<OwnedValue>) -> HashMap<String, HashMap<String, OwnedValue>> {
        let mut all = HashMap::new();
        all.insert("org.bluez.Device1".to_string(), HashMap::new());
        if let Some(value) = battery {
            all.insert(
                "org.bluez.Battery1".to_string(),
                HashMap::from([("Percentage".to_string(), value)]),
            );
        }
        all
    }

    #[test]
    fn battery_is_read_from_battery1_percentage_as_bluez_types_it() {
        assert_eq!(battery_of(&ifaces(Some(OwnedValue::from(80u8)))).unwrap(), Some(80));
        assert_eq!(battery_of(&ifaces(Some(OwnedValue::from(0u8)))).unwrap(), Some(0), "an empty battery is 0, and reported");
    }

    #[test]
    fn a_device_without_battery1_has_no_battery_rather_than_zero() {
        assert_eq!(battery_of(&ifaces(None)).unwrap(), None);
    }

    #[test]
    fn a_battery1_whose_percentage_is_not_a_byte_is_an_error_not_no_battery() {
        let wrong_type = battery_of(&ifaces(Some(OwnedValue::from(80u32))));
        assert!(matches!(wrong_type, Err(BluetoothError::Refused(_))), "{wrong_type:?}");
    }

    #[test]
    fn a_battery1_with_no_percentage_is_an_error_not_no_battery() {
        let mut all = ifaces(None);
        all.insert("org.bluez.Battery1".to_string(), HashMap::new());
        assert!(matches!(battery_of(&all), Err(BluetoothError::Refused(_))));
    }
}
