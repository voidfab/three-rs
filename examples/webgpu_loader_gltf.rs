//! Port of `three.js/examples/webgpu_loader_gltf.html`, calling the three-rs
//! API in the same order the page's `init()` and its two nested loader
//! callbacks do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! The page draws from `Math.random()` not at all, and its `Timer` only feeds
//! an `AnimationMixer` that DamagedHelmet never creates (the model has no
//! animations), so the harness' pinned clock is never observed.
//!
//! # What this page is
//!
//! It is the shortest statement of the whole environment path: one UltraHDR
//! equirectangular map is both `scene.background` — converted to a 512² cube
//! and drawn as the skybox — and `scene.environment` — PMREM-filtered and used
//! as the indirect light of every material under the scene that carries no
//! `envMap` of its own. On top of that sits one glTF model with five maps.
//!
//! Three things are easy to lose:
//!
//! * **`scene.environment` is a scene field, not a per-material one.** The
//!   helmet's material has no `envMap`, so `NodeMaterial.setupEnvironment()`
//!   falls back to `scene.environmentNode`. The port grew
//!   [`Scene::environment`] for this page; `docs/nodes.md` §23 says why, and
//!   why `webgpu_postprocessing_bloom_emissive` still puts the handle on the
//!   materials by hand.
//! * **`scene.backgroundBlurriness` / `backgroundIntensity` are GUI knobs at
//!   their defaults.** The page adds `backgroundBlurriness` to the inspector
//!   panel; the graded frame is the untouched 0, with intensity 1. The skybox
//!   is the sharp cube, not a blurred PMREM read.
//! * **`fitCameraToSelection()` throws the page's own camera away.** The
//!   `camera.position.set( - 1.8, 0.6, 2.7 )` in `init()` survives only as the
//!   *direction* the helper keeps; the distance, the target, `near` and `far`
//!   are all recomputed from the model's bounding box once it has loaded. The
//!   function is transcribed below line for line. Its fit distance is
//!   `maxSize / ( 2 * tan( PI * fov / 360 ) )`, the half-angle tangent, since
//!   three.js 2f80402; before that the page wrote `atan` there.
//!
//! # The model
//!
//! The page fetches Khronos' `model-index.json` and loads `DamagedHelmet` from
//! `glTF-Sample-Assets/…/glTF-Binary/DamagedHelmet.glb` over the network. That
//! GLB and the `DamagedHelmet.gltf` the three.js checkout ships under
//! `examples/models/gltf/` are the same asset: same node rotation, same
//! `Material_MR`, and the five embedded JPEGs are byte-for-byte the five files
//! beside the `.gltf` (checked by MD5 — `docs/webgpu_loader_gltf-progress.md`).
//! This port loads the local copy, so the example needs no network.
//!
//! # The load
//!
//! The page's `loader.load( url, async function ( gltf ) { … } )` returns at
//! once and the page draws its environment while the model streams in; the
//! callback adds the model and fits the camera when it lands. The port does
//! the same through `GltfLoader::load_async` and a `LoadingManager` (TRS41):
//! [`init`] starts the load, [`animate`] polls it every frame and runs the
//! callback's body when the model arrives, so a host (the viewer, a gallery)
//! draws frames while it loads instead of freezing on the first one. Three's
//! e2e harness waits for the network to go idle before its one frame;
//! [`wait_for_loads`] is that wait, and the rung and `main` call it between
//! `init()` and the first `animate()`, so the graded frame is the one it
//! always was.
//!
//! [`Scene::environment`]: three_rs::Scene::environment

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::{GltfEvent, GltfLoader, GltfRequest, LoadingManager, UltraHdrLoader};
use three_rs::materials::ToneMapping;
use three_rs::math::Box3;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::objects::Background;
use three_rs::renderer::cube_render_target;
use three_rs::Timer;
use three_rs::{PerspectiveCamera, Renderer, RendererParameters, Scene};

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
    pub environment: PmremEnvironment,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// The page's module-level `timer`.
    pub timer: Timer,
    /// The page's `loader.load( … )` for the model, until its callback has
    /// run.
    pub model: Option<GltfRequest>,
    /// The page's loaders share `THREE.DefaultLoadingManager`; this is it.
    pub manager: LoadingManager,
}

/// `fitCameraToSelection( camera, controls, selection, fitOffset = 1.3 )`,
/// transcribed. It reads `controls.target`, which the page has set to
/// `( 0, 0, - 0.2 )`, and leaves it holding the model's centre.
fn fit_camera_to_selection(
    camera: &mut PerspectiveCamera,
    controls: &mut OrbitControls,
    selection: &three_rs::ObjectRef,
    fit_offset: f64,
) {
    let mut bounds = Box3::default();
    bounds.set_from_object(selection, false);

    let size = bounds.get_size();
    let center = bounds.get_center();

    let max_size = size.x.max(size.y).max(size.z);
    let fit_height_distance = max_size / (2.0 * (std::f64::consts::PI * camera.fov / 360.0).tan());
    let distance = fit_offset * fit_height_distance;

    let position = camera.node.borrow().position;
    let direction = *controls
        .target
        .clone()
        .sub(&position)
        .normalize()
        .multiply_scalar(distance);

    // The two distance limits the page set in `init()` are overwritten here;
    // with no pointer events they clamp nothing either way.
    controls.max_distance = distance * 10.0;
    controls.min_distance = distance / 10.0;
    // `controls.target.copy( center );`
    controls.target = center;

    camera.near = distance / 100.0;
    camera.far = distance * 100.0;
    camera.update_projection_matrix();

    camera.node.borrow_mut().position = *controls.target.clone().sub(&direction);

    // `controls.update();`
    controls.update(camera, None);
}

pub fn init() -> App {
    // `new THREE.PerspectiveCamera( 45, window.innerWidth / window.innerHeight,
    // 0.25, 20 )`, then `camera.position.set( - 1.8, 0.6, 2.7 )`.
    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 20.0);
    camera.node.borrow_mut().position.set(-1.8, 0.6, 2.7);

    let mut scene = Scene::new();

    // `renderer = new THREE.WebGPURenderer( { antialias: true } )`. The page
    // builds it after the loader call; here it is first, because the two
    // environment conversions below take it.
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    // `const controls = new OrbitControls( camera, renderer.domElement );`
    // The one `update()` below is a `lookAt` at the target;
    // `fitCameraToSelection()` then replaces almost all of it once the model
    // has loaded.
    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.min_distance = 2.0;
    controls.max_distance = 10.0;
    controls.target.set(0.0, 0.0, -0.2);
    // `controls.update();`
    controls.update(&mut camera, None);

    // `new UltraHDRLoader().setPath( 'textures/equirectangular/' ).load(
    // 'royal_esplanade_2k.hdr.jpg', … )`. The loader resolves synchronously
    // here, so the callback's body is written inline.
    let texture = UltraHdrLoader::new()
        .load(examples_dir().join("textures/equirectangular/royal_esplanade_2k.hdr.jpg"))
        .unwrap();

    // `texture.mapping = THREE.EquirectangularReflectionMapping; scene.background
    // = texture`: `CubeMapNode.updateBefore()` converts the 2048×1024 map into
    // a 512² cube once and the skybox samples that, at `backgroundBlurriness`
    // 0 and `backgroundIntensity` 1.
    let background = cube_render_target::from_equirectangular_texture(&mut renderer, &texture)
        .expect("the equirectangular background converts to a cube");
    scene.background = Some(Background::CubeTexture(background));

    // `scene.environment = texture`: the same map, PMREM-filtered.
    let mut environment = PmremEnvironment::from_equirectangular(&texture);
    environment.update(&mut renderer).unwrap();
    scene.environment = Some(environment.handle());

    // `loadModel( { name: 'DamagedHelmet', … } )` — the GLB from Khronos, which
    // is the checkout's own `DamagedHelmet.gltf` (module docs). Five external
    // JPEG maps: albedo, metalRoughness, normal, emissive and AO. The load
    // returns at once; `on_model` is its callback.
    let manager = LoadingManager::new();
    let model = GltfLoader::load_async(
        examples_dir().join("models/gltf/DamagedHelmet/glTF/DamagedHelmet.gltf"),
        &manager,
    );

    App {
        model: Some(model),
        manager,
        // `const timer = new THREE.Timer();` — constructed in `init()`, as the
        // page does, so its `_startTime` is the moment the scene was built.
        timer: Timer::new(),
        renderer,
        scene,
        camera,
        environment,
        controls,
    }
}

/// The loader's callback: `onLoad( gltf )` adds the model and fits the
/// camera to it.
fn on_model(app: &mut App, events: Vec<GltfEvent>) {
    for event in events {
        match event {
            GltfEvent::Load(gltf) => {
                // `await renderer.compileAsync( currentModel, camera, scene )`
                // before the add: it only warms the pipeline cache, and this
                // port compiles on the first draw either way.
                app.scene.add(&gltf.scene);

                // `fitCameraToSelection( camera, controls, currentModel )`.
                fit_camera_to_selection(&mut app.camera, &mut app.controls, &gltf.scene, 1.3);
            }
            GltfEvent::Error(error) => panic!("DamagedHelmet.gltf: {error}"),
            // The page draws no progress; a host reads it off the manager.
            GltfEvent::Progress(_) => {}
        }
    }
    if app.model.as_ref().is_some_and(GltfRequest::is_finished) {
        app.model = None;
    }
}

/// Waits for every load the page started and runs its callback: three's e2e
/// harness waiting for the network to go idle before its one frame.
pub fn wait_for_loads(app: &mut App) {
    if let Some(request) = app.model.as_mut() {
        let events = request.wait();
        on_model(app, events);
    }
}

/// The page's `render()`. `timer.update()` and `controls.update()` move
/// nothing, and `mixer` is never created — DamagedHelmet has no animations.
/// The model's load is polled first: until it lands, the frame is the
/// environment alone.
pub fn animate(app: &mut App) {
    if let Some(request) = app.model.as_mut() {
        let events = request.poll();
        on_model(app, events);
    }

    // `timer.update()`. DamagedHelmet has no animations, so the page never
    // builds the `AnimationMixer` this delta would drive and nothing reads it;
    // the call is here because the page makes it.
    app.timer.update();

    // `controls.update();`
    app.controls.update(&mut app.camera, None);

    app.environment.update(&mut app.renderer).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
///
/// The rung harness never calls this — the graded frame is always
/// 800 x 500 — but the viewer and the browser shell do, so the example
/// owns its own reaction to a resized canvas instead of the host
/// guessing at one.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer. `None` when the
/// page creates none — the signature is the same for every example so the
/// viewer and the browser shell can drive any of them through one call.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs: the JS holds the camera as `this.object` and Rust
/// cannot, so `pointer_move` and the rest take it as an argument.
///
/// They are two fields of the same `App`, so borrowing both is sound — but
/// only this module can say so; a host holding `&mut App` and calling
/// [`controls`] and then reaching for the camera cannot. Hence the pair.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so that the frame this writes is the frame the rung
    // grades no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    wait_for_loads(&mut app);
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_loader_gltf.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
