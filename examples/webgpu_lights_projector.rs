//! Port of `three.js/examples/webgpu_lights_projector.html`, calling the
//! three-rs API in the same order the page's `init()`, its `PLYLoader`
//! callback and `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The page draws from
//! `Math.random()` not at all; its clock is `performance.now() / 3000` and
//! TSL's `time`, both pinned to 0, so the graded frame's light stands at
//! `( 2.5, 5, 0 )`.
//!
//! # What this page is
//!
//! `webgpu_lights_spotlight`'s Lucy (`models/ply/binary/Lucy100k.ply`) on a
//! grey plane, lit by a shadow-casting `ProjectorLight` in place of the
//! spot: `ProjectorLightNode` attenuates by the box of the shadow camera's
//! frustum, `saturate( -2 sdBox( uv - 0.5, 0.5 ) / ( 1 - acos( penumbraCos ) -
//! 1 ) )` with the penumbra's cosine held under `.99999`, so the light is a
//! square, not a cone. Its `colorNode` is the page's `causticEffect`, a
//! function of the projected coordinate (`SpotLightNode.setupDirect()`'s
//! `light.colorNode( lightCoord )`): squared Worley noise at ten times the
//! coordinate plus `time`, tinted `0x5abcd8` and doubled, so water caustics
//! fall on the statue and the floor, cut by Lucy's shadow. A dim
//! `HemisphereLight` fills the rest, and a visible `SpotLightHelper` draws
//! the light's cone. `ACESFilmicToneMapping`.
//!
//! The page's inspector also offers a video and `colors.png` as the
//! projected image; neither is read until it is picked.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::helpers::SpotLightHelper;
use three_rs::lights::ProjectedColor;
use three_rs::loaders::PlyLoader;
use three_rs::materials::ToneMapping;
use three_rs::nodes::materialx::mx_worley_noise_float;
use three_rs::nodes::tsl::{call, color, inline_fn, time};
use three_rs::nodes::Type;
use three_rs::{
    plane_geometry, Color, HemisphereLight, Mesh, MeshLambertNodeMaterial, ObjectRef,
    PerspectiveCamera, ProjectorLight, Renderer, RendererParameters, Scene,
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
    pub projector_light: ObjectRef,
    pub light_helper: SpotLightHelper,
}

pub fn init() -> App {
    // Renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    // `renderer.toneMappingExposure = 1` is the default.
    renderer.tone_mapping = ToneMapping::AcesFilmic;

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

    // Lights

    // `Fn( ( [ projectorUV ] ) => … )` with no layout, so three inlines its
    // body where the light calls it.
    let caustic_effect = inline_fn(1, Type::Vec3, |args| {
        let projector_uv = args[0].clone();
        let water_layer0 = mx_worley_noise_float(projector_uv.mul(10.0).add(time()), 1.0, 0.0)
            .pow(2.0);

        water_layer0.mul(color(0x5abcd8)).mul(2.0)
    });

    let ambient = HemisphereLight::new(Color::from_hex(0xffffff), Color::from_hex(0x8d8d8d), 0.15);
    scene.add(&ambient);

    let projector_light = ProjectorLight::new(Color::from_hex(0xffffff), 100.0);
    {
        let mut object = projector_light.borrow_mut();
        object.position.set(2.5, 5.0, 2.5);
        object.cast_shadow = true;
        let light = object.light_mut().unwrap();
        light.projected_color = Some(ProjectedColor::new(move |projector_uv| {
            call(&caustic_effect, vec![projector_uv])
        }));
        light.angle = PI / 6.0;
        light.penumbra = 1.0;
        light.decay = 2.0;
        light.distance = 0.0;
        let shadow = light.shadow.as_mut().unwrap();
        shadow.map_size.x = 1024.0;
        shadow.map_size.y = 1024.0;
        shadow.camera.set_near(1.0);
        shadow.camera.set_far(10.0);
        shadow.focus = 1.0;
    }
    scene.add(&projector_light);

    let light_helper = SpotLightHelper::new(&projector_light, None);
    scene.add(&light_helper.node);

    //

    let geometry = Rc::new(plane_geometry(200.0, 200.0, 1, 1));
    let material = MeshLambertNodeMaterial::lambert(Color::from_hex(0xbcbcbc));

    let mesh = Mesh::new(geometry, material);
    {
        let mut object = mesh.borrow_mut();
        object.position.set(0.0, -1.0, 0.0);
        object.set_rotation(-PI / 2.0, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&mesh);

    // Models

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
        projector_light,
        light_helper,
    }
}

/// The page's `animate()`: the light circles the statue every 3000π ms.
pub fn animate(app: &mut App) {
    let time = three_rs::utils::now_ms() / 3000.0;

    {
        let mut object = app.projector_light.borrow_mut();
        object.position.x = time.cos() * 2.5;
        object.position.z = time.sin() * 2.5;
    }

    app.light_helper.update();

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
        .unwrap_or_else(|| "target/webgpu_lights_projector.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
