//! `RenderList.transparentDoublePass` (#329), over one frame of the scene in
//! `tools/dump-pages/transmission_double_pass.html`: six `DoubleSide` spheres
//! with `transmission: 1` and `thickness: 0` on white, a far orange one and a
//! near blue one overlapping on the left, a blue one inside an orange one in
//! the middle, and the left pair again with `transparent: false` on the right.
//!
//! three draws every back face before any front face. At `thickness: 0` a
//! fragment samples the transmission copy at its own pixel and multiplies it
//! by the material colour, so a front face over its own back face shows the
//! colour squared, and the orange face in the middle, in front of the blue
//! sphere's back face, shows orange times blue. The expected colours are
//! those products, scaled by one `(1 - F)²` per region; the regions are
//! points on the spheres projected through the camera. three's dump of the
//! page passes the same check at 800×500.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::geometries::sphere_geometry;
use three_rs::materials::Side;
use three_rs::math::ColorSpace;
use three_rs::objects::Background;
use three_rs::{
    AmbientLight, Color, Mesh, MeshPhysicalNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene, Vector3,
};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 500;

const ORANGE: [f64; 3] = [1.0, 0.5, 0.25];
const BLUE: [f64; 3] = [0.25, 0.5, 1.0];

/// `(colour, radius, centre, transparent)`, in the page's order.
const SPHERES: [([f64; 3], f64, [f64; 3], bool); 6] = [
    (ORANGE, 0.9, [-3.3, 0.3, -1.0], true),
    (BLUE, 0.65, [-2.1, -0.3, 1.0], true),
    (ORANGE, 1.2, [0.0, 0.0, -0.6], true),
    (BLUE, 0.5, [0.3, 0.0, -0.2], true),
    (ORANGE, 0.9, [3.3, 0.3, -1.1], false),
    (BLUE, 0.65, [2.1, -0.3, 0.9], false),
];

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

#[test]
fn transmissive_double_side_draws_every_back_face_first() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(WIDTH as f64, HEIGHT as f64);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0xffffff)));
    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 1.0));
    for (rgb, radius, [x, y, z], transparent) in SPHERES {
        let mut material =
            MeshPhysicalNodeMaterial::physical(Color::new(rgb[0], rgb[1], rgb[2]), 0.0, 0.0);
        material.transmission = 1.0;
        material.side = Side::Double;
        material.transparent = transparent;
        let mesh = Mesh::new(Rc::new(sphere_geometry(radius, 64, 32)), material);
        mesh.borrow_mut().position.set(x, y, z);
        scene.add(&mesh);
    }
    let mut camera = PerspectiveCamera::new(30.0, WIDTH as f64 / HEIGHT as f64, 1.0, 30.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);
    camera.update_matrix_world();

    renderer.render(&scene, &mut camera);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (WIDTH, HEIGHT));
    assert_eq!(&pixels[..3], &[255, 255, 255], "the background is white");

    // (region, sphere, point on its front as (u, v) of the radius, expected).
    let (orange2, blue2) = (product(ORANGE, ORANGE), product(BLUE, BLUE));
    let regions = [
        ("left: far sphere alone", 0, (-0.5, 0.35), orange2),
        ("left: near over far", 1, (-0.44, 0.4), blue2),
        ("left: near sphere alone", 1, (0.4, -0.35), blue2),
        ("middle: outer ring", 2, (-0.6, 0.0), orange2),
        ("middle: inner sphere", 3, (0.0, 0.0), product(ORANGE, BLUE)),
        ("right (opaque): far sphere alone", 4, (0.5, 0.35), orange2),
        ("right (opaque): near over far", 5, (0.44, 0.4), blue2),
        ("right (opaque): near sphere alone", 5, (-0.4, -0.35), blue2),
    ];
    let mut failures = Vec::new();
    for (name, sphere, (u, v), want) in regions {
        let (_, radius, [x, y, z], _) = SPHERES[sphere];
        let w = (1.0f64 - u * u - v * v).sqrt();
        let mut ndc = Vector3::new(x + radius * u, y + radius * v, z + radius * w);
        ndc.project(&camera);
        let px = ((ndc.x + 1.0) / 2.0 * WIDTH as f64 - 0.5).round() as i64;
        let py = ((1.0 - ndc.y) / 2.0 * HEIGHT as f64 - 0.5).round() as i64;
        let got = patch(&pixels, px, py);
        // The least-squares scale of `want` onto `got`: (1 - F)² ≈ 0.9.
        let dot = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
        let k = dot(got, want) / dot(want, want);
        let err = (0..3)
            .map(|i| (got[i] - k * want[i]).abs())
            .fold(0.0, f64::max);
        let line = format!(
            "{name} at ({px}, {py}): linear ({:.3}, {:.3}, {:.3}), \
             want k·({:.4}, {:.4}, {:.4}), k {k:.3}, off by {err:.4}",
            got[0], got[1], got[2], want[0], want[1], want[2],
        );
        println!("{line}");
        if !(0.75..=1.0).contains(&k) || err > 0.03 {
            failures.push(line);
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
