//! An authored glTF shot: a scene in which the camera, the lights, the grass
//! and the eased motion all come from the file, the way a DCC exports them.
//! It is not a port; three.js has no page for `GLTFLoader`'s cameras,
//! `KHR_lights_punctual` or `CUBICSPLINE` (they are checked against three's
//! own loader by `tests/gltf_extensions.rs`), so this is the scene that shows
//! them, with an `EXT_mesh_gpu_instancing` field of grass beside them.
//!
//! The file is `examples/gltf_authored_shot.gltf`, written by
//! `tools/gltf_authored_shot.mjs` (ours, no third-party data):
//!
//! * **The shot is the file's camera.** The page renders through
//!   `gltf.scene_cameras[0]`, the glTF camera `Shot`, whose node a
//!   `CUBICSPLINE` translation and rotation dolly across the stage. The page
//!   builds no camera of its own and moves none.
//! * **The light is the file's.** A warm spot light `Key` (range 20, cones
//!   0.25 / 0.55 rad), an orange point light in the lantern (range 8) and a
//!   cold directional `Moon`, all from `KHR_lights_punctual`; the page adds
//!   only a dim hemisphere fill so the shadowed sides are not black.
//! * **The grass is one instanced mesh.** `EXT_mesh_gpu_instancing` places,
//!   turns, sizes and tints (`_COLOR_0`) 90 tufts of one mesh: one
//!   `InstancedMesh`, one draw.
//! * **The ease is the file's.** The orange cube's hops are two keys apiece
//!   on the ground; the arcs are the keys' tangents, which only
//!   `GLTFCubicSplineInterpolant` reads.
//!
//! The clip runs 8 s and loops. Under the pinned clock (the rung's frame,
//! [`main`]) the frame is the clip's first: the shot at its first stop, the
//! cube on the ground.

use three_rs::animation::AnimationMixer;
use three_rs::loaders::{GltfCamera, GltfLoader};
use three_rs::Timer;
use three_rs::{
    Background, Color, Fog, HemisphereLight, PerspectiveCamera, Renderer, RendererParameters,
    Scene, ToneMapping,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
pub const DPR: f64 = 1.0;

/// The scene, embedded so that a host building this page from a git
/// checkout or a browser bundle needs no file beside it.
const SHOT: &[u8] = include_bytes!("gltf_authored_shot.gltf");

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    /// The file's camera `Shot`: its node is in `scene`, under the clip.
    pub camera: PerspectiveCamera,
    pub mixer: AnimationMixer,
    pub timer: Timer,
}

pub fn init() -> App {
    let gltf = GltfLoader::parse(SHOT, std::path::PathBuf::new()).expect("gltf_authored_shot.gltf");

    let mut camera = match gltf.scene_cameras.first() {
        Some(GltfCamera::Perspective(camera)) => camera.clone(),
        _ => panic!("gltf_authored_shot.gltf: the shot is a perspective camera"),
    };
    camera.aspect = INNER_WIDTH / INNER_HEIGHT;
    camera.update_projection_matrix();

    let mut scene = Scene::new();
    let night = Color::from_hex(0x10131c);
    scene.background = Some(Background::Color(night));
    scene.fog = Some(Fog::new(night, 9.0, 22.0).into());

    let fill = HemisphereLight::new(Color::from_hex(0x8090b0), Color::from_hex(0x302018), 0.35);
    scene.add(&fill);
    scene.add(&gltf.scene);

    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let take = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(take);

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
        mixer,
        timer: Timer::new(),
    }
}

/// One frame: the clip advances by the timer's delta, then the scene renders
/// through the file's camera.
pub fn animate(app: &mut App) {
    app.timer.update();
    let delta = app.timer.get_delta();
    app.mixer.update(delta);
    app.renderer.render(&app.scene, &mut app.camera);
}

/// A resized canvas keeps the shot's framing: the aspect follows the canvas,
/// the vertical field of view stays the file's.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// No film path: the shot moves on its own, so a film needs none (the
/// pages crate's `film` hook, false).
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
        .unwrap_or_else(|| "target/gltf_authored_shot.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
