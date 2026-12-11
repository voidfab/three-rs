//! Port of `three.js/examples/webgpu_backdrop_area.html`, calling the three-rs
//! API in the same order the page's `init()` does.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A box of frosted glass around Michelle: the box's material reads what is
//! already drawn behind it (`viewportSharedTexture()`), blurs it with
//! `hashBlur` and shows it through a `checker()` of its own uv scaled by
//! `modelScale` (the page's initial GUI state, `material: 'checker'`), over a
//! floor whose opacity falls off from the centre, under a `hue()`-cycled
//! gradient background and `NeutralToneMapping` at exposure 0.9.
//!
//! **The graded frame is time zero.** Under the pinned clock the timer's first
//! delta is 0 and `time` is 0, so Michelle is at her clip's first keyframe and
//! the background's hue is not yet turned.
//!
//! Differences from the page: the model loads synchronously (the page adds it
//! in the loader's callback, which has run by the time three's grader fires
//! its one `requestAnimationFrame`); the inspector's box-scale sliders and
//! material picker are not ported, and the other three materials (`blurred`,
//! `depth`, `pixel`) are built only by [`materials`], for a host that wants
//! to switch.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::animation::AnimationMixer;
use three_rs::geometries::box_geometry;
use three_rs::loaders::GltfLoader;
use three_rs::materials::Side;
use three_rs::nodes::display::{
    hash_blur_with, viewport_linear_depth, viewport_shared_texture_at, HashBlurOptions,
};
use three_rs::nodes::tsl::{
    checker, color, distance, float, hue, linear_depth, model_scale, position_world, screen_uv,
    time, uv,
};
use three_rs::nodes::NodeRef;
use three_rs::{
    AmbientLight, Background, Color, Mesh, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera,
    Renderer, RendererParameters, Scene, Timer, ToneMapping, Vector3,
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
    /// The frosted box, whose material a host may switch ([`materials`]).
    pub r#box: ObjectRef,
    pub mixer: AnimationMixer,
    pub timer: Timer,
}

/// `hashBlur( viewportSharedTexture(), amount )`: the snapshot's tap is a
/// read at the screen uv, its `uvNode`.
fn blurred_backdrop(amount: NodeRef) -> NodeRef {
    hash_blur_with(
        viewport_shared_texture_at,
        screen_uv(),
        amount,
        HashBlurOptions::default(),
    )
}

/// The page's four box materials, by the GUI's names: `blurred`, `checker`,
/// `depth` and `pixel`.
pub fn materials() -> Vec<(&'static str, MeshBasicNodeMaterial)> {
    // compare depth from viewportLinearDepth with linearDepth() to create a
    // distance field
    let depth_distance = distance(viewport_linear_depth(), linear_depth());

    let depth_alpha_node = depth_distance
        .clone()
        .one_minus()
        .smoothstep(0.90, 2.0)
        .mul(10.0)
        .saturate();
    let depth_blurred = blurred_backdrop(
        depth_distance
            .smoothstep(0.0, 0.6)
            .mul(40.0)
            .clamp(0.0, 1.0)
            .mul(0.1),
    );

    let mut blurred_blur = MeshBasicNodeMaterial::new();
    blurred_blur.backdrop_node = Some(
        depth_blurred.add(
            depth_alpha_node
                .clone()
                .mix(color(0x003399).mul(0.3), float(0.0)),
        ),
    );
    blurred_blur.transparent = true;
    blurred_blur.side = Side::Double;

    let mut depth_material = MeshBasicNodeMaterial::new();
    depth_material.backdrop_node = Some(depth_alpha_node);
    depth_material.transparent = true;
    depth_material.side = Side::Double;

    let mut checker_material = MeshBasicNodeMaterial::new();
    checker_material.backdrop_node = Some(blurred_backdrop(float(0.05)));
    let checker_alpha = checker(uv().mul(3.0).mul(model_scale().xy()));
    checker_material.backdrop_alpha_node = Some(checker_alpha.clone());
    checker_material.opacity_node = Some(checker_alpha);
    checker_material.transparent = true;
    checker_material.side = Side::Double;

    let mut pixel_material = MeshBasicNodeMaterial::new();
    pixel_material.backdrop_node = Some(viewport_shared_texture_at(
        screen_uv().mul(100.0).floor().div(100.0),
    ));
    pixel_material.transparent = true;

    vec![
        ("blurred", blurred_blur),
        ("checker", checker_material),
        ("depth", depth_material),
        ("pixel", pixel_material),
    ]
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 25.0);
    camera.node.borrow_mut().position.set(3.0, 2.0, 3.0);

    let mut scene = Scene::new();
    // `hue( screenUV.y.mix( color( 0x66bbff ), color( 0x4466ff ) ), time.mul( 0.1 ) )`
    scene.background = Some(Background::Node(hue(
        screen_uv()
            .y()
            .mix(Color::from_hex(0x66bbff), Color::from_hex(0x4466ff)),
        time().mul(0.1),
    )));
    camera.look_at(&Vector3::new(0.0, 1.0, 0.0));

    // `timer = new THREE.Timer(); timer.connect( document );`
    let timer = Timer::new();

    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 2.5));

    // model: `loader.load( 'models/gltf/Michelle.glb', … )`, synchronous here.
    let gltf =
        GltfLoader::load(examples_dir().join("models/gltf/Michelle.glb")).expect("Michelle.glb");
    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);
    scene.add(&gltf.scene);

    // volume: the page builds all four materials and starts on `checker`.
    let checker_material = materials()
        .into_iter()
        .find_map(|(name, material)| (name == "checker").then_some(material))
        .expect("the checker material");

    // box / floor

    let r#box = Mesh::new(
        Rc::new(box_geometry(2.0, 2.0, 2.0, 1, 1, 1)),
        checker_material,
    );
    {
        let mut object = r#box.borrow_mut();
        object.position.set(0.0, 1.0, 0.0);
        object.render_order = 1.0;
    }
    scene.add(&r#box);

    let mut floor_material = MeshBasicNodeMaterial::new();
    floor_material.color = Color::from_hex(0xff6600);
    floor_material.opacity_node = Some(
        distance(position_world().xz(), float(0.0))
            .one_minus()
            .clamp(0.0, 1.0),
    );
    floor_material.transparent = true;
    floor_material.depth_write = false;
    let floor = Mesh::new(
        Rc::new(box_geometry(5.0, 0.01, 5.0, 1, 1, 1)),
        floor_material,
    );
    floor.borrow_mut().position.set(0.0, 0.0, 0.0);
    scene.add(&floor);

    // renderer: `new THREE.WebGPURenderer( /*{ antialias: true }*/ )`

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 0.9;

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 1.0, 0.0);
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
        r#box,
        mixer,
        timer,
    }
}

/// The page's `animate()`: the timer, the mixer, one render.
pub fn animate(app: &mut App) {
    app.timer.update();
    let delta = app.timer.get_delta();
    app.mixer.update(delta);

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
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
        .unwrap_or_else(|| "target/webgpu_backdrop_area.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
