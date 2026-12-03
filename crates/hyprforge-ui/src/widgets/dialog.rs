//! The form dialog: anything more than a switch or a dropdown opens a card
//! over the page, not a form that unfolds under its row.
//!
//! A [`FormDialog`] is a title, the page's own setting rows, a sentence of
//! danger or of error, and a foot of Cancel and a verb. A picker is the same
//! card with a [`picker_list`] as its body. [`dialog_layer`] lays one over a
//! whole window on the dim layer `scrim` draws, and centres it on the
//! content pane — where the row that opened it is.
//!
//! What this file does not do is decide anything about *what* is being
//! edited: the host owns the messages, the staging and the Escape and Enter
//! keys (it asks [`dialog_key`] what a key means, and [`FormDialog`] what
//! each of the two would send). `confirm_dialog` stays for a plain yes or no.
//!
//! Nothing here reads or logs a keystroke. A Wi-Fi password is typed into
//! one of these, so `Debug` for [`FormDialog`] and [`PickerChoice`] is
//! written by hand and prints neither the messages nor the elements — a
//! message may carry what was typed — and [`dialog_key`] reads named keys
//! only.

use super::scrim::dim_layer;
use super::{scaled_text, secondary_button, setting_list, selectable_row_style};
use crate::density::{self, Density};
use crate::theme::{self, spacing, surface, FontScale};
use iced::advanced::layout::{Limits, Node};
use iced::advanced::mouse;
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget};
use iced::widget::{button, column, container, opaque, row, scrollable, stack, text, Space};
use iced::{Background, Border, Element, Event, Length, Padding, Point, Rectangle, Size, Vector};

/// A dialog's card is this wide at 100%, on a pane wide enough for it.
pub const DIALOG_WIDTH_BASE: f32 = 600.0;
/// A pane narrower than this (at 100%) gets a dialog that fills it, edge
/// to edge and top to bottom, its foot pinned to the bottom like the
/// Apply bar.
pub const DIALOG_NARROW_PANE: f32 = 640.0;
/// The title's size, on a 26 line.
pub const DIALOG_TITLE_BASE: f32 = 20.0;
/// A picker's list scrolls inside this height, whatever it holds, so the
/// foot never moves as a search narrows it.
pub const PICKER_LIST_HEIGHT_BASE: f32 = 320.0;

/// The title's line, at 100%.
const TITLE_LINE_BASE: f32 = 26.0;
/// What a dialog keeps clear of the window's edges, at 100%.
const WINDOW_MARGIN_BASE: f32 = 24.0;
/// A picker row's least height, as a setting row's.
const CHOICE_FLOOR_BASE: f32 = 64.0;

/// Whether a pane this wide gets the full-pane dialog.
pub fn dialog_fills_pane(pane_width: f32, scale: FontScale) -> bool {
    pane_width < scale.apply(DIALOG_NARROW_PANE)
}

/// The card's width for a pane this wide: 600, or the pane less 24 either
/// side if that is less, or the whole pane when it fills it.
pub fn dialog_width(pane_width: f32, scale: FontScale) -> f32 {
    if dialog_fills_pane(pane_width, scale) {
        pane_width
    } else {
        scale.apply(DIALOG_WIDTH_BASE).min(pane_width - 2.0 * scale.apply(WINDOW_MARGIN_BASE))
    }
}

/// What a key means to an open dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKey {
    /// Escape: close it and keep nothing.
    Cancel,
    /// Enter: do the verb — when it can be pressed; the host asks
    /// [`FormDialog::confirm_message`].
    Confirm,
}

/// What `key` means to an open dialog, from the key alone.
///
/// Only the two named keys that produce no text a dialog would want:
/// CLAUDE.md's rule is `key` to recognise Enter and Escape and `text` for
/// typing, and a character key is never read here at all — not matched,
/// not returned, not logged.
pub fn dialog_key(key: &iced::keyboard::Key) -> Option<DialogKey> {
    use iced::keyboard::key::Named;
    match key {
        iced::keyboard::Key::Named(Named::Escape) => Some(DialogKey::Cancel),
        iced::keyboard::Key::Named(Named::Enter) => Some(DialogKey::Confirm),
        _ => None,
    }
}

/// The verb, as it is drawn.
struct Verb<M> {
    label: String,
    /// `None`: drawn and not pressable.
    on_press: Option<M>,
    /// Running: not pressable whatever `on_press` says.
    busy: bool,
}

/// One part of the body, in the order it was added.
enum Part<'a, M> {
    Row(Element<'a, M>),
    Body(Element<'a, M>),
}

/// A form dialog: a title, setting rows, an optional danger sentence or
/// error, and a foot of Cancel and a verb. Built a part at a time like
/// `SettingRow`. Holds its messages so the host can wire Escape and Enter
/// to the same ones the buttons send.
///
/// Fields inside take no `on_submit`: Enter is the host's, through
/// [`dialog_key`] and [`FormDialog::confirm_message`], so that it does the
/// verb only while the verb can be pressed. Pass the theme's own font scale
/// to [`FormDialog::view`] and to every row built for it — the layer's margin
/// reads the theme's, and the two must agree.
///
/// No verb is drawn until [`FormDialog::verb`] or [`FormDialog::busy`]
/// is called: a dialog with nothing to confirm has Cancel alone.
pub struct FormDialog<'a, M> {
    title: String,
    on_cancel: M,
    parts: Vec<Part<'a, M>>,
    danger: Option<String>,
    error: Option<String>,
    verb: Option<Verb<M>>,
    cancel_label: String,
    remove: Option<(String, M)>,
}

impl<M> std::fmt::Debug for FormDialog<'_, M> {
    /// The title, how many parts, and whether the verb could be pressed.
    /// Never the messages or the elements: a message can be carrying what
    /// a person typed into a field, and a password is not to be found in a
    /// debug dump.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormDialog")
            .field("title", &self.title)
            .field("parts", &self.parts.len())
            .field("verb_pressable", &self.verb.as_ref().is_some_and(|v| v.on_press.is_some() && !v.busy))
            .finish_non_exhaustive()
    }
}

impl<'a, M: Clone + 'a> FormDialog<'a, M> {
    /// A dialog titled with what it will do or names ("Add a variable",
    /// "Connect to Cafe Slytherin"); `on_cancel` is what Cancel, Escape
    /// and a press on the dim layer all send.
    pub fn new(title: impl Into<String>, on_cancel: M) -> Self {
        Self {
            title: title.into(),
            on_cancel,
            parts: Vec::new(),
            danger: None,
            error: None,
            verb: None,
            cancel_label: "Cancel".to_string(),
            remove: None,
        }
    }

    /// A setting row, in order — a `SettingRow` or a `LinkRow`. Rows added
    /// one after another share one list, with its hairlines.
    pub fn row(mut self, row: impl Into<Element<'a, M>>) -> Self {
        self.parts.push(Part::Row(row.into()));
        self
    }

    /// Something that is not a row: a picker list, a grid, a search field.
    /// Stands on its own between the rows around it.
    pub fn body(mut self, element: impl Into<Element<'a, M>>) -> Self {
        self.parts.push(Part::Body(element.into()));
        self
    }

    /// One plain sentence of what could go wrong, in the warning colour
    /// after the rows and before the foot. Nothing to tick: the sentence
    /// is the warning, and the verb keeps its ordinary look.
    pub fn danger(mut self, sentence: impl Into<String>) -> Self {
        self.danger = Some(sentence.into());
        self
    }

    /// What a verb's failure said, where the danger sentence would be:
    /// while set it replaces `danger`, never beside it.
    pub fn error(mut self, sentence: impl Into<String>) -> Self {
        self.error = Some(sentence.into());
        self
    }

    /// The verb, named for the act. `None` draws it and makes it not
    /// pressable (a field refused, a clash).
    pub fn verb(mut self, label: impl Into<String>, on_press: Option<M>) -> Self {
        self.verb = Some(Verb { label: label.into(), on_press, busy: false });
        self
    }

    /// The verb while it runs: "Connecting…", not pressable. Cancel stays.
    pub fn busy(mut self, label: impl Into<String>) -> Self {
        let on_press = self.verb.take().and_then(|v| v.on_press);
        self.verb = Some(Verb { label: label.into(), on_press, busy: true });
        self
    }

    /// Cancel's words, for a dialog where "Cancel" would be wrong
    /// ("Don't allow"). The default is "Cancel".
    pub fn cancel_label(mut self, label: impl Into<String>) -> Self {
        self.cancel_label = label.into();
        self
    }

    /// Cancel alone: a dialog with nothing to confirm.
    pub fn without_verb(mut self) -> Self {
        self.verb = None;
        self
    }

    /// A dialog that removes the thing it edits puts Remove at the foot's
    /// left edge, so it is never where the verb is.
    pub fn remove(mut self, label: impl Into<String>, on_press: M) -> Self {
        self.remove = Some((label.into(), on_press));
        self
    }

    /// What Cancel, Escape and the dim layer send.
    pub fn cancel_message(&self) -> M {
        self.on_cancel.clone()
    }

    /// What Enter sends: the verb's message, or `None` while the verb is
    /// not pressable (refused, running, or there is none) — Enter then
    /// does nothing.
    pub fn confirm_message(&self) -> Option<M> {
        let verb = self.verb.as_ref()?;
        if verb.busy {
            return None;
        }
        verb.on_press.clone()
    }

    /// The card alone, for a pane `pane_width` wide: [`dialog_layer`]
    /// puts it over the window.
    ///
    /// On a wide pane its width is [`dialog_width`] and its height its
    /// content, the body scrolling inside when the window is too short;
    /// on a narrow one it fills the pane, square, with the foot pinned to
    /// the bottom. Either way the title and the foot never scroll away.
    pub fn view(self, pane_width: f32, scale: FontScale) -> Element<'a, M> {
        let fills = dialog_fills_pane(pane_width, scale);
        let width = dialog_width(pane_width, scale);
        let Self { title, on_cancel, parts, danger, error, verb, cancel_label, remove } = self;

        let gutter = density::row_gutter(scale);
        let title = container(
            scaled_text(title, DIALOG_TITLE_BASE, scale)
                .font(semibold())
                .line_height(iced::widget::text::LineHeight::Absolute(iced::Pixels(scale.apply(TITLE_LINE_BASE))))
                .color(theme::text()),
        )
        .padding(Padding { left: gutter + scale.apply(spacing::XS), bottom: scale.apply(spacing::SM), ..Padding::ZERO });

        // Consecutive rows are one list; whatever is not a row stands
        // between lists, 24 from them. A list hangs its hairlines in the
        // gutter the card's padding gave up (see below), so anything else
        // — a body, the sentence, the foot — takes the gutter back as
        // padding of its own, and every left edge is the one a page has.
        let mut groups: Vec<Element<'a, M>> = Vec::new();
        let mut rows: Vec<Element<'a, M>> = Vec::new();
        // Whether the last group pushed was a list of rows, if any was.
        let mut after_rows: Option<bool> = None;
        let gap = scale.apply(spacing::LG);
        let flush = |groups: &mut Vec<Element<'a, M>>, rows: &mut Vec<Element<'a, M>>, after_rows: &mut Option<bool>| {
            if rows.is_empty() {
                return;
            }
            let list: Element<'a, M> = setting_list(std::mem::take(rows)).into();
            let top = if *after_rows == Some(false) { gap } else { 0.0 };
            groups.push(container(list).padding(Padding { top, ..Padding::ZERO }).into());
            *after_rows = Some(true);
        };
        for part in parts {
            match part {
                Part::Row(r) => rows.push(r),
                Part::Body(b) => {
                    flush(&mut groups, &mut rows, &mut after_rows);
                    let top = if after_rows == Some(true) { gap } else { 0.0 };
                    groups.push(container(b).padding(Padding { top, left: gutter, ..Padding::ZERO }).into());
                    after_rows = Some(false);
                }
            }
        }
        flush(&mut groups, &mut rows, &mut after_rows);
        let body = scrollable(column(groups).width(Length::Fill))
            .direction(scroll_direction())
            .width(Length::Fill)
            .height(if fills { Length::Fill } else { Length::Shrink });

        // The error takes the danger sentence's place and never sits
        // beside it.
        let line = error.or(danger);
        let mut foot = column![].width(Length::Fill);
        if let Some(line) = line {
            foot = foot.push(
                container(
                    scaled_text(line, density::VALUE_TEXT_BASE, scale)
                        .line_height(iced::widget::text::LineHeight::Absolute(iced::Pixels(scale.apply(18.0))))
                        .color(theme::warning()),
                )
                .padding(Padding { top: scale.apply(spacing::MS), left: gutter + scale.apply(spacing::XS), ..Padding::ZERO }),
            );
        }
        let mut buttons = row![].spacing(scale.apply(spacing::MS)).align_y(iced::Alignment::Center);
        if let Some((label, on_press)) = remove {
            buttons = buttons.push(secondary_button(label).on_press(on_press));
        }
        buttons = buttons.push(Space::new().width(Length::Fill));
        buttons = buttons.push(secondary_button(cancel_label).on_press(on_cancel));
        if let Some(verb) = verb {
            let on_press = if verb.busy { None } else { verb.on_press };
            buttons = buttons.push(verb_button(verb.label, scale).on_press_maybe(on_press));
        }
        foot = foot.push(container(buttons).width(Length::Fill).padding(Padding {
            top: scale.apply(spacing::LG),
            left: gutter + scale.apply(spacing::XS),
            right: scale.apply(spacing::XS),
            bottom: 0.0,
        }));

        let pinned = Pinned { children: vec![title.into(), body.into(), foot.into()], fill: fills };
        // The card pads 24 less the row gutter on the left, as a page's column
        // does, so a row's hairline can start at the card's content edge and
        // its label sit 4 in, level with the title.
        let pad = scale.apply(spacing::LG);
        let card = container(Element::new(pinned)).padding(Padding { left: pad - gutter, ..Padding::from(pad) }).style(move |_t: &iced::Theme| container::Style {
            background: Some(Background::Color(surface::sidebar())),
            border: Border {
                radius: if fills { 0.0 } else { density::outer_radius() }.into(),
                width: 1.0,
                color: surface::card_border(),
            },
            ..container::Style::default()
        });
        if fills {
            card.width(Length::Fill).height(Length::Fill).into()
        } else {
            card.width(Length::Fixed(width)).into()
        }
    }
}

/// A vertical scrollbar that keeps off what it scrolls: while the content
/// is taller than the view, 4 of room is left between the two, so the bar
/// never lies over a control's right edge or a selected row's end. Nothing
/// is reserved while there is nothing to scroll, so a short body's controls
/// end where a page's do.
fn scroll_direction() -> scrollable::Direction {
    scrollable::Direction::Vertical(scrollable::Scrollbar::new().spacing(4.0))
}

/// The semibold weight of the default font, as the title and the verb use.
fn semibold() -> iced::Font {
    iced::Font { weight: iced::font::Weight::Semibold, ..iced::Font::DEFAULT }
}

/// The verb: filled in the TEXT colour with the window's colour for its
/// words — never the accent. Purple means selected or on in this design,
/// and a confirm is neither.
///
/// `primary_button` is the accent in this crate today, which is why the
/// verb is built here and not borrowed from it.
fn verb_button<'a, M: Clone + 'a>(label: String, scale: FontScale) -> button::Button<'a, M> {
    if density::active() == Density::Compact {
        return button(text(label).font(semibold())).style(verb_style);
    }
    let strut = Space::new().width(Length::Fixed(scale.apply(super::BUTTON_MIN_WIDTH - 32.0)));
    let words = column![text(label).size(scale.apply(density::VALUE_TEXT_BASE)).font(semibold()), strut]
        .align_x(iced::Alignment::Center);
    button(container(words).center_y(Length::Fill))
        .height(Length::Fixed(density::control_height(scale)))
        .padding([0.0, scale.apply(16.0)])
        .style(verb_style)
}

/// What the verb looks like at each status.
///
/// Hover steps the fill a little toward the dim text colour, an opaque
/// mix: a translucent hover would blend differently on the two renderers.
pub(crate) fn verb_style(_t: &iced::Theme, status: button::Status) -> button::Style {
    let fill = theme::text();
    let mix = |a: iced::Color, b: iced::Color, t: f32| iced::Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: 1.0,
    };
    let base = button::Style {
        background: Some(Background::Color(fill)),
        text_color: surface::root(),
        border: Border { radius: 8.0.into(), width: 1.0, color: fill },
        ..button::Style::default()
    };
    match status {
        button::Status::Hovered | button::Status::Pressed => {
            let hovered = mix(fill, theme::text_dim(), 0.25);
            button::Style { background: Some(Background::Color(hovered)), border: Border { color: hovered, ..base.border }, ..base }
        }
        // Opaque mixes against the surface the verb sits on, not a fade:
        // wgpu blends translucency in linear light, which would turn a
        // refused verb into a mid-grey that reads as pressable.
        button::Status::Disabled => {
            let dimmed = mix(surface::sidebar(), fill, 0.4);
            button::Style {
                background: Some(Background::Color(dimmed)),
                text_color: mix(dimmed, surface::root(), 0.5),
                border: Border { color: dimmed, ..base.border },
                ..base
            }
        }
        button::Status::Active => base,
    }
}

// --- the picker --------------------------------------------------------------

/// One choice in a picker list: an optional mark, a name, a dim hint.
pub struct PickerChoice<'a, M> {
    label: String,
    on_press: M,
    hint: Option<String>,
    mark: Option<Element<'a, M>>,
    selected: bool,
    on_double_click: Option<M>,
}

impl<M> std::fmt::Debug for PickerChoice<'_, M> {
    /// What the choice says and whether it is chosen; never its messages.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PickerChoice")
            .field("label", &self.label)
            .field("hint", &self.hint)
            .field("selected", &self.selected)
            .finish_non_exhaustive()
    }
}

impl<'a, M: Clone + 'a> PickerChoice<'a, M> {
    /// A choice saying `label`, sending `on_press` when pressed anywhere
    /// along its width.
    pub fn new(label: impl Into<String>, on_press: M) -> Self {
        Self { label: label.into(), on_press, hint: None, mark: None, selected: false, on_double_click: None }
    }

    /// A dim line under the name: "Steam · workspace 3".
    pub fn hint(mut self, text: impl Into<String>) -> Self {
        self.hint = Some(text.into());
        self
    }

    /// A 22 mark or icon before the name.
    pub fn mark(mut self, mark: impl Into<Element<'a, M>>) -> Self {
        self.mark = Some(mark.into());
        self
    }

    /// This is the chosen one: the selection fill, with its words in the
    /// text colour — the one place purple appears in a picker.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// What a double click sends (after the press it also is): the verb.
    pub fn on_double_click(mut self, message: M) -> Self {
        self.on_double_click = Some(message);
        self
    }

    fn view(self, scale: FontScale) -> Element<'a, M> {
        let Self { label, on_press, hint, mark, selected, on_double_click } = self;
        let mut words = column![scaled_text(label, density::ROW_TEXT_BASE, scale).color(theme::text())].spacing(scale.apply(2.0));
        if let Some(hint) = hint {
            words = words.push(
                scaled_text(hint, density::VALUE_TEXT_BASE, scale).color(if selected { theme::text() } else { theme::text_dim() }),
            );
        }
        let mut line = row![].spacing(scale.apply(spacing::MD)).align_y(iced::Alignment::Center);
        if let Some(mark) = mark {
            line = line.push(container(mark).center(Length::Fixed(scale.apply(22.0))));
        }
        // A floor as tall as the least row, so a one-line choice is the
        // 64 a setting row is — the same one-pixel strut `SettingRow` uses.
        let vertical = scale.apply(spacing::MS);
        let strut = Space::new()
            .width(Length::Fixed(1.0))
            .height(Length::Fixed(scale.apply(CHOICE_FLOOR_BASE) - 2.0 * vertical));
        line = line.push(words.width(Length::Fill)).push(strut);
        let pressable = button(line)
            .width(Length::Fill)
            .padding(Padding { top: vertical, bottom: vertical, left: scale.apply(spacing::MD), right: scale.apply(spacing::MD) })
            .style(move |t: &iced::Theme, status| selectable_row_style(t, status, selected))
            .on_press(on_press);
        match on_double_click {
            Some(message) => Element::new(DoubleClick { content: pressable.into(), message }),
            None => pressable.into(),
        }
    }
}

/// What `content` does with a press, plus one message more when it is the
/// second of a double click.
///
/// Not `mouse_area(..).on_double_click`: a button inside a `mouse_area`
/// captures the press, and a `mouse_area` returns on a captured event
/// before it counts clicks — the choice would be pressable and never
/// double-clickable. This looks at the press after the content has had it
/// and does not care whether it was taken.
struct DoubleClick<'a, M> {
    content: Element<'a, M>,
    message: M,
}

/// The last left press, so the next can be told for a second. In the
/// widget tree and not the widget: a host rebuilds its view after the
/// first press (it has just chosen that row), and a count kept in the
/// widget would start again from nothing.
type LastPress = Option<mouse::Click>;

impl<M: Clone> Widget<M, iced::Theme, iced::Renderer> for DoubleClick<'_, M> {
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<LastPress>()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        iced::advanced::widget::tree::State::new(LastPress::None)
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &iced::Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            if let Some(at) = cursor.position_over(layout.bounds()) {
                let previous: &mut LastPress = tree.state.downcast_mut();
                let click = mouse::Click::new(at, mouse::Button::Left, *previous);
                *previous = Some(click);
                if click.kind() == mouse::click::Kind::Double {
                    shell.publish(self.message.clone());
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

/// The choices in a list that scrolls inside [`PICKER_LIST_HEIGHT_BASE`],
/// whatever they number — so the foot of the dialog under it never moves
/// as a search narrows the list.
///
/// Every choice is built, and only the ones in view are drawn: iced's
/// column skips what is outside the scrollable's viewport.
pub fn picker_list<'a, M: Clone + 'a>(
    choices: impl IntoIterator<Item = PickerChoice<'a, M>>,
    scale: FontScale,
) -> Element<'a, M> {
    // Its own list and not `setting_list`: the hairline is the full width
    // of the list here, where a page's starts a gutter in.
    let mut rows = column![].width(Length::Fill);
    for (at, choice) in choices.into_iter().enumerate() {
        let choice = choice.view(scale);
        rows = rows.push(if at == 0 {
            choice
        } else {
            stack![choice, container(super::layout::rule(0.0, theme::hairline())).width(Length::Fill).align_top(Length::Fill)].into()
        });
    }
    scrollable(rows)
        .direction(scroll_direction())
        .width(Length::Fill)
        .height(Length::Fixed(scale.apply(PICKER_LIST_HEIGHT_BASE)))
        .into()
}

// --- over the window ----------------------------------------------------------

/// `card` over `window`: [`dialog_host`] with a dialog. Use `dialog_host`
/// to host one — this is its open half, kept for a caller that only ever
/// draws the dialog open.
pub fn dialog_layer<'a, M: Clone + 'a>(
    window: impl Into<Element<'a, M>>,
    card: impl Into<Element<'a, M>>,
    on_dismiss: M,
    pane_left: f32,
) -> Element<'a, M> {
    dialog_host(window, Some((card.into(), on_dismiss)), pane_left)
}

/// THE way to host a dialog: `window`, and over it — when there is one — a
/// dialog. With `Some((card, on_dismiss))`: the dim layer across the whole
/// window (a press on it sends `on_dismiss`) and the card centred on the pane
/// that starts `pane_left` from the window's left, or filling that pane when
/// the card is [`FormDialog::view`]'s full-pane one. With `None`: the window,
/// in exactly the tree shape it has under a dialog.
///
/// That shape is the point of taking an `Option` and not having the host
/// choose between `window` and `dialog_layer(window, ..)`: iced keeps a
/// widget's state (a scrollable's offset, a field's cursor and focus) by
/// matching the old tree to the new one by position, and a root that
/// changes from the window to a stack of three layers scrambles every
/// stateful node under it. Here the window is always the first layer of
/// one stack, so opening and closing a dialog leaves the page as it was.
///
/// While a dialog is open: both layers are `opaque`, so a press, hover or
/// scroll over the window reaches the dim layer and stops there, and a
/// control hidden under the dialog cannot be pressed through it; the page
/// is deaf to keyboard and input-method events, and its own overlays (a
/// dropdown's open menu) are not drawn or pressable — they come back when
/// the dialog closes. The card's margin from the window's edges is the
/// layer's, so the blank space round the card is the dim layer's and a
/// press there cancels.
///
/// Tab traversal is the host's to keep inside the dialog: an operation
/// such as `focus_next` visits every focusable in the tree, the deaf page's
/// fields included, so a host that handles Tab walks the dialog's own field
/// ids.
pub fn dialog_host<'a, M: Clone + 'a>(
    window: impl Into<Element<'a, M>>,
    dialog: Option<(Element<'a, M>, M)>,
    pane_left: f32,
) -> Element<'a, M> {
    let deaf = dialog.is_some();
    let mut layers: Vec<Element<'a, M>> = vec![Element::new(NoKeys { deaf, content: window.into() })];
    if let Some((card, on_dismiss)) = dialog {
        // A card that fills asks for the whole pane; any other keeps clear of
        // the window's edges.
        let fills = card.as_widget().size().height == Length::Fill;
        let margin = if fills { 0.0 } else { FontScale(theme::active().font_scale).apply(WINDOW_MARGIN_BASE) };
        let placed = container(opaque(card))
            .padding(Padding { top: margin, bottom: margin, right: margin, left: pane_left + margin })
            .center_x(Length::Fill)
            .center_y(Length::Fill);
        layers.push(dim_layer(Some(on_dismiss)));
        layers.push(placed.into());
    }
    iced::widget::Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
}

/// The page under a dialog: deaf to the keyboard while `deaf`, and showing
/// none of its overlays.
///
/// `Stack::update` hands every layer every event, and `opaque` takes only
/// presses — so a page field that had focus before the dialog opened would
/// go on receiving every character and input-method commit typed into the
/// dialog, and a dialog with no field of its own (a code to read) would
/// type into the search box behind it. Everything else passes as it was:
/// the dim layer above already hides the pointer from it.
struct NoKeys<'a, M> {
    deaf: bool,
    content: Element<'a, M>,
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for NoKeys<'_, M> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &iced::Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if self.deaf && matches!(event, Event::Keyboard(_) | Event::InputMethod(_)) {
            return;
        }
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        // iced draws overlays above the whole base and gives them events
        // first: an open menu would sit over the dim layer and the card.
        // The open flag is in the tree, so it comes back with the page.
        if self.deaf {
            return None;
        }
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

// --- the card's column -----------------------------------------------------

/// Title, body, foot — the body takes what the other two leave.
///
/// A `column` cannot do this: it lays children out in order, so a body that
/// may shrink to whatever is left would be given all of it and push the
/// foot out of the card. This lays the title and the foot out first and
/// gives the body the rest, so the body scrolls and the foot stays.
///
/// `fill`: the card has the pane's whole height, the foot at its bottom.
struct Pinned<'a, M> {
    /// `[title, body, foot]`.
    children: Vec<Element<'a, M>>,
    fill: bool,
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for Pinned<'_, M> {
    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, if self.fill { Length::Fill } else { Length::Shrink })
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let max = limits.max();
        let width = max.width;
        let free = |h: f32| Limits::new(Size::ZERO, Size::new(width, h));
        let [title, body, foot] = self.children.as_mut_slice() else { unreachable!("a card has three parts") };
        let [title_tree, body_tree, foot_tree] = tree.children.as_mut_slice() else { unreachable!() };
        let title_node = title.as_widget_mut().layout(title_tree, renderer, &free(f32::INFINITY));
        let foot_node = foot.as_widget_mut().layout(foot_tree, renderer, &free(f32::INFINITY));
        let room = (max.height - title_node.size().height - foot_node.size().height).max(0.0);
        let body_node = body.as_widget_mut().layout(body_tree, renderer, &free(room));
        let used = title_node.size().height + body_node.size().height + foot_node.size().height;
        let height = if self.fill && max.height.is_finite() { max.height } else { used };
        let body_y = title_node.size().height;
        let foot_y = height - foot_node.size().height;
        Node::with_children(
            Size::new(width, height),
            vec![title_node, body_node.move_to(Point::new(0.0, body_y)), foot_node.move_to(Point::new(0.0, foot_y))],
        )
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &iced::Renderer, operation: &mut dyn Operation) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.children
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .for_each(|((child, state), layout)| child.as_widget_mut().operate(state, layout, renderer, operation));
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        for ((child, state), layout) in self.children.iter_mut().zip(&mut tree.children).zip(layout.children()) {
            child.as_widget_mut().update(state, event, layout, cursor, renderer, clipboard, shell, viewport);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((child, state), layout)| child.as_widget().mouse_interaction(state, layout, cursor, viewport, renderer))
            .max()
            .unwrap_or_default()
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        for ((child, state), layout) in self.children.iter().zip(&tree.children).zip(layout.children()) {
            child.as_widget().draw(state, renderer, theme, style, layout, cursor, viewport);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        overlay::from_children(&mut self.children, tree, layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{box_where, is_color, measure, painted, rows_with_run, SCALE};
    use super::super::{dropdown, text_field, toggle, SettingRow};
    use super::*;
    use crate::density::{ControlWidth, Density};
    use iced::widget::mouse_area;
    use iced::keyboard::key::Named;
    use iced::keyboard::Key;

    /// What a dialog's controls say. `Typed` carries text, as a host's
    /// message for a password field does.
    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Cancel,
        Confirm,
        Remove,
        Page,
        Typed(String),
        Chose(String),
        Pick(u32),
        Double(u32),
    }

    fn comfortable<R>(f: impl FnOnce() -> R) -> R {
        density::testing::with(Density::Comfortable, f)
    }

    fn scale() -> FontScale {
        FontScale::default()
    }

    /// The dialog of the mock's first picture: a name, a value and the
    /// sentence about what a wrong one does.
    fn variable_form() -> FormDialog<'static, Msg> {
        FormDialog::new("Add a variable", Msg::Cancel)
            .row(
                SettingRow::new("Name", scale())
                    .control(text_field("Name", "AQ_DRM_DEVICES", ControlWidth::M, scale()).on_input(Msg::Typed)),
            )
            .row(
                SettingRow::new("Value", scale())
                    .control(text_field("Value", "/dev/dri/card1", ControlWidth::L, scale()).on_input(Msg::Typed)),
            )
            .danger("A wrong value here can stop your session starting.")
            .verb("Add", Some(Msg::Confirm))
    }

    fn unit<'a>(element: Element<'a, Msg>) -> Element<'a, ()> {
        element.map(|_| ())
    }

    fn is_warning(r: u8, g: u8, b: u8) -> bool {
        // The warning colour is the only orange-yellow in a dialog: the
        // surfaces and the text are grey.
        i16::from(r) - i16::from(b) > 100 && g > 80
    }

    fn is_text_fill(r: u8, g: u8, b: u8) -> bool {
        r > 215 && g > 215 && b > 215
    }

    // --- sizes -----------------------------------------------------------

    #[test]
    fn a_dialog_is_six_hundred_wide_on_a_wide_pane_and_fills_a_pane_under_six_hundred_and_forty() {
        for s in [1.0, 1.5] {
            let scale = FontScale(s);
            for (pane, fills) in [(1100.0, false), (868.0, false), (700.0, false), (639.0, true), (400.0, true)] {
                // The threshold scales with the text, so a pane that fits
                // a 600 card at 100% does not at 150%.
                let expect = pane < 640.0 * s;
                assert_eq!(dialog_fills_pane(pane, scale), expect, "pane {pane} at {s}");
                if s == 1.0 {
                    assert_eq!(dialog_fills_pane(pane, scale), fills, "pane {pane}");
                }
                let width = dialog_width(pane, scale);
                if expect {
                    assert_eq!(width, pane, "a narrow pane is filled edge to edge at {pane}, {s}");
                } else {
                    assert!(width <= 600.0 * s + 0.01 && width <= pane - 48.0 * s + 0.01, "{width} on {pane} at {s}");
                }
            }
        }
        assert_eq!(dialog_width(1100.0, scale()), 600.0);
        assert_eq!(dialog_width(868.0, scale()), 600.0);
        assert_eq!(dialog_width(700.0, scale()), 600.0);
        assert_eq!(dialog_width(660.0, scale()), 600.0);
        assert_eq!(dialog_width(639.0, scale()), 639.0);
    }

    // --- keys ------------------------------------------------------------

    #[test]
    fn only_enter_and_escape_mean_anything_to_a_dialog() {
        assert_eq!(dialog_key(&Key::Named(Named::Escape)), Some(DialogKey::Cancel));
        assert_eq!(dialog_key(&Key::Named(Named::Enter)), Some(DialogKey::Confirm));
        for named in [
            Named::Backspace,
            Named::Tab,
            Named::Space,
            Named::Delete,
            Named::ArrowDown,
            Named::ArrowLeft,
            Named::Home,
            Named::F1,
            Named::Shift,
            Named::Control,
        ] {
            assert_eq!(dialog_key(&Key::Named(named)), None, "{named:?}");
        }
        for typed in ["a", "A", ",", "1", "\r", "\u{1b}", "\u{8}", " "] {
            assert_eq!(dialog_key(&Key::Character(typed.into())), None, "a character key");
        }
        assert_eq!(dialog_key(&Key::Unidentified), None);
    }

    #[test]
    fn a_verb_that_cannot_be_pressed_sends_nothing_and_enter_does_nothing() {
        // Enter is a Confirm to the dialog, and the host has nothing to send.
        assert_eq!(dialog_key(&Key::Named(Named::Enter)), Some(DialogKey::Confirm));
        let refused = FormDialog::new("Add a variable", Msg::Cancel).verb("Add", None);
        assert_eq!(refused.confirm_message(), None);
        let running = FormDialog::new("Connect to Cafe Slytherin", Msg::Cancel).verb("Connect", Some(Msg::Confirm)).busy("Connecting…");
        assert_eq!(running.confirm_message(), None, "a verb that is running is not pressable");
        let alone = FormDialog::new("Pair with Pixel 9", Msg::Cancel).without_verb();
        assert_eq!(alone.confirm_message(), None, "Cancel alone has nothing to confirm");
        let ready = FormDialog::new("Add a variable", Msg::Cancel).verb("Add", Some(Msg::Confirm));
        assert_eq!(ready.confirm_message(), Some(Msg::Confirm));

        // And the drawn button is dead: pressing it sends nothing.
        comfortable(|| {
            let card = refused.view(868.0, scale());
            let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(868.0, 400.0), card);
            let _ = sim.click("Add");
            assert_eq!(sim.into_messages().collect::<Vec<Msg>>(), Vec::<Msg>::new());
        });
        comfortable(|| {
            let card = ready.view(868.0, scale());
            let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(868.0, 400.0), card);
            let _ = sim.click("Add");
            assert_eq!(sim.into_messages().collect::<Vec<Msg>>(), vec![Msg::Confirm]);
        });
    }

    #[test]
    fn the_confirm_is_never_the_accent() {
        let t = theme::app_theme();
        let palette = t.extended_palette();
        let accents = [palette.primary.base.color, palette.primary.strong.color, palette.primary.weak.color];
        for status in [button::Status::Active, button::Status::Hovered, button::Status::Pressed, button::Status::Disabled] {
            let style = verb_style(&t, status);
            for accent in accents {
                assert_ne!(style.background, Some(Background::Color(accent)), "{status:?}");
            }
        }
        assert_eq!(verb_style(&t, button::Status::Active).background, Some(Background::Color(theme::text())));
        assert_eq!(verb_style(&t, button::Status::Active).text_color, surface::root());
    }

    // --- the layer -------------------------------------------------------

    /// A window with something pressable under every pixel of it: whatever
    /// reaches it announces itself as `Page`.
    fn page<'a>() -> Element<'a, Msg> {
        mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
            .on_press(Msg::Page)
            .on_release(Msg::Page)
            .on_right_press(Msg::Page)
            .on_move(|_| Msg::Page)
            .on_enter(Msg::Page)
            .on_scroll(|_| Msg::Page)
            .into()
    }

    fn pointer(sim: &mut iced_test::Simulator<'_, Msg>, at: iced::Point, events: impl IntoIterator<Item = iced::Event>) {
        use iced::mouse::Event as M;
        sim.point_at(at);
        let mut all = vec![iced::Event::Mouse(M::CursorMoved { position: at })];
        all.extend(events);
        let _ = sim.simulate(all);
    }

    fn press() -> [iced::Event; 2] {
        use iced::mouse::{Button, Event as M};
        [iced::Event::Mouse(M::ButtonPressed(Button::Left)), iced::Event::Mouse(M::ButtonReleased(Button::Left))]
    }

    fn layered<'a>() -> iced_test::Simulator<'a, Msg> {
        comfortable(|| {
            let card = variable_form().view(868.0, scale());
            iced_test::Simulator::with_size(
                iced::Settings::default(),
                iced::Size::new(1100.0, 760.0),
                dialog_layer(page(), card, Msg::Cancel, 232.0),
            )
        })
    }

    #[test]
    fn escape_and_a_press_on_the_dim_both_send_cancel() {
        assert_eq!(dialog_key(&Key::Named(Named::Escape)), Some(DialogKey::Cancel));
        // The dim layer's message is the card's own cancel.
        assert_eq!(variable_form().cancel_message(), Msg::Cancel);
        // Over the sidebar, over the blank margin round the card, and at the
        // window's far corner: one Cancel each, and nothing for the page.
        for at in [(50.0, 300.0), (700.0, 20.0), (1090.0, 750.0), (240.0, 400.0)] {
            let mut sim = layered();
            pointer(&mut sim, iced::Point::new(at.0, at.1), press());
            assert_eq!(sim.into_messages().collect::<Vec<Msg>>(), vec![Msg::Cancel], "a press at {at:?}");
        }
    }

    #[test]
    fn a_layer_over_the_page_takes_presses_hover_and_scroll_over_its_whole_area() {
        use iced::mouse::{Event as M, ScrollDelta};
        // Over the page, the sidebar, and the blank margin round the card:
        // nothing but the dismissal ever reaches a message.
        for at in [(50.0, 300.0), (700.0, 20.0), (1090.0, 750.0)] {
            let mut sim = layered();
            pointer(&mut sim, iced::Point::new(at.0, at.1), []);
            let _ = sim.simulate([iced::Event::Mouse(M::WheelScrolled { delta: ScrollDelta::Lines { x: 0.0, y: -3.0 } })]);
            assert_eq!(sim.into_messages().collect::<Vec<Msg>>(), Vec::<Msg>::new(), "hover and scroll at {at:?}");
        }
        // A right press cancels as a left one does, and is never the page's.
        let mut sim = layered();
        pointer(&mut sim, iced::Point::new(60.0, 60.0), [iced::Event::Mouse(M::ButtonPressed(iced::mouse::Button::Right))]);
        assert_eq!(sim.into_messages().collect::<Vec<Msg>>(), vec![Msg::Cancel]);
        // The card is a wall too: a press in its own padding — which no
        // control takes, so only the layer's `opaque` stops it — is
        // neither a cancel (the dim layer under it) nor the page's.
        let mut sim = layered();
        let title = sim.find("Add a variable").expect("no title").bounds();
        let padding = iced::Point::new(title.x - 20.0, title.y - 14.0);
        pointer(&mut sim, padding, [iced::Event::Mouse(M::WheelScrolled { delta: ScrollDelta::Lines { x: 0.0, y: -3.0 } })]);
        pointer(&mut sim, padding, press());
        assert!(sim.into_messages().next().is_none(), "a press in the card's padding sent a message");
    }

    /// Spec §2 and the mock: the title, the row labels and the sentence
    /// are all 4 in from the card's content edge. Measured on ink, the
    /// left edge of the first letter of each.
    #[test]
    fn the_title_the_labels_and_the_sentence_start_on_one_line() {
        comfortable(|| {
            let form = variable_form();
            let card: Element<'static, Msg> = container(form.view(868.0, scale())).center_x(Length::Fill).into();
            let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(868.0, 520.0), card);
            let at = |sim: &mut iced_test::Simulator<'_, Msg>, words: &str| sim.find(words).expect("not found").bounds().center().y;
            let (title_y, label_y, danger_y) = (at(&mut sim, "Add a variable"), at(&mut sim, "Name"), at(&mut sim, "A wrong value here can stop your session starting."));
            let card: Element<'static, Msg> = container(variable_form().view(868.0, scale())).center_x(Length::Fill).into();
            let drawn = painted(unit(card), 868, 520);
            // The first lit pixel in a band round a line, inside the card's border.
            let left = |y: f32| {
                let (y0, y1) = (((y - 6.0) * SCALE) as usize, ((y + 6.0) * SCALE) as usize);
                let w = drawn.width() as usize;
                (((134.0 * SCALE) as usize)..w / 2)
                    .find(|x| (y0..y1).any(|y| { let px = &drawn.data()[(y * w + x) * 4..][..4]; px[2] > 150 && px[1] > 100 }))
                    .map(|x| x as f32 / SCALE)
                    .expect("no ink on a line")
            };
            let (t, l, d) = (left(title_y), left(label_y), left(danger_y));
            assert!((t - l).abs() <= 1.5, "the title starts at {t}, a label at {l}");
            assert!((t - d).abs() <= 1.5, "the title starts at {t}, the sentence at {d}");
        });
    }

    /// `Stack` gives every layer every keyboard and input-method event and
    /// `opaque` takes only presses: a page field focused before the dialog
    /// opened would keep receiving what is typed into it.
    #[test]
    fn typing_while_a_dialog_is_open_never_reaches_a_page_field_under_it() {
        use iced_runtime::user_interface::{Cache, UserInterface};
        comfortable(|| {
            let id = iced::widget::Id::new("page-search");
            let page: Element<'static, Msg> = iced::widget::text_input("Search", "").id(id.clone()).on_input(Msg::Typed).into();
            let layer = dialog_layer(page, FormDialog::new("Pair with Pixel 9", Msg::Cancel).without_verb().view(868.0, scale()), Msg::Cancel, 232.0);
            let mut renderer = super::super::testing::renderer();
            let mut ui = UserInterface::build(layer, iced::Size::new(1100.0, 760.0), Cache::default(), &mut renderer);
            ui.operate(&renderer, &mut iced_runtime::core::widget::operation::focusable::focus::<()>(id));
            let key = iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: Key::Character("q".into()),
                modified_key: Key::Character("q".into()),
                physical_key: iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::KeyQ),
                location: iced::keyboard::Location::Standard,
                modifiers: iced::keyboard::Modifiers::empty(),
                text: Some("q".into()),
                repeat: false,
            });
            let commit = iced::Event::InputMethod(iced::advanced::input_method::Event::Commit("q".to_string()));
            let mut messages = Vec::new();
            let _ = ui.update(&[key, commit], iced::mouse::Cursor::Unavailable, &mut renderer, &mut iced_runtime::core::clipboard::Null, &mut messages);
            // Never printed: what was typed is not to be put in a failure.
            assert!(messages.is_empty(), "the page under the dialog received typing");
        });
    }

    /// The mock: 24 between a picker's list and the row under it, and none
    /// at the top of the body, where the title's own gap already is.
    #[test]
    fn a_list_and_what_follows_it_are_twenty_four_apart() {
        comfortable(|| {
            let height = |form: FormDialog<'static, Msg>| {
                let mut card: Element<'static, ()> = unit(form.view(868.0, scale()));
                measure(&mut card, 868.0).height
            };
            let blank = || -> Element<'static, Msg> { Space::new().width(Length::Fill).height(Length::Fixed(10.0)).into() };
            let one_row = || SettingRow::new("On", scale()).control(toggle(true, scale()).on_toggle(|_| Msg::Page));
            let alone = height(FormDialog::new("T", Msg::Cancel).row(one_row()));
            let body_first = height(FormDialog::new("T", Msg::Cancel).body(blank()).row(one_row()));
            let row_first = height(FormDialog::new("T", Msg::Cancel).row(one_row()).body(blank()));
            let two_bodies = height(FormDialog::new("T", Msg::Cancel).body(blank()).body(blank()));
            assert!((body_first - alone - 34.0).abs() < 0.01, "a body then a list: {}", body_first - alone);
            assert!((row_first - alone - 34.0).abs() < 0.01, "a list then a body: {}", row_first - alone);
            let one_body = height(FormDialog::new("T", Msg::Cancel).body(blank()));
            assert!((two_bodies - one_body - 10.0).abs() < 0.01, "two bodies keep their own spacing");
        });
    }

    fn a_dialog_card() -> Element<'static, Msg> {
        FormDialog::new("Pair with Pixel 9", Msg::Cancel).without_verb().view(868.0, scale())
    }

    fn typed(text: &str) -> iced::Event {
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
            key: Key::Character(text.into()),
            modified_key: Key::Character(text.into()),
            physical_key: iced::keyboard::key::Physical::Unidentified(iced::keyboard::key::NativeCode::Unidentified),
            location: iced::keyboard::Location::Standard,
            modifiers: iced::keyboard::Modifiers::empty(),
            text: Some(text.into()),
            repeat: false,
        })
    }

    /// A host that opens and closes a dialog rebuilds its view each time,
    /// and iced keeps a field's focus and cursor by matching the old tree to
    /// the new. The page under `dialog_host` is the first layer of the same
    /// stack either way, so it comes through both unchanged.
    #[test]
    fn a_page_field_keeps_its_focus_and_text_when_a_dialog_opens_and_closes() {
        use iced_runtime::user_interface::{Cache, UserInterface};
        comfortable(|| {
            let id = iced::widget::Id::new("page-search");
            let host = |open: bool| -> Element<'static, Msg> {
                let page: Element<'static, Msg> = iced::widget::text_input("Search", "keep").id(id.clone()).on_input(Msg::Typed).into();
                dialog_host(page, open.then(|| (a_dialog_card(), Msg::Cancel)), 232.0)
            };
            let size = iced::Size::new(1100.0, 760.0);
            let mut renderer = super::super::testing::renderer();
            let mut ui = UserInterface::build(host(false), size, Cache::default(), &mut renderer);
            ui.operate(&renderer, &mut iced_runtime::core::widget::operation::focusable::focus::<()>(id.clone()));
            let mut cache = ui.into_cache();
            for open in [true, false] {
                let mut ui = UserInterface::build(host(open), size, cache, &mut renderer);
                let _ = ui.update(&[], iced::mouse::Cursor::Unavailable, &mut renderer, &mut iced_runtime::core::clipboard::Null, &mut Vec::new());
                cache = ui.into_cache();
            }
            let mut ui = UserInterface::build(host(false), size, cache, &mut renderer);
            let mut messages = Vec::new();
            let _ = ui.update(&[typed("c")], iced::mouse::Cursor::Unavailable, &mut renderer, &mut iced_runtime::core::clipboard::Null, &mut messages);
            assert!(messages == vec![Msg::Typed("keepc".to_string())], "the page field lost its focus or its text across a dialog");
        });
    }

    /// What a scrollable under a dialog reports as its offset.
    struct ReadOffset(iced::widget::Id, Option<f32>);

    impl iced::advanced::widget::Operation<()> for ReadOffset {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation<()>)) {
            operate(self);
        }

        fn scrollable(
            &mut self,
            id: Option<&iced::widget::Id>,
            _bounds: Rectangle,
            _content_bounds: Rectangle,
            translation: Vector,
            _state: &mut dyn iced::advanced::widget::operation::Scrollable,
        ) {
            // Only the page's: the dialog's own body scrolls too.
            if id == Some(&self.0) {
                self.1 = Some(translation.y);
            }
        }
    }

    #[test]
    fn a_scrolled_page_keeps_its_offset_when_a_dialog_opens_and_closes() {
        use iced_runtime::user_interface::{Cache, UserInterface};
        comfortable(|| {
            let id = iced::widget::Id::new("page");
            let host = |open: bool| -> Element<'static, Msg> {
                let rows: Vec<Element<'static, Msg>> = (0..40).map(|i| iced::widget::text(format!("Row {i}")).height(Length::Fixed(40.0)).into()).collect();
                let page: Element<'static, Msg> = scrollable(column(rows)).id(id.clone()).into();
                dialog_host(page, open.then(|| (a_dialog_card(), Msg::Cancel)), 232.0)
            };
            let size = iced::Size::new(1100.0, 760.0);
            let mut renderer = super::super::testing::renderer();
            let mut ui = UserInterface::build(host(false), size, Cache::default(), &mut renderer);
            ui.operate(
                &renderer,
                &mut iced_runtime::core::widget::operation::scrollable::scroll_to::<()>(id.clone(), iced::widget::operation::AbsoluteOffset { x: None, y: Some(300.0) }),
            );
            let mut cache = ui.into_cache();
            let mut offsets = Vec::new();
            for open in [false, true, false] {
                let mut ui = UserInterface::build(host(open), size, cache, &mut renderer);
                let mut read = ReadOffset(id.clone(), None);
                ui.operate(&renderer, &mut read);
                offsets.push(read.1);
                cache = ui.into_cache();
            }
            assert_eq!(offsets, vec![Some(300.0); 3], "the page's scroll offset across a dialog opening and closing");
        });
    }

    /// iced draws an overlay above the whole base and gives it events first,
    /// so a page's open dropdown would sit over the dim layer and the card.
    #[test]
    fn a_page_dropdown_left_open_under_a_dialog_cannot_be_chosen_from() {
        use iced_runtime::user_interface::{Cache, UserInterface};
        comfortable(|| {
            let host = |open: bool| -> Element<'static, Msg> {
                let options: Vec<String> = vec!["Alpha".into(), "Beta".into(), "Gamma".into()];
                let page: Element<'static, Msg> = container(dropdown(options, Some("Alpha".to_string()), Msg::Chose, ControlWidth::M, scale())).into();
                dialog_host(page, open.then(|| (a_dialog_card(), Msg::Cancel)), 232.0)
            };
            let size = iced::Size::new(1100.0, 760.0);
            let mut renderer = super::super::testing::renderer();
            let mut ui = UserInterface::build(host(false), size, Cache::default(), &mut renderer);
            let click = |at: iced::Point| {
                use iced::mouse::{Button, Event as M};
                ([
                    iced::Event::Mouse(M::CursorMoved { position: at }),
                    iced::Event::Mouse(M::ButtonPressed(Button::Left)),
                    iced::Event::Mouse(M::ButtonReleased(Button::Left)),
                ], iced::mouse::Cursor::Available(at))
            };
            // Open the page's dropdown by its face; its second option is
            // under it, 36 a row.
            let (events, cursor) = click(iced::Point::new(120.0, 18.0));
            let _ = ui.update(&events, cursor, &mut renderer, &mut iced_runtime::core::clipboard::Null, &mut Vec::new());
            let cache = ui.into_cache();
            // The dialog arrives over it; press where the menu's second
            // option was, over the sidebar's dim layer.
            let mut ui = UserInterface::build(host(true), size, cache, &mut renderer);
            let mut messages = Vec::new();
            let (events, cursor) = click(iced::Point::new(120.0, 36.0 + 36.0 + 18.0));
            let _ = ui.update(&events, cursor, &mut renderer, &mut iced_runtime::core::clipboard::Null, &mut messages);
            assert!(!messages.iter().any(|m| matches!(m, Msg::Chose(_))), "a menu under the dialog was chosen from");
            assert!(messages.contains(&Msg::Cancel), "the press went nowhere: it should have reached the dim layer");
        });
    }

    #[test]
    fn every_look_of_the_verb_is_opaque() {
        let t = theme::app_theme();
        for status in [button::Status::Active, button::Status::Hovered, button::Status::Pressed, button::Status::Disabled] {
            let style = verb_style(&t, status);
            let Some(Background::Color(fill)) = style.background else { panic!("{status:?} has no fill") };
            assert_eq!(fill.a, 1.0, "{status:?} fill");
            assert_eq!(style.text_color.a, 1.0, "{status:?} words");
            assert_eq!(style.border.color.a, 1.0, "{status:?} border");
        }
        // A refused verb is plainly dimmer than a ready one.
        let (Some(Background::Color(ready)), Some(Background::Color(refused))) = (verb_style(&t, button::Status::Active).background, verb_style(&t, button::Status::Disabled).background) else { unreachable!() };
        assert!(refused.r < ready.r - 0.2, "{} against {}", refused.r, ready.r);
    }

    /// The mock: hairlines between choices span the list; they are not
    /// indented a row gutter as a page's are.
    #[test]
    fn a_pickers_hairlines_span_the_whole_list() {
        comfortable(|| {
            let drawn = painted(unit(picker_list(choices(4, 99), scale())), 560, 340);
            // The line over the top of the second row, 64 down: where it starts
            // and ends, as the first and last pixel that is not the window's own.
            let y = (64.0 * SCALE) as usize;
            let lit: Vec<usize> = (0..drawn.width() as usize).filter(|x| !is_color(&drawn, *x, y, surface::root())).collect();
            let start = *lit.first().expect("no hairline at the second row's top") as f32 / SCALE;
            let end = *lit.last().unwrap() as f32 / SCALE;
            assert!(end > 540.0, "the hairline stops at {end}");
            assert!(start < 3.0, "the hairline starts {start} in; it is the width of the list");
        });
    }

    // --- looks -----------------------------------------------------------

    #[test]
    fn the_danger_sentence_is_drawn_in_the_warning_colour_before_the_foot() {
        comfortable(|| {
            let card = |dangerous: bool| {
                let form = if dangerous { variable_form() } else { FormDialog::new("Add a variable", Msg::Cancel).verb("Add", Some(Msg::Confirm)) };
                painted(unit(dialog_layer(Space::new().width(Length::Fill).height(Length::Fill), form.view(868.0, scale()), Msg::Cancel, 0.0)), 868, 520)
            };
            let drawn = card(true);
            let sentence = box_where(&drawn, is_warning).expect("no warning ink: the sentence was not drawn");
            let verb = rows_with_run(&drawn, 100, is_text_fill);
            let foot_top = *verb.first().expect("the verb's fill was not drawn");
            assert!(sentence.y + sentence.height < foot_top, "the sentence ({sentence:?}) is not above the foot at {foot_top}");
            assert!(foot_top - (sentence.y + sentence.height) >= 12.0, "the foot is 24 under the sentence's line, not touching it");
            assert!(box_where(&card(false), is_warning).is_none(), "a dialog with nothing dangerous draws no warning");
        });
    }

    #[test]
    fn an_error_takes_the_danger_lines_place_and_never_both() {
        comfortable(|| {
            let height = |form: FormDialog<'static, Msg>| {
                let mut card: Element<'static, ()> = unit(form.view(868.0, scale()));
                measure(&mut card, 868.0).height
            };
            let base = || FormDialog::new("Connect to Cafe Slytherin", Msg::Cancel).verb("Connect", Some(Msg::Confirm));
            let none = height(base());
            let danger = height(base().danger("Danger sentence."));
            let error = height(base().error("Failure sentence."));
            let both = height(base().danger("Danger sentence.").error("Failure sentence."));
            assert!(danger > none + 20.0, "a sentence takes a line: {none} then {danger}");
            assert_eq!(danger, error);
            assert_eq!(both, error, "one line, not two");
            // And it is the error that is drawn, not the danger.
            let draw = |form: FormDialog<'static, Msg>| painted(unit(form.view(868.0, scale())), 868, 300);
            let both = draw(base().danger("Failure sentence.").error("Failure sentence."));
            let only_error = draw(base().error("Failure sentence."));
            assert_eq!(both.data(), only_error.data());
            let danger = draw(base().danger("Danger sentence."));
            assert_ne!(danger.data(), only_error.data());
            let swapped = draw(base().danger("Danger sentence.").error("Failure sentence."));
            assert_eq!(swapped.data(), only_error.data(), "the error replaces the danger");
        });
    }

    #[test]
    fn a_dialogs_controls_end_on_one_line() {
        comfortable(|| {
            let options: Vec<String> = vec!["Alpha".into(), "Beta".into()];
            let card = |row: SettingRow<'static, Msg>| {
                FormDialog::new("Pick", Msg::Cancel).row(row).verb("Add", Some(Msg::Confirm)).view(868.0, scale())
            };
            let menu = SettingRow::new("Kind", scale()).control(dropdown(options, Some("Alpha".to_string()), Msg::Chose, ControlWidth::M, scale()));
            let field = SettingRow::new("Value", scale())
                .control(text_field("Value", "/dev/dri/card1", ControlWidth::L, scale()).on_input(Msg::Typed));
            let toggle_row = SettingRow::new("On", scale()).control(toggle(true, scale()).on_toggle(|_| Msg::Page));
            // How far the rightmost thing drawn inside the card — a control's
            // border, a switch, a button in the foot — ends from the card's
            // own right border. Measured from the border and not from a
            // number: the card's place in the window is not what is asked.
            let gap = |element: Element<'static, Msg>| {
                let wrapped: Element<'static, Msg> = container(element).center_x(Length::Fill).into();
                let pixmap = painted(unit(wrapped), 700, 400);
                let (border, sidebar) = (surface::card_border(), surface::sidebar());
                let lines = rows_with_run(&pixmap, 300, |r, g, b| is_color_rgb(r, g, b, border));
                let (top, bottom) = (*lines.first().expect("no card"), *lines.last().unwrap());
                let mid = (((top + bottom) / 2.0) * SCALE) as usize;
                let border_x = (0..pixmap.width() as usize).rev().find(|x| is_color(&pixmap, *x, mid, border)).expect("no right border");
                let mut right = 0usize;
                // Between the corners' arcs, which are the border and not a control.
                for y in ((top + 14.0) * SCALE) as usize..((bottom - 14.0) * SCALE) as usize {
                    for x in 0..border_x.saturating_sub(3) {
                        if !is_color(&pixmap, x, y, sidebar) {
                            right = right.max(x);
                        }
                    }
                }
                (border_x as f32 - right as f32) / SCALE
            };
            let (a, b, c) = (gap(card(menu)), gap(card(field)), gap(card(toggle_row)));
            assert!((a - b).abs() <= 1.0, "an M dropdown ends {a} from the border, an L field {b}");
            assert!((a - c).abs() <= 1.0, "and a switch {c}");
            // A row's own 4 and the card's 24: the controls end 28 in, and the
            // foot's buttons, which end on the same line, say the same.
            assert!((a - 28.0).abs() <= 2.0, "the controls end {a} from the card's edge");
        });
    }

    #[test]
    fn remove_sits_at_the_foots_left_and_the_verb_at_its_right() {
        comfortable(|| {
            let card = FormDialog::new("Change AQ_DRM_DEVICES", Msg::Cancel)
                .remove("Remove", Msg::Remove)
                .verb("Save", Some(Msg::Confirm))
                .view(868.0, scale());
            let card: Element<'static, Msg> = container(card).center_x(Length::Fill).into();
            let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(868.0, 300.0), card);
            let remove = sim.find("Remove").expect("no Remove").bounds();
            let cancel = sim.find("Cancel").expect("no Cancel").bounds();
            let save = sim.find("Save").expect("no Save").bounds();
            assert!(remove.x < cancel.x && cancel.x < save.x, "{remove:?} {cancel:?} {save:?}");
            // The card is as wide as the window gives it (868 is a wide pane,
            // so 600 of it): Remove's words start in the card's left padding,
            // the verb's end in its right.
            let card_left = (868.0 - 600.0) / 2.0;
            assert!(remove.x - card_left < 24.0 + 4.0 + 40.0, "Remove is not at the left: {remove:?}");
            assert!(card_left + 600.0 - (save.x + save.width) < 24.0 + 4.0 + 40.0, "the verb is not at the right: {save:?}");
            let _ = sim.click("Remove");
            assert_eq!(sim.into_messages().collect::<Vec<Msg>>(), vec![Msg::Remove]);
        });
    }

    /// The foot is a fixed distance from the card's bottom border however
    /// much is above it, and a body too tall for the window scrolls
    /// inside a card that stops 24 short of the window's edges.
    #[test]
    fn the_foot_keeps_its_place_when_the_body_scrolls() {
        comfortable(|| {
            let drawn = |rows: usize| {
                let mut form = FormDialog::new("Many rows", Msg::Cancel).verb("Add", Some(Msg::Confirm));
                for n in 0..rows {
                    form = form.row(SettingRow::new(format!("Row {n}"), scale()).control(toggle(true, scale()).on_toggle(|_| Msg::Page)));
                }
                let layer = dialog_layer(Space::new().width(Length::Fill).height(Length::Fill), form.view(868.0, scale()), Msg::Cancel, 0.0);
                painted(unit(layer), 868, 500)
            };
            let measure_card = |p: &tiny_skia::Pixmap| {
                let border = surface::card_border();
                let lines = rows_with_run(p, 400, |r, g, b| is_color_rgb(r, g, b, border));
                let fill = rows_with_run(p, 100, is_text_fill);
                (*lines.first().expect("no card border"), *lines.last().unwrap(), *fill.last().expect("no verb"))
            };
            let (few_top, few_bottom, few_verb) = measure_card(&drawn(2));
            let (many_top, many_bottom, many_verb) = measure_card(&drawn(20));
            assert!(few_bottom - few_top < 452.0, "two rows fit: {few_top}..{few_bottom}");
            assert!((many_top - 24.0).abs() <= 1.5 && (many_bottom - (500.0 - 25.0)).abs() <= 1.5, "twenty rows stop 24 short of the edges: {many_top}..{many_bottom}");
            assert!((few_bottom - few_verb - (many_bottom - many_verb)).abs() <= 1.0, "the foot moved: {} against {}", few_bottom - few_verb, many_bottom - many_verb);
        });
    }

    fn is_color_rgb(r: u8, g: u8, b: u8, c: iced::Color) -> bool {
        let want = |v: f32| (v * 255.0).round() as i16;
        (i16::from(r) - want(c.r)).abs() <= 3 && (i16::from(g) - want(c.g)).abs() <= 3 && (i16::from(b) - want(c.b)).abs() <= 3
    }

    #[test]
    fn under_a_narrow_pane_the_dialog_fills_it_with_the_foot_pinned_at_every_text_scale() {
        comfortable(|| {
            for s in [1.0, 1.25, 1.6] {
                let font = FontScale(s);
                let form = FormDialog::new("Add a variable", Msg::Cancel)
                    .row(SettingRow::new("Name", font).control(text_field("Name", "AQ", ControlWidth::M, font).on_input(Msg::Typed)))
                    .verb("Add", Some(Msg::Confirm));
                // A 600 window with a rail of 56: a pane of 544, under 640.
                let layer = dialog_layer(Space::new().width(Length::Fill).height(Length::Fill), form.view(544.0, font), Msg::Cancel, 56.0);
                let drawn = painted(unit(layer), 600, 700);
                let fill = rows_with_run(&drawn, 60, is_text_fill);
                let bottom = *fill.last().expect("no verb");
                let top = fill[0];
                // Pinned: the verb ends one padding (24 at this scale) and
                // the border above the window's bottom, whatever the body.
                let gap = 700.0 - (bottom + 1.0 / SCALE);
                assert!((gap - (24.0 * s + 1.0)).abs() <= 2.0, "at {s}: the foot ends {gap} from the bottom");
                // One control tall.
                let tall = bottom - top;
                assert!((tall - density::control_height(font)).abs() <= 2.0, "at {s}: the verb is {tall} tall");
                // Square corners and edge to edge: the card's border is at the
                // pane's left, so the page's own colour shows nowhere in it.
                let at = |x: f32, y: f32| ((x * SCALE) as usize, (y * SCALE) as usize);
                // The border is on the pane's left edge, and the card's own
                // surface is under the foot's padding at the bottom.
                let (x, y) = at(56.3, 350.0);
                assert!(is_color(&drawn, x, y, surface::card_border()), "at {s}: the card does not start at the pane");
                let (x, y) = at(300.0, 695.0);
                assert!(is_color(&drawn, x, y, surface::sidebar()), "at {s}: the pane is not filled to the bottom");
                let (x, y) = at(599.0 - 1.0, 699.0 - 1.0);
                assert!(!is_color(&drawn, x, y, surface::root()), "at {s}: the corner is rounded or empty");
            }
        });
    }

    // --- the picker ------------------------------------------------------

    fn choices(n: u32, chosen: u32) -> Vec<PickerChoice<'static, Msg>> {
        (0..n)
            .map(|i| PickerChoice::new(format!("Window {i}"), Msg::Pick(i)).hint(format!("Title {i} · workspace 1")).selected(i == chosen).on_double_click(Msg::Double(i)))
            .collect()
    }

    #[test]
    fn a_picker_list_scrolls_inside_a_fixed_height_whatever_its_length() {
        comfortable(|| {
            for s in [1.0, 1.25, 1.6] {
                let font = FontScale(s);
                let height = |n: u32| {
                    let mut list: Element<'static, ()> = unit(picker_list(choices(n, 0), font));
                    measure(&mut list, 552.0).height
                };
                let want = 320.0 * s;
                for n in [0, 1, 3, 300] {
                    assert!((height(n) - want).abs() < 0.01, "{n} choices at {s}: {} not {want}", height(n));
                }
            }
        });
    }

    /// A counting stand-in for a choice's mark: how many of 300 were
    /// *drawn*, which is the cost a frame pays.
    struct Probe(std::rc::Rc<std::cell::Cell<usize>>);

    impl<M> Widget<M, iced::Theme, iced::Renderer> for Probe {
        fn size(&self) -> Size<Length> {
            Size::new(Length::Fixed(22.0), Length::Fixed(22.0))
        }
        fn layout(&mut self, _t: &mut Tree, _r: &iced::Renderer, _l: &Limits) -> Node {
            Node::new(Size::new(22.0, 22.0))
        }
        fn draw(&self, _t: &Tree, _r: &mut iced::Renderer, _th: &iced::Theme, _s: &renderer::Style, _l: Layout<'_>, _c: mouse::Cursor, _v: &Rectangle) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn three_hundred_choices_draw_only_the_ones_in_view() {
        comfortable(|| {
            let drawn = std::rc::Rc::new(std::cell::Cell::new(0));
            let all: Vec<PickerChoice<'static, ()>> = (0..300)
                .map(|i| {
                    let probe: Element<'static, ()> = Element::new(Probe(drawn.clone()));
                    PickerChoice::new(format!("Window {i}"), ()).mark(probe)
                })
                .collect();
            let _ = painted(picker_list(all, scale()), 560, 340);
            assert!(drawn.get() > 0, "the rig drew no choice at all");
            // 320 tall at 64 a row: five and a bit, never the 300.
            assert!(drawn.get() <= 8, "{} of 300 choices were drawn in one frame", drawn.get());
        });
    }

    #[test]
    fn only_the_chosen_picker_row_has_the_selection_fill() {
        comfortable(|| {
            let t = theme::app_theme();
            let weak = t.extended_palette().primary.weak.color;
            let drawn = painted(unit(picker_list(choices(4, 1), scale())), 560, 340);
            let band = rows_with_run(&drawn, 200, |r, g, b| is_color_rgb(r, g, b, weak));
            assert!(!band.is_empty(), "the chosen row has no selection fill");
            // The second row of 64: 64..128, less the hairline over its top.
            assert!(band.iter().all(|y| *y >= 63.0 && *y < 129.0), "the fill is outside the chosen row: {:?}..{:?}", band.first(), band.last());
            // The same list with nothing chosen has no purple at all.
            let none = painted(unit(picker_list(choices(4, 99), scale())), 560, 340);
            assert!(box_where(&none, |r, g, b| is_color_rgb(r, g, b, weak)).is_none(), "an unchosen list drew the selection fill");
            // Every one of these is pressable along its whole width, and a
            // double click is the verb.
            let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(560.0, 340.0), picker_list(choices(4, 1), scale()));
            let _ = sim.click("Window 2");
            assert_eq!(sim.into_messages().collect::<Vec<Msg>>(), vec![Msg::Pick(2)]);
        });
    }

    /// The bar of a list that scrolls took the end of the chosen row (found
    /// in the first render); a list that fits keeps its full width.
    #[test]
    fn a_scrollbar_keeps_off_the_rows_it_scrolls() {
        comfortable(|| {
            let weak = theme::app_theme().extended_palette().primary.weak.color;
            let right = |n: u32| {
                let drawn = painted(unit(picker_list(choices(n, 0), scale())), 560, 340);
                box_where(&drawn, |r, g, b| is_color_rgb(r, g, b, weak)).map(|b| b.x + b.width).expect("no chosen row")
            };
            assert!(right(20) <= 560.0 - 10.0, "the bar lies over the row: it ends at {}", right(20));
            assert!(right(2) >= 559.0, "a list that fits is reserved a bar's room: it ends at {}", right(2));
        });
    }

    #[test]
    fn a_double_click_on_a_choice_is_the_verb() {
        comfortable(|| {
            let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(560.0, 340.0), picker_list(choices(4, 1), scale()));
            let at = sim.find("Window 2").expect("no choice").bounds().center();
            sim.point_at(at);
            let _ = sim.simulate(press());
            let _ = sim.simulate(press());
            let messages: Vec<Msg> = sim.into_messages().collect();
            assert!(messages.contains(&Msg::Double(2)), "{messages:?}");
        });
    }

    // --- overlays and focus ------------------------------------------------

    #[test]
    fn a_dropdown_inside_the_dialog_opens_its_menu_above_it_and_can_be_chosen() {
        comfortable(|| {
            let options: Vec<String> = vec!["Alpha".into(), "Beta".into(), "Gamma".into()];
            let form = FormDialog::new("Pick", Msg::Cancel)
                .row(SettingRow::new("Kind", scale()).control(dropdown(options, Some("Alpha".to_string()), Msg::Chose, ControlWidth::M, scale())))
                .verb("Add", Some(Msg::Confirm));
            let layer = dialog_layer(page(), form.view(868.0, scale()), Msg::Cancel, 232.0);
            let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1100.0, 760.0), layer);
            // Neither the face nor the menu's options are text widgets a
            // selector can name (the pick list draws them itself): find the
            // row by its label, and press where the face is — the card is
            // 600 wide centred on the pane from 232, its controls end 28
            // in, so a 240 face is centred at 938 - 120 — then where the
            // third option is (36 a row, under the face).
            let y = sim.find("Kind").expect("no row").bounds().center().y;
            pointer(&mut sim, iced::Point::new(818.0, y), press());
            let third = iced::Point::new(818.0, y + 18.0 + 36.0 * 2.0 + 18.0);
            pointer(&mut sim, third, press());
            assert_eq!(sim.into_messages().collect::<Vec<Msg>>(), vec![Msg::Chose("Gamma".to_string())]);
        });
    }

    /// A field's focus is in the tree, not in what the host builds, so a
    /// view rebuilt with another line in the dialog (here the danger
    /// sentence arriving) must leave the field focused and its text where
    /// it was.
    #[test]
    fn a_text_field_inside_keeps_focus_and_its_text_across_a_view_rebuild() {
        use iced_runtime::user_interface::{Cache, UserInterface};
        comfortable(|| {
            let id = iced::widget::Id::new("dialog-name");
            let build = |danger: bool, value: &str| -> Element<'static, Msg> {
                let mut form = FormDialog::new("Add a variable", Msg::Cancel).row(
                    SettingRow::new("Name", scale())
                        .control(text_field("Name", value, ControlWidth::M, scale()).id(id.clone()).on_input(Msg::Typed)),
                );
                if danger {
                    form = form.danger("A wrong value here can stop your session starting.");
                }
                dialog_layer(page(), form.verb("Add", Some(Msg::Confirm)).view(868.0, scale()), Msg::Cancel, 232.0)
            };
            let size = iced::Size::new(1100.0, 760.0);
            let mut renderer = super::super::testing::renderer();
            let mut ui = UserInterface::build(build(false, "AQ"), size, Cache::default(), &mut renderer);
            ui.operate(&renderer, &mut iced_runtime::core::widget::operation::focusable::focus::<()>(id.clone()));
            let cache = ui.into_cache();
            // Rebuilt, with the sentence now in the card and the text as
            // the host holds it.
            let mut ui = UserInterface::build(build(true, "AQ"), size, cache, &mut renderer);
            let mut messages = Vec::new();
            let key = iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: Key::Character("c".into()),
                modified_key: Key::Character("c".into()),
                physical_key: iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::KeyC),
                location: iced::keyboard::Location::Standard,
                modifiers: iced::keyboard::Modifiers::empty(),
                text: Some("c".into()),
                repeat: false,
            });
            let _ = ui.update(&[key], iced::mouse::Cursor::Unavailable, &mut renderer, &mut iced_runtime::core::clipboard::Null, &mut messages);
            assert_eq!(messages, vec![Msg::Typed("AQc".to_string())], "the field lost its focus or its text in the rebuild");
        });
    }

    // --- never a keystroke ---------------------------------------------------

    #[test]
    fn nothing_typed_into_a_dialog_appears_in_its_debug_output() {
        let secret = "hunter2-Correct-Horse";
        comfortable(|| {
            let form = FormDialog::new("Connect to Cafe Slytherin", Msg::Typed(secret.to_string()))
                .row(
                    SettingRow::new("Password", scale())
                        .control(text_field("Password", secret, ControlWidth::M, scale()).secure(true).on_input(Msg::Typed)),
                )
                .error("The password for this network wasn't accepted.")
                .verb("Connect", Some(Msg::Typed(secret.to_string())))
                .remove("Forget", Msg::Typed(secret.to_string()));
            let shown = format!("{form:?} {:#?}", form);
            assert!(!shown.contains(secret), "{shown}");
            assert!(shown.contains("Connect to Cafe Slytherin"), "the title is how a dump says which dialog: {shown}");
            let choice = PickerChoice::new("Window", Msg::Typed(secret.to_string())).on_double_click(Msg::Typed(secret.to_string()));
            let shown = format!("{choice:?} {:#?}", choice);
            assert!(!shown.contains(secret), "{shown}");
            // A key is recognised by its name and never printed: the one
            // type here that reads one is a two-variant enum.
            let keys = format!("{:?} {:?}", dialog_key(&Key::Named(Named::Enter)), dialog_key(&Key::Character(secret.into())));
            assert!(!keys.contains(secret), "{keys}");
        });
    }
}
