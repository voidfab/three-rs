//! Port of `three.js/examples/webgpu_textures_2d-array.html`, calling the
//! three-rs API in the same order the page's `init()` / `render()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and `performance.now()` is pinned
//! to 0.
//!
//! # What this page is
//!
//! `textures/3d/head256x256x109.zip` holds one raw 8-bit volume, 256 x 256 x
//! 109, which the page unpacks with fflate's `unzipSync`
//! ([`unzip_sync`]) into a `RedFormat` `DataArrayTexture`
//! ([`Texture::data_array_r8`]). The plane's colour is one layer of it,
//! `texture( map, coord ).depth( oscLayers ).r`, remapped from `[ 0, 1 ]` to
//! `[ -0.1, 1.8 ]` to lift the slice out of the dark.
//!
//! `DataArrayTexture` defaults to `NearestFilter` on both sides, which three's
//! `isUnfilterable()` reads as "no sampler": the slice is a `textureLoad` of a
//! `texture_2d_array<f32>` at the texel under the uv, the layer an `i32` of
//! the float `oscLayers`.
//!
//! The layer walks the volume on `oscTriangle( time * 0.5 )`. With the clock
//! pinned to 0 the triangle wave is at 0, so `oscLayers` is `0.5 * 109 =
//! 54.5` and the graded frame shows layer 54, the middle of the head.
//!
//! `FileLoader.load()` is asynchronous on the page, but the harness only fires
//! its RAF once the network is idle, so the mesh is always in the scene for
//! the graded frame; here the archive is read synchronously.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::unzip_sync;
use three_rs::nodes::tsl::{osc_triangle, texture_array, time, uv};
use three_rs::{
    plane_geometry, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer, RendererParameters,
    Scene, Texture,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

const PLANE_WIDTH: f64 = 50.0;
const PLANE_HEIGHT: f64 = 50.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
}

pub fn init() -> App {
    let camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 2000.0);
    camera.node.borrow_mut().position.z = 70.0;

    let scene = Scene::new();

    // width 256, height 256, depth 109, 8-bit, zip archived raw data

    // `new THREE.FileLoader().setResponseType( 'arraybuffer' ).load( … )`: the
    // bytes whole, through the loaders' seam (so the browser shell preloads them).
    let data = three_rs::io::read(&examples_dir().join("textures/3d/head256x256x109.zip"))
        .expect("three-rs: textures/3d/head256x256x109.zip in the three.js checkout");
    let zip = unzip_sync(&data).expect("three-rs: the head volume is a zip archive");
    let array = &zip["head256x256x109"];

    let map = Texture::data_array_r8(256, 256, 109, array);
    let depth = f64::from(map.borrow().depth);

    let coord = uv().flip_y(); // flip y

    let osc_layers = osc_triangle(time().mul(0.5)); // [ /\/ ] triangle osc animation
    let osc_layers = osc_layers.add(1.0).mul(0.5); // convert osc range of [ -1, 1 ] to [ 0, 1 ]
    let osc_layers = osc_layers.mul(depth); // scale osc range to texture depth

    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(
        texture_array(&map, coord, osc_layers)
            .x()
            .remap(0.0, 1.0, -0.1, 1.8),
    ); // remap to make it more visible

    let geometry = Rc::new(plane_geometry(PLANE_WIDTH, PLANE_HEIGHT, 1, 1));

    let mesh = Mesh::new(geometry, material);

    scene.add(&mesh);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    App {
        renderer,
        scene,
        camera,
    }
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer. `None` here:
/// the page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once, for a host delivering pointer events.
/// `None` here: the page creates no controls.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so that the frame this writes is the frame the rung
    // grades no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_textures_2d-array.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
