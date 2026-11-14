//! A sidebar of places: an app's map down its left side.
//!
//! Settings drew its pages this way first, in its own code; the process
//! manager's tabs outgrew a header row (eleven of them, squeezing its
//! search field to a sliver at half a screen's width) and became its
//! second user — which is the moment the suite's rule says the widget
//! belongs here, rather than in a second copy.
//!
//! Groups of rows, each group under a spaced-caps label; a row is an
//! optional mark, its name, and an optional badge at the far end. The
//! chosen row takes the selection fill (`selectable_row_style`). The
//! label is centred in a fill-height container because a button's
//! content sits at its top, and at a fixed row height that put every
//! label above the middle of its own highlight (Settings learned it).

use super::{scaled_text, section_label, selectable_row_style};
use crate::density;
use crate::theme::{self, spacing, surface, FontScale};
use iced::widget::{button, column, container, row, scrollable, Space};
use iced::{Background, Border, Element, Length};

/// One place in the sidebar.
pub struct NavItem<'a, Message> {
    pub label: String,
    /// A mark before the name — a drawn glyph — or none.
    pub mark: Option<Element<'a, Message>>,
    /// Something at the row's far end: a count, a status dot.
    pub badge: Option<Element<'a, Message>>,
    pub selected: bool,
    pub on_press: Message,
}

/// A run of places under one label; `None` for a group with no heading.
pub struct NavGroup<'a, Message> {
    pub label: Option<&'a str>,
    pub items: Vec<NavItem<'a, Message>>,
}

/// One row of a [`nav_sidebar`].
pub fn nav_row<'a, Message: Clone + 'a>(item: NavItem<'a, Message>, scale: FontScale) -> Element<'a, Message> {
    let selected = item.selected;
    let mut line = row![].spacing(spacing::SM + 2.0).align_y(iced::Alignment::Center);
    if let Some(mark) = item.mark {
        line = line.push(mark);
    }
    line = line.push(scaled_text(item.label, density::ROW_TEXT_BASE * 0.9, scale).color(theme::text())).push(Space::new().width(Length::Fill));
    if let Some(badge) = item.badge {
        line = line.push(badge);
    }
    button(container(line).center_y(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fixed(density::row_height(scale) + spacing::XS))
        .padding([0.0, spacing::SM + 2.0])
        .style(move |t: &iced::Theme, status| selectable_row_style(t, status, selected))
        .on_press(item.on_press)
        .into()
}

/// The sidebar: `groups` down a column `width` wide on the sidebar
/// surface, scrolling when it is taller than the window.
pub fn nav_sidebar<'a, Message: Clone + 'a>(groups: Vec<NavGroup<'a, Message>>, width: f32, scale: FontScale) -> Element<'a, Message> {
    let mut nav = column![].spacing(spacing::MD);
    for group in groups {
        let mut col = column![].spacing(1.0);
        if let Some(label) = group.label {
            col = col.push(container(section_label(label, scale)).padding([spacing::XS, spacing::SM + 2.0]));
        }
        for item in group.items {
            col = col.push(nav_row(item, scale));
        }
        nav = nav.push(col);
    }
    container(scrollable(container(nav).padding([spacing::MD, spacing::SM])).height(Length::Fill))
        .width(Length::Fixed(width))
        .height(Length::Fill)
        .style(|_t: &iced::Theme| container::Style { background: Some(Background::Color(surface::sidebar())), ..container::Style::default() })
        .into()
}

/// How wide a [`nav_rail`] is: one mark, with room around it for the
/// selection fill to read as a square rather than a line.
pub const NAV_RAIL_WIDTH: f32 = 56.0;

/// The sidebar collapsed: the same `groups`, as their marks alone down a
/// narrow strip, a gap where each group's label was.
///
/// A row's name moves to a tooltip, and its badge becomes a dot at the
/// mark's corner — a count is unreadable at this size, and "there is
/// something here" is all a collapsed sidebar has room to say. An item
/// with no mark shows the first letter of its name, so nothing in the
/// sidebar disappears when it collapses.
///
/// The same groups as [`nav_sidebar`], so an app collapses its sidebar by
/// choosing which of the two to call, and the two can never list
/// different places.
pub fn nav_rail<'a, Message: Clone + 'a>(groups: Vec<NavGroup<'a, Message>>, scale: FontScale) -> Element<'a, Message> {
    let side = density::row_height(scale) + spacing::XS;
    let mut nav = column![].spacing(spacing::MD).align_x(iced::Alignment::Center);
    for group in groups {
        let mut col = column![].spacing(1.0).align_x(iced::Alignment::Center);
        for item in group.items {
            col = col.push(rail_item(item, side, scale));
        }
        nav = nav.push(col);
    }
    container(scrollable(container(nav).center_x(Length::Fill).padding([spacing::MD, 0.0])).height(Length::Fill))
        .width(Length::Fixed(NAV_RAIL_WIDTH))
        .height(Length::Fill)
        .style(|_t: &iced::Theme| container::Style { background: Some(Background::Color(surface::sidebar())), ..container::Style::default() })
        .into()
}

/// One square of a [`nav_rail`]: the mark, its name on hover, a dot for a
/// badge.
fn rail_item<'a, Message: Clone + 'a>(item: NavItem<'a, Message>, side: f32, scale: FontScale) -> Element<'a, Message> {
    let selected = item.selected;
    let mark = item.mark.unwrap_or_else(|| {
        let initial: String = item.label.chars().take(1).collect();
        scaled_text(initial, density::ROW_TEXT_BASE * 0.9, scale).color(theme::text()).into()
    });
    let square = button(container(mark).center_x(Length::Fill).center_y(Length::Fill))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .padding(0)
        .style(move |t: &iced::Theme, status| selectable_row_style(t, status, selected))
        .on_press(item.on_press);
    let square: Element<'a, Message> = if item.badge.is_some() {
        let dot_side = scale.apply(6.0);
        // The text colour on the selected square, the accent elsewhere: an
        // accent dot on the accent selection fill would vanish into it.
        let dot_color = if selected { theme::text() } else { crate::color::to_iced(theme::active().accent) };
        let dot = container(Space::new().width(Length::Fixed(dot_side)).height(Length::Fixed(dot_side))).style(
            move |_t: &iced::Theme| container::Style {
                background: Some(Background::Color(dot_color)),
                border: Border { radius: (dot_side / 2.0).into(), ..Border::default() },
                ..container::Style::default()
            },
        );
        iced::widget::stack![
            square,
            container(dot).width(Length::Fixed(side)).height(Length::Fixed(side)).align_right(Length::Fixed(side)).align_top(Length::Fixed(side)).padding(spacing::XS + 2.0),
        ]
        .into()
    } else {
        square.into()
    };
    let name = container(scaled_text(item.label, density::ROW_TEXT_BASE * 0.85, scale).color(theme::text()))
        .padding([spacing::XS, spacing::SM])
        .style(|_t: &iced::Theme| container::Style {
            background: Some(Background::Color(surface::card())),
            border: Border { radius: density::inner_radius().into(), width: 1.0, color: surface::card_border() },
            ..container::Style::default()
        });
    iced::widget::tooltip(square, name, iced::widget::tooltip::Position::Right).gap(spacing::SM).into()
}

/// The sidebar's show/hide control, at the far left of a header where
/// the sidebar begins: the sidebar mark in a square, filled while the
/// sidebar shows — the "filled means on" idiom, so it states what is
/// true now rather than needing a second icon. Files and Media each drew
/// their own copy of exactly this; the process manager is the third
/// user, and the first to take it from here.
pub fn sidebar_toggle<'a, Message: Clone + 'a>(shown: bool, on_press: Message, scale: FontScale) -> Element<'a, Message> {
    let side = density::glyph_button(scale);
    button(container(crate::glyph::sidebar(side, theme::text())).center_x(Length::Fill).center_y(Length::Fill))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .padding(0)
        .on_press(on_press)
        .style(move |_t: &iced::Theme, status| {
            let hovered = matches!(status, button::Status::Hovered);
            button::Style {
                background: (shown || hovered).then(|| Background::Color(surface::row())),
                text_color: theme::text(),
                border: Border { radius: density::inner_radius().into(), ..Border::default() },
                ..button::Style::default()
            }
        })
        .into()
}
