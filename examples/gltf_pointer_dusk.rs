//! Dusk, from the file: a stage that goes from day to night and back in eight
//! seconds, every change of light and colour a `KHR_animation_pointer`
//! channel in the glTF. It is not a port; three.js's page for the extension,
//! `webgl_loader_gltf_animation_pointer`, plays a remote model on WebGL, so
//! this is the fork's scene that shows it (the loader's tracks and what a
//! mixer does with them are checked against three's loader and the plugin
//! that page registers by `tests/gltf_animation_pointer.rs`).
//!
//! The file is `examples/gltf_pointer_dusk.gltf`, written by
//! `tools/gltf_pointer_dusk.mjs` (ours, no third-party data):
//!
//! * **The sky** is an unlit box round the stage whose base colour the file
//!   keys: day blue, dusk orange, night, dawn rose.
//! * **The sun** is a `KHR_lights_punctual` directional light whose colour,
//!   intensity and node rotation are keyed down to the horizon and back.
//! * **The lamps** come on at dusk, one a beat after the other: point light
//!   intensities, and their glass's `KHR_materials_emissive_strength`.
//! * **The banner** scrolls: its texture transform's offset is keyed.
//! * **The mist** rises at night: a blended plane's base colour alpha, which
//!   becomes its `opacity`.
//! * **The beacon** glows and turns glossy: `emissiveFactor` and
//!   `roughnessFactor`.
//! * **The lens** pushes in at night: the camera's `yfov`, which the page
//!   reads through `Gltf::animated_camera` each frame (three leaves
//!   `updateProjectionMatrix()` to the page as well).
//! * **The stars** come out at night, two groups of small unlit boxes by the
//!   sky's far wall, the second a little later and blinking once:
//!   `KHR_node_visibility` through `KHR_animation_pointer`, byte keys on STEP
//!   samplers (TRS46). The port hides and shows them; three with the plugin
//!   sets `visible` to 1 and 0 and would show them all day.
//!
//! The page itself keys nothing: it adds a dim constant fill light, plays the
//! clip and renders through the file's camera. Under the pinned clock (the
//! rung's frame, [`main`]) the frame is the clip's first: midday.

use three_rs::animation::AnimationMixer;
use three_rs::core::ObjectRef;
use three_rs::loaders::{Gltf, GltfCamera, GltfLoader};
use three_rs::Timer;
use three_rs::{
    Color, HemisphereLight, PerspectiveCamera, Renderer, RendererParameters, Scene, ToneMapping,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
pub const DPR: f64 = 1.0;

/// The scene, embedded so that a host building this page from a git
/// checkout or a browser bundle needs no file beside it.
const DUSK: &[u8] = include_bytes!("gltf_pointer_dusk.gltf");

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    /// The file's camera `Shot`, its `fov` refreshed from the clip each frame.
    pub camera: PerspectiveCamera,
    /// The loaded file: the clip writes its camera's values into it.
    pub gltf: Gltf,
    /// `Shot`'s node.
    pub shot: ObjectRef,
    pub mixer: AnimationMixer,
    pub timer: Timer,
}

pub fn init() -> App {
    let gltf = GltfLoader::parse(DUSK, std::path::PathBuf::new()).expect("gltf_pointer_dusk.gltf");

    let mut camera = match gltf.scene_cameras.first() {
        Some(GltfCamera::Perspective(camera)) => camera.clone(),
        _ => panic!("gltf_pointer_dusk.gltf: the shot is a perspective camera"),
    };
    let shot = camera.node.clone();
    camera.aspect = INNER_WIDTH / INNER_HEIGHT;
    camera.update_projection_matrix();

    let scene = Scene::new();
    let fill = HemisphereLight::new(Color::from_hex(0x8090b0), Color::from_hex(0x302018), 0.25);
    scene.add(&fill);
    scene.add(&gltf.scene);

    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let dusk = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(dusk);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    App {
        renderer,
        scene,
        camera,
        gltf,
        shot,
        mixer,
        timer: Timer::new(),
    }
}

/// The lens the clip left: its keyed `fov`, the canvas's aspect.
fn follow_lens(app: &mut App) {
    if let Some(GltfCamera::Perspective(animated)) = app.gltf.animated_camera(&app.shot) {
        if animated.fov != app.camera.fov {
            app.camera.fov = animated.fov;
            app.camera.update_projection_matrix();
        }
    }
}

/// One frame: the clip advances by the timer's delta, the lens follows it,
/// then the scene renders through the file's camera.
pub fn animate(app: &mut App) {
    app.timer.update();
    let delta = app.timer.get_delta();
    app.mixer.update(delta);
    follow_lens(app);
    app.renderer.render(&app.scene, &mut app.camera);
}

/// A resized canvas keeps the shot's framing: the aspect follows the canvas,
/// the field of view stays the clip's.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// No film path: the day turns on its own, so a film needs none (the pages
/// crate's `film` hook, false).
pub fn film(_app: &mut App, _delta: f64) -> bool {
    false
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/gltf_pointer_dusk.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
