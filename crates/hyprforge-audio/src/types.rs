//! Plain data and the decisions made on it. Kept free of tokio and of the
//! `pulseaudio` crate's types, like `hyprforge-power/src/types.rs`, so the model
//! can be built and asserted on without a sound server.

/// Raw units per channel on the Pulse protocol's cubic scale: 65536 is 100%.
pub const NORM: u32 = 0x10000;
/// The loudest a setter or a step will go. Matches this machine's own volume
/// keys, `wpctl set-volume -l 1.0 … 5%+`. Over-amplification is a later
/// product decision, not this crate's.
pub const MAX_PERCENT: u16 = 100;
/// One volume-key press.
pub const STEP_PERCENT: u16 = 5;

/// Raw units for a percent, rounded half up.
fn raw_for(percent: u16) -> u64 {
    (u64::from(percent) * u64::from(NORM) + 50) / 100
}

/// A volume as the server holds it: raw units, one per channel, in wire order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    channels: Vec<u32>,
}

impl Volume {
    pub fn from_channels(raw: Vec<u32>) -> Volume {
        Volume { channels: raw }
    }

    pub fn channels(&self) -> &[u32] {
        &self.channels
    }

    fn loudest(&self) -> u32 {
        self.channels.iter().copied().max().unwrap_or(0)
    }

    /// The loudest channel as a percent, rounded half up the way `pactl`
    /// prints it. Reports a value above 100 if another program set one; it is
    /// never clamped on the way in.
    ///
    /// The scale is **cubic**, and that is the number a later reader of
    /// `pw-dump` will be tempted to "fix" this against. On this machine the
    /// analog sink is raw `49810`: `pactl` says `76%`, `wpctl` says `0.76`,
    /// and `pw-dump`'s `channelVolumes` says `0.439046`, which is
    /// `(49810/65536)^3`. The microphone is raw `6424`: `10%`, `0.10`,
    /// `0.000942`. PipeWire's own value is the cube of this one; the percent
    /// every mixer shows is the raw value over 65536. Do not use the `pulseaudio`
    /// crate's `Volume::from_linear`, which truncates.
    pub fn percent(&self) -> u16 {
        let p = (u64::from(self.loudest()) * 100 + u64::from(NORM) / 2) / u64::from(NORM);
        u16::try_from(p).unwrap_or(u16::MAX)
    }

    /// Every channel scaled so the loudest is `percent` (clamped to
    /// `0..=MAX_PERCENT`). The ratios between channels, which are the balance,
    /// survive. With every channel at 0, all are set equal.
    pub fn with_percent(&self, percent: u16) -> Volume {
        let target = raw_for(percent.min(MAX_PERCENT));
        let max = u64::from(self.loudest());
        let channels = self
            .channels
            .iter()
            .map(|&c| {
                // `checked_div` is `None` only when every channel is 0.
                (u64::from(c) * target + max / 2).checked_div(max).unwrap_or(target) as u32
            })
            .collect();
        Volume { channels }
    }

    /// `percent() ± STEP_PERCENT * steps`, through `with_percent`, except a
    /// step up from at or above `MAX_PERCENT` returns `self` unchanged: a
    /// volume another program raised past 100 is not pulled down by a key
    /// meant to raise it.
    pub fn stepped(&self, steps: i16) -> Volume {
        let now = self.percent();
        if steps > 0 && now >= MAX_PERCENT {
            return self.clone();
        }
        let next = i32::from(now) + i32::from(STEP_PERCENT) * i32::from(steps);
        self.with_percent(next.clamp(0, i32::from(MAX_PERCENT)) as u16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceKind {
    Output,
    Input,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// The server's index, per facility (a sink and a source can share one).
    pub index: u32,
    /// The stable handle: defaults and setters address devices by name.
    pub name: String,
    /// What a person reads; the name when the server gives none.
    pub description: String,
    pub volume: Volume,
    pub muted: bool,
}

/// Who is playing, as the server was told. Naming it for a person
/// (`hyprforge_mime::MimeDb::app_for_window(binary)`, the way procman does) is
/// the caller's job. This crate has no mime dependency.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppIdentity {
    /// `application.name`, e.g. "Claude".
    pub name: Option<String>,
    /// `application.process.binary`, e.g. "claude-desktop".
    pub binary: Option<String>,
    /// `application.process.id`.
    pub pid: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stream {
    pub index: u32,
    /// The sink index it plays to.
    pub output: u32,
    pub app: AppIdentity,
    /// The sink input's own name (its `media.name`).
    pub title: String,
    pub volume: Volume,
    pub muted: bool,
    /// `has_volume && volume_writable`. A stream that refuses a volume gets no
    /// slider rather than one that silently does nothing.
    pub adjustable: bool,
}

impl Stream {
    /// For a caller with no desktop entry to name it by: `application.name`,
    /// else the binary, else the title. Never empty.
    pub fn fallback_label(&self) -> &str {
        [self.app.name.as_deref(), self.app.binary.as_deref(), Some(self.title.as_str())]
            .into_iter()
            .flatten()
            .find(|s| !s.is_empty())
            .unwrap_or("Unnamed application")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Snapshot {
    /// "PulseAudio (on PipeWire 1.6.11)".
    pub server: String,
    /// The server's name for it, as reported.
    pub default_output: Option<String>,
    pub default_input: Option<String>,
    pub outputs: Vec<Device>,
    /// Never a sink's monitor.
    pub inputs: Vec<Device>,
    pub streams: Vec<Stream>,
}

impl Snapshot {
    /// The output whose name is the server's default. `None` when the server
    /// names none, or names one not in `outputs`. Never the first output in the
    /// list: a guessed default puts a slider on a device the server is not
    /// playing to.
    pub fn default_output(&self) -> Option<&Device> {
        let name = self.default_output.as_deref()?;
        self.outputs.iter().find(|d| d.name == name)
    }

    /// As [`Snapshot::default_output`], for inputs.
    pub fn default_input(&self) -> Option<&Device> {
        let name = self.default_input.as_deref()?;
        self.inputs.iter().find(|d| d.name == name)
    }
}

/// What a setter addresses: a device by name, a stream by index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Device(DeviceKind, String),
    Stream(u32),
}

/// "No sound server", "no answer", "gone" and "refused" are four states, and
/// none of them is an empty device list.
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("No sound server is running, so volume and devices can't be shown. On most systems that is PipeWire's pipewire-pulse: `systemctl --user start pipewire-pulse`.")]
    Unavailable,
    #[error("The sound server didn't answer within {0:?}.")]
    TimedOut(std::time::Duration),
    /// The device or stream went away between reading it and changing it. A
    /// stream that ended while its slider was being dragged is normal and is
    /// not shown as a failure.
    #[error("That device or application is no longer playing.")]
    Gone,
    #[error("{0}")]
    Refused(String),
}

#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;

    /// This machine, 2026-12-01: the analog output at raw 49810 (76%) and the
    /// microphone at raw 6424 (10%), from `pactl -f json list sinks/sources`.
    /// The configured default in `pw-dump` was an absent HDMI sink; the
    /// effective one, which the Pulse protocol reports, is the analog one.
    pub fn this_machine() -> Snapshot {
        let analog = "alsa_output.pci-0000_c3_00.6.analog-stereo";
        Snapshot {
            server: "PulseAudio (on PipeWire 1.6.11)".into(),
            default_output: Some(analog.into()),
            default_input: Some("alsa_input.pci-0000_c3_00.6.analog-stereo".into()),
            outputs: vec![Device {
                index: 60,
                name: analog.into(),
                description: "Ryzen HD Audio Controller Analog Stereo".into(),
                volume: Volume::from_channels(vec![49810, 49810]),
                muted: false,
            }],
            inputs: vec![Device {
                index: 61,
                name: "alsa_input.pci-0000_c3_00.6.analog-stereo".into(),
                description: "Ryzen HD Audio Controller Analog Stereo".into(),
                volume: Volume::from_channels(vec![6424, 6424]),
                muted: false,
            }],
            streams: vec![Stream {
                index: 7,
                output: 60,
                app: AppIdentity {
                    name: Some("Claude".into()),
                    binary: Some("claude-desktop".into()),
                    pid: Some(4242),
                },
                title: "Playback".into(),
                volume: Volume::from_channels(vec![NORM, NORM]),
                muted: false,
                adjustable: true,
            }],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::this_machine;
    use super::*;

    fn v(raw: &[u32]) -> Volume {
        Volume::from_channels(raw.to_vec())
    }

    #[test]
    fn a_volume_reads_on_the_cubic_scale_every_mixer_shows_not_as_linear_amplitude() {
        let vol = v(&[49810, 49810]);
        assert_eq!(vol.percent(), 76, "the figure pactl and wpctl show");
        // pw-dump's linear 0.439046 would read as 44 if it were taken for a percent.
        assert_ne!(vol.percent(), 44);
    }

    #[test]
    fn the_microphone_at_6424_reads_10_percent_as_pactl_rounds_it() {
        assert_eq!(v(&[6424, 6424]).percent(), 10);
    }

    #[test]
    fn every_percent_survives_the_round_trip_through_raw_units() {
        let base = v(&[NORM, NORM]);
        for p in 0..=100u16 {
            assert_eq!(base.with_percent(p).percent(), p, "at {p}%");
        }
    }

    #[test]
    fn setting_a_percent_keeps_the_balance_between_channels() {
        assert_eq!(v(&[65536, 32768]).with_percent(50).channels(), &[32768, 16384]);
    }

    #[test]
    fn setting_a_percent_on_a_silent_device_sets_every_channel_alike() {
        let set = v(&[0, 0]).with_percent(50);
        assert_eq!(set.channels(), &[32768, 32768]);
    }

    #[test]
    fn no_setter_goes_past_100_percent() {
        assert_eq!(v(&[NORM]).with_percent(250).percent(), 100);
        assert_eq!(v(&[NORM]).with_percent(u16::MAX).channels(), &[NORM]);
    }

    #[test]
    fn an_unbalanced_device_reads_as_its_loudest_channel() {
        // Neither an average nor the first channel: the loudest, wherever it is.
        assert_eq!(v(&[65536, 32768]).percent(), 100);
        assert_eq!(v(&[32768, 65536]).percent(), 100);
    }

    #[test]
    fn a_volume_raised_past_100_elsewhere_is_reported_not_clamped() {
        assert_eq!(v(&[98304, 98304]).percent(), 150);
    }

    #[test]
    fn stepping_up_never_lowers_a_volume_raised_past_100_elsewhere() {
        // Where this differs from `wpctl -l 1.0 … 5%+`, which pulls such a
        // volume down to 100: a key that raises must not lower.
        let loud = v(&[98304, 98304]);
        assert_eq!(loud.stepped(1), loud);
    }

    #[test]
    fn stepping_down_from_past_100_lands_at_100() {
        assert_eq!(v(&[98304, 98304]).stepped(-1).percent(), 100);
    }

    #[test]
    fn stepping_never_goes_below_zero() {
        assert_eq!(v(&[6424, 6424]).stepped(-3).percent(), 0);
        assert_eq!(v(&[6424]).stepped(i16::MIN).percent(), 0);
    }

    #[test]
    fn the_default_output_is_the_device_the_server_names() {
        let snap = this_machine();
        assert_eq!(snap.default_output().unwrap().index, 60);
        assert_eq!(snap.default_input().unwrap().index, 61);
    }

    #[test]
    fn a_default_name_no_device_carries_is_no_default_not_the_first_device() {
        let mut snap = this_machine();
        snap.default_output = Some("alsa_output.pci-0000_01_00.1.hdmi-stereo".into());
        assert!(!snap.outputs.is_empty());
        assert!(snap.default_output().is_none());
    }

    #[test]
    fn a_server_that_names_no_default_has_none() {
        let mut snap = this_machine();
        snap.default_output = None;
        snap.default_input = None;
        assert!(snap.default_output().is_none());
        assert!(snap.default_input().is_none());
    }

    #[test]
    fn a_stream_with_no_application_name_is_labelled_by_its_binary_then_its_title() {
        let mut s = this_machine().streams.remove(0);
        assert_eq!(s.fallback_label(), "Claude");
        s.app.name = None;
        assert_eq!(s.fallback_label(), "claude-desktop");
        s.app.binary = None;
        assert_eq!(s.fallback_label(), "Playback");
        s.title.clear();
        assert!(!s.fallback_label().is_empty());
    }
}
