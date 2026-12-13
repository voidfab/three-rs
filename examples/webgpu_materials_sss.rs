//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_materials_sss.html`, calling the
//! three-rs API in the same order the page's `init()`, `initMaterial()` and
//! its `render()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The page draws from `Math.random()`
//! not at all, and its clock, `performance.now()`, is pinned to 0, so on the
//! graded frame the bunny's `rotation.y` is 0.
//!
//! # What this page is
//!
//! The Stanford bunny, read by `FBXLoader` from three's
//! `models/fbx/stanford-bunny.fbx`, in a `MeshSSSNodeMaterial`: a red
//! physical surface whose lighting model adds, for each direct light, a
//! translucency term driven by a thickness texture (`bunny_thickness.jpg`
//! tinted orange), so the thin ears glow where the two small point lights
//! behind and in front shine through. The lights are drawn as tiny spheres.
//!
//! The page loads the FBX asynchronously and adds the bunny when it arrives;
//! three's runner waits for the page to settle before its screenshot, so the
//! graded frame has it, and the port loads it in `init()`. The page also
//! loads `white.jpg` into a texture it never uses; that is left out. The
//! inspector's parameters panel only writes the five uniforms on a change.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::{FbxLoader, TextureLoader};
use three_rs::nodes::tsl::{texture, uniform_value, vec3};
use three_rs::nodes::Type;
use three_rs::{
    sphere_geometry, AmbientLight, Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, ObjectRef,
    Payload, PerspectiveCamera, PointLight, Renderer, RendererParameters, Scene,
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
    /// The page's `model`: the FBX group's first child, the bunny.
    pub model: ObjectRef,
}

/// `new THREE.Mesh( new THREE.SphereGeometry( 4, 8, 8 ), new
/// THREE.MeshBasicMaterial( { color } ) )` carrying `new THREE.PointLight(
/// color, intensity, distance, 0 )`.
fn point_light(scene: &Scene, color: u32, intensity: f64, distance: f64, x: f64, y: f64, z: f64) {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(color);
    let sphere = Mesh::new(Rc::new(sphere_geometry(4.0, 8, 8)), material);
    let light = PointLight::new(Color::from_hex(color), intensity, distance);
    light.borrow_mut().light_mut().unwrap().decay = 0.0;
    sphere.add(&light);
    scene.add(&sphere);
    sphere.borrow_mut().position.set(x, y, z);
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 5000.0);
    camera
        .node
        .borrow_mut()
        .position
        .set(0.0, 300.0, 400.0 * 4.0);

    let scene = Scene::new();

    // Lights
    scene.add(&AmbientLight::new(Color::from_hex(0xc1c1c1), 1.0));

    let directional_light = DirectionalLight::new(Color::from_hex(0xffffff), 0.03);
    {
        let mut object = directional_light.borrow_mut();
        object.position.set(0.0, 0.5, 0.5);
        object.position.normalize();
    }
    scene.add(&directional_light);

    point_light(&scene, 0xc1c1c1, 4.0, 300.0, 0.0, -50.0, 350.0);
    point_light(&scene, 0xc1c100, 0.75, 500.0, -100.0, 20.0, -260.0);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 500.0;
    controls.max_distance = 3000.0;

    let model = init_material(&scene);

    App {
        renderer,
        scene,
        camera,
        controls,
        model,
    }
}

/// The page's `initMaterial()`: the SSS material and the bunny it goes on.
fn init_material(scene: &Scene) -> ObjectRef {
    let loader = TextureLoader::new();
    // `const imgTexture = loader.load( 'models/fbx/white.jpg' )`: never used.
    let thickness_texture = loader
        .load(examples_dir().join("models/fbx/bunny_thickness.jpg"))
        .expect("bunny_thickness.jpg");

    let mut material = MeshBasicNodeMaterial::sss(Color::new(1.0, 0.2, 0.2), 0.3, 0.0);
    material.thickness_color_node = Some(texture(&thickness_texture).mul(vec3(0.5, 0.3, 0.0)));
    let uniform = |v: f64| uniform_value(Type::F32, vec![v]);
    material.thickness_distortion_node = Some(uniform(0.1));
    material.thickness_ambient_node = Some(uniform(0.4));
    material.thickness_attenuation_node = Some(uniform(0.8));
    material.thickness_power_node = Some(uniform(2.0));
    material.thickness_scale_node = Some(uniform(16.0));

    // LOADER
    let object = FbxLoader::new()
        .load(examples_dir().join("models/fbx/stanford-bunny.fbx"))
        .expect("stanford-bunny.fbx");
    let model = object.group.children()[0].clone();
    {
        let mut node = model.borrow_mut();
        node.position.set(0.0, 0.0, 10.0);
        node.scale.set(1.0, 1.0, 1.0);
        match &mut node.payload {
            Payload::Mesh(mesh) => {
                mesh.materials.clear();
                mesh.material = Some(material);
            }
            _ => panic!("the bunny is not a mesh"),
        }
    }
    scene.add(&model);
    model
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    let rotation_y = three_rs::utils::now_ms() / 5000.0;
    {
        let mut node = app.model.borrow_mut();
        let (x, z) = (node.rotation.x, node.rotation.z);
        node.set_rotation(x, rotation_y, z);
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
        .unwrap_or_else(|| "target/webgpu_materials_sss.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
