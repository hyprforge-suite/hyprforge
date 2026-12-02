//! The canonical TOML behind each ecosystem daemon's settings.
//!
//! One generic pair rather than four near-identical copies: every module
//! in this crate stores a single serialisable struct, and the rules that
//! matter — a missing file is first-run, an unreadable one is an error,
//! writes are atomic — are the same for all of them.
//!
//! **Saving edits the file; it does not rewrite it.** These files are written
//! by hand as well as by Settings and the setup steps, and by builds of
//! different ages, so re-serialising the struct drops every comment a person
//! wrote and every key a newer build added. [`save`] reads what is there,
//! changes only the values that differ from what this build read, and leaves
//! the rest as it found it. A file that will not load as the type is never
//! written (an import once overwrote 37 hand-written binds this way). The
//! pattern is `hyprforge-power`'s `config` and `hyprforge-files-core`'s
//! `config_edit`.
//!
//! The rule rests on "a key is known if it survives a round trip through the
//! type", so a type saved here must not use `#[serde(alias)]`: a field read
//! under its alias and written under its own name would land beside it, and
//! serde then rejects the duplicate.

use serde::{de::DeserializeOwned, Serialize};
use std::path::Path;
use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, TableLike, Value};

pub use hyprforge_core::hlconfig::storage::StorageError;

/// A missing file means "nothing configured yet" (first run), not an
/// error. A file that exists but can't be read **is** an error and the
/// caller must treat it as one: collapsing that into an empty set is what
/// cost a real user 37 hand-written binds.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> Result<T, StorageError> {
    // Read first and ask what went wrong, rather than `path.exists()`
    // first: that is false for anything it cannot stat (no permission on
    // a directory above it, an I/O error), and each of those read as a
    // first run whose next save replaced the file. Only `NotFound` is.
    let contents = match std::fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(T::default()),
        Err(source) => {
            return Err(StorageError::Read { path: path.display().to_string(), source });
        }
    };
    toml::from_str(&contents).map_err(|source| StorageError::Parse {
        path: path.display().to_string(),
        source,
    })
}

/// Saves `value` into the file at `path`, keeping what a person or a newer
/// build put there: comments, spacing, key order, and any key `T` does not
/// have. Only values that differ from what the file already held are
/// touched. A file that is not there is written whole, as ever.
///
/// A file that exists but does not load as `T` (it will not parse, or a key
/// this build knows has the wrong type) or cannot be read is **never
/// written**: the error is the one [`load`] gives. Nothing is written either
/// when the result would be the file's own bytes.
///
/// Writes atomically (temp file + rename), so a crash mid-write never
/// leaves a half-written canonical file.
///
/// Cost: the file is read and parsed once per save, so time and memory are
/// linear in its size, with a few copies of it alive at the peak (the text,
/// the edited document, the two views of it as values) and all of them
/// dropped before the write.
pub fn save<T: Serialize + DeserializeOwned>(path: &Path, value: &T) -> Result<(), StorageError> {
    let write = |contents: &str| {
        hyprforge_core::paths::write_atomic(path, contents).map_err(|source| StorageError::Write {
            path: path.display().to_string(),
            source,
        })
    };
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return write(&toml::to_string_pretty(value)?),
        Err(source) => return Err(StorageError::Read { path: path.display().to_string(), source }),
    };
    let edited = edited(&text, value, path)?;
    if edited == text {
        return Ok(());
    }
    drop(text);
    write(&edited)
}

/// `text` (the file as it is) with `value` merged in, or why not. `path` is
/// only for messages.
///
/// Every refusal after the file has loaded is a [`StorageError::Write`] whose
/// message says the file was left as it was: the file *read* fine, and
/// "failed to read" would send someone looking for the wrong problem. There is
/// no variant of its own because adding one would change `hyprforge-core`,
/// which is published.
fn edited<T: Serialize + DeserializeOwned>(text: &str, value: &T, path: &Path) -> Result<String, StorageError> {
    // The one step that refuses exactly what `load` refuses, including a
    // known key of the wrong type: nothing below runs for such a file.
    let known: T = toml::from_str(text).map_err(|source| StorageError::Parse { path: path.display().to_string(), source })?;
    let refused = |why: String| StorageError::Write {
        path: path.display().to_string(),
        source: std::io::Error::new(std::io::ErrorKind::InvalidData, format!("the file was left as it was: {why}")),
    };
    // `toml` and `toml_edit` disagreeing about a file is the only way to
    // fail here.
    let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| refused(e.to_string()))?;
    // `toml::Table` keeps its keys sorted, so it can say what changed but not
    // what new text looks like: that is `value` written the way a first save
    // writes it, struct order and all, kept alongside as `src`.
    let src: DocumentMut = toml::to_string_pretty(value)?.parse().map_err(|e: toml_edit::TomlError| refused(e.to_string()))?;
    let now = toml::Table::try_from(value)?;
    {
        let was = toml::Table::try_from(&known)?;
        drop(known);
        guarded(doc.as_table_mut(), &was, |t| merge_table(t, &was, &now, src.as_table())).map_err(refused)?;
    }
    drop(src);
    let out = doc.to_string();
    drop(doc);
    // Prove the result before it can be written: it must load as `T` and
    // hold exactly `value`. A merge that left a table where the sort order
    // sends it elsewhere, or kept a stale value, ends here as an error and
    // not as a quietly different file. (What `T` cannot see, a key it does
    // not have, is `guarded`'s to check.)
    let reread: T = toml::from_str(&out).map_err(|e| refused(format!("the edited file would not load: {e}")))?;
    if toml::Table::try_from(&reread)? != now {
        return Err(refused("the edited file would not hold the settings being saved".into()));
    }
    Ok(out)
}

/// Every key path under `t` that `was` (what this build knows) does not have.
/// It does not go into arrays: each element of one is guarded on its own,
/// because removing a step legitimately takes its unknown keys with it.
fn unknown_paths(t: &dyn TableLike, was: &toml::Table, path: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
    for (k, item) in t.iter() {
        path.push(k.to_string());
        match was.get(k) {
            None => out.push(path.clone()),
            Some(toml::Value::Table(known)) => {
                if let Some(sub) = item.as_table_like() {
                    unknown_paths(sub, known, path, out);
                }
            }
            Some(_) => {}
        }
        path.pop();
    }
}

fn has_path(t: &dyn TableLike, path: &[String]) -> bool {
    match path {
        [] => true,
        [k, rest @ ..] => t.get(k).is_some_and(|item| rest.is_empty() || item.as_table_like().is_some_and(|sub| has_path(sub, rest))),
    }
}

/// Run `merge` on `t`, then check that every key the original had and `was`
/// does not know is still there. The round-trip check in `edited` compares
/// only `T`'s view of the file, so a key `T` has no field for could be
/// deleted by a merge bug and nothing else would notice: this turns that into
/// a refusal.
fn guarded(t: &mut Table, was: &toml::Table, merge: impl FnOnce(&mut Table) -> Result<(), String>) -> Result<(), String> {
    let mut unknown = Vec::new();
    unknown_paths(t, was, &mut Vec::new(), &mut unknown);
    merge(t)?;
    match unknown.iter().find(|path| !has_path(t, path)) {
        Some(lost) => Err(format!("saving would have deleted `{}`, a key this version does not know", lost.join("."))),
        None => Ok(()),
    }
}

/// Bring the table `t`, which `was` was read from, to `now`. `src` is `now`
/// as new text, for anything that has to be written fresh. Keys in neither
/// `was` nor `now` are not this build's and are left exactly as they are.
fn merge_table(t: &mut Table, was: &toml::Table, now: &toml::Table, src: &Table) -> Result<(), String> {
    // `now`'s keys in the order the struct writes them, then the ones that
    // only `was` has.
    let keys = src.iter().map(|(k, _)| k).chain(was.keys().map(String::as_str).filter(|k| !now.contains_key(*k)));
    for k in keys {
        let (w, n) = (was.get(k), now.get(k));
        if w == n {
            // Equal to what this build read: nothing to do, whatever the
            // file's spelling (`0x96`, a literal string, a default it never
            // wrote). This is what keeps "nothing changed" byte-identical.
            continue;
        }
        let (Some(n), Some(new)) = (n, src.get(k)) else {
            // A known field that is now unset (an `Option` that became `None`
            // is omitted from the table, not written as null).
            t.remove(k);
            continue;
        };
        let Some(item) = t.get_mut(k) else {
            t.insert(k, renewed(new));
            continue;
        };
        match (w, n, new) {
            (Some(toml::Value::Table(w)), toml::Value::Table(n), Item::Table(src)) => match item {
                Item::Table(sub) => merge_table(sub, w, n, src)?,
                // A hand-written `general = { … }` stays inline, with the
                // keys in it this build does not know.
                Item::Value(Value::InlineTable(inline)) => through_table(inline, |sub| merge_table(sub, w, n, src))?,
                _ => set(item, new)?,
            },
            (Some(toml::Value::Array(w)), toml::Value::Array(n), new) => match item {
                Item::ArrayOfTables(_) => merge_array(item, w, n, new)?,
                Item::Value(Value::Array(array)) if !w.is_empty() && array.iter().all(Value::is_inline_table) => {
                    merge_inline_array(array, w, n, new)?;
                }
                _ => set(item, new)?,
            },
            _ => set(item, new)?,
        }
    }
    Ok(())
}

/// Edit an inline table as a table and put it back inline, with its own
/// decor (the spacing and comment after it).
fn through_table(inline: &mut InlineTable, edit: impl FnOnce(&mut Table) -> Result<(), String>) -> Result<(), String> {
    let decor = inline.decor().clone();
    let mut table = std::mem::take(inline).into_table();
    edit(&mut table)?;
    *inline = table.into_inline_table();
    *inline.decor_mut() = decor;
    Ok(())
}

/// For each new step, the old step it is: the same one, or an edit of it.
///
/// There is no stable id for a listener (adding one would put a key hypridle's
/// format never had into every file), so "the same one" means the same
/// content, then the same place: the way a diff aligns lines.
fn pair_up(was: &[toml::Value], now: &[toml::Value]) -> Vec<Option<usize>> {
    let (m, n) = (was.len(), now.len());
    let mut pair: Vec<Option<usize>> = vec![None; n]; // new index -> old index
    let mut taken = vec![false; m];

    // Same pass: a new step pairs with the first unpaired old step it equals.
    // Covers unchanged steps, a moved one, and identical duplicates (told
    // apart only by order). Everything below `lowest` is already taken, so
    // the common case, nothing changed, finds its match at once.
    let mut lowest = 0;
    for j in 0..n {
        while lowest < m && taken[lowest] {
            lowest += 1;
        }
        if let Some(i) = (lowest..m).find(|&i| !taken[i] && was[i] == now[j]) {
            pair[j] = Some(i);
            taken[i] = true;
        }
    }
    // Edit pass: an unpaired new step between two paired ones is read as an
    // edit of the unpaired old step in the same gap that it is most like, by
    // how many top-level values they share (the first on a tie). "The first
    // in the gap" would be wrong: remove a step and edit the one after it, and
    // the edited step would take the removed one's comment and unknown keys
    // while its own were thrown away (a `condition_cmd` that keeps a step
    // from running on mains power, gone). A pair made here anchors the next,
    // so a run of edits pairs one to one.
    let shared = |i: usize, j: usize| match (&was[i], &now[j]) {
        (toml::Value::Table(w), toml::Value::Table(n)) => n.iter().filter(|(k, v)| w.get(*k) == Some(*v)).count(),
        _ => 0,
    };
    for j in 0..n {
        if pair[j].is_some() {
            continue;
        }
        let lo = (0..j).rev().find_map(|p| pair[p]).map_or(-1, |i| i as isize);
        let hi = (j + 1..n).find_map(|p| pair[p]).map_or(m as isize, |i| i as isize);
        let candidates: Vec<usize> = ((lo + 1)..hi).map(|i| i as usize).filter(|&i| !taken[i]).collect();
        let best = match candidates.as_slice() {
            [] => None,
            // The only one it could be, however little they share.
            [only] => Some(*only),
            several => {
                let mut best = (0, several[0]);
                for &i in several {
                    let score = shared(i, j);
                    if score > best.0 {
                        best = (score, i);
                    }
                }
                // Several to choose from and nothing in common with any: a
                // guess would hand one step another's comment and keys, so
                // it is an add and a remove instead.
                (best.0 > 0).then_some(best.1)
            }
        };
        if let Some(i) = best {
            pair[j] = Some(i);
            taken[i] = true;
        }
    }
    pair
}

/// The array of tables `item`, which `was` was read from, brought to `now`.
/// `src` is `now` as new text.
fn merge_array(item: &mut Item, was: &[toml::Value], now: &[toml::Value], src: &Item) -> Result<(), String> {
    let Item::ArrayOfTables(aot) = item else { unreachable!("the caller matched on it") };
    // Serde keeps a `Vec`'s order and length, so these agree for every type
    // saved here. If they do not, nothing can be paired and the unknown keys
    // cannot be told apart: refuse rather than guess.
    if aot.len() != was.len() {
        return Err("a list of tables is not the list this version read".into());
    }
    let (Item::ArrayOfTables(src), false) = (src, now.is_empty()) else {
        // Nothing left to keep: every step goes, with its comment and the
        // keys this version does not know, which belonged to it.
        *item = renewed(src);
        return Ok(());
    };
    let (m, n) = (was.len(), now.len());
    let pair = pair_up(was, now);

    // Build in `now` order. A paired step is the old table, edited, so its
    // comment, its keys this build does not know and the spelling of its
    // unchanged lines survive. An unpaired old table is dropped, and its
    // comment and unknown keys with it: they belonged to the step removed.
    let mut old: Vec<Option<Table>> = std::mem::take(aot).into_iter().map(Some).collect();
    debug_assert_eq!(old.len(), m);
    let mut built = Vec::with_capacity(n);
    for j in 0..n {
        let src = src.get(j).expect("`src` is `now` written out");
        match (pair[j], &now[j]) {
            (Some(i), toml::Value::Table(nj)) => {
                let toml::Value::Table(wi) = &was[i] else { unreachable!("it paired") };
                let mut table = old[i].take().expect("each old table is paired once");
                guarded(&mut table, wi, |t| merge_table(t, wi, nj, src))?;
                built.push(table);
            }
            _ => {
                let Item::Table(table) = renewed(&Item::Table(src.clone())) else { unreachable!("a table stays one") };
                built.push(table);
            }
        }
    }

    // Positions. toml_edit writes a table where its `position` says, not
    // where it sits in the array (`DocumentMut`'s `Display` sorts every table
    // by position, encode.rs), so reordering the array while the tables keep
    // their parsed positions writes them back in the old order, and the
    // reload reads it as if nothing was saved. Hand the kept tables' own
    // positions out again, in ascending order, to whichever now comes first.
    // A new table has none and takes the one before it. Unchanged order
    // assigns nothing, which keeps the byte identity.
    let kept: Vec<usize> = (0..n).filter(|&j| pair[j].is_some()).collect();
    let positions: Vec<Option<isize>> = kept.iter().map(|&j| built[j].position()).collect();
    if positions.iter().all(Option::is_some) && !positions.windows(2).all(|w| w[0] <= w[1]) {
        let mut slots: Vec<isize> = positions.into_iter().flatten().collect();
        slots.sort_unstable();
        for (&j, slot) in kept.iter().zip(slots) {
            built[j].set_position(Some(slot));
        }
    }
    let mut out = ArrayOfTables::new();
    for table in built {
        out.push(table);
    }
    *item = Item::ArrayOfTables(out);
    Ok(())
}

/// The same as `merge_array`, for `listener = [{ … }, { … }]` written by hand:
/// each step stays an inline table, edited in place, so the keys in it this
/// version does not know are kept. Inline arrays have no positions to sort.
fn merge_inline_array(array: &mut Array, was: &[toml::Value], now: &[toml::Value], src: &Item) -> Result<(), String> {
    if array.len() != was.len() {
        return Err("a list of tables is not the list this version read".into());
    }
    let pair = pair_up(was, now);
    let mut old: Vec<Option<Value>> = array.iter().cloned().map(Some).collect();
    array.clear();
    for j in 0..now.len() {
        match (pair[j], &now[j]) {
            (Some(i), toml::Value::Table(nj)) => {
                let toml::Value::Table(wi) = &was[i] else { unreachable!("it paired") };
                let Some(Value::InlineTable(mut inline)) = old[i].take() else { return Err("a list of tables holds something else".into()) };
                let Item::ArrayOfTables(src) = src else { return Err("a list of tables is not written as one".into()) };
                let src = src.get(j).expect("`src` is `now` written out");
                through_table(&mut inline, |t| guarded(t, wi, |t| merge_table(t, wi, nj, src)))?;
                // Keeps the element's own spacing; `push` would re-space it.
                array.push_formatted(Value::InlineTable(inline));
            }
            _ => {
                let Item::ArrayOfTables(src) = src else { return Err("a list of tables is not written as one".into()) };
                let Item::Table(table) = renewed(&Item::Table(src.get(j).expect("`src` is `now` written out").clone())) else {
                    unreachable!("a table stays one")
                };
                array.push(table.into_inline_table());
            }
        }
    }
    Ok(())
}

/// Change a value in place: only the value, and the key, the spacing and the
/// comment after it stay (as `files-core::config_edit::set` does).
///
/// Only a plain value can be set. Anything holding a table could hold a key
/// this version does not know, and replacing it would delete that key
/// silently, so it is an error here and nothing is written.
fn set(item: &mut Item, new: &Item) -> Result<(), String> {
    fn holds_table(item: &Item) -> bool {
        match item {
            Item::Table(_) | Item::ArrayOfTables(_) => true,
            Item::Value(Value::InlineTable(_)) => true,
            Item::Value(Value::Array(a)) => a.iter().any(|v| holds_table(&Item::Value(v.clone()))),
            _ => false,
        }
    }
    if holds_table(item) {
        return Err("a table in the file is written in a shape this version cannot edit without losing keys".into());
    }
    match (new, &mut *item) {
        (Item::Value(new), Item::Value(old)) => {
            let decor = old.decor().clone();
            *old = new.clone();
            *old.decor_mut() = decor;
        }
        (new, _) => *item = renewed(new),
    }
    Ok(())
}

/// `item` as new text, which is how `toml::to_string_pretty` writes it, with
/// the positions and decor of its tables cleared: a position is one in the
/// document it came from and would send it to the top of this one, and decor
/// would carry that document's blank lines instead of the default one before
/// a header.
fn renewed(item: &Item) -> Item {
    fn table(t: &mut Table) {
        t.set_position(None);
        t.decor_mut().clear();
        for (_, item) in t.iter_mut() {
            plain(item);
        }
    }
    fn plain(item: &mut Item) {
        match item {
            Item::Table(t) => table(t),
            Item::ArrayOfTables(a) => a.iter_mut().for_each(table),
            _ => {}
        }
    }
    let mut item = item.clone();
    plain(&mut item);
    item
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    struct Sample {
        name: String,
        count: u32,
    }

    #[test]
    fn round_trips_through_toml() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.toml");
        let value = Sample { name: "x".into(), count: 3 };
        save(&path, &value).unwrap();
        assert_eq!(load::<Sample>(&path).unwrap(), value);
    }

    #[test]
    fn missing_file_loads_as_nothing_configured() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load::<Sample>(&dir.path().join("no.toml")).unwrap(), Sample::default());
    }

    /// The rule that keeps the data-loss bug from coming back.
    #[test]
    fn an_unparseable_file_is_an_error_not_an_empty_value() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.toml");
        std::fs::write(&path, "not = = toml").unwrap();
        assert!(load::<Sample>(&path).is_err());
    }
    /// Only a file that is *not there* is a first run. `path.exists()` is
    /// false for anything it cannot stat — a directory without search
    /// permission, here — so gating on it read an unreachable file as
    /// "nothing configured", and the next save wrote that over it.
    #[test]
    fn a_file_that_cannot_be_reached_is_an_error_not_a_first_run() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let locked = dir.path().join("locked");
        std::fs::create_dir(&locked).unwrap();
        let path = locked.join("settings.toml");
        std::fs::write(&path, "").unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let reachable = std::fs::metadata(&path).is_ok();
        let result = load::<Sample>(&path);
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
        if reachable {
            eprintln!("HYPRFORGE-SKIP: running with permission to read anything (root?)");
            return;
        }
        assert!(result.is_err(), "an unreachable file read as a first run");
    }

    // ---- Saving edits the file; it does not rewrite it. ----------------------

    use crate::{idle, sunset};
    use std::path::PathBuf;

    /// The owner's real `idle.toml`, captured 2026-12-01 with no secrets.
    /// A byte-for-byte copy of `hyprforge-setup/src/fixtures/owner-idle.toml`:
    /// copied, not `include_str!`'d across crates, because both are published
    /// and a path outside the package breaks `cargo package`. The two must
    /// stay identical.
    const OWNER: &str = include_str!("fixtures/owner-idle.toml");

    /// The same file edited by hand: comments, and the keys a newer build
    /// writes (`inhibit_sleep`, `condition_cmd`, `condition_retry` are real
    /// hypridle 0.1.8 keys) and a `[hyprforge]` table nobody here knows.
    const COMMENTED: &str = include_str!("fixtures/owner-idle-commented.toml");

    fn on_disk(text: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("idle.toml");
        std::fs::write(&path, text).unwrap();
        (dir, path)
    }

    /// Load `before`, change it, save it, and return the file's new text —
    /// after checking that loading it again gives back what was saved. A test
    /// that only checked the text was kept would not catch a merge that kept
    /// the old *value*.
    fn resaved(before: &str, change: impl FnOnce(&mut idle::Settings)) -> String {
        let (_dir, path) = on_disk(before);
        let mut settings: idle::Settings = load(&path).unwrap();
        change(&mut settings);
        save(&path, &settings).unwrap();
        assert_eq!(load::<idle::Settings>(&path).unwrap(), settings, "the file does not hold what was saved");
        std::fs::read_to_string(&path).unwrap()
    }

    /// `(line number, before, after)` for each line that differs, for edits
    /// that keep the line count.
    fn changed_lines<'a>(before: &'a str, after: &'a str) -> Vec<(usize, &'a str, &'a str)> {
        assert_eq!(before.lines().count(), after.lines().count(), "the line count changed:\n{after}");
        before
            .lines()
            .zip(after.lines())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, (a, b))| (i + 1, a, b))
            .collect()
    }

    fn listener(timeout: u32, on_timeout: &str) -> idle::Listener {
        idle::Listener { timeout, on_timeout: on_timeout.into(), ..Default::default() }
    }

    /// The block of `COMMENTED` from `from` up to and including the blank
    /// line after it.
    fn block(from: &str, text: &str) -> String {
        let start = text.find(from).unwrap_or_else(|| panic!("no {from:?}"));
        let end = start + text[start..].find("\n\n").unwrap() + 2;
        text[start..end].to_string()
    }

    #[test]
    fn the_commented_fixture_holds_the_same_settings_as_the_owners_file() {
        // The guard that proves the hand edits added only comments and keys
        // this build does not know.
        let plain: idle::Settings = toml::from_str(OWNER).unwrap();
        let commented: idle::Settings = toml::from_str(COMMENTED).unwrap();
        assert_eq!(plain, commented);
    }

    #[test]
    fn saving_the_owners_idle_toml_unchanged_writes_back_the_same_bytes() {
        assert_eq!(resaved(OWNER, |_| {}), OWNER);
    }

    #[test]
    fn a_file_with_comments_and_keys_this_build_does_not_know_round_trips_byte_for_byte() {
        assert_eq!(resaved(COMMENTED, |_| {}), COMMENTED);
    }

    #[test]
    fn a_save_with_nothing_changed_does_not_replace_the_file() {
        use std::os::unix::fs::MetadataExt;
        let (_dir, path) = on_disk(COMMENTED);
        let before = std::fs::metadata(&path).unwrap().ino();
        let settings: idle::Settings = load(&path).unwrap();
        save(&path, &settings).unwrap();
        // `write_atomic` renames a new file over the old one, so a write
        // shows as a new inode.
        assert_eq!(std::fs::metadata(&path).unwrap().ino(), before);
    }

    #[test]
    fn changing_one_steps_timeout_changes_only_that_line_even_when_another_step_has_the_same_timeout() {
        let after = resaved(OWNER, |s| s.listeners[2].timeout = 240);
        assert_eq!(changed_lines(OWNER, &after), vec![(25, "timeout = 300", "timeout = 240")]);
    }

    #[test]
    fn removing_a_step_takes_its_comment_and_nothing_else() {
        let gone = block("# The Apple keyboard light", COMMENTED);
        let after = resaved(COMMENTED, |s| {
            s.listeners.remove(1);
        });
        assert_eq!(after, COMMENTED.replacen(&gone, "", 1));
    }

    #[test]
    fn a_new_step_goes_after_the_last_step_and_before_a_table_this_build_does_not_know() {
        let new = listener(600, "x");
        let after = resaved(COMMENTED, |s| s.listeners.push(new.clone()));
        let added = "\n[[listener]]\ntimeout = 600\non_timeout = \"x\"\non_resume = \"\"\nignore_inhibit = false\n";
        assert_eq!(after, COMMENTED.replacen("\n[hyprforge]", &format!("{added}\n[hyprforge]"), 1));
        assert!(after.ends_with("# end of file\n"));
    }

    #[test]
    fn a_step_put_back_in_the_middle_is_written_where_it_belongs() {
        let new = listener(77, "middle");
        let after = resaved(COMMENTED, |s| s.listeners.insert(1, new.clone()));
        let at = after.find("on_timeout = \"middle\"").unwrap();
        assert!(after.find("brightnessctl -s set 10").unwrap() < at, "{after}");
        assert!(at < after.find("# The Apple keyboard light").unwrap(), "{after}");
        // Everything else is where it was.
        assert!(after.contains("# Dim the screen first.\n[[listener]]"));
        assert!(after.contains("# The Apple keyboard light, from the sample config.\n[[listener]]"));
    }

    #[test]
    fn reordering_two_steps_moves_them_in_the_file_with_their_comments() {
        // toml_edit writes a table where its `position` says, not where it
        // sits in the array, so a swap that only reorders the array is
        // written back in the old order. `resaved` reloads, which is what
        // catches it.
        let after = resaved(COMMENTED, |s| s.listeners.swap(3, 4));
        let sleep = after.find("# Sleep, but only on battery.").unwrap();
        let screen = after.find("# Screen off.").unwrap();
        assert!(sleep < screen, "{after}");
        // Each block keeps its own unknown keys.
        let condition = after.find("condition_cmd = \"! systemd-ac-power\"").unwrap();
        assert!(sleep < condition && condition < screen, "{after}");
        assert!(after.find("condition_retry = 60").unwrap() < screen);
        assert!(after.ends_with("[hyprforge]\nwritten_by = \"a newer build\"\n\n# end of file\n"), "{after}");
    }

    #[test]
    fn of_two_identical_steps_the_later_block_is_the_one_removed() {
        let twice = "# first\n[[listener]]\ntimeout = 60\non_timeout = \"x\"\n\n# second\n[[listener]]\ntimeout = 60\non_timeout = \"x\"\n";
        let after = resaved(twice, |s| {
            s.listeners.remove(1);
        });
        assert!(after.contains("# first"), "{after}");
        assert!(!after.contains("# second"), "{after}");
        assert_eq!(after.matches("[[listener]]").count(), 1);
    }

    #[test]
    fn a_removal_and_an_edit_in_one_save_each_keep_to_their_own_step() {
        let gone = block("# The Apple keyboard light", COMMENTED);
        let after = resaved(COMMENTED, |s| {
            s.listeners[3].on_resume = "echo back".into();
            s.listeners.remove(1);
        });
        let expected = COMMENTED
            .replacen(&gone, "", 1)
            .replacen("on_resume = \"\"\"hyprctl dispatch 'hl.dsp.dpms({ action = \"on\" })' && brightnessctl -r\"\"\"", "on_resume = \"echo back\"", 1);
        assert_eq!(after, expected);
    }

    #[test]
    fn a_step_replaced_in_place_in_one_save_keeps_the_comment_that_was_there() {
        // The documented ambiguity: a remove and an add in the same gap read
        // as an edit, so the new step inherits the old one's comment and its
        // keys this build does not know.
        let after = resaved(COMMENTED, |s| s.listeners[4] = listener(900, "echo new"));
        assert!(after.contains("# Sleep, but only on battery.\n[[listener]]\ntimeout = 900\non_timeout = \"echo new\""), "{after}");
        assert!(after.contains("condition_cmd = \"! systemd-ac-power\""), "{after}");
        assert!(!after.contains("systemctl suspend"));
    }

    #[test]
    fn removing_every_step_leaves_the_rest_of_the_file() {
        let after = resaved(COMMENTED, |s| s.listeners.clear());
        assert!(!after.contains("[[listener]]"), "{after}");
        for kept in ["# Idle, by hand as well as from Settings.", "[general]", "inhibit_sleep = 3", "[hyprforge]", "# end of file"] {
            assert!(after.contains(kept), "lost {kept:?}:\n{after}");
        }
    }

    #[test]
    fn changing_a_general_command_keeps_the_comment_on_its_line() {
        let after = resaved(COMMENTED, |s| s.general.before_sleep_cmd = "loginctl lock-session && sync".into());
        assert_eq!(
            changed_lines(COMMENTED, &after),
            vec![(
                5,
                "before_sleep_cmd = \"loginctl lock-session\" # lock before the lid closes",
                "before_sleep_cmd = \"loginctl lock-session && sync\" # lock before the lid closes"
            )]
        );
    }

    #[test]
    fn a_hand_written_file_that_leaves_out_defaults_stays_that_short() {
        let minimal = "[[listener]]\ntimeout = 60\non_timeout = \"x\"\n";
        assert_eq!(resaved(minimal, |_| {}), minimal);
    }

    #[test]
    fn a_setting_the_file_left_out_is_added_to_its_own_table() {
        let minimal = "[[listener]]\ntimeout = 60\non_timeout = \"x\"\n";
        let after = resaved(minimal, |s| s.listeners[0].ignore_inhibit = true);
        // Only a *changed* value is written; the defaults the file never
        // spelled out stay out of it.
        assert_eq!(after, format!("{minimal}ignore_inhibit = true\n"));
    }

    #[test]
    fn clearing_an_optional_setting_removes_its_key() {
        let before = "# Night light.\nmax_gamma = 150 # cap\n\n# the evening\n[[profile]]\ntime = \"20:00\"\ntemperature = 4000\ngamma = 1.0\nidentity = false\n";
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("night-light.toml");
        std::fs::write(&path, before).unwrap();
        let mut s: sunset::Settings = load(&path).unwrap();
        assert_eq!(s.max_gamma, Some(150));
        s.max_gamma = None;
        save(&path, &s).unwrap();
        let after = std::fs::read_to_string(&path).unwrap();
        assert!(!after.contains("max_gamma"), "{after}");
        assert!(after.contains("# the evening\n[[profile]]"), "{after}");
        assert_eq!(load::<sunset::Settings>(&path).unwrap().max_gamma, None);
    }

    #[test]
    fn a_key_a_newer_build_wrote_survives_an_older_builds_save() {
        let after = resaved(COMMENTED, |s| s.general.lock_cmd = "hyprlock".into());
        assert!(after.contains("inhibit_sleep = 3"), "{after}");
        assert!(after.contains("condition_cmd = \"! systemd-ac-power\"\ncondition_retry = 60"), "{after}");
        assert!(after.contains("[hyprforge]\nwritten_by = \"a newer build\""), "{after}");
        assert_eq!(changed_lines(COMMENTED, &after), vec![(3, "lock_cmd = \"pidof hyprforge-lock || hyprforge-lock\"", "lock_cmd = \"hyprlock\"")]);
    }

    #[test]
    fn a_known_key_of_the_wrong_type_refuses_the_save_and_leaves_the_file() {
        let bad = COMMENTED.replacen("ignore_inhibit = true", "ignore_inhibit = \"yes\"", 1);
        let (_dir, path) = on_disk(&bad);
        let err = save(&path, &idle::Settings::default()).unwrap_err();
        assert!(matches!(err, StorageError::Parse { .. }), "{err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), bad);
    }

    #[test]
    fn saving_over_a_file_that_will_not_parse_writes_nothing() {
        let (_dir, path) = on_disk("not = = toml");
        assert!(save(&path, &Sample::default()).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not = = toml");
    }

    #[test]
    fn a_first_save_writes_what_it_always_did() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new.toml");
        let settings: idle::Settings = toml::from_str(OWNER).unwrap();
        save(&path, &settings).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), toml::to_string_pretty(&settings).unwrap());
    }

    #[test]
    fn a_hand_written_inline_list_of_steps_still_saves_its_new_value() {
        let inline = "listener = [{ timeout = 60, on_timeout = \"x\" }]\n";
        assert_eq!(resaved(inline, |_| {}), inline);
        let after = resaved(inline, |s| s.listeners[0].timeout = 90);
        assert!(after.contains("90"), "{after}");
    }

    #[test]
    fn a_file_that_cannot_be_reached_is_never_written() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let locked = dir.path().join("locked");
        std::fs::create_dir(&locked).unwrap();
        let path = locked.join("settings.toml");
        std::fs::write(&path, "name = \"kept\"\ncount = 1\n").unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let reachable = std::fs::metadata(&path).is_ok();
        let result = save(&path, &Sample { name: "x".into(), count: 2 });
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
        if reachable {
            eprintln!("HYPRFORGE-SKIP: running with permission to read anything (root?)");
            return;
        }
        assert!(result.is_err(), "an unreachable file was written over");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "name = \"kept\"\ncount = 1\n");
    }

    /// The resource, not just the result: a save reads and parses the file
    /// every time, so a large hand-edited one must stay linear. 8000 steps
    /// are about a megabyte; unchanged, an edit to the last, and a removal
    /// from the middle each have to come back right (the removal is the
    /// slow path of the pairing, and the one a quadratic mistake would hit).
    #[test]
    fn a_megabyte_of_steps_saves_in_linear_time_and_keeps_every_comment() {
        let mut text = String::new();
        for i in 0..8000 {
            text.push_str(&format!("# step {i}\n[[listener]]\ntimeout = {}\non_timeout = \"echo {i} && sleep 1 && echo done\"\non_resume = \"echo back {i}\"\nignore_inhibit = false\n\n", i + 1));
        }
        assert!(text.len() > 900_000, "{}", text.len());
        let started = std::time::Instant::now();
        assert_eq!(resaved(&text, |_| {}), text);
        let after = resaved(&text, |s| {
            s.listeners.remove(4000);
            s.listeners[7998].timeout = 5;
        });
        assert!(!after.contains("# step 4000\n"));
        assert!(after.contains("# step 7999\n[[listener]]\ntimeout = 5\n"));
        assert!(started.elapsed() < std::time::Duration::from_secs(20), "{:?}", started.elapsed());
    }

    #[test]
    fn a_hand_written_inline_list_keeps_the_keys_this_version_does_not_know() {
        let inline = "listener = [{ timeout = 60, on_timeout = \"x\", condition_cmd = \"! systemd-ac-power\" }]\n";
        assert_eq!(resaved(inline, |_| {}), inline);
        let after = resaved(inline, |s| s.listeners[0].timeout = 90);
        assert!(after.contains("condition_cmd = \"! systemd-ac-power\""), "{after}");
        assert!(after.contains("timeout = 90"), "{after}");
        // Still one inline list, not `[[listener]]` blocks.
        assert!(after.starts_with("listener = [{") && !after.contains("[[listener]]"), "{after}");
    }

    #[test]
    fn a_hand_written_inline_list_can_gain_and_lose_steps() {
        let inline = "listener = [{ timeout = 60, on_timeout = \"a\", condition_cmd = \"c\" }, { timeout = 70, on_timeout = \"b\" }]\n";
        let after = resaved(inline, |s| {
            s.listeners.remove(1);
            s.listeners.push(listener(80, "new"));
        });
        assert!(after.contains("condition_cmd = \"c\"") && !after.contains("[[listener]]"), "{after}");
        let emptied = resaved(inline, |s| s.listeners.clear());
        assert!(!emptied.contains("condition_cmd"), "{emptied}");
    }

    #[test]
    fn a_hand_written_inline_general_keeps_the_keys_this_version_does_not_know() {
        let inline = "general = { lock_cmd = \"x\", inhibit_sleep = 3 }\n";
        assert_eq!(resaved(inline, |_| {}), inline);
        let after = resaved(inline, |s| s.general.lock_cmd = "y".into());
        assert!(after.contains("inhibit_sleep = 3") && after.contains("lock_cmd = \"y\""), "{after}");
        assert!(after.starts_with("general = {"), "{after}");
    }

    #[test]
    fn a_merge_that_would_delete_a_key_this_version_does_not_know_is_refused() {
        let mut doc: DocumentMut = "a = 1\nnewer = 2\n\n[t]\nalso = 3\n".parse().unwrap();
        let was: toml::Table = toml::from_str("a = 1\n[t]\n").unwrap();
        // A merge that (wrongly) replaces the table whole.
        let err = guarded(doc.as_table_mut(), &was, |t| {
            t.insert("t", Item::Table(Table::new()));
            Ok(())
        })
        .unwrap_err();
        assert!(err.contains("t.also"), "{err}");
        let err = guarded(doc.as_table_mut(), &was, |t| {
            t.remove("newer");
            Ok(())
        })
        .unwrap_err();
        assert!(err.contains("newer"), "{err}");
    }

    #[test]
    fn a_table_in_a_shape_that_cannot_be_edited_is_never_replaced() {
        let mut item = Item::Value("{ a = 1, newer = 2 }".parse::<Value>().unwrap());
        assert!(set(&mut item, &Item::Value(Value::from(1))).is_err());
        let mut plain = Item::Value(Value::from(1));
        assert!(set(&mut plain, &Item::Value(Value::from(2))).is_ok());
    }

    #[test]
    fn removing_a_step_and_editing_the_next_one_keeps_the_edited_steps_own_keys() {
        // Step 3 ("# Screen off.") goes and step 4 ("# Sleep, but only on
        // battery.", with `condition_cmd`) changes. The edited step must not
        // take the removed one's place: dropping its `condition_cmd` would
        // make hypridle suspend on mains power.
        let after = resaved(COMMENTED, |s| {
            s.listeners[4].on_resume = "echo back".into();
            s.listeners.remove(3);
        });
        assert!(!after.contains("# Screen off."), "{after}");
        assert!(!after.contains("hl.dsp.dpms({ action = \"off\" })"), "{after}");
        assert!(
            after.contains("# Sleep, but only on battery.\n[[listener]]\ntimeout = 1800\non_timeout = \"systemctl suspend\"\non_resume = \"echo back\"\nignore_inhibit = false\ncondition_cmd = \"! systemd-ac-power\"\ncondition_retry = 60\n"),
            "{after}"
        );
    }

    #[test]
    fn removing_the_first_of_three_and_editing_the_second_keeps_the_seconds_comment() {
        let three = "# a\n[[listener]]\ntimeout = 10\non_timeout = \"a\"\n\n# b\n[[listener]]\ntimeout = 20\non_timeout = \"b\"\nextra = 1\n\n# c\n[[listener]]\ntimeout = 30\non_timeout = \"c\"\n";
        let after = resaved(three, |s| {
            s.listeners[1].on_resume = "r".into();
            s.listeners.remove(0);
        });
        assert!(!after.contains("# a"), "{after}");
        assert!(after.contains("# b\n[[listener]]\ntimeout = 20\non_timeout = \"b\"\nextra = 1\n") && after.contains("on_resume = \"r\""), "{after}");
    }

    #[test]
    fn removing_two_adjacent_steps_and_editing_the_one_after_them_keeps_that_steps_keys() {
        let after = resaved(COMMENTED, |s| {
            s.listeners[4].on_resume = "echo back".into();
            s.listeners.drain(2..4);
        });
        assert!(!after.contains("# Screen off.") && !after.contains("five minutes"), "{after}");
        assert!(after.contains("# Sleep, but only on battery.\n[[listener]]") && after.contains("condition_cmd = \"! systemd-ac-power\""), "{after}");
    }

    #[test]
    fn an_edit_that_changes_every_known_field_of_the_only_candidate_still_inherits() {
        let after = resaved(COMMENTED, |s| s.listeners[4] = listener(900, "echo new"));
        assert!(after.contains("# Sleep, but only on battery.\n[[listener]]\ntimeout = 900"), "{after}");
        assert!(after.contains("condition_cmd = \"! systemd-ac-power\""), "{after}");
    }

    #[test]
    fn a_new_step_that_shares_nothing_with_several_old_ones_inherits_from_none_of_them() {
        // Two removed and one added in the same gap: nothing says which it
        // replaces, so it is new and both go, with their comments.
        let after = resaved(COMMENTED, |s| {
            s.listeners.splice(3..5, [idle::Listener { timeout: 999, on_timeout: "echo fresh".into(), on_resume: "x".into(), ignore_inhibit: true }]);
        });
        assert!(!after.contains("# Screen off.") && !after.contains("# Sleep, but only on battery.") && !after.contains("condition_cmd"), "{after}");
        assert!(after.contains("timeout = 999"), "{after}");
    }

    // ---- Saving through a link, and over a mode. ------------------------------

    use std::os::unix::fs::symlink;

    fn is_link(path: &Path) -> bool {
        std::fs::symlink_metadata(path).unwrap().file_type().is_symlink()
    }

    fn changed(settings: &mut idle::Settings) {
        settings.general.lock_cmd = "hyprlock".into();
    }

    #[test]
    fn a_save_through_a_symlink_leaves_the_link_a_link_and_changes_the_target() {
        let dir = tempfile::tempdir().unwrap();
        let (real, link) = (dir.path().join("dotfiles-idle.toml"), dir.path().join("idle.toml"));
        std::fs::write(&real, COMMENTED).unwrap();
        symlink(&real, &link).unwrap();
        let mut settings: idle::Settings = load(&link).unwrap();
        changed(&mut settings);
        save(&link, &settings).unwrap();
        assert!(is_link(&link));
        assert_eq!(std::fs::read_link(&link).unwrap(), real);
        let text = std::fs::read_to_string(&real).unwrap();
        assert!(text.contains("lock_cmd = \"hyprlock\"") && text.contains("# Dim the screen first."), "{text}");
    }

    #[test]
    fn a_save_through_a_chain_of_two_links_changes_the_file_at_the_end() {
        let dir = tempfile::tempdir().unwrap();
        let (real, middle, link) = (dir.path().join("real.toml"), dir.path().join("middle.toml"), dir.path().join("idle.toml"));
        std::fs::write(&real, COMMENTED).unwrap();
        symlink(&real, &middle).unwrap();
        symlink(&middle, &link).unwrap();
        let mut settings: idle::Settings = load(&link).unwrap();
        changed(&mut settings);
        save(&link, &settings).unwrap();
        assert!(is_link(&link) && is_link(&middle));
        assert!(std::fs::read_to_string(&real).unwrap().contains("lock_cmd = \"hyprlock\""));
    }

    #[test]
    fn a_relative_link_target_resolves_against_the_links_own_directory() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("dotfiles")).unwrap();
        std::fs::create_dir_all(dir.path().join("config")).unwrap();
        let real = dir.path().join("dotfiles/idle.toml");
        std::fs::write(&real, COMMENTED).unwrap();
        let link = dir.path().join("config/idle.toml");
        symlink("../dotfiles/idle.toml", &link).unwrap();
        let mut settings: idle::Settings = load(&link).unwrap();
        changed(&mut settings);
        save(&link, &settings).unwrap();
        assert!(is_link(&link));
        assert!(std::fs::read_to_string(&real).unwrap().contains("lock_cmd = \"hyprlock\""));
    }

    #[test]
    fn a_loop_of_links_is_refused_and_nothing_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.toml"), dir.path().join("b.toml"));
        symlink("b.toml", &a).unwrap();
        symlink("a.toml", &b).unwrap();
        let err = save(&a, &Sample::default()).unwrap_err();
        assert!(err.to_string().contains("a.toml"), "{err}");
        assert!(is_link(&a) && is_link(&b));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn a_link_to_a_file_that_is_not_there_yet_is_a_first_save_into_its_directory() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("dotfiles")).unwrap();
        let link = dir.path().join("idle.toml");
        symlink("dotfiles/idle.toml", &link).unwrap();
        let settings = idle::Settings { listeners: vec![listener(60, "x")], ..Default::default() };
        save(&link, &settings).unwrap();
        assert!(is_link(&link));
        assert_eq!(load::<idle::Settings>(&dir.path().join("dotfiles/idle.toml")).unwrap(), settings);
    }

    #[test]
    fn a_link_to_a_directory_that_is_not_there_is_refused_and_creates_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("idle.toml");
        symlink("missing/idle.toml", &link).unwrap();
        assert!(save(&link, &idle::Settings::default()).is_err());
        assert!(!dir.path().join("missing").exists());
        assert!(is_link(&link));
    }

    #[test]
    fn a_save_keeps_the_mode_a_file_already_had() {
        use std::os::unix::fs::PermissionsExt;
        let (_dir, path) = on_disk(COMMENTED);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let mut settings: idle::Settings = load(&path).unwrap();
        changed(&mut settings);
        save(&path, &settings).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("hyprlock"));
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o7777, 0o600);
    }

    #[test]
    fn a_save_with_nothing_changed_through_a_link_does_not_replace_the_target() {
        use std::os::unix::fs::MetadataExt;
        let dir = tempfile::tempdir().unwrap();
        let (real, link) = (dir.path().join("real.toml"), dir.path().join("idle.toml"));
        std::fs::write(&real, COMMENTED).unwrap();
        symlink(&real, &link).unwrap();
        let before = std::fs::metadata(&real).unwrap().ino();
        let settings: idle::Settings = load(&link).unwrap();
        save(&link, &settings).unwrap();
        assert_eq!(std::fs::metadata(&real).unwrap().ino(), before);
        assert!(is_link(&link));
    }
}
