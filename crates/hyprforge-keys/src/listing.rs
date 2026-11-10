//! An app's key bindings described for someone else to edit.
//!
//! The Settings app has a Keyboard page for the suite's own apps, and it
//! cannot link against them: Media's actions live in Media, and a settings
//! app that needed every app installed to build would break the rule that
//! each component runs alone. So each app describes itself —
//! `hyprforge-media --list-keys` prints a [`Listing`] — and Settings asks
//! whichever apps are installed. An app that is not installed simply has
//! no section, and what Settings shows is what the installed version
//! actually binds, never a copy of a table that has moved on since.
//!
//! The format is lines of tab-separated fields, versioned on its first
//! line, because this crate has no dependencies and a reader of four line
//! kinds does not need one:
//!
//! ```text
//! hyprforge-keys-listing → 1
//! app → Media
//! config → /home/you/.config/hyprforge/media-config.toml
//! bare → bindable
//! action → next → Next picture → Right → Space
//! ```
//!
//! (each → is one tab).
//!
//! An `action` line is its id, its label and then each default binding.
//! A field may hold anything but a tab or a line break, which no id,
//! label, path or binding here contains; [`Listing::render`] refuses to
//! write one that does rather than producing a line that reads back as
//! something else.

use crate::keymap::{BareKeys, Bindable};
use std::fmt;

const MAGIC: &str = "hyprforge-keys-listing";
const VERSION: &str = "1";

/// One app's actions, the file its `[keys]` live in, and whether bare
/// letters may be bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    /// The app's name as a person knows it — "Files", "Media".
    pub app: String,
    /// Where its `[keys]` table is.
    pub config: String,
    pub bare: BareKeys,
    pub actions: Vec<ListedAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedAction {
    /// The id `[keys]` names — part of the file format.
    pub id: String,
    pub label: String,
    /// The shipped bindings, in [`crate::Combo::parse`]'s syntax.
    pub defaults: Vec<String>,
}

/// Why a listing could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingError(pub String);

impl fmt::Display for ListingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Listing {
    /// An app's listing, from its [`Bindable`] actions and a label for
    /// each.
    pub fn of<A: Bindable>(app: &str, config: &str, bare: BareKeys, label: impl Fn(A) -> &'static str) -> Listing {
        Listing {
            app: app.to_string(),
            config: config.to_string(),
            bare,
            actions: A::all()
                .into_iter()
                .map(|a| ListedAction {
                    id: a.id().to_string(),
                    label: label(a).to_string(),
                    defaults: a.default_keys().iter().map(|k| k.to_string()).collect(),
                })
                .collect(),
        }
    }

    /// The text `--list-keys` prints. `Err` names the first field that
    /// holds a tab or a line break, which the format cannot carry.
    pub fn render(&self) -> Result<String, ListingError> {
        fn check(field: &str) -> Result<&str, ListingError> {
            if field.contains(['\t', '\n', '\r']) {
                Err(ListingError(format!("{field:?} holds a tab or a line break")))
            } else {
                Ok(field)
            }
        }
        let mut out = format!("{MAGIC}\t{VERSION}\n");
        out.push_str(&format!("app\t{}\n", check(&self.app)?));
        out.push_str(&format!("config\t{}\n", check(&self.config)?));
        let bare = match self.bare {
            BareKeys::ReservedForTyping => "reserved",
            BareKeys::Bindable => "bindable",
        };
        out.push_str(&format!("bare\t{bare}\n"));
        for a in &self.actions {
            let mut line = format!("action\t{}\t{}", check(&a.id)?, check(&a.label)?);
            for d in &a.defaults {
                line.push('\t');
                line.push_str(check(d)?);
            }
            out.push_str(&line);
            out.push('\n');
        }
        Ok(out)
    }

    /// Reads what [`Listing::render`] wrote. A line of a kind this
    /// version does not know is skipped, so a newer app can add one
    /// without an older Settings refusing the rest; a different version
    /// on the first line is refused, because then nothing is known.
    pub fn parse(text: &str) -> Result<Listing, ListingError> {
        let mut lines = text.lines();
        match lines.next().map(|l| l.split('\t').collect::<Vec<_>>()) {
            Some(head) if head == [MAGIC, VERSION] => {}
            Some(head) if head.first() == Some(&MAGIC) => {
                return Err(ListingError(format!("a key listing of version {:?}, not {VERSION}", head.get(1))));
            }
            _ => return Err(ListingError("not a key listing".into())),
        }
        let (mut app, mut config, mut bare) = (None, None, None);
        let mut actions = Vec::new();
        for line in lines {
            let fields: Vec<&str> = line.split('\t').collect();
            match fields.as_slice() {
                ["app", name] => app = Some(name.to_string()),
                ["config", path] => config = Some(path.to_string()),
                ["bare", "reserved"] => bare = Some(BareKeys::ReservedForTyping),
                ["bare", "bindable"] => bare = Some(BareKeys::Bindable),
                ["action", id, label, defaults @ ..] => actions.push(ListedAction {
                    id: id.to_string(),
                    label: label.to_string(),
                    defaults: defaults.iter().map(|d| d.to_string()).collect(),
                }),
                _ => {}
            }
        }
        let missing = |what: &str| ListingError(format!("the listing names no {what}"));
        Ok(Listing {
            app: app.ok_or_else(|| missing("app"))?,
            config: config.ok_or_else(|| missing("config file"))?,
            bare: bare.ok_or_else(|| missing("rule for bare keys"))?,
            actions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
    enum Act {
        Next,
        Quit,
    }

    impl Bindable for Act {
        fn all() -> Vec<Self> {
            vec![Act::Next, Act::Quit]
        }
        fn id(self) -> &'static str {
            match self {
                Act::Next => "next",
                Act::Quit => "quit",
            }
        }
        fn default_keys(self) -> &'static [&'static str] {
            match self {
                Act::Next => &["Right", "Space"],
                Act::Quit => &[],
            }
        }
    }

    fn label(a: Act) -> &'static str {
        match a {
            Act::Next => "Next picture",
            Act::Quit => "Quit",
        }
    }

    #[test]
    fn a_listing_reads_back_as_itself() {
        let listing = Listing::of("Media", "/c/media-config.toml", BareKeys::Bindable, label);
        let text = listing.render().unwrap();
        assert_eq!(Listing::parse(&text).unwrap(), listing);
        assert!(text.contains("action\tnext\tNext picture\tRight\tSpace\n"), "{text}");
        assert!(text.contains("action\tquit\tQuit\n"), "an unbound action still lists");
    }

    #[test]
    fn a_line_of_an_unknown_kind_is_skipped_and_another_version_refused() {
        let text = format!("{MAGIC}\t1\napp\tMedia\nconfig\t/c\nbare\treserved\nicon\tx\naction\tnext\tNext\tRight\n");
        assert_eq!(Listing::parse(&text).unwrap().actions.len(), 1);
        assert!(Listing::parse(&format!("{MAGIC}\t2\n")).is_err());
        assert!(Listing::parse("Usage: hyprforge-media [FILE]").is_err(), "an older app's --help is not a listing");
    }

    #[test]
    fn a_field_the_format_cannot_carry_is_refused_not_written() {
        let mut listing = Listing::of("Media", "/c", BareKeys::Bindable, label);
        listing.actions[0].label = "Next\tpicture".into();
        assert!(listing.render().is_err());
    }
}
