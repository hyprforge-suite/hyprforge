//! The real [`BatteryBackend`], talking to UPower on the system bus.
//!
//! Everything here is D-Bus mechanics: which device is "the" battery, and
//! how its raw properties map to [`BatteryState`] and a rounded
//! percentage, are pure functions kept testable without a bus — see
//! [`crate::types`] for the ones that live above this line, and this
//! file's own `#[cfg(test)]` block for the two (`duration_from_upower_seconds`,
//! `percentage_from_upower`) that are D-Bus-adjacent enough to live
//! here instead.

use crate::backend::BatteryBackend;
use crate::types::{
    BatteryError, BatteryHealth, BatteryInfo, BatteryState, HistoryPoint,
};
use std::time::{Duration, UNIX_EPOCH};
use zbus::zvariant::OwnedObjectPath;
use zbus::Connection;

/// A property read or an `EnumerateDevices` call — nothing here waits on
/// hardware the way NetworkManager's activation does, so one bound
/// covers everything.
pub const TIMEOUT: Duration = Duration::from_secs(5);

/// `UP_DEVICE_KIND_BATTERY` from upower's own headers.
///
/// Not sufficient on its own to identify *the* battery: a wireless mouse
/// or a Bluetooth headset also reports `Type == Battery`. `power_supply`
/// and `is_present`, checked alongside it in
/// [`UPowerBackend::system_battery_device`], are what narrow it down to
/// the battery that keeps the machine itself running.
const DEVICE_TYPE_BATTERY: u32 = 2;

/// The most samples one `GetHistory` will be asked for. UPower treats the
/// `resolution` argument as a count of points, so this bounds what a
/// reply allocates (a `(u32, f64, u32)` is 16 bytes: 16kB at the cap)
/// whatever a caller passes.
pub const MAX_HISTORY_POINTS: u32 = 1000;

/// The longest span one `GetHistory` will be asked for: UPower keeps a
/// week of charge history, so asking for more only asks for the same.
pub const MAX_HISTORY_SPAN: Duration = Duration::from_secs(7 * 24 * 3600);

#[zbus::proxy(
    interface = "org.freedesktop.UPower",
    default_service = "org.freedesktop.UPower",
    default_path = "/org/freedesktop/UPower"
)]
trait UPowerManagerDbus {
    fn enumerate_devices(&self) -> zbus::Result<Vec<OwnedObjectPath>>;
}

#[zbus::proxy(
    interface = "org.freedesktop.UPower.Device",
    default_service = "org.freedesktop.UPower"
)]
trait UPowerDeviceDbus {
    #[zbus(property, name = "Type")]
    fn kind(&self) -> zbus::Result<u32>;
    #[zbus(property)]
    fn state(&self) -> zbus::Result<u32>;
    #[zbus(property)]
    fn percentage(&self) -> zbus::Result<f64>;
    #[zbus(property)]
    fn time_to_empty(&self) -> zbus::Result<i64>;
    #[zbus(property)]
    fn time_to_full(&self) -> zbus::Result<i64>;
    /// "if the power device is a battery that this machine cannot live
    /// without" — UPower's own words. A wireless mouse's battery answers
    /// `false` here; the laptop's own battery answers `true`.
    #[zbus(property)]
    fn power_supply(&self) -> zbus::Result<bool>;
    #[zbus(property)]
    fn is_present(&self) -> zbus::Result<bool>;
    /// The battery's full-charge capacity as a percent of when it was new;
    /// `0` when the battery does not report it.
    #[zbus(property)]
    fn capacity(&self) -> zbus::Result<f64>;
    /// `-1` when the battery does not count cycles.
    #[zbus(property)]
    fn charge_cycles(&self) -> zbus::Result<i32>;
    /// `(time, value, state)`, newest first. `kind` is `"charge"`.
    fn get_history(
        &self,
        kind: &str,
        timespan: u32,
        resolution: u32,
    ) -> zbus::Result<Vec<(u32, f64, u32)>>;
}

/// Bounds a call and turns a D-Bus failure into something a screen can
/// say out loud.
async fn bounded<T>(
    limit: Duration,
    call: impl std::future::Future<Output = zbus::Result<T>>,
) -> Result<T, BatteryError> {
    match tokio::time::timeout(limit, call).await {
        Err(_elapsed) => Err(BatteryError::TimedOut(limit)),
        Ok(Ok(value)) => Ok(value),
        Ok(Err(e)) => Err(classify(e)),
    }
}

/// Which failures mean "UPower isn't there" and which mean "UPower said
/// no". Collapsing the two would put a specific-looking battery reading
/// on screen for a machine whose UPower is simply not running — the
/// mistake this project keeps finding in every D-Bus-backed module.
fn classify(e: zbus::Error) -> BatteryError {
    if let zbus::Error::MethodError(name, _, _) = &e {
        let name = name.as_str();
        if name.ends_with(".ServiceUnknown") || name.ends_with(".NameHasNoOwner") {
            return BatteryError::Unavailable;
        }
        return BatteryError::Refused(e.to_string());
    }
    match e {
        zbus::Error::Address(_) | zbus::Error::InputOutput(_) => BatteryError::Unavailable,
        other => BatteryError::Refused(other.to_string()),
    }
}

/// UPower reports `TimeToEmpty`/`TimeToFull` as signed seconds, `0` while
/// it is still estimating. Neither a negative value (never documented,
/// and `Duration` cannot represent one) nor that estimating-`0` is a real
/// duration — both become "nothing to say yet" rather than a `Duration`
/// construction that would panic, or a claim of "zero time left" nobody
/// asked for.
fn duration_from_upower_seconds(seconds: i64) -> Option<Duration> {
    if seconds <= 0 {
        return None;
    }
    Some(Duration::from_secs(seconds as u64))
}

/// UPower's `Percentage` is a `d` and can, on some hardware, briefly
/// report a shade outside 0..=100 while the fuel gauge settles. Rounding
/// and clamping once, here, is what lets [`BatteryInfo::percentage`]
/// promise 0..=100 to everything above it without every caller re-doing
/// the check.
fn percentage_from_upower(value: f64) -> u8 {
    value.round().clamp(0.0, 100.0) as u8
}

/// UPower's `Capacity` and `ChargeCycles`, as a [`BatteryHealth`].
///
/// `None` when `Capacity` is not a real reading: UPower answers `0` for a
/// battery that does not report it, and showing "0% of new" for that
/// would say the battery is dead. Cycles of `-1` are "not counted", and so
/// is `0`: many ACPI batteries report 0 when they do not count at all, and a
/// battery that really is new says "0 cycles" no more usefully than
/// nothing. Either way it is left out and never shown as zero.
pub fn health_from_upower(capacity: f64, cycles: i32) -> Option<BatteryHealth> {
    if !capacity.is_finite() || capacity <= 0.0 {
        return None;
    }
    Some(BatteryHealth {
        capacity_percent: capacity.round().clamp(0.0, 100.0) as u8,
        charge_cycles: u32::try_from(cycles).ok().filter(|&c| c > 0),
    })
}

/// `GetHistory`'s `(time, value, state)` rows, newest first on the wire,
/// as [`HistoryPoint`]s oldest first.
///
/// The state is read through [`BatteryState::from_upower`], the same
/// mapping the current reading uses, so a real empty battery is `Empty`
/// and a battery held at its charge limit is `PendingCharge`.
///
/// A row of `(t, 0, 0)` is UPower's "nothing recorded": a gap (percent
/// `None`, state `Unknown`), not a battery at 0%. UPower also ends the
/// list with such a row carrying the same timestamp as the one before it;
/// that is a zero-width gap and is dropped. A capture spanning a sleep has
/// not been seen, so a gap in the middle of a history is the documented
/// shape, not an observed one.
pub fn history_from_upower(raw: &[(u32, f64, u32)]) -> Vec<HistoryPoint> {
    let mut rows = raw;
    if let [.., (prev_time, _, _), (last_time, value, state)] = rows {
        if *value == 0.0 && *state == 0 && prev_time == last_time {
            rows = &rows[..rows.len() - 1];
        }
    }
    rows.iter()
        .rev()
        .map(|&(time, value, state)| {
            let gap = value == 0.0 && state == 0;
            HistoryPoint {
                at: UNIX_EPOCH + Duration::from_secs(u64::from(time)),
                percent: (!gap && value.is_finite()).then(|| value.clamp(0.0, 100.0) as f32),
                state: BatteryState::from_upower(state),
            }
        })
        .collect()
}

/// The `(timespan, resolution)` seconds-and-count arguments for a request,
/// capped. `None` when nothing was asked for.
fn history_request(span: Duration, points: u32) -> Option<(u32, u32)> {
    if span.is_zero() || points == 0 {
        return None;
    }
    let span = span.min(MAX_HISTORY_SPAN).as_secs() as u32;
    Some((span, points.min(MAX_HISTORY_POINTS)))
}

/// UPower, as this crate uses it.
pub struct UPowerBackend {
    connection: Connection,
}

impl UPowerBackend {
    /// Opens the system bus.
    ///
    /// Failing here is [`BatteryError::Unavailable`] rather than a panic:
    /// UPower is D-Bus-activated on most systems, so this can fail simply
    /// because the system bus itself is unreachable, which is a state the
    /// screen has to describe, not crash on.
    pub async fn connect() -> Result<Self, BatteryError> {
        let connection = tokio::time::timeout(TIMEOUT, Connection::system())
            .await
            .map_err(|_| BatteryError::TimedOut(TIMEOUT))?
            .map_err(classify)?;
        Ok(UPowerBackend { connection })
    }

    /// The one device this crate calls "the battery": `Type == Battery`,
    /// `PowerSupply == true`, `IsPresent == true`. `Ok(None)` when no
    /// device matches — a desktop with only `AC`, which is a normal
    /// machine and not a UPower failure.
    async fn system_battery_device(&self) -> Result<Option<UPowerDeviceDbusProxy<'_>>, BatteryError> {
        let manager = bounded(TIMEOUT, UPowerManagerDbusProxy::new(&self.connection)).await?;
        let paths = bounded(TIMEOUT, manager.enumerate_devices()).await?;
        for path in paths {
            let device = bounded(
                TIMEOUT,
                UPowerDeviceDbusProxy::builder(&self.connection)
                    .path(path)
                    .map_err(classify)?
                    .build(),
            )
            .await?;
            if bounded(TIMEOUT, device.kind()).await? != DEVICE_TYPE_BATTERY {
                continue;
            }
            if !bounded(TIMEOUT, device.power_supply()).await? {
                continue;
            }
            if !bounded(TIMEOUT, device.is_present()).await? {
                continue;
            }
            return Ok(Some(device));
        }
        Ok(None)
    }
}

#[async_trait::async_trait]
impl BatteryBackend for UPowerBackend {
    async fn battery(&self) -> Result<Option<BatteryInfo>, BatteryError> {
        let Some(device) = self.system_battery_device().await? else {
            return Ok(None);
        };
        let percentage = percentage_from_upower(bounded(TIMEOUT, device.percentage()).await?);
        let state = BatteryState::from_upower(bounded(TIMEOUT, device.state()).await?);
        let time_to_empty =
            duration_from_upower_seconds(bounded(TIMEOUT, device.time_to_empty()).await?);
        let time_to_full =
            duration_from_upower_seconds(bounded(TIMEOUT, device.time_to_full()).await?);
        Ok(Some(BatteryInfo { percentage, state, time_to_empty, time_to_full }))
    }

    async fn health(&self) -> Result<Option<BatteryHealth>, BatteryError> {
        let Some(device) = self.system_battery_device().await? else {
            return Ok(None);
        };
        let capacity = bounded(TIMEOUT, device.capacity()).await?;
        let cycles = bounded(TIMEOUT, device.charge_cycles()).await?;
        Ok(health_from_upower(capacity, cycles))
    }

    async fn history(
        &self,
        span: Duration,
        points: u32,
    ) -> Result<Vec<HistoryPoint>, BatteryError> {
        let Some((timespan, resolution)) = history_request(span, points) else {
            return Ok(Vec::new());
        };
        let Some(device) = self.system_battery_device().await? else {
            return Ok(Vec::new());
        };
        let raw = bounded(TIMEOUT, device.get_history("charge", timespan, resolution)).await?;
        let mut history = history_from_upower(&raw);
        // UPower treats `resolution` as a hint; the cap on what comes back
        // is ours to keep, keeping the newest.
        let excess = history.len().saturating_sub(MAX_HISTORY_POINTS as usize);
        history.drain(..excess);
        Ok(history)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_or_negative_upower_duration_is_treated_as_still_estimating() {
        assert_eq!(duration_from_upower_seconds(0), None);
        assert_eq!(duration_from_upower_seconds(-1), None, "UPower has never documented a negative value, and Duration cannot hold one");
    }

    #[test]
    fn a_positive_upower_duration_converts_directly_to_seconds() {
        assert_eq!(duration_from_upower_seconds(90), Some(Duration::from_secs(90)));
    }

    #[test]
    fn percentage_rounds_to_the_nearest_whole_number() {
        assert_eq!(percentage_from_upower(42.4), 42);
        assert_eq!(percentage_from_upower(42.5), 43);
    }

    /// The fuel gauge briefly reporting outside 0..=100 must not become a
    /// percentage nothing above this line can trust to be in range.
    #[test]
    fn percentage_is_clamped_to_0_through_100_even_if_upower_reports_outside_it() {
        assert_eq!(percentage_from_upower(-3.0), 0);
        assert_eq!(percentage_from_upower(103.2), 100);
    }

    /// Parses `busctl call … GetHistory` text: `a(udu) N t v s t v s …`.
    fn parse_busctl_history(text: &str) -> Vec<(u32, f64, u32)> {
        let mut words = text.split_whitespace();
        assert_eq!(words.next(), Some("a(udu)"));
        let fields: usize = words.next().unwrap().parse().unwrap();
        let rest: Vec<&str> = words.collect();
        assert_eq!(rest.len(), fields * 3, "the capture must be whole rows");
        rest.chunks(3)
            .map(|r| (r[0].parse().unwrap(), r[1].parse().unwrap(), r[2].parse().unwrap()))
            .collect()
    }

    const SAMPLE: &str = include_str!("../tests/fixtures/upower-history.txt");

    #[test]
    fn history_parses_the_sample_upower_gave_on_this_machine() {
        let raw = parse_busctl_history(SAMPLE);
        let history = history_from_upower(&raw);
        // The capture's trailing `(t, 0, 0)` shares the previous row's
        // timestamp, so it is dropped.
        assert_eq!(history.len(), raw.len() - 1);
        // The capture's newest row, first on the wire, is last here.
        let newest = history.last().unwrap();
        assert_eq!((newest.state, newest.percent), (BatteryState::PendingCharge, Some(89.0)));
        assert_eq!(newest.at, UNIX_EPOCH + Duration::from_secs(u64::from(raw[0].0)));
        assert_eq!(newest.percent, Some(raw[0].1 as f32));
        // The capture covers a charge and a discharge, so both are read.
        assert!(history.iter().any(|p| p.state == BatteryState::Charging));
        assert!(history.iter().any(|p| p.state == BatteryState::Discharging));
        assert!(history.iter().flat_map(|p| p.percent).all(|p| (0.0..=100.0).contains(&p)));
    }

    #[test]
    fn history_comes_back_oldest_first() {
        let history = history_from_upower(&parse_busctl_history(SAMPLE));
        assert!(history.windows(2).all(|w| w[0].at <= w[1].at));
        assert!(history.first().unwrap().at < history.last().unwrap().at);
    }

    #[test]
    fn an_unknown_entry_at_zero_is_a_gap_not_an_empty_battery() {
        let history = history_from_upower(&[(200, 50.0, 2), (150, 0.0, 0), (100, 60.0, 1)]);
        assert_eq!(history[1].percent, None);
        assert_eq!(history[1].state, BatteryState::Unknown);
        assert_eq!(history.len(), 3);
        // A battery that really is empty says so in its state.
        let empty = history_from_upower(&[(100, 0.0, 3)]);
        assert_eq!(empty[0].percent, Some(0.0));
        assert_eq!(empty[0].state, BatteryState::Empty);
    }

    #[test]
    fn the_trailing_boundary_row_is_dropped_but_a_gap_with_its_own_time_stays() {
        // Same timestamp as the row before it: zero-width, dropped.
        let end = history_from_upower(&[(200, 50.0, 2), (100, 60.0, 2), (100, 0.0, 0)]);
        assert_eq!(end.len(), 2);
        // Its own timestamp, even as the last row: a real gap.
        let own = history_from_upower(&[(200, 50.0, 2), (100, 60.0, 2), (50, 0.0, 0)]);
        assert_eq!(own.len(), 3);
        assert_eq!(own[0].percent, None);
    }

    #[test]
    fn history_states_use_the_same_vocabulary_as_the_current_reading() {
        let state = |code| history_from_upower(&[(1, 50.0, code)])[0].state;
        assert_eq!(state(5), BatteryState::PendingCharge);
        assert_eq!(state(6), BatteryState::PendingDischarge);
        assert_eq!(state(3), BatteryState::Empty);
        assert_eq!(state(4), BatteryState::FullyCharged);
        assert_eq!(state(99), BatteryState::Unknown);
    }

    #[test]
    fn capacity_is_a_whole_percent_of_new() {
        assert_eq!(health_from_upower(85.54, 207).unwrap().capacity_percent, 86);
        assert_eq!(health_from_upower(103.0, 1).unwrap().capacity_percent, 100);
    }

    #[test]
    fn a_battery_that_reports_no_capacity_has_no_health() {
        assert_eq!(health_from_upower(0.0, 12), None);
        assert_eq!(health_from_upower(f64::NAN, 12), None);
    }

    #[test]
    fn unknown_charge_cycles_are_left_out_not_shown_as_zero() {
        assert_eq!(health_from_upower(90.0, -1).unwrap().charge_cycles, None);
        assert_eq!(health_from_upower(90.0, 0).unwrap().charge_cycles, None);
        assert_eq!(health_from_upower(90.0, 1).unwrap().charge_cycles, Some(1));
        assert_eq!(health_from_upower(90.0, 207).unwrap().charge_cycles, Some(207));
    }

    #[test]
    fn a_history_request_is_capped_so_its_reply_has_a_known_size() {
        let day = Duration::from_secs(86_400);
        assert_eq!(history_request(day, 96), Some((86_400, 96)));
        assert_eq!(history_request(Duration::from_secs(u64::MAX), u32::MAX), Some((7 * 24 * 3600, MAX_HISTORY_POINTS)));
        assert_eq!(history_request(day, 0), None);
        assert_eq!(history_request(Duration::ZERO, 96), None);
    }

    #[test]
    fn device_type_battery_is_two() {
        // Pinned so nobody "simplifies" it back to a guess: this is
        // `UP_DEVICE_KIND_BATTERY` from upower's own enum, checked live in
        // `tests/live_upower.rs` against a real UPower.
        assert_eq!(DEVICE_TYPE_BATTERY, 2);
    }
}
