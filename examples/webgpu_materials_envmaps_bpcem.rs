//! Port of `three.js/examples/webgpu_materials_envmaps_bpcem.html`, calling
//! the three-rs API in the same order the page's `init()` and `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. Nothing on the page is random or
//! timed.
//!
//! # What this page is
//!
//! Box-projected cube environment mapping (BPCEM): a brick room, 200 x 100
//! units, lit by two rectangular area lights, one blue and one red, facing
//! each other across it. The floor is a polished lava-tile metal whose
//! reflection is a `CubeCamera` capture of the room from the floor's centre;
//! a plain cube read would reflect the walls as if they were infinitely far
//! away, so the floor's `envNode` reads the PMREM along
//! `getParallaxCorrectNormal( reflectVector, ( 200, 200, 100 ), ( 0, -50, 0
//! ) )`, the reflection bent to where it meets the room's box, and the
//! reflected walls and lights sit where they are. The tile's red channel
//! times a `roughness` of 0.25 is the floor's roughness.
//!
//! `defaultMat`, the GUI's "box projected: off", is built as the page builds
//! it and never drawn in the graded frame. The inspector
//! (`renderer.inspector`) and its GUI draw nothing into the frame and are
//! left out.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::helpers::RectAreaLightHelper;
use three_rs::addons::lights::RectAreaLightTexturesLib;
use three_rs::lights::set_ltc;
use three_rs::materials::environment::EnvironmentNode;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    bump_map, float, get_parallax_correct_normal, reflect_vector, texture, uniform_settable, vec3,
};
use three_rs::nodes::Type;
use three_rs::textures::{MinFilter, TextureFilter, Wrapping};
use three_rs::{
    plane_geometry, Color, ColorSpace, CubeCamera, CubeRenderTarget, Mesh,
    MeshStandardNodeMaterial, ObjectRef, PerspectiveCamera, RectAreaLight, Renderer,
    RendererParameters, Scene, TextureLoader, TextureType, Vector3,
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
    pub cube_camera: CubeCamera,
    /// `pmremTexture( renderTarget.texture )`: one PMREM of the capture,
    /// which both floor materials read (three caches one per texture).
    pub environment: PmremEnvironment,
    pub ground_plane: ObjectRef,
    /// The GUI's "box projected: off" material.
    pub default_mat: MeshStandardNodeMaterial,
    /// `roughnessUniform`, `uniform( 0.25 )`.
    pub roughness: SettableValue,
    pub helpers: [RectAreaLightHelper; 2],
}

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub fn init() -> App {
    set_ltc(RectAreaLightTexturesLib::init().ltc());

    // scene

    let scene = Scene::new();

    // camera

    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 1000.0);
    camera.node.borrow_mut().position.set(0.0, 200.0, -200.0);

    // cube camera for environment map

    // `new THREE.CubeRenderTarget( 512 )` with `type = HalfFloatType`, both
    // filters, `generateMipmaps = true` and `CubeReflectionMapping` (its
    // default).
    let render_target = CubeRenderTarget::new(512, TextureType::HalfFloat).unwrap();
    render_target
        .texture
        .set_filters(MinFilter::LinearMipmapLinear, TextureFilter::Linear);
    render_target.texture.set_generate_mipmaps(true);

    let cube_camera = CubeCamera::new(1.0, 1000.0, render_target);
    cube_camera.node.borrow_mut().position.set(0.0, -100.0, 0.0);

    // ground floor ( with box projected environment mapping )

    let loader = TextureLoader::new();
    let r_map = loader
        .load(examples_dir().join("textures/lava/lavatile.jpg"))
        .expect("lavatile.jpg");
    r_map.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    r_map.set_repeat(2.0, 1.0);

    let (roughness_uniform, roughness) = uniform_settable(Type::F32, vec![0.25]);

    let environment = PmremEnvironment::new(&cube_camera.render_target.texture);

    let mut default_mat = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    default_mat.pmrem_env = Some(environment.handle());
    default_mat.roughness_node = Some(texture(&r_map).mul(&roughness_uniform));
    default_mat.metalness_node = Some(float(1.0));

    let mut box_projected_mat =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    // `pmremTexture( renderTarget.texture, getParallaxCorrectNormal(
    // reflectVector, vec3( 200, 200, 100 ), vec3( 0, - 50, 0 ) ) )`: the uv
    // is the node's own, so only the lighting context's level reaches it.
    let handle = environment.handle();
    box_projected_mat.env_node = Some(EnvironmentNode::new(move |_uv, level| {
        handle.sample(
            get_parallax_correct_normal(
                reflect_vector(),
                vec3(200.0, 200.0, 100.0),
                vec3(0.0, -50.0, 0.0),
            ),
            level,
        )
    }));
    box_projected_mat.roughness_node = Some(texture(&r_map).mul(&roughness_uniform));
    box_projected_mat.metalness_node = Some(float(1.0));

    let ground_plane = Mesh::new(
        Rc::new(plane_geometry(200.0, 100.0, 100, 1)),
        box_projected_mat,
    );
    {
        let mut object = ground_plane.borrow_mut();
        object.rotate_x(-PI / 2.0);
        object.position.set(0.0, -49.0, 0.0);
    }
    scene.add(&ground_plane);

    // walls

    let diffuse_tex = loader
        .load(examples_dir().join("textures/brick_diffuse.jpg"))
        .expect("brick_diffuse.jpg");
    let bump_tex = loader
        .load(examples_dir().join("textures/brick_bump.jpg"))
        .expect("brick_bump.jpg");
    diffuse_tex.set_color_space(ColorSpace::Srgb);

    let mut wall_mat = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    wall_mat.color_node = Some(texture(&diffuse_tex));
    wall_mat.normal_node = Some(bump_map(&bump_tex, float(5.0)));

    let plane_geo = Rc::new(plane_geometry(100.0, 100.0, 1, 1));

    // ( x, z, turn about y ) of each wall, in the page's order
    let walls = [
        (-50.0, -50.0, None),
        (50.0, -50.0, None),
        (-50.0, 50.0, Some(PI)),
        (50.0, 50.0, Some(PI)),
        (100.0, 0.0, Some(-PI / 2.0)),
        (-100.0, 0.0, Some(PI / 2.0)),
    ];
    for (x, z, turn) in walls {
        let plane = Mesh::new(plane_geo.clone(), wall_mat.clone());
        {
            let mut object = plane.borrow_mut();
            if z != 0.0 {
                object.position.z = z;
            }
            object.position.x = x;
            if let Some(angle) = turn {
                object.rotate_y(angle);
            }
        }
        scene.add(&plane);
    }

    // area lights

    let width = 50.0;
    let height = 50.0;
    let intensity = 5.0;

    let blue_rect_light = RectAreaLight::new(Color::from_hex(0x9aaeff), intensity, width, height);
    blue_rect_light.borrow_mut().position.set(-99.0, 5.0, 0.0);
    blue_rect_light.look_at(&Vector3::new(0.0, 5.0, 0.0));
    scene.add(&blue_rect_light);

    let blue_rect_light_helper =
        RectAreaLightHelper::new(&blue_rect_light, Some(Color::from_hex(0xffffff)));
    blue_rect_light.add(&blue_rect_light_helper.node);

    let red_rect_light = RectAreaLight::new(Color::from_hex(0xf3aaaa), intensity, width, height);
    red_rect_light.borrow_mut().position.set(99.0, 5.0, 0.0);
    red_rect_light.look_at(&Vector3::new(0.0, 5.0, 0.0));
    scene.add(&red_rect_light);

    let red_rect_light_helper =
        RectAreaLightHelper::new(&red_rect_light, Some(Color::from_hex(0xffffff)));
    red_rect_light.add(&red_rect_light_helper.node);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // controls

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, -10.0, 0.0);
    controls.max_distance = 400.0;
    controls.min_distance = 10.0;
    controls.update(&mut camera, None);

    let helpers = [blue_rect_light_helper, red_rect_light_helper];
    for helper in &helpers {
        helper.update();
    }

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        cube_camera,
        environment,
        ground_plane,
        default_mat,
        roughness,
        helpers,
    };

    update_cube_map(&mut app);

    app
}

/// The page's `updateCubeMap()`: the room captured from the floor's centre
/// with the floor hidden.
pub fn update_cube_map(app: &mut App) {
    app.ground_plane.borrow_mut().visible = false;

    let position = app.ground_plane.borrow().position;
    app.cube_camera.node.borrow_mut().position = position;

    app.cube_camera.update(&mut app.renderer, &mut app.scene);

    app.ground_plane.borrow_mut().visible = true;
}

/// The page's `animate()`. `PMREMNode.updateBefore()` builds the floor's
/// PMREM from the capture on the first frame, before the draw reads it.
pub fn animate(app: &mut App) {
    for helper in &app.helpers {
        helper.update();
    }
    app.environment.update(&mut app.renderer).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's orbit controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The orbit controls and the camera at once.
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
        .unwrap_or_else(|| "target/webgpu_materials_envmaps_bpcem.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
