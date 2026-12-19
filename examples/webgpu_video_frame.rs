//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_video_frame.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! WebCodecs by hand: `MP4Demuxer` reads `textures/sintel.mp4` (from the
//! three.js checkout at run time, never committed) into encoded chunks, a
//! `VideoDecoder` decodes them, and its `output` callback hands each
//! `VideoFrame` to a [`VideoFrameTexture`] (`setFrame( frame )`) on a unit
//! plane one unit in front of a 75° camera. When the demuxer has read the
//! whole file the page flushes the decoder, closes it, and removes the plane.
//!
//! Here the demuxer and decoder are the Mac's own
//! ([`three_rs::video`], AVFoundation), and each decoded [`VideoFrame`] is
//! handed to the texture the same way. three's texture takes its size from
//! its first frame; one here is made at the size the decoder reports
//! (WebCodecs' `codedWidth` / `codedHeight`), black until a frame arrives.
//!
//! # The graded frame
//!
//! In a browser the decoder runs as fast as it can, so by the time three's
//! grader draws its one frame every frame has been decoded, the decoder
//! flushed and the plane removed: three's reference is black. The page is
//! graded in the local column instead, against three's frame taken with the
//! decoder's output held at [`HELD_AT`] s (`tools/dump-webgpu.mjs
//! --video-frame-at 3`: frames after it are closed unseen and the flush
//! never settles, so the plane stays with the trailer at 3 s on it, the same
//! frame `webgpu_materials_video` seeks to). The port hands the texture every
//! frame up to [`HELD_AT`] plus the page clock, which the harness pins at 0;
//! running, it plays on from there at the clock's rate (where three's page
//! plays at the decoder's) and removes the plane after the last frame, as
//! three's does after its flush.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::plane_geometry;
use three_rs::video::{self, PixelLayout, VideoDecoder};
use three_rs::{
    ColorSpace, Mesh, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera, Renderer,
    RendererParameters, Scene, VideoFrameTexture,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The stream time, s, the graded frame holds the decoder's output at: three's
/// frame is taken with `tools/dump-webgpu.mjs --video-frame-at 3`.
pub const HELD_AT: f64 = 3.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// `videoTexture`.
    pub texture: VideoFrameTexture,
    /// The demuxer and decoder, until the last frame is out.
    pub decoder: Option<Box<dyn VideoDecoder>>,
    /// A frame decoded and not yet due.
    pending: Option<video::VideoFrame>,
    /// The page clock when the page began, ms.
    start: f64,
    pub mesh: ObjectRef,
}

pub fn init() -> App {
    // `new THREE.PerspectiveCamera( 75, aspect, .25, 10 )`, at ( 0, 0, 1 ).
    let camera = PerspectiveCamera::new(75.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 10.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 1.0);

    let scene = Scene::new();

    let geometry = plane_geometry(1.0, 1.0, 1, 1);

    // `new MP4Demuxer( './textures/sintel.mp4', … )` feeding `new
    // VideoDecoder( { output } )`, configured from the demuxer's `onConfig`.
    let decoder = video::open(
        examples_dir().join("textures/sintel.mp4"),
        PixelLayout::Rgba8,
    )
    .expect("textures/sintel.mp4 (AVFoundation)");
    let info = decoder.info();

    // `new THREE.VideoFrameTexture()`, `colorSpace = SRGBColorSpace`.
    let texture = VideoFrameTexture::new(info.width, info.height);
    texture.texture().set_color_space(ColorSpace::Srgb);

    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(texture.texture());
    let mesh = Mesh::new(Rc::new(geometry), material);
    scene.add(&mesh);

    let renderer = {
        let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
        renderer.set_pixel_ratio(DPR);
        renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
        renderer
    };

    let mut app = App {
        renderer,
        scene,
        camera,
        texture,
        decoder: Some(decoder),
        pending: None,
        start: three_rs::utils::now_ms(),
        mesh,
    };
    deliver(&mut app);
    app
}

/// The decoder's `output( frame )`: every frame due by now handed to the
/// texture in order (`videoTexture.setFrame( frame )`, the previous frame
/// closed), and after the last, the page's flush: the decoder closed and the
/// plane removed.
fn deliver(app: &mut App) {
    let due = HELD_AT + (three_rs::utils::now_ms() - app.start) / 1000.0;
    loop {
        if app.pending.is_none() {
            let Some(decoder) = app.decoder.as_mut() else {
                return;
            };
            match decoder.next_frame().expect("sintel.mp4 decodes") {
                Some(frame) => app.pending = Some(frame),
                None => {
                    // `decoder.flush().then( … decoder.close(); … scene.remove( mesh ) )`
                    app.decoder = None;
                    app.scene.remove(&app.mesh);
                    return;
                }
            }
        }
        let frame = app.pending.take().expect("a frame decoded above");
        if frame.time > due + 1e-6 {
            app.pending = Some(frame);
            return;
        }
        app.texture.set_frame(&frame);
    }
}

/// The page's `animate()`, after the decoder's outputs since the last frame.
pub fn animate(app: &mut App) {
    deliver(app);
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The page has no controls.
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
        .unwrap_or_else(|| "target/webgpu_video_frame.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
