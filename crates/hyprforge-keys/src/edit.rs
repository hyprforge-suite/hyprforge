//! Changing one entry of a config file's `[keys]` table without rewriting
//! the file. Behind the `edit` feature, the one part of this crate with a
//! dependency (`toml_edit`).
//!
//! The files are hand-written and shared with the person: an app reads
//! them, Files' Preferences and Settings' Keyboard page each change one
//! line at a time. So an edit goes through `toml_edit`, which keeps every
//! comment, blank line and spelling it was not asked to touch, and the
//! three rules from the 37 binds this suite once lost hold here too:
//!
//! - **A file that will not parse is never written** — [`set_keys`]
//!   refuses with [`EditError::Unparseable`] until the person fixes it.
//! - **A missing file is first run.** Editing `""` makes the table; the
//!   caller puts a line on top saying what wrote it ([`header`]).
//! - **Read at the moment of the edit**, by the caller, so a change made
//!   in an editor meanwhile is edited too rather than reverted.
//!
//! The values are written as Files' `config_edit` writes them — one
//! binding as a string, several as an array — so the two writers of one
//! format agree on what it looks like.

use crate::combo::Combo;
use std::collections::BTreeMap;
use toml_edit::{Array, DocumentMut, Item, Table, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    /// The file is not TOML. Nothing is written.
    Unparseable(String),
    /// `keys` is something other than a table — `keys = 3`. Overwriting it
    /// would destroy what the person meant.
    NotATable,
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::Unparseable(why) => write!(f, "it isn't valid TOML, so it won't be written until it is fixed: {why}"),
            EditError::NotATable => f.write_str("its `keys` is something other than a table, so it was left alone"),
        }
    }
}

/// The first lines of a file an edit had to create, naming who wrote it.
pub fn header(app: &str) -> String {
    let whose = if app.ends_with('s') { format!("{app}'") } else { format!("{app}'s") };
    format!(
        "# {whose} own settings. Settings' Keyboard page writes [keys] here one line\n\
         # at a time, and the file is yours to edit too: comments and anything\n\
         # you add are kept.\n"
    )
}

/// `text` with `[keys] <id>` set to `keys`, or removed with `None` — which
/// puts the action back on its shipped keys. `Some(&[])` leaves it
/// unbound, which is different and is written as `[]`.
pub fn set_keys(text: &str, id: &str, keys: Option<&[Combo]>) -> Result<String, EditError> {
    let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| EditError::Unparseable(e.to_string()))?;
    let item = doc.entry("keys").or_insert_with(|| Item::Table(Table::new()));
    if let Item::Value(Value::InlineTable(inline)) = item {
        let table = std::mem::take(inline).into_table();
        *item = Item::Table(table);
    }
    let Item::Table(table) = item else { return Err(EditError::NotATable) };
    match keys {
        None => {
            table.remove(id);
        }
        Some(keys) => {
            let value = match keys {
                [one] => Value::from(one.to_string()),
                many => Value::Array(many.iter().map(|k| k.to_string()).collect::<Array>()),
            };
            match table.get_mut(id) {
                // Keeps the comment above the line and the one after it.
                Some(Item::Value(old)) => {
                    let decor = old.decor().clone();
                    *old = value;
                    *old.decor_mut() = decor;
                }
                _ => {
                    table.insert(id, Item::Value(value));
                }
            }
        }
    }
    Ok(doc.to_string())
}

/// What `[keys]` says, id by id, each entry's bindings as written. Empty
/// for a file with no `[keys]`. An entry that is neither a string nor a
/// list of strings is left out: the app reports it when it loads.
pub fn overrides(text: &str) -> Result<BTreeMap<String, Vec<String>>, EditError> {
    let doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| EditError::Unparseable(e.to_string()))?;
    let Some(keys) = doc.get("keys") else { return Ok(BTreeMap::new()) };
    let Some(table) = keys.as_table_like() else { return Err(EditError::NotATable) };
    let mut out = BTreeMap::new();
    for (id, item) in table.iter() {
        let bindings = match item.as_value() {
            Some(Value::String(s)) => Some(vec![s.value().clone()]),
            Some(Value::Array(a)) => a.iter().map(|v| v.as_str().map(str::to_string)).collect(),
            _ => None,
        };
        if let Some(bindings) = bindings {
            out.insert(id.to_string(), bindings);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn combos(list: &[&str]) -> Vec<Combo> {
        list.iter().map(|k| Combo::parse(k).unwrap()).collect()
    }

    #[test]
    fn rebinding_one_action_keeps_every_comment_and_every_other_line() {
        let text = "# tuned over a year\n[keys]\n# the one I keep hitting\nnext = \"Right\" # mine\nquit = \"Q\"\n\n[slideshow]\ninterval = 4\n";
        let out = set_keys(text, "next", Some(&combos(&["L", "Ctrl+Right"]))).unwrap();
        assert_eq!(
            out,
            "# tuned over a year\n[keys]\n# the one I keep hitting\nnext = [\"L\", \"Ctrl+Right\"] # mine\nquit = \"Q\"\n\n[slideshow]\ninterval = 4\n"
        );
    }

    #[test]
    fn a_missing_file_gets_a_keys_table_and_resetting_removes_the_line() {
        let out = set_keys("", "next", Some(&combos(&["L"]))).unwrap();
        assert_eq!(overrides(&out).unwrap()["next"], ["L"]);
        let back = set_keys(&out, "next", None).unwrap();
        assert!(overrides(&back).unwrap().is_empty());
        let unbound = set_keys(&out, "next", Some(&[])).unwrap();
        assert_eq!(overrides(&unbound).unwrap()["next"], Vec::<String>::new(), "unbound is not reset");
    }

    #[test]
    fn the_header_names_the_app_in_good_english() {
        assert!(header("Files").starts_with("# Files' own"));
        assert!(header("Media").starts_with("# Media's own"));
    }

    #[test]
    fn a_file_that_will_not_parse_is_refused() {
        assert!(matches!(set_keys("[keys\nnext = ", "next", None), Err(EditError::Unparseable(_))));
        assert!(matches!(set_keys("keys = 3\n", "next", None), Err(EditError::NotATable)));
        assert!(overrides("[keys\n").is_err());
    }

    #[test]
    fn overrides_reads_a_string_and_a_list_and_skips_what_is_neither() {
        let o = overrides("[keys]\na = \"X\"\nb = [\"Y\", \"Z\"]\nc = 3\n").unwrap();
        assert_eq!(o["a"], ["X"]);
        assert_eq!(o["b"], ["Y", "Z"]);
        assert!(!o.contains_key("c"));
    }
}
