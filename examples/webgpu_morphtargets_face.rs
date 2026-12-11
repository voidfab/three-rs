//! Port of `three.js/examples/webgpu_morphtargets_face.html`, calling the
//! three-rs API in the same order the page's `init()` does.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! `facecap.glb`: a face captured with 52 ARKit blend shapes, its textures in
//! KTX2 (`KHR_texture_basisu`) and its buffers `EXT_meshopt_compression`,
//! played by an `AnimationMixer` from a `Timer` and lit by a `RoomEnvironment`
//! PMREM, through `ACESFilmicToneMapping` with MSAA.
//!
//! **The graded pose is the clip's first keyframe.** The harness pins the
//! clock, so the timer's first delta is 0 and `mixer.update( 0 )` applies the
//! clip at time 0: the morph influences of the first frame of the capture.
//!
//! **The graded camera is the constructor's.** `new OrbitControls()` ends in
//! `this.update()`, at its defaults (target the origin, no damping), which
//! turns the camera at `( -1.8, 0.8, 3 )` to the origin. The page then sets
//! the target and the limits but renders *before* its `controls.update()`,
//! so the first frame is drawn from that first look. The port's
//! `OrbitControls::new` leaves the update to its caller, so [`init`] makes
//! it right after.
//!
//! Differences from the page: the model loads synchronously (three's grader
//! fires its one `requestAnimationFrame` after the network is idle, so the
//! page's first frame has it too), and the inspector's morph-target sliders
//! are not ported (they are the head mesh's `morphTargetInfluences`).

use three_rs::addons::controls::OrbitControls;
use three_rs::animation::{AnimationMixer, SceneResolver};
use three_rs::loaders::{GltfLoader, Ktx2Loader};
use three_rs::materials::ToneMapping;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::objects::Background;
use three_rs::{
    Color, PerspectiveCamera, Renderer, RendererParameters, RoomEnvironment, Scene, Timer,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// The page's `mixer`.
    pub mixer: AnimationMixer,
    /// The page's `timer`.
    pub timer: Timer,
}

pub fn init() -> App {
    // `const timer = new THREE.Timer(); timer.connect( document );`
    let timer = Timer::new();

    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 20.0);
    camera.node.borrow_mut().position.set(-1.8, 0.8, 3.0);

    let mut scene = Scene::new();

    // `new THREE.WebGPURenderer( { antialias: true } )`, ACES Filmic.
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    // `pmremGenerator.fromScene( new RoomEnvironment(), 0.04 )`.
    let mut room = RoomEnvironment::new();
    let environment = PmremEnvironment::from_scene(&mut renderer, &mut room, 0.04).unwrap();

    scene.background = Some(Background::Color(Color::from_hex(0x666666)));
    scene.environment = Some(environment.handle());

    // `new GLTFLoader().setKTX2Loader( ktx2Loader ).setMeshoptDecoder(
    // MeshoptDecoder ).load( 'models/gltf/facecap.glb', … )`: the loader
    // decodes `EXT_meshopt_compression` itself.
    let ktx2_loader = Ktx2Loader::new().detect_support(&renderer);
    let gltf =
        GltfLoader::load_with_ktx2(examples_dir().join("models/gltf/facecap.glb"), &ktx2_loader)
            .expect("facecap.glb");

    // `const mesh = gltf.scene.children[ 0 ]; scene.add( mesh );` — the add
    // takes the mesh out of `gltf.scene`.
    let mesh = gltf.scene.borrow().children[0].clone();
    scene.add(&mesh);

    // `mixer = new THREE.AnimationMixer( mesh );
    // mixer.clipAction( gltf.animations[ 0 ] ).play();` — the mixer's root is
    // the mesh, with each primitive's `morphTargetInfluences` beside it.
    let mut resolver = SceneResolver::new(mesh.clone());
    for primitive in &gltf.primitives {
        resolver.add_morph_target_influences(
            &primitive.node,
            primitive.morph_target_influences.clone(),
        );
    }
    let mut mixer = AnimationMixer::new(Box::new(resolver));
    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);

    // `new OrbitControls( camera, renderer.domElement )` and the update its
    // constructor ends in (see the module docs), then the page's settings.
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.update(&mut camera, None);
    controls.enable_damping = true;
    controls.min_distance = 2.5;
    controls.max_distance = 5.0;
    controls.min_azimuth_angle = -std::f64::consts::PI / 2.0;
    controls.max_azimuth_angle = std::f64::consts::PI / 2.0;
    controls.max_polar_angle = std::f64::consts::PI / 1.8;
    controls.target.set(0.0, 0.15, -0.2);

    App {
        renderer,
        scene,
        camera,
        controls,
        mixer,
        timer,
    }
}

/// The page's `animate()`: the timer, the mixer, one render, then
/// `controls.update()` (after the render, as the page has it).
pub fn animate(app: &mut App) {
    app.timer.update();
    let delta = app.timer.get_delta();
    app.mixer.update(delta);

    app.renderer.render(&app.scene, &mut app.camera);

    app.controls.update(&mut app.camera, None);
}

/// The page's resize listener.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs.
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
        .unwrap_or_else(|| "target/webgpu_morphtargets_face.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
