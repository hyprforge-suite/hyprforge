//! A picture of every control, Compact beside Comfortable.
//!
//! The one thing the owner is shown after the controls pass: what the
//! sizes in `DESIGN-SYSTEM.md` look like drawn, with each density's column
//! built and painted under its own density. A tool, not a check — it asserts
//! nothing, and runs only from `tools/hf test manual` with `$SHOTS` set.

use super::testing::SCALE;
use super::*;
use crate::density::{self, ControlWidth, Density};
use crate::theme::{self, spacing, FontScale};
use iced::advanced::renderer::Style;
use iced::widget::{column, container, row, text, Space};
use iced::{window, Color, Element, Length, Rectangle, Size};
use iced_runtime::user_interface::{Cache, UserInterface};

const COLUMN_WIDTH: f32 = 680.0;
const COLUMN_HEIGHT: f32 = 1760.0;

/// One density's column: every control, each in its row.
fn column_of(density: Density) -> Element<'static, ()> {
    let scale = FontScale::default();
    let words = ["5 minutes".to_string(), "Show the power menu".to_string(), "Never".to_string()];
    let rows: Vec<Element<'static, ()>> = vec![
        setting_row(1, "Dropdown", None, dropdown(words.to_vec(), Some("5 minutes".to_string()), |_| (), ControlWidth::M, scale), scale),
        setting_row(1, "Dropdown, long option", None, dropdown(words.to_vec(), Some("Show the power menu".to_string()), |_| (), ControlWidth::M, scale), scale),
        setting_row(1, "Text field", None, text_field("Name", "Home-5G", ControlWidth::M, scale).on_input(|_| ()), scale),
        setting_row(1, "Number field", None, text_field("Port", "22", ControlWidth::S, scale).on_input(|_| ()), scale),
        setting_row(1, "Command field", None, text_field("Command", "kitty --single-instance", ControlWidth::L, scale).on_input(|_| ()), scale),
        setting_row(1, "Switch, on", None, toggle(true, scale).on_toggle(|_| ()), scale),
        setting_row(1, "Switch, off", None, toggle(false, scale).on_toggle(|_| ()), scale),
        setting_row(1, "Two-way choice", None, segmented_choice(&["On", "Off"], Some(&"On"), |l| l.to_string(), |_| (), scale), scale),
        setting_row(1, "Three-way choice", Some(hint_text("A hint under the label", scale).into()), segmented_choice(&["Off", "Always", "Fullscreen"], Some(&"Always"), |l| l.to_string(), |_| (), scale), scale),
        setting_row(1, "Slider", None, value_slider(0.0..=100.0, 40.0, 1.0, |_| (), None, "40%".into(), scale), scale),
        setting_row(
            1,
            "Buttons",
            None,
            row![secondary_button("Undo").on_press(()), primary_button("Apply").on_press(())].spacing(spacing::SM),
            scale,
        ),
        setting_row(1, "Search", None, container(search_field("Search", "", |_| (), None, None, scale)).width(Length::Fixed(density::control_width(ControlWidth::M, scale))), scale),
    ];
    let mark = |kind: crate::glyph::Page| -> Element<'static, ()> { crate::glyph::page(kind, 22.0, theme::text()) };
    let links = vec![
        LinkRow::new("Battery and power", (), scale).value("62%, Balanced").mark(mark(crate::glyph::Page::Power)).into(),
        LinkRow::new("Sleep and hibernate", (), scale).value("Sleeps after 15 minutes").mark(mark(crate::glyph::Page::Idle)).waiting(true).into(),
        LinkRow::new("Finish setting up", (), scale).value("2 steps left").value_tone(Tint::Warning).mark(mark(crate::glyph::Page::Setup)).into(),
    ];
    let waiting: Element<'static, ()> = SettingRow::new("A row with changes not applied", scale)
        .control(toggle(true, scale).on_toggle(|_| ()))
        .waiting(true)
        .into();
    column![
        scaled_text(format!("{density:?}"), 20.0, scale).color(theme::text()),
        page_heading(
            vec![Crumb { label: "Settings".into(), on_press: Some(()) }, Crumb { label: "Power".into(), on_press: Some(()) }],
            "Sleep and hibernate",
            scale,
        ),
        section_heading("Section label", scale),
        setting_list(rows),
        section_heading("Links and states", scale),
        setting_list(links),
        state_line(Some(crate::glyph::battery(0.62, 14.0, theme::text(), theme::text())), "62%, about 3 hours left", None, scale),
        setting_list([waiting]),
        Space::new().height(Length::Fill),
        pending_bar("1 change not applied".into(), None, Some(()), (), scale),
        undo_bar("Saved".into(), Some(()), None, scale),
        text("").size(1),
    ]
    .spacing(spacing::SM)
    .padding(spacing::MD)
    .width(Length::Fixed(COLUMN_WIDTH))
    .height(Length::Fixed(COLUMN_HEIGHT))
    .into()
}

/// Paints `element` the way a window does — one redraw event first, or
/// every button draws as disabled — and returns the physical pixels.
fn paint(element: Element<'static, ()>, w: f32, h: f32) -> tiny_skia::Pixmap {
    let mut renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0)));
    let size = Size::new(w, h);
    let mut ui = UserInterface::build(element, size, Cache::default(), &mut renderer);
    let _ = ui.update(
        &[iced::Event::Window(window::Event::RedrawRequested(std::time::Instant::now()))],
        iced::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced_runtime::core::clipboard::Null,
        &mut Vec::new(),
    );
    ui.draw(&mut renderer, &theme::app_theme(), &Style { text_color: Color::WHITE }, iced::mouse::Cursor::Unavailable);
    let iced::Renderer::Secondary(mut skia) = renderer else { unreachable!() };
    let (pw, ph) = ((w * SCALE) as u32, (h * SCALE) as u32);
    let mut pixmap = tiny_skia::Pixmap::new(pw, ph).unwrap();
    let mut mask = tiny_skia::Mask::new(pw, ph).unwrap();
    skia.draw(
        &mut pixmap.as_mut(),
        &mut mask,
        &iced_tiny_skia::graphics::Viewport::with_physical_size(Size::new(pw, ph), SCALE),
        &[Rectangle::with_size(size)],
        crate::color::to_iced(theme::active().surfaces.root),
    );
    drop(ui);
    pixmap
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "manual: draws every control in both densities to $SHOTS/ui-catalogue.png; a tool, never run automatically"]
    fn render_the_comfortable_catalogue() {
        let Ok(shots) = std::env::var("SHOTS") else {
            eprintln!("HYPRFORGE-SKIP: render_the_comfortable_catalogue draws only with $SHOTS set");
            return;
        };
        // Each column is built and painted inside its own density: a
        // style reads the density when it is drawn, not only when built.
        let compact = density::testing::with(Density::Compact, || paint(column_of(Density::Compact), COLUMN_WIDTH, COLUMN_HEIGHT));
        let comfortable = density::testing::with(Density::Comfortable, || paint(column_of(Density::Comfortable), COLUMN_WIDTH, COLUMN_HEIGHT));
        let gap = 24u32;
        let mut both = tiny_skia::Pixmap::new(compact.width() * 2 + gap, compact.height()).unwrap();
        both.fill(tiny_skia::Color::from_rgba8(0, 0, 0, 255));
        let paint_at = tiny_skia::PixmapPaint::default();
        both.draw_pixmap(0, 0, compact.as_ref(), &paint_at, tiny_skia::Transform::identity(), None);
        both.draw_pixmap((compact.width() + gap) as i32, 0, comfortable.as_ref(), &paint_at, tiny_skia::Transform::identity(), None);
        // iced_tiny_skia writes BGRA; a PNG wants RGBA.
        for px in both.data_mut().chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        both.save_png(std::path::Path::new(&shots).join("ui-catalogue.png")).unwrap();
    }
}
