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

- [feature] **Settings for everyday users, not Linux hackers.** The user,
  2026-11-08: "less linux hacker vibe and more everyday end user vibe".
  Done 2026-11-09 (Settings `next`): config names, provenance chips and
  every Writes block behind one Advanced → Show config names switch
  (`src/prefs.rs`); Reset only on a written value that is not the
  default; no "live" badge, a Desktop sidebar group, "Search settings";
  Keybinds and Window rules rows are what they do (bind labels with
  their argument, rules in words via `rule_summary`) with Edit/Delete on
  hover, the on/off switch in the editor, and rules reordered by drag;
  plain catalog labels and choice names; rare Keyboard options under
  More. Left: the pages not yet walked with the user (Displays, Power,
  Network, Bluetooth, Default apps, Animations, Idle, Session, Advanced's
  own options, Appearance, Tray, Set up); bright accent toggles and
  warning paragraphs. Window rules finished 2026-11-13 (Settings
  a4ad1fa on `next`, `MimeDb::app_for_window` b210c16): apps by their
  installed names, every effect in words. *Added 2026-11-08.*
  *Started 2026-11-09.*

## Needs you

Things only the user can do — an account, a password, a decision, or
someone watching the screen. Ranked by what each one unblocks.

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
- [decision] **Settings: a bar along the bottom for actions.** The user,
  2026-11-13: "a bar along the bottom for like apply and other action
  buttons". Proposed: no page-wide Apply (Settings saves each change as
  it is made), but a bar that pins page actions that scroll away (Window
  rules' Add rule and Import), holds the confirmations that already
  exist (Displays' Keep changes / Revert, Set up's Apply N), and shows
  "Saved · Undo" after a change; hidden on a page with nothing for it.
  Waiting on a mockup of Window rules and Displays with it.
  *Added 2026-11-13.*
- [decision] **Settings: a sidebar that collapses.** The user, 2026-11-13:
  "it would be nice if we could collapse the sidebar". Files, Media and
  procman hide theirs with `hyprforge_ui::widgets::sidebar_toggle`;
  Settings has none (`SIDEBAR_WIDTH`, `src/main.rs`). Proposed: collapse
  to a strip of the pages' icons, a name on hover and a dot for a badge,
  as a mode of `nav_sidebar` so procman's tabs get it too; remembered,
  and automatic on a narrow window. The alternative is hiding it outright
  like Files. *Added 2026-11-13.*
- [decision] **The NVIDIA card is held awake by its power setting.**
  `/sys/bus/pci/devices/0000:01:00.0/power/control` is `on`, which
  disables runtime power management outright, though the driver runs
  fine-grained D3 (`DynamicPowerManagement: 2`) and could sleep the card
  when idle. On battery that is a few watts all the time. Setting it to
  `auto` (usually a udev rule) is a system change and the user's call.
  *Added 2026-10-17.*
- [decision] **Procman: container names, and Podman.** Containers are listed
  (procman, 2026-10-18), but Docker only names them for the `docker`
  group, which this user is not in — and that group is root by another
  name, so joining it is a real decision, not a setting. Without it a
  container goes by its first process. Podman is not handled until one
  is installed to read its cgroups from. *Added 2026-10-18.*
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
- [decision] **Sound: which audio work comes first.** The suite has no volume,
  output or per-app mixer anywhere: Settings' Sound page is deferred
  (`crates/hyprforge-settings/DESIGN.md`, "needs a backend") and the
  vision's PipeWire module is not started. The biggest visible gap;
  scope (a Settings page, a tray item, both) is the user's call.
  *Added 2026-10-11.*
- [check] **Previous Versions against real snapshots.** Files' sheet has only
  been tested against snapper's documented `info.xml`, never this
  machine's. Apply Set up → "Previous versions" (pkexec, the user's
  password), then look together (`crates/hyprforge-files/DESIGN.md`
  around line 1122). *Added 2026-10-11.*
- [decision] **The greeter: more than one user, and a session choice.** It logs in
  one account named in `hyprland-greeter.lua` (`CHANGE_ME`) and always
  starts Hyprland (`crates/hyprforge-greet/src/main.rs:30`). A user
  picker needs a design decision: how it meets the export directory and
  avatars. *Added 2026-10-11.*
- [decision] **The greeter: a power menu, or deliberately none.** There is no way
  to shut down or reboot from the login screen
  (`crates/hyprforge-greet/src/main.rs:85`). authui already has the
  lock's logind-checked menu; offering power actions before login is a
  security trade-off for the user to accept. *Added 2026-10-11.*
- [decision] **The lock screen: input methods.** The greeter has an IME (fcitx5,
  sandboxed); the lock has none (`docs/lock-and-greeter.md` known gaps),
  so a password that needs an IME can log in but not unlock. Worth doing
  is the user's call; testing is by hand on a nested compositor.
  *Added 2026-10-11.*
- [decision] **Media's Edit button.** A disabled ✎ in the toolbar
  (`crates/hyprforge-media/src/view.rs:116`); crop, straighten, exposure
  and saving a rotation are unbuilt, because `docs/design/media-plan.md`
  phase 3 leaves writing back to someone's original as a decision
  nobody has made. Decide, or remove the dead control.
  *Added 2026-10-11.*
- [decision] **OK to delete the `files-phones` branch?** On the suite
  repository's GitHub, fully merged; nothing would be lost, deleting is
  the user's say. (The stale agent worktree listed beside it is already
  gone, checked 2026-11-13.) *Added 2026-10-11.*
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
  in. *Added 2026-10-07.*
- [feature] **Network: enterprise Wi-Fi, VPN, hotspot.** 802.1X networks say
  "Hyprforge cannot join it yet — use nmcli"
  (`crates/hyprforge-network/src/types.rs:146`); no VPN or hotspot code.
  Large, and testing needs a real enterprise network or VPN.
  *Added 2026-10-11.*
- [decision] **`pam-fprint-grosshack`, or not.** The only way to offer a finger and
  a password at the same moment. A third-party AUR package, so
  installing it is the user's call. *Added 2026-10-10.*
- [check] **Does cancelling a fingerprint cost a faillock slot?** Read from the
  source, probably yes, about ten seconds later. Measure only with the
  user's OK, and never with a wrong password. Optional.
  *Added 2026-10-10.*

## Engineering

Open work Claude can do unattended. Nothing here blocks a release.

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
- [chore] **Procman names apps through `MimeDb::app_for_window`.**
  `app_history::entry` is the same lookup without `StartupWMClass=`, so
  an X11 app (Bambu Studio) shows its class. Swap it for the library's
  once 0.1.16 is on crates.io (`hyprforge-mime` b210c16).
  *Added 2026-11-13.*
- [check] **Media's model view, live.** Drag to rotate and pan has never been
  exercised with a real pointer, and view3d's `--screenshot` was not
  carried over. *Added 2026-09-26.*

## Ideas

Parked on purpose — written down so they are not lost, not scheduled.

- **A disk manager, `hyprforge-disks`.** The user, 2026-11-13: "another
  item I would like to get on the list is like a disk manager". What
  GNOME Disks and GParted do: every drive and its partitions drawn to
  scale, SMART health, format, partition, resize, encrypt, and disk
  images. The vision's Disk Utility row (`docs/design/vision.md`);
  `hyprforge-volumes` already speaks UDisks2 for Files (mount, eject,
  unlock), so it starts from there. Parked behind polishing what exists.
  *Added 2026-11-13.*
- **A screenshot tool, like Flameshot.** A new component: drag out a
  region (or pick a window or an output) over a frozen frame, then mark
  it up in place — arrows, boxes, text, highlight, blur and numbered
  steps — and copy, save or pin it. The suite has nothing here; today
  it's grim and slurp, which have no editing step. Built on the layer
  shell and `wlr-screencopy`, and themed like everything else. Large. Parked
  2026-11-13: "I am not ready for the screen shot tool I would prefer to
  polish what we have". *Added 2026-10-12.*
- **The procman Overview canvas in the theme's derived colours.** The
  2026-10-18 design canvas (https://claude.ai/artifact/CUua1ZXovfS2c8sHksC5Em)
  draws fixed hex values; procman now builds artboard C for real and takes
  its colours from the Theme, so the canvas is history unless it is used
  for the next design round. *Added 2026-10-18.*
- **The vision's unbuilt components.** Users and time (accountsservice,
  timedated), a bar to replace waybar (and be the tray host),
  Notepad, Calculator, Calendar — `docs/design/vision.md`.
  Audio is under Needs you. *Added 2026-10-11.*
- **Settings' "needs a backend" list.** Network's IP/DNS panel and
  throughput graph, Power's 24-hour chart and charge limit, a live
  tiling preview, Displays' VRR and 10-bit rows, the palette's inline
  toggle, Wi-Fi Disconnect (`crates/hyprforge-settings/DESIGN.md`).
  *Added 2026-10-11.*
- **The GPU broker, `hyprforge-gpud`.** Launch routing by policy, the
  discrete GPU kept asleep, and per-app GPU choice moved here from
  procman. `docs/design/vision.md` has it; moving an arbitrary running
  app between GPUs is impossible on any OS. *Added 2026-10-10.*
- **Drops from other apps into Files.** Hyprland 0.56 sends a drag only
  to the first data device a client made, which is iced's clipboard's.
  A fork of that was declined; this waits on Hyprland or iced upstream.
  *Added 2026-10-03.*
- **An animation curve editor.** Settings can only pick curves the
  config already defines. Large. *Added 2026-10-11.*
- **Files' deliberate omissions.** Pausing transfers, a content index,
  `network://` browsing and remembered servers, thumbnails on phones,
  git and a terminal drawer, writing single-file `.gz` archives; and
  bulk rename on network shares, unmeasured and outside the job queue
  (`crates/hyprforge-files/DESIGN.md`). *Added 2026-10-11.*
- **Procman: io_uring waits are not I/O trouble.** Ghostty idles in
  `io_cqring_wait`, which the kernel counts as iowait, so raw I/O
  pressure reads 80–90% with idle disks. Don't call that "struggling".
  *Added 2026-10-10.*
- **Blur behind the lock's card.** A software-renderer limit, accepted
  in `docs/lock-and-greeter.md`. Large, cosmetic. *Added 2026-10-11.*
- **notif on sway.** Its README claims any layer-shell compositor; the
  sway check is deferred and sway isn't installed. *Added 2026-10-11.*

## Done recently

Landed items, each with what closed it, kept for two weeks and then
pruned — git history has the rest.

- **Pixel tests for the video and 3D panes**: `hyprforge-viewer/tests/
  film_pixels.rs` draws a four-colour frame through the film shader and
  reads each quadrant back; `model_pixels.rs` draws a cube and checks the
  backdrop is the theme's colour exactly and the middle is the model. Both
  through `iced_test` on wgpu — the GPU here, and llvmpipe with no Vulkan
  driver at all (`WGPU_BACKEND=gl LIBGL_ALWAYS_SOFTWARE=1`); CI installs
  lavapipe (`mesa-vulkan-drivers`). Each made to fail once on purpose;
  with no adapter they print HYPRFORGE-SKIP. *Added 2026-10-12.*
  *Done 2026-11-09.*
- **`hf check` timed against what it replaced**: only `check.sh`'s tier 1
  could be timed — it had no fast mode, and its tier 2 changed the live
  session, which is now forbidden. Warm, 2026-11-09: check.sh's tier-1
  commands (clippy, rustdoc, `cargo test --workspace`, notif) 41 s;
  `hf check --fast` 58–62 s, of which nextest's tests are 24 s (`cargo
  test`'s were 38 s). The difference was newer checks, mostly test
  classification at 18 s — ~30 `nextest list` calls each asking cargo
  whether the build was current. Listing from build metadata described
  once per run took it to 2.6 s (same counts; made to fail once on
  purpose). *Added 2026-10-11.* *Done 2026-11-09.*
- **`hf hyprland up --for-lock`**: always a fresh disposable instance, and it
  prints the exact `hyprforge-lock --display …` command; `hf hyprland
  unlock` clears a crashed lock on that instance only. Docs, CLAUDE.md and
  the skill point at it; `nested.sh` stays for the lock's own repository,
  which has no `tools/hf`. Not yet run: it needs a terminal, so its first
  use is the user's. *Added 2026-10-11.* *Done 2026-11-09.*
- **A Keyboard screen for the suite's own bindings**: Settings' App
  shortcuts page (Settings `next`) lists Files' and Media's actions as each
  installed app describes them (`--list-keys`, `hyprforge_keys::listing`;
  Files and Media on `next`), and writes one `[keys]` line at a time
  through `hyprforge_keys::edit`. Not tried by hand yet: Change → a real
  key press, and the app picking the new key up when it next opens.
  *Added 2026-10-11.* *Done 2026-11-09.*
- **Waking from idle leaves the screen dim**: Settings' Idle page now
  warns on a listener that saves a backlight after an earlier one has
  already changed it, and offers "Don't save it again", which drops only
  that save flag (`idle::Settings::second_saves` and
  `without_second_save` in `hyprforge-ecosystem`; Settings on `next`).
  A warning, not an `invalid()` entry — `invalid()` is also `generate`'s
  filter and would have dropped the screen-off listener. On the way:
  Settings' render tool drew every Desktop page as Wallpaper; it now
  calls `open_tabs`. *Added 2026-11-08.* *Done 2026-11-09.*
- **The look following Hyprland, checked on every host**: Settings and
  Files draw `root`, `sidebar`, `card` and the selection fill as the theme
  says (sampled, off by one at most; the translucent row stripe is two
  levels lighter under `iced_wgpu`, invisible). The lock and greeter
  copies were two months stale because the installed Settings predated
  `republish_if_stale`; after the user's reinstall both were rewritten,
  and the lock screen (`PREVIEW_THEME=… cargo run -p hyprforge-authui
  --example render`) draws `foreground` and the accent exactly. procman's
  over-time tabs at half width had landed the same day the item was
  written (procman `ce87474`, on `next`) and still hold, rendered at
  770x930. Settings' render tool: Settings `c7b97aa`, on `next`.
  *Added 2026-10-18.* *Done 2026-11-08.*
- **The hardening sweep, committed and landed**: 84 files written
  2026-10-18 to 10-22 — symlink-safe writes and opens, archive and mesh
  budgets, escaping in every config writer, bounded subprocess groups,
  a private clipboard history, CI actions pinned by commit — as 28
  library commits (b6d11b8..3570463). displayd, lock, notif and polkit
  pushed to `main` and pinned; clipboard, files, media, procman and
  settings pushed to `next` for the release. *Added 2026-11-07.*
  *Done 2026-11-07.*
- **The greeter's look follows a hand-edited border**: Settings refreshes
  the greeter's export as it starts, as it did the lock screen's, when
  the config is the user's own `~/.config` or the export directory was
  named on purpose — so an isolated test run still cannot restyle the
  login screen (Settings c36a9ca, on `next`). Both copies catch up when
  Settings next opens, not the moment the file is edited.
  *Added 2026-11-07.* *Done 2026-11-07.*
