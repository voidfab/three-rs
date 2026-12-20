//! A normal map's derivative tangent frame under `Renderer::set_webgl_raster`,
//! against three's own frame of
//! `tools/dump-pages/webgl_normal_map_derivatives.html` (TRS58).
//!
//! Without a `tangent` attribute both of three's renderers build the tangent
//! frame from screen-space derivatives (`getTangentFrame()` in WebGL's
//! `normalmap_pars_fragment`, `TangentUtils.js` in TSL), and TSL's `dFdy()` is
//! WGSL's `- dpdy()`: WGSL's framebuffer `y` runs down, GLSL's up. Under the
//! raster flag the port draws the frame buffer target upside down, so in that
//! pass `dpdy` already runs up the canvas and the `-` turns it back down: both
//! frame vectors flip and the normal map's tilt points the other way. ANGLE
//! corrects `dFdy` for the flipped canvas it draws on Metal; the port's flipped
//! pass has to as well. `webgl_loader_gltf_instancing`'s helmets were 228 of
//! 100000 off three's frames with antialias off, and 2 with their normal maps
//! removed (TRS58, `tools/instancing_factor_compare.mjs`).
//!
//! The page draws three quads at three angles wearing a 1 x 1 normal map
//! tilted in both tangent directions (200, 90, 220) under
//! `MeshNormalMaterial`, no antialias, no tone mapping, 800 x 500. The fixture
//! is the dump's `actual_full.png` from the grader's three.js (5f610f51) on
//! the M2 Max with `--webgl` (Chrome, ANGLE Metal); its `WebGPURenderer` twin,
//! `normal_map_derivatives_webgpu.html`, draws the same frame to within one
//! step on any pixel. The port is held to it at three's grade (`compare()` at
//! threshold 0.1, under 0.1% of the pixels, at full size) drawn both ways:
//! WebGPU's raster, and WebGL's raster and output as a `webgl_*` page sets
//! them.
//!
//! One `#[test]`: each render builds its own device, and cargo runs test
//! functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::textures::Texture;
use three_rs::{
    Color, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer, RendererParameters, Scene,
};

const W: u32 = 800;
const H: u32 = 500;

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/renderer_webgl_derivatives")
        .join(name);
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!((info.width, info.height), (W, H), "{}", path.display());
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        other => panic!("{}: colour type {other:?}", path.display()),
    };
    buf[..info.buffer_size()]
        .chunks(channels)
        .flat_map(|p| [p[0], p[1], p[2], 255])
        .collect()
}

/// The page's frame drawn by the port, RGBA8, top row first.
fn render(webgl: bool) -> Vec<u8> {
    let mut camera = PerspectiveCamera::new(45.0, f64::from(W) / f64::from(H), 0.1, 10.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 4.0);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    let normal_map = Texture::data_rgba8(1, 1, vec![200, 90, 220, 255]);
    // x, y, then the rotation's x, y and z: the page's `quads`, in its order.
    let quads = [
        (-1.6, 0.2, -0.6, 0.5, 0.2),
        (0.0, -0.3, 0.4, -0.7, -0.3),
        (1.6, 0.3, 0.9, 0.2, 1.0),
    ];
    for (x, y, rx, ry, rz) in quads {
        let mut material = MeshBasicNodeMaterial::normal();
        material.normal_map = Some(normal_map.clone());
        let mesh = Mesh::new(Rc::new(plane_geometry(1.3, 1.3, 1, 1)), material);
        mesh.borrow_mut().position.set(x, y, 0.0);
        mesh.borrow_mut().set_rotation(rx, ry, rz);
        scene.add(&mesh);
    }

    let mut renderer = Renderer::new(RendererParameters::default()).expect("a wgpu adapter");
    renderer.set_webgl_raster(webgl);
    renderer.set_webgl_output(webgl);
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(W), f64::from(H));
    renderer.render(&scene, &mut camera);

    let (width, height, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
    assert_eq!((width, height), (W, H));
    pixels
}

/// Three's `Image.compare()` at threshold 0.1 (the squared RGB distance over
/// `3 * 255²` above `0.01`), the pixels more than 2 steps apart, and the
/// largest step.
fn apart(a: &[u8], b: &[u8]) -> (usize, usize, i32) {
    let (mut grade, mut over, mut max) = (0, 0, 0);
    for (p, q) in a.chunks(4).zip(b.chunks(4)) {
        let d: Vec<i32> = (0..3).map(|k| i32::from(p[k]) - i32::from(q[k])).collect();
        let squared: i32 = d.iter().map(|x| x * x).sum();
        if f64::from(squared) / (255.0 * 255.0 * 3.0) > 0.01 {
            grade += 1;
        }
        let step = d.iter().map(|x| x.abs()).max().unwrap();
        if step > 2 {
            over += 1;
        }
        max = max.max(step);
    }
    (grade, over, max)
}

#[test]
fn a_flipped_pass_keeps_the_derivative_tangent_frame() {
    let three = fixture("webgl.png");
    // Three's grade: under 0.1% of the pixels.
    let limit = (W * H) as usize / 1000;

    let webgpu_way = apart(&render(false), &three);
    println!("port, WebGPU's raster, against three's frame: {webgpu_way:?}");
    let webgl_way = apart(&render(true), &three);
    println!("port, WebGL's raster and output, against three's frame: {webgl_way:?}");

    assert!(
        webgpu_way.0 < limit,
        "the port's normal map under WebGPU's raster: {webgpu_way:?} (limit {limit})"
    );
    assert!(
        webgl_way.0 < limit,
        "the port's normal map drawn upside down under WebGL's raster: {webgl_way:?} (limit {limit})"
    );
}
