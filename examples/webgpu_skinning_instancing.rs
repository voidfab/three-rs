//! Port of `three.js/examples/webgpu_skinning_instancing.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! The page turns each of Michelle's skinned meshes into an instanced one by
//! hand: `child.isInstancedMesh = true`, a 30-matrix `instanceMatrix` and
//! `child.count = 30`. `NodeMaterial.setupPosition()` then skins first and
//! instances second, so every copy dances the same pose at its own offset
//! ([`SkinnedMesh::instance_matrix`]).
//!
//! **The graded time is zero**, as in `webgpu_skinning`: `timer.getDelta()` is
//! 0 on the one frame the harness renders, so the mixer poses SambaDance's
//! first keyframe, and `oscSine( time.mul( .1 ) )` is `oscSine( 0 )`, which is
//! 0. The colour and metalness are then `mix( white, randomColors, 0 )` and
//! `mix( 0, randomMetalness, 0 )`: white and 0, whatever `Math.random()` gave
//! the per-instance `range()` buffers.
//!
//! The scene pass is blurred with `gaussianBlur( scenePassColor )` (sigma 4),
//! its direction the pass's linear depth `remapClamp( .15, .3 )`: sharp up
//! close, blurred with distance.
//!
//! The camera is *in* the scene (`scene.add( camera )`) and the blue point
//! light is a child of the camera. The `resize` listener does not fire.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::animation::AnimationMixer;
use three_rs::geometries::plane_geometry;
use three_rs::loaders::GltfLoader;
use three_rs::materials::{instanced_range, MeshBasicNodeMaterial, MeshStandardNodeMaterial};
use three_rs::math::Matrix4;
use three_rs::nodes::display::{gaussian_blur, GaussianBlurNode, GaussianBlurOptions};
use three_rs::nodes::tsl::{color, float, mix, osc_sine, time};
use three_rs::objects::InstancedBufferAttribute;
use three_rs::{
    pass, Color, Mesh, PassNode, PerspectiveCamera, PointLight, RenderPipeline, Renderer,
    RendererParameters, Scene, Timer, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const instanceCount = 30`.
const INSTANCE_COUNT: usize = 30;

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    /// The page's module-level `mixer`.
    pub mixer: AnimationMixer,
    /// The page's module-level `timer`.
    pub timer: Timer,
    pub scene_pass: PassNode,
    /// `gaussianBlur( scenePassColor )`, rendered ahead of the pipeline.
    pub blur: GaussianBlurNode,
    pub render_pipeline: RenderPipeline,
}

pub fn init() -> App {
    let three = three_rs::testing::three_js_dir();

    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.01, 40.0);
    camera.node.borrow_mut().position.set(1.0, 2.0, 3.0);

    let scene = Scene::new();
    camera.look_at(&Vector3::new(0.0, 1.0, 0.0));

    let timer = Timer::new();

    // lights

    let center_light = PointLight::new(Color::from_hex(0xff9900), 1.0, 100.0);
    {
        let mut light = center_light.borrow_mut();
        light.position.y = 4.5;
        light.position.z = -2.0;
        light.light_mut().unwrap().set_power(400.0);
    }
    scene.add(&center_light);

    let camera_light = PointLight::new(Color::from_hex(0x0099ff), 1.0, 100.0);
    camera_light
        .borrow_mut()
        .light_mut()
        .unwrap()
        .set_power(400.0);
    camera.node.add(&camera_light);
    scene.add(&camera.node);

    let mut geometry = plane_geometry(1000.0, 1000.0, 1, 1);
    geometry.rotate_x(-PI / 2.0);

    let mut plane_material = MeshBasicNodeMaterial::new();
    plane_material.color = Color::from_hex(0x000000);
    let plane = Mesh::new(Rc::new(geometry), plane_material);
    scene.add(&plane);

    let gltf = GltfLoader::load(three.join("examples/models/gltf/Michelle.glb"))
        .expect("three-rs: Michelle.glb loads");
    let object = gltf.scene.clone();

    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);

    // `object.traverse( ( child ) => { if ( child.isMesh ) { … } } )`.
    let mut meshes = Vec::new();
    object.traverse(&mut |child| {
        if child.borrow().is_mesh() {
            meshes.push(child.clone());
        }
    });
    for child in meshes {
        let osc_node = osc_sine(time().mul(float(0.1)));

        // random colors between instances from 0x000000 to 0xFFFFFF
        let random_colors = instanced_range(
            Color::from_hex(0x000000),
            Color::from_hex(0xFFFFFF),
            INSTANCE_COUNT,
        );

        // random [ 0, 1 ] values between instances
        let random_metalness = instanced_range(0.0, 1.0, INSTANCE_COUNT);

        let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
        material.roughness = 0.1;
        material.metalness_node = Some(mix(float(0.0), random_metalness, osc_node.clone()));
        material.color_node = Some(mix(color(0xFFFFFF), random_colors.xyz(), osc_node));

        // `child.isInstancedMesh = true; child.instanceMatrix = new
        // InstancedBufferAttribute( new Float32Array( instanceCount * 16 ), 16 );
        // child.count = instanceCount;` and one `dummy.matrix.toArray()` per
        // instance — `dummy` only ever moves, so its matrix is a translation.
        let mut matrices = Vec::with_capacity(INSTANCE_COUNT * 16);
        for i in 0..INSTANCE_COUNT {
            let x = -200.0 + ((i % 5) * 70) as f64;
            let y = (i / 5) as f64 * -200.0;
            let mut matrix = Matrix4::identity();
            matrix.make_translation(x, y, 0.0);
            matrices.extend(matrix.to_array().map(|e| e as f32));
        }

        let mut node = child.borrow_mut();
        let skin = node
            .skinned_mesh_mut()
            .expect("Michelle's meshes are skinned");
        skin.mesh.material = Some(material);
        skin.instance_matrix = Some(InstancedBufferAttribute::new(matrices, 16));
        skin.mesh.count = Some(INSTANCE_COUNT);
    }

    scene.add(&object);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // post processing

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene.clone(), camera.clone());
    // `scenePass.getTextureNode()` is the pass's `output`, which the blur
    // samples as a texture.
    let scene_pass_depth = scene_pass
        .linear_depth_node("depth")
        .remap_clamp(0.15, 0.3, 0.0, 1.0);

    // `gaussianBlur( scenePassColor )` with `directionNode = scenePassDepth`:
    // three's default sigma is 4.
    let blur = gaussian_blur(
        &scene_pass.texture_named("output"),
        Some(scene_pass_depth),
        4,
        GaussianBlurOptions::default(),
    );

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(blur.node());

    App {
        renderer,
        scene,
        camera,
        mixer,
        timer,
        scene_pass,
        blur,
        render_pipeline,
    }
}

/// The page's `animate()`: the timer, the mixer, then `renderPipeline.render()`.
/// The blur renders first (three's `updateBefore()` order): its first pass
/// samples the scene pass, which renders the scene on its way.
pub fn animate(app: &mut App) {
    app.timer.update();
    let delta = app.timer.get_delta();

    app.mixer.update(delta);

    app.blur.render(&mut app.renderer);
    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    {
        let mut camera = app.camera.borrow_mut();
        camera.aspect = width / height;
        camera.update_projection_matrix();
    }
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer. `None` here:
/// the page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once, for a host delivering pointer events.
/// `None` here: the page creates no controls.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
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
        .unwrap_or_else(|| "target/webgpu_skinning_instancing.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
