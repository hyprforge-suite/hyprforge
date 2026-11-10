//! The film pane, drawn and read back.
//!
//! A `shader` widget is drawn only by `iced_wgpu` — `iced_tiny_skia`, which
//! every other picture test here uses, leaves it blank — so this asks the
//! headless harness for wgpu. On a machine with no GPU wgpu can still find
//! a software adapter (Mesa's llvmpipe or lavapipe); with none at all the
//! test says so with HYPRFORGE-SKIP rather than passing on nothing.

use hyprforge_video::Frame;
use hyprforge_viewer::film::{next_serial, FilmProgram};
use iced::widget::shader;
use iced::{Element, Length, Size, Theme};
use std::sync::Arc;

const TOP_LEFT: [u8; 3] = [200, 60, 30];
const TOP_RIGHT: [u8; 3] = [40, 160, 90];
const BOTTOM_LEFT: [u8; 3] = [50, 70, 190];
const BOTTOM_RIGHT: [u8; 3] = [230, 210, 40];

fn quadrants(w: u32, h: u32) -> Frame {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let [r, g, b] = match (x < w / 2, y < h / 2) {
                (true, true) => TOP_LEFT,
                (false, true) => TOP_RIGHT,
                (true, false) => BOTTOM_LEFT,
                (false, false) => BOTTOM_RIGHT,
            };
            pixels.extend_from_slice(&[r, g, b, 255]);
        }
    }
    Frame { width: w, height: h, pixels }
}

#[test]
fn a_frame_reaches_the_screen_in_its_own_colours_and_orientation() {
    // SAFETY: this binary holds one test; nothing else reads the env.
    unsafe { std::env::set_var("ICED_TEST_BACKEND", "wgpu") };
    let program = FilmProgram { frame: Arc::new(quadrants(64, 64)), serial: next_serial(), backdrop: [0, 0, 0, 255] };
    let view: Element<'_, ()> = shader(program).width(Length::Fill).height(Length::Fill).into();
    let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), Size::new(64.0, 64.0), view);
    let snapshot = match sim.snapshot(&Theme::Dark) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("HYPRFORGE-SKIP: no wgpu adapter to draw a shader with ({e})");
            return;
        }
    };
    let dir = tempfile::tempdir().unwrap();
    assert!(snapshot.matches_image(dir.path().join("film.png")).unwrap());
    let Some(path) = std::fs::read_dir(dir.path()).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "png")) else {
        panic!("the harness wrote no picture");
    };
    let name = path.file_name().unwrap().to_string_lossy().to_string();
    if !name.contains("wgpu") {
        eprintln!("HYPRFORGE-SKIP: the harness drew with {name}, not wgpu, so the shader was never run");
        return;
    }
    let image = image::open(&path).unwrap().to_rgba8();
    let (w, h) = (image.width() as f32, image.height() as f32);
    let at = |fx: f32, fy: f32| {
        let p = image.get_pixel((w * fx) as u32, (h * fy) as u32).0;
        [p[0], p[1], p[2]]
    };
    let close = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 2);
    for (fx, fy, want) in [(0.25, 0.25, TOP_LEFT), (0.75, 0.25, TOP_RIGHT), (0.25, 0.75, BOTTOM_LEFT), (0.75, 0.75, BOTTOM_RIGHT)] {
        let got = at(fx, fy);
        assert!(close(got, want), "at ({fx}, {fy}): drew {got:?}, the frame holds {want:?} ({name})");
    }
}
