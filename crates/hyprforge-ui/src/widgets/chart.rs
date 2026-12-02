//! A level over time: a thin line on a quiet fill, with its hours under it.
//!
//! Built for the battery's last 24 hours and shaped by what that is: a
//! sample every few minutes, some of them *unknown* (the machine was
//! asleep), and stretches where the level is rising because a cable is in.
//! A gap is a gap: nothing is drawn across it — not a line down to zero,
//! not a line through it as though the level were known.
//!
//! The data is plain numbers ([`LevelPoint`]) and this crate knows nothing
//! of where they came from; whoever has the history maps it in.
//!
//! **The cost is bounded by the width, not the data.** A week of samples is a
//! thousand points, and the plot is a few hundred pixels wide, so the points
//! are cut to the lowest and highest of each pixel column before anything is built, the geometry is
//! built once into a [`canvas::Cache`], and the cache is emptied only when the
//! data, the ticks or the size change — not on every view, which iced
//! rebuilds on every message.
//!
//! **Colours are opaque and from the theme.** The fill is the page colour
//! mixed toward the dim text colour, computed here — so it is mixed from the
//! page background, and a chart drawn on a card would be a step off — and not
//! a translucent dim: `iced_wgpu` blends in linear light and `iced_tiny_skia` in sRGB, so
//! the same alpha is two different greys; an opaque colour is one.

use crate::theme::{self, surface, FontScale};
use iced::mouse;
use iced::widget::canvas::{self, Cache, Path, Stroke};
use iced::widget::text::Alignment;
use iced::{Color, Element, Length, Pixels, Point, Rectangle, Renderer, Size, Theme};
use std::cell::Cell;
use std::hash::{Hash, Hasher};

/// One reading: where along the chart it sits, and how full.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelPoint {
    /// Across the chart, 0 (oldest) to 1 (now). Readings may be given in any
    /// order — the chart draws them in time order — and a place that is not a
    /// number (NaN, infinite) is skipped like an unknown level.
    pub at: f32,
    /// How full, 0 (empty) to 1 (full); `None` when the level is not known —
    /// asleep, no reading — which is drawn as nothing.
    pub level: Option<f32>,
    /// A stretch where the level is held up rather than falling — charging,
    /// full, or held at a charge limit: plugged in, in a word. Its fill is a
    /// step lighter. (The state holds from this reading to the next.)
    pub lighter: bool,
}

/// The line's width at 100%.
const LINE_BASE: f32 = 1.5;
/// A lone reading's dot, radius at 100%.
const DOT_BASE: f32 = 2.0;
/// Tick labels' size at 100%.
const TICK_TEXT_BASE: f32 = 12.0;
/// Between the plot's foot and its tick labels, at 100%.
const TICK_GAP_BASE: f32 = 8.0;
/// How far the fill is mixed from the page colour toward the dim text colour.
const FILL_MIX: f32 = 0.10;
const FILL_MIX_LIGHTER: f32 = 0.20;

/// A level chart `height` tall at 100% — the plot, from empty at its foot to
/// full at its top — with `ticks` (a place across 0..=1 and its words) under
/// it, full width.
///
/// A single reading with unknown neighbours is drawn as a dot, since it is a
/// reading and omitting it would lose it; fewer than two readings in all
/// draws the frame, the foot line and the ticks and no line, and does not
/// fail.
pub fn level_chart<'a, Message: 'a>(
    points: Vec<LevelPoint>,
    ticks: Vec<(f32, String)>,
    height: f32,
    scale: FontScale,
) -> Element<'a, Message> {
    let plot = scale.apply(height);
    let total = plot + scale.apply(TICK_GAP_BASE) + scale.apply(TICK_TEXT_BASE) * 1.3;
    canvas::Canvas::new(Chart { points: ordered(points), ticks, plot, scale })
        .width(Length::Fill)
        .height(Length::Fixed(total))
        .into()
}

/// `points` in time order. A caller's readings may arrive in any order and
/// a line drawn through them as given would run backwards; the sort is
/// stable, so equal places keep theirs, and a place that is not a number
/// sorts last (and is skipped when drawn).
fn ordered(mut points: Vec<LevelPoint>) -> Vec<LevelPoint> {
    points.sort_by(|a, b| a.at.total_cmp(&b.at));
    points
}

struct Chart {
    points: Vec<LevelPoint>,
    ticks: Vec<(f32, String)>,
    plot: f32,
    scale: FontScale,
}

/// What a chart remembers between frames: its geometry, and what that
/// geometry was built from.
#[derive(Default)]
struct Memo {
    cache: Cache,
    key: Cell<Option<u64>>,
}

impl Chart {
    /// Everything the picture depends on, as one number.
    fn key(&self, width: f32) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        width.to_bits().hash(&mut h);
        self.plot.to_bits().hash(&mut h);
        self.scale.0.to_bits().hash(&mut h);
        for p in &self.points {
            p.at.to_bits().hash(&mut h);
            p.level.map(f32::to_bits).hash(&mut h);
            p.lighter.hash(&mut h);
        }
        self.ticks.hash_f32(&mut h);
        h.finish()
    }
}

trait HashTicks {
    fn hash_f32(&self, h: &mut impl Hasher);
}

impl HashTicks for Vec<(f32, String)> {
    fn hash_f32(&self, h: &mut impl Hasher) {
        for (at, words) in self {
            at.to_bits().hash(h);
            words.hash(h);
        }
    }
}

impl<Message> canvas::Program<Message, Theme, Renderer> for Chart {
    type State = Memo;

    fn draw(
        &self,
        memo: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let key = self.key(bounds.width);
        if memo.key.get() != Some(key) {
            memo.cache.clear();
            memo.key.set(Some(key));
        }
        vec![memo.cache.draw(renderer, bounds.size(), |frame| self.build(frame, bounds.size()))]
    }
}

/// A point in the plot, in pixels from its top-left.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pt {
    x: f32,
    y: f32,
}

/// What is to be drawn, as numbers: runs of known readings, cut to one per
/// pixel column. Separate from the drawing so what it costs can be asked.
#[derive(Debug, Default, PartialEq)]
struct Plan {
    /// Unbroken stretches of two or more readings: a line each.
    lines: Vec<Vec<Pt>>,
    /// Under a line, split where `lighter` changes: (lighter, the top edge).
    fills: Vec<(bool, Vec<Pt>)>,
    /// Readings with unknown on both sides.
    dots: Vec<Pt>,
}

/// A run cut to at most two readings a pixel column: the lowest and the
/// highest of each, in the order they happened, so a sharp dip inside a
/// column is not lost to whichever reading came last — and the run's own
/// last reading, so it ends where the data does. A plot `width` wide has
/// `width + 1` columns, so a run is at most `2 * (width + 1)` segments
/// however many readings it came from.
fn one_column_each(run: &[(Pt, bool)]) -> Vec<(Pt, bool)> {
    let mut kept: Vec<(Pt, bool)> = Vec::new();
    let mut from = 0;
    while from < run.len() {
        let column = run[from].0.x.floor();
        let to = run[from..].iter().position(|(p, _)| p.x.floor() != column).map_or(run.len(), |n| from + n);
        let group = &run[from..to];
        // Highest y is the lowest level.
        let low = (0..group.len()).max_by(|&a, &b| group[a].0.y.total_cmp(&group[b].0.y)).unwrap_or(0);
        let high = (0..group.len()).min_by(|&a, &b| group[a].0.y.total_cmp(&group[b].0.y)).unwrap_or(0);
        let mut picks = [low, high];
        picks.sort_unstable();
        kept.push(group[picks[0]]);
        if picks[1] != picks[0] {
            kept.push(group[picks[1]]);
        }
        from = to;
    }
    if let (Some(last), Some(end)) = (run.last(), kept.last()) {
        if end.0 != last.0 {
            kept.push(*last);
        }
    }
    kept
}

/// The plan for `points` in a plot `width` by `height` pixels.
fn plan(points: &[LevelPoint], width: f32, height: f32) -> Plan {
    let mut plan = Plan::default();
    let mut run: Vec<(Pt, bool)> = Vec::new();
    let flush = |run: &mut Vec<(Pt, bool)>, plan: &mut Plan| {
        let kept = one_column_each(run);
        match kept.len() {
            0 => {}
            1 => plan.dots.push(kept[0].0),
            _ => {
                plan.lines.push(kept.iter().map(|(p, _)| *p).collect());
                // Fill stretches: each segment takes the state of the
                // reading it starts at, and a stretch ends where that
                // changes, sharing its last point with the next.
                let mut from = 0;
                for at in 1..kept.len() {
                    if at == kept.len() - 1 || kept[at].1 != kept[from].1 {
                        plan.fills.push((kept[from].1, kept[from..=at].iter().map(|(p, _)| *p).collect()));
                        from = at;
                    }
                }
            }
        }
        run.clear();
    };
    for point in points {
        // A place that is not a number is as unknown as a missing level: it
        // ends the run and is skipped. (`NaN.clamp` is still NaN and would
        // land in a path.)
        let (Some(level), true) = (point.level.filter(|l| l.is_finite()), point.at.is_finite()) else {
            flush(&mut run, &mut plan);
            continue;
        };
        let x = point.at.clamp(0.0, 1.0) * width;
        run.push((Pt { x, y: height * (1.0 - level.clamp(0.0, 1.0)) }, point.lighter));
    }
    flush(&mut run, &mut plan);
    plan
}

impl Chart {
    fn build(&self, frame: &mut canvas::Frame, size: Size) {
        #[cfg(test)]
        BUILDS.with(|n| n.set(n.get() + 1));
        let scale = self.scale;
        let (w, h) = (size.width, self.plot);
        let plan = plan(&self.points, w, h);
        let page = surface::root();
        let dim = theme::text_dim();
        let mix = |amount: f32| Color {
            r: page.r + (dim.r - page.r) * amount,
            g: page.g + (dim.g - page.g) * amount,
            b: page.b + (dim.b - page.b) * amount,
            a: 1.0,
        };
        // The fill first, so the line and the foot are over it.
        for (lighter, top) in &plan.fills {
            let path = Path::new(|b| {
                b.move_to(Point::new(top[0].x, h));
                for p in top {
                    b.line_to(Point::new(p.x, p.y));
                }
                b.line_to(Point::new(top[top.len() - 1].x, h));
                b.close();
            });
            frame.fill(&path, mix(if *lighter { FILL_MIX_LIGHTER } else { FILL_MIX }));
        }
        // The foot: where empty is.
        frame.fill_rectangle(Point::new(0.0, h - 1.0), Size::new(w, 1.0), surface::card_border());
        let line = Stroke::default()
            .with_color(theme::text())
            .with_width(scale.apply(LINE_BASE))
            .with_line_cap(canvas::LineCap::Round)
            .with_line_join(canvas::LineJoin::Round);
        for run in &plan.lines {
            let path = Path::new(|b| {
                b.move_to(Point::new(run[0].x, run[0].y));
                for p in &run[1..] {
                    b.line_to(Point::new(p.x, p.y));
                }
            });
            frame.stroke(&path, line);
        }
        for dot in &plan.dots {
            frame.fill(&Path::circle(Point::new(dot.x, dot.y), scale.apply(DOT_BASE)), theme::text());
        }
        // The hours: the first at the left edge, the last at the right,
        // the rest centred on their place.
        for (at, words) in &self.ticks {
            let at = at.clamp(0.0, 1.0);
            let align = if at < 0.02 {
                Alignment::Left
            } else if at > 0.98 {
                Alignment::Right
            } else {
                Alignment::Center
            };
            frame.fill_text(canvas::Text {
                content: words.clone(),
                position: Point::new(at * w, h + scale.apply(TICK_GAP_BASE)),
                color: theme::text_dim(),
                size: Pixels(scale.apply(TICK_TEXT_BASE)),
                align_x: align,
                ..canvas::Text::default()
            });
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How many times a chart's geometry has been built on this thread.
    static BUILDS: Cell<usize> = const { Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::super::testing::{ink, ink_box, measure, SCALE};
    use super::*;
    use iced_runtime::user_interface::{Cache as UiCache, UserInterface};

    fn pt(at: f32, level: Option<f32>, lighter: bool) -> LevelPoint {
        LevelPoint { at, level, lighter }
    }

    /// A day of readings at `n` evenly spaced places, each from `f`.
    fn day(n: usize, f: impl Fn(f32) -> Option<f32>) -> Vec<LevelPoint> {
        (0..n).map(|i| { let at = i as f32 / (n - 1) as f32; pt(at, f(at), false) }).collect()
    }

    fn chart(points: Vec<LevelPoint>) -> Element<'static, ()> {
        level_chart(points, vec![(0.0, "2 PM".into()), (0.5, "2 AM".into()), (1.0, "Now".into())], 96.0, FontScale::default())
    }

    /// What was asleep is not drawn: between the last reading before the
    /// gap and the first after it, the plot is empty — no line to zero, no
    /// line through.
    #[test]
    fn a_gap_draws_no_ink_between_its_neighbours() {
        let points = day(41, |at| (!(0.45..0.55).contains(&at)).then_some(0.5));
        let pixels = ink(chart(points), 400, 130);
        let w = pixels.width() as usize;
        // Between the neighbours (x 170 and 220), above the foot line.
        for y in 0..(94.0 * SCALE) as usize {
            for x in ((176.0 * SCALE) as usize)..((214.0 * SCALE) as usize) {
                assert_eq!(pixels.data()[(y * w + x) * 4..][..3], [0, 0, 0], "ink in the gap at ({x}, {y})");
            }
        }
        // And the drawing is not blank: the line is either side of it.
        let left = (0..(94.0 * SCALE) as usize).any(|y| pixels.data()[(y * w + (100.0 * SCALE) as usize) * 4..][..3] != [0, 0, 0]);
        let right = (0..(94.0 * SCALE) as usize).any(|y| pixels.data()[(y * w + (300.0 * SCALE) as usize) * 4..][..3] != [0, 0, 0]);
        assert!(left && right, "the rig drew nothing either side of the gap");
    }

    /// Empty is the foot and 0 pixels down, full is the top: nothing is
    /// ever above or below the plot, whatever the number says.
    #[test]
    fn a_level_never_draws_outside_the_plot_box() {
        let plan = plan(&[pt(0.0, Some(0.0), false), pt(0.3, Some(1.0), false), pt(0.6, Some(1.7), false), pt(1.0, Some(-0.4), false)], 300.0, 96.0);
        let ys: Vec<f32> = plan.lines[0].iter().map(|p| p.y).collect();
        assert_eq!(ys, vec![96.0, 0.0, 0.0, 96.0], "0 at the foot, 100 at the top, the rest clamped");
        for p in plan.lines.iter().flatten() {
            assert!((0.0..=300.0).contains(&p.x) && (0.0..=96.0).contains(&p.y));
        }
        // A place that is not a number — a zero span upstream gives NaN —
        // is as unknown as a missing level: the run ends, the reading is
        // skipped, and nothing non-finite reaches a path.
        let mixed = plan_of(
            &[
                pt(0.0, Some(0.5), false),
                pt(0.1, Some(0.5), false),
                pt(f32::NAN, Some(0.5), false),
                pt(0.5, Some(0.5), false),
                pt(0.6, Some(0.5), false),
                pt(f32::INFINITY, Some(0.9), false),
                pt(f32::NEG_INFINITY, Some(0.9), false),
                pt(0.9, Some(0.5), false),
            ],
            300.0,
        );
        let every: Vec<&Pt> = mixed.lines.iter().flatten().chain(mixed.fills.iter().flat_map(|(_, t)| t)).chain(&mixed.dots).collect();
        assert!(every.iter().all(|p| p.x.is_finite() && p.y.is_finite()), "a non-finite point reached the plan: {mixed:?}");
        assert_eq!(mixed.lines.len(), 2, "each side of a skipped reading is its own run");
        assert_eq!(mixed.dots.len(), 1, "the lone reading after the last skip");
    }

    /// The readings are drawn in time order whatever order they came in, so
    /// a line cannot be drawn backwards.
    #[test]
    fn readings_out_of_order_are_drawn_in_order() {
        let shuffled = vec![pt(1.0, Some(0.2), false), pt(0.0, Some(0.8), false), pt(0.5, Some(0.5), false)];
        let sorted = ordered(shuffled);
        assert_eq!(sorted.iter().map(|p| p.at).collect::<Vec<_>>(), vec![0.0, 0.5, 1.0]);
    }

    /// A sharp dip inside a pixel column survives the cut to one column:
    /// the lowest and highest readings of a column are both kept.
    #[test]
    fn a_sharp_dip_survives_decimation() {
        let mut points = day(1000, |_| Some(0.8));
        points[500].level = Some(0.05);
        let plan = plan(&points, 300.0, 96.0);
        let lowest = plan.lines.iter().flatten().map(|p| p.y).fold(0.0f32, f32::max);
        assert!((lowest - 96.0 * 0.95).abs() < 0.01, "the dip was lost: the lowest point is at {lowest}");
    }

    /// A thousand readings in a 300-wide plot are at most two segments a column.
    #[test]
    fn a_thousand_points_draw_at_most_two_segments_per_pixel_column() {
        let points = day(1000, |at| Some(0.5 + 0.4 * (at * 40.0).sin()));
        let plan = plan(&points, 300.0, 96.0);
        let segments: usize = plan.lines.iter().map(|l| l.len() - 1).sum();
        assert!(segments <= 2 * 301, "{segments} segments for 1000 points");
        assert!(segments > 100, "decimated to nothing: {segments}");
        // A week with gaps costs one run's worth per run, not per point.
        let gappy = day(1000, |at| (!((at * 50.0) as usize).is_multiple_of(7)).then_some(0.5));
        let plan = plan_of(&gappy, 300.0);
        assert!(plan.lines.iter().map(Vec::len).sum::<usize>() <= 2 * 301 + plan.lines.len());
    }

    fn plan_of(points: &[LevelPoint], w: f32) -> Plan {
        plan(points, w, 96.0)
    }

    /// Fewer than two readings is a frame and no line; one with unknown on
    /// both sides is a dot, because it is a reading.
    #[test]
    fn nothing_and_one_reading_are_drawn_without_a_line_and_without_failing() {
        assert_eq!(plan(&[], 300.0, 96.0), Plan::default());
        let lone = plan(&[pt(0.5, Some(0.5), false)], 300.0, 96.0);
        assert!(lone.lines.is_empty() && lone.fills.is_empty());
        assert_eq!(lone.dots, vec![Pt { x: 150.0, y: 48.0 }]);
        let after_gap = plan(&[pt(0.1, None, false), pt(0.9, Some(0.2), false)], 300.0, 96.0);
        assert_eq!(after_gap.dots.len(), 1, "a reading after a gap is a dot");
        // All of them still draw the foot line and the hours.
        for points in [Vec::new(), vec![pt(0.5, Some(0.5), false)]] {
            let drawn = ink_box(&ink(chart(points), 400, 130)).expect("the rig drew nothing: no frame");
            assert!(drawn.width > 380.0, "the foot is {} wide", drawn.width);
        }
    }

    /// The fill under a stretch that is plugged in is a step lighter than
    /// under one that is falling.
    #[test]
    fn charging_stretches_are_filled_lighter_than_discharging_ones() {
        let mut points = day(41, |_| Some(0.8));
        for p in points.iter_mut().filter(|p| p.at > 0.5) {
            p.lighter = true;
        }
        let plan = plan(&points, 400.0, 96.0);
        assert!(plan.fills.iter().any(|(l, _)| *l) && plan.fills.iter().any(|(l, _)| !*l));
        let pixels = ink(chart(points), 400, 130);
        let w = pixels.width() as usize;
        let under = |x: f32| pixels.data()[(((80.0 * SCALE) as usize) * w + (x * SCALE) as usize) * 4..][..3].to_vec();
        let (falling, held) = (under(100.0), under(300.0));
        assert_ne!(falling, held);
        assert!(held[0] > falling[0], "the held stretch is not the lighter: {falling:?} against {held:?}");
    }

    /// The line is the text colour, never the accent.
    #[test]
    fn the_line_is_the_text_colour_and_never_the_accent() {
        let plan_points = day(41, |_| Some(0.5));
        let pixels = ink(chart(plan_points), 400, 130);
        let w = pixels.width() as usize;
        let mid = (48.0 * SCALE) as usize;
        let brightest = (mid.saturating_sub(3)..mid + 3)
            .map(|y| pixels.data()[(y * w + (200.0 * SCALE) as usize) * 4..][..3].to_vec())
            .max_by_key(|p| p.iter().map(|c| *c as u32).sum::<u32>())
            .unwrap();
        let t = theme::text();
        let want = [(t.b * 255.0) as i32, (t.g * 255.0) as i32, (t.r * 255.0) as i32];
        for (got, want) in brightest.iter().zip(want) {
            assert!((*got as i32 - want).abs() < 40, "the line is {brightest:?}, the text colour is {want:?}");
        }
    }

    /// Drawn off the origin: `iced_tiny_skia` 0.14.0 clipped away every
    /// canvas that was not at (0, 0). A chart inset from the corner shows
    /// that came back.
    #[test]
    fn a_chart_drawn_off_the_origin_still_draws() {
        let inset: Element<'static, ()> = iced::widget::container(chart(day(41, |_| Some(0.5))))
            .padding(iced::Padding { left: 60.0, top: 30.0, ..iced::Padding::ZERO })
            .into();
        let drawn = ink_box(&ink(inset, 460, 170)).expect("the chart vanished when drawn off the origin");
        assert!(drawn.x >= 59.0 && drawn.y >= 29.0, "ink at ({}, {})", drawn.x, drawn.y);
        assert!(drawn.width > 300.0, "only {} of the chart drew", drawn.width);
    }

    /// iced rebuilds the view on every message: a chart rebuilt from the
    /// same numbers keeps its geometry, and is rebuilt only when they change.
    #[test]
    fn the_geometry_is_not_rebuilt_for_unchanged_data() {
        let size = Size::new(400.0, 130.0);
        let mut renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, Pixels(16.0)));
        let style = iced::advanced::renderer::Style { text_color: Color::WHITE };
        let mut cache = UiCache::default();
        BUILDS.with(|n| n.set(0));
        let mut frame = |points: Vec<LevelPoint>, cache: UiCache| {
            let mut ui = UserInterface::build(chart(points), size, cache, &mut renderer);
            ui.draw(&mut renderer, &iced::Theme::Dark, &style, mouse::Cursor::Unavailable);
            ui.draw(&mut renderer, &iced::Theme::Dark, &style, mouse::Cursor::Unavailable);
            ui.into_cache()
        };
        let same = || day(100, |at| Some(0.2 + 0.5 * at));
        cache = frame(same(), cache);
        assert_eq!(BUILDS.with(Cell::get), 1, "two draws of one chart built twice");
        cache = frame(same(), cache);
        assert_eq!(BUILDS.with(Cell::get), 1, "a new view of unchanged data rebuilt the geometry");
        let _ = frame(day(100, |at| Some(0.6 - 0.5 * at)), cache);
        assert_eq!(BUILDS.with(Cell::get), 2, "changed data was not rebuilt");
    }

    /// The hours under the plot grow with the text scale, and the plot with it.
    #[test]
    fn the_chart_respects_the_text_scale() {
        let tall = |s: f32| {
            let mut e: Element<'static, ()> = level_chart(Vec::new(), vec![(0.0, "x".into())], 96.0, FontScale(s));
            measure(&mut e, 400.0).height
        };
        assert!((tall(1.25) - tall(1.0) * 1.25).abs() < 0.01);
        assert!((tall(1.0) - (96.0 + 8.0 + 15.6)).abs() < 0.01);
    }
}
