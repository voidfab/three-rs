//! Two overlapping glass panes (#329, upstream PR #389's case drawn with
//! planes): the far pane's back face is visible through the near pane.
//!
//! Each pane is a `DoubleSide` plane with `transmission: 1`, `roughness: 0`
//! and `thickness: 0`, so a fragment samples the transmission copy at its own
//! pixel and multiplies it by the material colour. The far pane is turned
//! half a turn about y, so the camera sees its back face; the near pane faces
//! the camera and covers part of it on screen.
//!
//! three's `_renderTransparents()` draws every `RenderList.transparentDoublePass`
//! item `BackSide` before the transparent list draws them `FrontSide`, so the
//! front-side copy the near pane samples already holds the far pane's back
//! face: where they overlap the near pane shows `near × far`. A port that
//! draws the far pane in one `DoubleSide` draw (the rule for glass with
//! `transparent = false` without the double pass) takes the front-side copy
//! before the far pane, and the overlap shows the near colour alone.
//!
//! The pair is drawn twice: `transparent = true`, then `transparent = false`
//! (the glass a glTF with no `alphaMode` gives). Expected colours are
//! products of the two linear colours, up to one scale per region (`(1 - F)²`
//! per face crossed), fitted by least squares as in `transmission_frames.rs`.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::materials::Side;
use three_rs::math::ColorSpace;
use three_rs::{
    AmbientLight, Color, Mesh, MeshPhysicalNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene, Vector3,
};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 200;

const ORANGE: [f64; 3] = [1.0, 0.5, 0.25];
const BLUE: [f64; 3] = [0.25, 0.5, 1.0];

/// The far pane: orange, three units by two, at `x = -0.6, z = -1`, its back
/// face to the camera.
const FAR: (f64, f64) = (-0.6, -1.0);
/// The near pane: blue, the same size, at `x = 0.6, z = 1`, facing the camera.
const NEAR: (f64, f64) = (0.6, 1.0);

fn product(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

/// The linear colour of a 7×7 block around `(x, y)` of the sRGB canvas.
fn patch(pixels: &[u8], x: i64, y: i64) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for yy in y - 3..=y + 3 {
        for xx in x - 3..=x + 3 {
            let i = 4 * (yy * WIDTH as i64 + xx) as usize;
            let mut c = Color::default();
            c.set_rgb(
                pixels[i] as f64 / 255.0,
                pixels[i + 1] as f64 / 255.0,
                pixels[i + 2] as f64 / 255.0,
                ColorSpace::Srgb,
            );
            for (s, v) in sum.iter_mut().zip([c.r, c.g, c.b]) {
                *s += v / 49.0;
            }
        }
    }
    sum
}

fn pane(rgb: [f64; 3], (x, z): (f64, f64), turned: bool, transparent: bool) -> three_rs::ObjectRef {
    let mut material =
        MeshPhysicalNodeMaterial::physical(Color::new(rgb[0], rgb[1], rgb[2]), 0.0, 0.0);
    material.transmission = 1.0;
    material.side = Side::Double;
    material.transparent = transparent;
    let mesh = Mesh::new(Rc::new(plane_geometry(3.0, 2.0, 1, 1)), material);
    {
        let mut node = mesh.borrow_mut();
        node.position.set(x, 0.0, z);
        if turned {
            node.set_rotation(0.0, std::f64::consts::PI, 0.0);
        }
    }
    mesh
}

#[test]
fn the_far_panes_back_face_shows_through_the_near_pane() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(WIDTH as f64, HEIGHT as f64);
    let mut camera = PerspectiveCamera::new(30.0, WIDTH as f64 / HEIGHT as f64, 1.0, 30.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);
    camera.update_matrix_world();

    // (region, a world point on the pane in front, expected). The overlap
    // point is on the near pane, on the ray through the far one.
    let regions = [
        ("far pane alone", [-1.6, 0.0, FAR.1], ORANGE),
        ("near pane alone", [1.4, 0.0, NEAR.1], BLUE),
        ("near over far", [-0.1, 0.0, NEAR.1], product(BLUE, ORANGE)),
    ];

    let mut failures = Vec::new();
    for transparent in [true, false] {
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0xffffff));
        // `NodeMaterial.setupLighting()` builds the lighting model, and with
        // it the transmission, only when the scene has a light.
        scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 1.0));
        scene.add(&pane(ORANGE, FAR, true, transparent));
        scene.add(&pane(BLUE, NEAR, false, transparent));

        renderer.render(&scene, &mut camera);
        let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
        assert_eq!((width, height), (WIDTH, HEIGHT));
        assert_eq!(&pixels[..3], &[255, 255, 255], "the background is white");

        for (name, [x, y, z], want) in regions {
            let mut ndc = Vector3::new(x, y, z);
            ndc.project(&camera);
            let px = ((ndc.x + 1.0) / 2.0 * WIDTH as f64 - 0.5).round() as i64;
            let py = ((1.0 - ndc.y) / 2.0 * HEIGHT as f64 - 0.5).round() as i64;
            let got = patch(&pixels, px, py);
            let dot = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
            let k = dot(got, want) / dot(want, want);
            let err = (0..3)
                .map(|i| (got[i] - k * want[i]).abs())
                .fold(0.0, f64::max);
            let line = format!(
                "transparent {transparent}, {name} at ({px}, {py}): linear ({:.3}, {:.3}, {:.3}), \
                 want k·({:.4}, {:.4}, {:.4}), k {k:.3}, off by {err:.4}",
                got[0], got[1], got[2], want[0], want[1], want[2],
            );
            println!("{line}");
            if !(0.7..=1.0).contains(&k) || err > 0.03 {
                failures.push(line);
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
