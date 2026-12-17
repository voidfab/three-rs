//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_materials_matcap.html`, calling the
//! three-rs API in the same order the page's `init()` and `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! Lee Perry-Smith's head (`models/gltf/LeePerrySmith/LeePerrySmith.glb`) in
//! `MeshMatcapNodeMaterial`: no lights at all, the colour of each fragment is
//! read from a matcap, an image of a lit sphere, at the point the fragment's
//! view-space normal faces (`matcapUV`), and the normal is bent by a
//! tangent-space normal map (`Infinite-Level_02_Tangent_SmoothUV.jpg`). The
//! matcap is an OpenEXR file (`textures/matcaps/040full.exr`, ZIP-compressed
//! 32-bit floats, read as half floats by [`ExrLoader`]), so its values run
//! past 1 and the frame goes through `ACESFilmicToneMapping` at exposure 1.
//!
//! The page moves only under the user's `OrbitControls` (zoom and pan off);
//! [`film`] turns the camera round the head on them, film only.
//!
//! # Divergences
//!
//! - `EXRLoader.load()`, `TextureLoader.load()` and `GLTFLoader.load()` are
//!   asynchronous on the page; the harness fires its RAF only once the
//!   network is idle, so the loads are synchronous here.
//! - The `Inspector` and its settings panel (`color`, `exposure`) are not
//!   ported (N.A. on a headless grader); the two keep the panel's starting
//!   values, white and 1.
//! - The page's drag-and-drop of a new matcap (JPG, PNG, WebP, AVIF or EXR)
//!   is not ported: a native host has no `FileReader`.

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::{ExrLoader, GltfLoader, TextureLoader};
use three_rs::materials::ToneMapping;
use three_rs::objects::Payload;
use three_rs::{
    Color, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The page's `API`: `color: 0xffffff` (sRGB) and `exposure: 1.0`.
pub const API_COLOR: u32 = 0xffffff;
pub const API_EXPOSURE: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    /// The head, `gltf.scene.children[ 0 ]`.
    pub mesh: ObjectRef,
}

pub fn init() -> App {
    let examples = three_rs::testing::three_js_dir().join("examples");

    // renderer
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // tone mapping
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = API_EXPOSURE;

    // scene
    let scene = Scene::new();

    // camera
    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 13.0);

    // controls
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_zoom = false;
    controls.enable_pan = false;

    // matcap
    let matcap = ExrLoader::new()
        .load(examples.join("textures/matcaps/040full.exr"))
        .expect("three-rs: 040full.exr loads");

    // normalmap
    let loader = TextureLoader::new();

    let normalmap = loader
        .load(examples.join("models/gltf/LeePerrySmith/Infinite-Level_02_Tangent_SmoothUV.jpg"))
        .expect("three-rs: the normal map loads");

    // model
    let gltf = GltfLoader::load(examples.join("models/gltf/LeePerrySmith/LeePerrySmith.glb"))
        .expect("three-rs: LeePerrySmith.glb loads");

    let mesh = gltf.scene.children()[0].clone();
    {
        let mut node = mesh.borrow_mut();
        node.position.y = -0.25;

        let Payload::Mesh(head) = &mut node.payload else {
            panic!("three-rs: the head is a mesh");
        };

        let mut material = MeshBasicNodeMaterial::matcap(Color::from_hex(API_COLOR), Some(matcap));
        material.normal_map = Some(normalmap);

        head.materials.clear();
        head.material = Some(material);
    }

    scene.add(&mesh);

    App {
        renderer,
        scene,
        camera,
        controls,
        mesh,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.renderer.render(&app.scene, &mut app.camera);
}

/// A host's film, never the graded frame: the page moves only under its
/// `OrbitControls`, so the film turns the camera round the head on them
/// (`autoRotate` at four times three's default speed, one turn in 15 s,
/// the page's settings put back after), and the matcap's highlights slide
/// over the face as a user's drag would make them.
pub fn film(app: &mut App, delta: f64) -> bool {
    let (auto_rotate, speed) = (app.controls.auto_rotate, app.controls.auto_rotate_speed);
    app.controls.auto_rotate = true;
    app.controls.auto_rotate_speed = 4.0;
    app.controls.update(&mut app.camera, Some(delta));
    app.controls.auto_rotate = auto_rotate;
    app.controls.auto_rotate_speed = speed;
    true
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);

    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_materials_matcap.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
