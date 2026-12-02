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
use crate::density::{self, Density};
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
///
/// In Comfortable 40 tall with its name at 15, a mark 12 before it and 12
/// of padding either side, rounded at the control radius.
pub fn nav_row<'a, Message: Clone + 'a>(item: NavItem<'a, Message>, scale: FontScale) -> Element<'a, Message> {
    let selected = item.selected;
    if density::active() == Density::Comfortable {
        let mut line = row![].spacing(scale.apply(12.0)).align_y(iced::Alignment::Center);
        if let Some(mark) = item.mark {
            line = line.push(mark);
        }
        line = line.push(scaled_text(item.label, density::ROW_TEXT_BASE, scale).color(theme::text())).push(Space::new().width(Length::Fill));
        if let Some(badge) = item.badge {
            line = line.push(badge);
        }
        return button(container(line).center_y(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fixed(density::sidebar_row_height(scale)))
            .padding([0.0, scale.apply(12.0)])
            .style(move |t: &iced::Theme, status| selectable_row_style(t, status, selected))
            .on_press(item.on_press)
            .into();
    }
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
///
/// In Comfortable the column is padded 16 and 12, its rows touch, and its
/// groups are 12 apart — a group of one, Home, then a gap, then the rest.
pub fn nav_sidebar<'a, Message: Clone + 'a>(groups: Vec<NavGroup<'a, Message>>, width: f32, scale: FontScale) -> Element<'a, Message> {
    sidebar(None, groups, width, scale)
}

/// [`nav_sidebar`] with something across its top — Settings' toggle and
/// search field on one line — and 16 between it and the first group.
pub fn nav_sidebar_with<'a, Message: Clone + 'a>(
    top: Element<'a, Message>,
    groups: Vec<NavGroup<'a, Message>>,
    width: f32,
    scale: FontScale,
) -> Element<'a, Message> {
    sidebar(Some(top), groups, width, scale)
}

fn sidebar<'a, Message: Clone + 'a>(
    top: Option<Element<'a, Message>>,
    groups: Vec<NavGroup<'a, Message>>,
    width: f32,
    scale: FontScale,
) -> Element<'a, Message> {
    let comfortable = density::active() == Density::Comfortable;
    let mut nav = column![].spacing(if comfortable { scale.apply(12.0) } else { spacing::MD });
    for group in groups {
        let mut col = column![].spacing(if comfortable { 0.0 } else { 1.0 });
        if let Some(label) = group.label {
            col = col.push(container(section_label(label, scale)).padding([spacing::XS, if comfortable { scale.apply(12.0) } else { spacing::SM + 2.0 }]));
        }
        for item in group.items {
            col = col.push(nav_row(item, scale));
        }
        nav = nav.push(col);
    }
    let padding = if comfortable { iced::Padding::from([scale.apply(16.0), scale.apply(12.0)]) } else { iced::Padding::from([spacing::MD, spacing::SM]) };
    let body: Element<'a, Message> = match top {
        Some(top) => column![top, nav].spacing(if comfortable { scale.apply(16.0) } else { spacing::MD }).into(),
        None => nav.into(),
    };
    container(scrollable(container(body).padding(padding)).height(Length::Fill))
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
///
/// In Comfortable the squares are 40, 4 apart, and a short hairline
/// separates the groups; the badge dot is the warning colour on the mark's
/// top-right.
pub fn nav_rail<'a, Message: Clone + 'a>(groups: Vec<NavGroup<'a, Message>>, scale: FontScale) -> Element<'a, Message> {
    rail(None, groups, scale)
}

/// [`nav_rail`] with something across its top — the toggle and a magnifier
/// — and a hairline between it and the first group.
pub fn nav_rail_with<'a, Message: Clone + 'a>(
    top: Element<'a, Message>,
    groups: Vec<NavGroup<'a, Message>>,
    scale: FontScale,
) -> Element<'a, Message> {
    rail(Some(top), groups, scale)
}

/// The short line between a Comfortable rail's blocks.
fn rail_rule<'a, Message: 'a>(scale: FontScale) -> Element<'a, Message> {
    container(
        container(Space::new())
            .width(Length::Fixed(scale.apply(24.0)))
            .height(Length::Fixed(1.0))
            .style(|_t: &iced::Theme| container::Style {
                background: Some(Background::Color(surface::card_border())),
                ..container::Style::default()
            }),
    )
    .padding([scale.apply(6.0), 0.0])
    .into()
}

fn rail<'a, Message: Clone + 'a>(
    top: Option<Element<'a, Message>>,
    groups: Vec<NavGroup<'a, Message>>,
    scale: FontScale,
) -> Element<'a, Message> {
    if density::active() == Density::Comfortable {
        let side = density::sidebar_row_height(scale);
        let mut nav = column![].spacing(scale.apply(4.0)).align_x(iced::Alignment::Center);
        if let Some(top) = top {
            nav = nav.push(top).push(rail_rule(scale));
        }
        for (at, group) in groups.into_iter().enumerate() {
            if at > 0 {
                nav = nav.push(rail_rule(scale));
            }
            for item in group.items {
                nav = nav.push(rail_item(item, side, scale));
            }
        }
        return container(scrollable(container(nav).center_x(Length::Fill).padding([scale.apply(16.0), 0.0])).height(Length::Fill))
            .width(Length::Fixed(NAV_RAIL_WIDTH))
            .height(Length::Fill)
            .style(|_t: &iced::Theme| container::Style { background: Some(Background::Color(surface::sidebar())), ..container::Style::default() })
            .into();
    }
    let side = density::row_height(scale) + spacing::XS;
    let mut nav = column![].spacing(spacing::MD).align_x(iced::Alignment::Center);
    if let Some(top) = top {
        nav = nav.push(top);
    }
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
    let comfortable = density::active() == Density::Comfortable;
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
        // Compact: the text colour on the selected square, the accent
        // elsewhere — an accent dot on the accent fill would vanish into
        // it. Comfortable: the warning colour on both, which is what a
        // change waiting is, and which the selection fill is not.
        let dot_color = if comfortable {
            theme::warning()
        } else if selected {
            theme::text()
        } else {
            crate::color::to_iced(theme::active().accent)
        };
        let dot = container(Space::new().width(Length::Fixed(dot_side)).height(Length::Fixed(dot_side))).style(
            move |_t: &iced::Theme| container::Style {
                background: Some(Background::Color(dot_color)),
                border: Border { radius: (dot_side / 2.0).into(), ..Border::default() },
                ..container::Style::default()
            },
        );
        // The mark's top-right corner: 20 centred in a 40, so 8 in.
        let inset = if comfortable { scale.apply(8.0) } else { spacing::XS + 2.0 };
        iced::widget::stack![
            square,
            container(dot).width(Length::Fixed(side)).height(Length::Fixed(side)).align_right(Length::Fixed(side)).align_top(Length::Fixed(side)).padding(inset),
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
    // Comfortable: the pictures' outlined panel, 18 in the 36 square, in
    // the dim colour. Compact keeps the filled half-panel Files, Media and
    // the process manager draw.
    let glyph: Element<'a, Message> = if density::active() == Density::Comfortable {
        crate::glyph::mark(crate::glyph::Mark::Panel, scale.apply(18.0), theme::text_dim())
    } else {
        crate::glyph::sidebar(side, theme::text())
    };
    button(container(glyph).center_x(Length::Fill).center_y(Length::Fill))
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

#[cfg(test)]
mod tests {
    use super::super::testing::{ink, ink_box, measure, SCALE};
    use super::*;
    use crate::density::{self, Density};

    fn item(label: &str, selected: bool) -> NavItem<'static, ()> {
        NavItem { label: label.to_string(), mark: None, badge: None, selected, on_press: () }
    }

    /// The box, in logical pixels, of every pixel exactly the colour found
    /// at `probe` — a flat selection fill, found by where it is.
    fn fill_at(pixels: &tiny_skia::Pixmap, probe: (f32, f32)) -> iced::Rectangle {
        let w = pixels.width() as usize;
        let at = |x: usize, y: usize| pixels.data()[(y * w + x) * 4..(y * w + x) * 4 + 4].to_vec();
        let colour = at((probe.0 * SCALE) as usize, (probe.1 * SCALE) as usize);
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for y in 0..pixels.height() as usize {
            for x in 0..w {
                if at(x, y) == colour {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
        }
        iced::Rectangle {
            x: x0 as f32 / SCALE,
            y: y0 as f32 / SCALE,
            width: (x1 + 1 - x0) as f32 / SCALE,
            height: (y1 + 1 - y0) as f32 / SCALE,
        }
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() <= 1.0
    }

    /// What Settings and the process manager draw: pinned from the code
    /// as it stood, through the rig, before Comfortable reached it. A row
    /// is a row plus 4, its label starts 10 in, a sidebar is padded 16 and 8
    /// with its rows 1 apart and its groups 16 apart, a rail's squares are
    /// as tall as a row.
    #[test]
    fn compact_navigation_draws_what_it_drew_before_density() {
        for (s, row_h) in [(1.0f32, 32.0f32), (1.5, 46.0)] {
            let scale = FontScale(s);
            let mut one: Element<'_, ()> = nav_row(item("Label", false), scale);
            let size = measure(&mut one, 240.0);
            assert!((size.height - row_h).abs() < 0.01, "a row is {} tall at {s}", size.height);
            assert_eq!(size.width, 240.0);
            let at = ink_box(&ink(nav_row(item("Label", false), scale), 240, 60)).expect("the rig drew nothing").x;
            // The 10px of padding and the letter's own bearing, 11.875
            // as measured at the first scale; the padding does not scale.
            assert!((at - 11.9).abs() <= 1.0, "the label starts at {at}");
        }
        let groups = |pick: usize| -> Vec<NavGroup<'static, ()>> {
            vec![
                NavGroup { label: None, items: vec![item("One", pick == 0), item("Two", pick == 1)] },
                NavGroup { label: None, items: vec![item("Three", pick == 2)] },
            ]
        };
        let scale = FontScale::default();
        for (pick, top) in [(0usize, 16.0f32), (1, 16.0 + 32.0 + 1.0), (2, 16.0 + 32.0 + 1.0 + 32.0 + 16.0)] {
            let fill = fill_at(&ink(nav_sidebar(groups(pick), 240.0, scale), 240, 300), (120.0, top + 4.0));
            assert!(near(fill.x, 8.0) && near(fill.width, 224.0), "row {pick} spans {}..{}", fill.x, fill.x + fill.width);
            assert!(near(fill.y, top) && near(fill.height, 32.0), "row {pick} is at {} for {}", fill.y, fill.height);
        }
        // The rail: 56 wide, squares as tall as a row, groups 16 apart.
        for (pick, top) in [(0usize, 16.0f32), (2, 16.0 + 32.0 + 1.0 + 32.0 + 16.0)] {
            let pixels = ink(nav_rail(groups(pick), scale), 56, 300);
            let fill = fill_at(&pixels, (28.0, top + 4.0));
            assert!(near(fill.x, 12.0) && near(fill.width, 32.0), "square {pick} spans {}..{}", fill.x, fill.x + fill.width);
            assert!(near(fill.y, top) && near(fill.height, 32.0), "square {pick} is at {} for {}", fill.y, fill.height);
        }
        let mut toggle = sidebar_toggle(true, (), scale);
        let size = measure(&mut toggle, 100.0);
        assert!((size.width - 26.0).abs() < 0.01 && (size.height - 26.0).abs() < 0.01, "the toggle is {size:?}");
        assert_eq!(density::active(), Density::Compact);
    }

    // --- Comfortable ----------------------------------------------------

    fn comfortable<R>(f: impl FnOnce() -> R) -> R {
        density::testing::with(Density::Comfortable, f)
    }

    fn badge() -> Element<'static, ()> {
        super::super::status_dot(super::super::Tint::Warning, FontScale::default())
    }

    #[test]
    fn comfortable_sidebar_rows_are_40_tall_with_15_point_names() {
        comfortable(|| {
            for s in [1.0f32, 1.25, 1.6] {
                let mut row: Element<'_, ()> = nav_row(item("Label", false), FontScale(s));
                let size = measure(&mut row, 232.0 - 24.0);
                assert!((size.height - 40.0 * s).abs() < 0.01, "a row is {} tall at {s}", size.height);
            }
            // 15 against Compact's 13.5: taller ink for the same word.
            let tall = |d| density::testing::with(d, || ink_box(&ink(nav_row(item("Hello", false), FontScale::default()), 232, 60)).unwrap().height);
            assert!(tall(Density::Comfortable) > tall(Density::Compact));
            // The name starts after the 12 of padding, and a mark's 12 gap.
            let at = ink_box(&ink(nav_row(item("Label", false), FontScale::default()), 232, 60)).unwrap().x;
            assert!((at - 14.0).abs() <= 1.5, "the name starts at {at}: 12 of padding and the letter's bearing");
        });
    }

    #[test]
    fn the_sidebar_top_line_holds_the_toggle_and_field_at_one_height() {
        comfortable(|| {
            let scale = FontScale::default();
            let top = || -> Element<'static, ()> {
                iced::widget::row![
                    sidebar_toggle(true, (), scale),
                    super::super::search_field("Search", "", |_| (), None, None, scale).width(Length::Fill),
                ]
                .spacing(8.0)
                .into()
            };
            let mut line = top();
            assert_eq!(measure(&mut line, 208.0).height, 36.0, "toggle and field are one height");
            let pixels = ink(nav_sidebar_with(top(), vec![NavGroup { label: None, items: vec![item("Home", true)] }], 232.0, scale), 232, 200);
            // The field is the card fill: probe inside it, right of the toggle.
            let field = fill_at(&pixels, (150.0, 34.0));
            // The fill is inside the field's 1px border: 34 of its 36.
            assert!(near(field.y, 17.0) && near(field.height, 34.0), "the field is {} from {}", field.height, field.y);
            assert!((field.x + field.width + 1.0 - (232.0 - 12.0)).abs() <= 1.5, "the field ends at {}, not at the sidebar's inner edge", field.x + field.width + 1.0);
            // And the first row is 16 below it.
            let home = fill_at(&pixels, (116.0, 16.0 + 36.0 + 16.0 + 4.0));
            assert!(near(home.y, 16.0 + 36.0 + 16.0), "Home starts at {}", home.y);
        });
    }

    /// The warning colour as the rig stores it: BGRA.
    fn has_warning_dot(pixels: &tiny_skia::Pixmap) -> Option<(f32, f32)> {
        let w = theme::active().warning;
        let want = [w.b, w.g, w.r];
        let width = pixels.width() as usize;
        pixels.data().chunks_exact(4).position(|p| p[..3] == want).map(|at| ((at % width) as f32 / SCALE, (at / width) as f32 / SCALE))
    }

    #[test]
    fn a_rail_badge_is_a_warning_dot_in_comfortable() {
        let marked = || -> Vec<NavGroup<'static, ()>> {
            vec![NavGroup {
                label: None,
                items: vec![NavItem { badge: Some(badge()), selected: true, ..item("Power", true) }],
            }]
        };
        comfortable(|| {
            let pixels = ink(nav_rail(marked(), FontScale::default()), 56, 120);
            let (x, y) = has_warning_dot(&pixels).expect("no warning dot on the rail");
            // The top-right of the 40 square at x 8..48, y 16..56.
            assert!(x > 28.0 && y < 36.0, "the dot is at ({x}, {y}), not the top-right");
        });
    }

    /// A group with changes waiting shows the dot wherever it is drawn.
    #[test]
    fn a_group_with_a_dot_shows_it_in_the_sidebar_and_in_the_rail() {
        comfortable(|| {
            let groups = || -> Vec<NavGroup<'static, ()>> {
                vec![NavGroup { label: None, items: vec![item("Home", false), NavItem { badge: Some(badge()), ..item("Power", false) }] }]
            };
            assert!(has_warning_dot(&ink(nav_sidebar(groups(), 232.0, FontScale::default()), 232, 200)).is_some());
            assert!(has_warning_dot(&ink(nav_rail(groups(), FontScale::default()), 56, 200)).is_some());
        });
    }

    #[test]
    fn a_group_without_a_label_draws_no_heading() {
        comfortable(|| {
            // Down a column clear of any text, the first pixel that is not
            // the sidebar's own fill is the first row's top.
            let top_of_first_row = |label: Option<&'static str>| {
                let groups = vec![NavGroup { label, items: vec![item("Row", true)] }];
                let pixels = ink(nav_sidebar(groups, 232.0, FontScale::default()), 232, 200);
                let w = pixels.width() as usize;
                let x = (200.0 * SCALE) as usize;
                let at = |y: usize| pixels.data()[(y * w + x) * 4..(y * w + x) * 4 + 3].to_vec();
                let fill = at(1);
                (0..pixels.height() as usize).find(|&y| at(y) != fill).expect("no row") as f32 / SCALE
            };
            assert!(near(top_of_first_row(None), 16.0), "the first row is not at the padding");
            assert!(top_of_first_row(Some("Heading")) > 16.0 + 10.0, "a labelled group has a heading above its rows");
        });
    }

    /// The rail is the sidebar collapsed: the same places, in the same
    /// order. Each is found by pressing it, the sidebar by its name and the
    /// rail by walking down its squares.
    #[test]
    fn the_rail_and_the_sidebar_show_the_same_items_in_the_same_order() {
        comfortable(|| {
            let scale = FontScale::default();
            let groups = || -> Vec<NavGroup<'static, u8>> {
                let it = |n: u8, l: &str| NavItem { label: l.to_string(), mark: None, badge: None, selected: false, on_press: n };
                vec![
                    NavGroup { label: None, items: vec![it(0, "Home")] },
                    NavGroup { label: None, items: vec![it(1, "Network"), it(2, "Devices"), it(3, "Power")] },
                ]
            };
            let press = |element: Element<'static, u8>, at: iced::Point| -> Vec<u8> {
                let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(240.0, 400.0), element);
                use iced::mouse::{Button, Event as M};
                sim.point_at(at);
                let _ = sim.simulate([
                    iced::Event::Mouse(M::CursorMoved { position: at }),
                    iced::Event::Mouse(M::ButtonPressed(Button::Left)),
                    iced::Event::Mouse(M::ButtonReleased(Button::Left)),
                ]);
                sim.into_messages().collect()
            };
            // Down the sidebar, a row at a time.
            let mut sidebar: Vec<u8> = Vec::new();
            let mut y = 20.0;
            while y < 300.0 {
                for m in press(nav_sidebar(groups(), 232.0, scale), iced::Point::new(100.0, y)) {
                    if sidebar.last() != Some(&m) {
                        sidebar.push(m);
                    }
                }
                y += 6.0;
            }
            let mut rail: Vec<u8> = Vec::new();
            let mut y = 20.0;
            while y < 300.0 {
                for m in press(nav_rail(groups(), scale), iced::Point::new(28.0, y)) {
                    if rail.last() != Some(&m) {
                        rail.push(m);
                    }
                }
                y += 6.0;
            }
            assert_eq!(sidebar, vec![0, 1, 2, 3]);
            assert_eq!(rail, sidebar);
        });
    }
}
