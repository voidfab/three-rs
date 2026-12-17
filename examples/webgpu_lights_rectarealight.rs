//! Port of `three.js/examples/webgpu_lights_rectarealight.html`, calling the
//! three-rs API in the same order the page's `init()` / `animation()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and `performance.now()` is pinned
//! to 0.
//!
//! # What this page is
//!
//! Three `RectAreaLight`s, red, green and blue, each 4 x 10 and of intensity
//! 5, stand side by side behind a white, perfectly smooth `TorusKnot`, over a
//! dark floor whose roughness is a `checker( uv() * 400 )`: alternate squares
//! are mirror-smooth and fully rough, so the lights' reflections break into a
//! tiled pattern. A `RectAreaLightHelper` draws each light's rectangle. The
//! lighting is the LTC integral over each rectangle
//! (`PhysicalLightingModel.directRectArea()`), which reads the tables
//! `RectAreaLightNode.setLTC( RectAreaLightTexturesLib.init() )` installs.
//!
//! `animation()` turns the three lights about y by `-delta`, `delta / 2` and
//! `delta` from a `THREE.Timer`. The harness fires one frame, whose delta is
//! 0: the lights face the camera, unturned.
//!
//! Left out: the `Inspector`, which changes nothing about the graded frame.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::helpers::RectAreaLightHelper;
use three_rs::addons::lights::RectAreaLightTexturesLib;
use three_rs::geometries::torus_knot_geometry;
use three_rs::lights::set_ltc;
use three_rs::nodes::tsl::{checker, uv};
use three_rs::{
    box_geometry, Color, Mesh, MeshStandardNodeMaterial, ObjectRef, PerspectiveCamera,
    RectAreaLight, Renderer, RendererParameters, Scene, Timer,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub rect_light_1: ObjectRef,
    pub rect_light_2: ObjectRef,
    pub rect_light_3: ObjectRef,
    pub helpers: [RectAreaLightHelper; 3],
    pub timer: Timer,
}

pub fn init() -> App {
    set_ltc(RectAreaLightTexturesLib::init().ltc());

    let timer = Timer::new();

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.set(0.0, 5.0, -15.0);

    let scene = Scene::new();

    let rect_light_1 = RectAreaLight::new(Color::from_hex(0xff0000), 5.0, 4.0, 10.0);
    rect_light_1.borrow_mut().position.set(-5.0, 6.0, 5.0);
    scene.add(&rect_light_1);

    let rect_light_2 = RectAreaLight::new(Color::from_hex(0x00ff00), 5.0, 4.0, 10.0);
    rect_light_2.borrow_mut().position.set(0.0, 6.0, 5.0);
    scene.add(&rect_light_2);

    let rect_light_3 = RectAreaLight::new(Color::from_hex(0x0000ff), 5.0, 4.0, 10.0);
    rect_light_3.borrow_mut().position.set(5.0, 6.0, 5.0);
    scene.add(&rect_light_3);

    let helpers = [
        RectAreaLightHelper::new(&rect_light_1, None),
        RectAreaLightHelper::new(&rect_light_2, None),
        RectAreaLightHelper::new(&rect_light_3, None),
    ];
    for helper in &helpers {
        scene.add(&helper.node);
    }

    let geo_floor = Rc::new(box_geometry(2000.0, 0.1, 2000.0, 1, 1, 1));
    let mut mat_std_floor = MeshStandardNodeMaterial::standard(Color::from_hex(0x444444), 1.0, 0.0);
    mat_std_floor.roughness_node = Some(checker(uv().mul(400.0)));
    let msh_std_floor = Mesh::new(geo_floor, mat_std_floor);
    scene.add(&msh_std_floor);

    let geo_knot = Rc::new(torus_knot_geometry(1.5, 0.5, 200, 16, 2.0, 3.0));
    let mat_knot = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.0, 0.0);
    let mesh_knot = Mesh::new(geo_knot, mat_knot);
    mesh_knot.borrow_mut().position.set(0.0, 5.5, 0.0);
    scene.add(&mesh_knot);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target = mesh_knot.borrow().position;
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
        rect_light_1,
        rect_light_2,
        rect_light_3,
        helpers,
        timer,
    }
}

/// The page's `animation()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    let delta = app.timer.get_delta();

    let turn = |light: &ObjectRef, by: f64| {
        let mut object = light.borrow_mut();
        let rotation = object.rotation;
        object.set_rotation(rotation.x, rotation.y + by, rotation.z);
    };
    turn(&app.rect_light_1, -delta);
    turn(&app.rect_light_2, delta * 0.5);
    turn(&app.rect_light_3, delta);

    // `RectAreaLightHelper.updateMatrixWorld()`, which three's render runs.
    for helper in &app.helpers {
        helper.update();
    }

    app.renderer.render(&app.scene, &mut app.camera);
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
    // does to the page, so that the frame this writes is the frame the rung
    // grades no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_lights_rectarealight.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
