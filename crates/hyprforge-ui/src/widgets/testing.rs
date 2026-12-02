//! Drawing a widget to pixels, with no window and no compositor, so a
//! test can ask what a size *looks like* and not only what a function
//! returned for it.
//!
//! Lifted out of `clamped_text`'s tests when the density tests needed the
//! same rig: through iced's own renderer, `iced_tiny_skia`, at this
//! machine's 1.6 output scale. A number that is right in a function and
//! wrong on screen is the failure these exist to catch.

use iced::advanced::layout::Limits;
use iced::advanced::widget::Tree;
use iced::{Color, Element, Pixels, Rectangle, Size};
use iced_runtime::user_interface::{Cache, UserInterface};

/// The output scale every pixel here is drawn at: this machine's.
pub const SCALE: f32 = 1.6;

fn renderer() -> iced::Renderer {
    iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, Pixels(16.0)))
}

/// Draws `element` at `w`×`h` logical pixels, at [`SCALE`], white ink on
/// black, and returns the *physical* pixels.
pub fn ink(element: Element<'_, ()>, w: u32, h: u32) -> tiny_skia::Pixmap {
    let mut renderer = renderer();
    let size = Size::new(w as f32, h as f32);
    let mut ui = UserInterface::build(element, size, Cache::default(), &mut renderer);
    ui.draw(
        &mut renderer,
        &iced::Theme::Dark,
        &iced::advanced::renderer::Style { text_color: Color::WHITE },
        iced::mouse::Cursor::Unavailable,
    );
    let iced::Renderer::Secondary(mut skia) = renderer else { unreachable!() };
    let (pw, ph) = ((w as f32 * SCALE) as u32, (h as f32 * SCALE) as u32);
    let mut pixmap = tiny_skia::Pixmap::new(pw, ph).unwrap();
    let mut mask = tiny_skia::Mask::new(pw, ph).unwrap();
    skia.draw(
        &mut pixmap.as_mut(),
        &mut mask,
        &iced_tiny_skia::graphics::Viewport::with_physical_size(Size::new(pw, ph), SCALE),
        &[Rectangle::with_size(size)],
        Color::BLACK,
    );
    // Drawn text borrows from the tree: only now may it go.
    drop(ui);
    pixmap
}

/// Which physical pixels of `pixmap` got any real ink — red above 60, the
/// threshold `clamped_text`'s tests have always used.
pub fn lit(pixmap: &tiny_skia::Pixmap) -> Vec<bool> {
    pixmap.data().chunks_exact(4).map(|px| px[0] > 60).collect()
}

/// The box, in logical pixels, around every pixel that differs from the
/// black it was drawn on — `None` when nothing was drawn, which a test
/// must treat as a failure rather than a pass (a rig that drew nothing
/// proves nothing).
pub fn ink_box(pixmap: &tiny_skia::Pixmap) -> Option<Rectangle> {
    let w = pixmap.width() as usize;
    let mut bounds: Option<(usize, usize, usize, usize)> = None;
    for (at, px) in pixmap.data().chunks_exact(4).enumerate() {
        if px[0] == 0 && px[1] == 0 && px[2] == 0 {
            continue;
        }
        let (x, y) = (at % w, at / w);
        bounds = Some(match bounds {
            None => (x, y, x, y),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
        });
    }
    bounds.map(|(x0, y0, x1, y1)| Rectangle {
        x: x0 as f32 / SCALE,
        y: y0 as f32 / SCALE,
        width: (x1 + 1 - x0) as f32 / SCALE,
        height: (y1 + 1 - y0) as f32 / SCALE,
    })
}

/// How big `element` lays out when it is given `width` and as much height
/// as it wants — the logical size, exact, with no rounding to a pixel and
/// no dependence on what got painted.
pub fn measure(element: &mut Element<'_, ()>, width: f32) -> Size {
    let renderer = renderer();
    let mut tree = Tree::new(element.as_widget());
    let limits = Limits::new(Size::ZERO, Size::new(width, 10_000.0));
    element.as_widget_mut().layout(&mut tree, &renderer, &limits).size()
}

/// [`measure`] with no limit on the width at all, as a widget inside
/// something that shrinks to fit is asked.
pub fn measure_unbounded(element: &mut Element<'_, ()>) -> Size {
    let renderer = renderer();
    let mut tree = Tree::new(element.as_widget());
    let limits = Limits::new(Size::ZERO, Size::new(f32::INFINITY, f32::INFINITY));
    element.as_widget_mut().layout(&mut tree, &renderer, &limits).size()
}

/// The right edge, in logical pixels, of the rightmost ink in `pixmap` —
/// `None` when nothing was drawn. A column of controls "ends on one line"
/// when this agrees across drawings of each in the same row.
pub fn rightmost_ink_x(pixmap: &tiny_skia::Pixmap) -> Option<f32> {
    ink_box(pixmap).map(|b| b.x + b.width)
}
