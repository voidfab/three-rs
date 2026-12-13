//! Port of `three.js/examples/webgpu_materials_displacementmap.html`, calling
//! the three-rs API in the same order the page's `init()`, its loader
//! callback and `render()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. Nothing on the page draws from
//! `Math.random()`.
//!
//! # What this page is
//!
//! The low-poly ninja head (`ninjaHead_Low.obj`, centred and scaled by 25)
//! under an orthographic camera, made detailed again by its maps: a
//! `displacementMap` moves every vertex along its normal by `displacement *
//! 2.436143 - 0.428408` (the values of the original model) before
//! projection, a tangent-space `normalMap` with `normalScale ( 1, -1 )`
//! shades it, an `aoMap` darkens the creases, and the metallic, 0.4-rough
//! surface reflects the Swedish Royal Castle cube through a PMREM of it
//! (`envMap`, `envMapIntensity` 1). Three point lights with no decay — red
//! circling at radius 2500, pink riding on the camera, blue to the left —
//! and a 0.2 ambient light do the rest.
//!
//! Under the pinned clock `r` is 0 on the graded frame, so the red light
//! sits at `( 2500, 0, 0 )`.
//!
//! # Divergence: the light on the camera
//!
//! The page does `camera.add( pointLight2 )` and `scene.add( camera )`. The
//! port's [`OrthographicCamera`] is not a scene-graph node, so the light is
//! added to the scene at the camera's world position, `( 0, 0, 1500 )`,
//! where the camera never moves from: `OrbitControls` (zoom off, damping on)
//! is only ever updated with no input, which changes nothing, and the port's
//! controls take a perspective camera, so the page's are left out.

use std::rc::Rc;

use three_rs::cameras::OrthographicCamera;
use three_rs::lights::{AmbientLight, PointLight};
use three_rs::loaders::{CubeTextureLoader, ObjLoader};
use three_rs::materials::Side;
use three_rs::math::Vector2;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::{
    Color, Mesh, MeshBasicNodeMaterial, ObjectRef, Renderer, RendererParameters, Scene,
    TextureLoader,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const height = 500; // of camera frustum`.
pub const HEIGHT: f64 = 500.0;

/// The page's `settings` — the GUI's values.
#[derive(Clone, Debug)]
pub struct Settings {
    pub metalness: f64,
    pub roughness: f64,
    pub ambient_intensity: f64,
    pub ao_map_intensity: f64,
    pub env_map_intensity: f64,
    /// "from original model".
    pub displacement_scale: f64,
    pub normal_scale: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            metalness: 1.0,
            roughness: 0.4,
            ambient_intensity: 0.2,
            ao_map_intensity: 1.0,
            env_map_intensity: 1.0,
            displacement_scale: 2.436143,
            normal_scale: 1.0,
        }
    }
}

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: OrthographicCamera,
    pub environment: PmremEnvironment,
    /// The page's `mesh`.
    pub mesh: ObjectRef,
    /// The page's `pointLight`, the red one that circles.
    pub point_light: ObjectRef,
    /// The page's module-level `r`.
    pub r: f64,
    /// The page's `pointLight2`, the pink one on the camera.
    pub point_light_2: ObjectRef,
    /// How far a host's film has turned the camera round the head, rad.
    pub film_angle: f64,
}

/// `new THREE.PointLight( color, intensity, 0, 0 )`.
fn point_light(hex: u32, intensity: f64) -> ObjectRef {
    let light = PointLight::new(Color::from_hex(hex), intensity, 0.0);
    light.borrow_mut().light_mut().unwrap().decay = 0.0;
    light
}

pub fn init() -> App {
    let settings = Settings::default();

    // `renderer = new THREE.WebGPURenderer()` — no antialias.
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    //

    let scene = Scene::new();

    let aspect = INNER_WIDTH / INNER_HEIGHT;
    let mut camera = OrthographicCamera::new(
        -HEIGHT * aspect,
        HEIGHT * aspect,
        HEIGHT,
        -HEIGHT,
        1.0,
        10000.0,
    );
    camera.object.position.z = 1500.0;

    // lights

    let ambient_light = AmbientLight::new(Color::from_hex(0xffffff), settings.ambient_intensity);
    scene.add(&ambient_light);

    let point_light_1 = point_light(0xff0000, 1.5);
    point_light_1.borrow_mut().position.z = 2500.0;
    scene.add(&point_light_1);

    // `camera.add( pointLight2 )`: at the camera's world position (see the
    // module docs).
    let point_light_2 = point_light(0xff6666, 3.0);
    point_light_2.borrow_mut().position = camera.object.position;
    scene.add(&point_light_2);

    let point_light_3 = point_light(0x0000ff, 1.5);
    point_light_3.borrow_mut().position.x = -1000.0;
    point_light_3.borrow_mut().position.z = 1000.0;
    scene.add(&point_light_3);

    // env map

    let reflection_cube = CubeTextureLoader::new()
        .set_path(examples_dir().join("textures/cube/SwedishRoyalCastle/"))
        .load(["px.jpg", "nx.jpg", "py.jpg", "ny.jpg", "pz.jpg", "nz.jpg"])
        .expect("SwedishRoyalCastle");

    // textures

    let texture_loader = TextureLoader::new();
    let normal_map = texture_loader
        .load(examples_dir().join("models/obj/ninja/normal.png"))
        .expect("normal.png");
    let ao_map = texture_loader
        .load(examples_dir().join("models/obj/ninja/ao.jpg"))
        .expect("ao.jpg");
    let displacement_map = texture_loader
        .load(examples_dir().join("models/obj/ninja/displacement.jpg"))
        .expect("displacement.jpg");

    // material

    // `envMap: reflectionCube` on a `MeshStandardNodeMaterial` is
    // `EnvironmentNode( pmremTexture( envMap ) )`: the port's PMREM of it.
    let mut environment = PmremEnvironment::new(&reflection_cube);
    environment.update(&mut renderer).unwrap();

    let mut material = MeshBasicNodeMaterial::standard(
        Color::from_hex(0xc1c1c1),
        settings.roughness,
        settings.metalness,
    );
    material.normal_map = Some(normal_map);
    // "why does the normal map require negation in this case?"
    material.normal_scale = Vector2::new(1.0, -1.0);
    material.ao_map = Some(ao_map);
    material.ao_map_intensity = 1.0;
    material.displacement_map = Some(displacement_map);
    material.displacement_scale = settings.displacement_scale;
    // "from original model"
    material.displacement_bias = -0.428408;
    material.pmrem_env = Some(environment.handle());
    material.env_map_intensity = settings.env_map_intensity;
    material.side = Side::Double;

    //

    // `loader.load( 'models/obj/ninja/ninjaHead_Low.obj', function ( group )
    // { … } )`, synchronous here: the first child's geometry, centred, on a
    // new mesh scaled by 25.
    let group = ObjLoader::new()
        .load(examples_dir().join("models/obj/ninja/ninjaHead_Low.obj"))
        .expect("ninjaHead_Low.obj")
        .group;
    let child = group.borrow().children[0].clone();
    let mut geometry = child
        .borrow()
        .mesh()
        .expect("the OBJ's first child is a mesh")
        .geometry
        .clone();
    Rc::make_mut(&mut geometry).center();

    let mesh = Mesh::new(geometry, material);
    mesh.borrow_mut().scale.multiply_scalar(25.0);
    scene.add(&mesh);

    App {
        renderer,
        scene,
        camera,
        environment,
        mesh,
        point_light: point_light_1,
        r: 0.0,
        point_light_2,
        film_angle: 0.0,
    }
}

/// The page's `animate()`: `controls.update()` (nothing to do; see the module
/// docs), then `render()`.
pub fn animate(app: &mut App) {
    render(app);
}

/// The page's `render()`: the red light to angle `r`, then `r += 0.01`.
fn render(app: &mut App) {
    {
        let mut light = app.point_light.borrow_mut();
        light.position.x = 2500.0 * app.r.cos();
        light.position.z = 2500.0 * app.r.sin();
    }

    app.r += 0.01;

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
    let aspect = width / height;

    app.camera.left = -HEIGHT * aspect;
    app.camera.right = HEIGHT * aspect;
    app.camera.top = HEIGHT;
    app.camera.bottom = -HEIGHT;

    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer: none here, see the
/// module docs.
pub fn controls(_app: &mut App) -> Option<&mut three_rs::addons::controls::OrbitControls> {
    None
}

/// The controls and the camera at once: none (see [`controls`]).
pub fn controls_and_camera(
    _app: &mut App,
) -> Option<(
    &mut three_rs::addons::controls::OrbitControls,
    &mut three_rs::PerspectiveCamera,
)> {
    None
}

/// A host's film, never the graded frame: the page has no camera controls
/// to move (see the module docs), so the film turns the orthographic camera
/// round the head at its distance of 1500, 0.2 rad a second, with
/// `pointLight2` riding on it as the page's `camera.add( pointLight2 )` has
/// it.
pub fn film(app: &mut App, delta: f64) -> bool {
    app.film_angle += 0.2 * delta;
    let (sin, cos) = app.film_angle.sin_cos();
    app.camera
        .object
        .position
        .set(1500.0 * sin, 0.0, 1500.0 * cos);
    app.camera.look_at(&three_rs::Vector3::new(0.0, 0.0, 0.0));
    app.camera.update_matrix_world();
    app.point_light_2.borrow_mut().position = app.camera.object.position;
    true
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
        .unwrap_or_else(|| "target/webgpu_materials_displacementmap.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
