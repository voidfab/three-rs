//! Port of `three.js/examples/webgpu_custom_fog_scattering.html`, calling the
//! three-rs API in the same order the page's `init()` and `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The page never calls
//! `Math.random()`: its forest comes from `THREE.MathUtils.seededRandom` and
//! from `TreeGenerator`'s own mulberry32, both deterministic. The clock is
//! pinned, so `timer.getDelta()` is 0 and `controls.update( 0 )` moves nothing.
//!
//! # What this page is
//!
//! A bare forest in a bright, cool haze, with the haze scattering light:
//!
//! * **Ten `TreeGenerator` trees**, re-parametrised and rebuilt on one
//!   generator, then scattered over a 13 x 12 grid as one `InstancedMesh` per
//!   tree (`seededRandom( 25 )` picks the tree and jitters the cell), plus two
//!   hero trunks near the camera. The bark is `createTreeMaterial()`'s
//!   fractal-noise grain, darkened to black at the roots by
//!   `positionLocal.y.smoothstep( 0, 0.5 )`.
//! * **`scene.fog` is a `FogExp2( 0xc6cace, 0.11 )`** over a background of the
//!   same colour, so the trunks dissolve into depth; `camera.far` is cut where
//!   the fog leaves 0.1% of the scene (`updateFogRange()`, 23.9).
//! * **The scattering** is the composite: the scene pass mixed with a
//!   half-resolution `gaussianBlur` of itself by `densityFogFactor( density )`
//!   evaluated over the pass's depth (`.context( { getViewZ } )`, as
//!   `webgpu_custom_fog_background` does for `rangeFogFactor`), so the far,
//!   foggy trunks are the blurred ones.
//!
//! `reference( 'density', 'float', scene.fog )` is a uniform that reads the
//! fog's `density` each frame; `reference` has no port yet (`docs/parity.md`),
//! so the composite's density is a [`uniform_settable`] the page's `density`
//! is written into, which is the same uniform as long as only this page
//! writes it. The inspector (`renderer.inspector`) and its GUI draw nothing
//! into the frame and are left out.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::{FirstPersonControls, OrbitControls};
use three_rs::addons::generators::{create_tree_material, TreeGenerator, TreeMaterialParameters};
use three_rs::geometries::plane_geometry;
use three_rs::math::math_utils::seeded_random;
use three_rs::nodes::display::{gaussian_blur, GaussianBlurNode, GaussianBlurOptions};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{color, density_fog_factor, mix, position_local, uniform_settable};
use three_rs::nodes::{ContextValue, Type};
use three_rs::objects::{Background, FogExp2};
use three_rs::{
    pass, Color, DirectionalLight, HemisphereLight, InstancedMesh, Matrix4, Mesh,
    MeshBasicNodeMaterial, Object3D, PassNode, PerspectiveCamera, RenderPipeline, Renderer,
    RendererParameters, Scene, Timer, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `scene.fog = new THREE.FogExp2( 0xc6cace, 0.11 )`'s density.
const FOG_DENSITY: f64 = 0.11;

pub struct App {
    pub renderer: Renderer,
    /// Shared with `scene_pass`, which renders it from `updateBefore()`.
    pub scene: Rc<RefCell<Scene>>,
    /// Shared with `scene_pass`.
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    /// The page's module-level `timer`.
    pub timer: Timer,
    /// The page's `controls`.
    pub controls: FirstPersonControls,
    pub scene_pass: PassNode,
    /// `sceneColorBlurred`, rendered before the composite (its
    /// `updateBefore()`).
    pub blur: GaussianBlurNode,
    /// The composite's `density`, `reference( 'density', 'float', scene.fog )`.
    pub density: SettableValue,
    /// `scattering`, `uniform( 2 )`.
    pub scattering: SettableValue,
    pub render_pipeline: RenderPipeline,
}

/// `updateFogRange()`: clip where `FogExp2` leaves only 0.1% of the unfogged
/// scene colour.
fn update_fog_range(camera: &mut PerspectiveCamera, density: f64) {
    camera.far = 120f64.min((-(0.001f64).ln()).sqrt() / density);
    camera.update_projection_matrix();
}

pub fn init() -> App {
    // `new THREE.PerspectiveCamera( 55, window.innerWidth /
    // window.innerHeight, 0.1, 120 ); camera.position.set( 0.4, 1.7, 9 )`.
    let mut camera = PerspectiveCamera::new(55.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 120.0);
    camera.node.borrow_mut().position.set(0.4, 1.7, 9.0);

    let mut scene = Scene::new();

    // fog: a bright, cool haze. the background matches it so the trunks read
    // as dark silhouettes that dissolve into depth — the scattering subject

    scene.fog = Some(FogExp2::new(Color::from_hex(0xc6cace), FOG_DENSITY).into());
    scene.background = Some(Background::Color(Color::from_hex(0xc6cace)));
    update_fog_range(&mut camera, FOG_DENSITY);

    // Soft sky light reveals the bark nearby; the distant trees fade into
    // silhouettes.

    let mut tree_material = create_tree_material(TreeMaterialParameters {
        bark_color: Some(color(0x302c28)),
        bark_scale: Some(Vector3::new(35.0, 2.0, 35.0)),
    });
    // `treeMaterial.colorNode = treeMaterial.colorNode.mul(
    // positionLocal.y.smoothstep( 0, 0.5 ) )`.
    let bark = tree_material
        .color_node
        .take()
        .expect("createTreeMaterial sets colorNode");
    tree_material.color_node = Some(bark.mul(position_local().y().smoothstep(0.0, 0.5)));

    scene.add(&HemisphereLight::new(
        Color::from_hex(0xdce6ed),
        Color::from_hex(0x292521),
        1.5,
    ));

    let sky_light = DirectionalLight::new(Color::from_hex(0xdce6ed), 2.0);
    sky_light.borrow_mut().position.set(-3.0, 8.0, 5.0);
    scene.add(&sky_light);

    // Bare deciduous trees with uneven crowns, gently curved trunks and fine
    // twigs.

    let mut variants = Vec::new();

    let mut generator = TreeGenerator::new(Some(tree_material.clone()));
    generator
        .set_taper(0.94)
        .set_taper_curve(0.85)
        .set_levels(5)
        .set_branch_angle(vec![62.0, 46.0, 38.0, 32.0])
        .set_angle_variance(24.0)
        .set_length_ratio(0.62)
        .set_length_variance(0.3)
        .set_branch_length_falloff(0.45)
        .set_min_length(0.04)
        .set_droop(0.08)
        .set_up_pull(0.18)
        .set_gnarl(vec![0.045, 0.13, 0.2, 0.26, 0.3])
        .set_section_length(0.26)
        .set_radial_segments(7)
        .set_radius_exponent(2.0)
        .set_min_radius(0.0007)
        .set_root_flare(0.5)
        .set_flare_frac(0.12)
        .set_child_start(0.22);

    for v in 0..10u32 {
        let v_f = f64::from(v);
        // `generator.….build()`, of which the page keeps `mesh.geometry`.
        let geometry = generator
            .set_seed(v + 1)
            .set_trunk_length(3.4 + v_f * 0.16)
            .set_trunk_radius(0.065 + v_f * 0.004)
            .set_children(vec![7 + v % 3, 4, 3, 1])
            .set_trunk_clear(0.38 + f64::from(v % 4) * 0.05)
            .build_geometry();

        variants.push(Rc::new(geometry));
    }

    let mut placements: Vec<Vec<Matrix4>> = variants.iter().map(|_| Vec::new()).collect();

    // `THREE.MathUtils.seededRandom( 25 )` — reseeds, and its value is
    // dropped.
    seeded_random(Some(25.0));
    let random = || seeded_random(None);
    let mut dummy = Object3D::default();
    let (cols, rows, spacing) = (13, 12, 1.9);

    for i in 0..cols {
        for j in 0..rows {
            let v = (random() * variants.len() as f64).floor() as usize;

            let x =
                (f64::from(i) - f64::from(cols) / 2.0) * spacing + (random() - 0.5) * spacing * 1.4;
            let z = f64::from(j) * spacing - f64::from(rows) * spacing
                + 4.2
                + (random() - 0.5) * spacing * 1.4;

            dummy.position.set(x, 0.0, z);

            let scale = 0.7 + random() * 0.65;
            // The arguments are evaluated left to right, as in the JS.
            let (rx, ry, rz) = (
                (random() - 0.5) * 0.08,
                random() * PI * 2.0,
                (random() - 0.5) * 0.08,
            );
            dummy.set_rotation(rx, ry, rz);
            let sy = scale * (0.85 + random() * 0.3);
            dummy.scale.set(scale, sy, scale);
            dummy.update_matrix();

            placements[v].push(dummy.matrix);
        }
    }

    for (v, geometry) in variants.iter().enumerate() {
        let list = &placements[v];
        let mesh = InstancedMesh::new(geometry.clone(), tree_material.clone(), list.len());
        {
            let mut node = mesh.borrow_mut();
            for (k, matrix) in list.iter().enumerate() {
                node.set_matrix_at(k, matrix);
            }
            // `mesh.instanceMatrix.needsUpdate = true` — a fresh mesh uploads
            // its matrices on its first draw.
        }
        scene.add(&mesh);
    }

    // a couple of dominant trunks close to the camera to anchor the depth

    for (x, z, s, ry, v) in [(-1.1, 4.9, 1.25, 1.1, 8), (1.5, 4.0, 1.1, 0.3, 5)] {
        let hero = Mesh::new(variants[v].clone(), tree_material.clone());
        {
            let mut node = hero.borrow_mut();
            node.position.set(x, 0.0, z);
            node.set_rotation(0.0, ry, 0.0);
            node.scale.set_scalar(s);
        }
        scene.add(&hero);
    }

    // ground

    let mut ground_material = MeshBasicNodeMaterial::new();
    ground_material.color = Color::from_hex(0x000000);
    let mut ground_geometry = plane_geometry(600.0, 600.0, 1, 1);
    ground_geometry.rotate_x(-PI / 2.0);
    let ground = Mesh::new(Rc::new(ground_geometry), ground_material);
    scene.add(&ground);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // controls

    let mut controls = FirstPersonControls::new(&camera.node);
    controls.movement_speed = 2.0;
    controls.look_speed = 0.2;
    controls.look_at(&camera.node, &Vector3::new(-0.2, 1.7, -8.0));

    // uniforms

    let (density_node, density) = uniform_settable(Type::F32, vec![FOG_DENSITY]);
    let (scattering_node, scattering) = uniform_settable(Type::F32, vec![2.0]);

    // scene pass

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene.clone(), camera.clone());

    let scene_pass_color = scene_pass.texture_node("output");
    let scene_pass_view_z = scene_pass.view_z_node("depth");

    // blur pass (always downsampled to improve performance)

    let mut blur_options = GaussianBlurOptions::default();
    blur_options.resolution_scale = 0.5;
    let blur = gaussian_blur(
        &scene_pass.texture_named("output"),
        Some(scattering_node.to_vec2()),
        4,
        blur_options,
    );

    // composite

    let fog_factor = density_fog_factor(density_node)
        .context(ContextValue::new().set("getViewZ", scene_pass_view_z));

    let composite_node = mix(scene_pass_color, blur.node(), fog_factor);

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(composite_node);

    App {
        renderer,
        scene,
        camera,
        timer: Timer::new(),
        controls,
        scene_pass,
        blur,
        density,
        scattering,
        render_pipeline,
    }
}

/// The page's `animate()`: the timer, `controls.update( delta )`, then
/// `renderPipeline.render()`. The blur renders first (three's
/// `updateBefore()` order): its first pass samples the scene pass, which
/// renders the scene on its way.
pub fn animate(app: &mut App) {
    app.timer.update();
    let delta = app.timer.get_delta();
    {
        let camera = app.camera.borrow();
        app.controls.update(&camera.node, delta);
    }

    app.blur.render(&mut app.renderer);
    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `resize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    {
        let mut camera = app.camera.borrow_mut();
        camera.aspect = width / height;
        camera.update_projection_matrix();
    }
    app.renderer.set_size(width, height);
}

/// The example's orbit controls, for a host that has a pointer. `None`: the
/// page drives a `FirstPersonControls` ([`App::controls`]), which the hosts'
/// orbit hook does not take.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The orbit controls and the camera at once. `None`, as [`controls`].
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

/// A host's film, never the graded frame: one `delta` step of the page's own
/// `FirstPersonControls` with W held, a slow walk into the forest; the key is
/// let go after it, so the page's own `update()` only eases the walk down.
pub fn film(app: &mut App, delta: f64) -> bool {
    app.controls
        .key_down(three_rs::addons::controls::KeyCode::KeyW);
    {
        let camera = app.camera.borrow();
        app.controls.update(&camera.node, delta);
    }
    app.controls
        .key_up(three_rs::addons::controls::KeyCode::KeyW);
    true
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
        .unwrap_or_else(|| "target/webgpu_custom_fog_scattering.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
