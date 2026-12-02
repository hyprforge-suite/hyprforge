//! The boundary between this crate's logic and the sound server.
//!
//! The arrangement `hyprforge-power` uses for logind: no test may change the
//! volume of the machine it runs on, so the seam exists before the client
//! does. [`crate::PulseBackend`] is the real one; `mock::MockBackend` does
//! what a test says.

use crate::types::{AudioError, DeviceKind, Snapshot, Target, Volume};

#[async_trait::async_trait]
pub trait AudioBackend: Send + Sync {
    /// Everything a mixer shows, read at once. A server that is not running is
    /// [`AudioError::Unavailable`], never an empty snapshot.
    async fn snapshot(&self) -> Result<Snapshot, AudioError>;

    /// The whole channel vector. The caller computes it with
    /// [`Volume::with_percent`] or [`Volume::stepped`], so balance is decided
    /// above the transport.
    async fn set_volume(&self, target: &Target, volume: &Volume) -> Result<(), AudioError>;

    async fn set_muted(&self, target: &Target, muted: bool) -> Result<(), AudioError>;

    async fn set_default(&self, kind: DeviceKind, name: &str) -> Result<(), AudioError>;

    /// Changes something on a sound server: ticks once per burst of changes (a
    /// `watch` holds one value, so a held volume key costs one re-read, not
    /// forty). `changed()` returning `Err` means the server went away. Call
    /// `watch` again, which reconnects or answers `Unavailable`.
    async fn watch(&self) -> Result<tokio::sync::watch::Receiver<()>, AudioError>;
}

// The Settings page and the tray item are generic over `AudioBackend` so their
// own tests can use this, which means it compiles as ordinary code under the
// `mock` feature, as in `hyprforge-power`.
#[cfg(any(test, feature = "mock"))]
pub mod mock {
    use super::*;
    use std::sync::Mutex;
    use tokio::sync::watch;

    /// Something a setter was asked to do.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Write {
        Volume(Target, Volume),
        Muted(Target, bool),
        Default(DeviceKind, String),
    }

    /// A sound server that does what the test says.
    pub struct MockBackend {
        pub snapshot: Mutex<Snapshot>,
        /// Set to make every call fail, for the "no sound server" path.
        pub unavailable: Mutex<bool>,
        /// Every setter call that was accepted, in order.
        pub writes: Mutex<Vec<Write>>,
        /// `None` once the server has "gone away".
        changes: Mutex<Option<watch::Sender<()>>>,
    }

    impl Default for MockBackend {
        fn default() -> Self {
            Self::new(Snapshot::default())
        }
    }

    impl MockBackend {
        pub fn new(snapshot: Snapshot) -> Self {
            MockBackend {
                snapshot: Mutex::new(snapshot),
                unavailable: Mutex::new(false),
                writes: Mutex::new(Vec::new()),
                changes: Mutex::new(Some(watch::channel(()).0)),
            }
        }

        fn guard(&self) -> Result<(), AudioError> {
            if *self.unavailable.lock().unwrap() {
                return Err(AudioError::Unavailable);
            }
            Ok(())
        }

        /// Something changed on the server: every watcher is woken.
        pub fn poke(&self) {
            if let Some(tx) = self.changes.lock().unwrap().as_ref() {
                tx.send_replace(());
            }
        }

        /// The server went away: every watcher's `changed()` now errors.
        pub fn go_away(&self) {
            *self.changes.lock().unwrap() = None;
        }
    }

    /// The volume and mute of whatever `target` names, or `Gone`.
    fn with_target<R>(
        snap: &mut Snapshot,
        target: &Target,
        f: impl FnOnce(&mut Volume, &mut bool) -> R,
    ) -> Result<R, AudioError> {
        match target {
            Target::Device(kind, name) => {
                let list = match kind {
                    DeviceKind::Output => &mut snap.outputs,
                    DeviceKind::Input => &mut snap.inputs,
                };
                let d = list.iter_mut().find(|d| &d.name == name).ok_or(AudioError::Gone)?;
                Ok(f(&mut d.volume, &mut d.muted))
            }
            Target::Stream(index) => {
                let s = snap.streams.iter_mut().find(|s| s.index == *index).ok_or(AudioError::Gone)?;
                Ok(f(&mut s.volume, &mut s.muted))
            }
        }
    }

    #[async_trait::async_trait]
    impl AudioBackend for MockBackend {
        async fn snapshot(&self) -> Result<Snapshot, AudioError> {
            self.guard()?;
            Ok(self.snapshot.lock().unwrap().clone())
        }

        async fn set_volume(&self, target: &Target, volume: &Volume) -> Result<(), AudioError> {
            self.guard()?;
            with_target(&mut self.snapshot.lock().unwrap(), target, |v, _| *v = volume.clone())?;
            self.writes.lock().unwrap().push(Write::Volume(target.clone(), volume.clone()));
            self.poke();
            Ok(())
        }

        async fn set_muted(&self, target: &Target, muted: bool) -> Result<(), AudioError> {
            self.guard()?;
            with_target(&mut self.snapshot.lock().unwrap(), target, |_, m| *m = muted)?;
            self.writes.lock().unwrap().push(Write::Muted(target.clone(), muted));
            self.poke();
            Ok(())
        }

        async fn set_default(&self, kind: DeviceKind, name: &str) -> Result<(), AudioError> {
            self.guard()?;
            {
                let mut snap = self.snapshot.lock().unwrap();
                let exists = match kind {
                    DeviceKind::Output => snap.outputs.iter().any(|d| d.name == name),
                    DeviceKind::Input => snap.inputs.iter().any(|d| d.name == name),
                };
                if !exists {
                    return Err(AudioError::Gone);
                }
                match kind {
                    DeviceKind::Output => snap.default_output = Some(name.to_string()),
                    DeviceKind::Input => snap.default_input = Some(name.to_string()),
                }
            }
            self.writes.lock().unwrap().push(Write::Default(kind, name.to_string()));
            self.poke();
            Ok(())
        }

        async fn watch(&self) -> Result<watch::Receiver<()>, AudioError> {
            self.guard()?;
            match self.changes.lock().unwrap().as_ref() {
                Some(tx) => Ok(tx.subscribe()),
                None => Err(AudioError::Unavailable),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mock::{MockBackend, Write};
    use super::*;
    use crate::types::fixtures::this_machine;

    #[tokio::test]
    async fn the_mock_reports_the_server_not_running_as_unavailable_never_an_empty_snapshot() {
        let backend = MockBackend::new(this_machine());
        *backend.unavailable.lock().unwrap() = true;

        assert!(matches!(backend.snapshot().await, Err(AudioError::Unavailable)));
        assert!(matches!(backend.watch().await, Err(AudioError::Unavailable)));
        let target = Target::Stream(7);
        assert!(matches!(
            backend.set_muted(&target, true).await,
            Err(AudioError::Unavailable)
        ));
        assert!(backend.writes.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_change_through_the_mock_wakes_its_watchers() {
        let backend = MockBackend::new(this_machine());
        let mut rx = backend.watch().await.unwrap();
        assert!(!rx.has_changed().unwrap());

        let name = this_machine().outputs[0].name.clone();
        let target = Target::Device(DeviceKind::Output, name);
        let quieter = Volume::from_channels(vec![32768, 32768]);
        backend.set_volume(&target, &quieter).await.unwrap();

        rx.changed().await.unwrap();
        assert_eq!(backend.snapshot().await.unwrap().outputs[0].volume, quieter);
        assert_eq!(
            *backend.writes.lock().unwrap(),
            vec![Write::Volume(target, quieter)]
        );
    }

    /// The drain rule from CLAUDE.md: a signal that can outpace the work is
    /// idempotent, so a held volume key is one re-read and not forty.
    #[tokio::test]
    async fn a_burst_of_changes_wakes_a_watcher_once() {
        let backend = MockBackend::new(this_machine());
        let mut rx = backend.watch().await.unwrap();
        backend.poke();
        backend.poke();
        backend.poke();

        rx.changed().await.unwrap();
        assert!(!rx.has_changed().unwrap());
    }

    #[tokio::test]
    async fn a_watch_ends_when_the_server_goes_away_rather_than_falling_silent() {
        let backend = MockBackend::new(this_machine());
        let mut rx = backend.watch().await.unwrap();
        backend.go_away();

        assert!(rx.changed().await.is_err());
        // And asking again is the server not running, not a watch that never ticks.
        assert!(matches!(backend.watch().await, Err(AudioError::Unavailable)));
    }

    #[tokio::test]
    async fn changing_a_stream_that_has_ended_is_gone_not_refused() {
        let backend = MockBackend::new(this_machine());
        let err = backend.set_muted(&Target::Stream(999), true).await.unwrap_err();
        assert!(matches!(err, AudioError::Gone));
        let err = backend
            .set_volume(
                &Target::Device(DeviceKind::Input, "no-such-device".into()),
                &Volume::from_channels(vec![0]),
            )
            .await
            .unwrap_err();
        assert!(matches!(err, AudioError::Gone));
        // A refused write changed nothing and is not recorded as done.
        assert!(backend.writes.lock().unwrap().is_empty());
    }
}
