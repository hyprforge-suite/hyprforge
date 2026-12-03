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
const COLUMN_HEIGHT: f32 = 3000.0;

/// One density's column: every control, each in its row.
fn column_of(density: Density) -> Element<'static, ()> {
    let scale = FontScale::default();
    let words = ["5 minutes".to_string(), "Show the power menu".to_string(), "Never".to_string()];
    let rows: Vec<Element<'static, ()>> = vec![
        setting_row(1, "Dropdown", None, dropdown(words.to_vec(), Some("5 minutes".to_string()), |_| (), ControlWidth::M, scale), scale),
        setting_row(1, "Dropdown, long option", None, dropdown(words.to_vec(), Some("Show the power menu".to_string()), |_| (), ControlWidth::M, scale), scale),
        setting_row(1, "Dropdown, nothing chosen", None, dropdown_saying(words.to_vec(), None::<String>, "Choose…", |_| (), ControlWidth::M, scale), scale),
        setting_row(
            1,
            "Dropdown, a long path",
            None,
            dropdown(
                vec!["/home/voldemort/Pictures/Wallpapers/Horcrux Hunt/night-sky-over-malfoy-manor-final.png".to_string()],
                Some("/home/voldemort/Pictures/Wallpapers/Horcrux Hunt/night-sky-over-malfoy-manor-final.png".to_string()),
                |_| (),
                ControlWidth::M,
                scale,
            ),
            scale,
        ),
        setting_row(1, "Text field", None, text_field("Name", "Home-5G", ControlWidth::M, scale).on_input(|_| ()), scale),
        setting_row(1, "Number field", None, text_field("Port", "22", ControlWidth::S, scale).on_input(|_| ()), scale),
        setting_row(1, "Command field", None, text_field("Command", "kitty --single-instance", ControlWidth::L, scale).on_input(|_| ()), scale),
        setting_row(1, "Switch, on", None, toggle(true, scale).on_toggle(|_| ()), scale),
        setting_row(1, "Switch, off", None, toggle(false, scale).on_toggle(|_| ()), scale),
        setting_row(1, "Two-way choice", None, segmented_choice(&["On", "Off"], Some(&"On"), |l| l.to_string(), |_| (), scale), scale),
        setting_row(1, "Three-way choice", Some(hint_text("A hint under the label", scale).into()), segmented_choice(&["Off", "Always", "Fullscreen"], Some(&"Always"), |l| l.to_string(), |_| (), scale), scale),
        setting_row(1, "Any, yes or no", None, tri_state(None, |_| ()), scale),
        setting_row(
            1,
            "Position",
            None,
            field_pair(
                text_field("X", "120", ControlWidth::S, scale).on_input(|_| ()),
                text_field("Y", "48", ControlWidth::S, scale).on_input(|_| ()),
                scale,
            ),
            scale,
        ),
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
        LinkRow::new("Finish setting up", (), scale).value("2 steps left").value_tone(Tint::Warning).selected(true).mark(mark(crate::glyph::Page::Setup)).into(),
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
        breadcrumb_trail::<()>(
            vec![Crumb { label: "Desktop".into(), on_press: None }, Crumb { label: "Windows and tiling".into(), on_press: None }],
            scale,
        ),
        section_heading("Section label", scale),
        setting_list(rows),
        section_heading("Links and states", scale),
        setting_list(links),
        state_line(Some(crate::glyph::battery(0.62, 14.0, theme::text(), theme::text())), "62%, about 3 hours left", None, scale),
        setting_list([waiting]),
        section_heading("Networks: a lock, bars and a verb", scale),
        setting_list([
            LinkRow::new("Home-5G", (), scale)
                .hint(hint_text("Connected", scale))
                .trailing(crate::glyph::mark(crate::glyph::Mark::Lock, 16.0, theme::text_dim()))
                .trailing(crate::glyph::signal(82, 16.0, theme::text(), theme::text_dim()))
                .into(),
            LinkRow::new("Neighbours", (), scale)
                .trailing(crate::glyph::mark(crate::glyph::Mark::Lock, 16.0, theme::text_dim()))
                .trailing(crate::glyph::signal(45, 16.0, theme::text(), theme::text_dim()))
                .trailing(secondary_button("Connect").on_press(()))
                .into(),
            SettingRow::new("A network with no page of its own", scale)
                .control(row![
                    crate::glyph::signal(20, 16.0, theme::text(), theme::text_dim()),
                    Space::new().width(Length::Fixed(16.0)),
                    secondary_button("Connect").on_press(()),
                    chevron_space::<()>(scale),
                ]
                .align_y(iced::Alignment::Center))
                .into(),
            show_more_row(9, (), scale),
        ]),
        section_heading("In a column narrower than 520: the switch and link stay, the rest move", scale),
        container(setting_list([
            setting_row(1, "Dropdown", None, dropdown(words.to_vec(), Some("5 minutes".to_string()), |_| (), ControlWidth::M, scale), scale),
            setting_row(1, "Switch", None, toggle(true, scale).on_toggle(|_| ()), scale),
            SettingRow::new("With a mark and a hint", scale)
                .mark(crate::glyph::mark(crate::glyph::Mark::Moon, 22.0, theme::text()))
                .hint(hint_text("Under the words, not the mark", scale))
                .control(text_field("Name", "Home-5G", ControlWidth::M, scale).on_input(|_| ()))
                .into(),
            LinkRow::new("A link row stays inline", (), scale).value("State").into(),
        ]))
        .width(Length::Fixed(480.0)),
        section_heading("Last 24 hours", scale),
        container(level_chart(
            battery_day(),
            ["2 PM", "6 PM", "10 PM", "2 AM", "6 AM", "10 AM", "Now"]
                .iter()
                .enumerate()
                .map(|(i, words)| (i as f32 / 6.0, words.to_string()))
                .collect(),
            96.0,
            scale,
        ))
        .padding(iced::Padding { left: density::row_gutter(scale) + 4.0, right: 4.0, ..iced::Padding::ZERO }),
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

/// A realistic day, 2 PM to 2 PM at a reading every quarter hour: a
/// discharge to 23%, a charge to 88%, three hours held there, a fall, two
/// hours asleep (a gap) and a fall again.
fn battery_day() -> Vec<LevelPoint> {
    let hour = |i: usize| i as f32 / 4.0;
    (0..=96)
        .map(|i| {
            let h = hour(i);
            let (level, lighter) = match h {
                h if h < 6.0 => (Some(0.70 - 0.47 * h / 6.0), false),
                h if h < 11.0 => (Some(0.23 + 0.65 * (h - 6.0) / 5.0), true),
                h if h < 14.0 => (Some(0.88), true),
                h if h < 19.0 => (Some(0.88 - 0.28 * (h - 14.0) / 5.0), false),
                h if h < 21.0 => (None, false),
                h => (Some(0.55 - 0.15 * (h - 21.0) / 3.0), false),
            };
            LevelPoint { at: i as f32 / 96.0, level, lighter }
        })
        .collect()
}

/// The seven groups and Home, as a sidebar draws them: marks at 20, Power
/// chosen, and the System group carrying a change that is not applied.
fn places() -> Vec<NavGroup<'static, ()>> {
    use crate::glyph::{self, Page};
    let ink = theme::text();
    let page = |kind: Page| -> Option<Element<'static, ()>> { Some(glyph::page(kind, 20.0, ink)) };
    let item = |label: &str, mark: Option<Element<'static, ()>>, selected: bool, waiting: bool| NavItem {
        label: label.to_string(),
        mark,
        badge: waiting.then(|| status_dot(Tint::Warning, FontScale::default())),
        selected,
        on_press: (),
    };
    vec![
        NavGroup { label: None, items: vec![item("Home", Some(glyph::mark(glyph::Mark::Home, 20.0, ink)), false, false)] },
        NavGroup {
            label: None,
            items: vec![
                item("Connections", Some(glyph::mark(glyph::Mark::Wifi, 20.0, ink)), false, false),
                item("Devices", page(Page::Keyboard), false, false),
                item("Power", Some(glyph::mark(glyph::Mark::Power, 20.0, ink)), true, false),
                item("Desktop", Some(glyph::mark(glyph::Mark::Desktop, 20.0, ink)), false, false),
                item("Apps", page(Page::Apps), false, false),
                item("People and privacy", Some(glyph::mark(glyph::Mark::Person, 20.0, ink)), false, false),
                item("System", page(Page::Advanced), false, true),
            ],
        },
    ]
}

/// The sidebar and the collapsed rail, side by side, in Comfortable.
fn navigation() -> Element<'static, ()> {
    let scale = FontScale::default();
    let top: Element<'static, ()> = row![
        sidebar_toggle(true, (), scale),
        search_field("Search", "", |_| (), None, None, scale).width(Length::Fill),
    ]
    .spacing(spacing::SM)
    .into();
    let rail_top: Element<'static, ()> = column![
        sidebar_toggle(false, (), scale),
        container(crate::glyph::mark(crate::glyph::Mark::Search, 20.0, theme::text_dim()))
            .center(Length::Fixed(density::sidebar_row_height(scale))),
    ]
    .spacing(4.0)
    .into();
    // Home in the rail has no group of its own to be dotted, so the rail
    // takes the same groups: the dot is on System in both.
    row![nav_sidebar_with(top, places(), 232.0, scale), nav_rail_with(rail_top, places(), scale)]
        .spacing(24.0)
        .height(Length::Fixed(NAV_HEIGHT))
        .into()
}

const NAV_WIDTH: f32 = 232.0 + 24.0 + 56.0;
const NAV_HEIGHT: f32 = 620.0;

/// A Settings-shaped window with a dialog over it: the sidebar (or the
/// rail, when the window is narrow), a page of rows behind the dim layer,
/// and the card — a form, or the picker — centred on the content pane.
fn dialog_window(picker: bool, width: f32) -> Element<'static, ()> {
    let scale = FontScale::default();
    let narrow = width < 760.0;
    let (side, pane_left): (Element<'static, ()>, f32) = if narrow {
        (nav_rail_with(sidebar_toggle(false, (), scale), places(), scale), NAV_RAIL_WIDTH)
    } else {
        let top: Element<'static, ()> = row![
            sidebar_toggle(true, (), scale),
            search_field("Search", "", |_| (), None, None, scale).width(Length::Fill),
        ]
        .spacing(spacing::SM)
        .into();
        (nav_sidebar_with(top, places(), 232.0, scale), 232.0)
    };
    let page: Element<'static, ()> = container(
        column![
            page_heading(vec![Crumb { label: "Apps".into(), on_press: Some(()) }], "Environment variables", scale),
            setting_list([
                setting_row(1, "Add a variable", None, secondary_button("Add").on_press(()), scale),
                setting_row(1, "MOZ_ENABLE_WAYLAND", None, toggle(true, scale).on_toggle(|_| ()), scale),
                setting_row(1, "GTK_USE_PORTAL", None, toggle(true, scale).on_toggle(|_| ()), scale),
                setting_row(1, "QT_QPA_PLATFORM", None, toggle(false, scale).on_toggle(|_| ()), scale),
            ]),
        ]
        .spacing(spacing::SM),
    )
    .padding(spacing::XL)
    .width(Length::Fill)
    .into();
    let window: Element<'static, ()> = row![side, page].into();
    let pane = width - pane_left;
    let card: Element<'static, ()> = if picker {
        let window_choices = [
            ("Steam", "Steam · workspace 3"),
            ("Firefox", "The Restricted Section · workspace 1"),
            ("Files", "Pictures · workspace 2"),
            ("Media", "Eye.png · workspace 2"),
            ("foot", "voldemort@riddle-house: ~ · workspace 1"),
            ("Obsidian", "Horcrux notes · workspace 4"),
            ("Signal", "Death Eaters · workspace 4"),
        ];
        FormDialog::new("Choose a window", ())
            .body(
                container(search_field("Search open windows", "", |_| (), None, None, scale))
                    .padding(iced::Padding { bottom: spacing::MS, ..iced::Padding::ZERO }),
            )
            .body(picker_list(
                window_choices.iter().enumerate().map(|(i, (name, hint))| PickerChoice::new(*name, ()).hint(*hint).selected(i == 0).on_double_click(())),
                scale,
            ))
            .row(SettingRow::new("Only windows with this title", scale).control(toggle(false, scale).on_toggle(|_| ())))
            .verb("Use this window", Some(()))
            .view(pane, scale)
    } else {
        FormDialog::new("Add a variable", ())
            .row(SettingRow::new("Name", scale).control(text_field("Name", "AQ_DRM_DEVICES", ControlWidth::M, scale).on_input(|_| ())))
            .row(SettingRow::new("Value", scale).control(text_field("Value", "/dev/dri/card1", ControlWidth::L, scale).on_input(|_| ())))
            .danger("A wrong value here can stop your session starting.")
            .verb("Add", Some(()))
            .view(pane, scale)
    };
    dialog_layer(window, card, (), pane_left)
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
        let nav = density::testing::with(Density::Comfortable, || paint(navigation(), NAV_WIDTH, NAV_HEIGHT));
        let gap = 24u32;
        let mut both = tiny_skia::Pixmap::new(compact.width() * 2 + gap * 2 + nav.width(), compact.height()).unwrap();
        both.fill(tiny_skia::Color::from_rgba8(0, 0, 0, 255));
        let paint_at = tiny_skia::PixmapPaint::default();
        both.draw_pixmap(0, 0, compact.as_ref(), &paint_at, tiny_skia::Transform::identity(), None);
        both.draw_pixmap((compact.width() + gap) as i32, 0, comfortable.as_ref(), &paint_at, tiny_skia::Transform::identity(), None);
        both.draw_pixmap((compact.width() * 2 + gap * 2) as i32, 0, nav.as_ref(), &paint_at, tiny_skia::Transform::identity(), None);
        // iced_tiny_skia writes BGRA; a PNG wants RGBA.
        for px in both.data_mut().chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        both.save_png(std::path::Path::new(&shots).join("ui-catalogue.png")).unwrap();
        // The form dialog and the picker over a Settings-shaped window, at
        // 1100 wide and the form again at 600 (a pane under 640: it fills).
        for (name, picker, width) in [("ui-dialog-form.png", false, 1100.0), ("ui-dialog-picker.png", true, 1100.0), ("ui-dialog-narrow.png", false, 600.0)] {
            let mut shot = density::testing::with(Density::Comfortable, || paint(dialog_window(picker, width), width, 760.0));
            for px in shot.data_mut().chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            shot.save_png(std::path::Path::new(&shots).join(name)).unwrap();
        }
    }
}
