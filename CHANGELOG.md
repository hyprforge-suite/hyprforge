# Changelog

Every notable change to the Hyprforge suite, newest first. The format is
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the suite is
versioned as one: the libraries, the twelve components and the Arch packages
share each version number (see `docs/design/repo-plan.md`).

Each component's repository keeps a `CHANGELOG.md` of its own from the
first release after this file was started. `tools/changelog.py draft`
drafts the next section from git; `tools/hf release` files it.

## [Unreleased]

### Added

- `hyprforge-audio`: a library for the sound server — outputs, inputs, each
  application's volume and mute, the default device, and hearing changes —
  over the PulseAudio protocol `pipewire-pulse` serves, in pure Rust.

- Settings: wobbly windows (Windows & workspaces), a bell sound and frame
  pacing for hidden windows (Advanced) — options Hyprland 0.57 added.

- Settings: App shortcuts — Files' and Media's keyboard shortcuts on one
  page, changed or reset one line of each app's own config at a time.
  Each app describes its keys (`--list-keys`, `hyprforge_keys::listing`);
  an app that is not installed has no section.
- Settings: Advanced → Show config names, one switch that brings back each
  setting's Hyprland name, where its value comes from, and the files a
  page writes. Off by default.
- Settings: window rules are reordered by dragging.
- `tools/hf hyprland up --for-lock` and `tools/hf hyprland unlock`, for
  testing the lock screen on a fresh nested compositor.

- Procman, redesigned: tabs down a sidebar, the Overview first (lines, a
  core heat grid, GPUs, storage I/O), graphs that scroll smoothly, and
  every tab laid out from its data and usable at half a screen.
- Procman: limits per app — memory and CPU, enforced by the kernel
  through systemd.
- Procman: efficiency mode — apps on other workspaces give way for CPU
  to the ones on screen, and a row says when it is being held back.
- Procman: rules — what to do to a program every time it starts
  (priority, limits). Packaged as its own service.
- Procman: a Crashes tab (what crashed, and what was killed for memory),
  what is using power on battery, where a process's memory is, Flatpak
  apps as one group, and containers as one row each.
- Procman: pick a window to find its app, or end the focused app from a
  keybind (`hyprforge-procman --end-focused`).
- The tray: a pressure icon showing what the machine is waiting on,
  switched on and off from Settings → Tray.
- Files: a middle click closes the tab under it.
- Files: a zip selected in its folder is a file — copy, drag, rename and
  delete it as one.

### Changed

- Settings reads as settings, not config: no Hyprland key or source tag
  under each row, Reset only where a value differs from the default, no
  "live" badge, a Desktop sidebar group, and the generated Lua only with
  config names shown.
- Settings' Keybinds: a row is its keys and what they do ("Focus the
  window to the left", "Move window to workspace 3"); Edit and Delete
  appear on hover, and the on/off switch is in the editor.
- Settings' Window rules: a rule says which windows and what it does
  ("steam — “Friends List”", "Floats · Centred") instead of its regex.
- Settings: plain names for choices (Spiral, Main and stack, Two fingers)
  and labels ("Keep the window's own size while tiled", "Log out");
  rarely changed keyboard options under More.
- Option ranges follow Hyprland 0.57, which refuses values outside them.
  Pointer acceleration is a choice of Default, Adaptive or Flat, and a
  mouse bind takes no other flag. "Stay fullscreen when one closes" and "Switch
  back with the same key" are choices now, as Hyprland 0.57 made them; a
  value stored as on/off for either is reported and needs choosing again.

- The look follows Hyprland's borders as they are drawn, and the
  surfaces take the inactive border's hue. Settings brings the lock
  screen's and greeter's copies up to date when it starts, and the
  greeter follows a hand-edited border.
- Settings, Files and Media share one sidebar and sidebar toggle.
- Procman draws its data in shades of the text colour rather than state
  colours, and its GPU column is one number (the card and engine are in
  Details).
- The tray wakes far less: it follows its services' D-Bus signals
  instead of polling, ignores signals that change nothing it shows, and
  runs on one thread.
- Procman's journal is format 4: run delay counts every thread.

### Fixed

- Settings' Idle page warns when a timeout saves the screen's brightness
  again after an earlier one dimmed it — which left the screen dim on
  waking — and offers to drop the second save.

- Files: closing the window no longer crashes (the drag worker is
  stopped first), and closing the last tab closes the window instead of
  panicking.
- Files: a password prompt keeps the keyboard, retries the job that
  asked, and a second one waits for the first; cancelling it says why
  instead of leaving the pane on Loading.
- Files: a pane that moved on is never stuck on Loading, closing a tab
  behind the front one keeps the front one, a second undo waits for the
  first, and a folder shown under two names refreshes under both.
- Media: holding Delete trashes one picture, and an item's actions act
  on that item.
- Procman: right click on a process row works; renice reaches every
  thread; a user and a system unit of one name keep separate counters.
- Settings: Bluetooth pairing keeps working after an unanswered prompt;
  a Lua import that never finishes is reported; an import that would
  lose a bind option keeps the original line.
- The greeter: its decoration block is gone (it crashed Hyprland 0.57),
  and a lost greetd connection exits rather than hanging.
- Display changes: a revert countdown undoes only its own change.
- The lock screen: a retry after PAM hangs reaches PAM.
- A config file that exists but cannot be read is an error, not a first
  run (appearance, procman's recorder).

### Security

- A hardening pass across the suite: writes and opens are symlink-safe;
  archives, meshes, images and SVG previews stay inside size budgets;
  every config writer escapes what it writes, so a value cannot start a
  new line or a comment; subprocess timeouts kill the whole process
  group.
- Notifications: only a notification's sender may replace or close it,
  one client can no longer wedge the socket or make the daemon keep
  unbounded data, and image hints are bounded.
- The polkit agent answers only polkitd. The lock screen, greeter and
  polkit agent never leave a typed password in a freed buffer.
- The clipboard history is readable only by its owner.
- The Lua import sandbox's limits hold through `pcall`, `xpcall` and
  coroutines.
- Files' admin helper never acts through a link on the way, nor
  replaces a system folder.
- Undoing a setup step cannot be steered by a tampered record.

## [0.1.15] - 2026-10-16

### Added

- Files: redo. Ctrl+Shift+Z and Ctrl+Y do again whatever undo took back,
  for everything undo covers (`hyprforge-files-core`'s redo list).
- Files: encrypted drives open with their passphrase. A click on a locked
  LUKS or BitLocker drive asks for it, unlocks it through UDisks2 and
  opens it; a wrong passphrase asks again, and unmounting or ejecting
  locks it again (`hyprforge-volumes`).
- Files: the split view's divider drags, double click for even halves,
  and the session keeps the ratio — through a shared `split_handle` in
  `hyprforge-ui`.
- Media and Files' Quick Look: animated GIFs play
  (`hyprforge_image::decode_animation`, `hyprforge_viewer::animation`).
- Media: zoomed in, a photo is sharp. Once a zoom settles, the part on
  screen is decoded again at the density it is drawn at
  (`hyprforge_image::decode_region`), inside the same memory budget.
- Media: a switch for the 3D model's autoreload — Live in the model
  toolbar, and Ctrl+Shift+R.
- Settings: pairs of numbers. A `vec2` kind in `hyprforge-core` brings
  in the shadow offset and the whole drawing-tablet section of Input.
- Settings: layer rules on the Window rules page — see, edit, add and
  remove them.
- Settings: the keep-or-revert prompt after a display change lists what
  changed, from displayd's new `PendingChanges`.
- The tray's popup opens submenus in place, under a Back row, rather
  than flattening the whole tree into one list.
- `hyprforge-mime` is its own Arch package: `hyprforge-mimetype` and
  `hyprforge-mimeopen`, part of the `hyprforge` metapackage.

### Changed

- Procman's journal is format 3: it records whether delay accounting was
  on, whether exits were dropped or unheard, and "unknown" rather than 0
  for what a frame could not see. Format 2 days still read.

### Fixed

- The lock screen no longer borrows hyprlock's PAM file, whose missing
  account stack refused every correct password; it falls back to
  `login`.

## [0.1.14] - 2026-10-11

### Added

- `hyprforge-procman`, the twelfth component: a process manager with Task
  Manager as the floor, a polkit-checked root helper, `hyprforge-top`
  (atop's screen and atopsar's reports in a terminal), and a recorder that
  keeps a root-only history of the whole machine, with network per process
  counted by eBPF. Packaged as `hyprforge-procman`, and `--procman` in the
  installer.
- `hyprforge-ui`: `context_menu`, `menu_overlay` and `MenuRow` — Files'
  right-click menu, moved into the shared layer with its placement rule
  and the pointer tracking it opens at, so the process manager's menus
  are the same menu.
- `tools/hf`, replacing `check.sh` and `tools/release.sh`: every test in
  one nextest tier (unit, live, visible, disposable, root, manual), the
  tests that change a compositor run only against a disposable nested
  Hyprland, a session guard that fails a check which changed the running
  one, `hf land` for the push-then-pin order, a two-phase `hf release`
  that publishes the libraries before the components that need them, and
  `hf sandbox`, which runs the procman recorder's new `--self-test` inside
  its unit's own sandbox.
- `hyprforge-testkit` (unpublished): a live test that changes Hyprland
  refuses to run against the session.

- Set up: "Turn the screen off on idle again" rewrites idle commands
  imported in hyprlang `hyprctl dispatch dpms` syntax, which a Lua config
  rejects, so screen-off on idle silently did nothing. Imports translate
  them on the way in, and `idle.conf` is always written in the Lua form.

### Fixed

- The greeter's compositor exits when the greeter does: its config said
  `hyprctl dispatch exit`, which a Lua config rejects on every login.
- The `hyprforge-greet` package ships the sysusers and tmpfiles entries
  the installer always did, and the greeter templates in
  `/usr/share/hyprforge-greet/`.
- Uninstalling Files or the polkit agent offers to undo their GTK portal,
  Previous Versions and fingerprint-prompt Set up items.

### Changed

- publish.yml waits out crates.io's rate limit by itself instead of
  failing for a person to re-run, and publishes on a `libs-vX.Y.Z` tag.
- The daemon parse tests run hyprpaper in a runtime directory of its own,
  so they no longer skip whenever hyprpaper is running.
- Debug builds carry line tables only, and dependencies no debug info.

## [0.1.13] - 2026-10-10

### Added

- `hyprforge-polkit`, the eleventh component: the administrator prompt,
  drawn with the lock screen's card, with your fingerprint offered
  beside the password. Packaged as `hyprforge-polkit`, and `--polkit`
  in the installer.
- `hyprforge-ui`: `stacked_bar`, one bar split into coloured parts, and
  a downward chevron (`Nav::Down`), so a disclosure can show it is open.
- Set up: "Ctrl+Shift+Escape opens the process manager", and "Record
  system history", off by default — enables the process manager's
  recorder through pkexec; undo stops it and keeps what it recorded.
  Both wait for `hyprforge-procman`, which follows this release.

### Fixed

- polkit: the agent started as a systemd user unit found no login
  session — a user unit belongs to none — and restarted every two
  seconds; it now answers for the session your display is in.

## [0.1.12] - 2026-10-10

### Added

- `hyprforge-popup`: `PopupApp::namespace`, so a popup can name its own
  layer surface and a compositor rule can tell it apart from the rest.
- Set up: "Administrator prompts", which makes `hyprforge-polkit` this
  session's polkit agent — masking hyprpolkitagent for your user, which
  holds even when your config starts it, and unmasking it on undo.
- Set up: "Blur behind administrator prompts", a layer rule for the
  polkit prompt's namespace.

## [0.1.11] - 2026-10-10

### Added

- Files: "Retry as administrator" on a copy or move that was refused for
  permission, run by the administrator helper.
- `hyprforge-popup`: an inbox (`inbox`, `Receives`,
  `Popup::run_receiving`), so something outside a popup can tell it
  things while it is open.
- Set up: "Fingerprint for administrator prompts", off by default — adds
  your fingerprint reader to polkit's PAM stack, with the password ten
  seconds later if you don't touch it.
- `hyprforge-authui`: `card_body` and `glass_panel`, the lock screen's card
  as two public pieces, so another password prompt draws with the same
  code.

## [0.1.10] - 2026-10-09

### Added

- A website, at https://hyprforge-suite.github.io/hyprforge/, with a page
  for each component and screenshots of each; the READMEs show the same
  screenshots.
- `hyprforge-fileops`: `Report::denied` and `OpsError::is_permission` say
  which failures were for want of permission, as data rather than as a
  sentence to recognise.

### Changed

- Tray: a menu is as wide as its widest label, measured, from 220 up to
  360px, and only a label wider than that is cut — the battery line no
  longer ends "charging, fu…".
- Files: the path bar shows as much of the path as the field has room
  for, rather than at most three crumbs at any width.

### Fixed

- Popups: no square corner showed behind the rounded corners of the
  clipboard history, the emoji picker and the notification center.

## [0.1.9] - 2026-10-08

### Added

- Files: phones and cameras in the Devices section, through gvfs's MTP and
  gPhoto2 backends (`hyprforge-volumes`).
- Files: Quick Look plays videos and turns 3D models, through the same
  panes Media's viewer draws — a new library, `hyprforge-viewer`.
- Files: Previous Versions, from snapper's snapshots, and a Set up item
  that offers it (`hyprforge-setup`).
- Files: tags, kept on the file the way Dolphin keeps them, and copies
  that keep them (`hyprforge-fileops`).
- Files: "Open as administrator", through a pkexec helper the package
  ships.
- Files: a rubber-band selection, type-to-jump, free space in the status
  bar, and an undo history.
- Files: one window — folders opened from other applications arrive as
  tabs, on Hyprland.
- Tray: `menu = "auto" | "popup" | "dbusmenu"` in `tray.toml`. The
  daemon serves `com.canonical.dbusmenu` wherever its own popup can't run,
  so a bar on another compositor gets a right-click menu; Settings' Tray
  page has the choice.
- Lock screen: restarts itself when it crashes. A supervisor relaunches
  the lock, switches to a safe mode (default theme, no wallpaper, no
  extras, no power menu) from the second crash, and gives up — the
  session staying locked — after four crashes in a minute.
- Set up: "Restart the lock screen if it crashes" turns on Hyprland's
  `misc:allow_session_lock_restore`, with an undo.
- Greeter: input methods. It asks for one while a question is open and
  starts fcitx5 in its own compositor, with every addon that can launch
  a program disabled; IBus is not started, because its Wayland input
  method only runs inside a panel that launches programs.
- `tools/release.sh`, `tools/versions.py`, `tools/changelog.py` and
  `tools/aur.py`: one suite version, these changelogs, and an AUR
  package rendered from `packaging/arch`, with `check.sh` steps that hold
  all three.

### Changed

- Files: drags inside the window stay in it, folders spring open under a
  resting drag, and the drag itself is drawn as a card.
- Files: job notifications say who did what, from where to where, and in
  how long.
- Media: videos and models are drawn through `hyprforge-viewer`, shared
  with Files' Quick Look.
- `./hyprforge --install --media` removes the Hyprforge Photos binary and
  launcher entry a machine installed before the rename still had.
- The README is now a landing page; the reference moved to `docs/`, and
  the design documents to `docs/design/`.

### Fixed

- Greeter: typing left a stack of card outlines behind, one per
  keystroke. Shadows are now drawn as images, which `iced_tiny_skia`
  0.14.1 clips to the repainted area where it does not clip a quad's own
  shadow (fixed upstream after the 0.14 branch).
- notif: the notification center drew the theme's colours swapped.
- Docs: stale counts (the Appearance catalogue's 155 options, the
  packages the PKGBUILD builds, the Settings app's eighteen Hyprforge
  dependencies).

## [0.1.8] and earlier

Versions 0.1.1 through 0.1.8 were released before this file was started
and are recorded only as tags (`git log v0.1.7..v0.1.8`, and so on).
