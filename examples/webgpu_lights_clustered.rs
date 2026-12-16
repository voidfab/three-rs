//! Port of `three.js/examples/webgpu_lights_clustered.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. Time is pinned to 0, so
//! `animate()` puts every ball and its light at `sin( phase )` of the wave.
//!
//! The page sets `renderer.lighting = new ClusteredLighting()`
//! ([`three_rs::addons::clustered_lighting`]): its 876 shadowless point lights
//! leave the materials' built-in light list, a compute pass bins them into
//! a 25 x 16 x 24 grid of screen tiles and depth slices once per render, and
//! every lit material loops over its own cluster's list.
//!
//! The output is `fxaa( renderOutput( mix( scenePass, heatColor,
//! clusterInfluence * step( 0.0001, heatmap ) ) ) )` with
//! `outputColorTransform = false`. `clusterInfluence` starts at 0 (the
//! inspector's "lights per tile" slider), so the graded frame is the scene
//! alone, but the heat overlay is built as the page builds it: it reads the
//! cluster grid of z-slice 20 in the post-processing shader.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::clustered_lighting::ClusteredLighting;
use three_rs::addons::controls::OrbitControls;
use three_rs::core::ObjectRef;
use three_rs::geometries::{plane_geometry, sphere_geometry};
use three_rs::materials::{render_output, ToneMapping};
use three_rs::nodes::display::{convert_to_texture, fxaa, FxaaNode, RttNode};
use three_rs::nodes::tsl::{
    instanced_buffer_attribute, instanced_data_buffer, mix, step, uniform_value, vec3,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::utils::now_ms;
use three_rs::{
    pass, Color, ColorSpace, InstancedMesh, Mesh, MeshBasicNodeMaterial, Object3D, PassNode,
    PerspectiveCamera, PointLight, RenderPipeline, Renderer, RendererParameters, Scene, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `GRID x GRID` spheres.
const GRID: usize = 30;
const SPACING: f64 = 5.0;
const RADIUS: f64 = 0.5;
const WAVE_HEIGHT: f64 = 4.0;
const BIG_RADIUS: f64 = 6.0;
const BASE_POWER: f64 = 45.0;

/// The page's `params`.
pub struct Params {
    pub intensity: f64,
    pub animate: bool,
}

/// One of the page's `balls`: a grid cell's sphere and the point light at its
/// centre.
pub struct Ball {
    pub x: f64,
    pub z: f64,
    pub phase: f64,
    pub light: ObjectRef,
}

pub struct App {
    pub renderer: Renderer,
    /// Shared with `scene_pass`, which renders it from `updateBefore()`.
    pub scene: Rc<RefCell<Scene>>,
    /// Shared with `scene_pass`.
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    /// `renderer.lighting`, kept for `updatePostProcessing()`'s
    /// `lighting.getNode( scene )`.
    pub lighting: Rc<ClusteredLighting>,
    pub spheres_mesh: ObjectRef,
    pub balls: Vec<Ball>,
    /// The page's module-level `dummy`.
    pub dummy: Object3D,
    pub params: Params,
    pub scene_pass: PassNode,
    /// `uniform( 0 )`: the heat overlay's weight.
    pub cluster_influence: NodeRef,
    /// `uniform( 20, 'int' )`: the depth slice the overlay shows.
    pub debug_z_slice: NodeRef,
    /// The `RTTNode` `fxaa()` makes of `renderOutput( … )`.
    pub fxaa_input: RttNode,
    pub fxaa: FxaaNode,
    pub render_pipeline: RenderPipeline,
}

pub fn init() -> App {
    let camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 200.0);
    camera.node.borrow_mut().position.set(36.0, 18.0, 36.0);

    let scene = Scene::new();

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 1.0;

    let lighting = Rc::new(ClusteredLighting::new());
    renderer.lighting = Some(lighting.clone()); // set lighting system

    // ground

    let mut ground_geometry = plane_geometry(1000.0, 1000.0, 1, 1);
    ground_geometry.rotate_x(-PI / 2.0);
    let mut ground_material = MeshBasicNodeMaterial::phong(Color::from_hex(0x2a2a2a));
    ground_material.shininess = 80.0;
    let ground = Mesh::new(Rc::new(ground_geometry), ground_material);
    scene.add(&ground);

    // four big spheres in the middle for the surrounding lights to play across

    let big_positions = [
        Vector3::new(-9.0, BIG_RADIUS, -9.0),
        Vector3::new(9.0, BIG_RADIUS, -9.0),
        Vector3::new(-9.0, BIG_RADIUS, 9.0),
        Vector3::new(9.0, BIG_RADIUS, 9.0),
    ];

    let big_geometry = Rc::new(sphere_geometry(BIG_RADIUS, 64, 32));
    let mut big_material = MeshBasicNodeMaterial::phong(Color::from_hex(0xdddddd));
    big_material.shininess = 80.0;

    for position in &big_positions {
        let big_sphere = Mesh::new(big_geometry.clone(), big_material.clone());
        big_sphere.borrow_mut().position = *position;
        scene.add(&big_sphere);
    }

    // a grid of coloured spheres drawn as a single InstancedMesh; each is
    // unlit in its own colour and holds a matching point light at its centre

    let max_count = GRID * GRID;
    let mut colors = vec![0.0_f32; max_count * 3];

    let mut dummy = Object3D::default();
    let mut color = Color::default();
    let span = (GRID - 1) as f64 * SPACING;
    let mut balls = Vec::new();
    let mut placements = Vec::new();

    for ix in 0..GRID {
        for iz in 0..GRID {
            let x = ix as f64 * SPACING - span / 2.0;
            let z = iz as f64 * SPACING - span / 2.0;

            // leave a clearing where a big sphere sits
            if big_positions
                .iter()
                .any(|position| (x - position.x).hypot(z - position.z) < BIG_RADIUS + 1.0)
            {
                continue;
            }

            let phase = (ix + iz) as f64 * 0.5;

            dummy.position.set(x, RADIUS, z);
            dummy.update_matrix();
            placements.push(dummy.matrix);

            color.set_hsl(
                (ix * GRID + iz) as f64 / (GRID * GRID) as f64,
                1.0,
                0.5,
                ColorSpace::LinearSrgb,
            );
            let i = balls.len();
            colors[i * 3] = color.r as f32;
            colors[i * 3 + 1] = color.g as f32;
            colors[i * 3 + 2] = color.b as f32;

            let light = PointLight::new(color, 1.0, 9.0);
            light
                .borrow_mut()
                .light_mut()
                .unwrap()
                .set_power(BASE_POWER);
            light.borrow_mut().position.set(x, RADIUS, z);
            scene.add(&light);

            balls.push(Ball { x, z, phase, light });
        }
    }

    // `new THREE.InstancedBufferAttribute( new Float32Array( maxCount * 3 ), 3 )`,
    // filled by the loop's `setXYZ()`s before anything uploads it.
    let color_buffer = instanced_data_buffer(&Rc::new(colors), 3);
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(instanced_buffer_attribute(&color_buffer, 0, Type::Vec3));

    let spheres_mesh = InstancedMesh::new(
        Rc::new(sphere_geometry(RADIUS, 32, 16)),
        material,
        max_count,
    );
    scene.add(&spheres_mesh);

    for (i, matrix) in placements.iter().enumerate() {
        spheres_mesh.borrow_mut().set_matrix_at(i, matrix);
    }
    spheres_mesh
        .borrow_mut()
        .payload
        .instanced_mesh_mut()
        .unwrap()
        .count = balls.len();

    // controls

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));

    let mut controls = OrbitControls::new(&mut camera.borrow_mut());
    // The renderer's canvas stands in for the element's size.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.target.set(0.0, 6.0, 0.0);
    controls.max_polar_angle = PI * 0.49;
    controls.min_distance = 4.0;
    controls.max_distance = 400.0;
    controls.update(&mut camera.borrow_mut(), None);

    // post-processing: a debug overlay that tints each screen tile by how many
    // lights its cluster holds, for the selected depth slice

    let scene_pass = pass(scene.clone(), camera.clone());
    let cluster_influence = uniform_value(Type::F32, vec![0.0]);
    let debug_z_slice = uniform_value(Type::I32, vec![20.0]);

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_color_transform = false;

    let (fxaa_input, fxaa) = post_processing(
        &renderer,
        &scene.borrow(),
        &lighting,
        &scene_pass,
        &cluster_influence,
        &debug_z_slice,
        INNER_WIDTH * DPR,
        INNER_HEIGHT * DPR,
    );
    render_pipeline.output_node = Some(fxaa.node());

    App {
        renderer,
        scene,
        camera,
        controls,
        lighting,
        spheres_mesh,
        balls,
        dummy,
        params: Params {
            intensity: 1.0,
            animate: true,
        },
        scene_pass,
        cluster_influence,
        debug_z_slice,
        fxaa_input,
        fxaa,
        render_pipeline,
    }
}

/// `updatePostProcessing()`'s graph: the overlay samples the cluster grid at
/// the current resolution, so it is rebuilt whenever the renderer size
/// changes.
#[allow(clippy::too_many_arguments)]
fn post_processing(
    renderer: &Renderer,
    scene: &Scene,
    lighting: &ClusteredLighting,
    scene_pass: &PassNode,
    cluster_influence: &NodeRef,
    debug_z_slice: &NodeRef,
    width: f64,
    height: f64,
) -> (RttNode, FxaaNode) {
    let lighting_node = lighting.get_node(scene);
    lighting_node.set_size(width, height);

    // map the light count of each cluster ( 0 … maxLightsPerCluster ) to a
    // blue → green → red gradient
    let light_count = lighting_node.get_cluster_light_count(debug_z_slice.clone());
    let heatmap = light_count
        .to(Type::F32)
        .div(lighting.max_lights_per_cluster as f64);
    let mut heat_color = mix(
        vec3(0.0, 0.0, 1.0),
        vec3(0.0, 1.0, 0.0),
        heatmap.mul(2.0).saturate(),
    );
    heat_color = mix(
        heat_color,
        vec3(1.0, 0.0, 0.0),
        heatmap.sub(0.5).mul(2.0).saturate(),
    );

    // blend the heatmap over the scene by the slider amount; step() keeps
    // empty clusters transparent
    let final_influence = cluster_influence.mul(step(0.0001, heatmap));
    let output_pass = render_output(
        mix(scene_pass.node(), heat_color, final_influence),
        renderer.tone_mapping,
    );

    let fxaa_input = convert_to_texture(output_pass);
    let fxaa = fxaa(&fxaa_input.texture());
    (fxaa_input, fxaa)
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    if app.params.animate {
        let time = now_ms() / 1000.0;

        {
            let mut spheres_mesh = app.spheres_mesh.borrow_mut();
            for (i, ball) in app.balls.iter().enumerate() {
                let y = RADIUS + (0.5 + 0.5 * (time * 1.5 + ball.phase).sin()) * WAVE_HEIGHT;
                app.dummy.position.set(ball.x, y, ball.z);
                app.dummy.update_matrix();
                spheres_mesh.set_matrix_at(i, &app.dummy.matrix);
                ball.light.borrow_mut().position.y = y;
            }
        }
    }

    app.controls.update(&mut app.camera.borrow_mut(), None);

    // `renderPipeline.render()`: the output quad's draw runs the scene pass's
    // and the RTT's `updateBefore()` first; `FXAANode`'s `invSize` is a hand
    // call, after sizing its input to the drawing buffer (as in
    // `webgpu_postprocessing_fxaa`).
    let (width, height) = app.renderer.drawing_buffer_size();
    app.fxaa_input.set_size(width, height);
    app.fxaa.update();
    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`, `updatePostProcessing()` included.
pub fn resize(app: &mut App, width: f64, height: f64) {
    {
        let mut camera = app.camera.borrow_mut();
        camera.aspect = width / height;
        camera.update_projection_matrix();
    }
    app.renderer.set_size(width, height);

    // `window.innerWidth * window.devicePixelRatio`: the page set the
    // renderer's pixel ratio to `devicePixelRatio`, so this is the drawing
    // buffer the grid is fitted to in `updateBefore()`. A host that draws at
    // another pixel ratio (a 2x still) would otherwise leave the overlay
    // reading a grid the shading had already replaced.
    let (buffer_width, buffer_height) = app.renderer.drawing_buffer_size();
    let (fxaa_input, fxaa) = post_processing(
        &app.renderer,
        &app.scene.borrow(),
        &app.lighting,
        &app.scene_pass,
        &app.cluster_influence,
        &app.debug_z_slice,
        f64::from(buffer_width),
        f64::from(buffer_height),
    );
    // `renderPipeline.needsUpdate = true`: a new output node is a new quad
    // program.
    app.render_pipeline.output_node = Some(fxaa.node());
    app.fxaa_input = fxaa_input;
    app.fxaa = fxaa;
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, std::cell::RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_lights_clustered.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
