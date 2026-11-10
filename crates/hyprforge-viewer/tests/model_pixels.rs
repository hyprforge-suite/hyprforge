//! The model pane, drawn and read back — see `film_pixels.rs` for why
//! this asks the harness for wgpu, and what happens with no adapter.

use hyprforge_mesh::style::{DrawMode, Projection};
use hyprforge_ui::theme::FontScale;
use hyprforge_viewer::model::Style;
use hyprforge_viewer::model_pane::{Loaded, ModelPane};
use iced::{Color, Element, Size, Theme};
use std::sync::Arc;

/// Not black, not a grey: a backdrop no other part of the scene could
/// produce by accident.
const BACKDROP: [u8; 3] = [40, 30, 90];

/// A unit cube, as ASCII STL, two triangles a face.
fn cube_stl() -> String {
    let v = |x: i32, y: i32, z: i32| format!("vertex {x} {y} {z}");
    let mut out = String::from("solid cube\n");
    let faces: [[(i32, i32, i32); 4]; 6] = [
        [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)],
        [(0, 0, 1), (0, 1, 1), (1, 1, 1), (1, 0, 1)],
        [(0, 0, 0), (0, 0, 1), (1, 0, 1), (1, 0, 0)],
        [(0, 1, 0), (1, 1, 0), (1, 1, 1), (0, 1, 1)],
        [(0, 0, 0), (0, 1, 0), (0, 1, 1), (0, 0, 1)],
        [(1, 0, 0), (1, 0, 1), (1, 1, 1), (1, 1, 0)],
    ];
    for [a, b, c, d] in faces {
        for tri in [[a, b, c], [a, c, d]] {
            out.push_str("facet normal 0 0 0\nouter loop\n");
            for (x, y, z) in tri {
                out.push_str(&v(x, y, z));
                out.push('\n');
            }
            out.push_str("endloop\nendfacet\n");
        }
    }
    out.push_str("endsolid cube\n");
    out
}

#[test]
fn a_model_is_drawn_in_the_middle_of_the_themes_backdrop() {
    // SAFETY: this binary holds one test; nothing else reads the env.
    unsafe { std::env::set_var("ICED_TEST_BACKEND", "wgpu") };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cube.stl");
    std::fs::write(&path, cube_stl()).unwrap();
    let (mesh, _) = hyprforge_mesh::load(&path, true).unwrap();
    let loaded = Loaded { mesh: Arc::new(mesh), warning: None, modified: None, bytes: None };
    let pane = ModelPane::new(path.clone(), &loaded, 1, Projection::Perspective);
    let size = Size::new(96.0, 96.0);
    let style = Style {
        draw_mode: DrawMode::Shaded,
        axes: false,
        backdrop: Color::from_rgb8(BACKDROP[0], BACKDROP[1], BACKDROP[2]),
    };
    let view: Element<'_, _> = pane.view(size, style, FontScale(1.0));
    let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), size, view);
    let snapshot = match sim.snapshot(&Theme::Dark) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("HYPRFORGE-SKIP: no wgpu adapter to draw a shader with ({e})");
            return;
        }
    };
    assert!(snapshot.matches_image(dir.path().join("model.png")).unwrap());
    let Some(png) = std::fs::read_dir(dir.path()).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "png")) else {
        panic!("the harness wrote no picture");
    };
    let name = png.file_name().unwrap().to_string_lossy().to_string();
    if !name.contains("wgpu") {
        eprintln!("HYPRFORGE-SKIP: the harness drew with {name}, not wgpu, so the shader was never run");
        return;
    }
    let image = image::open(&png).unwrap().to_rgba8();
    let at = |fx: f32, fy: f32| {
        let p = image.get_pixel((image.width() as f32 * fx) as u32, (image.height() as f32 * fy) as u32).0;
        [p[0], p[1], p[2]]
    };
    let close = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 2);
    // The backdrop is the theme's colour exactly — the "do these look the
    // same" question CLAUDE.md settles by pixel, not by reading the code.
    let corner = at(0.03, 0.03);
    assert!(close(corner, BACKDROP), "the corner drew {corner:?}, the backdrop is {BACKDROP:?} ({name})");
    // A model fitted to the pane covers its middle.
    let middle = at(0.5, 0.5);
    assert!(!close(middle, BACKDROP), "nothing was drawn in the middle: {middle:?} ({name})");
}
