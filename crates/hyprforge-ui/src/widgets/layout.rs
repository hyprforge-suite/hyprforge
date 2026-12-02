//! The shapes a settings page is built from: its header, its rows, the
//! card that leads it, and the bar that holds unapplied changes.

use super::{config_line, primary_button, scaled_text, secondary_button, Tint};
use crate::density::{self, Density};
use crate::theme::{self, spacing, surface, FontScale};
use iced::widget::{column, container, row, text::IntoFragment, Column, Container, Space};
use iced::{Background, Border, Element, Length};

// --- the page header -------------------------------------------------------

/// A page title's line in Comfortable, at 100%: a 28px title in a 34px
/// line, so the line under it sits where the design drew it.
const PAGE_TITLE_LINE_COMFORTABLE: f32 = 34.0;

/// A page's title, with a short mono line beside it saying what the page
/// is talking to or what it found — `NetworkManager`,
/// `2 connected · drag to arrange`, `86 binds · 1 conflict`.
///
/// Drawn by the app's shell rather than by each page, so every page has
/// one and they all sit at the same height.
pub fn page_header<'a, Message: 'a>(
    title: impl IntoFragment<'a>,
    subtitle: Option<String>,
    scale: FontScale,
) -> Element<'a, Message> {
    let mut title = scaled_text(title, density::page_title_size(), scale)
        .font(iced::Font { weight: iced::font::Weight::Semibold, ..iced::Font::DEFAULT })
        .color(theme::text());
    if density::active() == Density::Comfortable {
        title = title.line_height(iced::widget::text::LineHeight::Absolute(
            scale.apply(PAGE_TITLE_LINE_COMFORTABLE).into(),
        ));
    }
    let mut header = row![title].spacing(spacing::SM + spacing::XS).align_y(iced::Alignment::Center);
    if let Some(subtitle) = subtitle {
        header = header.push(config_line(subtitle, scale));
    }
    header.into()
}

// --- setting rows ----------------------------------------------------------

/// The gap between setting rows: the mockup's 2px, which with the
/// alternating fill is what makes a stack read as rows without a divider
/// between each.
pub const SETTING_ROW_GAP: f32 = 2.0;

/// A stack of [`setting_row`]s, [`SETTING_ROW_GAP`] apart.
///
/// In Comfortable there is no gap and no fill: a [`theme::hairline`]
/// lies between neighbouring rows instead, and none above the first or
/// below the last.
///
/// The list's own left edge is one [`density::row_gutter`] left of the
/// page's content column: the "changes waiting" dot hangs in that gutter.
/// The hairline starts after it, at the column's edge, and a row's label
/// sits 4px further in. So a heading, or anything else in the column,
/// aligns with the hairline, one gutter in from the list's edge.
pub fn setting_list<'a, Message: 'a>(
    rows: impl IntoIterator<Item = Element<'a, Message>>,
) -> Column<'a, Message> {
    match density::active() {
        Density::Compact => column(rows).spacing(SETTING_ROW_GAP).width(Length::Fill),
        Density::Comfortable => {
            // A list is not given a scale, so the hairline's indent (the
            // gutter) uses the theme's, the way `row_field` reads it. The
            // rows are given theirs: the two agree whenever a page passes
            // the theme's scale, as every page does.
            let scale = FontScale(theme::active().font_scale);
            let mut list = column![].width(Length::Fill);
            for (at, row) in rows.into_iter().enumerate() {
                if at > 0 {
                    list = list.push(hairline(density::row_gutter(scale)));
                }
                list = list.push(row);
            }
            list
        }
    }
}

/// One pixel of [`theme::hairline`], `indent` in from the left.
fn hairline<'a, Message: 'a>(indent: f32) -> Element<'a, Message> {
    rule(indent, theme::hairline())
}

/// One pixel line in `color`, `indent` in from the left.
fn rule<'a, Message: 'a>(indent: f32, color: iced::Color) -> Element<'a, Message> {
    container(
        container(Space::new())
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .style(move |_t: &iced::Theme| container::Style {
                background: Some(Background::Color(color)),
                ..container::Style::default()
            }),
    )
    .padding(iced::Padding { left: indent, ..iced::Padding::ZERO })
    .width(Length::Fill)
    .into()
}

/// The fill of the row at `index` in a stack: every even row striped,
/// every odd one clear.
///
/// Even rather than odd so the first row is striped — the mockup's
/// choice, and the one that makes the top of a stack visible as the
/// top of something.
pub fn setting_row_style(index: usize) -> container::Style {
    container::Style {
        background: index.is_multiple_of(2).then(|| Background::Color(theme::row_tint())),
        border: Border { radius: density::card_radius().into(), ..Border::default() },
        ..container::Style::default()
    }
}

/// A dim second line under a row's label — what the setting does, or
/// the config line it writes (use [`config_line`] for the latter).
pub fn hint_text<'a>(content: impl IntoFragment<'a>, scale: FontScale) -> iced::widget::Text<'a> {
    super::meta_text(content, hint_size_for(density::active()), scale)
}

/// A hint's text size, **unscaled**: 11.7 in Compact, 14 in Comfortable.
fn hint_size_for(density: Density) -> f32 {
    match density {
        Density::Compact => density::META_TEXT_BASE * 0.9,
        Density::Comfortable => density::VALUE_TEXT_BASE,
    }
}

/// A row's label size, **unscaled**: 13.5 in Compact, 15 in Comfortable.
fn label_size_for(density: Density) -> f32 {
    match density {
        Density::Compact => density::ROW_TEXT_BASE * 0.9,
        Density::Comfortable => density::ROW_TEXT_BASE,
    }
}

/// A row's padding either side, at 100%: 14 in Compact, 4 in Comfortable,
/// where the left gutter is added in front.
fn row_padding_for(density: Density) -> f32 {
    match density {
        Density::Compact => 14.0,
        Density::Comfortable => 4.0,
    }
}

/// One setting: its label on the left (with an optional hint under it),
/// its control on the right, on a card that is striped or clear by
/// `index`.
///
/// The label and control sit at the row's two ends rather than in a
/// fixed 2:3 split. The split put a wide gap between "Description" and
/// its field, so the two read as unrelated; at the ends, the row itself
/// is what joins them, which is the job the stripe is doing anyway.
///
/// At least [`density::setting_row_height`] tall, so a page of one-line
/// rows keeps a steady rhythm, and taller when a hint needs the room —
/// never clipped to fit.
///
/// In Comfortable `index` is ignored: no stripe, because [`setting_list`]
/// draws a hairline between rows instead.
pub fn setting_row<'a, Message: 'a>(
    index: usize,
    label: impl IntoFragment<'a>,
    hint: Option<Element<'a, Message>>,
    control: impl Into<Element<'a, Message>>,
    scale: FontScale,
) -> Element<'a, Message> {
    let mut row = SettingRow::new(label, scale).control(control).striped(index);
    if let Some(hint) = hint {
        row = row.hint(hint);
    }
    row.into()
}

/// One setting row, built a part at a time: the form [`setting_row`]
/// takes positionally, for a caller that has a hint or a control to add
/// only sometimes.
pub struct SettingRow<'a, Message> {
    label: iced::widget::Text<'a>,
    hint: Option<Element<'a, Message>>,
    control: Option<Element<'a, Message>>,
    index: usize,
    scale: FontScale,
}

impl<'a, Message: 'a> SettingRow<'a, Message> {
    /// A row saying `label`, with no hint and no control yet.
    pub fn new(label: impl IntoFragment<'a>, scale: FontScale) -> Self {
        Self {
            label: scaled_text(label, label_size_for(density::active()), scale).color(theme::text()),
            hint: None,
            control: None,
            index: 1,
            scale,
        }
    }

    /// A dim line under the label.
    pub fn hint(mut self, hint: impl Into<Element<'a, Message>>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// What the row sets, at its right end.
    pub fn control(mut self, control: impl Into<Element<'a, Message>>) -> Self {
        self.control = Some(control.into());
        self
    }

    /// Where the row sits in a Compact stack: even rows are striped.
    /// Comfortable ignores it. A row built with [`SettingRow::new`] alone
    /// is clear, as [`row_field`](super::row_field) always was.
    fn striped(mut self, index: usize) -> Self {
        self.index = index;
        self
    }
}

impl<'a, Message: 'a> From<SettingRow<'a, Message>> for Element<'a, Message> {
    fn from(setting: SettingRow<'a, Message>) -> Self {
        let SettingRow { label, hint, control, index, scale } = setting;
        let density = density::active();
        let mut left = column![label].spacing(2.0);
        if let Some(hint) = hint {
            left = left.push(hint);
        }
        // The floor: a strut as tall as the least row, so the row can grow
        // past it but never shrink below it. iced's container has a maximum
        // height and no minimum.
        //
        // One pixel wide, not zero. Measured: with a zero-width strut every
        // row came out 37px — the height of the tallest control — as though
        // the strut were not there, and at one pixel they are the 52 asked
        // for. Do not "tidy" it back to zero. It sits beside the label with
        // no spacing of its own, or the row's gap would indent every label.
        //
        // The strut is the floor less the padding above and below, so a
        // one-line row is exactly the floor and a taller one is its text
        // plus the padding.
        let vertical = scale.apply(row_padding_vertical_for(density));
        let strut = Space::new()
            .width(Length::Fixed(1.0))
            .height(Length::Fixed(density::setting_row_height(scale) - 2.0 * vertical));
        // The gutter goes inside the label's own row, which has no
        // spacing, and not beside it in the row that does: it is part of
        // where the label starts, not a third thing the row spaces out.
        // Compact has none, and an empty space would still be a child.
        let mut label = row![].align_y(iced::Alignment::Center);
        let gutter = density::row_gutter(scale);
        if gutter > 0.0 {
            label = label.push(Space::new().width(Length::Fixed(gutter)));
        }
        let label = label.push(strut).push(left.width(Length::Fill));
        let mut line = row![].spacing(spacing::MD).align_y(iced::Alignment::Center);
        line = line.push(label.width(Length::Fill));
        if let Some(control) = control {
            line = line.push(control);
        }
        let row = container(line)
            .padding([vertical, scale.apply(row_padding_for(density))])
            .width(Length::Fill);
        match density {
            Density::Compact => row.style(move |_t: &iced::Theme| setting_row_style(index)).into(),
            Density::Comfortable => row.into(),
        }
    }
}

// --- the hero card ---------------------------------------------------------

const HERO_FILL_ALPHA: f32 = 0.10;
const HERO_BORDER_ALPHA: f32 = 0.40;

/// The card that leads a page with the one thing it is about — the
/// network you are on, the battery's charge.
///
/// Tinted by what that thing's *state* is: `Success` for charging,
/// `Accent` for "this is the connected one". Faintly, so the content
/// stays the loudest thing on it.
pub fn hero_card<'a, Message: 'a>(
    tint: Tint,
    content: impl Into<Element<'a, Message>>,
) -> Container<'a, Message> {
    let color = tint.iced();
    container(content)
        .padding(spacing::MD)
        .width(Length::Fill)
        .style(move |_t: &iced::Theme| container::Style {
            background: Some(Background::Color(iced::Color { a: HERO_FILL_ALPHA, ..color })),
            border: Border {
                radius: density::card_radius().into(),
                width: 1.0,
                color: iced::Color { a: HERO_BORDER_ALPHA, ..color },
            },
            ..container::Style::default()
        })
}

/// A small filled circle in `tint` — "connected", "pending", "muted".
pub fn status_dot<'a, Message: 'a>(tint: Tint, scale: FontScale) -> Element<'a, Message> {
    let side = scale.apply(status_dot_side_for(density::active()));
    let color = tint.iced();
    container(Space::new())
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .style(move |_t: &iced::Theme| container::Style {
            background: Some(Background::Color(color)),
            border: Border { radius: (side / 2.0).into(), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}

/// A Comfortable row's padding above and below its text, at 100%: 12
/// (`spacing::MS`), the design's `padding: 12px 4px`. Compact has none.
fn row_padding_vertical_for(density: Density) -> f32 {
    match density {
        Density::Compact => 0.0,
        Density::Comfortable => spacing::MS,
    }
}

/// A status dot's diameter at 100%: 7 in Compact, 6 in Comfortable.
fn status_dot_side_for(density: Density) -> f32 {
    match density {
        Density::Compact => 7.0,
        Density::Comfortable => 6.0,
    }
}

// --- pending changes -------------------------------------------------------

/// "N pending changes", in words.
pub fn pending_label(count: usize) -> String {
    match count {
        1 => "1 pending change".to_string(),
        n => format!("{n} pending changes"),
    }
}

/// The bar along the foot of a page that has changes nobody has applied
/// yet: what they are, the setting they will write, and Discard/Apply.
///
/// `summary` is usually [`pending_label`]'s count, but not always — a
/// layout edited on a canvas is one change with no count to give.
/// `on_discard` is optional because not every page can take its drafts
/// back, and a Discard button that does nothing is worse than none.
///
/// One bar for every page, drawn by the shell, rather than each page's
/// own wording of "N fields typed but not applied" — nothing is written
/// until Apply, and the bar is what says so, so it has to look the same
/// everywhere or a user learns it on one page and misses it on the next.
///
/// The preview is the line that will actually change, not a summary of
/// it: the suite's rule is that nothing silently rewrites a dotfile, and
/// showing the line is how "silently" is ruled out.
pub fn pending_bar<'a, Message: Clone + 'a>(
    summary: String,
    preview: Option<String>,
    on_discard: Option<Message>,
    on_apply: Message,
    scale: FontScale,
) -> Element<'a, Message> {
    let comfortable = density::active() == Density::Comfortable;
    let size = if comfortable { density::ROW_TEXT_BASE } else { density::META_TEXT_BASE };
    let mut info = row![status_dot(Tint::Warning, scale), scaled_text(summary, size, scale).color(theme::text())]
        .spacing(spacing::SM)
        .align_y(iced::Alignment::Center);
    if let Some(preview) = preview {
        info = info.push(config_line(preview, scale));
    }
    let mut actions = row![].spacing(bar_actions_gap()).align_y(iced::Alignment::Center);
    if let Some(discard) = on_discard {
        actions = actions.push(secondary_button("Discard").on_press(discard));
    }
    actions = actions.push(primary_button("Apply").on_press(on_apply));
    bar_frame(info, actions, scale)
}

/// What the right of an [`undo_bar`] holds.
#[derive(Debug, PartialEq, Eq)]
enum UndoOffer<Message> {
    /// Undo, pressed to send this.
    Button(Message),
    /// Why there is no Undo.
    Reason(String),
    /// Neither: the change simply is not undoable and says nothing.
    Nothing,
}

/// A refusal is a sentence, never a button that does nothing, and an
/// offer wins over a note: a page that can undo has nothing to excuse.
fn undo_offer<Message>(on_undo: Option<Message>, note: Option<String>) -> UndoOffer<Message> {
    match (on_undo, note) {
        (Some(undo), _) => UndoOffer::Button(undo),
        (None, Some(note)) => UndoOffer::Reason(note),
        (None, None) => UndoOffer::Nothing,
    }
}

/// The bar after an Apply: what was saved, and Undo while it is offered.
///
/// The same frame as [`pending_bar`], so the two read as one bar that
/// changes state: a tick and `summary` on the left, and on the right
/// Undo while `on_undo` is `Some`. When the page cannot honestly take the
/// change back, `on_undo` is `None` and `note` says why instead.
pub fn undo_bar<'a, Message: Clone + 'a>(
    summary: String,
    on_undo: Option<Message>,
    note: Option<String>,
    scale: FontScale,
) -> Element<'a, Message> {
    let comfortable = density::active() == Density::Comfortable;
    let size = if comfortable { density::ROW_TEXT_BASE } else { density::META_TEXT_BASE };
    let tick = crate::glyph::mark(crate::glyph::Mark::Check, scale.apply(if comfortable { 20.0 } else { 16.0 }), theme::text());
    let mut info = row![tick, scaled_text(summary, size, scale).color(theme::text())]
        .spacing(spacing::SM)
        .align_y(iced::Alignment::Center);
    let mut actions = row![].spacing(bar_actions_gap()).align_y(iced::Alignment::Center);
    match undo_offer(on_undo, note) {
        UndoOffer::Button(undo) => actions = actions.push(secondary_button("Undo").on_press(undo)),
        UndoOffer::Reason(note) => info = info.push(super::meta_text(note, size, scale)),
        UndoOffer::Nothing => {}
    }
    bar_frame(info, actions, scale)
}

/// The gap between a bar's buttons: 8 in Compact, 12 in Comfortable.
fn bar_actions_gap() -> f32 {
    match density::active() {
        Density::Compact => spacing::SM,
        Density::Comfortable => spacing::MS,
    }
}

/// The frame both bars share. Compact is the bar this crate always drew:
/// padded, outlined, content filling the width. Comfortable is the
/// approved picture's: a 64 band on the `card` surface with an opaque
/// `card_border` line across its top (the spec's sentence said `sidebar`
/// and a 55% hairline; the mock and `s06.png` it was written from do
/// not), its content held to the page's column — [`density::content_column_max`],
/// scaled with the page it must line up with — and 4 in from each edge of
/// it, the same 4 a row's control ends short of the column by, so the
/// buttons end under the controls above them.
fn bar_frame<'a, Message: Clone + 'a>(
    info: iced::widget::Row<'a, Message>,
    actions: iced::widget::Row<'a, Message>,
    scale: FontScale,
) -> Element<'a, Message> {
    match density::active() {
        Density::Compact => container(
            row![info.width(Length::Fill), actions]
                .spacing(spacing::SM)
                .align_y(iced::Alignment::Center),
        )
        .padding([spacing::SM, spacing::MD])
        .width(Length::Fill)
        .style(|_t: &iced::Theme| container::Style {
            background: Some(Background::Color(surface::sidebar())),
            border: Border { width: 1.0, color: surface::card_border(), ..Border::default() },
            ..container::Style::default()
        })
        .into(),
        Density::Comfortable => {
            let content = container(
                row![info.width(Length::Fill), actions]
                    .spacing(spacing::MS)
                    .align_y(iced::Alignment::Center),
            )
            .padding([0.0, scale.apply(row_padding_for(Density::Comfortable))])
            .width(Length::Fill)
            .max_width(density::content_column_max(scale));
            let band = container(content)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center)
                .align_y(iced::alignment::Vertical::Center);
            container(column![rule(0.0, surface::card_border()), band].height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fixed(scale.apply(BAR_HEIGHT_COMFORTABLE)))
                .style(|_t: &iced::Theme| container::Style {
                    background: Some(Background::Color(surface::card())),
                    ..container::Style::default()
                })
                .into()
        }
    }
}

/// The Apply and Undo bars' total height in Comfortable, at 100%,
/// hairline included.
const BAR_HEIGHT_COMFORTABLE: f32 = 64.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// A stripe and a gap, and nothing else: the two row looks must
    /// share their shape exactly, or alternating rows would read as two
    /// different kinds of row rather than one list.
    #[test]
    fn alternating_rows_differ_only_in_fill() {
        let striped = setting_row_style(0);
        let clear = setting_row_style(1);
        assert_eq!(striped.border, clear.border);
        assert_eq!(striped.text_color, clear.text_color);
        assert_eq!(striped.shadow, clear.shadow);
        assert_eq!(striped.background, Some(Background::Color(theme::row_tint())));
        assert_eq!(clear.background, None);
        assert_eq!(setting_row_style(2), striped, "the pattern repeats");
    }

    #[test]
    fn a_single_pending_change_is_not_plural() {
        assert_eq!(pending_label(1), "1 pending change");
        assert_eq!(pending_label(2), "2 pending changes");
        assert_eq!(pending_label(0), "0 pending changes");
    }

    use super::super::testing::{ink, ink_box, measure, SCALE};

    fn empty_row(index: usize) -> Element<'static, ()> {
        setting_row(index, "Label", None, Space::new().width(Length::Fixed(10.0)), FontScale::default())
    }

    /// The text sizes and the dot a Compact row has always had.
    #[test]
    fn compact_rows_keep_the_text_sizes_and_the_dot_they_had() {
        assert_eq!(hint_size_for(Density::Compact), 11.7);
        assert_eq!(label_size_for(Density::Compact), 13.5);
        assert_eq!(row_padding_for(Density::Compact), 14.0);
        assert_eq!(status_dot_side_for(Density::Compact), 7.0);
        assert_eq!(SETTING_ROW_GAP, 2.0);
        assert_eq!(density::page_title_size(), 20.0);
    }

    #[test]
    fn comfortable_text_is_15_for_a_label_and_14_for_a_hint() {
        assert_eq!(hint_size_for(Density::Comfortable), 14.0);
        assert_eq!(label_size_for(Density::Comfortable), 15.0);
        assert_eq!(row_padding_for(Density::Comfortable), 4.0);
        assert_eq!(status_dot_side_for(Density::Comfortable), 6.0);
    }

    /// Compact: rows 52 apart less the gap, with the gap between them,
    /// and the stripe on the first. The numbers Files' preferences draw.
    #[test]
    fn a_compact_list_is_striped_with_a_gap_and_no_hairlines() {
        let list: Element<'_, ()> = setting_list([empty_row(0), empty_row(1)]).into();
        let mut list = list;
        assert_eq!(measure(&mut list, 400.0).height, 52.0 + SETTING_ROW_GAP + 52.0);
        let pixels = ink(list, 400, 120);
        let at = |y: f32| {
            let (x, y) = ((200.0 * SCALE) as usize, (y * SCALE) as usize);
            let i = (y * pixels.width() as usize + x) * 4;
            pixels.data()[i..i + 3].to_vec()
        };
        assert_ne!(at(26.0), at(26.0 + 54.0), "the first row is striped and the second is clear");
    }

    #[test]
    fn a_comfortable_list_has_hairlines_between_rows_and_no_stripes() {
        density::testing::with(Density::Comfortable, || {
            let mut list: Element<'_, ()> = setting_list([empty_row(0), empty_row(1), empty_row(2)]).into();
            // Three 64px rows and two 1px hairlines: no gap besides.
            assert_eq!(measure(&mut list, 400.0).height, 3.0 * 64.0 + 2.0);
            let pixels = ink(list, 400, 220);
            let w = pixels.width() as usize;
            let pixel = |x: f32, y: f32| {
                let i = (((y * SCALE) as usize) * w + (x * SCALE) as usize) * 4;
                pixels.data()[i..i + 3].to_vec()
            };
            // The middle of each row, clear of its label and its control.
            assert_eq!(pixel(200.0, 32.0), pixel(200.0, 32.0 + 65.0), "row 0 and row 1 share a background");
            assert_eq!(pixel(200.0, 32.0), vec![0, 0, 0], "and it is the page's, not a stripe");
            // The hairline between them is drawn, and indented by the
            // gutter: nothing at the left edge, ink past it.
            let line_y = 64.5;
            assert_ne!(pixel(200.0, line_y), vec![0, 0, 0], "a hairline between rows 0 and 1");
            assert_eq!(pixel(4.0, line_y), vec![0, 0, 0], "starting at the gutter, 4 before the label, not the edge");
            // And none above the first row.
            assert_eq!(pixel(200.0, 0.5), vec![0, 0, 0]);
        });
    }

    #[test]
    fn a_comfortable_row_is_64_tall_and_grows_for_a_hint_rather_than_clipping_it() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            // The floor is 64 at every scale the user can pick, to a
            // hair: it is scaled, and 1.25 and 1.6 are not round.
            for s in [1.0f32, 1.25, 1.6] {
                let mut plain = setting_row(0, "Label", None, Space::new().width(Length::Fixed(10.0)), FontScale(s));
                let height = measure(&mut plain, 400.0).height;
                assert!((height - 64.0 * s).abs() < 0.01, "a one-line row is {height} tall at {s}");
            }

            let tall_hint: Element<'_, ()> = Space::new().height(Length::Fixed(90.0)).into();
            let mut with_hint: Element<'_, ()> =
                SettingRow::new("Label", scale).hint(tall_hint).control(Space::new()).into();
            let height = measure(&mut with_hint, 400.0).height;
            assert!(height >= 90.0 + 15.0, "the row is {height}: the hint was clipped to fit");
            // And the label is drawn: the rig is not blind.
            let lit = ink_box(&ink(with_hint, 400, 160));
            assert!(lit.is_some(), "the rig drew nothing, so it would prove nothing");
        });
    }

    fn label_ink_left(density: Density) -> f32 {
        density::testing::with(density, || {
            // Index 1: clear in Compact, so the ink is the label's alone.
            let row: Element<'_, ()> = setting_row(1, "Label", None, Space::new(), FontScale::default());
            ink_box(&ink(row, 300, 70)).expect("the rig drew nothing").x
        })
    }

    /// The left gutter is where the "changes waiting" dot will go.
    #[test]
    fn a_comfortable_label_starts_after_the_gutter() {
        let at = label_ink_left(Density::Comfortable);
        assert!((17.0..24.0).contains(&at), "label ink starts at {at}: 4 padding + 14 gutter expected");
    }

    /// The row was rebuilt through `SettingRow`; its Compact layout must
    /// still start the label at the 14px padding, with no gutter.
    #[test]
    fn a_compact_label_starts_at_the_row_padding() {
        let at = label_ink_left(Density::Compact);
        assert!((14.0..20.0).contains(&at), "label ink starts at {at}: 14 padding expected");
    }

    /// The design's `padding: 12px 4px`: a row whose text is taller than
    /// the floor gets 12 above and below it, and a one-line row stays at
    /// the floor.
    #[test]
    fn a_comfortable_row_with_a_hint_has_12_above_and_below_its_text() {
        density::testing::with(Density::Comfortable, || {
            let make = || -> Element<'static, ()> {
                SettingRow::new("Label", FontScale::default())
                    .hint(hint_text("one\ntwo\nthree", FontScale::default()))
                    .control(Space::new())
                    .into()
            };
            let mut measured = make();
            let height = measure(&mut measured, 300.0).height;
            assert!(height > 64.0, "three hint lines should outgrow the floor: {height}");
            let lit = ink_box(&ink(make(), 300, height.ceil() as u32)).expect("the rig drew nothing");
            assert!(lit.y >= 12.0 - 1.0, "ink starts {} from the top", lit.y);
            assert!(height - (lit.y + lit.height) >= 12.0 - 1.0, "ink ends {} from the bottom", height - (lit.y + lit.height));
        });
    }

    // --- the bars ----------------------------------------------------------

    fn apply_bar() -> Element<'static, ()> {
        pending_bar("1 change not applied".into(), None, Some(()), (), FontScale::default())
    }

    fn undo(offer: Option<()>, note: Option<&str>) -> Element<'static, ()> {
        undo_bar("Saved".into(), offer, note.map(String::from), FontScale::default())
    }

    #[test]
    fn the_apply_bar_is_64_tall_and_its_buttons_end_on_the_column_edge() {
        density::testing::with(Density::Comfortable, || {
            // The column is 760 at 100% and scales with the font, the way
            // a page's own column does; the bar must meet it at both. The
            // 4px a control ends short of the edge scales too. (Buttons
            // take the theme's scale, not this one, so only the edges and
            // the height are asked here.)
            for (s, window) in [(1.0f32, 1000u32), (1.25, 1400)] {
                let scale = FontScale(s);
                let bar = || pending_bar("1 change not applied".into(), None, Some(()), (), scale);
                let mut measured = bar();
                assert_eq!(measure(&mut measured, window as f32).height, 64.0 * s);
                let pixels = ink(bar(), window, 90);
                // The band itself runs the whole window: ink at both edges.
                let lit = ink_box(&pixels).expect("the rig drew nothing");
                assert!(lit.x < 1.0 && lit.width > window as f32 - 2.0, "the band is {} wide from {}", lit.width, lit.x);
                let (first, last) = across(&pixels, 32.0 * s).expect("nothing on the band");
                let column = density::content_column_max(scale);
                let left = (window as f32 - column) / 2.0;
                let right = left + column;
                let pad = 4.0 * s;
                assert!((last - (right - pad)).abs() <= 1.0, "at {s} the buttons end at {last}, not {}", right - pad);
                assert!((first - (left + pad)).abs() <= 1.0, "at {s} the dot starts at {first}, not {}", left + pad);
            }
        });
    }

    /// Compact is the bar this crate always drew: outlined, padded 16
    /// across, the content spread to both. Its positions inside, not only
    /// its height, so a frame rebuilt for Comfortable cannot move them.
    #[test]
    fn a_compact_pending_bar_keeps_its_content_16_in_from_each_edge() {
        let pixels = ink(pending_bar("1 change".into(), None, Some(()), (), FontScale::default()), 600, 70);
        let w = pixels.width() as usize;
        let row = (23.0 * SCALE) as usize * w;
        let at = |x: usize| pixels.data()[(row + x) * 4..(row + x) * 4 + 3].to_vec();
        // Past the 1px outline on each side, against the bar's own fill.
        let (from, to) = ((3.0 * SCALE) as usize, w - (3.0 * SCALE) as usize);
        let fill = at(from);
        let lit: Vec<usize> = (from..to).filter(|&x| at(x) != fill).collect();
        let (first, last) = (lit[0] as f32 / SCALE, (lit[lit.len() - 1] + 1) as f32 / SCALE);
        assert!((first - 16.0).abs() <= 1.0, "the dot starts at {first}");
        assert!((last - (600.0 - 16.0)).abs() <= 1.0, "the buttons end at {last}");
    }

    /// Where, in logical pixels, the first and last pixel across the row
    /// `y` that differs from the fill at that row's left edge.
    fn across(pixels: &tiny_skia::Pixmap, y: f32) -> Option<(f32, f32)> {
        let w = pixels.width() as usize;
        let row = (y * SCALE) as usize * w;
        let at = |x: usize| pixels.data()[(row + x) * 4..(row + x) * 4 + 3].to_vec();
        let fill = at(2);
        let lit: Vec<usize> = (0..w).filter(|&x| at(x) != fill).collect();
        Some((*lit.first()? as f32 / SCALE, (*lit.last()? + 1) as f32 / SCALE))
    }

    #[test]
    fn the_undo_bar_and_the_apply_bar_are_one_frame_in_two_states() {
        for density in [Density::Compact, Density::Comfortable] {
            density::testing::with(density, || {
                let mut a = apply_bar();
                let mut u = undo(Some(()), None);
                let (ah, uh) = (measure(&mut a, 1000.0).height, measure(&mut u, 1000.0).height);
                assert!((ah - uh).abs() < 0.01, "{density:?}: apply {ah} tall, undo {uh}");
                let corner = |e: Element<'static, ()>| {
                    let p = ink(e, 1000, 70);
                    let i = ((20.0 * SCALE) as usize * p.width() as usize + (10.0 * SCALE) as usize) * 4;
                    p.data()[i..i + 3].to_vec()
                };
                assert_eq!(corner(apply_bar()), corner(undo(Some(()), None)), "{density:?}: the fills differ");
            });
        }
    }

    #[test]
    fn an_undo_the_page_refused_shows_its_reason_and_no_button() {
        assert_eq!(undo_offer(Some(1), Some("why".into())), UndoOffer::Button(1), "an offer wins over a note");
        assert_eq!(undo_offer::<()>(None, Some("why".into())), UndoOffer::Reason("why".into()));
        assert_eq!(undo_offer::<()>(None, None), UndoOffer::Nothing);
        // And drawn: with a button the ink reaches the column's right
        // end, and without one nothing does.
        density::testing::with(Density::Comfortable, || {
            let last = |e: Element<'static, ()>| across(&ink(e, 1000, 70), 32.0).expect("nothing on the band").1;
            let with_button = last(undo(Some(()), None));
            let refused = last(undo(None, Some("Undo would leave the new picture on DP-2")));
            assert!((with_button - 876.0).abs() <= 1.5, "the Undo button ends at {with_button}");
            assert!(refused < 700.0, "a refused undo drew something at {refused}: a button?");
        });
    }
}
