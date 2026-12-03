# Backlog

What is left to do, in one place. The `backlog` skill keeps it: an item
is added when work is deferred or an idea is parked, moved to **Done**
when it lands, and checked against the code before it is reported as
still open — an item is a claim about the repository, and claims go
stale.

Each item is one bullet: a type tag, a bold title, why it matters or
what it waits on, and the date it was added. Within a section, items are
ranked: the first is the one most worth doing next.

```
- [bug] **A title that names the thing.** Why, and where to start.
  *Added 2026-11-07.*
```

The tags are `bug` (something is wrong), `feature` (something new),
`check` (built, never tried for real — usually needs the user's screen
or hardware), `decision` (the user's call) and `chore` (tooling, docs,
housekeeping). Ideas and Done carry none. `grep '\[bug\]'
docs/backlog.md` is every known bug.

`tools/hf lint` holds the file to this shape, and to two clocks: an item
in **Working on** carries `*Started YYYY-MM-DD.*` and goes stale after
14 days, and one in **Done recently** carries `*Done YYYY-MM-DD.*` and
is pruned after 14 days.

## Working on

Started and not finished — so a second agent, or the next session, sees
what is already in hand before it starts the same thing. Say what is
left, and move an item back to its section if it stops.

- [feature] **The Settings overhaul.** The user, 2026-12-01: "I want a
  full overhaul of the settings ... think of EVERYTHING that a modern os
  would need to manage. After we have that I think we need to figure out
  a proper grouping and then start working on a design one section at a
  time". In that order, and no page work ahead of it. Step 1 is done and
  approved: 440 things in `.forge/settings/inventory.json`, kept whole,
  with the user's additions (live wallpaper; a workspace overview built
  by us; sleep and hibernate done better; build our own wherever that is
  sensible rather than shoehorn something in). Step 2 is settled
  (2026-12-01): grouping A, "what it is" — seven sidebar groups
  (Connections, Devices, Power, Desktop, Apps, People and privacy,
  System) and thirty pages, in `.forge/settings/grouping.json`, its
  seven questions answered as suggested (startup apps in Settings; the
  charge limit a row on Battery; Night light a section of Displays; Bar
  and tray ships with Tray only; Advanced always in the sidebar). Step 3
  is design, one section at a time. The first is approved (2026-12-01):
  the shell and its sixteen rules, and Power's two pages, "Battery and
  power" and "Sleep and hibernate", thirty rows, in
  `.forge/settings/design-power.json`, every choice in it as recommended
  but one (the sleep record belongs to the power service or procman's
  recorder, not the tray). The user on approving: "we need to make sure
  it does not look overly AI and nothing is overly explained". The
  first visual mock, plain dense rows, was turned down: "it doesn't
  exude ease of use. It still seems more like a Linux control center
  rather than regular user settings", with the idea to "start from the
  top down and maybe provide an overview page with the most common
  settings linked there". Of three directions drawn next, the user chose
  C, the familiar two-pane done generously: "c is a much better more
  inviting look", and "it would also help if we had consistent sizing
  for all input boxes and drop downs". So: a Home overview; a sidebar of
  Home and the seven groups, not thirty pages; a group page listing its
  pages with their state; large rows, about eight controls a page, the
  rest one step deeper; one size for every input and dropdown
  (`.forge/settings/mock-directions.html`). Its rules and the first section drawn in it are approved
  (2026-12-01, `.forge/settings/design-c.json` and `mock-c.html`): four
  levels (Home, a group page, a page, a sub-page), every dropdown, field
  and button 36 tall and 240 wide on one right edge, rows 64, row text
  15, titles 28. One change asked for: Home "more like windows overview
  page that just links you to those locations" — links with their
  state, no controls. Built since, on local branches `forge/settings-c`
  (monorepo and Settings), nothing pushed: `hyprforge-ui` has a
  Comfortable density beside the Compact one every other app keeps, with
  the rows, link rows, headings, breadcrumb and sidebar the design needs;
  Settings opens on Home, its sidebar is Home and the seven groups, every
  old page lives in exactly one place (twenty-four pages), search results
  replace the page, Home and group pages say what each place is, and a
  page with changes waiting has a dot. Sleep and hibernate and Battery
  and power are the first two pages drawn fresh
  (`.forge/specs/settings-c.md`: every pass but L7, Apply drawn in the
  text colour, which the user has since agreed to and is not built).
  That includes the narrow window, battery health and the 24-hour chart
  (`hyprforge-power` gained `health` and `history`, additively), and the
  tray's keep-awake icon opening Sleep and hibernate (tray
  `forge/sleep-wins`). Built after them: Connections (Network with its
  Wi-Fi password dialog, VPN, Bluetooth with its pairing dialog, Sharing;
  "Connect automatically" waits for the user's own Wi-Fi, and a device's
  battery for a fixture of one that reports it), the dialog every "more
  than a switch or a dropdown" edit opens (`hyprforge-ui` `FormDialog`),
  the ground for "nothing is instant" (`src/staged.rs`: a change waits,
  Apply writes it, one Undo for ten seconds; closing with changes
  waiting asks), and the first Devices page on it, Keyboard and mouse
  with More keyboard and mouse settings (twenty-nine pages now). Advanced
  shares that page's machinery and waits for Apply too. All seven
  sections are designed and approved by the user (2026-12-02), each with
  a build spec in `.forge/specs/settings-<section>.md`. Left: the rest of
  Devices (other layouts and the Caps Lock and Compose keys, touchpad
  gestures, Displays and saved layouts, night light), then Desktop, Apps,
  People and privacy and System, pass by pass; Import for input settings
  is a row at the foot of the More page until Devices' pass D5; the user's
  later answers not yet drawn on the pages built first (sub-page links at
  the top, "80%, plugged in", "App permissions", Keep awake's tray switch
  on Sleep and hibernate, a window picked from the open ones); the lid,
  power-button and timer rows wait for the power service. It must not be
  released before the user has run it: renders in `.forge/renders/` and
  on the decisions page.
  Feeding it: `.forge/specs/settings-staged.md` (nothing applies
  instantly; what waits for Apply settled, all eight as suggested) and `.forge/specs/sleep-hibernate.md` (what
  sleep does today and what better takes). *Added 2026-12-01.*
  *Started 2026-12-01.*

## Needs you

Things only the user can do — an account, a password, a decision, or
someone watching the screen. Ranked by what each one unblocks.

- [check] **Run the rebuilt Settings for real.** Design C is the app on
  `forge/settings-c`; the user has approved the pictures and every
  section's design on the decisions page, but has not yet run it. Run it
  with an isolated config (`install-locally` skill) before it is landed.
  Only a real run or a `tools/hf test disposable` can settle: that Apply
  and Undo on Keyboard and mouse reload Hyprland; that the touchpad rows
  are right on the laptop and with it shut at the desk; that search
  lands on and outlines a row; whether ten seconds of Undo is right;
  "Connect automatically" on the user's own Wi-Fi; a real phone paired.
  *Added 2026-12-02.*
- [feature] **Settings for everyday users: the pages not yet walked
  together.** The user, 2026-11-08: "less linux hacker vibe and more
  everyday end user vibe". Keybinds, Window rules, config names behind
  Advanced → Show config names, plain catalog labels and the sidebar are
  done (Settings `next`). Left, and each needs the user looking at the
  page: Displays, Power, Network, Bluetooth, Default apps, Animations,
  Idle, Session, Advanced's own options, Appearance, Tray, Set up; and
  the bright accent toggles and warning paragraphs. Stopped 2026-11-13,
  moved here from Working on 2026-12-01. *Added 2026-11-08.*
- [check] **Switch the pressure icon on once.** Settings → Tray → Pressure
  (tray 623b3b0, Settings on `next`). It should show calm, and change
  only when something waits — the trigger wake has been tested by hand,
  not by a real slowdown. *Added 2026-10-18.*
- [check] **Try procman's window picking once.** Processes → Pick a window,
  then click another window: its app should be selected and procman come
  back to the front (the refocus is a `hyprctl dispatch`, untested
  against a real click). And a bind running `hyprforge-procman
  --end-focused`: it should open asking about the focused app.
  *Added 2026-10-18.*
- [check] **Look at procman's Recorded tab once.** Redesigned 2026-10-18 (procman
  7486ee0) but never rendered: its journal is root's. `sudo cp
  /var/log/hyprforge/procman/$(date +%F)* ~/`, then `JOURNAL=~/<file>
  SHOTS=… cargo test -p hyprforge-procman --bin hyprforge-procman
  render_recorded -- --ignored`. *Added 2026-10-18.*
- [check] **Try procman's limits, efficiency mode and rules once.** Both were built
  against a mock systemd and checked on throwaway processes; neither has
  touched one of the user's apps. Limits: Details → Limits… on a test
  app (a second Ghostty), 1 GB, then `systemctl --user show` on the
  scope it names. Efficiency: `hyprforge-procman-efficiency --dry-run`
  first, then the Processes tab's toggle, a busy app sent to another
  workspace, and the toggle off again — every weight should be given
  back (`systemctl --user show -p CPUWeight`). Rules: one for `cargo`
  (priority 10, 8 GB), `hyprforge-procman-rules --dry-run`, the tab's
  switch, then a build — `ps -o ni` and its scope should show both.
  *Added 2026-10-17.*
- [check] **Close Files a few dozen times in the nested Hyprland.** Two fixes
  for its 33 segfaults: the drag worker's connection is never torn down
  (8233aaa), and since 2026-10-18 the worker is stopped before the
  window closes (Files 0c218cd) — the one crash after the first fix was
  the worker still dispatching on the display winit had just freed.
  Proof is closing it both ways (last tab, titlebar ×) repeatedly with a
  drag done first, then `coredumpctl list hyprforge-files` showing
  nothing new, and the window still closing at once. *Added 2026-10-17.*
- [check] **Apply the idle repair, then leave it idle with Keep awake
  on.** Two Set up steps are written (local `forge/sleep-wins` and
  `forge/keep-awake-split` branches, pushed nowhere): "Let videos, games
  and other apps keep the screen on", which turns off the four "even
  while something is blocking idle" switches in the user's `idle.toml`,
  and "Stop dimming a keyboard light this machine doesn't have". Both
  undo. Keep awake changed with them, on the recommended answer and
  still the user's to confirm: plain Keep awake only stops the computer
  sleeping, and "Keep the screen on too" appears beside it while it is
  on. After installing: toggle Keep awake off and on once (a holder left
  running by the old tray still holds the screen), apply the repair,
  leave it six minutes — the screen dims and locks and the machine does
  not sleep; tick "Keep the screen on too" and nothing dims. Watch for a
  password prompt behind the lock at thirty minutes, when the sleep step
  is refused. *Added 2026-12-01.*
- [chore] **The keep-awake list tells the truth now; merge it.** Only a
  program really holding the machine awake is listed: a logind inhibitor
  in `block` mode on `idle` or `sleep` (`InhibitorInfo::keeps_awake`).
  The six on this machine only delay sleep and are no longer named. The
  library, the tray's menu and tooltip, and Settings' Power page, written
  and reviewed 2026-12-01 on local `forge/sleep-wins` branches (here, in
  `crates/hyprforge-tray` and in `crates/hyprforge-settings`), pushed
  nowhere. Both components need `--next`. It is pass 1 of eleven in
  `.forge/specs/sleep-wins.md`; the rest are under Engineering.
  *Added 2026-12-01.*
- [check] **The login screen's power menu is written; try it, then
  merge.** A ⏻ on the greeter opens Reboot and Shut down, only what
  logind allows without a prompt (`hyprforge_power::MachineBackend`,
  authui's `PowerControl`). Written and reviewed 2026-12-01 on local
  `forge/greeter-power` branches, here and inside `crates/hyprforge-greet`,
  pushed nowhere. It acts only when logind says its own session is a
  greeter's, and otherwise prints what it would do — so the nested rig
  (`tools/hf hyprland up`, the checklist in
  `.forge/specs/greeter-power.md` §6) is safe and proves everything but
  the act itself. Not yet known: that greetd's session really is class
  `greeter`; if it is not, the real login screen shows the menu and does
  nothing. The greeter's commit needs a `next` branch (it uses a library
  change). *Added 2026-10-11.*
- [chore] **Wi-Fi Disconnect and the connection's details are written;
  look, then merge.** The connected network's card has a Disconnect, and
  under its name the IP address, IPv6 address, Router and DNS, read-only
  (`NetworkBackend::wifi_details`, a read of NetworkManager's Ip4Config
  and Ip6Config). Written and reviewed 2026-12-01 on local
  `forge/network-details` branches, here and inside
  `crates/hyprforge-settings` (two commits there, from `next`), pushed
  nowhere. Never drawn on a real screen: where the button sits and the
  facts inside the card are the user's to judge. Then fast-forward and
  `tools/hf land settings --next`. *Added 2026-12-01.*
- [chore] **Procman's app lookup is written; merge it into `next`.**
  Procman now names and gives icons to apps through
  `MimeDb::app_for_window`, so an X11 app (Bambu Studio) gets its
  launcher name instead of its class. Written and reviewed 2026-12-01,
  committed on the local branch `forge/procman-app-lookup` inside
  `crates/hyprforge-procman` and pushed nowhere. Left: read it,
  fast-forward `next` to it, `tools/hf land procman --next`. The same
  branch carries the io_uring note, moved from Ideas into DESIGN.md; and
  notif's local `forge/prune-ideas` says "tested on Hyprland" in its
  README, for `tools/hf land notif`. *Added 2026-11-13.*
- [feature] **Procman: bandwidth per connection, with root.** Details lists each
  process's connections; their bytes need the eBPF counter to key on
  the socket as well as the process, and loading it needs root — the
  root tier, in the user's terminal. *Added 2026-10-17.*
- [bug] **Procman: a right click opens no menu, so start the nested
  Hyprland.** The user reports nothing at all on a right click, on any
  row. The menus are wired (`src/menus.rs`) and a real right press sent
  through the drawn view by `iced_test` opens one (procman cf584b5), so
  the cause is outside what headless iced reaches. Next: `tools/hf
  hyprland up` in the user's terminal, then the installed procman in it
  and a right click from a virtual pointer (`zwlr_virtual_pointer_v1`,
  buttons 0x110/0x111; the nested-pointer-drag-rig memory), after
  checking the rig gets a menu out of Files. *Added 2026-10-17.*
- [check] **An encrypted stick, once, for real.** Unlocking was built against
  UDisks2's interface and a mock, never a real LUKS device. A stick (or
  a LUKS image attached with `udisksctl loop-setup`) clicked in Files:
  the prompt, a wrong passphrase, the right one, then Eject — after
  which `lsblk` should show no `crypt` mapping left. *Added 2026-10-12.*
- [check] **A first look at procman, together, and its screenshots.** The
  window has only ever been drawn offscreen (`render_every_tab`); open
  it with the user watching and go through every tab. Its site page
  (`site/pages/procman.html`) shows three placeholders, one as the hero
  — `procman`, `procman-recorded`, `procman-top` — and the README has no
  procman image. The same session can take them (`live-screenshots`
  skill). *Added 2026-10-10.*
- [check] **Previous Versions against real snapshots.** Files' sheet has only
  been tested against snapper's documented `info.xml`, never this
  machine's. Apply Set up → "Previous versions" (pkexec, the user's
  password), then look together (`crates/hyprforge-files/DESIGN.md`
  around line 1122). *Added 2026-10-11.*
- [chore] **The AUR.** No account yet: on 2026-10-16 the AUR was not accepting
  signups, so this waits on them. When there is one, push the latest
  tag's render only (`packaging/aur/hyprforge/`, the commands
  `hf release` prints at B4); skipped versions need no replay.
  `devtools` is installed now, so the next release's clean-chroot build
  runs instead of skipping. *Added 2026-10-11.*
- [chore] **Files' last two screenshots.** `files-devices` and `files-dialog` are
  still placeholders in `site/pages/files.html`; the live screenshot rig
  needs the user present. *Added 2026-10-10.*
- [check] **Files' Open as administrator, live.** The pkexec helper has passed
  its tests but never a real round trip with the user's password.
  *Added 2026-10-06.*
- [check] **Phones and cameras with a real device.** Files' gvfs code was built
  from real published `gio` output and has never seen a phone plugged
  in — or the user does not remember one, though `docs/design/vision.md`
  says 2026-10-08: "we can try again". *Added 2026-10-07.*
- [decision] **`pam-fprint-grosshack`, or not.** The only way to offer a finger and
  a password at the same moment. A third-party AUR package, so
  installing it is the user's call. *Added 2026-10-10.*
- [check] **Does cancelling a fingerprint cost a faillock slot?** Read from the
  source, probably yes, about ten seconds later. Measure only with the
  user's OK, and never with a wrong password. Optional.
  *Added 2026-10-10.*

## Engineering

Open work Claude can do unattended. Nothing here blocks a release.

- [feature] **Settings: nothing applies instantly.** The user,
  2026-12-01, approving "Saved · Undo": "for the rebuild of settings I
  want nothing to be instant". Every page holds its changes behind the
  Discard / Apply bar (`pending_bar`, which some pages already use), and
  Undo follows an Apply. Needs a design first: which pages write at once
  today, and what a radio switch or "connect" is under this rule. Part of
  the everyday-user rebuild under Needs you, the user's top priority.
  *Added 2026-11-13.*
- [feature] **Sleep and power, done properly.** The user, 2026-12-01:
  "something I want to make sure we do better is sleeping and
  hybernating". What happens today is in `.forge/specs/sleep-hibernate.md`
  (read from this machine's journal): a flat battery loses the session
  every time; "these apps are keeping the session awake" lists inhibitors
  that only delay sleep; the generated idle rules ignore a game's or a
  video's request to stay awake, and a controller does not count as
  activity ("I have to wiggle the mouse so often"); the power button
  shuts down on a tap ("I would die for a popup that asked what I should
  do ... Then a long hold would shutdown"); nothing handles the lid; the
  keyboard-backlight rule targets an Apple device. hypridle stays, behind
  a simpler interface. The work, smallest first, is being specified in
  `.forge/specs/sleep-wins.md` (pass 1, the honest keep-awake list, is
  written). One correction to the first reading: the four rules that
  ignore a request to stay awake are in the user's own `idle.toml`, set
  by Settings' "Even while something is blocking idle" switch, not
  added by the generator; pass 2 is a repair with undo. Hibernation is
  last and riskiest: this machine has 60 GB of memory and 4 GB of swap,
  and the user's answer for now is "not now". Answered 2026-12-01: the
  machine is kept awake overnight on purpose; critical battery shuts
  down at 4%; the system's own low and critical levels; a controller
  counts as activity for five minutes; the lid sleeps on battery and
  locks when plugged in; the power menu is Lock, Sleep, Log out,
  Restart, Shut down; a hold forces off; the four idle switches are
  turned off by a repair; and the low-battery warning and controller
  watcher live in a new power service, not the tray — which changes
  where passes 3 and 5 of the spec put them. At the lock and login screens a tap of the power button
  opens nothing and highlights the power mark. *Added 2026-12-01.*
- [feature] **Performance while a game runs, and back afterwards.** The
  user, 2026-12-01: "In that new power daemon can we have it auto swithc
  to performance when a game is starting or running and revert after?"
  power-profiles-daemon has exactly this: `HoldProfile` takes
  "performance" with a reason and gives it back on `ReleaseProfile` or
  when the holder goes away, so a crash of ours cannot leave the machine
  in the wrong profile; checked on this machine, which offers all three
  profiles. `hyprforge-power` speaks to that service already but not to
  those two calls. The open part is knowing a game: Steam's and Lutris's
  launches, Wine and Proton, a window that says its content is a game,
  a controller in use — and answering GameMode's own D-Bus name, so a
  game that asks for it gets ours. The service is specified in `.forge/specs/powerd.md`
  (`hyprforge-powerd`: battery warnings, the controller watcher, this,
  the sleep record, the keyboard flash); its first two steps are built
  on the local `forge/powerd` branch — the hold calls in
  `hyprforge-power`, and `power.toml` and the state directory. It goes in the new power service with
  the low-battery warning. The user's calls: on battery too; a game is
  anything Steam, Lutris, Heroic or Bottles launched, anything under
  Wine or Proton, anything asking for GameMode, and apps the user lists
  (a controller alone does not count); GameMode is left alone and only
  listened to; a pop-up says so both ways. *Added 2026-12-01.*
- [feature] **State pop-ups: volume, brightness and every other change.**
  The user, 2026-12-01: "those volume and birghtness popups would be
  amzing! any other state change popups would be soo nice too". One
  resident component with one look for every change (60 events listed in
  `.forge/additions.json`, the user's, who
  changed one: Wi-Fi connecting or disconnecting gets a pop-up), fed by
  the media keys
  and by watchers. Needs Sound's library and a shared brightness one.
  *Added 2026-12-01.*
- [feature] **Flash the keyboard when the battery is low.** The user,
  2026-12-01: "since I have an addressible keyboard it would be cool to
  be able to setup some kind of rule for flashing they keyboard when I
  start getting to low", and "qmk over usb would be a good idea my work
  keyboard is qmk too". One low-battery rule with several ways of telling
  the person; the keyboard one is offered only where a keyboard the suite
  can light is found. By protocol, not by model: QMK/VIA over raw HID
  first, the kernel's backlight, OpenRGB when it is already running. The
  previous lighting is always put back. In `.forge/specs/sleep-wins.md`.
  Three red blinks for critical, two white for low; the macropad joins
  in. *Added 2026-12-01.*
- [feature] **The desktop's missing shell, approved 2026-12-01.** From
  the review of what the suite lacks (`.forge/additions.json`, 53 of 56
  approved, none denied): a shared brightness library; every launch in
  its own systemd scope; an app launcher (apps, settings, files, windows,
  emoji, clipboard, sums); a quick-settings panel; an Alt+Tab switcher;
  a screen-share picker in place of the Qt one; the keyring unlocked at
  login with our own prompt; a privacy mark when the camera or microphone
  is live; a display-mode pop-up; a shortcut cheat sheet; session
  restore; an on-screen keyboard; a magnifier; a wallpaper daemon (for
  live wallpaper); a "not responding" dialog; portal backends so other
  toolkits follow the suite's look; and, in time, an idle daemon of our
  own (hypridle stays for now). Order and specs to come; the pop-ups and
  the power menu have entries of their own. *Added 2026-12-01.*
- [feature] **Small apps, approved 2026-12-01.** Calculator (its library
  first, so the launcher can answer sums), a plain text editor, Clock,
  Calendar, Passwords and keys, a colour picker, Camera, a voice
  recorder, Weather, a font and character viewer (in Files), PDFs and
  audio files in Media, importing from a camera or phone, software and
  updates, vaults, printing and scanning — the user: "honestly replacing
  the cups web interface should be on our list too that thing is nutty"
  — a phone link, casting, text expansion, and a welcome screen, which
  "could happen after major updates". Screen recording, drawing on the
  screen and copying text off it belong to the screenshot tool ("prob
  built into the screenshot tool"). *Added 2026-12-01.*
- [feature] **Small joins between the apps, approved 2026-12-01.**
  A notification opens its app; a crash is reported into procman's
  Crashes tab; the clipboard pastes into Files as a file; one share
  sheet; Files hands a drive to the disk manager; captive-portal sign-in
  for hotel Wi-Fi; a drive plugged in says so; sounds for events.
  *Added 2026-12-01.*
- [feature] **Screen readers: Orca cannot read any suite window.** iced
  has no AT-SPI or AccessKit bridge yet, so nothing here can be read
  aloud: the largest accessibility gap. The user, 2026-12-01: "orca
  integration is a really good idea!". Starts with finding out what an
  iced application can expose today. *Added 2026-12-01.*
- [feature] **Let the NVIDIA card sleep, then the GPU broker.** Approved
  2026-12-01. `/sys/bus/pci/devices/0000:01:00.0/power/control` is `on`,
  which keeps the card awake on battery though the driver can sleep it.
  First: a Set up step writing a udev rule for `auto`, applied and undone
  through pkexec — applying it is the user's, with their password.
  Specified in `.forge/specs/gpu-sleep.md`, which found the cause here:
  the hand-written `/etc/modprobe.d/nvidia-pm.conf` sets the driver's
  option to 0x02, and the driver only sleeps the card itself at its
  default; deleting that file is the other fix, and the one the user
  chose for this machine (2026-12-01). The step is still built, for
  machines without that file. Then
  procman showing what holds the card awake, and `hyprforge-gpud`
  (`docs/design/vision.md`): launch routing by policy; moving a running
  app between GPUs is impossible on any OS. *Added 2026-10-17.*
- [feature] **Sound: a Settings page and a tray icon.** Approved
  2026-12-01. The suite has no volume, output or per-app mixer anywhere.
  The `hyprforge-audio` library is built (2026-12-01): the PulseAudio
  protocol pipewire-pulse serves, in pure Rust, rather than a native PipeWire binding or
  `wpctl`/`pw-dump` — the reasoning is in its crate doc. Left: the
  Settings page (after the redesign), the tray item, the per-app mixer,
  and `hyprforge-audio` in the root `[patch.crates-io]` in the commit of
  the first component that names it. A fixture of a real playing stream
  is still wanted: `pactl -f json list sink-inputs` while something
  plays.
  *Added 2026-10-11.*
- [feature] **Date & time and Your account pages in Settings.** Approved
  2026-12-01. Time zone and automatic time over timedated; name and
  picture over AccountsService, written where the lock already looks
  (`crates/hyprforge-lock/src/surface.rs`); a password change through
  polkit's own prompt. Nothing typed is ever logged. *Added 2026-12-01.*
- [feature] **Media: crop, straighten and exposure, saved as a copy.**
  Approved 2026-12-01, which settles `docs/design/media-plan.md` phase 3:
  an edit is always a new file, never the original. The disabled ✎
  (`crates/hyprforge-media/src/view.rs:116`) becomes the way in. Lossless
  rotation first, then crop and straighten, then exposure.
  *Added 2026-10-11.*
- [feature] **Settings' rows that wait on a backend.** Approved
  2026-12-01: VRR on Displays, a battery charge limit where the firmware
  has one (a root Set up step), Power's 24-hour chart from UPower's
  history. The live tiling preview, 10-bit and the palette's inline
  toggle stay listed in `crates/hyprforge-settings/DESIGN.md`.
  *Added 2026-10-11.*
- [feature] **Procman: container names through the helper, then Podman.**
  Approved 2026-12-01, and it answers the docker-group question with
  "never": the polkit-checked root helper reads the names instead
  (`crates/hyprforge-procman/src/helper.rs`, `containers.rs`). Podman
  once one is installed to read its cgroups from. *Added 2026-10-18.*
- [feature] **Network: hotspot, VPN, then enterprise Wi-Fi.** Approved
  2026-12-01. Hotspot on and off; NetworkManager's existing VPN and
  WireGuard connections listed and toggled; a `.conf`/`.ovpn` import;
  802.1X with a name and password last
  (`crates/hyprforge-network/src/types.rs` says "use nmcli" today). The
  live check of each needs the user's real VPN or network.
  *Added 2026-10-11.*
- [feature] **A disk manager, `hyprforge-disks`.** Approved 2026-12-01;
  the user, 2026-11-13: "another item I would like to get on the list is
  like a disk manager", and 2026-12-01: "I would like to have a win dir
  stat kind of view on that too" — what is using the space, as a treemap
  of folders and files. Read-only first: every drive and its partitions
  to scale, with SMART health, and the space view. Then format, partition, resize, encrypt
  and images. It reuses `hyprforge-volumes`' UDisks2 client, not its
  inventory, which hides system disks. The first phase is specified in
  `.forge/specs/disks.md`: a shared size scanner, a treemap in
  `hyprforge-ui`, a read model for drives and health, the window.
  The user's calls, 2026-12-01: the whole tree drawn at once ("I feel
  like windirstat is not as clean as we can make it"), real hues by
  file kind from the start (so `hyprforge-look` gains a palette), a
  tile's size is space taken on disk, Files' Properties moves onto the
  same scanner, `./hyprforge --disks`, and its repository created now.
  *Added 2026-11-13.*
- [feature] **A bar to replace waybar.** Approved 2026-12-01. Workspaces,
  clock and title on the layer shell; a StatusNotifier watcher and host
  for the tray's icons (the suite has only the item side today); volume,
  network and battery from the libraries. After Sound.
  *Added 2026-10-11.*
- [bug] **Every other whole-file TOML writer drops comments and keys it
  does not know.** `storage::save` in `hyprforge-ecosystem` now edits the
  file in place; these still re-serialise it: `hyprforge-core`'s
  `hlconfig::storage`, `shortcuts`, `windowrules`, `appearance`, `session`
  and `displayd`'s storage, the tray's, Media's and Files' `prefs`, and
  setup's `record.rs` (machine state, so the least urgent). Once the merge
  has proved itself it could move to one crate they all reach; picking it
  is its own decision. *Added 2026-12-02.*
- [bug] **Why receiving one D-Bus signal costs the tray ~45 wakeups.** After
  the 2026-10-17 work the tray idles at ~1,590 wakeups a minute, from
  ~3,400. Measured again 2026-10-18 (one thread, nothing else in the
  process): 324 voluntary switches one minute and 1,433 the next, so it
  follows what the system bus delivers (Wi-Fi strength, UPower) rather
  than a steady cost. Which part wakes — zbus's reader, tokio's driver or
  the match-rule streams — needs a tracer, and that needs you:
  `ptrace_scope` is 1 here, so an agent cannot attach to the running
  tray, and starting a second one to trace breaks the one-instance rule.
  `sudo strace -c -f -p $(pidof hyprforge-trayd)` for a minute, or
  `perf` installed. *Added 2026-10-17.*
- [check] **Media's model view, live.** Drag to rotate and pan has never been
  exercised with a real pointer, and view3d's `--screenshot` was not
  carried over. *Added 2026-09-26.*

## Ideas

Parked on purpose — written down so they are not lost, not scheduled.

- **A screenshot tool, like Flameshot.** A new component: drag out a
  region (or pick a window or an output) over a frozen frame, then mark
  it up in place — arrows, boxes, text, highlight, blur and numbered
  steps — and copy, save or pin it. The suite has nothing here; today
  it's grim and slurp, which have no editing step. Built on the layer
  shell and `wlr-screencopy`, and themed like everything else. Large. Parked
  2026-11-13: "I am not ready for the screen shot tool I would prefer to
  polish what we have". *Added 2026-10-12.*
- **The greeter: more than one user, and a session choice.** Later, the
  user's call 2026-12-01. It logs in the one account named in
  `hyprland-greeter.lua` and runs one `--command`. A picker needs the
  user list, avatars, and how per-user themes meet the export directory.
  *Added 2026-10-11.*
- **The lock screen: input methods.** Later, the user's call 2026-12-01.
  The greeter has an IME and the lock has none, so a password that needs
  one can log in but not unlock (`docs/lock-and-greeter.md`). It would
  mean trusting the session's input method with the password.
  *Added 2026-10-11.*
- **Backups, system rollback from the boot menu, and the big bundled
  apps** (mail, contacts, maps, a music library, office). Later, the
  user's call 2026-12-01. Files already has Previous Versions.
  *Added 2026-12-01.*
- **Drops from other apps into Files.** Hyprland 0.56 sends a drag only
  to the first data device a client made, which is iced's clipboard's.
  A fork of that was declined; this waits on Hyprland or iced upstream.
  *Added 2026-10-03.*
- **An animation curve editor.** Settings can only pick curves the
  config already defines. Large. *Added 2026-10-11.*

## Done recently

Landed items, each with what closed it, kept for two weeks and then
pruned — git history has the rest.

- **Saving `idle.toml` (and wallpaper, night light, screen sharing and the
  Settings app's own file) edits the file instead of rewriting it.**
  Comments, key order and any key a newer build wrote survive, and a file
  whose known key has the wrong type is refused rather than written over.
  `storage::save` in `hyprforge-ecosystem` carries it, so every writer got
  it at once; it takes a `DeserializeOwned` bound.
  *Added 2026-12-01.* *Done 2026-12-02.*
