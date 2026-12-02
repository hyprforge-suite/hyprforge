//! Does the **sound server** agree?
//!
//! The unit tests check this crate against its own reading of the
//! PulseAudio protocol, from hand-built structs. That is how code ends up
//! internally consistent and wrong about the server it talks to: a volume
//! scale, a default's spelling, a property that is not carried over. These
//! ask the real one.
//!
//! **Every test in this file is read-only, and no setter is ever called**:
//! no volume, no mute, no default device, and nothing is played. This runs
//! on a machine somebody is using, right now, and a changed volume is heard
//! by them. See "The live tier is read-only" in the project's house rules.
//!
//! The gate is a PulseAudio-protocol socket (`pipewire-pulse` serves one, so
//! does a real PulseAudio): see `tools/hflib/tiers.py`.
//!
//! Run with `cargo test -p hyprforge-audio --test live_sound_server -- --ignored`.

use hyprforge_audio::{AudioBackend, AudioError, PulseBackend, Snapshot};

/// libtest has no skipped state, so a check that could not run announces
/// itself rather than returning early and printing `ok`.
const SKIP_MARKER: &str = "HYPRFORGE-SKIP:";

fn backend() -> PulseBackend {
    PulseBackend::new("hyprforge-audio-live-test")
}

/// A snapshot, or `None` after saying the server is not running.
async fn snapshot() -> Option<Snapshot> {
    match backend().snapshot().await {
        Ok(snap) => Some(snap),
        Err(AudioError::Unavailable) => {
            eprintln!("{SKIP_MARKER} no sound server is answering");
            None
        }
        Err(e) => panic!("the sound server answered, but not as expected: {e}"),
    }
}

#[tokio::test]
#[ignore = "live (the sound server): changes nothing"]
async fn the_sound_server_answers_in_the_pulseaudio_protocol() {
    let Some(snap) = snapshot().await else { return };
    // Counts and the server's own name only: nothing a person named.
    println!(
        "server {:?}: {} output(s), {} input(s), {} stream(s)",
        snap.server,
        snap.outputs.len(),
        snap.inputs.len(),
        snap.streams.len()
    );
}

/// Only the real server can say that the name it reports as the default and
/// the names it lists are spelled the same way.
#[tokio::test]
#[ignore = "live (the sound server): changes nothing"]
async fn the_default_output_the_server_names_is_one_it_lists() {
    let Some(snap) = snapshot().await else { return };
    if snap.default_output.is_none() || snap.outputs.is_empty() {
        eprintln!("{SKIP_MARKER} the server names no default output, or has no output");
        return;
    }
    assert!(
        snap.default_output().is_some(),
        "the server names a default output that is not among its {} listed outputs",
        snap.outputs.len()
    );
}

/// Shows the monitor filter has something to filter: the raw source list
/// carries each output's monitor, and none of them reaches `inputs`.
#[tokio::test]
#[ignore = "live (the sound server): changes nothing"]
async fn every_output_has_a_monitor_and_none_is_listed_as_an_input() {
    let backend = backend();
    let raw = match backend.raw_listing().await {
        Ok(raw) => raw,
        Err(AudioError::Unavailable) => {
            eprintln!("{SKIP_MARKER} no sound server is answering");
            return;
        }
        Err(e) => panic!("listing sinks and sources failed: {e}"),
    };
    if raw.sinks.is_empty() {
        eprintln!("{SKIP_MARKER} the server has no output to have a monitor");
        return;
    }
    for (sink, monitor) in &raw.sinks {
        let monitor = monitor.as_deref().unwrap_or_else(|| panic!("an output reports no monitor ({} chars)", sink.len()));
        let listed = raw.sources.iter().find(|(name, _)| name == monitor);
        assert!(matches!(listed, Some((_, true))), "an output's monitor is not a monitor source in the raw list");
    }
    // `raw.inputs` came from the same reply as `raw.sources`: asking for a
    // snapshot as well would be a second read, and a headset plugged in
    // between the two would fail this test for nothing.
    let monitors: Vec<_> = raw.sources.iter().filter(|(_, m)| *m).map(|(n, _)| n).collect();
    for input in &raw.inputs {
        assert!(!monitors.contains(&input), "a monitor was listed as an input");
    }
    assert_eq!(raw.inputs.len(), raw.sources.iter().filter(|(_, m)| !*m).count());
}

/// `wpctl` speaks PipeWire's own protocol, not this one, so agreeing with it
/// is the cubic-scale question put to a second opinion.
#[tokio::test]
#[ignore = "live (the sound server): changes nothing"]
async fn the_default_outputs_percent_is_what_wpctl_reports() {
    let Some(snap) = snapshot().await else { return };
    let Some(device) = snap.default_output() else {
        eprintln!("{SKIP_MARKER} no default output to compare");
        return;
    };
    let ours = i32::from(device.volume.percent());

    let output = hyprforge_process::output(
        std::process::Command::new("wpctl").args(["get-volume", "@DEFAULT_AUDIO_SINK@"]),
        hyprforge_process::TIMEOUT,
    );
    let output = match output {
        Ok(o) if o.status.success() => o,
        Ok(_) | Err(_) => {
            eprintln!("{SKIP_MARKER} wpctl is absent or reported no default sink");
            return;
        }
    };
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    if let Err(why) = agrees_with_wpctl(ours, &text) {
        panic!("{why}");
    }
}

/// Whether this crate's percent and `wpctl`'s output agree, within one.
fn agrees_with_wpctl(ours: i32, wpctl_output: &str) -> Result<(), String> {
    let theirs = wpctl_percent(wpctl_output).ok_or_else(|| format!("unrecognised wpctl output: {wpctl_output:?}"))?;
    if (ours - theirs).abs() <= 1 {
        Ok(())
    } else {
        Err(format!("this crate reads {ours}%, wpctl reads {theirs}%"))
    }
}

/// `Volume: 0.76` or `Volume: 0.76 [MUTED]`, as a percent.
fn wpctl_percent(text: &str) -> Option<i32> {
    let value: f64 = text.trim().strip_prefix("Volume:")?.split_whitespace().next()?.parse().ok()?;
    Some((value * 100.0).round() as i32)
}

#[test]
fn the_wpctl_reading_is_parsed_the_way_the_comparison_assumes() {
    assert_eq!(wpctl_percent("Volume: 0.76\n"), Some(76));
    assert_eq!(wpctl_percent("Volume: 0.10 [MUTED]\n"), Some(10));
    assert_eq!(wpctl_percent("nonsense"), None);
}

/// The instrument checked against a known input: `wpctl get-volume` printed
/// this for the analog output at 76% on this machine, 2026-12-01. A comparison
/// that cannot say no would pass whatever this crate read.
#[test]
fn the_wpctl_comparison_can_fail_against_a_wrong_expectation() {
    let sample = "Volume: 0.76\n";
    assert_eq!(agrees_with_wpctl(76, sample), Ok(()));
    assert_eq!(agrees_with_wpctl(75, sample), Ok(()), "within one is agreement");
    // 44 is what reading the cubic scale as linear would give: the mistake
    // this test exists to catch.
    assert!(agrees_with_wpctl(44, sample).is_err());
    assert!(agrees_with_wpctl(78, sample).is_err());
    assert!(agrees_with_wpctl(76, "nonsense").is_err());
}

#[tokio::test]
#[ignore = "live (the sound server): changes nothing"]
async fn the_server_accepts_the_subscription_this_crate_asks_for() {
    let backend = backend();
    let rx = match backend.watch().await {
        Ok(rx) => rx,
        Err(AudioError::Unavailable) => {
            eprintln!("{SKIP_MARKER} no sound server is answering");
            return;
        }
        Err(e) => panic!("subscribing failed: {e}"),
    };
    // A refused subscription would end the connection, and the receiver with it.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(rx.has_changed().is_ok(), "the server closed the connection after the subscription");
}

#[tokio::test]
#[ignore = "live (the sound server): changes nothing"]
async fn every_playing_stream_names_its_application() {
    let Some(snap) = snapshot().await else { return };
    if snap.streams.is_empty() {
        eprintln!("{SKIP_MARKER} nothing is playing, so no stream to name");
        return;
    }
    for stream in &snap.streams {
        assert!(
            stream.app.name.is_some() || stream.app.binary.is_some(),
            "a stream carries neither application.name nor application.process.binary"
        );
    }
}

/// No test here sets anything, and none may: a volume or default change is
/// heard by whoever is using the machine. The setters are exercised against
/// the mock, in the unit tier.
#[test]
fn setting_a_volume_or_default_is_deliberately_not_exercised_by_this_file() {
    let source = include_str!("live_sound_server.rs");
    for setter in ["set_volume(", "set_muted(", "set_default("] {
        // Spelled so this line does not match itself.
        // Both call forms: a method call, and a path call through the trait
        // (which the first would miss).
        for form in [".", "::"] {
            let calls = source.matches(&format!("{form}{setter}")).count();
            assert_eq!(calls, 0, "{setter} is called from the live tier");
        }
    }
}
