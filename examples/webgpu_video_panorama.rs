//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_video_panorama.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! A 360° video (`textures/pano.mp4`, read from the three.js checkout at
//! run time, never committed) as a [`VideoTexture`] on the inside of a
//! sphere (`SphereGeometry( 5, 60, 40 )` mirrored in x so its faces point
//! in), `MeshBasicMaterial`, and the camera half a unit from the centre
//! looking at it by a longitude and latitude the pointer drags. The page
//! offers `pano.webm` (VP8) first and `pano.mp4` (H.264) second; Chrome
//! plays the WebM, the Mac's decoder reads the MP4, and both are the same
//! footage frame for frame (the first frames of the two differ by under
//! 0.1% of pixels at three's threshold).
//!
//! The video: `video.play()` with no seek, so three's
//! `deterministic-injection.js` holds the element at time 0 (playback rate
//! 0, paused once `play()` settles) and its grader waits for that first
//! frame. Here the element ([`Video`]) plays by the page clock, pinned at 0
//! under the harness. With no pointer, `lon` and `lat` stay 0 and the camera
//! sits at `( 0.5, 0, 0 )`.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::sphere_geometry;
use three_rs::math::Vector3;
use three_rs::video::Video;
use three_rs::{
    ColorSpace, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer, RendererParameters,
    Scene, VideoTexture,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `distance`.
const DISTANCE: f64 = 0.5;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// `texture`, over the page's `<video>`.
    pub texture: VideoTexture,
    /// `lon`, `lat`, degrees: what the pointer drags.
    pub lon: f64,
    pub lat: f64,
}

pub fn init() -> App {
    // `new THREE.PerspectiveCamera( 75, aspect, .25, 10 )`.
    let camera = PerspectiveCamera::new(75.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 10.0);

    let scene = Scene::new();

    // `new THREE.SphereGeometry( 5, 60, 40 )`, `geometry.scale( - 1, 1, 1 )`.
    let mut geometry = sphere_geometry(5.0, 60, 40);
    geometry.scale(-1.0, 1.0, 1.0);

    // `video.play()`: the element is `loop muted`.
    let mut video = Video::open(examples_dir().join("textures/pano.mp4"))
        .expect("textures/pano.mp4 (AVFoundation)");
    video.looping = true;
    video.play();

    // `new THREE.VideoTexture( video )`, `colorSpace = SRGBColorSpace`.
    let texture = VideoTexture::new(video).expect("the panorama's first frame");
    texture.texture().set_color_space(ColorSpace::Srgb);
    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(texture.texture());

    let mesh = Mesh::new(Rc::new(geometry), material);
    scene.add(&mesh);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    App {
        renderer,
        scene,
        camera,
        texture,
        lon: 0.0,
        lat: 0.0,
    }
}

/// The page's `animate()`: its `update()`, after the video's frame callback
/// (`requestVideoFrameCallback` setting `needsUpdate`).
pub fn animate(app: &mut App) {
    app.texture.update().expect("the panorama decodes");

    app.lat = app.lat.clamp(-85.0, 85.0);
    let phi = (90.0 - app.lat).to_radians();
    let theta = app.lon.to_radians();

    {
        let mut node = app.camera.node.borrow_mut();
        node.position.x = DISTANCE * phi.sin() * theta.cos();
        node.position.y = DISTANCE * phi.cos();
        node.position.z = DISTANCE * phi.sin() * theta.sin();
    }
    app.camera.look_at(&Vector3::new(0.0, 0.0, 0.0));

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The page drags `lon` / `lat` by hand, not with three's controls.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// No controls, so nothing for a host's pointer.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_video_panorama.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
