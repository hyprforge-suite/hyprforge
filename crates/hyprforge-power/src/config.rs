//! `power.toml`: what the power service is switched to do.
//!
//! Written only by the Settings app and read by `hyprforge-powerd`, which
//! lives in its own repository — so the type lives here, where both can
//! depend on it without either depending on the other.
//!
//! Load and read-modify-write follow `hyprforge-tray`'s `prefs`, and saving
//! follows `hyprforge-files-core`'s `config_edit`, editing the document
//! rather than re-serialising it so comments and unknown keys survive: a
//! **missing** file is first run and yields the defaults; a file that
//! **exists and will not parse** is an error the person has to hear about
//! and is never replaced with the defaults. Collapsing the two once cost a
//! user 37 hand-written binds (CLAUDE.md).
//!
//! Behind the `config` feature, which is off by default: the lock screen and
//! the greeter link this library and must not gain `toml_edit`.
//!
//! No `deny_unknown_fields`: a newer Settings writing a key an older
//! service has never heard of must not make the whole file unreadable to
//! it. Version skew across a file is normal here, not exceptional.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use toml_edit::{DocumentMut, Item, Value};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PowerConfig {
    /// Blink the keyboard's lights on a low or critical battery.
    pub flash_keyboard_on_low_battery: bool,
    /// Hold Power saver while the battery is low.
    pub power_saver_when_low: bool,
    /// A game controller in use keeps the screen on.
    pub controller_keeps_awake: bool,
    /// Switch to Performance while a game runs, on battery too.
    pub performance_while_gaming: bool,
    /// Window classes or program names to count as games as well.
    pub also_games: Vec<String>,
}

impl Default for PowerConfig {
    fn default() -> Self {
        PowerConfig {
            flash_keyboard_on_low_battery: true,
            power_saver_when_low: false,
            controller_keeps_awake: true,
            performance_while_gaming: true,
            also_games: Vec::new(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{path} could not be opened: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    /// The file exists and will not parse. **Not** the same as absent.
    #[error("{path} could not be read as power settings: {source}")]
    Unreadable {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
    #[error("{path} could not be written: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Where it lives; `hyprforge-paths` owns the layout.
pub fn path() -> PathBuf {
    hyprforge_paths::power_toml_path()
}

/// Reads the settings, or says why it could not. Missing is the defaults;
/// unparseable is [`ConfigError::Unreadable`].
pub fn load_from(path: &Path) -> Result<PowerConfig, ConfigError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(PowerConfig::default()),
        Err(source) => {
            return Err(ConfigError::Io {
                path: path.to_path_buf(),
                source,
            })
        }
    };
    toml::from_str(&text).map_err(|source| ConfigError::Unreadable {
        path: path.to_path_buf(),
        source,
    })
}

/// The first line of a file this had to create.
const HEADER: &str =
    "# Power service settings. Settings writes here; the file is yours to edit too:\n\
                      # comments and anything you add are kept.\n";

/// Sets one value, keeping the comment on the line it replaces.
fn set(doc: &mut DocumentMut, key: &str, mut value: Value) {
    if let Some(old) = doc.get(key).and_then(Item::as_value) {
        *value.decor_mut() = old.decor().clone();
    }
    doc[key] = Item::Value(value);
}

/// Writes `config` into the file, atomically (rename), so a watcher on the
/// directory sees one complete file and never half of one.
///
/// The existing document is edited, not replaced: only the five known keys
/// are set, so every comment and any key a newer Settings wrote survives.
/// A file that exists and will not parse is [`ConfigError::Unreadable`] and
/// is left untouched; a missing one is created.
pub fn save_to(path: &Path, config: &PowerConfig) -> Result<(), ConfigError> {
    let (mut doc, existed) = match std::fs::read_to_string(path) {
        Ok(text) => {
            // Refuse exactly what `load_from` refuses — a known key of the
            // wrong type included — so a screen that was shown the defaults
            // because the file would not load cannot write them over it.
            toml::from_str::<PowerConfig>(&text).map_err(|source| ConfigError::Unreadable {
                path: path.to_path_buf(),
                source,
            })?;
            // A second parser, kept for its comments; if the two ever
            // disagree that is an error, not a panic.
            let doc = text.parse::<DocumentMut>().map_err(|e| ConfigError::Io {
                path: path.to_path_buf(),
                source: std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()),
            })?;
            (doc, true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (DocumentMut::new(), false),
        Err(source) => {
            return Err(ConfigError::Io {
                path: path.to_path_buf(),
                source,
            })
        }
    };
    set(
        &mut doc,
        "flash_keyboard_on_low_battery",
        config.flash_keyboard_on_low_battery.into(),
    );
    set(
        &mut doc,
        "power_saver_when_low",
        config.power_saver_when_low.into(),
    );
    set(
        &mut doc,
        "controller_keeps_awake",
        config.controller_keeps_awake.into(),
    );
    set(
        &mut doc,
        "performance_while_gaming",
        config.performance_while_gaming.into(),
    );
    set(
        &mut doc,
        "also_games",
        Value::Array(config.also_games.iter().map(String::as_str).collect()),
    );
    let mut text = doc.to_string();
    if !existed {
        text.insert_str(0, HEADER);
    }
    hyprforge_paths::write_atomic(path, &text).map_err(|source| ConfigError::Write {
        path: path.to_path_buf(),
        source,
    })
}

/// Read-modify-write: reload right before writing so a copy loaded
/// earlier cannot undo what another writer changed in between. A file
/// that will not parse makes the reload fail before `f` runs and before
/// anything is written.
pub fn update_at(
    path: &Path,
    f: impl FnOnce(&mut PowerConfig),
) -> Result<PowerConfig, ConfigError> {
    let mut config = load_from(path)?;
    f(&mut config);
    save_to(path, &config)?;
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_power_toml_is_first_run_with_every_default() {
        let dir = tempfile::tempdir().unwrap();
        let config = load_from(&dir.path().join("power.toml")).unwrap();
        assert_eq!(config, PowerConfig::default());
    }

    #[test]
    fn a_power_toml_that_will_not_parse_is_an_error_and_is_never_rewritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("power.toml");
        std::fs::write(&path, "controller_keeps_awake = [oops").unwrap();

        assert!(matches!(
            load_from(&path),
            Err(ConfigError::Unreadable { .. })
        ));
        assert!(matches!(
            update_at(&path, |c| c.power_saver_when_low = true),
            Err(ConfigError::Unreadable { .. })
        ));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "controller_keeps_awake = [oops",
            "the person's file is left exactly as they wrote it"
        );
    }

    #[test]
    fn a_key_a_newer_settings_wrote_does_not_make_the_file_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("power.toml");
        std::fs::write(
            &path,
            "power_saver_when_low = true\nsome_future_switch = 3\n",
        )
        .unwrap();
        let config = load_from(&path).unwrap();
        assert!(config.power_saver_when_low);
        assert!(
            config.controller_keeps_awake,
            "a key left out keeps its default"
        );
    }

    #[test]
    fn defaults_are_flash_on_saver_off_controller_on_games_on() {
        let c = PowerConfig::default();
        assert!(c.flash_keyboard_on_low_battery);
        assert!(!c.power_saver_when_low);
        assert!(c.controller_keeps_awake);
        assert!(c.performance_while_gaming);
        assert!(c.also_games.is_empty());
    }

    #[test]
    fn an_update_keeps_what_it_did_not_touch_and_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("power.toml");
        let saved = update_at(&path, |c| c.also_games = vec!["factorio".into()]).unwrap();
        assert_eq!(load_from(&path).unwrap(), saved);
        assert!(saved.performance_while_gaming);
    }

    #[test]
    fn a_key_this_version_does_not_know_survives_a_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("power.toml");
        std::fs::write(
            &path,
            "some_future_switch = 3\ncontroller_keeps_awake = true\n",
        )
        .unwrap();
        update_at(&path, |c| c.controller_keeps_awake = false).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("some_future_switch = 3"), "{text}");
        assert!(!load_from(&path).unwrap().controller_keeps_awake);
    }

    #[test]
    fn a_comment_survives_a_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("power.toml");
        std::fs::write(
            &path,
            "# mine\npower_saver_when_low = false # on a trip only\n\n# games\nalso_games = []\n",
        )
        .unwrap();
        update_at(&path, |c| {
            c.power_saver_when_low = true;
            c.also_games = vec!["factorio".into()];
        })
        .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        for kept in ["# mine", "# on a trip only", "# games"] {
            assert!(text.contains(kept), "{kept} lost: {text}");
        }
        let loaded = load_from(&path).unwrap();
        assert!(loaded.power_saver_when_low);
        assert_eq!(loaded.also_games, vec!["factorio".to_string()]);
    }

    #[test]
    fn saving_over_a_file_that_will_not_parse_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("power.toml");
        std::fs::write(&path, "oops = [").unwrap();
        assert!(matches!(
            save_to(&path, &PowerConfig::default()),
            Err(ConfigError::Unreadable { .. })
        ));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "oops = [");
    }

    #[test]
    fn saving_over_a_known_key_of_the_wrong_type_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("power.toml");
        let text = "power_saver_when_low = \"yes\"\ncontroller_keeps_awake = false\n";
        std::fs::write(&path, text).unwrap();
        assert!(matches!(
            load_from(&path),
            Err(ConfigError::Unreadable { .. })
        ));
        assert!(matches!(
            save_to(&path, &PowerConfig::default()),
            Err(ConfigError::Unreadable { .. })
        ));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }
}
