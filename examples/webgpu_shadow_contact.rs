//! Port of `three.js/examples/webgpu_shadow_contact.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A box, an icosahedron and a torus knot in `MeshNormalMaterial` turn over a
//! white ground with a soft contact shadow under them and no light at all.
//! Each frame the scene is drawn first from below the ground, through an
//! orthographic camera looking up at it, into a 512 x 512 target, with every
//! object in an override material whose opacity is `( 1 - depth ) *
//! darkness`: the nearer the ground, the darker. A plane on the ground then
//! reads that target's alpha through `gaussianBlur` as its own opacity, over a
//! white fill plane, and the scene is drawn as usual.
//!
//! The override material is opaque, yet its opacity reaches the target's
//! alpha: three leaves the override's `transparent` `null` over an opaque
//! object, which its pipeline reads as blended (see
//! `materials::apply_scene_override`). Graded on Metal: 3 of 100000 (TRS13).
//!
//! The shadow camera is a child of the shadow group in three; the port's
//! [`OrthographicCamera`] is not a scene-graph node, so it takes the group's
//! offset in its own position, which is the same world matrix (the group only
//! translates). The page's `CameraHelper` is built but only added when its
//! GUI's "showWireframe" is on, which the graded frame is not.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::icosahedron_geometry;
use three_rs::nodes::display::{gaussian_blur, GaussianBlurNode, GaussianBlurOptions};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{depth, float, uniform_settable, vec3};
use three_rs::nodes::Type;
use three_rs::{
    box_geometry, plane_geometry, torus_knot_geometry, CameraHelper, Color, Group, Mesh,
    MeshBasicNodeMaterial, ObjectRef, OrthographicCamera, PerspectiveCamera, RenderTarget,
    Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

const PLANE_WIDTH: f64 = 2.5;
const PLANE_HEIGHT: f64 = 2.5;
const CAMERA_HEIGHT: f64 = 0.3;

/// `state` — the GUI's defaults, which is what the graded frame renders with.
#[derive(Clone, Copy, Debug)]
pub struct State {
    pub blur: f64,
    pub darkness: f64,
    pub shadow_opacity: f64,
    pub plane_color: u32,
    pub plane_opacity: f64,
    pub show_wireframe: bool,
}

pub const STATE: State = State {
    blur: 3.5,
    darkness: 1.0,
    shadow_opacity: 1.0,
    plane_color: 0xffffff,
    plane_opacity: 1.0,
    show_wireframe: false,
};

/// The page's uniforms, each settable from its GUI row.
pub struct Uniforms {
    pub blur: SettableValue,
    pub darkness: SettableValue,
    pub shadow_opacity: SettableValue,
    pub plane_opacity: SettableValue,
    pub plane_color: SettableValue,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub shadow_camera: OrthographicCamera,
    pub shadow_group: ObjectRef,
    pub render_target: RenderTarget,
    /// The shadow plane's `gaussianBlur( … )`, rendered by `animate()`.
    pub blurred_shadow: GaussianBlurNode,
    pub depth_material: MeshBasicNodeMaterial,
    pub camera_helper: CameraHelper,
    pub meshes: Vec<ObjectRef>,
    pub uniforms: Uniforms,
}

pub fn init() -> App {
    let state = STATE;
    let (u_blur, blur) = uniform_settable(Type::F32, vec![state.blur]);
    let (u_darkness, darkness) = uniform_settable(Type::F32, vec![state.darkness]);
    let (u_shadow_opacity, shadow_opacity) =
        uniform_settable(Type::F32, vec![state.shadow_opacity]);
    let (u_plane_opacity, plane_opacity) = uniform_settable(Type::F32, vec![state.plane_opacity]);
    let color = Color::from_hex(state.plane_color);
    let (u_plane_color, plane_color) =
        uniform_settable(Type::Vec3, vec![color.r, color.g, color.b]);
    // `const uPlaneY = uniform( - 0.3 )`: read once, for the group's y.
    let plane_y = -0.3;

    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.5, 1.0, 2.0);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0xffffff));

    let geometries = [
        box_geometry(0.4, 0.4, 0.4, 1, 1, 1),
        icosahedron_geometry(0.3, 0),
        torus_knot_geometry(0.4, 0.05, 256, 24, 1.0, 3.0),
    ];

    let material = MeshBasicNodeMaterial::normal();

    let l = geometries.len();
    let mut meshes = Vec::with_capacity(l);
    for (i, geometry) in geometries.into_iter().enumerate() {
        let angle = (i as f64 / l as f64) * std::f64::consts::PI * 2.0;
        let mesh = Mesh::new(Rc::new(geometry), material.clone());
        {
            let mut object = mesh.borrow_mut();
            object.position.y = 0.1;
            object.position.x = angle.cos() / 2.0;
            object.position.z = angle.sin() / 2.0;
        }
        scene.add(&mesh);
        meshes.push(mesh);
    }

    let shadow_group = Group::new();
    shadow_group.borrow_mut().position.y = plane_y;
    scene.add(&shadow_group);

    // `new THREE.RenderTarget( 512, 512, { depthBuffer: true } )`, mipmaps off.
    let render_target = RenderTarget::new(512, 512);
    render_target.texture().set_generate_mipmaps(false);

    let mut plane_geometry = plane_geometry(PLANE_WIDTH, PLANE_HEIGHT, 1, 1);
    plane_geometry.rotate_x(std::f64::consts::FRAC_PI_2);
    let plane_geometry = Rc::new(plane_geometry);

    // `new THREE.NodeMaterial()` with a `colorNode` and no lighting model: the
    // port's unlit material is the same program.
    let mut depth_material = MeshBasicNodeMaterial::new();
    let alpha_depth = float(1.0).sub(depth()).mul(u_darkness);
    depth_material.color_node = Some(vec3(0.0, 0.0, 0.0));
    depth_material.opacity_node = Some(alpha_depth);
    depth_material.depth_test = false;
    depth_material.depth_write = false;

    let mut shadow_plane_material = MeshBasicNodeMaterial::new();
    shadow_plane_material.transparent = true;
    shadow_plane_material.depth_write = false;

    // `gaussianBlur( texture( renderTarget.texture ), uBlur, 4, {
    // premultipliedAlpha: false } )`: false is the default.
    let blurred_shadow = gaussian_blur(
        &render_target.texture(),
        Some(u_blur),
        4,
        GaussianBlurOptions::default(),
    );
    shadow_plane_material.color_node = Some(vec3(0.0, 0.0, 0.0));
    shadow_plane_material.opacity_node = Some(blurred_shadow.node().a().mul(u_shadow_opacity));

    let plane = Mesh::new(plane_geometry.clone(), shadow_plane_material);
    {
        let mut object = plane.borrow_mut();
        object.render_order = 1.0;
        object.scale.y = -1.0;
        object.scale.z = -1.0;
    }
    shadow_group.add(&plane);

    let mut fill_plane_material = MeshBasicNodeMaterial::new();
    fill_plane_material.transparent = true;
    fill_plane_material.depth_write = false;
    fill_plane_material.color_node = Some(u_plane_color);
    fill_plane_material.opacity_node = Some(u_plane_opacity);
    let fill_plane = Mesh::new(plane_geometry, fill_plane_material);
    fill_plane.borrow_mut().rotate_x(std::f64::consts::PI);
    shadow_group.add(&fill_plane);

    let mut shadow_camera = OrthographicCamera::new(
        -PLANE_WIDTH / 2.0,
        PLANE_WIDTH / 2.0,
        PLANE_HEIGHT / 2.0,
        -PLANE_HEIGHT / 2.0,
        0.0,
        CAMERA_HEIGHT,
    );
    // `shadowCamera.rotation.x = Math.PI / 2; shadowGroup.add( shadowCamera )`:
    // the group's translation folded into the camera's own position.
    shadow_camera.object.position.y = plane_y;
    shadow_camera
        .object
        .set_rotation(std::f64::consts::FRAC_PI_2, 0.0, 0.0);
    shadow_camera.update_matrix_world();

    let camera_helper = CameraHelper::new(&shadow_camera);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // `new OrbitControls( camera, renderer.domElement )`.
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);

    App {
        renderer,
        scene,
        camera,
        controls,
        shadow_camera,
        shadow_group,
        render_target,
        blurred_shadow,
        depth_material,
        camera_helper,
        meshes,
        uniforms: Uniforms {
            blur,
            darkness,
            shadow_opacity,
            plane_opacity,
            plane_color,
        },
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    for mesh in &app.meshes {
        let mut object = mesh.borrow_mut();
        // `object.rotation.x += 0.01; object.rotation.y += 0.02`: the Euler's
        // `onChange` refreshes the quaternion, which a write to the field
        // alone would not (set_rotation does both).
        let r = object.rotation;
        object.set_rotation(r.x + 0.01, r.y + 0.02, r.z);
    }

    let initial_background = app.scene.background.take();

    let prev_override = app.scene.override_material.take();
    app.scene.override_material = Some(app.depth_material.clone());
    let initial_auto_clear = app.renderer.auto_clear;
    app.renderer.auto_clear = true;
    let initial_clear_alpha = app.renderer.clear_alpha();
    let clear_color = app.renderer.clear_color();
    app.renderer.set_clear_color(clear_color, 0.0);

    app.renderer
        .set_render_target(Some(app.render_target.clone()));
    app.renderer.clear(true, true);
    app.renderer.render(&app.scene, &mut app.shadow_camera);

    app.scene.override_material = prev_override;
    app.renderer.set_render_target(None);
    app.renderer.auto_clear = initial_auto_clear;
    app.renderer
        .set_clear_color(clear_color, initial_clear_alpha);
    app.scene.background = initial_background;

    // Three runs the blur's `updateBefore()` when the shadow plane is drawn;
    // the port's GaussianBlurNode is rendered by its owner before the draw
    // that reads it (see gaussian_blur.rs), so after the depth pass here.
    app.blurred_shadow.render(&mut app.renderer);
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
        .unwrap_or_else(|| "target/webgpu_shadow_contact.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
