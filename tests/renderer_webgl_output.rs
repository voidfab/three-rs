//! `Renderer::set_webgl_output`: a `webgl_*` page's canvas drawn the way
//! `WebGLRenderer` draws it with its default `outputBufferType`
//! (`UnsignedByteType`), tone mapped and encoded per fragment into an 8-bit
//! multisampled buffer, against three's own frames of
//! `tools/dump-pages/webgl_msaa_tone_mapped_edges.html` (TRS58).
//!
//! `webgl_loader_gltf_instancing` (584 of 100000) failed on its helmets, and
//! three's own `WebGPURenderer` misses that page's WebGL frame by 509. With
//! antialias off the two renderers are 2 apart (TRS58,
//! `tools/instancing_factor_compare.mjs`; removing the normal maps or the mip
//! chains moves nothing): the gap is where the MSAA resolve falls. WebGL
//! averages tone-mapped, sRGB-encoded samples; WebGPU averages linear samples
//! and tone maps the average. On an edge between a surface far past ACES's
//! shoulder and black, a pixel one sample in four covers is about a quarter
//! white in WebGL's frame and nearly white in WebGPU's.
//!
//! The page draws four rotated quads over black: unlit white at 8, orange
//! (4, 1, 0.25), white at 1, and grey at 0.18 under the first one's corner,
//! ACES at exposure 1, antialias, 800 x 500. The fixtures are the dump's
//! `actual_full.png` from the grader's three.js (5f610f51) on the M2 Max:
//! `webgl.png` with `--webgl` (Chrome, ANGLE Metal, antialias true) and
//! `webgpu.png` from `msaa_tone_mapped_edges_webgpu.html`, the same scene
//! drawn by `WebGPURenderer`. Three's two frames are 1571 pixels apart at
//! three's threshold (full size; 547 of 100000 at the grader's 400 x 250),
//! all on the edges, by up to 242 steps.
//!
//! Each frame is held to three's grade (`compare()` at threshold 0.1, under
//! 0.1% of the pixels), here at full size: the port without the flag to
//! three's WebGPU frame, and with the flag (and WebGL's raster convention,
//! as every `webgl_*` page sets it) to three's WebGL frame.
//!
//! One `#[test]`: each render builds its own device, and cargo runs test
//! functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::cameras::OrthographicCamera;
use three_rs::geometries::plane_geometry;
use three_rs::{
    Color, Mesh, MeshBasicNodeMaterial, Renderer, RendererParameters, Scene, ToneMapping,
};

const W: u32 = 800;
const H: u32 = 500;

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/renderer_webgl_output")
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
    let mut camera = OrthographicCamera::new(-4.0, 4.0, 2.5, -2.5, 0.1, 10.0);
    camera.object.position.z = 5.0;
    camera.update_matrix_world();

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    // colour, x, y, angle, size, z: the page's `quads`, in its order.
    let quads = [
        (Color::new(0.18, 0.18, 0.18), -1.6, -0.4, 0.0, 2.4, -0.1),
        (Color::new(8.0, 8.0, 8.0), -2.0, 0.3, 0.35, 2.0, 0.0),
        (Color::new(4.0, 1.0, 0.25), 0.6, 0.6, -0.5, 1.8, 0.0),
        (Color::new(1.0, 1.0, 1.0), 2.4, -0.9, 1.1, 1.5, 0.0),
    ];
    for (color, x, y, angle, size, z) in quads {
        let mut material = MeshBasicNodeMaterial::new();
        material.color = color;
        let mesh = Mesh::new(Rc::new(plane_geometry(size, size, 1, 1)), material);
        mesh.borrow_mut().position.set(x, y, z);
        mesh.borrow_mut().set_rotation(0.0, 0.0, angle);
        scene.add(&mesh);
    }

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).expect("a wgpu adapter");
    renderer.set_webgl_raster(webgl);
    renderer.set_webgl_output(webgl);
    assert_eq!(renderer.webgl_output(), webgl);
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(W), f64::from(H));
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 1.0;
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
fn webgl_output_tone_maps_each_sample_as_webgl_does() {
    let webgl = fixture("webgl.png");
    let webgpu = fixture("webgpu.png");
    // Three's grade: under 0.1% of the pixels.
    let limit = (W * H) as usize / 1000;

    let three = apart(&webgl, &webgpu);
    println!("three's WebGL frame against its WebGPU frame: {three:?}");

    let port = render(false);
    let webgpu_way = apart(&port, &webgpu);
    println!("port, no flag, against three's WebGPU frame: {webgpu_way:?}");
    println!(
        "port, no flag, against three's WebGL frame: {:?}",
        apart(&port, &webgl)
    );

    let port = render(true);
    let webgl_way = apart(&port, &webgl);
    println!("port, webgl_output, against three's WebGL frame: {webgl_way:?}");
    println!(
        "port, webgl_output, against three's WebGPU frame: {:?}",
        apart(&port, &webgpu)
    );

    assert!(
        webgpu_way.0 < limit,
        "without the flag the port draws three's WebGPU frame: {webgpu_way:?} (limit {limit})"
    );
    assert!(
        webgl_way.0 < limit,
        "with webgl_output the port draws three's WebGL frame: {webgl_way:?} (limit {limit})"
    );
}
