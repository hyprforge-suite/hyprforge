//! The shapes a settings page is built from: its header, its rows, the
//! card that leads it, and the bar that holds unapplied changes.

use super::{config_line, primary_button, scaled_text, secondary_button, Tint};
use crate::density::{self, Density};
use crate::theme::{self, spacing, surface, FontScale};
use iced::widget::{button, column, container, row, text::IntoFragment, Column, Container, Space};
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
    let title = page_title(title, scale);
    let mut header = row![title].spacing(spacing::SM + spacing::XS).align_y(iced::Alignment::Center);
    if let Some(subtitle) = subtitle {
        header = header.push(config_line(subtitle, scale));
    }
    header.into()
}

/// A page's title as `page_header` and [`page_heading`] both draw it.
fn page_title<'a>(title: impl IntoFragment<'a>, scale: FontScale) -> iced::widget::Text<'a> {
    let mut title = scaled_text(title, density::page_title_size(), scale)
        .font(iced::Font { weight: iced::font::Weight::Semibold, ..iced::Font::DEFAULT })
        .color(theme::text());
    if density::active() == Density::Comfortable {
        title = title.line_height(iced::widget::text::LineHeight::Absolute(
            scale.apply(PAGE_TITLE_LINE_COMFORTABLE).into(),
        ));
    }
    title
}

/// A page's heading: the crumb line, then the title.
///
/// The crumb line is 18 tall and always there, empty on a page with no
/// crumbs, so a title sits at the same place on every screen. Four below it
/// is the title, 28 on a 34 line.
///
/// Both start at the page's column edge — which is where a Comfortable
/// list's hairlines start, one [`density::row_gutter`] in from the list's
/// own left edge. A row's label is 4 further in than that, and so is a
/// [`section_heading`](super::section_heading).
pub fn page_heading<'a, Message: Clone + 'a>(
    crumbs: Vec<super::Crumb<Message>>,
    title: impl IntoFragment<'a>,
    scale: FontScale,
) -> Element<'a, Message> {
    container(
        column![super::crumbs::crumb_line(crumbs, scale), Space::new().height(Length::Fixed(scale.apply(4.0))), page_title(title, scale)],
    )
    .padding(iced::Padding { left: density::row_gutter(scale), ..iced::Padding::ZERO })
    .into()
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
/// sits 4px further in. So a page's title and its crumbs align with the
/// hairline, one gutter in from the list's edge ([`page_heading`] does
/// this), and a section label aligns with the row labels, 4 further in
/// ([`section_heading`](super::section_heading) does that).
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
                // The line is drawn *inside* the row's own height, over
                // its top pixel, and not as a pixel of its own between two
                // rows: the design's pitch is 64, and a hairline between
                // rows made it 65. A row's content is centred in its 64, so
                // nothing is under the line.
                if at > 0 {
                    list = list.push(iced::widget::stack![
                        row,
                        container(hairline(density::row_gutter(scale))).width(Length::Fill).align_top(Length::Fill),
                    ]);
                } else {
                    list = list.push(row);
                }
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
pub(crate) fn rule<'a, Message: 'a>(indent: f32, color: iced::Color) -> Element<'a, Message> {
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
    density::hint_base_for(density)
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
    mark: Option<Element<'a, Message>>,
    waiting: bool,
    /// Whether a Comfortable row's control may go under its label when the
    /// row is narrow. A link row's chevron never does.
    stacks: bool,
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
            mark: None,
            waiting: false,
            stacks: true,
            index: 1,
            scale,
        }
    }

    /// The label in the dim colour: a row that is not a setting but a way to
    /// more of them.
    pub(crate) fn dim_label(mut self) -> Self {
        self.label = self.label.color(theme::text_dim());
        self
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

    /// A mark before the label, 22 square, 16 from it. Comfortable draws it;
    /// a Compact row has no room set aside for one and puts it 8 before.
    pub fn mark(mut self, mark: impl Into<Element<'a, Message>>) -> Self {
        self.mark = Some(mark.into());
        self
    }

    /// This row's setting has a change that is not applied yet: a warning
    /// dot hangs in the gutter at the row's left, its right edge 12 before
    /// the label, and the label does not move for it — the gutter is there
    /// whether or not the dot is. Comfortable only; a Compact row has no
    /// gutter, so there is nowhere for it to hang.
    pub fn waiting(mut self, waiting: bool) -> Self {
        self.waiting = waiting;
        self
    }

    /// A row whose control stays on the label's line at every width: a
    /// link's chevron is the row's right edge, not a control to move.
    pub(crate) fn never_stacks(mut self) -> Self {
        self.stacks = false;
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
        let SettingRow { label, hint, control, mark, waiting, stacks, index, scale } = setting;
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
            // A slot as wide as the gutter whether or not the dot is in
            // it, so a row with changes waiting has its label where it
            // was.
            let slot: Element<'a, Message> = if waiting {
                status_dot(Tint::Warning, scale)
            } else {
                Space::new().into()
            };
            label = label.push(container(slot).width(Length::Fixed(gutter)));
            // The row's 4px padding goes here and not outside the gutter:
            // the dot hangs at the list's own left edge, which is the
            // gutter's, so its right edge is 12 before the label.
            label = label.push(Space::new().width(Length::Fixed(scale.apply(row_padding_for(density)))));
        }
        // Comfortable has no strut: the pair below holds the floor itself, so
        // a row stacked under 520 is not forced to 64 + a control.
        let mut label = if density == Density::Comfortable { label } else { label.push(strut) };
        let mark_width = if mark.is_some() { scale.apply(MARK_BOX + 16.0) } else { 0.0 };
        if let Some(mark) = mark {
            let gap = if density == Density::Comfortable { 16.0 } else { spacing::SM };
            // Comfortable: the mark sits in a 22 box whatever its own size,
            // so the label is where the pictures put it whether a page
            // draws its mark at 18, 20 or 22.
            let mark: Element<'a, Message> = if density == Density::Comfortable {
                container(mark).center(Length::Fixed(scale.apply(MARK_BOX))).into()
            } else {
                mark
            };
            label = label.push(mark).push(Space::new().width(Length::Fixed(scale.apply(gap))));
        }
        let label = label.push(left.width(Length::Fill));
        let line: Element<'a, Message> = if density == Density::Comfortable {
            // Side by side, or the control under the label's words when the
            // row is narrower than 520 (scaled with the text): decided in
            // layout, from the width the row is given.
            let mut pair = super::adaptive::Adaptive::new(label.width(Length::Fill).into(), control)
                .spacing(spacing::MD, scale.apply(8.0))
                .floor(density::setting_row_height(scale) - 2.0 * vertical)
                .squeeze(scale.apply(super::adaptive::MIN_LABEL), density::control_width(density::ControlWidth::L, scale))
                .indent(gutter + scale.apply(row_padding_for(density)) + mark_width);
            pair = if stacks {
                pair.stack_below(scale.apply(super::adaptive::STACK_BELOW), scale.apply(row_padding_for(density)))
            } else {
                pair.never_stacks()
            };
            pair.into()
        } else {
            let mut line = row![].spacing(spacing::MD).align_y(iced::Alignment::Center);
            line = line.push(label.width(Length::Fill));
            if let Some(control) = control {
                line = line.push(control);
            }
            line.into()
        };
        let row = container(line)
            .padding(iced::Padding {
                top: vertical,
                bottom: vertical,
                right: scale.apply(row_padding_for(density)),
                left: if gutter > 0.0 { 0.0 } else { scale.apply(row_padding_for(density)) },
            })
            .width(Length::Fill);
        match density {
            Density::Compact => row.style(move |_t: &iced::Theme| setting_row_style(index)).into(),
            Density::Comfortable => row.into(),
        }
    }
}

/// The box a row's or a state line's mark is centred in, at 100%.
const MARK_BOX: f32 = 22.0;

// --- link rows --------------------------------------------------------------

/// A row that opens something: its label, an optional dim state phrase,
/// and a chevron — pressable along its whole width.
///
/// The same row as [`SettingRow`] — the 64 floor, the gutter, the hairline
/// [`setting_list`] puts between neighbours — with a control that is a
/// state and a chevron instead of something to set. Home and a group's page
/// are lists of these: where each thing stands, one click to its page.
pub struct LinkRow<'a, Message> {
    label: iced::widget::text::Fragment<'a>,
    on_press: Message,
    value: Option<iced::widget::text::Fragment<'a>>,
    tone: Tint,
    hint: Option<Element<'a, Message>>,
    mark: Option<Element<'a, Message>>,
    waiting: bool,
    selected: bool,
    trailing: Vec<Element<'a, Message>>,
    scale: FontScale,
}

impl<'a, Message: Clone + 'a> LinkRow<'a, Message> {
    /// A link row saying `label` that sends `on_press` when pressed
    /// anywhere along it.
    pub fn new(label: impl IntoFragment<'a>, on_press: Message, scale: FontScale) -> Self {
        Self { label: label.into_fragment(), on_press, value: None, tone: Tint::Dim, hint: None, mark: None, waiting: false, selected: false, trailing: Vec::new(), scale }
    }

    /// Where the thing stands, in the value position: "Home-5G".
    pub fn value(mut self, value: impl IntoFragment<'a>) -> Self {
        self.value = Some(value.into_fragment());
        self
    }

    /// The value's colour: [`Tint::Dim`] (the default) or [`Tint::Warning`]
    /// for a state that needs a look. Any other role is a mistake and is
    /// drawn dim, because a link row's state is not an accent or a success.
    pub fn value_tone(mut self, tint: Tint) -> Self {
        self.tone = tint;
        self
    }

    /// A line under the label.
    pub fn hint(mut self, hint: impl Into<Element<'a, Message>>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// A 22 mark before the label.
    pub fn mark(mut self, mark: impl Into<Element<'a, Message>>) -> Self {
        self.mark = Some(mark.into());
        self
    }

    /// Something drawn after the value and before the chevron: a verb button,
    /// a small glyph — the lock and signal bars of a network. Each is in its own
    /// box, 16 from the one before it, and the last ends 20 before the chevron,
    /// where a value would end. Call it once per element, in order. A row with
    /// nothing trailing is exactly the row it was.
    pub fn trailing(mut self, element: impl Into<Element<'a, Message>>) -> Self {
        self.trailing.push(element.into());
        self
    }

    /// This row is the one Enter would open — a search result being
    /// walked through. It wears its hover look held on: the same surface a
    /// pointer over it shows, and no colour of its own.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Changes not applied on the page this opens: the gutter dot.
    pub fn waiting(mut self, waiting: bool) -> Self {
        self.waiting = waiting;
        self
    }
}

impl<'a, Message: Clone + 'a> From<LinkRow<'a, Message>> for Element<'a, Message> {
    fn from(link: LinkRow<'a, Message>) -> Self {
        let LinkRow { label, on_press, value, tone, hint, mark, waiting, selected, trailing, scale } = link;
        let color = match tone {
            Tint::Warning => theme::warning(),
            _ => theme::text_dim(),
        };
        // From the pictures, measured: the chevron's ink ends 6 short of the
        // controls' right edge, and the state ends 20 before the chevron.
        let has_trailing = !trailing.is_empty();
        // 20 between the state and the chevron; with trailing elements, 16
        // between each pair and the chevron's own 4 of left padding makes
        // the last 20 (so a verb ends where a value would).
        let mut control =
            row![].spacing(scale.apply(if has_trailing { 16.0 } else { 20.0 })).align_y(iced::Alignment::Center);
        if let Some(value) = value {
            control = control.push(scaled_text(value, density::VALUE_TEXT_BASE, scale).color(color));
        }
        for element in trailing {
            control = control.push(container(element).center_y(Length::Shrink));
        }
        control = control.push(
            container(crate::glyph::chevron(crate::glyph::Chevron::Right, scale.apply(12.0), theme::text_dim())).padding(
                iced::Padding {
                    right: scale.apply(6.0),
                    left: if has_trailing { scale.apply(4.0) } else { 0.0 },
                    ..iced::Padding::ZERO
                },
            ),
        );
        let mut line = SettingRow::new(label, scale).control(control).waiting(waiting).never_stacks();
        if let Some(hint) = hint {
            line = line.hint(hint);
        }
        if let Some(mark) = mark {
            line = line.mark(mark);
        }
        let line: Element<'a, Message> = line.into();
        button(line)
            .width(Length::Fill)
            .padding(0)
            .on_press(on_press)
            .style(move |_t: &iced::Theme, status| button::Style {
                // Selected is hovered, held: the same surface, no new colour.
                background: (selected || matches!(status, button::Status::Hovered | button::Status::Pressed))
                    .then(|| Background::Color(theme::row_tint())),
                text_color: theme::text(),
                ..button::Style::default()
            })
            .into()
    }
}

/// An empty box as wide as what a [`LinkRow`] puts after its verb: the 20
/// before the chevron, the chevron's own box (6), and its 6 of right padding.
/// A row with no page of its own puts this after its verb, so the verb ends
/// where a linked row's verb does and the two lists read as one column.
pub fn chevron_space<'a, Message: 'a>(scale: FontScale) -> Element<'a, Message> {
    Space::new().width(Length::Fixed(scale.apply(20.0 + 6.0 + 6.0))).into()
}

/// "Show 9 more" as the last row of a list: dim, pressable along its whole
/// width, no control, the row's 64 floor and the hairline above it like any
/// other. (The Kept awake by button is a control *inside* a row, not this.)
pub fn show_more_row<'a, Message: Clone + 'a>(hidden: usize, on_press: Message, scale: FontScale) -> Element<'a, Message> {
    let line: Element<'a, Message> = SettingRow::new(format!("Show {hidden} more"), scale).dim_label().never_stacks().into();
    button(line)
        .width(Length::Fill)
        .padding(0)
        .on_press(on_press)
        .style(|_t: &iced::Theme, status| button::Style {
            background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                .then(|| Background::Color(theme::row_tint())),
            text_color: theme::text_dim(),
            ..button::Style::default()
        })
        .into()
}

/// A line saying how things stand — "62%, about 3 hours left" — with an
/// optional mark before it, 16 from the words: 15, in the text colour, on
/// nothing. No fill and no border, because it is a sentence and not a
/// control; `on_press` makes it a link without making it look like one.
pub fn state_line<'a, Message: Clone + 'a>(
    mark: Option<Element<'a, Message>>,
    text: impl IntoFragment<'a>,
    on_press: Option<Message>,
    scale: FontScale,
) -> Element<'a, Message> {
    let mut line = row![].spacing(scale.apply(16.0)).align_y(iced::Alignment::Center);
    if let Some(mark) = mark {
        // A 22 box, as a row's mark is, so the words start where they do
        // beside a link row's however large the page draws its mark.
        line = line.push(container(mark).center(Length::Fixed(scale.apply(MARK_BOX))));
    }
    let line = line.push(scaled_text(text, density::ROW_TEXT_BASE, scale).color(theme::text()));
    // Level with the row labels, which is where the pictures put it: in
    // from the list's own left edge by the gutter and a row's 4px, as
    // `section_heading` is. Compact has neither.
    let indent = match density::active() {
        Density::Compact => 0.0,
        Density::Comfortable => density::row_gutter(scale) + scale.apply(4.0),
    };
    let line = container(line).padding(iced::Padding { left: indent, ..iced::Padding::ZERO });
    match on_press {
        Some(press) => button(line)
            .padding(0)
            .on_press(press)
            .style(|_t: &iced::Theme, _status| button::Style { text_color: theme::text(), ..button::Style::default() })
            .into(),
        None => line.into(),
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

    use super::super::testing::{ink, ink_box, measure, rightmost_ink_x, SCALE};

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
            // Three 64px rows: the hairlines are drawn inside them.
            assert_eq!(measure(&mut list, 600.0).height, 3.0 * 64.0);
            let pixels = ink(list, 600, 220);
            let w = pixels.width() as usize;
            let pixel = |x: f32, y: f32| {
                let i = (((y * SCALE) as usize) * w + (x * SCALE) as usize) * 4;
                pixels.data()[i..i + 3].to_vec()
            };
            // The middle of each row, clear of its label and its control.
            assert_eq!(pixel(200.0, 32.0), pixel(200.0, 32.0 + 64.0), "row 0 and row 1 share a background");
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

    /// The design's pitch is 64 from one row to the next, at every scale:
    /// the line between them is inside the row and takes no room.
    #[test]
    fn the_row_pitch_in_a_comfortable_list_is_exactly_the_row_height() {
        density::testing::with(Density::Comfortable, || {
            for s in [1.0f32, 1.25, 1.6] {
                let scale = FontScale(s);
                let rows = |n: usize| -> f32 {
                    let rows: Vec<Element<'static, ()>> = (0..n)
                        .map(|_| setting_row(1, "Label", None, Space::new().width(Length::Fixed(10.0)), scale))
                        .collect();
                    let mut list: Element<'static, ()> = setting_list(rows).into();
                    measure(&mut list, 900.0).height
                };
                let pitch = rows(4) - rows(3);
                assert!((pitch - 64.0 * s).abs() < 0.01, "the pitch is {pitch} at {s}");
                let mut links: Element<'static, ()> = setting_list((0..3).map(|_| LinkRow::new("Label", (), scale).into())).into();
                assert!((measure(&mut links, 900.0).height - 3.0 * 64.0 * s).abs() < 0.01, "link rows too");
            }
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
                let height = measure(&mut plain, 900.0).height;
                assert!((height - 64.0 * s).abs() < 0.01, "a one-line row is {height} tall at {s}");
            }

            let tall_hint: Element<'_, ()> = Space::new().height(Length::Fixed(90.0)).into();
            let mut with_hint: Element<'_, ()> =
                SettingRow::new("Label", scale).hint(tall_hint).control(Space::new()).into();
            let height = measure(&mut with_hint, 600.0).height;
            assert!(height >= 90.0 + 15.0, "the row is {height}: the hint was clipped to fit");
            // And the label is drawn: the rig is not blind.
            let lit = ink_box(&ink(with_hint, 600, 160));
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

    // --- links, the dot, the state line ------------------------------------

    fn dropdown_row() -> Element<'static, ()> {
        let scale = FontScale::default();
        let control = super::super::dropdown(vec!["a".to_string()], Some("a".to_string()), |_| (), density::ControlWidth::M, scale);
        setting_row(1, "Label", None, control, scale)
    }

    fn link_row(value: &'static str) -> Element<'static, ()> {
        LinkRow::new("Label", (), FontScale::default()).value(value).into()
    }

    /// Measured off the approved pictures (s01, s04, s05): a link row's
    /// chevron ink ends 6 short of where a dropdown ends — the chevron
    /// is drawn in a 12 box whose ink sits in from its edge — and the state
    /// phrase ends 20 before the chevron's ink starts.
    #[test]
    fn a_link_rows_chevron_ends_6_short_of_the_controls_right_edge() {
        density::testing::with(Density::Comfortable, || {
            let edge = |e| rightmost_ink_x(&ink(e, 600, 70)).expect("the rig drew nothing");
            let (link, drop) = (edge(link_row("Home-5G")), edge(dropdown_row()));
            assert!((drop - link - 6.0).abs() <= 1.0, "chevron ends at {link}, the dropdown at {drop}");
            // The value's right ink, left of the chevron's ink, 20 clear.
            let pixels = ink(link_row("Home-5G"), 600, 70);
            let w = pixels.width() as usize;
            let lit_cols: Vec<usize> = (0..w).filter(|&x| (20..50).any(|y| pixels.data()[((y as f32 * SCALE) as usize * w + x) * 4..][..3] != [0, 0, 0][..])).collect();
            // Runs of ink: the last two are the value and the chevron.
            let mut runs: Vec<(usize, usize)> = Vec::new();
            for x in lit_cols {
                match runs.last_mut() {
                    Some(r) if x <= r.1 + (3.0 * SCALE) as usize => r.1 = x,
                    _ => runs.push((x, x)),
                }
            }
            let (value, chevron) = (runs[runs.len() - 2], runs[runs.len() - 1]);
            let gap = (chevron.0 - value.1) as f32 / SCALE;
            assert!((gap - 20.0).abs() <= 2.0, "the value ends {gap} before the chevron");
        });
    }

    /// A row Enter would open wears the hover look held on — the row tint
    /// the pointer shows, no colour of its own — in both densities.
    #[test]
    fn a_selected_link_row_wears_the_hover_surface_and_an_unselected_one_does_not() {
        for density in [Density::Compact, Density::Comfortable] {
            density::testing::with(density, || {
                let pixel = |e: Element<'static, ()>| {
                    let p = ink(e, 400, 70);
                    let w = p.width() as usize;
                    p.data()[(((32.0 * SCALE) as usize) * w + (200.0 * SCALE) as usize) * 4..][..4].to_vec()
                };
                let row = |selected| -> Element<'static, ()> { LinkRow::new("Label", (), FontScale::default()).selected(selected).into() };
                let tint: Element<'static, ()> = container(Space::new())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(|_t: &iced::Theme| container::Style { background: Some(Background::Color(theme::row_tint())), ..container::Style::default() })
                    .into();
                assert_ne!(pixel(row(true)), pixel(row(false)), "{density:?}: selection is invisible");
                assert_eq!(pixel(row(true)), pixel(tint), "{density:?}: selected is not the row tint");
                assert_eq!(pixel(row(false))[..3], [0, 0, 0], "{density:?}: an unselected row has a fill");
            });
        }
    }

    /// A state line's words start where a link row's do, however big a
    /// mark the page hands it: it sits in a 22 box.
    #[test]
    fn a_state_lines_words_start_after_a_22_box_whatever_the_mark() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            let box_of = |side: f32| -> Element<'static, ()> {
                Space::new().width(Length::Fixed(side)).height(Length::Fixed(side)).into()
            };
            let left = |mark: Option<Element<'static, ()>>| ink_box(&ink(state_line(mark, "Label", None, scale), 400, 40)).expect("the rig drew nothing").x;
            let bare = left(None);
            for side in [18.0, 20.0, 22.0] {
                let shift = left(Some(box_of(side))) - bare;
                assert!((shift - 38.0).abs() <= 0.7, "a {side} mark moved the words {shift}, not 22 + 16");
            }
        });
    }


    /// The whole row is the button: a press on its empty middle, past the
    /// label and short of the value, still goes.
    #[test]
    fn a_link_row_presses_anywhere_along_it() {
        density::testing::with(Density::Comfortable, || {
            for at in [iced::Point::new(10.0, 32.0), iced::Point::new(200.0, 32.0), iced::Point::new(380.0, 10.0)] {
                let row: Element<'static, u8> = LinkRow::new("Label", 3u8, FontScale::default()).value("Home-5G").into();
                let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(400.0, 70.0), row);
                use iced::mouse::{Button, Event as M};
                sim.point_at(at);
                let _ = sim.simulate([
                    iced::Event::Mouse(M::CursorMoved { position: at }),
                    iced::Event::Mouse(M::ButtonPressed(Button::Left)),
                    iced::Event::Mouse(M::ButtonReleased(Button::Left)),
                ]);
                let sent: Vec<u8> = sim.into_messages().collect();
                assert_eq!(sent, vec![3], "a press at {at:?}");
            }
        });
    }

    fn label_left(density: Density, build: impl Fn() -> Element<'static, ()>) -> f32 {
        density::testing::with(density, || ink_box(&ink(build(), 400, 70)).expect("the rig drew nothing").x)
    }

    /// The dot hangs in the gutter, its right edge 12 before the label, and
    /// the label is exactly where it was without it.
    #[test]
    fn the_waiting_dot_sits_12_left_of_the_label_and_the_label_does_not_move() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            let plain = || -> Element<'static, ()> { SettingRow::new("Label", scale).control(Space::new()).into() };
            let waiting = || -> Element<'static, ()> { SettingRow::new("Label", scale).control(Space::new()).waiting(true).into() };
            let without = ink_box(&ink(plain(), 600, 70)).expect("the rig drew nothing").x;
            let pixels = ink(waiting(), 600, 70);
            let with = ink_box(&pixels).expect("the rig drew nothing");
            // The dot is the first ink: its left edge is the row's.
            assert!(with.x < 1.0, "the dot starts at {}", with.x);
            // Its width: the lit run along its middle row.
            let w = pixels.width() as usize;
            let y = (32.0 * SCALE) as usize;
            let lit = |x: usize| pixels.data()[(y * w + x) * 4..][..3] != [0, 0, 0][..];
            let run = (0..w).take_while(|&x| lit(x)).count() as f32 / SCALE;
            assert!((run - 6.0).abs() <= 1.0, "the dot is {run} wide");
            // Label ink, past the dot: first lit pixel after the dot's run.
            let after = (((run + 1.0) * SCALE) as usize..w).find(|&x| lit(x)).expect("no label") as f32 / SCALE;
            assert!((after - without).abs() <= 0.7, "the label moved: {after} against {without}");
            assert!((after - run - 12.0).abs() <= 2.0, "the label is {} after the dot", after - run);
        });
    }

    #[test]
    fn a_link_rows_label_starts_16_after_its_22_mark() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            let blank = || -> Element<'static, ()> { Space::new().width(Length::Fixed(22.0)).height(Length::Fixed(22.0)).into() };
            let marked = || -> Element<'static, ()> { LinkRow::new("Label", (), scale).mark(blank()).into() };
            let bare = || -> Element<'static, ()> { LinkRow::new("Label", (), scale).into() };
            let shift = label_left(Density::Comfortable, marked) - label_left(Density::Comfortable, bare);
            assert!((shift - 38.0).abs() <= 0.7, "the label moved {shift} for a 22 mark and 16 of gap");
        });
    }

    /// No card: only the words and the glyph are inked, and the rest of the
    /// row is the page.
    #[test]
    fn the_state_line_has_no_card_behind_it() {
        density::testing::with(Density::Comfortable, || {
            let line: Element<'static, ()> = state_line(None, "62%, about 3 hours left", None, FontScale::default());
            let pixels = ink(line, 400, 40);
            let lit = ink_box(&pixels).expect("the rig drew nothing");
            assert!(lit.width < 250.0, "ink spans {}: a fill behind the words", lit.width);
            let w = pixels.width() as usize;
            let at = |x: f32, y: f32| pixels.data()[(((y * SCALE) as usize) * w + (x * SCALE) as usize) * 4..][..3].to_vec();
            assert_eq!(at(390.0, 5.0), vec![0, 0, 0]);
            assert_eq!(at(390.0, 30.0), vec![0, 0, 0]);
        });
    }

    /// Dim is the state's default and the warning colour is for one that
    /// needs a look: R above B is the warning's yellow, B above R the dim's
    /// grey-blue. (The rig's pixels are BGRA.)
    #[test]
    fn a_warning_value_is_the_warning_colour_and_a_plain_one_is_dim() {
        density::testing::with(Density::Comfortable, || {
            let warmth = |tone: Tint| {
                let row: Element<'static, ()> = LinkRow::new("", (), FontScale::default()).value("Needs a look").value_tone(tone).into();
                let pixels = ink(row, 400, 70);
                let w = pixels.width() as usize;
                // The value's own region, left of the chevron.
                let (mut warm, mut n) = (0i64, 0);
                for y in 0..pixels.height() as usize {
                    for x in (200.0 * SCALE) as usize..(370.0 * SCALE) as usize {
                        let p = &pixels.data()[(y * w + x) * 4..][..4];
                        if p[2] > 100 || p[0] > 100 {
                            warm += p[2] as i64 - p[0] as i64;
                            n += 1;
                        }
                    }
                }
                assert!(n > 0, "the rig drew no value");
                warm / n
            };
            assert!(warmth(Tint::Warning) > 30, "warning is not yellow");
            assert!(warmth(Tint::Dim) < 0, "a plain value is not the dim grey-blue");
        });
    }

    /// The three left edges, drawn together: a page's title and crumb at
    /// the column edge where the hairlines start, and a section label and a
    /// row's label 4 further in, level with each other.
    #[test]
    fn the_title_aligns_with_the_hairlines_and_the_section_label_with_the_row_labels() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            // Each drawn alone at the same x origin, so the first ink in
            // each is that piece's own left edge.
            let left = |e: Element<'static, ()>| ink_box(&ink(e, 500, 200)).expect("the rig drew nothing").x;
            let title = left(page_heading(Vec::new(), "Illustrations", scale));
            let section = left(super::super::section_heading("Label", scale));
            let row_label = left(setting_list([setting_row(1, "Label", None, Space::new(), scale)]).into());
            // Two rows: the hairline between them is the leftmost ink.
            let hairline = left(
                setting_list([
                    setting_row(1, "Label", None, Space::new(), scale),
                    setting_row(1, "Label", None, Space::new(), scale),
                ])
                .into(),
            );
            assert!((hairline - 14.0).abs() <= 0.7, "the hairline starts at {hairline}");
            assert!((title - hairline).abs() <= 3.5, "the title starts at {title}, the hairline at {hairline}");
            assert!((section - hairline - 4.0).abs() <= 2.5, "the section label starts at {section}");
            assert!((section - row_label).abs() <= 1.5, "section label {section}, row label {row_label}");
            // And a state line is level with the row labels too, not in
            // the gutter.
            let state = left(state_line(None, "Label", None, scale));
            assert!((state - row_label).abs() <= 1.5, "state line {state}, row label {row_label}");
        });
    }

    // --- narrow rows ------------------------------------------------------

    fn dropdown_for(scale: FontScale) -> Element<'static, ()> {
        super::super::dropdown(vec!["a".to_string()], Some("a".to_string()), |_| (), density::ControlWidth::M, scale)
    }

    /// A row of `width` laid out, as `(its height, rightmost ink)` is not
    /// needed: layout alone says whether it stacked.
    fn row_height_at(scale: FontScale, width: f32, control: Element<'static, ()>) -> f32 {
        let mut row = setting_row(1, "Label", None, control, scale);
        measure(&mut row, width).height
    }

    /// Under 520 — scaled with the text, as larger type needs more room
    /// before a label and its control can share a line — a *wide* control
    /// goes under the label; at 520 and over it stays on the line, and the
    /// row is the 64 floor (scaled) it always was. (Width L is the control
    /// here: it leaves the label under 240 anywhere below the edge.)
    #[test]
    fn below_520_a_wide_controls_row_stacks_and_at_520_it_stays_on_the_line() {
        density::testing::with(Density::Comfortable, || {
            for s in [1.0f32, 1.25, 1.6] {
                let scale = FontScale(s);
                let edge = 520.0 * s;
                let inline = 64.0 * s;
                let wide = || -> Element<'static, ()> {
                    super::super::dropdown(vec!["a".to_string()], Some("a".to_string()), |_| (), density::ControlWidth::L, scale)
                };
                for (width, stacked) in [(edge - 1.0, true), (edge, false), (edge + 1.0, false), (edge * 0.8, true), (edge * 1.4, false)] {
                    let height = row_height_at(scale, width, wide());
                    if stacked {
                        assert!(height > inline + 8.0 * s, "{width} wide at {s}: {height} tall, not stacked");
                    } else {
                        assert!((height - inline).abs() < 0.01, "{width} wide at {s}: {height} tall, not the {inline} floor");
                    }
                }
            }
        });
    }

    /// Only a row whose label would be squeezed moves its control: a switch
    /// and a short field never leave their label, at any width Settings runs
    /// at, and a medium control moves once the label would get under 240.
    #[test]
    fn a_short_control_stays_on_the_line_and_a_wide_one_moves_when_the_label_would_be_squeezed() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            let switch = || -> Element<'static, ()> { super::super::toggle(true, scale).on_toggle(|_| ()).into() };
            let short = || -> Element<'static, ()> {
                super::super::text_field("1", "22", density::ControlWidth::S, scale).on_input(|_| ()).into()
            };
            for width in [400.0, 320.0] {
                assert!((row_height_at(scale, width, switch()) - 64.0).abs() < 0.01, "a switch left its label at {width}");
            }
            assert!((row_height_at(scale, 400.0, short()) - 64.0).abs() < 0.01, "an S field left its label at 400");
            // M: inline while the label keeps 240 (519 and 500), moved below.
            assert!((row_height_at(scale, 519.0, dropdown_for(scale)) - 64.0).abs() < 0.01);
            assert!(row_height_at(scale, 400.0, dropdown_for(scale)) > 64.0 + 8.0);
            // L: moved at 519.
            let long = || super::super::dropdown(vec!["a".to_string()], Some("a".to_string()), |_| (), density::ControlWidth::L, scale);
            assert!(row_height_at(scale, 519.0, long()) > 64.0 + 8.0);
            // A link row never moves anything.
            let mut link: Element<'static, ()> = LinkRow::new("Label", (), scale).value("State").into();
            assert!((measure(&mut link, 300.0).height - 64.0).abs() < 0.01);
        });
    }

    /// A control that asks for the whole width with no cap of its own is
    /// held to width L, so it cannot take the label's room; and a row given
    /// no width at all is a finite row.
    #[test]
    fn a_greedy_control_is_capped_and_an_unbounded_row_is_finite() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            let greedy = || -> Element<'static, ()> {
                iced::widget::container(Space::new())
                    .width(Length::Fill)
                    .height(Length::Fixed(36.0))
                    .style(|_t: &iced::Theme| container::Style {
                        background: Some(Background::Color(iced::Color::WHITE)),
                        ..container::Style::default()
                    })
                    .into()
            };
            // Wide and inline: the fill is 360, not the row's width, and the label is drawn.
            let pixels = ink(setting_row(1, "Label", None, greedy(), scale), 900, 70);
            let w = pixels.width() as usize;
            let y = (35.0 * SCALE) as usize;
            let lit: Vec<usize> = (0..w).filter(|&x| pixels.data()[(y * w + x) * 4..][..3] == [255, 255, 255]).collect();
            let wide = (*lit.last().unwrap() + 1 - lit[0]) as f32 / SCALE;
            assert!((wide - 360.0).abs() <= 1.5, "a greedy control is {wide} wide");
            let mut row = setting_row(1, "Label", None, greedy(), scale);
            assert!(measure(&mut row, 900.0).height - 64.0 < 0.01);
            // No width at all: the pair itself (a container above it would
            // pass the infinity on) is finite, and inline.
            let mut free: Element<'static, ()> = super::super::adaptive::Adaptive::new(
                scaled_text("Label", 15.0, scale).into(),
                Some(greedy()),
            )
            .floor(40.0)
            .squeeze(240.0, 360.0)
            .stack_below(520.0, 4.0)
            .into();
            let size = super::super::testing::measure_unbounded(&mut free);
            assert!(size.width.is_finite() && size.height.is_finite(), "{size:?}");
            assert!((size.height - 40.0).abs() < 0.01, "an unbounded pair is {} tall", size.height);
        });
    }

    /// Stacked, the control sits under the label's words, left-aligned at
    /// its own width — never stretched across the row.
    #[test]
    fn a_stacked_control_is_left_under_the_label_at_its_own_width() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            let pixels = ink(setting_row(1, "Label", None, dropdown_for(scale), scale), 400, 140);
            let w = pixels.width() as usize;
            // The lower part of the row, where the control is: its ink box.
            let lit_in = |y0: f32, y1: f32| {
                let cols: Vec<usize> = (0..w)
                    .filter(|&x| (((y0 * SCALE) as usize)..((y1 * SCALE) as usize)).any(|y| pixels.data()[(y * w + x) * 4..][..3] != [0, 0, 0][..]))
                    .collect();
                (*cols.first().expect("nothing drawn") as f32 / SCALE, (*cols.last().unwrap() + 1) as f32 / SCALE)
            };
            let (left, right) = lit_in(50.0, 100.0);
            // 12 + label 19.5 + 8 = 39.5: the control from there, 36 tall.
            assert!((left - 18.0).abs() <= 1.5, "the control starts at {left}, under the label at 18");
            assert!((right - left - 240.0).abs() <= 1.5, "the control is {} wide, not its own 240", right - left);
        });
    }

    /// Under a label with a mark, the control starts under the words and
    /// not under the mark; a hint sits between.
    #[test]
    fn a_stacked_control_starts_under_the_words_after_a_mark() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            let blank = || -> Element<'static, ()> { Space::new().width(Length::Fixed(22.0)).height(Length::Fixed(22.0)).into() };
            let row: Element<'static, ()> =
                SettingRow::new("Label", scale).mark(blank()).hint(hint_text("a hint", scale)).control(dropdown_for(scale)).into();
            let pixels = ink(row, 480, 160);
            let w = pixels.width() as usize;
            let left = (0..w)
                .find(|&x| (((70.0 * SCALE) as usize)..((120.0 * SCALE) as usize)).any(|y| pixels.data()[(y * w + x) * 4..][..3] != [0, 0, 0][..]))
                .expect("no control") as f32
                / SCALE;
            assert!((left - (18.0 + 22.0 + 16.0)).abs() <= 1.5, "the control starts at {left}");
        });
    }

    /// The line between stacked rows is still at the top of the lower one,
    /// and the rows still sit end to end.
    #[test]
    fn stacked_rows_keep_their_hairline_at_the_top_and_sit_end_to_end() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            let two = || -> Element<'static, ()> {
                setting_list([
                    setting_row(1, "One", None, dropdown_for(scale), scale),
                    setting_row(1, "Two", None, dropdown_for(scale), scale),
                ])
                .into()
            };
            let one = row_height_at(scale, 400.0, dropdown_for(scale));
            let mut list = two();
            assert!((measure(&mut list, 400.0).height - 2.0 * one).abs() < 0.01, "the list is not two rows end to end");
            let pixels = ink(two(), 400, 260);
            let w = pixels.width() as usize;
            let at = |x: f32, y: f32| pixels.data()[(((y * SCALE) as usize) * w + (x * SCALE) as usize) * 4..][..3].to_vec();
            assert_ne!(at(300.0, one + 0.3), vec![0, 0, 0], "no hairline at the top of the second row");
            assert_eq!(at(300.0, one - 6.0), vec![0, 0, 0], "ink above the hairline where the first row is empty");
        });
    }

    /// Compact has no stacking: it is the row it always was at any width.
    #[test]
    fn a_compact_row_never_stacks() {
        let scale = FontScale::default();
        let mut narrow = setting_row(1, "Label", None, dropdown_for(scale), scale);
        let mut wide = setting_row(1, "Label", None, dropdown_for(scale), scale);
        assert!((measure(&mut narrow, 400.0).height - measure(&mut wide, 900.0).height).abs() < 0.01);
    }

    // --- trailing glyphs, chevron space, Show N more ----------------------

    /// A solid red box: the one colour nothing else in a row is, so its
    /// edges can be found.
    fn red_box(w: f32, h: f32) -> Element<'static, ()> {
        iced::widget::container(Space::new())
            .width(Length::Fixed(w))
            .height(Length::Fixed(h))
            .style(|_t: &iced::Theme| container::Style {
                background: Some(Background::Color(iced::Color::from_rgb(1.0, 0.0, 0.0))),
                ..container::Style::default()
            })
            .into()
    }

    /// The runs of pure red across the middle of a drawing, as logical
    /// `(left, right)` pairs. (The rig's pixels are BGRA.)
    fn red_runs(pixels: &tiny_skia::Pixmap) -> Vec<(f32, f32)> {
        let w = pixels.width() as usize;
        let y = (32.0 * SCALE) as usize;
        let red = |x: usize| pixels.data()[(y * w + x) * 4..][..3] == [0, 0, 255];
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for x in (0..w).filter(|&x| red(x)) {
            match runs.last_mut() {
                Some(r) if x == r.1 + 1 => r.1 = x,
                _ => runs.push((x, x)),
            }
        }
        runs.into_iter().map(|(a, b)| (a as f32 / SCALE, (b + 1) as f32 / SCALE)).collect()
    }

    /// A row with nothing trailing is the row it was: pixel for pixel the
    /// old tree, a state and a chevron 20 apart.
    #[test]
    fn a_link_row_with_nothing_trailing_draws_exactly_as_before() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            let now: Element<'static, ()> = LinkRow::new("Label", (), scale).value("Home-5G").into();
            let before: Element<'static, ()> = {
                let control = row![
                    scaled_text("Home-5G", density::VALUE_TEXT_BASE, scale).color(theme::text_dim()),
                    container(crate::glyph::chevron(crate::glyph::Chevron::Right, 12.0, theme::text_dim()))
                        .padding(iced::Padding { right: 6.0, ..iced::Padding::ZERO }),
                ]
                .spacing(20.0)
                .align_y(iced::Alignment::Center);
                let line: Element<'static, ()> = SettingRow::new("Label", scale).control(control).never_stacks().into();
                iced::widget::button(line)
                    .width(Length::Fill)
                    .padding(0)
                    .on_press(())
                    .style(|_t: &iced::Theme, _s| iced::widget::button::Style { text_color: theme::text(), ..Default::default() })
                    .into()
            };
            assert!(ink(now, 600, 70).data() == ink(before, 600, 70).data(), "a link row with nothing trailing changed");
        });
    }

    /// Trailing elements are 16 apart, and the last ends 20 before the
    /// chevron — where a state phrase would end.
    #[test]
    fn a_link_rows_trailing_glyphs_sit_before_its_chevron_sixteen_apart() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            let row: Element<'static, ()> =
                LinkRow::new("Label", (), scale).trailing(red_box(10.0, 10.0)).trailing(red_box(14.0, 10.0)).into();
            let pixels = ink(row, 600, 70);
            let runs = red_runs(&pixels);
            assert_eq!(runs.len(), 2, "{runs:?}");
            assert!((runs[1].0 - runs[0].1 - 16.0).abs() <= 1.0, "the glyphs are {} apart", runs[1].0 - runs[0].1);
            // The chevron's ink: the first non-red lit pixel after the last box.
            let w = pixels.width() as usize;
            let after = ((runs[1].1 + 2.0) * SCALE) as usize;
            // The chevron's arms are at its top and bottom: look down the whole column.
            let chevron = (after..w)
                .find(|&x| (((20.0 * SCALE) as usize)..((50.0 * SCALE) as usize)).any(|y| pixels.data()[(y * w + x) * 4..][..3] != [0, 0, 0][..]))
                .expect("no chevron") as f32
                / SCALE;
            assert!((chevron - runs[1].1 - 20.0).abs() <= 2.0, "the chevron is {} after the last glyph: runs {runs:?}", chevron - runs[1].1);
        });
    }

    /// A verb on a row with no page of its own, followed by `chevron_space`,
    /// ends where a verb on a linked row does: the two lists read as one column.
    #[test]
    fn a_verb_on_a_row_without_a_page_ends_where_a_verb_on_a_row_with_one_does() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            let linked: Element<'static, ()> = LinkRow::new("Label", (), scale).trailing(red_box(60.0, 30.0)).into();
            let unlinked: Element<'static, ()> =
                SettingRow::new("Label", scale).control(row![red_box(60.0, 30.0), chevron_space::<()>(scale)]).into();
            let (a, b) = (red_runs(&ink(linked, 600, 70)), red_runs(&ink(unlinked, 600, 70)));
            assert!((a[0].1 - b[0].1).abs() <= 1.0, "linked ends at {}, unlinked at {}", a[0].1, b[0].1);
        });
    }

    fn pressed_at(element: Element<'static, u8>, at: iced::Point) -> Vec<u8> {
        let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(600.0, 70.0), element);
        use iced::mouse::{Button, Event as M};
        sim.point_at(at);
        let _ = sim.simulate([
            iced::Event::Mouse(M::CursorMoved { position: at }),
            iced::Event::Mouse(M::ButtonPressed(Button::Left)),
            iced::Event::Mouse(M::ButtonReleased(Button::Left)),
        ]);
        sim.into_messages().collect()
    }

    #[test]
    fn show_more_says_how_many_are_hidden_and_presses_along_its_whole_width() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            let mut sim = iced_test::Simulator::with_size(
                iced::Settings::default(),
                iced::Size::new(600.0, 70.0),
                show_more_row(9, 4u8, scale),
            );
            assert!(sim.find("Show 9 more").is_ok(), "it does not say how many are hidden");
            let _ = sim.click("Show 9 more");
            assert_eq!(sim.into_messages().collect::<Vec<u8>>(), vec![4]);
            for x in [10.0, 300.0, 590.0] {
                assert_eq!(pressed_at(show_more_row(9, 4u8, scale), iced::Point::new(x, 32.0)), vec![4], "a press at {x}");
            }
        });
    }

    /// One row, the 64 floor, and nothing at its right: no control, no chevron.
    #[test]
    fn a_show_more_row_is_one_row_tall_and_has_no_control() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            let mut row: Element<'static, ()> = show_more_row(3, (), scale);
            assert!((measure(&mut row, 600.0).height - 64.0).abs() < 0.01);
            let drawn = ink_box(&ink(show_more_row(3, (), scale), 600, 70)).expect("the rig drew nothing");
            assert!(drawn.x + drawn.width < 250.0, "ink reaches {}: a control or a chevron", drawn.x + drawn.width);
        });
    }
}
