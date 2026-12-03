//! Selection, and the labels that group what can be selected.
//!
//! Moved here from Files when Settings adopted the same design. These
//! are the pieces that carry the suite's one colour rule — purple means
//! *selected*, and nothing else is ever purple — so there must be exactly
//! one copy of each.

use crate::density::{self, Density};
use crate::theme::{self, surface, FontScale};
use iced::widget::{button, Text};
use iced::{Background, Border};

/// A clickable row's look: the accent when selected, a plain elevation
/// step when merely hovered, nothing otherwise.
///
/// Hover must never share the selected colour: a row the pointer happens
/// to be over looking like the one you picked makes "is this selected?"
/// ambiguous the instant the mouse moves.
/// `tests::only_the_selected_row_ever_uses_the_accent_colour` pins
/// this.
///
/// One function for every list of rows — Files' sidebar, its entry list,
/// its application chooser, and Settings' sidebar — because it is one
/// rule, and two copies of "purple means selected" is two places for it
/// to stop being true.
pub fn selectable_row_style(
    theme: &iced::Theme,
    status: button::Status,
    selected: bool,
) -> button::Style {
    let palette = theme.extended_palette();
    let background = if selected {
        Some(Background::Color(palette.primary.weak.color))
    } else {
        match status {
            button::Status::Hovered => Some(Background::Color(surface::row())),
            _ => None,
        }
    };
    button::Style {
        background,
        text_color: theme::text(),
        // The design's 6px inner radius, taken from the Theme — see
        // `density::inner_radius`'s doc.
        border: Border { radius: density::inner_radius().into(), ..Border::default() },
        ..button::Style::default()
    }
}

/// Which of the theme's roles a mark, a chip or a hero card is drawn in.
///
/// A closed set of *roles* rather than a colour, so nothing drawn with it
/// can pick a colour outside the theme. `Accent` is selection; `Info`,
/// `Success`, `Warning` and `Error` are state; `Dim` is neither.
///
/// Files' sidebar borrows the state roles for *identity* — `Warning` on
/// the Pictures row does not mean anything is wrong — which is a real
/// cost worth naming. It is defensible there because a sidebar place
/// carries no state for the colour to be confused with; the same trick
/// on a row that *does* carry state would be a mistake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Accent,
    Info,
    Success,
    Warning,
    Error,
    Dim,
}

impl Tint {
    /// Resolves to the live theme's colour for this role.
    pub fn color(self) -> hyprforge_look::Color {
        let t = theme::active();
        match self {
            Tint::Accent => t.accent,
            Tint::Info => t.info,
            Tint::Success => t.success,
            Tint::Warning => t.warning,
            Tint::Error => t.error,
            Tint::Dim => t.surfaces.text_dim,
        }
    }

    /// [`Tint::color`], ready for iced.
    pub fn iced(self) -> iced::Color {
        crate::color::to_iced(self.color())
    }
}

/// `title` in capitals with a thin space between the letters.
///
/// iced has no letter-spacing, and the design's heading depends on it:
/// small uppercase text without it reads as a cramped word rather than
/// as a label. Inserting U+2009 THIN SPACE between characters is the
/// approximation available — coarser than real tracking, but it buys
/// most of the effect for a heading that is never more than two words.
pub fn spaced_caps(title: &str) -> String {
    title
        .to_uppercase()
        .chars()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\u{2009}")
}

/// A group's heading in a sidebar or above a stack of rows — `PLACES`,
/// `HYPRLAND`, `BORDERS & FOCUS`.
///
/// Small and dim, because a heading is a signpost rather than something
/// to read: findable when looked for, invisible when not.
///
/// In Comfortable it is not a signpost but a heading: the title as
/// written, 14 regular weight, in the dim colour (the owner's answer of
/// 2026-12-02: the row labels under it are the words, this only names the
/// group). Spaced capitals are the Compact look and [`spaced_caps`] itself
/// is unchanged.
pub fn section_label<'a>(title: &str, scale: FontScale) -> Text<'a> {
    match density::active() {
        Density::Compact => super::meta_text(section_label_content(Density::Compact, title), density::SECTION_LABEL_BASE, scale),
        Density::Comfortable => super::meta_text(section_label_content(Density::Comfortable, title), density::VALUE_TEXT_BASE, scale),
    }
}

/// What a section label says: shouted and spaced in Compact, as written
/// in Comfortable. Apart from the widget so a test can read it.
fn section_label_content(density: Density, title: &str) -> String {
    match density {
        Density::Compact => spaced_caps(title),
        Density::Comfortable => title.to_string(),
    }
}

/// [`section_label`] as a heading above a Comfortable list: the label,
/// indented to sit level with the row labels beneath it — one
/// [`density::row_gutter`] and a row's own 4px padding in from the list's
/// left edge, which is 4 further in than a page's title.
///
/// A separate function because a `Text` has no padding to carry that
/// indent, and `section_label` has always returned one. Compact has no
/// gutter and no padding: this is `section_label` there.
pub fn section_heading<'a, Message: 'a>(title: &str, scale: FontScale) -> iced::Element<'a, Message> {
    let indent = match density::active() {
        Density::Compact => 0.0,
        Density::Comfortable => density::row_gutter(scale) + scale.apply(4.0),
    };
    iced::widget::container(section_label(title, scale))
        .padding(iced::Padding { left: indent, ..iced::Padding::ZERO })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The design reserves purple for exactly one meaning: the current
    /// selection. This pins that the accent (`palette.primary.weak`,
    /// what `selectable_row_style` selects on) never appears for any
    /// non-selected status, hover included.
    #[test]
    fn only_the_selected_row_ever_uses_the_accent_colour() {
        let theme = theme::app_theme();
        let accent_bg = theme.extended_palette().primary.weak.color;

        let selected = selectable_row_style(&theme, button::Status::Active, true);
        assert_eq!(selected.background, Some(Background::Color(accent_bg)));

        for status in [
            button::Status::Active,
            button::Status::Hovered,
            button::Status::Pressed,
            button::Status::Disabled,
        ] {
            let unselected = selectable_row_style(&theme, status, false);
            assert_ne!(
                unselected.background,
                Some(Background::Color(accent_bg)),
                "a non-selected row must never render the accent colour ({status:?})"
            );
        }
    }

    /// Hover has to be visibly different from *both* "plain" and
    /// "selected" — a hover that read the same as selection would make a
    /// row the user is merely pointing at look like one they picked.
    #[test]
    fn hover_is_a_distinct_elevation_from_both_plain_and_selected() {
        let theme = theme::app_theme();
        let plain = selectable_row_style(&theme, button::Status::Active, false);
        let hovered = selectable_row_style(&theme, button::Status::Hovered, false);
        let selected = selectable_row_style(&theme, button::Status::Active, true);
        assert_ne!(plain.background, hovered.background);
        assert_ne!(hovered.background, selected.background);
    }

    /// The selected fill derives from the accent, never from a state
    /// colour — the mockup's rule that purple is selection and
    /// cyan/green/orange/red are state only.
    #[test]
    fn a_state_colour_is_never_used_for_selection() {
        let theme = theme::app_theme();
        let Some(Background::Color(selected)) =
            selectable_row_style(&theme, button::Status::Active, true).background
        else {
            panic!("a selected row has a fill");
        };
        for state in [Tint::Info, Tint::Success, Tint::Warning, Tint::Error] {
            let c = state.iced();
            assert_ne!(
                (selected.r, selected.g, selected.b),
                (c.r, c.g, c.b),
                "selection drawn in {state:?}"
            );
        }
    }

    /// Every role is a different colour, or a chip in one could not be
    /// told from a chip in another.
    #[test]
    fn every_tint_is_its_own_colour() {
        let all = [Tint::Accent, Tint::Info, Tint::Success, Tint::Warning, Tint::Error, Tint::Dim];
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a.color(), b.color(), "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn a_heading_is_capitals_with_thin_spaces_between_the_letters() {
        assert_eq!(spaced_caps("Wi-Fi"), "W\u{2009}I\u{2009}-\u{2009}F\u{2009}I");
        assert_eq!(spaced_caps(""), "");
    }

    /// Compact keeps the shouted, spaced heading Files and procman draw;
    /// Comfortable writes the title as it was given.
    #[test]
    fn a_comfortable_section_label_is_sentence_case_and_a_compact_one_is_spaced_caps() {
        assert_eq!(section_label_content(Density::Compact, "Sleep and hibernate"), spaced_caps("Sleep and hibernate"));
        assert!(section_label_content(Density::Compact, "Places").contains('\u{2009}'));
        assert_eq!(section_label_content(Density::Comfortable, "Sleep and hibernate"), "Sleep and hibernate");
        // And the widget draws the difference: 14px semibold text is
        // taller ink than 11.05px capitals.
        let height = |density| {
            density::testing::with(density, || {
                let label: iced::Element<'_, ()> = section_label("Places", FontScale::default()).into();
                crate::widgets::testing::ink_box(&crate::widgets::testing::ink(label, 200, 40))
                    .expect("the rig drew nothing")
                    .height
            })
        };
        assert!(height(Density::Comfortable) > height(Density::Compact));
    }

    /// The owner's answer of 2026-12-02: a Comfortable heading names a
    /// group and is not the words under it, so it is regular weight and in
    /// the dim colour — not semibold in the text colour it was.
    #[test]
    fn a_comfortable_section_label_is_regular_weight_in_the_dim_colour() {
        use crate::widgets::testing::ink;
        let label = |element: iced::Element<'static, ()>| ink(element, 240, 40);
        // Coverage summed over the three colour channels, and the brightest
        // red: what the drawing weighs and how light its lightest pixel is.
        let weigh = |p: &tiny_skia::Pixmap| p.data().chunks_exact(4).map(|px| u64::from(px[0]) + u64::from(px[1]) + u64::from(px[2])).sum::<u64>();
        let brightest = |p: &tiny_skia::Pixmap| p.data().chunks_exact(4).map(|px| px[2]).max().unwrap_or(0);
        density::testing::with(Density::Comfortable, || {
            let drawn = label(section_label("Sleep and hibernate", FontScale::default()).into());
            let semibold = label(
                super::super::scaled_text("Sleep and hibernate", density::VALUE_TEXT_BASE, FontScale::default())
                    .font(iced::Font { weight: iced::font::Weight::Semibold, ..iced::Font::DEFAULT })
                    .color(theme::text_dim())
                    .into(),
            );
            let dim = crate::color::to_iced(hyprforge_look::Color { a: 255, ..theme::active().surfaces.text_dim });
            assert!(
                u32::from(brightest(&drawn)) <= (dim.r * 255.0).round() as u32 + 1,
                "its brightest pixel is the dim colour's, not the text colour's: {}",
                brightest(&drawn)
            );
            assert!(brightest(&drawn) > 0, "the rig drew nothing");
            assert!(weigh(&drawn) < weigh(&semibold), "regular weight is lighter than semibold: {} vs {}", weigh(&drawn), weigh(&semibold));
        });
    }
}
