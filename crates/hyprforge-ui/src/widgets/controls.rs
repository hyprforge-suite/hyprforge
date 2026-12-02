//! The controls a setting row holds: a switch, a slider with its value
//! beside it, a dropdown, and a segmented choice.
//!
//! Each is iced's own widget with the suite's look applied, not a
//! reimplementation — the behaviour (keyboard, dragging, the open menu)
//! is iced's and stays iced's.

use super::field::inset_field_style;
use crate::density::{self, ControlWidth, Density};
use crate::theme::{self, surface, FontScale};
use iced::widget::overlay::menu;
use iced::widget::text::LineHeight;
use iced::widget::{button, container, pick_list, row, slider, text, text_input, toggler, TextInput, Toggler};
use iced::{Background, Border, Element, Length, Pixels};

// --- toggle ----------------------------------------------------------------

/// A switch's height at 100% scale; iced draws it twice as wide.
///
/// The mockup's switch is about 38×22. iced's `size` is the height, and
/// the track is `2 × size` wide, so 20 lands within a couple of pixels of
/// both.
const TOGGLE_BASE: f32 = 20.0;

/// The Comfortable switch's height. The design drew 44 x 24, which iced's
/// switch cannot be: its track is exactly twice its height
/// (`iced_widget` 0.14 `toggler.rs`), so a 24 tall switch is 48 wide.
/// Writing a switch of our own to win four pixels is what `controls.rs`
/// rules out, so the height is the design's and the width is iced's.
const TOGGLE_COMFORTABLE: f32 = 24.0;

/// An on/off switch — what every boolean setting is, rather than a
/// checkbox.
///
/// A checkbox reads as "include this in something", which is right for
/// picking rows and wrong for a setting that is simply on or off. The
/// caller attaches `on_toggle`; a switch without one is drawn disabled,
/// which is how iced says "you cannot change this here".
pub fn toggle<'a, Message: 'a>(is_on: bool, scale: FontScale) -> Toggler<'a, Message> {
    let base = match density::active() {
        Density::Compact => TOGGLE_BASE,
        Density::Comfortable => TOGGLE_COMFORTABLE,
    };
    toggler(is_on).size(scale.apply(base)).style(toggle_style)
}

/// The switch's look: the accent when on, the border grey when off, a
/// dark knob either way.
///
/// On is the accent because "on" is one of the two things purple means
/// here (the other is "selected"). Off is not a state colour — off is
/// not an error — so it is the lightest grey in the ramp.
pub fn toggle_style(t: &iced::Theme, status: toggler::Status) -> toggler::Style {
    let palette = t.extended_palette();
    let (is_on, hovered, disabled) = match status {
        toggler::Status::Active { is_toggled } => (is_toggled, false, false),
        toggler::Status::Hovered { is_toggled } => (is_toggled, true, false),
        toggler::Status::Disabled { is_toggled } => (is_toggled, false, true),
    };
    let track = match (is_on, hovered) {
        (true, false) => palette.primary.base.color,
        (true, true) => palette.primary.strong.color,
        (false, _) => surface::card_border(),
    };
    let fade = |c: iced::Color| if disabled { iced::Color { a: c.a * 0.5, ..c } } else { c };
    toggler::Style {
        background: Background::Color(fade(track)),
        // Off and hovered gets an outline, so pointing at a switch that
        // is off still says "this responds" without borrowing the accent
        // that would make it look on.
        background_border_width: if hovered && !is_on { 1.0 } else { 0.0 },
        background_border_color: theme::text_dim(),
        // Comfortable off: the thumb in the dim text colour. The dark
        // thumb on the grey track is what Compact draws, and in the
        // pictures it is a light one — a switch that is off has to read as
        // a switch. (Compact has the same dark thumb and keeps it: Files'
        // and the process manager's pixels do not move here.)
        foreground: Background::Color(fade(if !is_on && density::active() == Density::Comfortable {
            theme::text_dim()
        } else {
            surface::sidebar()
        })),
        foreground_border_width: 0.0,
        foreground_border_color: iced::Color::TRANSPARENT,
        text_color: Some(theme::text()),
        border_radius: None,
        padding_ratio: 0.14,
    }
}

// --- sliders ---------------------------------------------------------------

/// How wide a slider's track is at 100%. The mockup's 150px: long enough
/// to place a value by eye, short enough to leave the label its room.
const SLIDER_WIDTH_BASE: f32 = 150.0;

/// Room for the readout beside a slider — "12 px", "1.60×" — so the
/// track does not shuffle sideways as the number gains a digit.
const READOUT_WIDTH_BASE: f32 = 56.0;

/// A slider with its value written beside it in the mono font.
///
/// The readout is what makes a slider usable for a setting: dragging to
/// "about there" is fine for volume and useless for a gap in pixels,
/// where the number is the point. The caller formats it, because only
/// the caller knows whether it is pixels, a scale or a percentage.
///
/// `on_release` is for settings that write a file: sending every
/// intermediate value of a drag to disk is a rewrite per pixel.
pub fn value_slider<'a, Message: Clone + 'a>(
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    step: f32,
    on_change: impl Fn(f32) -> Message + 'a,
    on_release: Option<Message>,
    readout: String,
    scale: FontScale,
) -> Element<'a, Message> {
    let mut track = slider(range, value, on_change)
        .step(step)
        .width(Length::Fixed(scale.apply(SLIDER_WIDTH_BASE)))
        .style(slider_style);
    if let Some(release) = on_release {
        track = track.on_release(release);
    }
    if density::active() == Density::Comfortable {
        // The value stands in the row's value position, dim, before the
        // track, so the track's end is the row's right edge like every
        // other control's. Nothing is drawn for an empty readout: a
        // blank slot would push the track off the edge for no reason.
        let track = track.width(Length::Fixed(density::control_width(ControlWidth::M, scale)));
        let mut line = row![].spacing(theme::spacing::MS).align_y(iced::Alignment::Center);
        if !readout.is_empty() {
            line = line.push(
                text(readout)
                    .font(theme::mono_font())
                    .size(scale.apply(density::VALUE_TEXT_BASE))
                    .color(theme::text_dim()),
            );
        }
        return line.push(track).into();
    }
    row![
        track,
        text(readout)
            .font(theme::mono_font())
            .size(scale.apply(density::META_TEXT_BASE))
            .color(theme::text())
            .width(Length::Fixed(scale.apply(READOUT_WIDTH_BASE)))
            .align_x(iced::alignment::Horizontal::Right),
    ]
    .spacing(crate::theme::spacing::SM)
    .align_y(iced::Alignment::Center)
    .into()
}

/// A slider over a list of values, where only the listed ones exist.
///
/// A monitor's scale is the case this is for: Hyprland accepts 1.0,
/// 1.25, 1.6 and not 1.4, so a continuous slider would offer values that
/// get refused. This one slides over *positions* in the list, so there is
/// no position between two valid values to land on. The caller keeps the
/// list and looks the value up by index.
///
/// A list of one or none has nothing to slide between, so it is drawn as
/// its readout alone rather than as a track with its handle stuck.
pub fn stepped_slider<'a, Message: Clone + 'a>(
    count: usize,
    index: usize,
    on_change: impl Fn(usize) -> Message + 'a,
    on_release: Option<Message>,
    readout: String,
    scale: FontScale,
) -> Element<'a, Message> {
    if count < 2 {
        return text(readout)
            .font(theme::mono_font())
            .size(scale.apply(density::META_TEXT_BASE))
            .into();
    }
    let last = (count - 1) as f32;
    value_slider(
        0.0..=last,
        index.min(count - 1) as f32,
        1.0,
        move |raw| on_change(step_index(count, raw)),
        on_release,
        readout,
        scale,
    )
}

/// The list position a slider's raw value means: the nearest one, never
/// past either end.
///
/// iced's `step` already rounds, but a drag can deliver the range's own
/// end as a float that is not quite an integer, and a value from outside
/// the range must not index past the list. `NaN` is the first position,
/// because it is the only answer that is always valid.
pub fn step_index(count: usize, raw: f32) -> usize {
    if count == 0 || !raw.is_finite() {
        return 0;
    }
    (raw.round().max(0.0) as usize).min(count - 1)
}

/// The track: accent up to the handle, border grey after it, and a
/// light handle — the mockup's rail.
pub fn slider_style(t: &iced::Theme, status: slider::Status) -> slider::Style {
    let palette = t.extended_palette();
    let filled = match status {
        slider::Status::Active => palette.primary.base.color,
        slider::Status::Hovered | slider::Status::Dragged => palette.primary.strong.color,
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (Background::Color(filled), Background::Color(surface::card_border())),
            width: 4.0,
            border: Border { radius: 2.0.into(), ..Border::default() },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 7.0 },
            background: Background::Color(theme::text()),
            border_width: 0.0,
            border_color: iced::Color::TRANSPARENT,
        },
    }
}

// --- dropdown --------------------------------------------------------------

/// A closed `pick_list`'s look: the inset field's, so a dropdown beside a
/// text field reads as the same kind of control.
///
/// Apply as `.style(dropdown_style).menu_style(dropdown_menu_style)`.
/// Style functions rather than a wrapper widget, because `pick_list` is
/// generic over what it lists and how, and a wrapper would have to
/// re-expose every one of those parameters to add nothing.
pub fn dropdown_style(t: &iced::Theme, status: pick_list::Status) -> pick_list::Style {
    let inset = inset_field_style(t);
    let border = match status {
        pick_list::Status::Active => inset.border,
        // Hover and open outline in the dim text colour, not the accent:
        // an open menu is not a selection.
        pick_list::Status::Hovered | pick_list::Status::Opened { .. } => {
            Border { color: theme::text_dim(), ..inset.border }
        }
    };
    pick_list::Style {
        text_color: theme::text(),
        placeholder_color: theme::text_dim(),
        handle_color: theme::text_dim(),
        background: inset.background.unwrap_or(Background::Color(surface::card())),
        border,
    }
}

/// An open dropdown's list. The highlighted option is the selection
/// colour, because it is the option you are about to select.
pub fn dropdown_menu_style(t: &iced::Theme) -> menu::Style {
    let palette = t.extended_palette();
    menu::Style {
        background: Background::Color(surface::card()),
        border: Border {
            radius: density::inner_radius().into(),
            width: 1.0,
            color: surface::card_border(),
        },
        text_color: theme::text(),
        selected_text_color: theme::text(),
        selected_background: Background::Color(palette.primary.weak.color),
        shadow: iced::Shadow::default(),
    }
}

/// The line a control's text sits in, at 100%. A control's height is this
/// plus its padding, so one height holds whatever the font's own line
/// would have been: iced sizes a dropdown and a field from the text's line
/// height, and left to its default two of them differ by a pixel.
const CONTROL_LINE_BASE: f32 = 20.0;

/// The padding above and below the line inside a control that is
/// [`density::control_height`] tall.
fn control_padding(scale: FontScale) -> iced::Padding {
    let vertical = ((density::control_height(scale) - scale.apply(CONTROL_LINE_BASE)) / 2.0).max(0.0);
    iced::Padding::from([vertical, scale.apply(12.0)])
}

/// A dropdown: iced's `pick_list`, sized and drawn as the suite's one
/// control. [`density::control_height`] tall and a fixed
/// [`ControlWidth`] wide whatever its options say, the control's text at
/// 14, the closed look of [`dropdown_style`] and the open list of
/// [`dropdown_menu_style`], and iced's own arrow (drawn from the icon
/// font iced bundles, so the same on every machine).
///
/// Takes a width *class* and never a number, so a page cannot invent a
/// fourth width. Wording an option to fit is the page's job.
pub fn dropdown<'a, T, L, V, Message>(
    options: L,
    selected: Option<V>,
    on_select: impl Fn(T) -> Message + 'a,
    width: ControlWidth,
    scale: FontScale,
) -> Element<'a, Message>
where
    T: ToString + PartialEq + Clone + 'a,
    L: std::borrow::Borrow<[T]> + 'a,
    V: std::borrow::Borrow<T> + 'a,
    Message: Clone + 'a,
{
    dropdown_with(options, selected, None, on_select, width, scale)
}

/// A [`dropdown`] that says something while nothing is chosen — "Choose…",
/// "Select a monitor", "Not chosen — whatever registered for it" — in the
/// dim colour at the value size. The words are gone once `selected` is
/// `Some`.
pub fn dropdown_saying<'a, T, L, V, Message>(
    options: L,
    selected: Option<V>,
    saying: impl Into<String>,
    on_select: impl Fn(T) -> Message + 'a,
    width: ControlWidth,
    scale: FontScale,
) -> Element<'a, Message>
where
    T: ToString + PartialEq + Clone + 'a,
    L: std::borrow::Borrow<[T]> + 'a,
    V: std::borrow::Borrow<T> + 'a,
    Message: Clone + 'a,
{
    dropdown_with(options, selected, Some(saying.into()), on_select, width, scale)
}

fn dropdown_with<'a, T, L, V, Message>(
    options: L,
    selected: Option<V>,
    saying: Option<String>,
    on_select: impl Fn(T) -> Message + 'a,
    width: ControlWidth,
    scale: FontScale,
) -> Element<'a, Message>
where
    T: ToString + PartialEq + Clone + 'a,
    L: std::borrow::Borrow<[T]> + 'a,
    V: std::borrow::Borrow<T> + 'a,
    Message: Clone + 'a,
{
    let wide = density::control_width(width, scale);
    let mut padding = control_padding(scale);
    let comfortable = density::active() == Density::Comfortable;
    if comfortable {
        // Room on the right for the chevron drawn over it below.
        padding.right = scale.apply(12.0 + 10.0 + 8.0);
    }
    // What is *shown* is cut to fit; what is chosen and sent is not. Each
    // option travels with the words to draw for it, and the words are
    // what `pick_list` asks `ToString` for; the message is built from the
    // value that travelled alongside.
    let face_width = (wide - padding.left - padding.right).max(0.0);
    let size = scale.apply(density::VALUE_TEXT_BASE);
    let face = |value: &T| Face::new(value.clone(), comfortable.then_some(face_width), size);
    let faces: Vec<Face<T>> = options.borrow().iter().map(&face).collect();
    let chosen: Option<Face<T>> = selected.map(|v| face(v.borrow()));
    let mut list = pick_list(faces, chosen, move |picked: Face<T>| on_select(picked.value))
        .width(Length::Fixed(wide))
        .padding(padding)
        .text_size(scale.apply(density::VALUE_TEXT_BASE))
        .text_line_height(LineHeight::Absolute(Pixels(scale.apply(CONTROL_LINE_BASE))))
        .style(dropdown_style)
        .menu_style(dropdown_menu_style);
    // Set before the chevron is stacked on: it is the list's own, and
    // `dropdown_style` already draws it in the dim colour.
    if let Some(saying) = saying {
        list = list.placeholder(saying);
    }
    if !comfortable {
        return list.into();
    }
    // The pictures draw a thin chevron where iced draws a filled triangle,
    // and a `pick_list` can only take a glyph from a font. So its own
    // handle is switched off and a drawn chevron laid over that end of it:
    // a container takes no part in pointer events, so a press on it still
    // reaches the list beneath.
    let chevron = crate::glyph::chevron(crate::glyph::Chevron::Down, scale.apply(10.0), theme::text_dim());
    iced::widget::stack![
        list.handle(pick_list::Handle::None),
        container(chevron)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_right(Length::Fill)
            .center_y(Length::Fill)
            .padding(iced::Padding { right: scale.apply(12.0), ..iced::Padding::ZERO }),
    ]
    .width(Length::Fixed(wide))
    .height(Length::Fixed(density::control_height(scale)))
    .into()
}

/// Two short fields side by side — X and Y, width and height, minimum and
/// maximum — as one control: each [`ControlWidth::S`] wide with 12 between,
/// 252 at 100%.
///
/// Used as a setting row's control the pair ends on the same right edge as
/// every other control; a bare `row![a, b]` would sit at the left of
/// whatever it was put in. The fields are given as [`text_field`]s, and
/// their width is set here, so a pair cannot be anything but two Ss.
pub fn field_pair<'a, Message: Clone + 'a>(
    first: TextInput<'a, Message>,
    second: TextInput<'a, Message>,
    scale: FontScale,
) -> Element<'a, Message> {
    let short = Length::Fixed(density::control_width(ControlWidth::S, scale));
    row![first.width(short), second.width(short)].spacing(scale.apply(12.0)).into()
}

/// An option with the words to show for it.
///
/// Equal when the *values* are: the elided words are only a face, and two
/// options that happen to be cut the same way are still two options.
#[derive(Clone)]
struct Face<T> {
    value: T,
    shown: String,
}

impl<T: ToString> Face<T> {
    /// `fit`: the width the words must fit in, or `None` to show them whole.
    fn new(value: T, fit: Option<f32>, size: f32) -> Self {
        let whole = value.to_string();
        let shown = match fit {
            Some(width) => elide(&whole, width, size),
            None => whole,
        };
        Self { value, shown }
    }
}

impl<T: PartialEq> PartialEq for Face<T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<T> std::fmt::Display for Face<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.shown)
    }
}

/// How many faces are remembered. A few thousand covers every list this
/// suite draws (a font family list is several hundred) and bounds the map
/// when the scale or the list keeps changing: full, it is emptied and
/// refills with what is on screen.
const FACE_CACHE_MAX: usize = 4096;

thread_local! {
    /// `(value, room, size)` to the words shown for it. iced rebuilds the
    /// view on every message, and every dropdown with it; shaping each
    /// option again for text that has not changed is hundreds of shapings a
    /// keystroke on a page with a font list.
    static FACES: std::cell::RefCell<std::collections::HashMap<(String, u32, u32), String>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    /// Shapings done on this thread, for the test that says a second build
    /// does none.
    #[cfg(test)]
    static SHAPINGS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// [`elide_uncached`], remembered. An option is shaped when it first
/// appears and not again until the cache is emptied.
fn elide(value: &str, width: f32, size: f32) -> String {
    let key = (value.to_string(), width.to_bits(), size.to_bits());
    if let Some(hit) = FACES.with(|faces| faces.borrow().get(&key).cloned()) {
        return hit;
    }
    let shown = elide_uncached(value, width, size);
    FACES.with(|faces| {
        let mut faces = faces.borrow_mut();
        if faces.len() >= FACE_CACHE_MAX {
            faces.clear();
        }
        faces.insert(key, shown.clone());
    });
    shown
}

/// `value` cut to fit `width` at `size`, with an ellipsis where it was cut.
///
/// A path keeps its **end** — the file name is the part that says which
/// file it is — and loses the start: `…/Wallpapers/night-4k.png`. Anything
/// else keeps its start and loses the end. Measured with the same shaper
/// `clamped_text` uses, so the words and the width agree.
///
/// Caveat: it measures in `Font::default()`, and `pick_list` draws in the
/// renderer's default font. Those are the same font today; the day an app
/// sets `default_font`, the words would be cut for the wrong font's width.
fn elide_uncached(value: &str, width: f32, size: f32) -> String {
    use iced::advanced::graphics::text::Paragraph as Shaped;
    use iced::advanced::text::{self, Paragraph, Text};
    use iced::widget::text::{LineHeight, Shaping, Wrapping};
    use unicode_segmentation::UnicodeSegmentation;
    let measure = |s: &str| {
        #[cfg(test)]
        SHAPINGS.with(|n| n.set(n.get() + 1));
        Shaped::with_text(Text {
            content: s,
            bounds: iced::Size::new(f32::INFINITY, f32::INFINITY),
            size: Pixels(size),
            line_height: LineHeight::default(),
            font: iced::Font::default(),
            align_x: text::Alignment::Left,
            align_y: iced::alignment::Vertical::Top,
            shaping: Shaping::Advanced,
            wrapping: Wrapping::None,
        })
        .min_bounds()
        .width
    };
    if measure(value) <= width {
        return value.to_string();
    }
    let cuts: Vec<usize> = value.grapheme_indices(true).map(|(at, _)| at).collect();
    if value.contains('/') {
        // The longest end that fits behind an ellipsis: binary search for
        // the earliest start whose "…end" still fits.
        let (mut lo, mut hi) = (0usize, cuts.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            if measure(&format!("…{}", &value[cuts[mid]..])) <= width {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        return match cuts.get(lo) {
            Some(at) => format!("…{}", &value[*at..]),
            None => "…".to_string(),
        };
    }
    let (mut lo, mut hi) = (0usize, cuts.len());
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if measure(&format!("{}…", value[..cuts[mid]].trim_end())) <= width {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    format!("{}…", value[..cuts.get(lo).copied().unwrap_or(0)].trim_end())
}

/// A text field, one [`density::control_height`] tall and a fixed
/// [`ControlWidth`] wide: S for a typed number or a port, M for the usual
/// value, L for a sentence or a command. The caller attaches `on_input`.
///
/// Sized exactly as [`dropdown`] is, so a field and a dropdown in two
/// rows end on one edge and are one height.
pub fn text_field<'a, Message: Clone + 'a>(
    placeholder: &str,
    value: &str,
    width: ControlWidth,
    scale: FontScale,
) -> TextInput<'a, Message> {
    text_input(placeholder, value)
        .width(Length::Fixed(density::control_width(width, scale)))
        .padding(control_padding(scale))
        .size(scale.apply(density::VALUE_TEXT_BASE))
        .line_height(LineHeight::Absolute(Pixels(scale.apply(CONTROL_LINE_BASE))))
        .style(super::field::inset_input_style)
}

// --- segmented -------------------------------------------------------------

/// What the lit segment of a segmented control means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentLook {
    /// A mode of the window — Files' list/grid switch. The lit segment is
    /// an elevation step, not the accent: the mode is not a selection,
    /// and a second purple on the bar would compete with the one that
    /// means "selected".
    Quiet,
    /// The value of a setting — Dwindle or Master, Off/Always/Fullscreen.
    /// The lit segment *is* the chosen value, so it is the accent.
    Choice,
}

/// One segment's look, for a button placed inside [`segmented`].
pub fn segment_style(
    look: SegmentLook,
    active: bool,
) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |t, status| {
        let palette = t.extended_palette();
        let hovered = matches!(status, button::Status::Hovered);
        let (background, text_color) = match (look, active) {
            (SegmentLook::Choice, true) => {
                (Some(palette.primary.base.color), palette.primary.base.text)
            }
            (SegmentLook::Quiet, true) => (Some(surface::row()), theme::text()),
            (_, false) => (hovered.then(surface::row), theme::text_dim()),
        };
        button::Style {
            background: background.map(Background::Color),
            text_color,
            border: Border { radius: density::nested_radius().into(), ..Border::default() },
            ..button::Style::default()
        }
    }
}

/// The groove a row of segments sits in.
///
/// Filled with the sidebar's colour rather than the inset fields', so it
/// reads as a groove cut into the surface rather than as a raised control.
///
/// Content-sized, and in Comfortable one control tall. [`segmented_choice`]
/// is the one that also takes a width class.
pub fn segmented<'a, Message: 'a>(
    segments: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    segmented_in(segments, Length::Shrink, FontScale(theme::active().font_scale))
}

fn segmented_in<'a, Message: 'a>(
    segments: impl IntoIterator<Item = Element<'a, Message>>,
    width: Length,
    scale: FontScale,
) -> Element<'a, Message> {
    // Compact builds exactly what it always built: no width is set
    // unless one was asked for, and no height ever.
    let mut line = row(segments).spacing(3.0).align_y(iced::Alignment::Center);
    // Given a width, the segments share it: the row takes the track's
    // width and each segment is a fill portion of it.
    let fixed = !matches!(width, Length::Shrink);
    if fixed {
        line = line.width(Length::Fill);
    }
    let mut track = container(line).padding(3.0);
    if fixed {
        track = track.width(width);
    }
    if density::active() == Density::Comfortable {
        track = track
            .height(Length::Fixed(density::control_height(scale)))
            .align_y(iced::alignment::Vertical::Center);
    }
    track
        .style(|_t: &iced::Theme| container::Style {
            background: Some(Background::Color(surface::sidebar())),
            border: Border {
                radius: density::inner_radius().into(),
                width: 1.0,
                color: surface::card_border(),
            },
            ..container::Style::default()
        })
        .into()
}

/// A setting whose value is one of a few named options, shown all at
/// once — the mockup's `Off | Always | Fullscreen`.
///
/// For three or four short options. Past that the row runs out of room
/// and a dropdown is the honest control.
pub fn segmented_choice<'a, T, Message>(
    options: &[T],
    selected: Option<&T>,
    label: impl Fn(&T) -> String,
    on_select: impl Fn(T) -> Message,
    scale: FontScale,
) -> Element<'a, Message>
where
    T: Clone + PartialEq,
    Message: Clone + 'a,
{
    if density::active() == Density::Comfortable {
        // Equal segments filling a width class: M for a two-way choice,
        // L for three or more, so the choice ends on the same edge as
        // the dropdowns above and below it.
        let width = if options.len() >= 3 { ControlWidth::L } else { ControlWidth::M };
        let segments = options.iter().map(|option| {
            let active = selected == Some(option);
            button(
                container(text(label(option)).size(scale.apply(density::VALUE_TEXT_BASE)))
                    .center(Length::Fill),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(0.0)
            .on_press(on_select(option.clone()))
            .style(segment_style(SegmentLook::Choice, active))
            .into()
        });
        return segmented_in(segments, Length::Fixed(density::control_width(width, scale)), scale);
    }
    segmented(options.iter().map(|option| {
        let active = selected == Some(option);
        button(text(label(option)).size(scale.apply(density::META_TEXT_BASE)))
            .padding([2.0, scale.apply(10.0)])
            .on_press(on_select(option.clone()))
            .style(segment_style(SegmentLook::Choice, active))
            .into()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A monitor's scales are a list, not a range: no drag may produce a
    /// position between two of them, or past either end.
    #[test]
    fn the_scale_slider_cannot_land_between_valid_scales() {
        let scales = [1.0, 1.25, 1.6, 2.0];
        let n = scales.len();
        let mut raw = -1.0_f32;
        while raw <= n as f32 + 1.0 {
            let i = step_index(n, raw);
            assert!(i < n, "{raw} indexed past the list");
            assert!(scales.contains(&scales[i]));
            raw += 0.05;
        }
        assert_eq!(step_index(n, 1.49), 1);
        assert_eq!(step_index(n, 1.51), 2);
        assert_eq!(step_index(n, f32::NAN), 0);
        assert_eq!(step_index(0, 3.0), 0, "an empty list still answers");
    }

    /// On is the accent and off is not — and off is never a state
    /// colour, because a setting being off is not an error.
    #[test]
    fn a_switch_is_the_accent_when_on_and_plain_grey_when_off() {
        let t = theme::app_theme();
        let accent = t.extended_palette().primary.base.color;
        let on = toggle_style(&t, toggler::Status::Active { is_toggled: true });
        let off = toggle_style(&t, toggler::Status::Active { is_toggled: false });
        assert_eq!(on.background, Background::Color(accent));
        assert_eq!(off.background, Background::Color(surface::card_border()));
        for state in [theme::error(), theme::warning(), theme::success(), theme::info()] {
            assert_ne!(off.background, Background::Color(state));
        }
    }

    /// Only a `Choice` segment lights up in the accent. Files' view-mode
    /// switch is a mode, not a value, and a second purple on its bar
    /// would read as a second selection.
    #[test]
    fn only_a_value_choice_lights_its_segment_in_the_accent() {
        let t = theme::app_theme();
        let accent = Some(Background::Color(t.extended_palette().primary.base.color));
        let choice = segment_style(SegmentLook::Choice, true)(&t, button::Status::Active);
        let quiet = segment_style(SegmentLook::Quiet, true)(&t, button::Status::Active);
        assert_eq!(choice.background, accent);
        assert_ne!(quiet.background, accent);
        for look in [SegmentLook::Choice, SegmentLook::Quiet] {
            let hovered = segment_style(look, false)(&t, button::Status::Hovered);
            assert_ne!(hovered.background, accent, "hovering is not choosing ({look:?})");
        }
    }

    use super::super::testing::measure;
    use super::super::{danger_button, pending_bar, primary_button, search_field, secondary_button};

    fn size_of(mut element: Element<'_, ()>) -> iced::Size {
        measure(&mut element, 600.0)
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    /// Every control an app draws today, measured through the rig before
    /// density reached it, at two scales. Buttons, the switch, the slider
    /// and the segmented track are sized by iced's own defaults and this
    /// crate's constants together, so what they draw is what is pinned,
    /// not a constant: Files, procman and Media must not move.
    #[test]
    fn compact_controls_draw_the_sizes_they_drew_before_density() {
        // (scale, button height, switch w x h, slider w x h, segmented h, search h, bar h)
        let before = [
            (1.0, 30.8, (40.0, 20.0), (214.0, 16.9), 26.9, 28.0, 46.8),
            (1.5, 30.8, (60.0, 30.0), (317.0, 25.35), 35.35, 42.0, 46.8),
        ];
        for (s, button, switch, slider, segmented, search, bar) in before {
            let scale = FontScale(s);
            let text = size_of(iced::widget::text("Apply").into());
            for (name, drawn) in [
                ("primary", size_of(primary_button("Apply").on_press(()).into())),
                ("secondary", size_of(secondary_button("Apply").on_press(()).into())),
                ("danger", size_of(danger_button("Apply", ()))),
            ] {
                assert!(near(drawn.height, button), "{name} button is {} tall at {s}", drawn.height);
                assert!(near(drawn.width, text.width + 20.0), "{name} button is {} wide at {s}", drawn.width);
            }
            let drawn = size_of(toggle(false, scale).on_toggle(|_| ()).into());
            assert!(near(drawn.width, switch.0) && near(drawn.height, switch.1), "switch {drawn:?} at {s}");
            let drawn = size_of(value_slider(0.0..=1.0, 0.5, 0.1, |_| (), None, "50%".into(), scale));
            assert!(near(drawn.width, slider.0) && near(drawn.height, slider.1), "slider {drawn:?} at {s}");
            // Content-sized: the words, 10px a side, and the groove.
            let words: f32 = ["A", "B", "C"]
                .iter()
                .map(|w| size_of(iced::widget::text(*w).size(scale.apply(density::META_TEXT_BASE)).into()).width)
                .sum();
            let drawn = size_of(segmented_choice(&["A", "B", "C"], Some(&"A"), |w| w.to_string(), |_| (), scale));
            assert!(near(drawn.height, segmented), "segmented track {} tall at {s}", drawn.height);
            assert!(near(drawn.width, words + 3.0 * 2.0 * scale.apply(10.0) + 2.0 * 3.0 + 6.0), "segmented track {} wide at {s}", drawn.width);
            let drawn = size_of(search_field("x", "", |_| (), None, None, scale).into());
            assert!(near(drawn.height, search), "search field {} tall at {s}", drawn.height);
            let drawn = size_of(pending_bar("1 change".into(), None, Some(()), (), scale));
            assert!(near(drawn.height, bar), "pending bar {} tall at {s}", drawn.height);
        }
    }

    // --- Comfortable: one height, three widths, one right edge --------------

    use super::super::testing::{ink, ink_box, rightmost_ink_x, SCALE};
    use super::super::{setting_row, tri_state};
    use crate::density::testing::with;

    fn comfortable<R>(f: impl FnOnce() -> R) -> R {
        with(Density::Comfortable, f)
    }

    fn options() -> Vec<String> {
        ["5 minutes", "Show the power menu"].map(String::from).to_vec()
    }

    fn a_dropdown(choice: &str, width: ControlWidth) -> Element<'static, ()> {
        dropdown(options(), Some(choice.to_string()), |_| (), width, FontScale::default())
    }

    fn a_field(width: ControlWidth) -> Element<'static, ()> {
        text_field("name", "value", width, FontScale::default()).on_input(|_| ()).into()
    }

    fn a_choice(labels: &[&'static str]) -> Element<'static, ()> {
        segmented_choice(labels, Some(&labels[0]), |l| l.to_string(), |_| (), FontScale::default())
    }

    /// The owner's ask by name: "consistent sizing for all input boxes
    /// and drop downs". Laid out exactly, and drawn, because a height that
    /// is right in layout and clipped on screen is still wrong.
    #[test]
    fn every_dropdown_field_button_and_segmented_track_is_one_control_height_tall() {
        comfortable(|| {
            // Buttons read the theme's font scale (they are given none),
            // and a test cannot install a theme; at the identity scale
            // theirs is the one in force, so they are checked there only.
            for (s, with_buttons) in [(1.0f32, true), (1.25, false), (1.6, false)] {
                let scale = FontScale(s);
                let tall = 36.0 * s;
                let mut makers: Vec<(&str, Element<'static, ()>)> = vec![
                    ("dropdown", dropdown(options(), Some("5 minutes".to_string()), |_| (), ControlWidth::M, scale)),
                    ("text field", text_field("name", "value", ControlWidth::M, scale).on_input(|_| ()).into()),
                    ("number field", text_field("1", "22", ControlWidth::S, scale).on_input(|_| ()).into()),
                    ("two-way choice", segmented_choice(&["On", "Off"], Some(&"On"), |l| l.to_string(), |_| (), scale)),
                    ("three-way choice", segmented_choice(&["Off", "Always", "Fullscreen"], Some(&"Off"), |l| l.to_string(), |_| (), scale)),
                    ("search field", search_field("Search", "", |_| (), None, None, scale).into()),
                ];
                if with_buttons {
                    makers.push(("primary button", primary_button("Apply").on_press(()).into()));
                    makers.push(("secondary button", secondary_button("Discard").on_press(()).into()));
                }
                for (name, element) in makers {
                    // Drawn twice: laid out, and painted.
                    let exact = size_of(element).height;
                    assert!((exact - tall).abs() < 0.01, "{name} lays out {exact} tall at {s}");
                }
                let drawn_names = ["dropdown", "text field", "two-way choice", "search field"];
                for name in drawn_names {
                    let element: Element<'static, ()> = match name {
                        "dropdown" => dropdown(options(), Some("5 minutes".to_string()), |_| (), ControlWidth::M, scale),
                        "text field" => text_field("name", "value", ControlWidth::M, scale).on_input(|_| ()).into(),
                        "two-way choice" => segmented_choice(&["On", "Off"], Some(&"On"), |l| l.to_string(), |_| (), scale),
                        _ => search_field("Search", "", |_| (), None, None, scale).into(),
                    };
                    let drawn = ink_box(&ink(element, 420, 90)).unwrap_or_else(|| panic!("the rig drew no {name}"));
                    // One physical pixel at the rig's 1.6 scale.
                    assert!((drawn.height - tall).abs() <= 1.0 / SCALE + 0.01, "{name} draws {} tall at {s}", drawn.height);
                }
            }
            // Buttons painted, at the identity scale.
            for (name, button) in [
                ("primary button", primary_button("Apply").on_press(()).into()),
                ("secondary button", secondary_button("Discard").on_press(()).into()),
            ] as [(&str, Element<'static, ()>); 2]
            {
                let drawn = ink_box(&ink(button, 420, 90)).unwrap_or_else(|| panic!("the rig drew no {name}"));
                assert!((drawn.height - 36.0).abs() <= 1.0 / SCALE + 0.01, "{name} draws {} tall", drawn.height);
            }
        });
    }

    #[test]
    fn a_dropdown_is_width_m_whatever_its_options_say() {
        comfortable(|| {
            for choice in ["5 minutes", "Show the power menu"] {
                let width = size_of(a_dropdown(choice, ControlWidth::M)).width;
                assert_eq!(width, 240.0, "laid out for {choice:?}");
                let drawn = ink_box(&ink(a_dropdown(choice, ControlWidth::M), 420, 70)).expect("the rig drew nothing");
                assert!((drawn.width - 240.0).abs() <= 1.0, "drawn {} wide for {choice:?}", drawn.width);
            }
            assert_eq!(size_of(a_dropdown("5 minutes", ControlWidth::S)).width, 120.0);
            assert_eq!(size_of(a_dropdown("5 minutes", ControlWidth::L)).width, 360.0);
            assert_eq!(size_of(a_field(ControlWidth::S)).width, 120.0);
        });
    }

    /// One edge: a row is drawn per control, 600 wide, inline (a row under 520 stacks its control), and where its
    /// ink ends is the control's right edge — the row's own end less the
    /// 4px of padding, whatever the control is.
    #[test]
    fn every_control_in_a_column_of_rows_ends_on_one_right_edge() {
        comfortable(|| {
            let scale = FontScale::default();
            let controls: Vec<(&str, Element<'static, ()>)> = vec![
                ("dropdown", a_dropdown("5 minutes", ControlWidth::M)),
                ("field", a_field(ControlWidth::M)),
                ("switch", toggle(true, scale).on_toggle(|_| ()).into()),
                ("segmented", a_choice(&["Off", "Always", "Fullscreen"])),
                ("button", secondary_button("Undo").on_press(()).into()),
                ("slider", value_slider(0.0..=1.0, 0.5, 0.1, |_| (), None, "50%".into(), scale)),
            ];
            let edges: Vec<(&str, f32)> = controls
                .into_iter()
                .map(|(name, control)| {
                    let row = setting_row(1, "Label", None, control, scale);
                    let edge = rightmost_ink_x(&ink(row, 600, 70)).unwrap_or_else(|| panic!("the rig drew no {name}"));
                    (name, edge)
                })
                .collect();
            for (name, edge) in &edges {
                assert!((edge - 596.0).abs() <= 1.0 / SCALE + 0.01, "the {name} ends at {edge}, not at 596: {edges:?}");
            }
        });
    }

    #[test]
    fn a_three_way_choice_fills_width_l_in_equal_segments() {
        comfortable(|| {
            assert_eq!(size_of(a_choice(&["Off", "Always", "Fullscreen"])).width, 360.0);
            assert_eq!(size_of(a_choice(&["Off", "Always", "Fullscreen", "Never"])).width, 360.0);
            assert_eq!(size_of(a_choice(&["On", "Off"])).width, 240.0, "two options are width M");
            // The lit segment is the accent: how wide it is, for each
            // choice, is how wide that segment is. Words of very
            // different lengths must still get the same share.
            let labels: [&'static str; 3] = ["Off", "Always", "Fullscreen"];
            let mut runs = Vec::new();
            for chosen in 0..3 {
                let element = segmented_choice(&labels, Some(&labels[chosen]), |l| l.to_string(), |_| (), FontScale::default());
                let pixels = ink(element, 420, 50);
                let w = pixels.width() as usize;
                // Above the words, below the track's own edge: a row of only fill.
                let y = (7.0 * SCALE) as usize;
                let at = |x: usize| pixels.data()[(y * w + x) * 4..(y * w + x) * 4 + 3].to_vec();
                // Four logical pixels into where this segment should start.
                let start = ((3.0 + chosen as f32 * (116.0 + 3.0) + 4.0) * SCALE) as usize;
                let lit = at(start);
                assert_ne!(lit, vec![0, 0, 0]);
                let (mut lo, mut hi) = (start, start);
                while lo > 0 && at(lo - 1) == lit {
                    lo -= 1;
                }
                while hi + 1 < w && at(hi + 1) == lit {
                    hi += 1;
                }
                runs.push((hi + 1 - lo) as f32 / SCALE);
            }
            // (360 - 6 padding - 6 spacing) / 3 = 116, less the corners.
            for run in &runs {
                assert!((run - runs[0]).abs() <= 2.0, "segments are not equal: {runs:?}");
                assert!(*run > 100.0 && *run < 118.0, "a segment is {run} wide: {runs:?}");
            }
        });
    }

    #[test]
    fn a_button_is_never_narrower_than_96() {
        comfortable(|| {
            let short = size_of(secondary_button("Undo").on_press(()).into());
            assert_eq!(short.width, 96.0);
            let drawn = ink_box(&ink(secondary_button("Undo").on_press(()).into(), 200, 60)).expect("the rig drew nothing");
            assert!((drawn.width - 96.0).abs() <= 1.0, "drawn {} wide", drawn.width);
            // A long word is not cut to the minimum: the button hugs it.
            let long = size_of(primary_button("Turn off for everyone on this computer").on_press(()).into());
            assert!(long.width > 96.0 + 40.0, "{}", long.width);
        });
    }

    /// The design drew 44 x 24; iced's track is twice its height, so 24
    /// tall is 48 wide (the doc on `TOGGLE_COMFORTABLE` says why we do not
    /// write our own).
    #[test]
    fn a_switch_is_24_tall() {
        comfortable(|| {
            let scale = FontScale::default();
            let switch = size_of(toggle(true, scale).on_toggle(|_| ()).into());
            assert_eq!((switch.width, switch.height), (48.0, 24.0));
            let drawn = ink_box(&ink(toggle(false, scale).on_toggle(|_| ()).into(), 100, 40)).expect("the rig drew nothing");
            assert!((drawn.height - 24.0).abs() <= 1.0, "drawn {} tall", drawn.height);
            assert!((drawn.width - 48.0).abs() <= 1.0, "drawn {} wide", drawn.width);
        });
    }

    /// In Comfortable the value is in the row's value position — before
    /// the track — so the track, not the number, ends on the right edge.
    /// The rail's far end is the dim border grey and the number is bright
    /// text, so the colour at the last column says which one is there.
    #[test]
    fn a_sliders_readout_sits_before_its_track_not_after_it() {
        let scale = FontScale::default();
        let right_end = |density: Density| {
            with(density, || {
                let slider = value_slider(0.0..=1.0, 0.0, 0.1, |_| (), None, "50%".into(), scale);
                let at_right: Element<'_, ()> = container(slider).width(Length::Fill).align_x(iced::alignment::Horizontal::Right).into();
                let pixels = ink(at_right, 400, 40);
                let edge = rightmost_ink_x(&pixels).expect("the rig drew nothing");
                // Brightest ink in the last two physical columns.
                let w = pixels.width() as usize;
                let last = ((edge * SCALE) as usize).saturating_sub(2).min(w - 1);
                let brightest = (0..pixels.height() as usize).map(|y| pixels.data()[(y * w + last) * 4]).max().unwrap();
                (edge, brightest)
            })
        };
        let (edge, brightest) = right_end(Density::Comfortable);
        assert!(edge > 395.0);
        assert!(brightest < 120, "the right end is bright text ({brightest}): the readout is after the track");
        let (_, brightest) = right_end(Density::Compact);
        assert!(brightest > 150, "Compact keeps the readout after the track ({brightest})");
        // And an empty readout draws nothing, so the track is the whole.
        let bare = comfortable(|| size_of(value_slider(0.0..=1.0, 0.5, 0.1, |_| (), None, String::new(), scale)).width);
        assert_eq!(bare, 240.0);
    }

    #[test]
    fn in_compact_the_new_controls_take_the_compact_field_height() {
        let compact = size_of(a_dropdown("5 minutes", ControlWidth::M));
        assert!((compact.height - 28.0).abs() < 0.01, "a Compact dropdown is {} tall", compact.height);
        assert!((size_of(a_field(ControlWidth::M)).height - 28.0).abs() < 0.01);
        assert_eq!(compact.width, 240.0, "widths are the same in both densities");
        let scale = FontScale(1.5);
        let scaled = size_of(dropdown(options(), Some("5 minutes".to_string()), |_| (), ControlWidth::M, scale));
        assert!((scaled.height - 42.0).abs() < 0.01);
    }

    /// What the window-rule editor has always drawn: three
    /// buttons, 4 apart, each its words and the default padding.
    #[test]
    fn a_compact_tri_state_is_three_buttons_four_apart() {
        let drawn = size_of(tri_state(Some(true), |_| ()));
        assert!(near(drawn.height, 30.8), "{} tall", drawn.height);
        let words: f32 = ["Any", "Yes", "No"].iter().map(|w| size_of(iced::widget::text(*w).into()).width + 20.0).sum();
        assert!(near(drawn.width, words + 8.0), "{} wide for {words} of buttons", drawn.width);
    }


    /// A Compact track around segments that ask to fill takes all the
    /// room it is given — what it did before density, since a Compact
    /// track sets no width of its own. Pinned at two scales, from the
    /// code as it stood.
    #[test]
    fn a_compact_segmented_track_around_fill_segments_takes_the_width_it_is_given() {
        for (s, height) in [(1.0f32, 26.9), (1.5, 35.35)] {
            let scale = FontScale(s);
            let seg = |l: &'static str| -> Element<'static, ()> {
                button(text(l).size(scale.apply(density::META_TEXT_BASE)))
                    .width(Length::Fill)
                    .padding([2.0, scale.apply(10.0)])
                    .into()
            };
            let drawn = size_of(segmented([seg("A"), seg("B"), seg("C")]));
            assert!(near(drawn.width, 600.0), "{} wide at {s}", drawn.width);
            assert!(near(drawn.height, height), "{} tall at {s}", drawn.height);
        }
    }

    /// The chevron is drawn over the end of the list, and a press on it
    /// must still open the list — the control the owner named must not go
    /// dead at its right end. Pressed at the chevron's own centre, then
    /// the second option in the list that opens.
    #[test]
    fn a_press_on_the_chevron_opens_the_dropdown_and_an_option_can_be_chosen() {
        use iced::mouse::{Button, Event as M};
        comfortable(|| {
            let element: Element<'static, String> = dropdown(
                options(),
                Some("5 minutes".to_string()),
                |chosen: String| chosen,
                ControlWidth::M,
                FontScale::default(),
            );
            let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(400.0, 300.0), element);
            let click = |sim: &mut iced_test::Simulator<'_, String>, at: iced::Point| {
                sim.point_at(at);
                let _ = sim.simulate([
                    iced::Event::Mouse(M::CursorMoved { position: at }),
                    iced::Event::Mouse(M::ButtonPressed(Button::Left)),
                    iced::Event::Mouse(M::ButtonReleased(Button::Left)),
                ]);
            };
            // 240 wide, the chevron 10 wide and 12 from the end.
            click(&mut sim, iced::Point::new(240.0 - 12.0 - 5.0, 18.0));
            // The list opens under the field; its second option.
            click(&mut sim, iced::Point::new(60.0, 36.0 + 36.0 + 18.0));
            let chosen: Vec<String> = sim.into_messages().collect();
            assert_eq!(chosen, vec!["Show the power menu".to_string()]);
        });
    }

    /// A dropdown with nothing chosen says so, and the words are a way in:
    /// a press on them opens the list, and an option can be chosen.
    #[test]
    fn a_press_on_the_placeholder_opens_the_dropdown_and_an_option_can_be_chosen() {
        use iced::mouse::{Button, Event as M};
        comfortable(|| {
            let element: Element<'static, String> = dropdown_saying(
                options(),
                None::<String>,
                "Choose…",
                |chosen: String| chosen,
                ControlWidth::M,
                FontScale::default(),
            );
            let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(400.0, 300.0), element);
            let click = |sim: &mut iced_test::Simulator<'_, String>, at: iced::Point| {
                sim.point_at(at);
                let _ = sim.simulate([
                    iced::Event::Mouse(M::CursorMoved { position: at }),
                    iced::Event::Mouse(M::ButtonPressed(Button::Left)),
                    iced::Event::Mouse(M::ButtonReleased(Button::Left)),
                ]);
            };
            click(&mut sim, iced::Point::new(30.0, 18.0));
            click(&mut sim, iced::Point::new(60.0, 36.0 + 36.0 + 18.0));
            let chosen: Vec<String> = sim.into_messages().collect();
            assert_eq!(chosen, vec!["Show the power menu".to_string()]);
        });
    }

    /// The words are for when nothing is chosen: with a selection the
    /// dropdown draws exactly what one without a placeholder does, and
    /// with none it draws something more, in both densities.
    #[test]
    fn the_placeholder_is_drawn_only_while_nothing_is_chosen() {
        for density in [Density::Compact, Density::Comfortable] {
            with(density, || {
                let scale = FontScale::default();
                let drawn = |e: Element<'static, ()>| ink(e, 300, 60).data().to_vec();
                let plain = |selected: Option<String>| -> Element<'static, ()> { dropdown(options(), selected, |_| (), ControlWidth::M, scale) };
                let saying = |selected: Option<String>| -> Element<'static, ()> {
                    dropdown_saying(options(), selected, "Choose something", |_| (), ControlWidth::M, scale)
                };
                let chosen = Some("5 minutes".to_string());
                assert_eq!(drawn(saying(chosen.clone())), drawn(plain(chosen)), "{density:?}: words drawn over a selection");
                assert_ne!(drawn(saying(None)), drawn(plain(None)), "{density:?}: no words with nothing chosen");
            });
        }
    }

    /// Three equal segments at width L and one control tall — the same
    /// control as any other three-way choice — ending where a dropdown
    /// does. (Three buttons of at least 96 each overflowed L and clipped
    /// the last one in the window-rule editor.)
    #[test]
    fn a_comfortable_tri_state_is_width_l_and_one_control_tall_and_ends_on_the_edge() {
        comfortable(|| {
            let drawn = size_of(tri_state(Some(true), |_| ()));
            assert_eq!((drawn.width, drawn.height), (360.0, 36.0));
            let scale = FontScale::default();
            let edge = |control: Element<'static, ()>| rightmost_ink_x(&ink(setting_row(1, "Label", None, control, scale), 600, 70)).expect("the rig drew nothing");
            let (tri, drop) = (edge(tri_state(None, |_| ())), edge(a_dropdown("5 minutes", ControlWidth::M)));
            assert!((tri - drop).abs() <= 1.0, "the choice ends at {tri}, the dropdown at {drop}");
            // Pressing the last segment sends its own value.
            let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(400.0, 60.0), tri_state(None, |v| v));
            sim.point_at(iced::Point::new(330.0, 18.0));
            use iced::mouse::{Button, Event as M};
            let _ = sim.simulate([
                iced::Event::Mouse(M::CursorMoved { position: iced::Point::new(330.0, 18.0) }),
                iced::Event::Mouse(M::ButtonPressed(Button::Left)),
                iced::Event::Mouse(M::ButtonReleased(Button::Left)),
            ]);
            let sent: Vec<Option<bool>> = sim.into_messages().collect();
            assert_eq!(sent, vec![Some(false)]);
        });
    }

    /// Two short fields as one control: 120 + 12 + 120, ending on the
    /// rows' right edge where a bare row would sit at the left.
    #[test]
    fn a_field_pair_is_252_wide_and_ends_on_the_controls_right_edge() {
        comfortable(|| {
            let scale = FontScale::default();
            let pair = || -> Element<'static, ()> {
                field_pair(
                    text_field("X", "10", ControlWidth::S, scale).on_input(|_| ()),
                    text_field("Y", "20", ControlWidth::S, scale).on_input(|_| ()),
                    scale,
                )
            };
            let size = size_of(pair());
            assert_eq!((size.width, size.height), (252.0, 36.0));
            let edge = |control: Element<'static, ()>| rightmost_ink_x(&ink(setting_row(1, "Label", None, control, scale), 600, 70)).expect("the rig drew nothing");
            assert!((edge(pair()) - edge(a_dropdown("5 minutes", ControlWidth::M))).abs() <= 1.0);
        });
    }

    const LONG_PATH: &str = "/home/voldemort/Pictures/Wallpapers/Horcrux Hunt/night-sky-over-malfoy-manor-final.png";

    /// A path keeps the end that names the file, and nothing it shows is
    /// wider than the room it has; anything else keeps its start.
    #[test]
    fn a_long_paths_face_keeps_its_file_name_and_fits() {
        let room = 240.0 - 12.0 - 30.0;
        let face = elide(LONG_PATH, room, 14.0);
        assert!(face.starts_with('…'), "{face}");
        assert!(face.ends_with("final.png"), "{face}");
        assert!(face.len() < LONG_PATH.len());
        // Fits: measured by drawing the words alone in a field that wide.
        let mut words: Element<'static, ()> = iced::widget::text(face.clone()).size(14.0).wrapping(iced::widget::text::Wrapping::None).into();
        assert!(size_of_width(&mut words) <= room + 0.5, "{face} is wider than {room}");
        // A value that fits is left exactly as it is, and a name keeps its start.
        assert_eq!(elide("5 minutes", room, 14.0), "5 minutes");
        let name = elide("Show everything that is currently running on this machine right now please", room, 14.0);
        assert!(name.starts_with("Show everything") && name.ends_with('…'), "{name}");
    }

    fn size_of_width(element: &mut Element<'static, ()>) -> f32 {
        measure(element, 10_000.0).width
    }

    /// Drawn: a value too long for the control is shown as its face.
    #[test]
    fn a_comfortable_dropdowns_long_value_is_drawn_as_its_elided_face() {
        comfortable(|| {
            let scale = FontScale::default();
            let drawn = |value: &str| {
                let element: Element<'static, ()> = dropdown(vec![value.to_string()], Some(value.to_string()), |_| (), ControlWidth::M, scale);
                ink(element, 300, 60)
            };
            // A long value is drawn as its elided face, exactly: the same
            // pixels as a dropdown whose value *is* that face. Without the
            // eliding the list only clips the words at its padding, with no
            // ellipsis and the file name gone.
            let face = elide(LONG_PATH, 240.0 - 12.0 - 30.0, 14.0);
            assert_ne!(face, LONG_PATH);
            assert!(drawn(LONG_PATH).data() == drawn(&face).data(), "the long value is not drawn as its elided face");
            // And that is not nothing: it differs from an empty value.
            assert!(drawn(LONG_PATH).data() != drawn("").data());
        });
    }

    /// What is chosen is the value and not its face: pressing an option
    /// whose words were cut sends the whole of it.
    #[test]
    fn choosing_an_elided_option_sends_the_whole_value() {
        use iced::mouse::{Button, Event as M};
        comfortable(|| {
            let paths = vec!["/short.png".to_string(), LONG_PATH.to_string()];
            let element: Element<'static, String> =
                dropdown(paths, Some("/short.png".to_string()), |chosen: String| chosen, ControlWidth::M, FontScale::default());
            let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(400.0, 300.0), element);
            let click = |sim: &mut iced_test::Simulator<'_, String>, at: iced::Point| {
                sim.point_at(at);
                let _ = sim.simulate([
                    iced::Event::Mouse(M::CursorMoved { position: at }),
                    iced::Event::Mouse(M::ButtonPressed(Button::Left)),
                    iced::Event::Mouse(M::ButtonReleased(Button::Left)),
                ]);
            };
            click(&mut sim, iced::Point::new(60.0, 18.0));
            click(&mut sim, iced::Point::new(60.0, 36.0 + 36.0 + 18.0));
            let chosen: Vec<String> = sim.into_messages().collect();
            assert_eq!(chosen, vec![LONG_PATH.to_string()]);
        });
    }

    /// Compact's search field has always led with a ring (Files' path
    /// search); Comfortable leads with the magnifier, whose handle reaches
    /// below and right of where a ring of that size ends.
    #[test]
    fn a_comfortable_search_field_leads_with_a_magnifier_and_a_compact_one_with_a_ring() {
        let handle_ink = |density| {
            with(density, || {
                let field: Element<'static, ()> = search_field("", "", |_| (), None, None, FontScale::default()).width(Length::Fixed(200.0)).into();
                let p = ink(field, 220, 60);
                let w = p.width() as usize;
                let mut lit = 0;
                // The lower-right of where the glyph is: x 18..24, y 22..28.
                for y in (22.0 * SCALE) as usize..(28.0 * SCALE) as usize {
                    for x in (18.0 * SCALE) as usize..(24.0 * SCALE) as usize {
                        let px = &p.data()[(y * w + x) * 4..][..4];
                        if px[0] as u32 + px[1] as u32 + px[2] as u32 > 330 {
                            lit += 1;
                        }
                    }
                }
                lit
            })
        };
        assert!(handle_ink(Density::Comfortable) > 0, "no magnifier handle");
        assert_eq!(handle_ink(Density::Compact), 0, "Compact's ring has a handle");
    }

    /// The sidebar toggle in Comfortable is an outline: the inside of its
    /// left pane is the page's colour, where Compact's filled half-panel
    /// is the text colour all through.
    #[test]
    fn a_comfortable_sidebar_toggle_is_an_outline_in_a_36_square() {
        let scale = FontScale::default();
        comfortable(|| {
            let mut toggle: Element<'static, ()> = super::super::sidebar_toggle(false, (), scale);
            let size = measure(&mut toggle, 100.0);
            assert_eq!((size.width, size.height), (36.0, 36.0));
            let pixels = ink(super::super::sidebar_toggle(false, (), scale), 60, 60);
            let w = pixels.width() as usize;
            let at = |x: f32, y: f32| pixels.data()[(((y * SCALE) as usize) * w + (x * SCALE) as usize) * 4..][..3].to_vec();
            assert_eq!(at(12.5, 18.0), vec![0, 0, 0], "the panel is filled");
            assert!(ink_box(&pixels).is_some(), "the rig drew nothing");
        });
    }

    /// iced rebuilds the view on every message: the second build of the same
    /// dropdown must shape nothing, however many options it has — a font
    /// list is several hundred.
    #[test]
    fn building_the_same_dropdown_twice_shapes_nothing_the_second_time() {
        comfortable(|| {
            let many: Vec<String> =
                (0..300).map(|i| format!("/home/voldemort/Pictures/Wallpapers/Horcrux Hunt/night-sky-{i}-over-malfoy-manor.png")).collect();
            let build = || dropdown(many.clone(), Some(many[7].clone()), |_: String| (), ControlWidth::M, FontScale::default());
            SHAPINGS.with(|n| n.set(0));
            let _first: Element<'static, ()> = build();
            let first = SHAPINGS.with(|n| n.get());
            assert!(first >= 300, "the first build shaped {first} times for 300 options");
            let _second: Element<'static, ()> = build();
            assert_eq!(SHAPINGS.with(|n| n.get()), first, "the second build shaped again");
        });
    }

    /// A changing list or scale cannot grow the memory without end.
    #[test]
    fn the_face_cache_stays_within_its_bound() {
        for i in 0..(FACE_CACHE_MAX + 500) {
            let _ = elide(&format!("distinct value number {i}"), 200.0, 14.0);
        }
        let held = FACES.with(|faces| faces.borrow().len());
        assert!(held <= FACE_CACHE_MAX, "{held} faces held");
        assert!(held > 0);
    }

    /// A switch that is off has to read as one: in Comfortable the thumb is
    /// the dim text colour, as in the pictures. Compact keeps the dark
    /// thumb it has always drawn.
    #[test]
    fn a_comfortable_switch_that_is_off_has_a_light_thumb_and_a_compact_one_keeps_its_dark_one() {
        let t = theme::app_theme();
        let off = |d| with(d, || toggle_style(&t, toggler::Status::Active { is_toggled: false }));
        let on = |d| with(d, || toggle_style(&t, toggler::Status::Active { is_toggled: true }));
        assert_eq!(off(Density::Comfortable).foreground, Background::Color(theme::text_dim()));
        assert_eq!(off(Density::Compact).foreground, Background::Color(surface::sidebar()));
        // An on switch's thumb is the same in both: dark on the accent.
        assert_eq!(on(Density::Comfortable).foreground, on(Density::Compact).foreground);
        // And the track it sits on is the visible border grey.
        assert_eq!(off(Density::Comfortable).background, Background::Color(surface::card_border()));
    }
}
