//! Row/header/type-ramp sizing every Hyprforge app shares, derived from
//! font metrics rather than copied out of a mockup as pixel constants.
//!
//! Files' design came first and moved here when Settings adopted the
//! same one, so the two draw a row, a bar and a corner the same size.
//! What only Files needs — the grid, its menus, its sidebar — stayed in
//! `hyprforge-files-core`.
//!
//! The design specifies a 40px header, 28px rows, a 15px type ramp and a
//! 6px-inner/12px-outer radius pair — but those numbers are only true at
//! the theme's default text size and 100% [`FontScale`]. Pillar 7 puts
//! font scaling in the shared layer for exactly this reason: a `28.0`
//! literal for row height clips its own text the moment someone raises
//! the scale past 1.0, because the text grows and the row does not. So
//! every design pixel value here is stored as its *ratio* to
//! [`BASE_TEXT_SIZE`] at identity scale.
//!
//! Two different things come out of that ratio, deliberately kept apart:
//!
//! - A **text size** ([`ROW_TEXT_BASE`], [`META_TEXT_BASE`]) is left
//!   unscaled and handed to [`crate::widgets::scaled_text`] (or
//!   [`meta_text`](crate::widgets::meta_text)) the same way
//!   [`BASE_TEXT_SIZE`] itself already is everywhere else in this crate
//!   — applying `FontScale` a second time here would compound it rather
//!   than replace it, the exact mistake [`FontScale::apply`]'s own doc
//!   warns against.
//! - A **layout dimension** ([`row_height`], [`bar_height`]) is a
//!   function that returns the final, already-scaled pixel value,
//!   because a container's `Length::Fixed` needs a concrete number, not
//!   something a widget will scale for it later.
//!
//! At 100% the numbers below reproduce the design's own values exactly
//! (pinned in the tests); above 100% the row, the header and the text
//! inside them grow together instead of the text alone overflowing a row
//! that stayed put.
//!
//! Radii take the same "ratio, not constant" shape but from
//! [`hyprforge_look::Theme::rounding`] instead of text size: the design's
//! outer/inner pair is preserved as a *relationship* (inner is exactly
//! half the outer) rather than as two independent magic numbers, so a
//! user who changes Hyprland's own `decoration:rounding` gets an inner
//! radius that stays visibly tighter than the outer one instead of one
//! that quietly drifts to match or overtake it.

use crate::theme::{self, FontScale, BASE_TEXT_SIZE};

// --- which density this process draws at ------------------------------------

/// How generously this process draws the shared widgets.
///
/// Every size in this module and every widget that reads one answers to
/// it. [`Density::Compact`] is what Files, Media and the process manager
/// have always drawn, and it is what a process gets without asking:
/// nothing here changes a pixel for an app that never calls [`init`].
/// [`Density::Comfortable`] is the Settings app's larger look — 36px
/// controls, 64px rows, 15px row text.
///
/// A choice of the whole process and not an argument, for the reason
/// `theme::init` gives: there is one window per process, and threading it
/// through every call site would mean rewriting each of them before any
/// of them looked right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Density {
    /// Today's sizes, exactly. The default.
    #[default]
    Compact,
    /// The generous sizes: see the table in `DESIGN-SYSTEM.md`.
    Comfortable,
}

static ACTIVE: std::sync::OnceLock<Density> = std::sync::OnceLock::new();

/// Chooses this process's density. Call once, before the first frame —
/// like `theme::init`, the first call wins and a later one is ignored
/// rather than rejected, because restyling a window the user is looking
/// at is worse than a caller's mistake.
pub fn init(density: Density) {
    set_once(&ACTIVE, density);
}

fn set_once(cell: &std::sync::OnceLock<Density>, density: Density) {
    let _ = cell.set(density);
}

/// The density in force: [`Density::Compact`] unless [`init`] chose
/// otherwise.
pub fn active() -> Density {
    #[cfg(test)]
    if let Some(forced) = testing::forced() {
        return forced;
    }
    ACTIVE.get().copied().unwrap_or_default()
}

/// A way to ask for Comfortable inside a unit test without touching the
/// process-wide choice.
///
/// `init` is a `OnceLock`: whichever test called it first would decide
/// the density for every other test in the binary, and the answer would
/// depend on run order under a bare `cargo test` (nextest's process per
/// test hides the hazard, it does not remove it). This is a thread-local
/// instead, so a test that wants Comfortable gets it for its own thread
/// and for exactly the closure it names, and every other test sees
/// Compact. Nothing in this crate's tests calls `init`.
#[cfg(test)]
pub(crate) mod testing {
    use super::Density;
    use std::cell::Cell;

    thread_local! {
        static FORCED: Cell<Option<Density>> = const { Cell::new(None) };
    }

    pub(super) fn forced() -> Option<Density> {
        FORCED.with(Cell::get)
    }

    /// Runs `f` with `density` in force on this thread, then puts back
    /// whatever was there — even if `f` panics.
    pub fn with<R>(density: Density, f: impl FnOnce() -> R) -> R {
        struct Restore(Option<Density>);
        impl Drop for Restore {
            fn drop(&mut self) {
                FORCED.with(|c| c.set(self.0));
            }
        }
        let _restore = Restore(FORCED.with(|c| c.replace(Some(density))));
        f()
    }
}

/// How wide a control in a setting row is: three classes, so every
/// dropdown and field in a column ends on one edge and begins at one of
/// three places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlWidth {
    /// A number, a port, a short word.
    S,
    /// The usual dropdown or field.
    M,
    /// A sentence, a command, a path.
    L,
}

/// design px / [`BASE_TEXT_SIZE`], at identity scale.
const ROW_HEIGHT_RATIO: f32 = 28.0 / BASE_TEXT_SIZE;

/// The primary text size inside a row — a file's name — **unscaled**:
/// feed this straight to `scaled_text`/`meta_text` as the `base_size`
/// argument, which applies `FontScale` itself, the same way every other
/// call site feeds it [`BASE_TEXT_SIZE`]. It is already in the same
/// "logical px before scale" unit `BASE_TEXT_SIZE` is, so no further
/// division by it is needed — this constant *is* the design's 15px type
/// ramp at identity scale, not a ratio applied to something else.
pub const ROW_TEXT_BASE: f32 = 15.0;

/// The metadata text size inside a row — size, modified, kind — also
/// unscaled. The design only names the 15px primary size; this keeps the
/// 13/15 relationship the crate's earlier hand-picked `13.0`-vs-`14.0`
/// pairing already had, expressed as a ratio of the primary size instead
/// of a second independent constant.
pub const META_TEXT_BASE: f32 = ROW_TEXT_BASE * (13.0 / 15.0);

/// Half the outer radius — see the module doc for why this is a
/// relationship, not a second magic number.
const INNER_OUTER_RATIO: f32 = 0.5;

/// A list row's final height in logical pixels, `FontScale` already
/// applied. `28.0` at [`FontScale::default`]; grows proportionally above
/// 100%.
pub fn row_height(scale: FontScale) -> f32 {
    scale.apply(BASE_TEXT_SIZE) * ROW_HEIGHT_RATIO
}

/// The window's own corner radius — the design's "12px outer". Taken
/// straight from the active [`hyprforge_look::Theme`] rather than
/// duplicated: `Theme::rounding` already *is* Hyprland's own
/// `decoration:rounding`, and it happens to default to 12, which is a
/// measured fact about the default theme rather than a coincidence this
/// function relies on.
pub fn outer_radius() -> f32 {
    theme::active().rounding as f32
}

/// A row's/sidebar button's corner radius — the design's "6px inner".
/// See the module doc: this is deliberately half of [`outer_radius`]
/// rather than its own constant.
///
/// Comfortable rounds its controls more: two thirds of the window's.
pub fn inner_radius() -> f32 {
    inner_radius_for(active(), outer_radius())
}

fn inner_radius_for(density: Density, outer: f32) -> f32 {
    match density {
        Density::Compact => outer * INNER_OUTER_RATIO,
        Density::Comfortable => outer * COMFORTABLE_INNER_RATIO,
    }
}

const COMFORTABLE_INNER_RATIO: f32 = 2.0 / 3.0;

/// A card's corner — a setting row, a hero card, a table row. The
/// mockup's 9px, and its most common radius by far.
///
/// Three quarters of the window's radius: between the window (12) and a
/// top-level control (6), because a card is a level between the two.
pub fn card_radius() -> f32 {
    outer_radius() * CARD_OUTER_RATIO
}

const CARD_OUTER_RATIO: f32 = 0.75;

/// The header bar's height. 44px at 100% scale.
///
/// Taller than the 28px controls inside it on purpose: the difference is
/// what makes the bar read as a *plane* the controls sit on, rather than
/// as a row of controls with a background colour.
pub fn bar_height(scale: FontScale) -> f32 {
    scale.apply(BAR_HEIGHT_BASE)
}

/// A text field — the path bar, the search field. 28px at 100%.
///
/// 36px in Comfortable, where every control is one height.
pub fn field_height(scale: FontScale) -> f32 {
    field_height_for(active(), scale)
}

fn field_height_for(density: Density, scale: FontScale) -> f32 {
    scale.apply(match density {
        Density::Compact => FIELD_HEIGHT_BASE,
        Density::Comfortable => CONTROL_HEIGHT_COMFORTABLE,
    })
}

/// A glyph button — the nav cluster, a view-mode segment. 26px at 100%.
///
/// Two pixels shorter than a field, deliberately: enough difference that
/// a button feels pressable and a field feels typeable, close enough
/// that the row still baselines cleanly.
///
/// A 36px square in Comfortable, the height of a control.
pub fn glyph_button(scale: FontScale) -> f32 {
    glyph_button_for(active(), scale)
}

fn glyph_button_for(density: Density, scale: FontScale) -> f32 {
    scale.apply(match density {
        Density::Compact => GLYPH_BUTTON_BASE,
        Density::Comfortable => CONTROL_HEIGHT_COMFORTABLE,
    })
}

/// The radius on something nested *inside* a control — the path bar's
/// current-directory chip, a segment inside the view-mode track.
///
/// Third level of a deliberate ladder: 12 on the window, 6 on a
/// top-level control, 4 on something inside one. A nested thing sharing
/// its parent's radius reads as a second parent rather than as a child.
///
/// In Comfortable, half the window's radius: the step below a control's
/// 8.
pub fn nested_radius() -> f32 {
    nested_radius_for(active(), outer_radius())
}

fn nested_radius_for(density: Density, outer: f32) -> f32 {
    match density {
        Density::Compact => inner_radius_for(density, outer) * NESTED_RADIUS_FRACTION,
        Density::Comfortable => outer * INNER_OUTER_RATIO,
    }
}

const BAR_HEIGHT_BASE: f32 = 44.0;
const FIELD_HEIGHT_BASE: f32 = 28.0;
const GLYPH_BUTTON_BASE: f32 = 26.0;
const NESTED_RADIUS_FRACTION: f32 = 4.0 / 6.0;
const CONTROL_HEIGHT_COMFORTABLE: f32 = 36.0;

/// A sidebar section heading — `PLACES`, `PINNED`, `TRASH`.
///
/// Smaller than the meta text it is built from, because a heading in a
/// sidebar is a signpost rather than something to read: it should be
/// findable when looked for and invisible when not.
pub const SECTION_LABEL_BASE: f32 = META_TEXT_BASE * 0.85;


/// A setting row's least height — the design's 52px card row at 100%.
///
/// A floor, not a height: a row carrying a hint line under its label
/// grows past it rather than clipping the hint, and the floor is what
/// keeps a page of one-line rows on a steady rhythm.
///
/// 64px in Comfortable.
pub fn setting_row_height(scale: FontScale) -> f32 {
    setting_row_height_for(active(), scale)
}

fn setting_row_height_for(density: Density, scale: FontScale) -> f32 {
    scale.apply(match density {
        Density::Compact => SETTING_ROW_HEIGHT_BASE,
        Density::Comfortable => 64.0,
    })
}

const SETTING_ROW_HEIGHT_BASE: f32 = 52.0;

/// The one height of a dropdown, a text field, a button and a segmented
/// control's track: what makes a column of them read as one set.
///
/// In Compact it is [`field_height`], so a caller that adopts it before
/// its app chooses Comfortable draws exactly what it drew.
pub fn control_height(scale: FontScale) -> f32 {
    control_height_for(active(), scale)
}

fn control_height_for(density: Density, scale: FontScale) -> f32 {
    match density {
        Density::Compact => field_height_for(density, scale),
        Density::Comfortable => scale.apply(CONTROL_HEIGHT_COMFORTABLE),
    }
}

/// One of the three widths a control in a setting row takes — 120, 240 or
/// 360 at 100%, the same in both densities. Scaled, because a width is a
/// layout dimension.
pub fn control_width(width: ControlWidth, scale: FontScale) -> f32 {
    scale.apply(match width {
        ControlWidth::S => 120.0,
        ControlWidth::M => 240.0,
        ControlWidth::L => 360.0,
    })
}

/// A row in the sidebar. In Compact a row plus [`theme::spacing::XS`] — what
/// `nav_row` has always been — and 40px in Comfortable.
pub fn sidebar_row_height(scale: FontScale) -> f32 {
    sidebar_row_height_for(active(), scale)
}

fn sidebar_row_height_for(density: Density, scale: FontScale) -> f32 {
    match density {
        Density::Compact => row_height(scale) + theme::spacing::XS,
        Density::Comfortable => scale.apply(40.0),
    }
}

/// The space at a setting row's left that belongs to nothing but the
/// "changes waiting" dot: none in Compact, 14 in Comfortable, so the dot
/// sits 12 left of the label and a label never moves for it.
pub fn row_gutter(scale: FontScale) -> f32 {
    row_gutter_for(active(), scale)
}

fn row_gutter_for(density: Density, scale: FontScale) -> f32 {
    match density {
        Density::Compact => 0.0,
        Density::Comfortable => scale.apply(14.0),
    }
}

/// A hint's text size **unscaled**: 11.7 in Compact, 14 in Comfortable.
pub(crate) fn hint_base_for(density: Density) -> f32 {
    match density {
        Density::Compact => META_TEXT_BASE * 0.9,
        Density::Comfortable => VALUE_TEXT_BASE,
    }
}

/// The size a hint is drawn at, **scaled** — what [`crate::widgets::hint_text`]
/// uses, for a caller sizing a slot for a hint line it has not drawn yet.
pub fn hint_size(scale: FontScale) -> f32 {
    scale.apply(hint_base_for(active()))
}

/// iced's default line height as a multiple of the text size: what every
/// text here is laid out in unless it is given an absolute one.
pub const LINE_HEIGHT_RATIO: f32 = 1.3;

/// How tall one line of a hint is, **scaled**: [`hint_size`] times
/// [`LINE_HEIGHT_RATIO`]. Two lines of hint are twice this.
pub fn hint_line_height(scale: FontScale) -> f32 {
    hint_size(scale) * LINE_HEIGHT_RATIO
}

/// Text in the value position of a Comfortable row — a value, a hint, a
/// control's own text, a breadcrumb. **Unscaled**, like the other text
/// bases: hand it to `scaled_text`.
pub const VALUE_TEXT_BASE: f32 = 14.0;

/// A page title's size at 100%, Compact: Files' preferences and bulk
/// rename draw this.
const PAGE_TITLE_COMPACT: f32 = 20.0;

/// A page title's size, **unscaled**: 20 in Compact, 28 in Comfortable
/// (where its line is 34 tall). Hand it to `scaled_text`.
pub fn page_title_size() -> f32 {
    page_title_size_for(active())
}

fn page_title_size_for(density: Density) -> f32 {
    match density {
        Density::Compact => PAGE_TITLE_COMPACT,
        Density::Comfortable => 28.0,
    }
}

/// The widest a page's content column grows in Comfortable, and what the
/// bar along a page's foot keeps its contents inside.
///
/// The 100% dimension, **unscaled**. A column is a layout dimension like
/// every other and grows with the font scale, so what draws or aligns
/// with it asks [`content_column_max`].
pub const CONTENT_COLUMN_MAX: f32 = 760.0;

/// The widest a page's content column grows, at `scale`: what the
/// Apply bar's contents line up with, and what a shell caps its column at
/// so the two agree at 125% as at 100%.
pub fn content_column_max(scale: FontScale) -> f32 {
    scale.apply(CONTENT_COLUMN_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    // These pin the design's literal numbers at the scale they were
    // measured at. `Theme::rounding` defaults to 12 and nothing in this
    // crate's test suite ever calls `theme::init`, so the outer/inner
    // assertions below hold regardless of test order — `theme::init`'s
    // `OnceLock` only ever accepts the first call in the whole test
    // binary, and a test that installed a theme would decide it for
    // every other test here.

    #[test]
    fn at_default_scale_every_number_matches_the_design_exactly() {
        let scale = FontScale::default();
        assert_eq!(row_height(scale), 28.0);
        assert_eq!(scale.apply(ROW_TEXT_BASE), 15.0);
        assert_eq!(outer_radius(), 12.0, "Theme::rounding's default");
        assert_eq!(inner_radius(), 6.0, "half the outer radius");
        assert_eq!(card_radius(), 9.0, "the mockup's card corner");
    }

    #[test]
    fn at_125_percent_every_size_grows_proportionally_not_clipped() {
        let scale = FontScale(1.25);
        assert_eq!(row_height(scale), 28.0 * 1.25);
        assert_eq!(scale.apply(ROW_TEXT_BASE), 15.0 * 1.25);
    }

    /// The property the whole module exists for: whatever the scale, the
    /// text drawn in a row must fit inside that row. A fixed 28px row
    /// beside text that grows with `FontScale` would violate this past
    /// some scale; deriving both from the same base never can, because
    /// they share the same `FontScale::apply(BASE_TEXT_SIZE)` factor.
    #[test]
    fn text_never_exceeds_the_row_it_is_in() {
        for tenths in 5..=30 {
            let scale = FontScale(tenths as f32 / 10.0);
            let text = scale.apply(ROW_TEXT_BASE);
            let row = row_height(scale);
            assert!(text < row, "row text {text} must fit inside row height {row} at scale {tenths}");
        }
    }

    /// A setting row is a floor for a one-line row, so it must hold one
    /// line of row text at any scale — and still be the design's 52px at
    /// 100%.
    #[test]
    fn a_setting_row_holds_its_label_at_every_scale() {
        assert_eq!(setting_row_height(FontScale::default()), 52.0);
        for tenths in 5..=30 {
            let scale = FontScale(tenths as f32 / 10.0);
            assert!(scale.apply(ROW_TEXT_BASE) < setting_row_height(scale));
        }
    }

    #[test]
    fn metadata_text_stays_smaller_than_the_primary_size() {
        let scale = FontScale(1.25);
        assert!(scale.apply(META_TEXT_BASE) < scale.apply(ROW_TEXT_BASE));
    }

    #[test]
    fn inner_radius_stays_tighter_than_outer_whatever_rounding_is() {
        // outer_radius() reads the live theme rather than a constant, so
        // this asserts the *relationship* the design cares about rather
        // than a specific number — see the module doc.
        assert!(inner_radius() < outer_radius());
        assert_eq!(inner_radius(), outer_radius() * 0.5);
    }

    /// The guarantee to Files, Media and the process manager: a process
    /// that never chooses a density gets every number this module gave
    /// before density existed. The values were read off the code as it
    /// stood, by calling it, at six scales — including 1.6 and 2.0, where
    /// an f32 product is not a round number and a changed formula shows.
    #[test]
    fn compact_reproduces_every_number_it_had_before_density_existed() {
        // (scale, row_height, bar_height, field_height, glyph_button, setting_row_height, row + XS)
        let before: [(f32, f32, f32, f32, f32, f32, f32); 6] = [
            (0.5, 14.0, 22.0, 14.0, 13.0, 26.0, 18.0),
            (1.0, 28.0, 44.0, 28.0, 26.0, 52.0, 32.0),
            (1.25, 35.0, 55.0, 35.0, 32.5, 65.0, 39.0),
            (1.6, 44.8, 70.4, 44.8, 41.600002, 83.200005, 48.8),
            (2.0, 56.0, 88.0, 56.0, 52.0, 104.0, 60.0),
            (3.0, 84.0, 132.0, 84.0, 78.0, 156.0, 88.0),
        ];
        for (s, row, bar, field, glyph, setting, nav) in before {
            let scale = FontScale(s);
            assert_eq!(row_height(scale), row, "row_height at {s}");
            assert_eq!(bar_height(scale), bar, "bar_height at {s}");
            assert_eq!(field_height(scale), field, "field_height at {s}");
            assert_eq!(glyph_button(scale), glyph, "glyph_button at {s}");
            assert_eq!(setting_row_height(scale), setting, "setting_row_height at {s}");
            assert_eq!(row_height(scale) + theme::spacing::XS, nav, "a nav row at {s}");
        }
        assert_eq!(outer_radius(), 12.0);
        assert_eq!(inner_radius(), 6.0);
        assert_eq!(card_radius(), 9.0);
        assert_eq!(nested_radius(), 4.0);
        assert_eq!(SECTION_LABEL_BASE, 11.05);
        assert_eq!(META_TEXT_BASE, 13.0);
        assert_eq!(ROW_TEXT_BASE, 15.0);
        assert_eq!(META_TEXT_BASE * 0.9, 11.7, "the hint line's size");
    }

    /// Nobody in this crate's tests calls `init` (it is a `OnceLock`, and
    /// the first caller would decide for every test after it), so this is
    /// what a process that never chose sees.
    #[test]
    fn a_process_that_never_chooses_a_density_draws_compact() {
        assert_eq!(active(), Density::Compact);
        assert_eq!(Density::default(), Density::Compact);
        assert_eq!(field_height(FontScale::default()), 28.0);
    }

    /// First call wins, like `theme::init`: a second is ignored.
    #[test]
    fn the_first_choice_of_density_stands() {
        let cell = std::sync::OnceLock::new();
        set_once(&cell, Density::Comfortable);
        set_once(&cell, Density::Compact);
        assert_eq!(cell.get(), Some(&Density::Comfortable));
    }

    /// The override a test uses must not leak out of its closure, or out
    /// of a panic inside it, into the test that runs next on the thread.
    #[test]
    fn a_forced_density_is_put_back_even_when_the_closure_panics() {
        let caught = std::panic::catch_unwind(|| {
            testing::with(Density::Comfortable, || {
                assert_eq!(active(), Density::Comfortable);
                panic!("on purpose");
            })
        });
        assert!(caught.is_err());
        assert_eq!(active(), Density::Compact);
    }

    #[test]
    fn comfortable_reproduces_the_design_c_sizing_table_at_100_percent() {
        let scale = FontScale::default();
        testing::with(Density::Comfortable, || {
            assert_eq!(field_height(scale), 36.0);
            assert_eq!(glyph_button(scale), 36.0);
            assert_eq!(control_height(scale), 36.0);
            assert_eq!(setting_row_height(scale), 64.0);
            assert_eq!(sidebar_row_height(scale), 40.0);
            assert_eq!(row_gutter(scale), 14.0);
            assert_eq!(inner_radius(), 8.0);
            assert_eq!(nested_radius(), 6.0);
            assert_eq!(page_title_size(), 28.0);
            // Unchanged by density.
            assert_eq!(outer_radius(), 12.0);
            assert_eq!(card_radius(), 9.0);
            assert_eq!(row_height(scale), 28.0);
            assert_eq!(bar_height(scale), 44.0);
        });
        assert_eq!(VALUE_TEXT_BASE, 14.0);
        assert_eq!(CONTENT_COLUMN_MAX, 760.0);
        assert_eq!(theme::spacing::MS, 12.0);
        for (width, px) in [(ControlWidth::S, 120.0), (ControlWidth::M, 240.0), (ControlWidth::L, 360.0)] {
            assert_eq!(control_width(width, scale), px);
        }
    }

    /// In Compact the new names are the old numbers, so an app that
    /// adopts them before it chooses Comfortable has not moved.
    #[test]
    fn in_compact_the_new_sizes_are_the_old_ones() {
        for tenths in 5..=30 {
            let scale = FontScale(tenths as f32 / 10.0);
            assert_eq!(control_height(scale), field_height(scale));
            assert_eq!(sidebar_row_height(scale), row_height(scale) + theme::spacing::XS);
            assert_eq!(row_gutter(scale), 0.0);
        }
        assert_eq!(page_title_size(), 20.0);
        assert_eq!(control_width(ControlWidth::M, FontScale(1.25)), 300.0);
    }

    /// The property `text_never_exceeds_the_row_it_is_in` pins, for the
    /// bigger look: its 15px label, 14px value and a one-line control all
    /// sit inside the 64px row and the 36px control at every scale.
    #[test]
    fn at_every_scale_comfortable_text_still_fits_inside_its_row() {
        testing::with(Density::Comfortable, || {
            for tenths in 5..=30 {
                let scale = FontScale(tenths as f32 / 10.0);
                assert!(scale.apply(ROW_TEXT_BASE) < setting_row_height(scale), "label at {tenths}");
                assert!(scale.apply(VALUE_TEXT_BASE) < control_height(scale), "control text at {tenths}");
                assert!(control_height(scale) < setting_row_height(scale), "control in row at {tenths}");
                assert!(scale.apply(ROW_TEXT_BASE) < sidebar_row_height(scale), "sidebar label at {tenths}");
            }
        });
    }

    #[test]
    fn the_inner_radius_stays_tighter_than_the_window_in_both_densities() {
        for density in [Density::Compact, Density::Comfortable] {
            testing::with(density, || {
                assert!(nested_radius() < inner_radius(), "{density:?}");
                assert!(inner_radius() < card_radius().max(outer_radius()), "{density:?}");
                assert!(inner_radius() < outer_radius(), "{density:?}");
            });
        }
        // And whatever Hyprland's own rounding is.
        for outer in [0.0, 4.0, 12.0, 30.0] {
            for density in [Density::Compact, Density::Comfortable] {
                assert!(inner_radius_for(density, outer) <= outer);
                assert!(nested_radius_for(density, outer) <= inner_radius_for(density, outer));
            }
        }
    }

    /// What Settings sizes a two-line hint slot from: the hint's size and
    /// its line, in both densities, and at a scale.
    #[test]
    fn the_hint_size_and_line_height_are_public_and_match_what_is_drawn() {
        assert_eq!(hint_size(FontScale::default()), 11.7);
        testing::with(Density::Comfortable, || {
            assert_eq!(hint_size(FontScale::default()), 14.0);
            assert!((hint_line_height(FontScale::default()) - 18.2).abs() < 0.001);
            assert!((hint_line_height(FontScale(1.25)) - 14.0 * 1.25 * 1.3).abs() < 0.001);
            // And it is what a one-line hint lays out as.
            let mut hint: iced::Element<'static, ()> = crate::widgets::hint_text("Hint", FontScale::default()).into();
            let drawn = crate::widgets::testing::measure(&mut hint, 300.0).height;
            assert!((drawn - hint_line_height(FontScale::default())).abs() < 0.01, "a hint line is {drawn}");
        });
        assert_eq!(LINE_HEIGHT_RATIO, 1.3);
    }
}
