//! Port of `three.js/examples/webgpu_materials_envmaps_groundprojected.html`,
//! calling the three-rs API in the same order the page's `init()`, its glTF
//! callback and `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The page draws from
//! `Math.random()` not at all and its graph reads no clock.
//!
//! # What this page is
//!
//! The Ferrari from `webgpu_materials_car`'s asset on a beach: one
//! equirectangular HDR (`blouberg_sunrise_2_1k.hdr`) is the scene's
//! environment, PMREM-filtered, and — converted to a cube — the colour of an
//! icosphere of radius 100 around everything, read along
//! `getGroundProjectedNormal( radius, height )`
//! (`examples/jsm/tsl/utils/GroundedSkybox.js`):
//!
//! ```js
//! material.colorNode = cubeTexture( cubeMap,
//!     getGroundProjectedNormal( float( params.radius ), float( params.height ) ) );
//! ```
//!
//! Each fragment's view ray from the camera is intersected with a sphere of
//! `radius` and a ground disk `height` below the point the photo was taken
//! from; the nearer hit, over `radius`, is the direction the cube is read
//! along, so the sand below the horizon lies flat under the car instead of
//! wrapping round it. The car's AO is a `MultiplyBlending` plane under it.
//!
//! The page loads the car with `loader.load()` (no `await`): the callback
//! runs whenever the Draco-compressed GLB has decoded. This port's loader is
//! synchronous, so the callback's body is written where the call is; the
//! only thing that moves is the car's place in `scene.children` relative to
//! the skybox, which the opaque sort (by depth, then id) does not read for
//! two meshes this far apart.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::grounded_skybox::get_ground_projected_normal;
use three_rs::geometries::icosahedron_geometry;
use three_rs::loaders::{GltfLoader, HdrLoader, TextureLoader};
use three_rs::materials::{Blending, Side, ToneMapping};
use three_rs::math::math_utils::deg_to_rad;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{cube_texture, float};
use three_rs::renderer::cube_render_target;
use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, MeshPhysicalNodeMaterial,
    MeshStandardNodeMaterial, PerspectiveCamera, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The page's `params`: `height: 15, radius: 100`.
pub const HEIGHT: f64 = 15.0;
pub const RADIUS: f64 = 100.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub environment: PmremEnvironment,
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.set(-20.0, 7.0, 20.0);
    camera.look_at(&three_rs::Vector3::new(0.0, 4.0, 0.0));

    let mut scene = Scene::new();

    // `await hdrLoader.loadAsync( 'textures/equirectangular/blouberg_sunrise_2_1k.hdr' )`,
    // `envMap.mapping = THREE.EquirectangularReflectionMapping`.
    let env_map = HdrLoader::new()
        .load(examples_dir().join("textures/equirectangular/blouberg_sunrise_2_1k.hdr"))
        .expect("blouberg_sunrise_2_1k.hdr");

    // `scene.environment = envMap`: PMREM-filtered on its first use.
    let environment = PmremEnvironment::from_equirectangular(&env_map);
    scene.environment = Some(environment.handle());

    // `new THREE.TextureLoader().load( 'models/gltf/ferrari_ao.png' )`.
    let shadow = TextureLoader::new()
        .load(examples_dir().join("models/gltf/ferrari_ao.png"))
        .expect("ferrari_ao.png");

    // `loader.load( 'models/gltf/ferrari.glb', function ( gltf ) { … } )`,
    // through `DRACOLoader`; the callback's body follows.
    let gltf =
        GltfLoader::load(examples_dir().join("models/gltf/ferrari.glb")).expect("ferrari.glb");

    let mut body_material = MeshPhysicalNodeMaterial::physical(Color::from_hex(0x000000), 0.8, 1.0);
    body_material.clearcoat = 1.0;
    body_material.clearcoat_roughness = 0.2;

    let details_material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.5, 1.0);

    let mut glass_material =
        MeshPhysicalNodeMaterial::physical(Color::from_hex(0xffffff), 0.0, 0.25);
    glass_material.transmission = 1.0;

    let car_model = gltf.scene.borrow().children[0].clone();
    {
        let mut object = car_model.borrow_mut();
        object.scale.multiply_scalar(4.0);
        // `carModel.rotation.y = Math.PI`, through `Euler.onChange`.
        let (x, z) = (object.rotation.x, object.rotation.z);
        object.set_rotation(x, PI, z);
    }

    let set_material = |name: &str, material: &MeshBasicNodeMaterial| {
        let object = car_model
            .get_object_by_name(name)
            .unwrap_or_else(|| panic!("ferrari.glb has no `{name}`"));
        object.borrow_mut().mesh_mut().expect("a mesh").material = Some(material.clone());
    };
    set_material("body", &body_material);
    for name in ["rim_fl", "rim_fr", "rim_rr", "rim_rl", "trim"] {
        set_material(name, &details_material);
    }
    set_material("glass", &glass_material);

    // shadow
    let mut shadow_material = MeshBasicNodeMaterial::new();
    shadow_material.map = Some(shadow);
    shadow_material.blending = Blending::Multiply;
    // `toneMapped: false`: the port tone-maps in the output pass, after
    // every material, so the flag has nothing to switch.
    shadow_material.transparent = true;
    shadow_material.premultiplied_alpha = true;
    let mesh = Mesh::new(
        Rc::new(plane_geometry(0.655 * 4.0, 1.3 * 4.0, 1, 1)),
        shadow_material,
    );
    mesh.borrow_mut().set_rotation(-PI / 2.0, 0.0, 0.0);
    car_model.add(&mesh);

    scene.add(&car_model);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    // "use a cube map to avoid visual artifacts at the skybox's poles":
    // `new THREE.CubeRenderTarget( envMap.image.height ).fromEquirectangularTexture(
    // renderer, envMap )`.
    let cube_map = cube_render_target::from_equirectangular_texture(&mut renderer, &env_map)
        .expect("the equirectangular map converts to a cube");

    // grounded skybox
    let geometry = icosahedron_geometry(1.0, 16);
    let mut material = MeshBasicNodeMaterial::new();
    material.side = Side::Double;
    material.color_node = Some(cube_texture(
        &cube_map,
        get_ground_projected_normal(float(RADIUS), float(HEIGHT)),
    ));

    let skybox = Mesh::new(Rc::new(geometry), material);
    skybox.borrow_mut().scale.set(RADIUS, RADIUS, RADIUS);
    scene.add(&skybox);

    // `new OrbitControls( camera, renderer.domElement )`: the constructor's
    // `update()` turns the camera to the origin; the page then moves the
    // target and calls it again.
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 2.0, 0.0);
    controls.max_polar_angle = deg_to_rad(90.0);
    controls.max_distance = 80.0;
    controls.min_distance = 20.0;
    controls.enable_pan = false;
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
        environment,
    }
}

/// The page's `animate()`. The environment's PMREM builds on the first
/// frame (`PMREMNode.updateBefore()`).
pub fn animate(app: &mut App) {
    app.environment.update(&mut app.renderer).unwrap();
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
        .unwrap_or_else(|| "target/webgpu_materials_envmaps_groundprojected.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
