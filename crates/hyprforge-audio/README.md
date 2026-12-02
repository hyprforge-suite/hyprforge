# hyprforge-audio

The sound server: outputs, inputs, each application's stream, volume, mute, the default device and hearing them change, over the PulseAudio protocol pipewire-pulse serves, in pure Rust, behind a backend trait with a mock.

The sound server: which output and input are the default, each one's volume
and mute, every application playing sound with its own volume and mute,
switching the default device, and hearing any of it change the moment it
does — whether it came from a volume key (this suite's keys run `wpctl`),
another mixer or a headset being plugged in.

Volume is a 0–100 percent that matches what `pactl`, `wpctl`, pavucontrol
and waybar show for the same device: see `Volume::percent`.

The logic is behind `AudioBackend`, with a real implementation
(`PulseBackend`) and a mock (`backend::mock::MockBackend`, under the
`mock` feature), so everything above the line is testable on a machine with
no sound server, and no test ever changes the volume of the machine it runs
on.

# What does not live here

The Settings page, the tray item and the bar module that show and drive
all of this. Naming an application for a person (its desktop entry, its
icon) is the caller's job too: `AppIdentity` hands over what the server
was told and this crate has no mime dependency. Over-amplification past
100%, ports and card profiles, moving a stream to another output and the
level meter are later phases.

# Why the PulseAudio protocol

`pipewire-pulse` serves the PulseAudio native protocol, and speaking it in
pure Rust needs no system library: nothing new in CI or the packages, and no
`libpipewire` whose absence would stop a component starting. It also lets the
server decide where a volume write goes (the device's route or the node
itself), where a native PipeWire client would have to re-implement
WirePlumber's choice and could look right until WirePlumber restored the
route. Only the `pulseaudio` crate's `protocol` module is used, to encode and
decode commands; the transport is this crate's own, so replacing `pulse` is
the whole cost of a native backend.

One thing it gives up is worth knowing: the protocol reports the
*effective* default device, not the *configured* one. They differ whenever
the configured one is unplugged. The effective one is where sound is going,
which is what a person means, and what `Snapshot::default_output` names.

# The one fact the model follows from

A sound server that is not running is never an empty device list. Every
call answers `AudioError::Unavailable`, which says what to start, and
that is a different state from "the call timed out", "the device is gone"
and "the server refused". A failed connection is never remembered: the next
call tries again.

## Where this lives

Part of [Hyprforge](https://github.com/hyprforge-suite/hyprforge), a suite of native Hyprland desktop
applications. This crate is `crates/hyprforge-audio` there; it is published to
crates.io so the suite's applications can be built from their own
repositories, and its API follows the suite. Issues and pull requests go
to the suite repository.

```
cargo add hyprforge-audio
```

This README is rendered from the crate's `//!` documentation by
`tools/crate-readme.py`; edit `src/lib.rs`, not this file.

## Licence

MIT. See `LICENSE`.
