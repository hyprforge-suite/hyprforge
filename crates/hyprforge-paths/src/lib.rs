//! Where Hyprforge keeps things, and how it writes them.
//!
//! Every app in the suite needs these two answers and nothing else from
//! them: which directory is mine, and how do I replace a file without
//! ever leaving a half-written one on disk. Neither question has
//! anything to do with Hyprland, a GUI toolkit, or Lua, so neither does
//! this crate — it has no dependencies at all.
//!
//! Paths that *are* Hyprland-specific (`hypr/hyprforge/*.lua`, the
//! generated config artifacts) live in `hyprforge-core` instead.
//!
//! [`user_dirs`] is the one module with a third answer — where *your*
//! Pictures and Downloads are — and it belongs here for the same reason:
//! two apps ask it, and it needs nothing but `std`.

pub mod user_dirs;

use std::path::PathBuf;

/// `$XDG_CONFIG_HOME`, falling back to `~/.config`.
pub fn config_home() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
        let dir = PathBuf::from(dir);
        if dir.is_absolute() {
            return dir;
        }
    }
    home().join(".config")
}

/// The home directory every fallback above hangs off.
///
/// `$HOME` is trusted only when it is absolute, exactly as the `XDG_*`
/// variables are. `HOME=""` used to produce `./.config`, so a daemon
/// started from a unit with an empty environment wrote its config into
/// whatever directory it was launched from — and read someone else's back
/// from there. An unset `HOME` used to panic outright.
///
/// The fallback is the account's own entry in `/etc/passwd`, found by the
/// owner of `/proc/self` — which is this process's effective uid, so no
/// `libc` is needed to ask. An account that lives only in LDAP or
/// systemd-homed has no line there; for that, with no usable `$HOME`
/// either, there is no answer that is not a guess, and the panic stays.
fn home() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        if home.is_absolute() {
            return home;
        }
    }
    passwd_home().expect("no usable home directory: HOME is unset or relative, and /etc/passwd has no entry for this user")
}

/// This process's home directory as `/etc/passwd` records it, if it does.
fn passwd_home() -> Option<PathBuf> {
    let uid = euid()?;
    let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
    passwd_home_in(&passwd, uid)
}

/// This process's effective uid: `/proc/self` is owned by it, which saves
/// a `libc` dependency for one `geteuid`.
fn euid() -> Option<u32> {
    use std::os::unix::fs::MetadataExt as _;
    std::fs::metadata("/proc/self").ok().map(|m| m.uid())
}

/// The pure half of [`passwd_home`]: `name:x:uid:gid:gecos:home:shell`.
fn passwd_home_in(passwd: &str, uid: u32) -> Option<PathBuf> {
    passwd.lines().find_map(|line| {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() < 7 || fields[2].parse::<u32>().ok()? != uid {
            return None;
        }
        let home = PathBuf::from(fields[5]);
        home.is_absolute().then_some(home)
    })
}


/// `$XDG_CONFIG_HOME/hyprforge` — canonical storage for all Hyprforge-owned
/// config (display profiles, window-rules TOML).
pub fn hyprforge_config_dir() -> PathBuf {
    config_home().join("hyprforge")
}

/// `$XDG_DATA_HOME`, falling back to `~/.local/share` — the XDG base
/// directory for user-specific data, as opposed to config. Added for
/// `hyprforge-fileops`, which needs it for the trash spec's home trash
/// (`$XDG_DATA_HOME/Trash`); mirrors [`config_home`] exactly; per the XDG
/// spec a relative value is invalid and must be treated as unset.
pub fn data_home() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
        let dir = PathBuf::from(dir);
        if dir.is_absolute() {
            return dir;
        }
    }
    home().join(".local").join("share")
}

/// `$XDG_STATE_HOME`, falling back to `~/.local/state` — the XDG base
/// directory for state that should outlive a run but is not worth backing
/// up or carrying to another machine: history, logs, records. Mirrors
/// [`data_home`] exactly; per the XDG spec a relative value is invalid and
/// must be treated as unset.
pub fn state_home() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_STATE_HOME") {
        let dir = PathBuf::from(dir);
        if dir.is_absolute() {
            return dir;
        }
    }
    home().join(".local").join("state")
}

/// The power service's settings, written only by Settings and read by
/// `hyprforge-powerd`, which watches it for changes.
pub fn power_toml_path() -> PathBuf {
    hyprforge_config_dir().join("power.toml")
}

/// The sleep record: one JSON line when the machine went to sleep and one
/// when it came back. History, so it lives in the state directory and not
/// beside the settings a person might restore from a backup.
pub fn sleep_record_path() -> PathBuf {
    state_home().join("hyprforge").join("sleep.jsonl")
}

/// The lock screen's theme, written by Settings and read by
/// `hyprforge-lock`. The greeter cannot use this one — it runs as its own
/// user and a home directory is `drwx------` — so it reads an exported
/// copy instead.
pub fn lock_toml_path() -> PathBuf {
    hyprforge_config_dir().join("lock.toml")
}

/// The Appearance module's stored settings, read when resolving the
/// shared theme.
pub fn appearance_toml_path() -> PathBuf {
    hyprforge_config_dir().join("appearance.toml")
}

/// Which tray icons the user wants, written by Settings and re-read by
/// `hyprforge-trayd` on every poll so a toggle takes effect without
/// restarting anything.
pub fn tray_toml_path() -> PathBuf {
    hyprforge_config_dir().join("tray.toml")
}

/// The emoji picker's own preferences — currently just the default skin
/// tone a long-press (or its keyboard equivalent) sets. Lives beside
/// `tray.toml`/`appearance.toml` rather than the picker inventing its own
/// directory, for the same reason every other single-file Hyprforge
/// setting does: one place a person restoring their dotfiles from a
/// backup already knows to look. A missing file here is first-run, never
/// an error — see `hyprforge-emojimenu::config`'s own doc for how it
/// tells that apart from a file that exists but will not parse.
pub fn emojimenu_toml_path() -> PathBuf {
    hyprforge_config_dir().join("emojimenu.toml")
}

/// The file browser's remembered state — sort order, view mode, whether
/// the preview pane is on, window size. Same one-file-beside-the-others
/// convention as `tray.toml`/`emojimenu.toml`.
pub fn files_toml_path() -> PathBuf {
    hyprforge_config_dir().join("files.toml")
}

/// The tabs the file browser had open when it last closed, and which
/// one was in front — what it reopens on next time.
///
/// Not a field of [`files_toml_path`]: that file is shared with the
/// open/save dialog, a separate process with no tabs, and every writer of
/// it reads, changes and rewrites the whole thing. A session written on
/// every navigation would turn each of those into a race with the dialog
/// for nothing the dialog needs.
pub fn files_session_toml_path() -> PathBuf {
    hyprforge_config_dir().join("files-session.toml")
}

/// The file browser's *hand-written* configuration — key bindings, and
/// later menus and behaviour switches.
///
/// A separate file from [`files_toml_path`] because the two have
/// different writers. `files.toml` is state the app rewrites whole on
/// every save, including every time a window resize settles, and a
/// whole-struct rewrite drops comments and reorders tables. Anything a
/// person writes by hand, comments and all, has to live where the app
/// never writes.
pub fn files_config_toml_path() -> PathBuf {
    hyprforge_config_dir().join("files-config.toml")
}

/// The image viewer's remembered state — window size, and whether the
/// filmstrip and info panel are showing.
///
/// The same two-file split the file browser has, and for the same
/// reason; see [`media_config_toml_path`].
///
/// Note what is *not* here: the order pictures are shown in. That is the
/// file manager's setting, read out of [`files_toml_path`], so the two
/// windows cannot come to disagree about which picture is next.
pub fn media_toml_path() -> PathBuf {
    hyprforge_config_dir().join("media.toml")
}

/// The image viewer's *hand-written* configuration — its key bindings.
///
/// Separate from [`media_toml_path`] because the two have different
/// writers, exactly as `files-config.toml` is separate from
/// `files.toml`: one is rewritten whole every time a window resize
/// settles, and a whole-struct rewrite drops comments and reorders
/// tables.
pub fn media_config_toml_path() -> PathBuf {
    hyprforge_config_dir().join("media-config.toml")
}

/// Where the clipboard manager keeps its history. Its own subdirectory,
/// not a file directly under `hyprforge_config_dir()`, because the index
/// is one file but image content is one file *per entry* — see
/// [`clipboard_images_dir`] — and both need a directory to live in.
pub fn clipboard_dir() -> PathBuf {
    hyprforge_config_dir().join("clipboard")
}

/// The clipboard history's index: ids, timestamps, pins, text content and
/// image *references*. Never image bytes themselves — see
/// [`clipboard_images_dir`] for why those live elsewhere.
pub fn clipboard_index_path() -> PathBuf {
    clipboard_dir().join("history.toml")
}

/// Where clipboard image bytes are kept, one file per entry, named by its
/// content hash. Inlining a screenshot's bytes into the index as base64
/// would make that file unreadable by eye, unparseable at any real size,
/// and would mean rewriting the whole index — text entries included —
/// every time a single image is added or evicted.
pub fn clipboard_images_dir() -> PathBuf {
    clipboard_dir().join("images")
}

/// The path for one clipboard entry's image bytes, keyed by its
/// `EntryId` (as returned by `EntryId::as_str`) so the index and the
/// file agree on which entry a file belongs to without either side
/// having to store the other's full path.
pub fn clipboard_image_path(id: &str) -> PathBuf {
    clipboard_images_dir().join(format!("{id}.bin"))
}

/// Write `contents` to `path` atomically and durably: write a sibling temp
/// file, flush it to disk, rename over the target, then flush the
/// directory.
///
/// The rename alone makes the change atomic *for a concurrent reader* —
/// nobody ever sees half a file. It does not make it survive a power
/// loss, and those are two different guarantees that are easy to
/// conflate. Without the first fsync the rename can land while the new
/// file's contents are still only in page cache, so the file comes back
/// empty; without the second the rename itself can be lost, so the file
/// comes back missing or with its previous contents.
///
/// The cost is one flush per config write. These files are written when
/// a user changes a setting or a layout settles, not in a loop, and what
/// is being protected is the only record of something the user cannot
/// reconstruct — their profiles, their keybinds.
pub fn write_atomic(path: &std::path::Path, contents: &str) -> std::io::Result<()> {
    write_atomic_bytes(path, contents.as_bytes())
}

/// The same guarantee as [`write_atomic`], for content that is not text —
/// clipboard image bytes, specifically. Kept as a second entry point
/// rather than making [`write_atomic`] generic over `AsRef<[u8]>`. so
/// every existing caller (all of which pass `&str`) keeps its exact
/// signature.
pub fn write_atomic_bytes(path: &std::path::Path, contents: &[u8]) -> std::io::Result<()> {
    write_atomic_inner(path, contents, None)
}

/// [`write_atomic_bytes`] for a file nobody else should read — clipboard
/// history, for one. The file is `0600` from the moment it exists, and any
/// directory created on the way to it is `0700` (see
/// [`create_dir_private`]).
///
/// "From the moment it exists" is the point. Writing with the default mode
/// and `chmod`ing afterwards leaves a window in which the temp file is
/// `0644` and anyone can open it — and an open descriptor survives the
/// `chmod`.
pub fn write_atomic_private(path: &std::path::Path, contents: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        create_dir_private(parent)?;
    }
    write_atomic_with_mode(path, contents, 0o600)
}

/// [`write_atomic_bytes`] with the file's permission bits set to exactly
/// `mode`, whatever the umask and whatever mode the file had before. The
/// temp file is created with `mode` (never wider), so it is never readable
/// by anyone `mode` excludes, even for an instant.
pub fn write_atomic_with_mode(path: &std::path::Path, contents: &[u8], mode: u32) -> std::io::Result<()> {
    write_atomic_inner(path, contents, Some(mode & 0o7777))
}

/// `create_dir_all`, with every directory it creates `0700`. Directories
/// that already exist are left exactly as they are: tightening a parent
/// someone chose (their `~/.config`) is not this function's decision.
pub fn create_dir_private(path: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt as _;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(path)
}

/// Where a write to `path` should really land. A dotfile managed by stow
/// or home-manager is a symlink into a repository, and renaming over the
/// *link* replaces it with a regular file: the user's managed config
/// silently stops being managed. So a link is followed, and the write
/// happens beside the file it names; the link itself is never touched.
///
/// Only a link this user owns is followed. Some of these files are
/// written into a directory other people can write too — the greeter's
/// export in `/var/lib/hyprforge/greet` is writable by the whole
/// `hyprforge` group — and there a link someone else planted at
/// `monitors.lua` pointing at `~/.bashrc` must be *replaced*, as a plain
/// rename always did, not written through. It is the kernel's own
/// `protected_symlinks` rule for shared directories; a stow or
/// home-manager link is always the user's own.
///
/// A chain of links is followed by hand when `canonicalize` cannot do it
/// (it needs the target to exist), with a relative link text resolved
/// against the link's own directory, the way the kernel resolves it. The
/// walk is bounded: a loop (or a chain longer than the kernel itself would
/// follow) is an error that names the path, and nothing is written — left
/// alone, the write would rename over one of the links in the loop and
/// replace it with a file. A link to a file that does not exist yet is
/// written through, as a first save should be, **if the directory it names
/// exists**: this function does not create a directory in someone's
/// dotfiles repository on the strength of a link that may be a typo.
fn write_target(path: &std::path::Path, me: Option<u32>) -> std::io::Result<std::path::PathBuf> {
    use std::os::unix::fs::MetadataExt as _;
    let ours = match std::fs::symlink_metadata(path) {
        Ok(m) => m.file_type().is_symlink() && me.is_some() && Some(m.uid()) == me,
        Err(_) => false,
    };
    if !ours {
        return Ok(path.to_path_buf());
    }
    if let Ok(real) = std::fs::canonicalize(path) {
        return Ok(real);
    }
    /// Linux stops at 40 links in one lookup.
    const MAX_HOPS: usize = 40;
    let mut at = path.to_path_buf();
    for _ in 0..MAX_HOPS {
        match std::fs::symlink_metadata(&at) {
            Ok(m) if m.file_type().is_symlink() => {
                let text = std::fs::read_link(&at)?;
                at = if text.is_absolute() { text } else { at.parent().map(|p| p.join(&text)).unwrap_or(text) };
            }
            _ => {
                let parent_exists = at.parent().is_none_or(|p| p.as_os_str().is_empty() || p.is_dir());
                if !parent_exists {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        format!("{} is a link to {}, whose directory does not exist", path.display(), at.display()),
                    ));
                }
                return Ok(at);
            }
        }
    }
    Err(std::io::Error::other(format!("{} is a link that leads back to itself or is too long to follow", path.display())))
}

fn write_atomic_inner(path: &std::path::Path, contents: &[u8], mode: Option<u32>) -> std::io::Result<()> {
    write_atomic_as(path, contents, mode, euid())
}

/// [`write_atomic_inner`] for the user `me` — a parameter only so a test
/// can play a different user than the one running it.
fn write_atomic_as(path: &std::path::Path, contents: &[u8], mode: Option<u32>, me: Option<u32>) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};

    let path = &write_target(path, me)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // The mode the result should have. An explicit one wins; otherwise a
    // file that already exists keeps its own. Before this, every save
    // created a fresh file at the umask's 0644, so a config the user had
    // `chmod 600`ed came back world-readable the first time Settings
    // touched it. A brand-new file gets the umask, as `File::create` gave
    // — and so does one owned by someone else: a group-writable directory
    // lets another user leave a 0666 file at the name, and copying that
    // would make this user's file writable by everyone.
    let keep = match mode {
        Some(mode) => Some(mode),
        None => std::fs::symlink_metadata(path)
            .ok()
            .filter(|m| m.is_file() && me.is_some() && {
                use std::os::unix::fs::MetadataExt as _;
                Some(m.uid()) == me
            })
            .map(|m| m.permissions().mode() & 0o7777),
    };

    // Unique per call, not a fixed `<name>.tmp`. Two processes write some
    // of these files — `monitors.lua` has both the display daemon and the
    // Settings app as writers — and with one shared temp name the second
    // `create` truncates the first writer's half-written file, so the
    // bytes that get renamed into place can be an interleaving of both.
    // The fsync below then commits that corruption to disk.
    //
    // Process id and a counter rather than randomness: no dependency, and
    // the only collision that matters is between concurrent writers,
    // which these distinguish.
    //
    // The name is predictable, so the open must not trust whatever is
    // already there. `create_new` is O_CREAT|O_EXCL, which fails on *any*
    // existing name — a symlink planted to point at `~/.bashrc` included,
    // dangling or not: POSIX says O_EXCL does not follow a final link, so
    // no O_NOFOLLOW (and no libc) is needed. std opens with O_CLOEXEC
    // already. A name that is taken — a leftover from a previous boot
    // with a recycled pid, or something planted — is skipped for the next
    // counter value rather than reused.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let stem = path.file_name().and_then(|n| n.to_str()).unwrap_or("hyprforge");
    let mut attempts = 0;
    let (tmp, file) = loop {
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = path.with_file_name(format!(".{stem}.{}.{unique}.tmp", std::process::id()));
        let mut open = std::fs::OpenOptions::new();
        open.write(true).create_new(true);
        if let Some(mode) = mode {
            open.mode(mode);
        }
        match open.open(&tmp) {
            Ok(file) => break (tmp, file),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && attempts < 64 => attempts += 1,
            Err(e) => return Err(e),
        }
    };

    // Removes the temp file unless the rename claimed it. Without this a
    // full disk leaves one behind on every failed save, accumulating in
    // the user's config directory.
    struct Cleanup<'a>(Option<&'a std::path::Path>);
    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            if let Some(path) = self.0 {
                let _ = std::fs::remove_file(path);
            }
        }
    }
    let mut cleanup = Cleanup(Some(&tmp));

    {
        // fchmod on the descriptor, before the rename makes it visible
        // under the real name — and for an explicit mode, after a create
        // the umask may have narrowed, so the result is exactly `mode`.
        if let Some(mode) = keep {
            file.set_permissions(std::fs::Permissions::from_mode(mode))?;
        }
        {
            use std::io::Write as _;
            let mut writer = std::io::BufWriter::new(&file);
            writer.write_all(contents)?;
            writer.flush()?;
        }
        file.sync_all()?;
    }

    std::fs::rename(&tmp, path)?;
    // The rename consumed it; there is nothing left to remove, and the
    // name now belongs to whatever a later writer creates.
    cleanup.0 = None;

    // Flushing the directory is what makes the rename itself durable.
    // Best-effort: some filesystems refuse to open a directory for this,
    // and failing the whole write because the *extra* guarantee could not
    // be had would be worse than the guarantee being missing — the data
    // is already on disk and already renamed into place.
    if let Some(parent) = path.parent() {
        if let Ok(dir) = std::fs::File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard};

    /// `set_var`/`remove_var` are process-global and Rust runs tests on
    /// threads, so every test that touches the environment has to take this
    /// first or they corrupt each other's reads.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    /// Sets the two variables `config_home` reads, restoring whatever was
    /// there when the guard drops — otherwise a test would leak its fake
    /// `$HOME` into every test that runs after it.
    struct EnvGuard {
        _lock: MutexGuard<'static, ()>,
        xdg: Option<std::ffi::OsString>,
        home: Option<std::ffi::OsString>,
    }

    impl EnvGuard {
        fn set(xdg: Option<&str>, home: Option<&str>) -> Self {
            let guard = EnvGuard {
                _lock: ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner()),
                xdg: std::env::var_os("XDG_CONFIG_HOME"),
                home: std::env::var_os("HOME"),
            };
            // SAFETY: ENV_LOCK serializes every env mutation in this module.
            unsafe {
                match xdg {
                    Some(v) => std::env::set_var("XDG_CONFIG_HOME", v),
                    None => std::env::remove_var("XDG_CONFIG_HOME"),
                }
                match home {
                    Some(v) => std::env::set_var("HOME", v),
                    None => std::env::remove_var("HOME"),
                }
            }
            guard
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            // SAFETY: `_lock` is still held — it is a field of `self`, and
            // fields drop after this body runs — so this restore is
            // serialised against every other env mutation in this module
            // exactly as `set` was. No other thread reads the environment
            // unlocked: `config_home` is only called from tests that hold
            // the guard.
            unsafe {
                match &self.xdg {
                    Some(v) => std::env::set_var("XDG_CONFIG_HOME", v),
                    None => std::env::remove_var("XDG_CONFIG_HOME"),
                }
                match &self.home {
                    Some(v) => std::env::set_var("HOME", v),
                    None => std::env::remove_var("HOME"),
                }
            }
        }
    }

    /// Sets `XDG_STATE_HOME` for one test under the same lock the other
    /// environment tests take, and restores it afterwards.
    struct StateGuard {
        _env: EnvGuard,
        state: Option<std::ffi::OsString>,
    }

    impl StateGuard {
        fn set(state: Option<&str>, home: &str) -> Self {
            let env = EnvGuard::set(None, Some(home));
            let guard = StateGuard { _env: env, state: std::env::var_os("XDG_STATE_HOME") };
            // SAFETY: `_env` holds ENV_LOCK for as long as this guard lives.
            unsafe {
                match state {
                    Some(v) => std::env::set_var("XDG_STATE_HOME", v),
                    None => std::env::remove_var("XDG_STATE_HOME"),
                }
            }
            guard
        }
    }

    impl Drop for StateGuard {
        fn drop(&mut self) {
            // SAFETY: `_env` is a field, so the lock is still held here.
            unsafe {
                match &self.state {
                    Some(v) => std::env::set_var("XDG_STATE_HOME", v),
                    None => std::env::remove_var("XDG_STATE_HOME"),
                }
            }
        }
    }

    #[test]
    fn an_absolute_xdg_state_home_is_used_as_is() {
        let _g = StateGuard::set(Some("/custom/state"), "/home/someone");
        assert_eq!(state_home(), PathBuf::from("/custom/state"));
        assert_eq!(sleep_record_path(), PathBuf::from("/custom/state/hyprforge/sleep.jsonl"));
    }

    #[test]
    fn the_state_home_ignores_a_relative_xdg_state_home() {
        let _g = StateGuard::set(Some("relative/state"), "/home/someone");
        assert_eq!(state_home(), PathBuf::from("/home/someone/.local/state"));
    }

    #[test]
    fn an_unset_xdg_state_home_falls_back_to_home_dot_local_state() {
        let _g = StateGuard::set(None, "/home/someone");
        assert_eq!(state_home(), PathBuf::from("/home/someone/.local/state"));
    }

    #[test]
    fn power_toml_sits_beside_the_other_settings_files() {
        let _g = EnvGuard::set(None, Some("/home/someone"));
        assert_eq!(power_toml_path().parent(), tray_toml_path().parent());
        assert_eq!(power_toml_path().file_name().unwrap(), "power.toml");
    }

    #[test]
    fn absolute_xdg_config_home_is_used_as_is() {
        let _g = EnvGuard::set(Some("/custom/config"), Some("/home/someone"));
        assert_eq!(config_home(), PathBuf::from("/custom/config"));
    }

    #[test]
    fn unset_xdg_config_home_falls_back_to_home_dot_config() {
        let _g = EnvGuard::set(None, Some("/home/someone"));
        assert_eq!(config_home(), PathBuf::from("/home/someone/.config"));
    }

    #[test]
    fn relative_xdg_config_home_is_ignored_per_the_xdg_spec() {
        // The spec says a relative value is invalid and must be treated as
        // unset — not resolved against the cwd, which would scatter config
        // wherever the app happened to be launched from.
        let _g = EnvGuard::set(Some("relative/path"), Some("/home/someone"));
        assert_eq!(config_home(), PathBuf::from("/home/someone/.config"));
    }

    #[test]
    fn empty_xdg_config_home_falls_back_too() {
        let _g = EnvGuard::set(Some(""), Some("/home/someone"));
        assert_eq!(config_home(), PathBuf::from("/home/someone/.config"));
    }

    #[test]
    fn write_atomic_creates_parent_directories() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a").join("b").join("file.toml");
        write_atomic(&path, "hello").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "hello");
    }

    /// The failure path, which the success-only test above never
    /// reaches. A full disk or a quota'd home leaves the error to the
    /// caller — and must not also leave debris in the user's config
    /// directory, one file per failed save.
    #[test]
    fn a_failed_write_leaves_no_temp_file_behind() {
        let dir = tempfile::tempdir().unwrap();
        // A directory where the file should go: `File::create` fails, so
        // the error arrives after the temp path has been chosen.
        let target = dir.path().join("occupied.toml");
        std::fs::create_dir(&target).unwrap();

        assert!(write_atomic(&target, "anything").is_err());

        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "left behind: {leftovers:?}");
    }

    /// Two writers to one path must not share a temp file. `monitors.lua`
    /// really does have two: the display daemon and the Settings app.
    /// With one fixed `<name>.tmp` the second `create` truncates the
    /// first's in-progress file, and what gets renamed into place can be
    /// an interleaving of both.
    #[test]
    fn concurrent_writers_to_one_path_never_share_a_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("monitors.lua");

        let a = std::thread::spawn({
            let target = target.clone();
            move || {
                for _ in 0..50 {
                    write_atomic(&target, &"a".repeat(4096)).unwrap();
                }
            }
        });
        let b = std::thread::spawn({
            let target = target.clone();
            move || {
                for _ in 0..50 {
                    write_atomic(&target, &"b".repeat(4096)).unwrap();
                }
            }
        });
        a.join().unwrap();
        b.join().unwrap();

        // Whichever writer landed last, the file must be entirely one of
        // them — never a mixture, and never short.
        let got = std::fs::read_to_string(&target).unwrap();
        assert!(
            got == "a".repeat(4096) || got == "b".repeat(4096),
            "torn write: {} bytes, starts {:?}",
            got.len(),
            &got[..got.len().min(8)]
        );
    }

    #[test]
    fn write_atomic_overwrites_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file.toml");
        write_atomic(&path, "first").unwrap();
        write_atomic(&path, "second").unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .filter(|n| n.to_string_lossy().contains(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "temp file left behind: {leftovers:?}");
    }

    #[test]
    fn write_atomic_handles_an_extensionless_path() {
        // `with_extension` on a name with no extension is the easy way to
        // accidentally produce a temp path that collides with the target.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("noext");
        write_atomic(&path, "body").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "body");
    }
    #[test]
    fn the_app_config_files_hang_off_the_hyprforge_dir() {
        let _g = EnvGuard::set(Some("/custom/config"), Some("/home/someone"));
        assert_eq!(
            lock_toml_path(),
            PathBuf::from("/custom/config/hyprforge/lock.toml")
        );
        assert_eq!(
            appearance_toml_path(),
            PathBuf::from("/custom/config/hyprforge/appearance.toml")
        );
    }

    #[test]
    fn the_emojimenu_config_hangs_off_the_hyprforge_dir_too() {
        let _g = EnvGuard::set(Some("/custom/config"), Some("/home/someone"));
        assert_eq!(
            emojimenu_toml_path(),
            PathBuf::from("/custom/config/hyprforge/emojimenu.toml")
        );
    }

    #[test]
    fn clipboard_paths_hang_off_their_own_subdirectory() {
        let _g = EnvGuard::set(Some("/custom/config"), Some("/home/someone"));
        assert_eq!(
            clipboard_dir(),
            PathBuf::from("/custom/config/hyprforge/clipboard")
        );
        assert_eq!(
            clipboard_index_path(),
            PathBuf::from("/custom/config/hyprforge/clipboard/history.toml")
        );
        assert_eq!(
            clipboard_images_dir(),
            PathBuf::from("/custom/config/hyprforge/clipboard/images")
        );
        assert_eq!(
            clipboard_image_path("abc123"),
            PathBuf::from("/custom/config/hyprforge/clipboard/images/abc123.bin")
        );
    }

    fn mode_of(path: &std::path::Path) -> u32 {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::metadata(path).unwrap().permissions().mode() & 0o7777
    }

    #[test]
    fn a_private_file_keeps_its_mode_across_a_save() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secret.toml");
        write_atomic(&path, "first").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();

        write_atomic(&path, "second").unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        assert_eq!(mode_of(&path), 0o600);
    }

    #[test]
    fn a_symlinked_dotfile_stays_a_symlink_and_its_target_is_updated() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("dotfiles");
        std::fs::create_dir(&repo).unwrap();
        let real = repo.join("tray.toml");
        std::fs::write(&real, "old").unwrap();
        let link = dir.path().join("tray.toml");
        std::os::unix::fs::symlink(&real, &link).unwrap();

        write_atomic(&link, "new").unwrap();

        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "new");
    }

    /// In a directory other users can write (the greeter's export), a
    /// link someone else planted at the name must be replaced, never
    /// written through to wherever it points.
    #[test]
    fn a_symlink_someone_else_owns_is_replaced_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let victim = dir.path().join("bashrc");
        std::fs::write(&victim, "untouched").unwrap();
        let link = dir.path().join("monitors.lua");
        std::os::unix::fs::symlink(&victim, &link).unwrap();

        let someone_else = euid().map(|uid| uid.wrapping_add(1));
        write_atomic_as(&link, b"payload", None, someone_else).unwrap();

        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "untouched");
        assert!(!std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&link).unwrap(), "payload");
    }

    /// Nor does a file someone else owns lend this one its mode: a 0666
    /// left in a shared directory must not make the user's file writable
    /// by everyone.
    #[test]
    fn a_file_someone_else_owns_does_not_lend_its_mode() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("theme.toml");
        std::fs::write(&path, "old").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o666)).unwrap();

        let someone_else = euid().map(|uid| uid.wrapping_add(1));
        write_atomic_as(&path, b"new", None, someone_else).unwrap();

        assert_eq!(mode_of(&path) & 0o002, 0, "world-writable: {:o}", mode_of(&path));
    }

    #[test]
    fn a_dangling_relative_symlink_is_written_through_to_where_it_points() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("repo")).unwrap();
        let link = dir.path().join("files.toml");
        std::os::unix::fs::symlink("repo/files.toml", &link).unwrap();

        write_atomic(&link, "body").unwrap();

        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(dir.path().join("repo/files.toml")).unwrap(), "body");
    }

    #[test]
    fn a_loop_of_links_is_refused_and_every_link_stays_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.toml"), dir.path().join("b.toml"));
        std::os::unix::fs::symlink("b.toml", &a).unwrap();
        std::os::unix::fs::symlink("a.toml", &b).unwrap();

        let err = write_atomic(&a, "body").unwrap_err();

        assert!(err.to_string().contains("a.toml"), "{err}");
        for link in [&a, &b] {
            assert!(std::fs::symlink_metadata(link).unwrap().file_type().is_symlink());
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2, "something was written");
    }

    #[test]
    fn a_link_to_a_directory_that_does_not_exist_is_refused_and_creates_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("files.toml");
        std::os::unix::fs::symlink("no-such-repo/files.toml", &link).unwrap();

        let err = write_atomic(&link, "body").unwrap_err();

        assert_eq!(err.kind(), std::io::ErrorKind::NotFound, "{err}");
        assert!(!dir.path().join("no-such-repo").exists());
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    }

    #[test]
    fn a_chain_of_links_ending_nowhere_is_written_through_to_its_end() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("repo")).unwrap();
        let (a, b) = (dir.path().join("a.toml"), dir.path().join("b.toml"));
        std::os::unix::fs::symlink("b.toml", &a).unwrap();
        std::os::unix::fs::symlink("repo/real.toml", &b).unwrap();

        write_atomic(&a, "body").unwrap();

        assert!(std::fs::symlink_metadata(&a).unwrap().file_type().is_symlink());
        assert!(std::fs::symlink_metadata(&b).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(dir.path().join("repo/real.toml")).unwrap(), "body");
    }

    /// The temp name is predictable (`.<name>.<pid>.<n>.tmp`), so someone
    /// who can write the directory can plant a link there first. Following
    /// it would write the user's config into whatever it names.
    #[test]
    fn a_planted_link_at_the_temp_name_is_never_written_through() {
        let dir = tempfile::tempdir().unwrap();
        let victim = dir.path().join("victim");
        std::fs::write(&victim, "untouched").unwrap();
        let target = dir.path().join("cfg.toml");
        // Plant links at the first names this process would pick (nextest
        // runs each test in a process of its own, so the counter starts at
        // zero). Fewer than the retry limit, so the save still succeeds —
        // by stepping past them.
        for n in 0..8 {
            let name = format!(".cfg.toml.{}.{n}.tmp", std::process::id());
            std::os::unix::fs::symlink(&victim, dir.path().join(name)).unwrap();
        }

        write_atomic(&target, "payload").unwrap();

        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "untouched");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "payload");
    }

    #[test]
    fn a_private_write_is_0600_and_its_new_directories_0700() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("clipboard").join("images").join("x.bin");
        write_atomic_private(&path, b"bytes").unwrap();

        assert_eq!(std::fs::read(&path).unwrap(), b"bytes");
        assert_eq!(mode_of(&path), 0o600);
        assert_eq!(mode_of(&dir.path().join("clipboard")), 0o700);
        assert_eq!(mode_of(&dir.path().join("clipboard/images")), 0o700);
    }

    #[test]
    fn an_explicit_mode_replaces_whatever_the_file_had() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.toml");
        std::fs::write(&path, "old").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();

        write_atomic_with_mode(&path, b"new", 0o600).unwrap();

        assert_eq!(mode_of(&path), 0o600);
    }

    #[test]
    fn an_empty_or_relative_home_is_not_trusted() {
        for bad in [Some(""), Some("relative/home"), None] {
            let _g = EnvGuard::set(None, bad);
            // Falls back to this account's /etc/passwd entry, which on a
            // machine running the tests exists.
            assert!(config_home().is_absolute(), "HOME={bad:?}");
            assert!(data_home().is_absolute(), "HOME={bad:?}");
        }
    }

    #[test]
    fn the_passwd_home_is_matched_by_uid_not_by_position() {
        let passwd = "root:x:0:0::/root:/bin/bash\nalex:x:1000:1000::/home/alex:/bin/zsh\nodd:x:1001:1001::relative:/bin/sh\n";
        assert_eq!(passwd_home_in(passwd, 1000), Some(PathBuf::from("/home/alex")));
        assert_eq!(passwd_home_in(passwd, 0), Some(PathBuf::from("/root")));
        assert_eq!(passwd_home_in(passwd, 1001), None, "a relative home is no better from passwd");
        assert_eq!(passwd_home_in(passwd, 4242), None);
    }

    #[test]
    fn write_atomic_bytes_round_trips_binary_content() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("image.bin");
        let bytes: Vec<u8> = (0..=255).collect();
        write_atomic_bytes(&path, &bytes).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}
