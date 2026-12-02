//! The line above a page's title saying where it is: `Power >`.
//!
//! Plain text in the dim colour with a drawn chevron after each place; a
//! place that can be gone to is a link, and one that cannot is just text.
//!
//! **This is not the path bar.** Files' and Media's path bars are a
//! different widget about a *path*: mono type, the current folder in a
//! chip, every crumb a drop target, the whole thing shortened to fit and
//! turning into a text field on a click. Folding them onto this would
//! lose all four, or grow options nobody else wants; Media's copy of
//! Files' is a debt owed to a shared *path* bar in `files-core`, not to
//! this. This is the short list of named places an app's pages live in.

use super::scaled_text;
use crate::density;
use crate::glyph::{chevron, Chevron};
use crate::theme::{self, FontScale};
use iced::widget::{button, container, row, Space};
use iced::{Element, Length};

/// One place in a [`breadcrumb`]: its name, and where pressing it goes.
///
/// `on_press: None` is a place drawn as plain text — the search results'
/// non-interactive crumbs, or a place that is only named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crumb<Message> {
    pub label: String,
    pub on_press: Option<Message>,
}

/// The height of the crumb line, at 100%. The line is this tall whether
/// it holds crumbs or not, so a title sits at the same place on every page.
pub(crate) const CRUMB_LINE_BASE: f32 = 18.0;

/// The places above a page, each followed by a chevron — the page itself
/// is the title below, so it is never in this list. 14, dim; a crumb that
/// can be pressed turns the text colour under the pointer.
pub fn breadcrumb<'a, Message: Clone + 'a>(crumbs: Vec<Crumb<Message>>, scale: FontScale) -> Element<'a, Message> {
    crumb_row(crumbs, scale, true)
}

/// [`breadcrumb`] with no chevron after the last place: `Power > Sleep and
/// hibernate`, ending at its last word. For a trail that *is* the whole
/// text — a search result's hint saying where it lives — where a trailing
/// chevron would point at nothing. Above a page's title the chevron is
/// right, because the title is what it points at; use `breadcrumb` there.
pub fn breadcrumb_trail<'a, Message: Clone + 'a>(crumbs: Vec<Crumb<Message>>, scale: FontScale) -> Element<'a, Message> {
    crumb_row(crumbs, scale, false)
}

fn crumb_row<'a, Message: Clone + 'a>(crumbs: Vec<Crumb<Message>>, scale: FontScale, trailing: bool) -> Element<'a, Message> {
    let last = crumbs.len().saturating_sub(1);
    let size = density::VALUE_TEXT_BASE;
    let mut line = row![].spacing(scale.apply(6.0)).align_y(iced::Alignment::Center);
    for (at, crumb) in crumbs.into_iter().enumerate() {
        // A line as tall as the crumb line, so the text does not spill
        // out of the 18 it is given by a fraction of a pixel.
        let label = scaled_text(crumb.label, size, scale)
            .line_height(iced::widget::text::LineHeight::Absolute(scale.apply(CRUMB_LINE_BASE).into()));
        let place: Element<'a, Message> = match crumb.on_press {
            Some(press) => button(label)
                .padding(0)
                .on_press(press)
                .style(|_t: &iced::Theme, status| button::Style {
                    background: None,
                    text_color: if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                        theme::text()
                    } else {
                        theme::text_dim()
                    },
                    ..button::Style::default()
                })
                .into(),
            None => label.color(theme::text_dim()).into(),
        };
        line = line.push(place);
        if trailing || at < last {
            line = line.push(chevron(Chevron::Right, scale.apply(10.0), theme::text_dim()));
        }
    }
    line.into()
}

/// An empty crumb line: the same height as one with crumbs in it.
pub(crate) fn crumb_line<'a, Message: Clone + 'a>(
    crumbs: Vec<Crumb<Message>>,
    scale: FontScale,
) -> Element<'a, Message> {
    let inner: Element<'a, Message> =
        if crumbs.is_empty() { Space::new().into() } else { breadcrumb(crumbs, scale) };
    container(inner).height(Length::Fixed(scale.apply(CRUMB_LINE_BASE))).align_y(iced::alignment::Vertical::Center).into()
}

#[cfg(test)]
mod tests {
    use super::super::testing::{ink, ink_box, measure};
    use super::super::{page_heading, Crumb};
    use super::*;
    use crate::density::{self, Density};

    fn places(on: bool) -> Vec<Crumb<u8>> {
        vec![Crumb { label: "Power".into(), on_press: on.then_some(7) }]
    }

    fn pressed(crumbs: Vec<Crumb<u8>>, target: &str) -> Vec<u8> {
        let mut sim = iced_test::Simulator::with_size(
            iced::Settings::default(),
            iced::Size::new(400.0, 60.0),
            breadcrumb(crumbs, FontScale::default()),
        );
        let _ = sim.click(target);
        sim.into_messages().collect()
    }

    #[test]
    fn pressing_a_crumb_goes_to_its_place() {
        assert_eq!(pressed(places(true), "Power"), vec![7]);
    }

    /// A crumb with nowhere to go is text: pressing it sends nothing, and
    /// it is not drawn as something pressable.
    #[test]
    fn a_crumb_without_a_destination_is_plain_text() {
        assert_eq!(pressed(places(false), "Power"), Vec::<u8>::new());
    }

    /// The title is where the title is whether or not there is anything
    /// above it, so a page does not jump when it gains a crumb.
    #[test]
    fn the_crumb_line_is_the_same_height_with_crumbs_and_without() {
        density::testing::with(Density::Comfortable, || {
            let scale = FontScale::default();
            let heading = |crumbs| -> Element<'static, u8> { page_heading(crumbs, "Heading", scale) };
            let (mut with, mut without) = (heading(places(true)), heading(Vec::new()));
            assert_eq!(measure_u8(&mut with), measure_u8(&mut without));
            // And the title's bottom edge is drawn on the same row.
            let bottom = |e: Element<'static, u8>| {
                let b = ink_box(&ink(e.map(|_| ()), 400, 80)).expect("the rig drew nothing");
                b.y + b.height
            };
            assert!((bottom(heading(places(true))) - bottom(heading(Vec::new()))).abs() < 0.7);
        });
    }

    fn measure_u8(element: &mut Element<'static, u8>) -> f32 {
        let mut plain: Element<'static, ()> = std::mem::replace(element, Space::new().into()).map(|_| ());
        measure(&mut plain, 400.0).height
    }

    /// Above a title the chevron points at the title; in a hint it would
    /// point at nothing, so the trail stops at its last word.
    #[test]
    fn a_trail_ends_at_its_last_word_and_a_breadcrumb_ends_in_a_chevron() {
        let two = || vec![Crumb { label: "Desktop".into(), on_press: None::<u8> }, Crumb { label: "Windows".into(), on_press: None }];
        let scale = FontScale::default();
        let wide = |e: Element<'static, u8>| {
            let mut plain: Element<'static, ()> = e.map(|_| ());
            measure(&mut plain, 400.0).width
        };
        let (crumbs, trail) = (wide(breadcrumb(two(), scale)), wide(breadcrumb_trail(two(), scale)));
        // One chevron (5 wide) and its 6 of gap fewer.
        assert!((crumbs - trail - 11.0).abs() < 0.01, "breadcrumb {crumbs}, trail {trail}");
        // Drawn: the breadcrumb's last ink is the chevron, the trail's is a letter.
        let right = |e: Element<'static, u8>| {
            let drawn: Element<'static, ()> = e.map(|_| ());
            super::super::testing::rightmost_ink_x(&ink(drawn, 400, 30)).expect("the rig drew nothing")
        };
        let (a, b) = (right(breadcrumb(two(), scale)), right(breadcrumb_trail(two(), scale)));
        assert!(a - b > 8.0, "breadcrumb ends at {a}, trail at {b}");
        // One place alone: nothing follows it.
        let one = || vec![Crumb { label: "Power".into(), on_press: None::<u8> }];
        assert!(wide(breadcrumb(one(), scale)) > wide(breadcrumb_trail(one(), scale)));
    }
}
