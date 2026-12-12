//! Port of `three.js/examples/webgpu_lights_spotlight.html`, calling the
//! three-rs API in the same order the page's `init()`, its `PLYLoader`
//! callback and `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The page draws from
//! `Math.random()` not at all; its clock is `performance.now() / 3000`,
//! pinned to 0, so the graded frame's light stands at `( 2.5, 5, 0 )`.
//!
//! # What this page is
//!
//! Lucy (`models/ply/binary/Lucy100k.ply`, through `PLYLoader`) on a grey
//! plane under one shadow-casting `SpotLight` whose `map` is
//! `textures/disturb.jpg`: `SpotLightNode.setupDirect()` reads the map along
//! `lightProjectionUV( light, positionWorld )` — the fragment through the
//! light's shadow matrix, perspective-divided — and multiplies the light's
//! colour by it inside the light's frustum, so the marbled pattern is
//! projected onto the statue and the floor, and cut by Lucy's shadow. A dim
//! `HemisphereLight` fills the rest. `NeutralToneMapping`.
//!
//! The page also adds a `SpotLightHelper` and a `CameraHelper` of the
//! shadow camera, both `visible = false` (an inspector toggle shows them);
//! they draw nothing in the graded frame and are left out. The other two
//! textures the page loads (`colors.png`, `uv_grid_opengl.jpg`) are only the
//! inspector's choices for the map and are not read either.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::{PlyLoader, TextureLoader};
use three_rs::materials::ToneMapping;
use three_rs::textures::{MinFilter, TextureFilter};
use three_rs::{
    plane_geometry, Color, ColorSpace, HemisphereLight, Mesh, MeshLambertNodeMaterial, ObjectRef,
    PerspectiveCamera, Renderer, RendererParameters, Scene, SpotLight,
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
    pub controls: OrbitControls,
    pub spot_light: ObjectRef,
}

pub fn init() -> App {
    // Renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    // `renderer.toneMappingExposure = 1` is the default.
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.shadow_map_enabled = true;

    let scene = Scene::new();

    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(7.0, 4.0, 1.0);

    // Controls

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 2.0;
    controls.max_distance = 10.0;
    controls.max_polar_angle = PI / 2.0;
    controls.target.set(0.0, 1.0, 0.0);
    controls.update(&mut camera, None);

    // Textures

    // `new THREE.TextureLoader().setPath( 'textures/' ).load( 'disturb.jpg' )`,
    // linear both ways, no mipmaps, sRGB.
    let disturb = TextureLoader::new()
        .load(examples_dir().join("textures/disturb.jpg"))
        .expect("disturb.jpg");
    disturb.set_min_filter(MinFilter::Linear);
    disturb.set_mag_filter(TextureFilter::Linear);
    disturb.set_generate_mipmaps(false);
    disturb.set_color_space(ColorSpace::Srgb);

    // Lights

    let ambient = HemisphereLight::new(Color::from_hex(0xffffff), Color::from_hex(0x8d8d8d), 0.25);
    scene.add(&ambient);

    let spot_light = SpotLight::new(Color::from_hex(0xffffff), 100.0);
    {
        let mut object = spot_light.borrow_mut();
        object.name = "spotLight".to_string();
        object.position.set(2.5, 5.0, 2.5);
        object.cast_shadow = true;
        let light = object.light_mut().unwrap();
        light.map = Some(disturb);
        light.angle = PI / 6.0;
        light.penumbra = 1.0;
        light.decay = 2.0;
        light.distance = 0.0;
        let shadow = light.shadow.as_mut().unwrap();
        shadow.map_size.x = 1024.0;
        shadow.map_size.y = 1024.0;
        shadow.camera.set_near(2.0);
        shadow.camera.set_far(10.0);
        shadow.focus = 1.0;
        shadow.intensity = 1.0;
    }
    scene.add(&spot_light);

    //

    let geometry = Rc::new(plane_geometry(10.0, 10.0, 1, 1));
    let material = MeshLambertNodeMaterial::lambert(Color::from_hex(0xbcbcbc));

    let mesh = Mesh::new(geometry, material);
    {
        let mut object = mesh.borrow_mut();
        object.position.set(0.0, -1.0, 0.0);
        object.set_rotation(-PI / 2.0, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&mesh);

    // Model

    // `new PLYLoader().load( 'models/ply/binary/Lucy100k.ply', function ( geometry ) { … } )`,
    // synchronous here, so the callback's body follows.
    let mut geometry = PlyLoader::new()
        .load(examples_dir().join("models/ply/binary/Lucy100k.ply"))
        .expect("Lucy100k.ply");
    geometry.scale(0.0024, 0.0024, 0.0024);
    geometry.compute_vertex_normals();

    // `new THREE.MeshLambertMaterial()`: white.
    let material = MeshLambertNodeMaterial::lambert(Color::from_hex(0xffffff));

    let mesh = Mesh::new(Rc::new(geometry), material);
    {
        let mut object = mesh.borrow_mut();
        object.set_rotation(0.0, -PI / 2.0, 0.0);
        object.position.y = 0.8;
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&mesh);

    App {
        renderer,
        scene,
        camera,
        controls,
        spot_light,
    }
}

/// The page's `animate()`: the light circles the statue every 3000π ms.
pub fn animate(app: &mut App) {
    let time = three_rs::utils::now_ms() / 3000.0;

    {
        let mut object = app.spot_light.borrow_mut();
        object.position.x = time.cos() * 2.5;
        object.position.z = time.sin() * 2.5;
    }

    // `spotLight.lightHelper.update()`: the helper is invisible.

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
        .unwrap_or_else(|| "target/webgpu_lights_spotlight.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
