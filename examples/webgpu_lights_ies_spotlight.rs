//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_lights_ies_spotlight.html`, calling the
//! three-rs API in the same order the page's `init()` and its `render( time )`
//! do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The page draws from `Math.random()`
//! not at all. Its clock is the animation loop's argument, the frame's
//! `performance.now()`, pinned to 0: on the graded frame the four targets
//! stand at `t = ( sin( i * π / 2 ) + 1 ) / 2` = 0.5, 1, 0.5 and 0 of the way
//! from under their lights to the origin.
//!
//! # What this page is
//!
//! A grey Phong floor and box under four shadow-casting `IESSpotLight`s (red,
//! green, blue, white), each lit by a measured IES profile from
//! `examples/ies/` through `IESLoader` (half floats, the loader's default):
//! `IESSpotLightNode.getSpotAttenuation()` replaces the cone's smoothstep with
//! the profile sampled by the angle off the light's axis and the twist round
//! it, so each light throws its fixture's own pattern, not a disc. The
//! targets sweep between the lights' feet and the origin.
//!
//! The page also adds a `SpotLightHelper` per light, `visible = false` (an
//! inspector toggle shows them); they draw nothing in the graded frame and are
//! left out.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::IesLoader;
use three_rs::{
    box_geometry, plane_geometry, Color, IesSpotLight, Mesh, MeshPhongNodeMaterial, ObjectRef,
    PerspectiveCamera, Renderer, RendererParameters, Scene,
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
    pub lights: Vec<ObjectRef>,
}

/// One `new THREE.IESSpotLight( color, 500 )` with the page's settings, its
/// target added to the scene beside it.
fn ies_spot_light(
    scene: &Scene,
    color: u32,
    x: f64,
    z: f64,
    ies_map: three_rs::textures::Texture,
) -> ObjectRef {
    let spot_light = IesSpotLight::new(Color::from_hex(color), 500.0);
    let target = {
        let mut object = spot_light.borrow_mut();
        object.position.set(x, 3.0, z);
        object.cast_shadow = true;
        let light = object.light_mut().unwrap();
        light.angle = PI / 8.0;
        light.penumbra = 0.7;
        light.distance = 20.0;
        light.ies_map = Some(ies_map);
        light.target.clone().expect("a spot light's target")
    };
    // `spotLight.userData.helper = new THREE.SpotLightHelper( spotLight )`:
    // hidden on the page (`setHelperVisible( false )`), so left out.
    scene.add(&spot_light);
    scene.add(&target);
    spot_light
}

pub fn init() -> App {
    // `new IESLoader().setPath( './ies/' )`, the default `HalfFloatType`.
    let ies_loader = IesLoader::new().set_path(examples_dir().join("ies"));
    let load = |name: &str| {
        ies_loader
            .load(name)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    let ies_texture1 = load("007cfb11e343e2f42e3b476be4ab684e.ies");
    let ies_texture2 = load("06b4cfdc8805709e767b5e2e904be8ad.ies");
    let ies_texture3 = load("02a7562c650498ebb301153dbbf59207.ies");
    let ies_texture4 = load("1a936937a49c63374e6d4fbed9252b29.ies");

    //

    let scene = Scene::new();

    //

    let spot_light = ies_spot_light(&scene, 0xff0000, 6.5, 6.5, ies_texture1);
    let spot_light2 = ies_spot_light(&scene, 0x00ff00, -6.5, 6.5, ies_texture2);
    let spot_light3 = ies_spot_light(&scene, 0x0000ff, -6.5, -6.5, ies_texture3);
    let spot_light4 = ies_spot_light(&scene, 0xffffff, 6.5, -6.5, ies_texture4);

    //

    let lights = vec![spot_light, spot_light2, spot_light3, spot_light4];

    //

    let material = MeshPhongNodeMaterial::phong(Color::from_hex(0x999999));

    let geometry = Rc::new(plane_geometry(200.0, 200.0, 1, 1));

    let mesh = Mesh::new(geometry, material.clone());
    {
        let mut object = mesh.borrow_mut();
        object.set_rotation(-PI * 0.5, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&mesh);

    let geometry2 = Rc::new(box_geometry(2.0, 2.0, 2.0, 1, 1, 1));

    let mesh2 = Mesh::new(geometry2, material);
    {
        let mut object = mesh2.borrow_mut();
        object.position.y = 1.0;
        object.cast_shadow = true;
    }
    scene.add(&mesh2);

    //

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;

    let mut camera = PerspectiveCamera::new(35.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(16.0, 4.0, 1.0);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 2.0;
    controls.max_distance = 50.0;
    controls.enable_pan = false;

    App {
        renderer,
        scene,
        camera,
        controls,
        lights,
    }
}

/// `MathUtils.lerp( x, y, t )` — `( 1 - t ) * x + t * y`, in that order.
fn lerp(x: f64, y: f64, t: f64) -> f64 {
    (1.0 - t) * x + t * y
}

/// The page's `render( time )`: each target slides between its light's foot
/// and the origin, a quarter cycle apart.
pub fn animate(app: &mut App) {
    let time = three_rs::utils::now_ms() / 1000.0;

    for (i, light) in app.lights.iter().enumerate() {
        let t = (((time + i as f64) * (PI / 2.0)).sin() + 1.0) / 2.0;

        let object = light.borrow();
        let x = lerp(object.position.x, 0.0, t);
        let z = lerp(object.position.z, 0.0, t);

        let target = object.light().unwrap().target.clone().unwrap();
        let mut target = target.borrow_mut();
        target.position.x = x;
        target.position.z = z;
        // `lights[ i ].userData.helper.update()`: the helper is left out.
    }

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
        .unwrap_or_else(|| "target/webgpu_lights_ies_spotlight.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
