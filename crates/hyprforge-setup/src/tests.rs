//! Every item against a temp directory and [`MockSystem`] — nothing here
//! can reach the real `~/.config`, systemd or Hyprland.

use crate::mock::{MockSystem, MockUnit};
use crate::record::{self, Change};
use crate::{apply, check, check_all, item, turn_off_for_me, undo, Env, State, ITEMS};
use hyprforge_shortcuts::binds::LiveBind;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

struct Rig {
    dir: tempfile::TempDir,
    env: Env,
    sys: MockSystem,
}

/// An executable-looking file, so a desktop entry naming it by absolute
/// path counts as installed without anything on the real `$PATH`.
fn fake_program(dir: &Path, name: &str) -> PathBuf {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let path = bin.join(name);
    std::fs::write(&path, "#!/bin/sh\n").unwrap();
    path
}

fn desktop_entry(env: &Env, id: &str, name: &str, exec: &Path, mimes: &str) {
    let apps = env.data_home.join("applications");
    std::fs::create_dir_all(&apps).unwrap();
    std::fs::write(
        apps.join(id),
        format!(
            "[Desktop Entry]\nType=Application\nName={name}\nExec={} %U\nMimeType={mimes}\n",
            exec.display()
        ),
    )
    .unwrap();
}

/// A machine with the whole suite installed, a `hyprland.lua` of the
/// user's own, Nemo as their folder handler, idle commands in the old
/// dispatch syntax, and nothing set up.
fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let env = Env::rooted_at(dir.path());
    std::fs::create_dir_all(env.hypr_dir()).unwrap();
    std::fs::write(env.hyprland_lua(), "-- my config\nhl.config({ general = { gaps_in = 4 } })\n")
        .unwrap();
    let files = fake_program(dir.path(), "hyprforge-files");
    let media = fake_program(dir.path(), "hyprforge-media");
    let nemo = fake_program(dir.path(), "nemo");
    desktop_entry(&env, "hyprforge-files.desktop", "Files", &files, "inode/directory;");
    desktop_entry(&env, "hyprforge-media.desktop", "Media", &media, "image/png;image/jpeg;");
    desktop_entry(&env, "nemo.desktop", "Nemo", &nemo, "inode/directory;");
    std::fs::write(env.mimeapps_list(), "[Default Applications]\ninode/directory=nemo.desktop\n")
        .unwrap();
    let sys = MockSystem::with_suite_installed();
    // snapper's `home` config, as Arch ships it with one other user
    // already allowed — for Previous Versions.
    sys.install_binary("snapper");
    sys.install_binary("pkexec");
    std::fs::create_dir_all(&env.snapper_configs).unwrap();
    let snapper_home = env.snapper_configs.join("home");
    std::fs::write(&snapper_home, "SUBVOLUME=\"/home\"\nALLOW_USERS=\"sam\"\nSYNC_ACL=\"no\"\n").unwrap();
    sys.with_snapper_config("home", snapper_home);
    // A fingerprint reader with a finger enrolled, pam_fprintd installed,
    // and polkit's stack as Arch ships it, with no local copy — for the
    // fingerprint item.
    sys.install_binary("fprintd-list");
    sys.with_fingerprint(Some(true));
    std::fs::create_dir_all(&env.pam_modules).unwrap();
    std::fs::write(env.pam_modules.join("pam_fprintd.so"), "").unwrap();
    std::fs::create_dir_all(&env.vendor_pam_dir).unwrap();
    std::fs::write(env.vendor_pam_dir.join("polkit-1"), POLKIT_STACK).unwrap();
    // Idle settings imported from a hypridle.conf written for a hyprlang
    // Hyprland: screen off in the old dispatch syntax — for idle-dispatch.
    std::fs::create_dir_all(env.idle_toml().parent().unwrap()).unwrap();
    std::fs::write(
        env.idle_toml(),
        concat!(
            "[[listener]]\ntimeout = 330\non_timeout = \"hyprctl dispatch dpms off\"\non_resume = \"hyprctl dispatch dpms on\"\nignore_inhibit = true\n",
            // The Apple keyboard light from the imported sample, last so
            // that putting it back at the end is where it was.
            "\n[[listener]]\ntimeout = 150\non_timeout = \"brightnessctl -sd smc::kbd_backlight set 0\"\non_resume = \"brightnessctl -rd smc::kbd_backlight\"\nignore_inhibit = true\n",
        ),
    )
    .unwrap();
    real_lights(&env);
    Rig { dir, env, sys }
}

/// The lights the owner's machine lists, read with `ls /sys/class/backlight
/// /sys/class/leds` on 2026-12-01 and used as listed: no Apple keyboard
/// light among them.
fn real_lights(env: &Env) {
    std::fs::create_dir_all(env.sys_dir.join("class/backlight/nvidia_wmi_ec_backlight")).unwrap();
    let mut leds = vec!["chromeos:multicolor:charging".to_string(), "chromeos:white:power".to_string()];
    for input in [13, 2, 8, 9] {
        for key in ["capslock", "compose", "kana", "numlock", "scrolllock"] {
            leds.push(format!("input{input}::{key}"));
        }
    }
    leds.push("phy0-led".to_string());
    for led in leds {
        std::fs::create_dir_all(env.sys_dir.join("class/leds").join(led)).unwrap();
    }
}

/// Arch's `/usr/lib/pam.d/polkit-1`.
const POLKIT_STACK: &str = "#%PAM-1.0\n\nauth       include      system-auth\naccount    include      system-auth\npassword   include      system-auth\nsession    include      system-auth\n";

impl Rig {
    fn state(&self, id: &str) -> State {
        check(&self.env, &self.sys, item(id).unwrap())
    }

    fn apply(&self, id: &str) -> Result<String, String> {
        let mut outcomes = apply(&self.env, &self.sys, &[id]).expect("record readable");
        assert_eq!(outcomes.len(), 1);
        outcomes.remove(0).result
    }

    fn undo(&self, id: &str) -> Result<String, String> {
        let mut outcomes = undo(&self.env, &self.sys, &[id]).expect("record readable");
        assert_eq!(outcomes.len(), 1);
        outcomes.remove(0).result
    }

    /// Every file under the rig and what is in it.
    fn snapshot(&self) -> BTreeMap<PathBuf, String> {
        fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, String>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else {
                    out.insert(path.clone(), std::fs::read_to_string(&path).unwrap_or_default());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(self.dir.path(), &mut out);
        out
    }

    fn read(&self, path: &Path) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }
}

fn is_todo(state: &State) -> bool {
    matches!(state, State::Todo { .. })
}

// --- the three properties every item has -------------------------------

/// Check before, apply, check after is done; applying again changes
/// nothing; undo brings it back to to-do. For every item, so a new one
/// cannot be added without meeting all three.
#[test]
fn every_item_applies_to_done_twice_harmlessly_and_undoes_to_todo() {
    for item in ITEMS.iter() {
        let r = rig();
        let before = r.state(item.id);
        assert!(is_todo(&before), "{} should start to do, was {before:?}", item.id);

        let applied = r.apply(item.id);
        assert!(applied.is_ok(), "{} failed to apply: {applied:?}", item.id);
        assert_eq!(r.state(item.id), State::Done, "{} is not done after applying", item.id);

        let files = r.snapshot();
        let calls = r.sys.calls().len();
        assert_eq!(r.apply(item.id), Ok("already done".to_string()), "{}", item.id);
        assert_eq!(r.snapshot(), files, "{} changed files on a second apply", item.id);
        assert_eq!(r.sys.calls().len(), calls, "{} acted again on a second apply", item.id);

        let undone = r.undo(item.id);
        assert!(undone.is_ok(), "{} failed to undo: {undone:?}", item.id);
        assert!(is_todo(&r.state(item.id)), "{} is not to do after undo", item.id);
        assert!(
            record::load(&r.env.setup_toml()).unwrap().items.is_empty(),
            "{} left its record behind after undo",
            item.id
        );
    }
}

/// Applying everything at once, then undoing everything, leaves the
/// user's own files as they were.
#[test]
fn undoing_everything_puts_the_users_own_files_back() {
    let r = rig();
    let hyprland = r.read(&r.env.hyprland_lua());
    let mimeapps = r.read(&r.env.mimeapps_list());
    let ids: Vec<&str> = ITEMS.iter().map(|i| i.id).collect();
    let outcomes = apply(&r.env, &r.sys, &ids).unwrap();
    assert!(outcomes.iter().all(|o| o.ok()), "{outcomes:?}");
    assert!(check_all(&r.env, &r.sys).iter().all(|(_, s)| *s == State::Done));

    let outcomes = undo(&r.env, &r.sys, &[]).unwrap();
    assert_eq!(outcomes.len(), ITEMS.len());
    assert!(outcomes.iter().all(|o| o.ok()), "{outcomes:?}");
    // Only the marker comments remain of the wiring — see `wiring::undo`.
    let after: Vec<String> = r
        .read(&r.env.hyprland_lua())
        .lines()
        .filter(|l| !l.starts_with("-- ") || l.starts_with("-- my"))
        .map(str::to_string)
        .collect();
    assert_eq!(after.join("\n") + "\n", hyprland);
    assert_eq!(r.read(&r.env.mimeapps_list()), mimeapps);
    assert!(!r.env.portals_conf().exists(), "a portals.conf setup created is removed again");
    assert!(!r.env.file_manager1_service().exists());
}

// --- keybinds ------------------------------------------------------------

#[test]
fn a_bind_lands_in_shortcuts_toml_with_the_hyprforge_description() {
    let r = rig();
    r.apply("bind-clipboard").unwrap();
    let shortcuts = hyprforge_shortcuts::storage::load(&r.env.shortcuts_toml()).unwrap();
    assert_eq!(shortcuts.len(), 1);
    assert_eq!(shortcuts[0].description, "Clipboard history");
    let lua = r.read(&r.env.keybinds_lua());
    assert!(
        lua.contains("hl.bind([[SUPER + V]], hl.dsp.exec_cmd([[hyprforge-clipmenu]]), { description = [[hyprforge: Clipboard history]] })"),
        "{lua}"
    );
}

/// The user already has Super+E in their own config. Setup names what
/// holds it and writes nothing.
#[test]
fn a_chord_bound_in_the_users_config_is_skipped_and_named() {
    let r = rig();
    r.sys.set_binds(Ok(vec![LiveBind {
        modmask: 64,
        key: "E".into(),
        dispatcher: "__lua".into(),
        description: "my editor".into(),
        ..Default::default()
    }]));
    let state = r.state("bind-files");
    let State::Unavailable { why } = &state else { panic!("{state:?}") };
    assert!(why.contains("Super+E") && why.contains("my editor"), "{why}");

    let files = r.snapshot();
    assert!(r.apply("bind-files").is_err());
    assert_eq!(r.snapshot(), files, "nothing was written");
    assert!(!r.env.shortcuts_toml().exists());
}

/// Hyprland reports whichever spelling the config wrote; `.` is Super+.
/// as much as `period` is.
#[test]
fn a_full_stop_bound_by_its_character_still_counts_as_taken() {
    let r = rig();
    r.sys.set_binds(Ok(vec![LiveBind { modmask: 64, key: ".".into(), ..Default::default() }]));
    assert!(matches!(r.state("bind-emoji"), State::Unavailable { .. }));
}

#[test]
fn a_chord_taken_by_another_hyprforge_shortcut_is_skipped_and_named() {
    let r = rig();
    let mut theirs = hyprforge_shortcuts::Shortcut {
        name: "hyprforge-term-1".into(),
        enabled: true,
        combo: hyprforge_shortcuts::KeyCombo {
            mods: vec![hyprforge_shortcuts::Modifier::Super],
            key: "v".into(),
        },
        description: "Terminal".into(),
        ..Default::default()
    };
    theirs.action.dispatcher = "exec_cmd".into();
    hyprforge_shortcuts::storage::save(&r.env.shortcuts_toml(), &[theirs.clone()]).unwrap();

    let state = r.state("bind-clipboard");
    let State::Unavailable { why } = &state else { panic!("{state:?}") };
    assert!(why.contains("Terminal"), "{why}");
    assert!(r.apply("bind-clipboard").is_err());
    assert_eq!(hyprforge_shortcuts::storage::load(&r.env.shortcuts_toml()).unwrap(), vec![theirs]);
}

/// Moved to another chord in Settings → Shortcuts is still done.
#[test]
fn a_command_already_bound_on_another_chord_is_done() {
    let r = rig();
    r.apply("bind-files").unwrap();
    let mut shortcuts = hyprforge_shortcuts::storage::load(&r.env.shortcuts_toml()).unwrap();
    shortcuts[0].combo.key = "F".into();
    hyprforge_shortcuts::storage::save(&r.env.shortcuts_toml(), &shortcuts).unwrap();
    assert_eq!(r.state("bind-files"), State::Done);
}

#[test]
fn hyprland_not_answering_makes_a_bind_unknown_not_done() {
    let r = rig();
    r.sys.set_binds(Err("hyprctl: no instance".into()));
    assert!(matches!(r.state("bind-lock"), State::Unknown { .. }));
}

/// Hyprland refused the file: the Lua was rolled back by apply_lua, and
/// shortcuts.toml must follow it, with nothing recorded.
#[test]
fn a_rejected_keybinds_file_leaves_shortcuts_toml_and_the_record_as_they_were() {
    let r = rig();
    r.sys.reject_lua(Some("Hyprland rejected the generated shortcuts"));
    assert!(r.apply("bind-dnd").is_err());
    assert!(hyprforge_shortcuts::storage::load(&r.env.shortcuts_toml()).unwrap().is_empty());
    assert!(record::load(&r.env.setup_toml()).unwrap().items.is_empty());
}

// --- services ------------------------------------------------------------

/// The packages enable the daemons for every user. Setup did not, so it
/// records nothing, and undo must not claim to have turned it off —
/// `systemctl --user disable` could not have, anyway.
#[test]
fn a_globally_enabled_unit_setup_didnt_enable_is_not_disabled_by_undo() {
    let r = rig();
    let unit = "hyprforge-trayd.service";
    r.sys.set_unit(unit, MockUnit { enabled_globally: true, active: true, ..Default::default() });
    assert_eq!(r.state("service-trayd"), State::Done);
    assert_eq!(r.apply("service-trayd"), Ok("already done".into()));

    let undone = r.undo("service-trayd").unwrap();
    assert!(undone.contains("nothing to undo"), "{undone}");
    assert!(r.sys.calls().iter().all(|c| !c.contains(unit)), "{:?}", r.sys.calls());
    assert!(r.sys.unit(unit).unwrap().enabled_globally, "still enabled for everyone");
}

/// The explicit off switch for that case is a mask, recorded, and undone
/// by unmasking.
#[test]
fn turning_off_a_globally_enabled_unit_masks_it_and_undo_unmasks_it() {
    let r = rig();
    let unit = "hyprforge-clipd.service";
    r.sys.set_unit(unit, MockUnit { enabled_globally: true, active: true, ..Default::default() });
    let outcome = turn_off_for_me(&r.env, &r.sys, "service-clipd").unwrap();
    assert!(outcome.ok(), "{outcome:?}");
    assert!(r.sys.unit(unit).unwrap().masked);
    assert!(matches!(r.state("service-clipd"), State::Unavailable { .. }));

    let undone = r.undo("service-clipd").unwrap();
    assert!(undone.contains("unmasked"), "{undone}");
    assert!(!r.sys.unit(unit).unwrap().masked);
    assert_eq!(r.state("service-clipd"), State::Done);
}

/// Setup enabled it, and a package also enabled it for everyone: undo
/// removes setup's link and says the unit is still on, rather than
/// reporting it off.
#[test]
fn undo_says_when_a_unit_it_disabled_is_still_enabled_for_everyone() {
    let r = rig();
    let unit = "hyprforge-displayd.service";
    r.apply("service-displayd").unwrap();
    let mut state = r.sys.unit(unit).unwrap();
    state.enabled_globally = true;
    r.sys.set_unit(unit, state);
    let undone = r.undo("service-displayd").unwrap();
    assert!(undone.contains("still enabled for every user"), "{undone}");
}

#[test]
fn a_service_that_isnt_installed_is_unavailable_not_todo() {
    let r = rig();
    r.sys.remove_unit("hyprforge-displayd.service");
    assert!(matches!(r.state("service-displayd"), State::Unavailable { .. }));
    r.sys.remove_binary("hyprforge-trayd");
    assert!(matches!(r.state("service-trayd"), State::Unavailable { .. }));
}

#[test]
fn systemctl_not_answering_is_unknown_never_done() {
    let r = rig();
    r.sys.set_unit("hyprforge-trayd.service", MockUnit { enabled_globally: true, ..Default::default() });
    r.sys.systemctl_unanswered(true);
    assert!(matches!(r.state("service-trayd"), State::Unknown { .. }));
    assert!(matches!(r.state("service-notifd"), State::Unknown { .. }));
}

/// dunst is named before anything happens, turned off by apply, and
/// brought back by undo.
#[test]
fn a_competing_notification_daemon_is_named_replaced_and_restored() {
    let r = rig();
    r.sys.set_unit("dunst.service", MockUnit { enabled_for_user: true, active: true, ..Default::default() });
    let state = r.state("service-notifd");
    let State::Todo { what } = &state else { panic!("{state:?}") };
    assert!(what.contains("Replace dunst"), "{what}");

    r.apply("service-notifd").unwrap();
    let dunst = r.sys.unit("dunst.service").unwrap();
    assert!(!dunst.enabled_for_user && !dunst.active);
    assert!(r.sys.unit("notifd.service").unwrap().active);
    assert_eq!(r.state("service-notifd"), State::Done);

    r.undo("service-notifd").unwrap();
    let dunst = r.sys.unit("dunst.service").unwrap();
    assert!(dunst.enabled_for_user && dunst.active);
    assert!(!r.sys.unit("notifd.service").unwrap().enabled_for_user);
}

/// hyprpolkitagent as this machine runs it: not enabled, started by a
/// `systemctl --user start` line in hyprland.lua. Disabling would change
/// nothing, so it is masked — which that line then fails against — and
/// undo unmasks it and starts it again, leaving its enable state alone.
#[test]
fn an_agent_started_by_config_is_masked_and_brought_back_running() {
    let r = rig();
    r.sys.set_unit("hyprpolkitagent.service", MockUnit { active: true, ..Default::default() });
    r.sys.set_process("hyprpolkitagent", true);
    let state = r.state("service-polkit");
    let State::Todo { what } = &state else { panic!("{state:?}") };
    assert!(what.contains("Replace hyprpolkitagent"), "{what}");

    r.apply("service-polkit").unwrap();
    r.sys.set_process("hyprpolkitagent", false);
    let theirs = r.sys.unit("hyprpolkitagent.service").unwrap();
    assert!(theirs.masked && !theirs.active);
    assert!(!theirs.enabled_for_user, "a mask, not an enable state change");
    assert!(r.sys.unit("hyprforge-polkit.service").unwrap().active);
    assert_eq!(r.state("service-polkit"), State::Done);

    r.undo("service-polkit").unwrap();
    let theirs = r.sys.unit("hyprpolkitagent.service").unwrap();
    assert!(!theirs.masked && theirs.active && !theirs.enabled_for_user);
    let ours = r.sys.unit("hyprforge-polkit.service").unwrap();
    assert!(!ours.enabled_for_user && !ours.active);
}

/// polkit refuses a second agent, so the other one has to be gone before
/// ours starts — the order is the point, not a detail.
#[test]
fn the_other_agent_stops_before_ours_starts() {
    let r = rig();
    r.sys.set_unit("hyprpolkitagent.service", MockUnit { enabled_for_user: true, active: true, ..Default::default() });
    r.apply("service-polkit").unwrap();
    let calls = r.sys.calls();
    let mask = calls.iter().position(|c| c == "mask-now hyprpolkitagent.service").unwrap();
    let ours = calls.iter().position(|c| c == "enable-now hyprforge-polkit.service").unwrap();
    assert!(mask < ours, "{calls:?}");
}

/// An agent that was masked already, or never ran, is not undone into
/// running.
#[test]
fn undo_starts_only_an_agent_that_was_running() {
    let r = rig();
    r.sys.set_unit("hyprpolkitagent.service", MockUnit { enabled_for_user: true, ..Default::default() });
    r.apply("service-polkit").unwrap();
    r.undo("service-polkit").unwrap();
    let theirs = r.sys.unit("hyprpolkitagent.service").unwrap();
    assert!(!theirs.masked && !theirs.active && theirs.enabled_for_user);
}

/// polkit-gnome by a bare `exec` cannot be switched off for good; the
/// item names it, by its full name, rather than half-replacing it.
#[test]
fn an_agent_outside_systemd_is_named_and_left_alone() {
    let r = rig();
    r.sys.set_process("polkit-gnome-au", true);
    let state = r.state("service-polkit");
    let State::Unavailable { why } = &state else { panic!("{state:?}") };
    assert!(why.contains("polkit-gnome") && why.contains("autostart"), "{why}");
}

/// A competitor a package enabled for everyone survives `disable`, so it
/// is masked — and unmasked again on undo.
#[test]
fn a_globally_enabled_competitor_is_masked_and_unmasked() {
    let r = rig();
    r.sys.set_unit("mako.service", MockUnit { enabled_globally: true, active: true, ..Default::default() });
    r.apply("service-notifd").unwrap();
    assert!(r.sys.unit("mako.service").unwrap().masked);
    let entry = record::load(&r.env.setup_toml()).unwrap().items.remove("service-notifd").unwrap();
    let Change::Notifd { replaced, .. } = entry.change else { panic!() };
    assert!(replaced[0].masked);

    r.undo("service-notifd").unwrap();
    let mako = r.sys.unit("mako.service").unwrap();
    assert!(!mako.masked && mako.active);
}

/// Started by `exec-once`, a competitor cannot be stopped for good from
/// here; the item says what to remove instead of half-doing it.
#[test]
fn a_competitor_started_by_the_users_config_is_named_and_left_alone() {
    let r = rig();
    r.sys.set_process("swaync", true);
    let state = r.state("service-notifd");
    let State::Unavailable { why } = &state else { panic!("{state:?}") };
    assert!(why.contains("swaync") && why.contains("autostart"), "{why}");
}

// --- idle ------------------------------------------------------------------

#[test]
fn the_previous_lock_command_is_named_and_restored() {
    let r = rig();
    let mut settings = hyprforge_ecosystem::idle::Settings::default();
    settings.general.lock_cmd = "hyprlock".into();
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &settings).unwrap();
    let State::Todo { what } = r.state("idle-lock") else { panic!() };
    assert!(what.contains("hyprlock"), "{what}");

    r.apply("idle-lock").unwrap();
    let conf = r.read(&r.env.idle_conf());
    assert!(conf.contains("lock_cmd = pidof hyprforge-lock || hyprforge-lock"), "{conf}");
    assert!(r.read(&r.env.hypridle_conf()).contains(&r.env.idle_conf().display().to_string()));

    r.undo("idle-lock").unwrap();
    let back: hyprforge_ecosystem::idle::Settings =
        hyprforge_ecosystem::storage::load(&r.env.idle_toml()).unwrap();
    assert_eq!(back.general.lock_cmd, "hyprlock");
}

/// An idle command in hyprlang dispatch syntax is rewritten, and undo
/// puts the user's own text back.
#[test]
fn an_old_dpms_dispatch_is_rewritten_and_undo_restores_it() {
    let r = rig();
    let mut settings = hyprforge_ecosystem::idle::Settings::default();
    settings.listeners.push(hyprforge_ecosystem::idle::Listener {
        timeout: 330,
        on_timeout: "hyprctl dispatch dpms off".into(),
        on_resume: "hyprctl dispatch dpms on".into(),
        ..Default::default()
    });
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &settings).unwrap();
    assert!(r.state("idle-dispatch").is_todo());

    r.apply("idle-dispatch").unwrap();
    let conf = r.read(&r.env.idle_conf());
    assert!(conf.contains("hl.dsp.dpms({ action = \"off\" })"), "{conf}");
    assert!(!conf.contains("dispatch dpms off"), "{conf}");
    assert_eq!(r.state("idle-dispatch"), State::Done);

    r.undo("idle-dispatch").unwrap();
    let back: hyprforge_ecosystem::idle::Settings =
        hyprforge_ecosystem::storage::load(&r.env.idle_toml()).unwrap();
    assert_eq!(back, settings);
}

/// A dispatch this cannot translate is the user's to fix, and setup says
/// so instead of offering to do something it would not.
#[test]
fn an_old_dispatch_only_a_person_can_translate_is_unavailable() {
    let r = rig();
    let mut settings = hyprforge_ecosystem::idle::Settings::default();
    settings.listeners.push(hyprforge_ecosystem::idle::Listener {
        timeout: 60,
        on_timeout: "hyprctl dispatch exec kitty".into(),
        ..Default::default()
    });
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &settings).unwrap();
    let state = r.state("idle-dispatch");
    let State::Unavailable { why } = &state else { panic!("{state:?}") };
    assert!(why.contains("exec kitty"), "{why}");
}

// --- idle-inhibitors and idle-absent-light ---------------------------------

fn idle_settings(r: &Rig) -> hyprforge_ecosystem::idle::Settings {
    hyprforge_ecosystem::storage::load(&r.env.idle_toml()).unwrap()
}

fn step(timeout: u32, on_timeout: &str, ignore_inhibit: bool) -> hyprforge_ecosystem::idle::Listener {
    hyprforge_ecosystem::idle::Listener {
        timeout,
        on_timeout: on_timeout.into(),
        ignore_inhibit,
        ..Default::default()
    }
}

/// The owner's case: four steps that all ignore what keeps the screen on.
/// Every one is switched off, the generated file stops saying so, and undo
/// puts the switches back exactly.
#[test]
fn every_step_that_ignores_what_keeps_the_screen_on_is_switched_off_and_undo_switches_it_back() {
    let r = rig();
    let before = vec![
        step(150, "brightnessctl -s set 10%", true),
        step(300, "loginctl lock-session", true),
        step(330, "hyprctl dispatch 'hl.dsp.dpms({ action = \"off\" })'", true),
        step(1800, "systemctl suspend", true),
    ];
    let settings = hyprforge_ecosystem::idle::Settings { listeners: before.clone(), ..Default::default() };
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &settings).unwrap();
    let State::Todo { what } = r.state("idle-inhibitors") else { panic!() };
    assert_eq!(what, "Let videos, games and other apps keep the screen on");

    r.apply("idle-inhibitors").unwrap();
    assert!(idle_settings(&r).listeners.iter().all(|l| !l.ignore_inhibit));
    assert!(!r.read(&r.env.idle_conf()).contains("ignore_inhibit"));
    assert_eq!(r.state("idle-inhibitors"), State::Done);

    r.undo("idle-inhibitors").unwrap();
    assert_eq!(idle_settings(&r).listeners, before);
    assert!(r.read(&r.env.idle_conf()).contains("ignore_inhibit = true"));
}

/// Keep awake no longer holds the screen on (plain Keep awake only stops
/// sleep), so a repair that named it would promise something that is not
/// true: the screen would still dim and lock under it.
#[test]
fn the_screen_repair_promises_only_that_what_asks_can_keep_the_screen_on() {
    let r = rig();
    let item = item("idle-inhibitors").expect("the item exists");
    let settings = hyprforge_ecosystem::idle::Settings {
        listeners: vec![step(150, "brightnessctl -s set 10%", true)],
        ..Default::default()
    };
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &settings).unwrap();
    let State::Todo { what } = r.state("idle-inhibitors") else { panic!() };
    for text in [item.label, item.why, what.as_str()] {
        assert!(!text.contains("Keep awake"), "names Keep awake: {text}");
    }
}

/// Only the flag changes: a step that never had it, the general block and
/// the order are the user's and stay as written.
#[test]
fn switching_the_flag_off_touches_nothing_else_in_the_idle_file() {
    let r = rig();
    let mut settings = hyprforge_ecosystem::idle::Settings::default();
    settings.general.lock_cmd = "my-lock".into();
    settings.general.ignore_dbus_inhibit = true;
    settings.listeners = vec![
        step(100, "my-hand-written --thing", false),
        step(200, "brightnessctl -s set 10%", true),
    ];
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &settings).unwrap();
    r.apply("idle-inhibitors").unwrap();
    let mut expected = settings.clone();
    expected.listeners[1].ignore_inhibit = false;
    assert_eq!(idle_settings(&r), expected);
}

/// A step the user has edited since is theirs: undo says so and leaves it.
#[test]
fn undo_leaves_a_step_the_user_changed_since_and_says_so() {
    let r = rig();
    let settings = hyprforge_ecosystem::idle::Settings {
        listeners: vec![step(150, "brightnessctl -s set 10%", true), step(300, "loginctl lock-session", true)],
        ..Default::default()
    };
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &settings).unwrap();
    r.apply("idle-inhibitors").unwrap();
    let mut now = idle_settings(&r);
    now.listeners[1].on_timeout = "my-own-lock".into();
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &now).unwrap();

    let said = r.undo("idle-inhibitors").unwrap();
    assert!(said.contains("1 step was changed or removed since"), "{said}");
    let back = idle_settings(&r);
    assert!(back.listeners[0].ignore_inhibit);
    assert_eq!(back.listeners[1], step(300, "my-own-lock", false));
}

/// A file that will not parse is not "nothing configured": both items say
/// they cannot tell, and neither touches it.
#[test]
fn an_idle_file_that_will_not_parse_is_never_rewritten_by_either_idle_repair() {
    let r = rig();
    std::fs::write(r.env.idle_toml(), "= not toml").unwrap();
    for id in ["idle-inhibitors", "idle-absent-light"] {
        assert!(matches!(r.state(id), State::Unknown { .. }), "{id}");
        assert!(r.apply(id).is_err(), "{id}");
    }
    assert_eq!(r.read(&r.env.idle_toml()), "= not toml");
}

/// The keyboard light the sample dims is not here: the step goes, and the
/// others — a hand-written one included — are exactly what they were.
#[test]
fn a_step_for_a_light_this_machine_lacks_is_removed_and_undo_puts_it_back() {
    let r = rig();
    let before = idle_settings(&r);
    let State::Todo { what } = r.state("idle-absent-light") else { panic!() };
    assert_eq!(what, "Stop dimming a keyboard light this machine doesn't have (smc::kbd_backlight)");

    r.apply("idle-absent-light").unwrap();
    let after = idle_settings(&r);
    assert_eq!(after.listeners, before.listeners[..1]);
    assert!(!r.read(&r.env.idle_conf()).contains("kbd_backlight"));
    assert_eq!(r.state("idle-absent-light"), State::Done);

    r.undo("idle-absent-light").unwrap();
    assert_eq!(idle_settings(&r), before);
    assert!(is_todo(&r.state("idle-absent-light")));
}

/// The light is here (this is the machine it was written for), or no step
/// names one: nothing to repair, and that is a state, not a failure.
#[test]
fn nothing_to_repair_is_unavailable_with_a_reason() {
    let r = rig();
    std::fs::create_dir_all(r.env.sys_dir.join("class/leds/smc::kbd_backlight")).unwrap();
    let state = r.state("idle-absent-light");
    let State::Unavailable { why } = &state else { panic!("{state:?}") };
    assert_eq!(why, "no idle step names a missing light");

    let settings = hyprforge_ecosystem::idle::Settings {
        listeners: vec![step(150, "brightnessctl -s set 10%", false)],
        ..Default::default()
    };
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &settings).unwrap();
    assert!(matches!(r.state("idle-absent-light"), State::Unavailable { .. }));
}

/// The one that matters: when the machine's lights cannot be listed, the
/// light is not "absent". Reading it so would offer to delete steps for
/// every light, the screen's own among them.
#[test]
fn a_lights_listing_that_cannot_be_read_leaves_every_step_alone() {
    let r = rig();
    std::fs::remove_dir_all(&r.env.sys_dir).unwrap();
    let state = r.state("idle-absent-light");
    assert!(matches!(state, State::Unknown { .. }), "{state:?}");
    let before = r.read(&r.env.idle_toml());
    assert!(r.apply("idle-absent-light").is_err());
    assert_eq!(r.read(&r.env.idle_toml()), before);
}

/// A step that does the light and something else is not "the light": it
/// stays, whole.
#[test]
fn a_step_that_also_does_something_else_is_not_removed() {
    let r = rig();
    let mut settings = idle_settings(&r);
    settings.listeners[1].on_timeout = "brightnessctl -sd smc::kbd_backlight set 0 && notify-send dimmed".into();
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &settings).unwrap();
    assert!(matches!(r.state("idle-absent-light"), State::Unavailable { .. }));
}

/// hypridle has no IPC: both repairs restart it only if it was running.
#[test]
fn the_idle_repairs_restart_hypridle_only_if_it_was_running() {
    let r = rig();
    r.apply("idle-inhibitors").unwrap();
    assert!(!r.sys.calls().contains(&"restart-idle".to_string()));
    r.sys.set_process("hypridle", true);
    r.apply("idle-absent-light").unwrap();
    assert!(r.sys.calls().contains(&"restart-idle".to_string()));
}

/// The owner's own `idle.toml`, copied verbatim on 2026-12-01 (commands and
/// timeouts only): the flag on at 0, 1, 2 and 5, the Apple keyboard light
/// second, and a listener with no device at the end.
const OWNER_IDLE: &str = include_str!("fixtures/owner-idle.toml");

#[test]
fn the_owners_idle_toml_gets_all_four_flags_cleared_and_nothing_else() {
    let r = rig();
    std::fs::write(r.env.idle_toml(), OWNER_IDLE).unwrap();
    let original = idle_settings(&r);
    assert_eq!(
        original.listeners.iter().map(|l| l.ignore_inhibit).collect::<Vec<_>>(),
        [true, true, true, false, false, true],
        "the fixture is the file it claims to be"
    );
    assert!(is_todo(&r.state("idle-inhibitors")) && is_todo(&r.state("idle-absent-light")));

    // Both together, in the order Set up applies them.
    let outcomes = apply(&r.env, &r.sys, &["idle-inhibitors", "idle-absent-light"]).unwrap();
    assert!(outcomes.iter().all(|o| o.ok()), "{outcomes:?}");
    let now = idle_settings(&r);
    // Only the keyboard light's step is gone; the device-less
    // `brightnessctl set 0` (the screen's own) stays.
    assert_eq!(now.listeners.len(), 5);
    assert!(now.listeners.iter().all(|l| !l.ignore_inhibit));
    assert!(now.listeners.iter().all(|l| !l.on_timeout.contains("smc::")));
    assert_eq!(now.general, original.general);
    for kept in [0, 2, 3, 4, 5] {
        let mut expected = original.listeners[kept].clone();
        expected.ignore_inhibit = false;
        assert!(now.listeners.contains(&expected), "listener {kept} changed");
    }
    let conf = r.read(&r.env.idle_conf());
    assert!(!conf.contains("ignore_inhibit") && !conf.contains("kbd_backlight"), "{conf}");

    // Undo-all, in reverse. The file comes back as it was, byte for byte:
    // saving edits the file in place, so what the owner wrote (and the
    // spelling of it) is what returns, not a re-rendering of the settings.
    let undone = undo(&r.env, &r.sys, &[]).unwrap();
    assert!(undone.iter().all(|o| o.ok()), "{undone:?}");
    assert_eq!(r.read(&r.env.idle_toml()), OWNER_IDLE);
    assert_eq!(idle_settings(&r), original);
    assert!(record::load(&r.env.setup_toml()).unwrap().items.is_empty());
}

/// The same file with the comments a person writes and the keys a newer
/// build adds (`inhibit_sleep`, `condition_cmd`, `[hyprforge]`): saving it
/// must not cost either.
const COMMENTED_IDLE: &str = include_str!("fixtures/owner-idle-commented.toml");

#[test]
fn undoing_both_idle_repairs_brings_the_owners_file_back_byte_for_byte() {
    let r = rig();
    std::fs::write(r.env.idle_toml(), OWNER_IDLE).unwrap();
    let outcomes = apply(&r.env, &r.sys, &["idle-inhibitors", "idle-absent-light"]).unwrap();
    assert!(outcomes.iter().all(|o| o.ok()), "{outcomes:?}");
    assert_ne!(r.read(&r.env.idle_toml()), OWNER_IDLE, "the repairs changed nothing");
    let undone = undo(&r.env, &r.sys, &[]).unwrap();
    assert!(undone.iter().all(|o| o.ok()), "{undone:?}");
    assert_eq!(r.read(&r.env.idle_toml()), OWNER_IDLE);
}

#[test]
fn the_idle_repairs_keep_your_comments_and_a_newer_builds_keys() {
    let r = rig();
    std::fs::write(r.env.idle_toml(), COMMENTED_IDLE).unwrap();
    let outcomes = apply(&r.env, &r.sys, &["idle-inhibitors"]).unwrap();
    assert!(outcomes.iter().all(|o| o.ok()), "{outcomes:?}");
    let now = r.read(&r.env.idle_toml());
    // Exactly the `ignore_inhibit = true` lines changed, four of them.
    let before: Vec<&str> = COMMENTED_IDLE.lines().collect();
    let after: Vec<&str> = now.lines().collect();
    assert_eq!(before.len(), after.len(), "{now}");
    let changed: Vec<(&str, &str)> = before.iter().zip(&after).filter(|(a, b)| a != b).map(|(a, b)| (*a, *b)).collect();
    assert_eq!(changed.len(), 4, "{changed:?}");
    assert!(changed.iter().all(|c| *c == ("ignore_inhibit = true", "ignore_inhibit = false")), "{changed:?}");
    for kept in [
        "# Idle, by hand as well as from Settings.",
        "# Dim the screen first.",
        "# The Apple keyboard light, from the sample config.",
        "# five minutes",
        "# Screen off.",
        "# Sleep, but only on battery.",
        "# end of file",
        "inhibit_sleep = 3",
        "condition_cmd = \"! systemd-ac-power\"",
        "[hyprforge]",
    ] {
        assert!(now.contains(kept), "lost {kept:?}:\n{now}");
    }
}

#[test]
fn removing_the_missing_light_step_takes_its_comment_with_it() {
    let r = rig();
    std::fs::write(r.env.idle_toml(), COMMENTED_IDLE).unwrap();
    let outcomes = apply(&r.env, &r.sys, &["idle-absent-light"]).unwrap();
    assert!(outcomes.iter().all(|o| o.ok()), "{outcomes:?}");
    let now = r.read(&r.env.idle_toml());
    assert!(!now.contains("Apple keyboard light") && !now.contains("smc::"), "{now}");
    assert!(now.contains("# Dim the screen first."), "{now}");
    assert!(now.contains("inhibit_sleep = 3") && now.contains("[hyprforge]"), "{now}");
}

/// An identical step already there is not duplicated by undo — and the
/// hypridle restart is skipped when nothing came back.
#[test]
fn undo_puts_back_a_listener_only_if_it_is_not_already_there() {
    let r = rig();
    std::fs::write(r.env.idle_toml(), OWNER_IDLE).unwrap();
    r.apply("idle-absent-light").unwrap();
    let mut now = idle_settings(&r);
    let again = hyprforge_ecosystem::idle::Listener {
        timeout: 150,
        on_timeout: "brightnessctl -sd smc::kbd_backlight set 0".into(),
        on_resume: "brightnessctl -rd smc::kbd_backlight".into(),
        ignore_inhibit: true,
    };
    now.listeners.push(again);
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &now).unwrap();
    r.sys.set_process("hypridle", true);
    let restarts = |r: &Rig| r.sys.calls().iter().filter(|c| *c == "restart-idle").count();
    let before = restarts(&r);
    r.undo("idle-absent-light").unwrap();
    assert_eq!(idle_settings(&r), now, "nothing changed, so nothing was written");
    assert_eq!(restarts(&r), before, "and hypridle was not restarted for it");
}

/// A step the user added since, identical but for its resume command and
/// with the flag off, keeps its value: only what this item cleared is
/// switched back.
#[test]
fn undo_restores_only_the_flags_this_item_cleared() {
    let r = rig();
    let mine = step(150, "brightnessctl -s set 10%", true);
    let settings = hyprforge_ecosystem::idle::Settings {
        listeners: vec![hyprforge_ecosystem::idle::Listener { on_resume: "brightnessctl -r".into(), ..mine }],
        ..Default::default()
    };
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &settings).unwrap();
    r.apply("idle-inhibitors").unwrap();
    let mut now = idle_settings(&r);
    // The user's own, put in front: same timeout and command.
    now.listeners.insert(0, step(150, "brightnessctl -s set 10%", false));
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &now).unwrap();

    r.undo("idle-inhibitors").unwrap();
    let back = idle_settings(&r);
    assert_eq!(back.listeners[0], step(150, "brightnessctl -s set 10%", false), "the user's own is untouched");
    assert!(back.listeners[1].ignore_inhibit);
}

/// Applying twice before an undo must not lose what the first apply
/// recorded: it is the user's own text and exists nowhere else.
#[test]
fn applying_again_keeps_what_the_first_apply_recorded() {
    let r = rig();
    std::fs::write(r.env.idle_toml(), OWNER_IDLE).unwrap();
    let original = idle_settings(&r);
    r.apply("idle-absent-light").unwrap();
    // The user adds another step for a light this machine lacks, and the
    // item is offered and applied again.
    let mut now = idle_settings(&r);
    let second = hyprforge_ecosystem::idle::Listener {
        timeout: 200,
        on_timeout: "brightnessctl -sd rgb:kbd_backlight set 0".into(),
        ..Default::default()
    };
    now.listeners.push(second.clone());
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &now).unwrap();
    assert!(is_todo(&r.state("idle-absent-light")));
    r.apply("idle-absent-light").unwrap();
    r.undo("idle-absent-light").unwrap();
    let back = idle_settings(&r);
    assert!(back.listeners.contains(&second));
    assert!(back.listeners.iter().any(|l| l.on_timeout.contains("smc::kbd_backlight")));
    assert_eq!(back.listeners.len(), original.listeners.len() + 1);

    // The same for the flags.
    let r = rig();
    let settings = hyprforge_ecosystem::idle::Settings {
        listeners: vec![step(150, "dim", true), step(300, "lock", false)],
        ..Default::default()
    };
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &settings).unwrap();
    r.apply("idle-inhibitors").unwrap();
    let mut now = idle_settings(&r);
    now.listeners[1].ignore_inhibit = true;
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &now).unwrap();
    r.apply("idle-inhibitors").unwrap();
    r.undo("idle-inhibitors").unwrap();
    assert!(idle_settings(&r).listeners.iter().all(|l| l.ignore_inhibit), "both come back");
}

/// A record written before the resume command was kept for each step: a
/// later apply merges into it, and what it never recorded matches on
/// timeout and command alone instead of demanding an empty resume.
#[test]
fn an_old_record_without_resume_commands_still_undoes_after_a_later_apply() {
    let r = rig();
    let mut with_resume = step(150, "dim", false);
    with_resume.on_resume = "brightnessctl -r".into();
    let settings = hyprforge_ecosystem::idle::Settings {
        listeners: vec![with_resume, step(300, "lock", true)],
        ..Default::default()
    };
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &settings).unwrap();
    std::fs::create_dir_all(r.env.hyprforge_dir()).unwrap();
    std::fs::write(
        r.env.setup_toml(),
        "[items.idle-inhibitors]\napplied = \"x\"\n[items.idle-inhibitors.change]\nkind = \"idle-inhibitors\"\nlisteners = [[150, \"dim\"]]\n",
    )
    .unwrap();
    r.apply("idle-inhibitors").unwrap();
    r.undo("idle-inhibitors").unwrap();
    let back = idle_settings(&r);
    assert!(back.listeners.iter().all(|l| l.ignore_inhibit), "both come back: {back:?}");
}

/// "Keyboard light" is said only of a keyboard light.
#[test]
fn the_step_calls_a_light_a_keyboard_light_only_when_it_is_one() {
    let r = rig();
    let State::Todo { what } = r.state("idle-absent-light") else { panic!() };
    assert!(what.contains("keyboard light"), "{what}");
    let settings = hyprforge_ecosystem::idle::Settings {
        listeners: vec![step(150, "brightnessctl -sd amdgpu_bl0 set 10%", false)],
        ..Default::default()
    };
    hyprforge_ecosystem::storage::save(&r.env.idle_toml(), &settings).unwrap();
    let State::Todo { what } = r.state("idle-absent-light") else { panic!() };
    assert_eq!(what, "Stop changing a light this machine doesn't have (amdgpu_bl0)");
}

/// A machine whose `class` exists but lists neither kind of light has no
/// lights: that is an answer, not "cannot tell".
#[test]
fn a_machine_with_no_lights_at_all_is_asked_not_given_up_on() {
    let r = rig();
    std::fs::remove_dir_all(r.env.sys_dir.join("class")).unwrap();
    std::fs::create_dir_all(r.env.sys_dir.join("class")).unwrap();
    assert!(is_todo(&r.state("idle-absent-light")));
}

/// The lock command in the user's own hypridle.conf is what runs today,
/// and the item says what it would replace.
#[test]
fn a_lock_command_in_the_users_hypridle_conf_is_named() {
    let r = rig();
    std::fs::write(r.env.hypridle_conf(), "general {\n    lock_cmd = swaylock\n}\n").unwrap();
    let State::Todo { what } = r.state("idle-lock") else { panic!() };
    assert!(what.contains("swaylock"), "{what}");
}

/// hypridle has no IPC: restarted if running, never started if not.
#[test]
fn hypridle_is_restarted_only_if_it_was_running() {
    let r = rig();
    r.apply("idle-lock").unwrap();
    assert!(!r.sys.calls().contains(&"restart-idle".to_string()));

    let r = rig();
    r.sys.set_process("hypridle", true);
    r.apply("idle-lock").unwrap();
    assert!(r.sys.calls().contains(&"restart-idle".to_string()));
}

// --- the rest -----------------------------------------------------------------

#[test]
fn the_previous_folder_handler_is_named_and_restored() {
    let r = rig();
    let State::Todo { what } = r.state("default-folders") else { panic!() };
    assert!(what.contains("instead of Nemo"), "{what}");
    r.apply("default-folders").unwrap();
    assert!(r.read(&r.env.mimeapps_list()).contains("inode/directory=hyprforge-files.desktop"));
    r.undo("default-folders").unwrap();
    assert_eq!(
        r.read(&r.env.mimeapps_list()),
        "[Default Applications]\ninode/directory=nemo.desktop\n"
    );
}

#[test]
fn an_app_with_no_desktop_entry_is_unavailable() {
    let r = rig();
    std::fs::remove_file(r.env.data_home.join("applications/hyprforge-media.desktop")).unwrap();
    assert!(matches!(r.state("default-images"), State::Unavailable { .. }));
}

/// The user's other portal choices, and their `default=`, survive.
#[test]
fn portals_conf_keeps_the_users_lines_and_their_default() {
    let r = rig();
    let original = "[preferred]\ndefault=gnome;gtk\norg.freedesktop.impl.portal.Screenshot=hyprland\n";
    std::fs::create_dir_all(r.env.portals_conf().parent().unwrap()).unwrap();
    std::fs::write(r.env.portals_conf(), original).unwrap();
    r.apply("portal-dialog").unwrap();
    let text = r.read(&r.env.portals_conf());
    assert!(text.contains("default=gnome;gtk") && text.contains("Screenshot=hyprland"), "{text}");
    assert!(!text.contains("default=hyprland;gtk"), "{text}");
    assert!(r.sys.calls().contains(&"try-restart xdg-desktop-portal.service".to_string()));
    r.undo("portal-dialog").unwrap();
    assert_eq!(r.read(&r.env.portals_conf()), original);
}

#[test]
fn a_previous_file_manager1_service_is_restored() {
    let r = rig();
    let nemo = "[D-BUS Service]\nName=org.freedesktop.FileManager1\nExec=/usr/bin/nemo-desktop\n";
    std::fs::create_dir_all(r.env.file_manager1_service().parent().unwrap()).unwrap();
    std::fs::write(r.env.file_manager1_service(), nemo).unwrap();
    assert!(r.state("show-in-folder").is_todo());
    r.apply("show-in-folder").unwrap();
    assert!(r.read(&r.env.file_manager1_service()).contains("Exec=/usr/bin/hyprforge-files --dbus-service"));
    assert!(r.sys.calls().contains(&"reload-session-bus".to_string()));
    r.undo("show-in-folder").unwrap();
    assert_eq!(r.read(&r.env.file_manager1_service()), nemo);
}

#[test]
fn the_gtk_portal_variable_says_it_waits_for_the_next_login() {
    let r = rig();
    let State::Todo { what } = r.state("gtk-portal") else { panic!() };
    assert!(what.contains("next login"), "{what}");
    r.apply("gtk-portal").unwrap();
    assert!(r.read(&r.env.session_lua()).contains("hl.env([[GTK_USE_PORTAL]], [[1]])"));
}

#[test]
fn notif_blur_writes_layer_rules_hyprland_reads() {
    let r = rig();
    r.apply("notif-blur").unwrap();
    let lua = r.read(&r.env.window_rules_lua());
    assert!(lua.contains("match = { namespace = [[^notif$]] }, blur = true"), "{lua}");
    assert!(lua.contains("[[^notif-center$]]"), "{lua}");
}

// --- lock restore ------------------------------------------------------------

#[test]
fn lock_restore_writes_the_option_hyprland_reads_into_system_lua() {
    let r = rig();
    r.apply("lock-restore").unwrap();
    let lua = r.read(&r.env.system_lua());
    assert!(lua.contains("allow_session_lock_restore = true"), "{lua}");
    assert!(r.read(&r.env.system_toml()).contains("\"misc:allow_session_lock_restore\" = true"));
}

/// Everything else the System page owns survives an apply and an undo,
/// and a value the user had before comes back rather than being cleared.
#[test]
fn lock_restore_undo_puts_back_what_system_toml_held_and_keeps_the_rest() {
    let r = rig();
    std::fs::create_dir_all(r.env.hyprforge_dir()).unwrap();
    std::fs::write(
        r.env.system_toml(),
        "\"misc:vrr\" = 1\n\"misc:allow_session_lock_restore\" = false\n",
    )
    .unwrap();
    r.apply("lock-restore").unwrap();
    r.undo("lock-restore").unwrap();
    let toml = r.read(&r.env.system_toml());
    assert!(toml.contains("\"misc:allow_session_lock_restore\" = false"), "{toml}");
    assert!(toml.contains("\"misc:vrr\" = 1"), "{toml}");
}

/// Turned off by hand on the System page after setup turned it on: that
/// is the user's choice now, and undo does not override it.
#[test]
fn lock_restore_undo_leaves_a_value_the_user_changed_since() {
    let r = rig();
    r.apply("lock-restore").unwrap();
    std::fs::write(r.env.system_toml(), "\"misc:allow_session_lock_restore\" = false\n").unwrap();
    let files = r.snapshot();
    let said = r.undo("lock-restore").unwrap();
    assert!(said.contains("changed since"), "{said}");
    let mut after = r.snapshot();
    after.remove(&r.env.setup_toml());
    let mut before = files;
    before.remove(&r.env.setup_toml());
    assert_eq!(after, before, "nothing but the record moved");
}

/// Hyprland refusing the generated file leaves `system.toml` as it was,
/// so the page and the running compositor still agree.
#[test]
fn a_rejected_system_lua_leaves_system_toml_as_it_was() {
    let r = rig();
    std::fs::create_dir_all(r.env.hyprforge_dir()).unwrap();
    std::fs::write(r.env.system_toml(), "\"misc:vrr\" = 1\n").unwrap();
    r.sys.reject_lua(Some("system.lua:1: bad"));
    assert!(r.apply("lock-restore").is_err());
    assert_eq!(r.read(&r.env.system_toml()), "\"misc:vrr\" = 1\n");
    assert!(is_todo(&r.state("lock-restore")));
}

#[test]
fn a_hyprland_conf_only_setup_cannot_be_wired() {
    let r = rig();
    std::fs::remove_file(r.env.hyprland_lua()).unwrap();
    std::fs::write(r.env.hypr_dir().join("hyprland.conf"), "monitor=,preferred,auto,1\n").unwrap();
    assert!(matches!(r.state("wiring"), State::Unavailable { .. }));
}

/// Undo of the wiring takes out its own lines and nothing of the user's.
#[test]
fn wiring_undo_removes_only_the_lines_setup_added() {
    let r = rig();
    let mut user = r.read(&r.env.hyprland_lua());
    user.push_str("require(\"hyprforge/keybinds\")\n");
    std::fs::write(r.env.hyprland_lua(), &user).unwrap();
    r.apply("wiring").unwrap();
    r.undo("wiring").unwrap();
    let after = r.read(&r.env.hyprland_lua());
    assert!(after.contains("require(\"hyprforge/keybinds\")"), "the user's own line stays: {after}");
    assert!(!after.contains("require(\"hyprforge/session\")"), "{after}");
}

// --- the record ------------------------------------------------------------

/// Unparseable is not empty: undo refuses rather than undoing nothing,
/// and apply refuses rather than overwrite the only record.
#[test]
fn an_unparseable_setup_toml_refuses_undo_and_apply() {
    let r = rig();
    r.apply("bind-files").unwrap();
    std::fs::write(r.env.setup_toml(), "items = = broken").unwrap();
    let files = r.snapshot();
    assert!(undo(&r.env, &r.sys, &[]).is_err());
    assert!(apply(&r.env, &r.sys, &["bind-lock"]).is_err());
    assert_eq!(r.snapshot(), files, "nothing was touched");
}

#[test]
fn a_check_that_cannot_read_its_file_is_unknown_never_done() {
    let r = rig();
    std::fs::create_dir_all(r.env.hyprforge_dir()).unwrap();
    for path in [
        r.env.shortcuts_toml(),
        r.env.idle_toml(),
        r.env.window_rules_toml(),
        r.env.session_toml(),
        r.env.system_toml(),
    ] {
        std::fs::write(path, "= not toml").unwrap();
    }
    for id in ["bind-files", "idle-lock", "idle-dispatch", "idle-inhibitors", "idle-absent-light", "lock-restore", "notif-blur", "gtk-portal"] {
        assert!(matches!(r.state(id), State::Unknown { .. }), "{id}: {:?}", r.state(id));
    }
}

#[test]
fn an_item_whose_program_isnt_installed_is_unavailable_not_todo() {
    let r = rig();
    for (binary, id) in [
        ("hyprforge-clipmenu", "bind-clipboard"),
        ("hypridle", "idle-lock"),
        ("hyprforge-lock", "lock-restore"),
        ("notifd", "notif-blur"),
        ("hyprforge-polkit", "polkit-blur"),
        ("hyprforge-files-portal", "portal-dialog"),
        ("hyprforge-files", "show-in-folder"),
    ] {
        r.sys.remove_binary(binary);
        let state = r.state(id);
        let State::Unavailable { why } = &state else { panic!("{id}: {state:?}") };
        assert!(why.contains(binary), "{why}");
    }
}

/// Previous Versions: [`rig`] already has snapper's `home` config.
fn snapper_rig() -> Rig {
    rig()
}

#[test]
fn previous_versions_adds_this_user_beside_the_others_and_turns_on_the_acl() {
    let r = snapper_rig();
    assert!(matches!(r.state("previous-versions"), State::Todo { .. }));
    r.apply("previous-versions").unwrap();
    assert_eq!(r.sys.calls().last().unwrap(), "snapper -c home set-config ALLOW_USERS=sam alex SYNC_ACL=yes");
    assert_eq!(r.state("previous-versions"), State::Done, "the check reads what snapper wrote");
}

/// Undo takes the user off while syncing is still on — so snapper takes
/// the ACL back off `.snapshots` — then puts syncing back.
#[test]
fn previous_versions_undo_removes_the_user_before_the_acl_syncing() {
    let r = snapper_rig();
    r.apply("previous-versions").unwrap();
    r.undo("previous-versions").unwrap();
    let calls = r.sys.calls();
    let n = calls.len();
    assert_eq!(calls[n - 2], "snapper -c home set-config ALLOW_USERS=sam");
    assert_eq!(calls[n - 1], "snapper -c home set-config SYNC_ACL=no");
    assert!(matches!(r.state("previous-versions"), State::Todo { .. }));
}

/// With no local copy, the vendor's stack is copied to /etc/pam.d with
/// the reader first; undo removes the copy, so the vendor's applies
/// again — never an edit of the vendor file.
#[test]
fn fingerprint_writes_a_local_stack_and_undo_removes_it() {
    let r = rig();
    let local = r.env.pam_dir.join("polkit-1");
    assert!(is_todo(&r.state("fingerprint-polkit")));
    r.apply("fingerprint-polkit").unwrap();
    let written = r.read(&local);
    assert!(written.contains("auth       sufficient   pam_fprintd.so timeout=10"), "{written}");
    assert!(written.contains("auth       include      system-auth"));
    assert_eq!(r.read(&r.env.vendor_pam_dir.join("polkit-1")), POLKIT_STACK, "the vendor's file is never touched");
    r.undo("fingerprint-polkit").unwrap();
    assert!(!local.exists(), "no local copy before, none after");
    assert!(is_todo(&r.state("fingerprint-polkit")));
}

/// A local stack someone wrote themselves is the one changed — and the
/// one put back, word for word.
#[test]
fn fingerprint_keeps_a_local_stack_and_undo_restores_it_exactly() {
    let r = rig();
    let local = r.env.pam_dir.join("polkit-1");
    let mine = "#%PAM-1.0\n# mine\nauth       required     pam_env.so\nauth       include      system-auth\naccount    include      system-auth\n";
    std::fs::create_dir_all(&r.env.pam_dir).unwrap();
    std::fs::write(&local, mine).unwrap();
    r.apply("fingerprint-polkit").unwrap();
    assert!(r.read(&local).contains("# mine"));
    r.undo("fingerprint-polkit").unwrap();
    assert_eq!(r.read(&local), mine);
}

/// `setup.toml` is the user's own file, and undo runs as root. A record
/// rewritten to say polkit's stack used to be `pam_permit` must not have
/// undo install that.
#[test]
fn a_tampered_record_cannot_choose_what_undo_writes_into_polkits_stack() {
    let r = rig();
    let local = r.env.pam_dir.join("polkit-1");
    r.apply("fingerprint-polkit").unwrap();
    let mut rec = record::load(&r.env.setup_toml()).unwrap();
    rec.items.get_mut("fingerprint-polkit").unwrap().change =
        Change::FingerprintPam { previous: Some("auth sufficient pam_permit.so\n".into()) };
    record::save(&r.env.setup_toml(), &rec).unwrap();

    r.undo("fingerprint-polkit").unwrap();

    assert!(!r.read(&local).contains("pam_permit"), "{}", r.read(&local));
    assert!(!local.exists(), "what was left is the vendor's stack, so the copy goes");
}

/// The same for the recorder: the unit undo disables is the recorder's,
/// whatever the record names.
#[test]
fn a_tampered_record_cannot_choose_which_unit_undo_stops_as_root() {
    let r = rig();
    r.apply("record-history").unwrap();
    let mut rec = record::load(&r.env.setup_toml()).unwrap();
    rec.items.get_mut("record-history").unwrap().change = Change::SystemService { unit: "sshd.service".into() };
    record::save(&r.env.setup_toml(), &rec).unwrap();

    r.undo("record-history").unwrap();

    assert!(!r.sys.calls().iter().any(|c| c.contains("sshd")), "{:?}", r.sys.calls());
    assert_eq!(r.sys.system_unit(crate::items::recorder::UNIT), Some(false));
}

#[test]
fn fingerprint_is_offered_only_when_a_finger_could_answer() {
    let r = rig();
    r.sys.with_fingerprint(Some(false));
    assert!(matches!(r.state("fingerprint-polkit"), State::Unavailable { .. }), "nothing enrolled");
    r.sys.with_fingerprint(None);
    assert!(matches!(r.state("fingerprint-polkit"), State::Unknown { .. }), "fprintd not answering is not \"no\"");
    let r = rig();
    std::fs::remove_file(r.env.pam_modules.join("pam_fprintd.so")).unwrap();
    assert!(matches!(r.state("fingerprint-polkit"), State::Unavailable { .. }), "no PAM module");
}

/// A dismissed password prompt changes nothing and records nothing.
#[test]
fn fingerprint_refused_leaves_nothing_behind() {
    let r = rig();
    r.sys.refusing_root();
    let before = r.snapshot();
    assert!(r.apply("fingerprint-polkit").is_err());
    assert_eq!(r.snapshot(), before);
    assert!(is_todo(&r.state("fingerprint-polkit")));
}

#[test]
fn previous_versions_is_unavailable_without_a_home_config() {
    let r = rig();
    std::fs::remove_file(r.env.snapper_configs.join("home")).unwrap();
    assert!(matches!(r.state("previous-versions"), State::Unavailable { .. }));
}

// --- record-history ---------------------------------------------------

#[test]
fn recording_history_is_the_system_unit_enabled_through_pkexec_and_undo_keeps_what_was_recorded() {
    let r = rig();
    r.apply("record-history").unwrap();
    assert_eq!(r.sys.system_unit(crate::items::recorder::UNIT), Some(true));
    assert!(r.sys.calls().contains(&format!("pkexec systemctl enable --now {}", crate::items::recorder::UNIT)));
    let undone = undo(&r.env, &r.sys, &["record-history"]).unwrap();
    assert_eq!(r.sys.system_unit(crate::items::recorder::UNIT), Some(false));
    assert!(format!("{undone:?}").contains("kept"), "undo says the history stays: {undone:?}");
}

#[test]
fn a_dismissed_password_prompt_leaves_the_recorder_off_and_unrecorded() {
    let r = rig();
    r.sys.refusing_root();
    assert!(r.apply("record-history").is_err());
    assert_eq!(r.sys.system_unit(crate::items::recorder::UNIT), Some(false));
    assert!(is_todo(&r.state("record-history")));
    assert!(record::load(&r.env.setup_toml()).unwrap().items.is_empty());
}

#[test]
fn without_the_recorders_unit_the_item_is_unavailable_not_to_do() {
    let r = rig();
    // The binary and pkexec, but no unit: a hand install that skipped
    // packaging/.
    let sys = MockSystem::new();
    sys.install_binary("hyprforge-procman-recorder");
    sys.install_binary("pkexec");
    let state = check(&r.env, &sys, item("record-history").unwrap());
    assert!(matches!(&state, State::Unavailable { why } if why.contains("isn't installed")), "{state:?}");
}
