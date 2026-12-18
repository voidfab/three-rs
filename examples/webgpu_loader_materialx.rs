//! Port of `three.js/examples/webgpu_loader_materialx.html`, calling the
//! three-rs API in the same order the page's `init()` does.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. Nothing on the page draws from
//! `Math.random()`.
//!
//! # What this page is
//!
//! Thirty-seven MaterialX documents, each translated by `MaterialXLoader`
//! into a physical node material and put on a copy of `ShaderBall.glb`
//! (its `Calibration_Mesh` and `Preview_Mesh` both), in six columns three
//! units apart over a grid floor drawn by a fragment node (Ben Golus' grid:
//! `fwidth`-wide lines and dots on `positionWorld.xz`, faded out between 10
//! and 30 units). `san_giuseppe_bridge_2k.hdr` is the environment only; the
//! background is white, under `LinearToneMapping` at exposure 0.5.
//!
//! The first twelve documents are MaterialX's own StandardSurface examples,
//! which the page reads from MaterialX's `main` branch on GitHub; the port
//! reads them from a MaterialX checkout (`MATERIALX_DIR`, default
//! `~/src/vendor/MaterialX`) at the commit `tools/fetch_materialx.sh` pins.
//! The other twenty-five are three's, under `examples/materialx/`.
//!
//! # What the port does differently
//!
//! - **Tangents by `computeTangents()`, not MikkTSpace.** The page gives
//!   `ShaderBall.glb` tangents with `computeMikkTSpaceTangents()` (the
//!   MikkTSpace WASM build, its sign negated, on a non-indexed copy); the port
//!   has no MikkTSpace, so it runs three's `computeTangents()` (Lengyel's
//!   per-vertex sums, which MikkTSpace refines) on the indexed geometry and
//!   negates `w` as the page's call does. The documents that build a normal
//!   from a tangent frame (`normalmap`, and `heighttonormal` through it)
//!   read these.
//! - **`renderer.compileAsync()`** is a warm-up in three and changes no
//!   pixel; the port compiles on first draw.
//! - **The inspector's GUI** (the two mesh toggles) is not built.

use std::f64::consts::PI;
use std::path::PathBuf;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::materialx_loader::{MaterialXLoader, Severity, UvSpace};
use three_rs::geometries::circle_geometry;
use three_rs::loaders::{GltfLoader, HdrLoader};
use three_rs::materials::{MeshBasicNodeMaterial, ToneMapping};
use three_rs::math::Color;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    abs, float, fract, fwidth, length, max, mix, position_world, smoothstep, vec4,
};
use three_rs::nodes::NodeRef;
use three_rs::objects::{Background, Mesh};
use three_rs::{ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The page's `samples`, read from MaterialX's StandardSurface examples.
pub const SAMPLES: &[&str] = &[
    "standard_surface_brass_tiled.mtlx",
    "standard_surface_brick_procedural.mtlx",
    "standard_surface_carpaint.mtlx",
    "standard_surface_chrome.mtlx",
    "standard_surface_copper.mtlx",
    "standard_surface_gold.mtlx",
    "standard_surface_jade.mtlx",
    "standard_surface_marble_solid.mtlx",
    "standard_surface_metal_brushed.mtlx",
    "standard_surface_plastic.mtlx",
    "standard_surface_velvet.mtlx",
    "standard_surface_wood_tiled.mtlx",
];

/// The page's `localSamples`, under three's `examples/materialx/`.
pub const LOCAL_SAMPLES: &[&str] = &[
    "standard_surface_heightnormal.mtlx",
    "standard_surface_conditional_if_float.mtlx",
    "standard_surface_image_transform.mtlx",
    "standard_surface_color3_vec3_cm_test.mtlx",
    "standard_surface_rotate2d_test.mtlx",
    "standard_surface_rotate3d_test.mtlx",
    "standard_surface_heighttonormal_normal_input.mtlx",
    "standard_surface_roughness_test.mtlx",
    "standard_surface_opacity_test.mtlx",
    "standard_surface_opacity_only_test.mtlx",
    "standard_surface_specular_test.mtlx",
    "standard_surface_ior_test.mtlx",
    "standard_surface_combined_test.mtlx",
    "standard_surface_texture_opacity_test.mtlx",
    "standard_surface_transmission_test.mtlx",
    "standard_surface_transmission_only_test.mtlx",
    "standard_surface_transmission_rough.mtlx",
    "standard_surface_thin_film_rainbow_test.mtlx",
    "standard_surface_thin_film_ior_clamp_test.mtlx",
    "standard_surface_sheen_test.mtlx",
    "gltf_pbr_glass_dispersion.mtlx",
    "open_pbr_surface_velvet.mtlx",
    "open_pbr_surface_pearl.mtlx",
    "open_pbr_surface_honey.mtlx",
    "displacement.mtlx",
];

fn examples_dir() -> PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// The MaterialX checkout the page's `SAMPLE_PATH` points into.
pub fn materialx_dir() -> PathBuf {
    three_rs::testing::vendor_dir("MATERIALX_DIR", "MaterialX")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub environment: PmremEnvironment,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// The page's `models`, one ShaderBall per document.
    pub models: Vec<ObjectRef>,
}

/// The page's `grid()` `Fn`, inlined.
fn grid(coord: NodeRef, line_width: f64, dot_size: f64) -> NodeRef {
    let g = fract(coord.clone());
    let fw = fwidth(coord);
    let gx = abs(g.x().sub(0.5));
    let gy = abs(g.y().sub(0.5));
    let line_x = float(line_width).sub(&gx).div(fw.x()).add(0.5).saturate();
    let line_y = float(line_width).sub(&gy).div(fw.y()).add(0.5).saturate();
    let lines = max(line_x, line_y);
    let square_dist = max(gx, gy);
    let aa = max(fw.x(), fw.y());
    let dots = smoothstep(
        float(dot_size).add(&aa),
        float(dot_size).sub(&aa),
        square_dist,
    );
    max(dots, lines)
}

/// `prefab.clone()`: the tree copied, the geometries and materials shared.
fn clone_tree(object: &ObjectRef) -> ObjectRef {
    let copy = ObjectRef::new(object.borrow().clone());
    for child in object.children() {
        copy.add(&clone_tree(&child));
    }
    copy
}

/// `computePrefabTangents()`: a tangent for every mesh that has a position,
/// a normal and a uv but no tangent — by `computeTangents()` with `w`
/// negated, where the page runs `computeMikkTSpaceTangents()` (see the module
/// docs).
fn compute_prefab_tangents(prefab: &ObjectRef) {
    prefab.traverse(&mut |node| {
        let mut node = node.borrow_mut();
        let Some(mesh) = node.mesh_mut() else {
            return;
        };
        let geometry = &mesh.geometry;
        if geometry.has_attribute("tangent")
            || !(geometry.has_attribute("position")
                && geometry.has_attribute("normal")
                && geometry.has_attribute("uv"))
        {
            return;
        }
        let geometry = Rc::get_mut(&mut mesh.geometry)
            .expect("ShaderBall.glb's geometries are the prefab's alone");
        geometry.compute_tangents();
        let tangent = geometry.get_attribute_mut("tangent").expect("computed");
        for i in 0..tangent.count() {
            let w = tangent.get_w(i);
            tangent.set_w(i, -w);
        }
    });
}

/// `updateModelsAlign()`.
fn align(models: &[ObjectRef]) {
    const COLUMN_COUNT: usize = 6;
    const DIST_X: f64 = 3.0;
    const DIST_Z: f64 = 3.0;
    let line_count = (models.len() / COLUMN_COUNT) as f64 - 1.5;
    let offset_x = (DIST_X * (COLUMN_COUNT - 1) as f64) * -0.5;
    let offset_z = (DIST_Z * line_count) * 0.5;
    for (i, model) in models.iter().enumerate() {
        let mut m = model.borrow_mut();
        m.position.x = ((i % COLUMN_COUNT) as f64 * DIST_X) + offset_x;
        m.position.z = ((i / COLUMN_COUNT) as f64 * -DIST_Z) + offset_z;
    }
}

/// `addSample( sample, path )`.
fn add_sample(
    scene: &mut Scene,
    prefab: &ObjectRef,
    models: &mut Vec<ObjectRef>,
    sample: &str,
    path: PathBuf,
) {
    let model = clone_tree(prefab);
    models.push(model.clone());
    align(models);

    let result = MaterialXLoader::new()
        .set_path(path)
        .set_uv_space(UvSpace::TopLeft)
        .set_throw_on_errors(false)
        .load(sample)
        .unwrap_or_else(|e| panic!("{sample}: {e}"));
    // `reportMaterialXLog()`.
    if !result.log.is_empty() && std::env::var_os("MATERIALX_LOG").is_some() {
        let errors = result.errors().count();
        let warnings = result.warnings().count();
        eprintln!("THREE.MaterialXLoader: {errors} error(s), {warnings} warning(s) for {sample}");
        for entry in &result.log {
            let level = if entry.severity == Severity::Warning {
                "warning"
            } else {
                "error"
            };
            let node = entry
                .node_name
                .as_deref()
                .map(|n| format!(" [{n}]"))
                .unwrap_or_default();
            eprintln!("  {level}: {}{node}: {}", entry.code.label(), entry.message);
        }
    }
    // `Object.values( materials ).pop()`.
    let material: MeshBasicNodeMaterial = result
        .materials
        .last()
        .map(|(_, m)| m.clone())
        .unwrap_or_else(|| panic!("{sample} has no material"));
    let transparent = material.transparent;
    for (name, order) in [("Calibration_Mesh", 1.0), ("Preview_Mesh", 2.0)] {
        let mesh = model
            .get_object_by_name(name)
            .unwrap_or_else(|| panic!("ShaderBall.glb has no `{name}`"));
        let mut mesh = mesh.borrow_mut();
        if transparent {
            mesh.render_order = order;
        }
        mesh.mesh_mut().expect("a mesh").material = Some(material.clone());
    }
    scene.add(&model);
}

pub fn init() -> App {
    // `new THREE.WebGPURenderer( { antialias: true } )`,
    // `LinearToneMapping` at exposure 0.5.
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Linear;
    renderer.tone_mapping_exposure = 0.5;

    // `new THREE.PerspectiveCamera( 45, window.innerWidth /
    // window.innerHeight, 0.25, 200 )`, `camera.position.set( 10, 10, 20 )`.
    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 200.0);
    camera.node.borrow_mut().position.set(10.0, 10.0, 20.0);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0xffffff)));

    // Ground plane.
    let mut material = MeshBasicNodeMaterial::new();
    let grid_color = vec4(0.5, 0.5, 0.5, 1.0);
    let base_color = vec4(1.0, 1.0, 1.0, 0.0);
    let fade = smoothstep(float(30.0), float(30.0).sub(20.0), length(position_world()));
    material.color_node = Some(
        mix(
            base_color,
            grid_color,
            grid(position_world().xz(), 0.007, 0.03),
        )
        .mul(fade),
    );
    material.transparent = true;
    let plane = Mesh::new(Rc::new(circle_geometry(40.0, 32)), material);
    {
        let mut p = plane.borrow_mut();
        p.set_rotation(-PI / 2.0, 0.0, 0.0);
        p.render_order = -1.0;
    }
    scene.add(&plane);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.min_distance = 2.0;
    controls.max_distance = 40.0;

    // `new HDRLoader().setPath( 'textures/equirectangular/' ).load(
    // 'san_giuseppe_bridge_2k.hdr', … )`, `EquirectangularReflectionMapping`,
    // `scene.environment = texture`.
    let hdr_texture = HdrLoader::new()
        .load(examples_dir().join("textures/equirectangular/san_giuseppe_bridge_2k.hdr"))
        .expect("san_giuseppe_bridge_2k.hdr");
    let mut environment = PmremEnvironment::from_equirectangular(&hdr_texture);
    environment.update(&mut renderer).unwrap();
    scene.environment = Some(environment.handle());

    let prefab = GltfLoader::load(examples_dir().join("models/gltf/ShaderBall.glb"))
        .expect("ShaderBall.glb")
        .scene;
    compute_prefab_tangents(&prefab);

    let mut models = Vec::new();
    let remote = materialx_dir().join("resources/Materials/Examples/StandardSurface");
    for sample in SAMPLES {
        add_sample(&mut scene, &prefab, &mut models, sample, remote.clone());
    }
    let local = examples_dir().join("materialx");
    for sample in LOCAL_SAMPLES {
        add_sample(&mut scene, &prefab, &mut models, sample, local.clone());
    }

    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        environment,
        controls,
        models,
    }
}

/// The page's `render()`: `controls.update()`, then one render.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera, None);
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

/// The controls and the camera at once; see `webgpu_loader_gltf_dispersion`.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_loader_materialx.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
