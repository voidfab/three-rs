//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_reflection.html` ("Reflection +
//! Recursive Tree Cubes", after oosmoxiecode's Recursive Tree Cubes), calling
//! the three-rs API in the same order the page's `init()`, `createTreeMesh()`
//! and `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! A tree of box instances on a checkerboard floor that is a mirror, under
//! fog and a two-colour gradient background, seen through a depth-driven blur
//! and a vignette:
//!
//! - **the tree**: `createTreeMesh()` grows it by a recursive function that
//!   draws from `Math.random` (the harness' seeded one, every draw in the
//!   page's order), fifty instances per branch, each with a position, a
//!   normal, a colour and a size / time / seed triple. They are four
//!   `InstancedBufferAttribute`s read through `instancedBufferAttribute()` by
//!   a plain `Mesh` of one `BoxGeometry` whose `count` is the instance count.
//!   The `MeshStandardNodeMaterial`'s `positionNode` moves each box by its
//!   instance position, grows it by its size, pushes it along its normal by
//!   two "effectors" (uniforms a tween sweeps along the instances' time) and
//!   by `abs( sin( time + seed * 2 ) ) * 1.5`; its `colorNode` darkens the
//!   box's square edge from the instance colour and its `emissiveNode`
//!   lights the boxes the effectors pass;
//! - **the floor**: a 50-wide flat box with a `MeshPhongNodeMaterial` whose
//!   `colorNode` is the checkerboard at `uv * 15`, its `normalMap` the
//!   checkerboard's normals (repeat 15, `normalScale( 0.2, -0.2 )`), and its
//!   `emissiveNode` a quarter of a `reflector( { resolutionScale: 0.2 } )`
//!   whose `uvNode` is bumped by the same normal map;
//! - **the post-processing**: `pass( scene, camera )` blurred by
//!   `gaussianBlur()` (sigma 4) along a direction that is the pass's linear
//!   depth remapped from [0.3, 0.7], then `blendOverlay()`ed with a vignette,
//!   through a `RenderPipeline` under `ACESFilmicToneMapping`.
//!
//! **The graded time is zero.** `time` is pinned at 0 and so is
//! `performance.now()`, so `TWEEN.update()` leaves both effectors at their
//! start, -0.2 (the first tween's 800 ms delay has not run; the second is at
//! the start of its ease), where no instance is within 0.15 of either: the
//! effect is 0 and the emissive black. Every box is still pushed out by
//! `abs( sin( seed * 2 ) ) * 1.5` along its normal. `controls.update()` runs
//! twice before the frame (once in `init()`, once in `animate()`), each an
//! `autoRotate` step of `2π / 60 / 60` with damping.
//!
//! `new Inspector()` draws from `Math.random` too, but after the tree is
//! grown and nothing draws after it, so it changes nothing here.
//!
//! The tweens are `TWEEN.Tween( uniform ).to( { value: 1.2 }, 3000 )` with
//! `Sinusoidal.InOut` easing, repeated forever, the first behind a delay of
//! 800 ms (which `tween.js` also waits between repeats). They are evaluated
//! here from the timer's elapsed time rather than by `tween.js`, as
//! `webgpu_postprocessing_transition` evaluates its tween.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::box_geometry;
use three_rs::materials::ToneMapping;
use three_rs::nodes::display::{gaussian_blur, GaussianBlurNode, GaussianBlurOptions};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::reflector_node::{reflector, ReflectorParameters};
use three_rs::nodes::tsl::{
    abs, blend_overlay, color, distance, float, instanced_data_attribute, max,
    normal_world_geometry, position_geometry, position_local, pow2, screen_uv, texture_uv, time,
    to_const, to_var, uniform_settable, uv, vec2, vec3_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::testing::DeterministicRandom;
use three_rs::textures::Wrapping;
use three_rs::{
    pass, Background, Color, ColorSpace, DirectionalLight, Fog, Mesh, MeshPhongNodeMaterial,
    MeshStandardNodeMaterial, ObjectRef, PassNode, PerspectiveCamera, RenderPipeline, Renderer,
    RendererParameters, Scene, ShadowCamera, TextureLoader, Timer, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const uniformEffector1 = uniform( - 0.2 );` and its twin: where both
/// tweens start.
pub const EFFECTOR_START: f64 = -0.2;
/// `.to( { value: 1.2 }, 3000 )`.
pub const EFFECTOR_END: f64 = 1.2;
/// The tweens' duration, in seconds.
const TWEEN_DURATION: f64 = 3.0;
/// The first tween's `.delay( 800 )`, in seconds.
const TWEEN_DELAY_1: f64 = 0.8;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    /// The clock `TWEEN.update()` reads (`performance.now()`), as seconds.
    pub timer: Timer,
    /// `uniformEffector1` and `uniformEffector2`.
    pub effector1: SettableValue,
    pub effector2: SettableValue,
    /// The page's `treeMesh`.
    pub tree: ObjectRef,
    /// The number of boxes the tree grew (`mesh.count`).
    pub instance_count: usize,
    pub scene_pass: PassNode,
    pub scene_pass_color_blurred: GaussianBlurNode,
    pub render_pipeline: RenderPipeline,
}

/// The page's `random()`: `( Math.random() - 0.5 ) * 2.0`.
fn signed(random: &mut DeterministicRandom) -> f64 {
    (random.next() - 0.5) * 2.0
}

/// The arrays `createTreeMesh()` fills, as the `Float32Array`s it wraps them
/// in.
#[derive(Default)]
pub struct Tree {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub colors: Vec<f32>,
    /// Size, time and seed per instance.
    pub data: Vec<f32>,
    pub instance_count: usize,
}

const MAX_STEPS: f64 = 5.0;
const LENGTH_MULT: f64 = 0.8;

/// `createTreePart( angle, x, y, z, length, count )`, drawing from `random`
/// in the page's order: the early-out first, then `newZ`'s, then per sub-step
/// the position's three, the scale's, the colour's two and the seed's, then
/// the six children's arguments, each child grown before the next one's are
/// drawn.
#[allow(clippy::too_many_arguments)] // the page's own signature, plus its state
fn create_tree_part(
    tree: &mut Tree,
    random: &mut DeterministicRandom,
    angle: f64,
    x: f64,
    y: f64,
    z: f64,
    length: f64,
    count: f64,
) {
    // `( maxSteps / count ) * 0.25` is `Infinity` at the root, as in JS.
    if random.next() > (MAX_STEPS / count) * 0.25 {
        return;
    }

    if count < MAX_STEPS {
        let new_length = length * LENGTH_MULT;
        let new_x = x + angle.cos() * length;
        let new_y = y + angle.sin() * length;
        let count_sq = (count * count).min(3.2);
        let new_z = z + (random.next() * count_sq - count_sq / 2.0) * length;

        let mut size = 30.0 - (count * 8.0);
        if size > 25.0 {
            size = 25.0;
        }
        if size < 10.0 {
            size = 10.0;
        }

        size /= 100.0;

        let sub_steps = 50;

        // below loop generates the instanced data for a tree part

        let mut color = Color::from_hex(0xffffff);

        for i in 0..sub_steps {
            tree.instance_count += 1;

            let percent = i as f64 / sub_steps as f64;
            let extra = 1.0 / MAX_STEPS;

            // position

            let mut new_position = Vector3::new(x, y, z);
            new_position.lerp(&Vector3::new(new_x, new_y, new_z), percent);
            let mut position = new_position;

            position.x += signed(random) * size * 3.0;
            position.y += signed(random) * size * 3.0;
            position.z += signed(random) * size * 3.0;

            tree.positions
                .extend([position.x as f32, position.y as f32, position.z as f32]);

            let scale = random.next() + 5.0;

            // normal

            let mut normal = position;
            normal.sub(&new_position);
            normal.normalize();
            tree.normals
                .extend([normal.x as f32, normal.y as f32, normal.z as f32]);

            // color

            let h = (count / MAX_STEPS) * 0.5 + random.next() * 0.05;
            let l = 0.6 + random.next() * 0.1;
            // `setHSL()` in `ColorManagement.workingColorSpace`: no
            // conversion.
            color.set_hsl(h, 0.75, l, ColorSpace::LinearSrgb);
            tree.colors
                .extend([color.r as f32, color.g as f32, color.b as f32]);

            // to save vertex buffers, we store the size, time and seed in a single attribute

            let instance_size = size * scale;
            let instance_time = (count / MAX_STEPS) + percent * extra;
            let instance_seed = random.next();

            tree.data.extend([
                instance_size as f32,
                instance_time as f32,
                instance_seed as f32,
            ]);
        }

        for _ in 0..6 {
            let child_angle = angle + signed(random);
            let child_length = new_length + signed(random);
            create_tree_part(
                tree,
                random,
                child_angle,
                new_x,
                new_y,
                new_z,
                child_length,
                count + 1.0,
            );
        }
    }
}

/// The tree's instance arrays, grown from the harness' `Math.random`.
pub fn grow_tree(random: &mut DeterministicRandom) -> Tree {
    let mut tree = Tree::default();
    let angle = std::f64::consts::PI * 0.5;

    // the tree is represented as a collection of instances boxes generated with below recursive function

    create_tree_part(&mut tree, random, angle, 0.0, 0.0, 0.0, 16.0, 0.0);
    tree
}

/// One effector's dip: `dif = abs( instanceTime - effector ).toConst()`, then
/// `dif <= 0.15 ? ( 0.15 - dif ) * ( ( 1.7 - instanceTime ) * 10 ) : otherwise`.
fn effect(instance_time: &NodeRef, effector: &NodeRef, otherwise: NodeRef) -> NodeRef {
    let dif = to_const(None, abs(instance_time.sub(effector.clone())));
    dif.less_than_equal(float(0.15)).select(
        float(0.15)
            .sub(dif)
            .mul(float(1.7).sub(instance_time.clone()).mul(10.0)),
        otherwise,
    )
}

/// `createTreeMesh()`: the mesh, and the instance count.
fn create_tree_mesh(
    random: &mut DeterministicRandom,
    effector1: &NodeRef,
    effector2: &NodeRef,
) -> (ObjectRef, usize) {
    let tree = grow_tree(random);

    let geometry = Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1));
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);

    // TSL

    // `instancedBufferAttribute( new THREE.InstancedBufferAttribute( new
    // Float32Array( … ), 3 ) )`: four separate buffers, as on the page.
    let instance_position = instanced_data_attribute(&Rc::new(tree.positions), 3, 0, Type::Vec3);
    let instance_normal = instanced_data_attribute(&Rc::new(tree.normals), 3, 0, Type::Vec3);
    let instance_color = instanced_data_attribute(&Rc::new(tree.colors), 3, 0, Type::Vec3);
    let instance_data = instanced_data_attribute(&Rc::new(tree.data), 3, 0, Type::Vec3);

    material.position_node = Some({
        let instance_size = instance_data.x();
        let instance_time = instance_data.y();
        let instance_seed = instance_data.z();

        // effectors (these are responsible for the blob-like scale effects)

        let effect = effect(
            &instance_time,
            effector2,
            effect(&instance_time, effector1, float(0.0)),
        );

        // accumulate different vertex animations

        let animated = to_var(None, position_local().add(instance_position));
        let direction = to_const(None, position_geometry().normalize());

        animated
            .add(direction.mul(effect.add(instance_size)))
            .sub(direction.mul(effect.clone()))
            .add(instance_normal.mul(effect.mul(1.0)))
            .add(instance_normal.mul(time().add(instance_seed.mul(2.0)).sin().mul(1.5).abs()))
    });

    let square_edge = {
        let pos = uv().sub(vec2(0.5, 0.5));
        let square_distance = max(abs(pos.x()), abs(pos.y()));
        square_distance.div(0.5).clamp(0.85, 1.0).sub(0.5).mul(2.0)
    };

    material.color_node = Some(square_edge.sub(instance_color.clone()));

    material.emissive_node = Some({
        let instance_time = instance_data.y();

        let effect1 = effect(&instance_time, effector1, float(0.0));
        let effect2 = effect(&instance_time, effector2, effect1.clone());

        pow2(vec3_join(vec![effect1, float(0.0), effect2])).mul(instance_color)
    });

    let mesh = Mesh::new(geometry, material);
    {
        let mut object = mesh.borrow_mut();
        object.scale.set(0.05, 0.05, 0.05);
        object.payload.mesh_mut().unwrap().count = Some(tree.instance_count);
        object.frustum_culled = false;
    }

    (mesh, tree.instance_count)
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 30.0);
    camera.node.borrow_mut().position.set(4.0, 2.0, 4.0);

    let mut scene = Scene::new();
    scene.fog = Some(Fog::new(Color::from_hex(0x4195a4), 1.0, 20.0).into());
    scene.background = Some(Background::Node(
        normal_world_geometry()
            .y()
            .mix(color(0x4195a4), color(0x0066ff)),
    ));
    camera.look_at(&Vector3::new(0.0, 1.0, 0.0));

    let sun_light = DirectionalLight::new(Color::from_hex(0xffe499), 2.0);
    {
        let mut object = sun_light.borrow_mut();
        object.position.set(7.0, 5.0, 7.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        if let ShadowCamera::Orthographic(shadow_camera) = &mut shadow.camera {
            shadow_camera.zoom = 1.5;
        }
        shadow.map_size.x = 1024.0;
        shadow.map_size.y = 1024.0;
        shadow.bias = -0.0001; // remove self-shadowing artifacts
    }
    scene.add(&sun_light);

    let back_light = DirectionalLight::new(Color::from_hex(0x0487e2), 0.5);
    back_light.borrow_mut().position.set(7.0, -5.0, 7.0);
    scene.add(&back_light);

    // textures

    let texture_loader = TextureLoader::new();

    let floor_color = texture_loader
        .load(examples_dir().join("textures/floors/FloorsCheckerboard_S_Diffuse.jpg"))
        .expect("FloorsCheckerboard_S_Diffuse.jpg");
    floor_color.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    floor_color.set_color_space(ColorSpace::Srgb);
    floor_color.set_repeat(15.0, 15.0);

    let floor_normal = texture_loader
        .load(examples_dir().join("textures/floors/FloorsCheckerboard_S_Normal.jpg"))
        .expect("FloorsCheckerboard_S_Normal.jpg");
    floor_normal.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    floor_normal.set_repeat(15.0, 15.0);

    // tree: grown from the harness' `Math.random`, which nothing on the page
    // draws from before it.

    let (effector1_node, effector1) = uniform_settable(Type::F32, vec![EFFECTOR_START]);
    let (effector2_node, effector2) = uniform_settable(Type::F32, vec![EFFECTOR_START]);

    let mut random = DeterministicRandom::new();
    let (tree, instance_count) = create_tree_mesh(&mut random, &effector1_node, &effector2_node);
    {
        let mut object = tree.borrow_mut();
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&tree);

    // floor

    let floor_uv = uv().mul(15.0);
    let floor_normal_offset = texture_uv(&floor_normal, floor_uv.clone())
        .xy()
        .mul(2.0)
        .sub(1.0)
        .mul(0.02);

    let mut parameters = ReflectorParameters::default();
    parameters.resolution_scale = 0.2;
    let mut reflection = reflector(parameters);
    reflection
        .target()
        .borrow_mut()
        .rotate_x(-std::f64::consts::FRAC_PI_2);
    reflection.uv_node = reflection.uv_node.add(floor_normal_offset);
    scene.add(&reflection.target());

    let mut floor_material = MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff));
    floor_material.color_node = Some(texture_uv(&floor_color, floor_uv));
    floor_material.emissive_node = Some(reflection.node().mul(0.25));
    floor_material.normal_map = Some(floor_normal);
    floor_material.normal_scale.set(0.2, -0.2);

    let floor = Mesh::new(
        Rc::new(box_geometry(50.0, 0.001, 50.0, 1, 1, 1)),
        floor_material,
    );
    floor.borrow_mut().receive_shadow = true;
    scene.add(&floor);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    // controls

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 1.0;
    controls.max_distance = 10.0;
    controls.max_polar_angle = std::f64::consts::FRAC_PI_2;
    controls.enable_damping = true;
    controls.auto_rotate = true;
    controls.auto_rotate_speed = 1.0;
    controls.target.set(0.0, 1.0, 0.0);
    controls.update(&mut camera, None);

    // post-processing

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene.clone(), camera.clone());
    let scene_pass_color = scene_pass.texture_named("output");
    let scene_pass_depth = scene_pass.linear_depth_node("depth").remap_clamp(
        float(0.3),
        float(0.7),
        float(0.0),
        float(1.0),
    );

    // `gaussianBlur( scenePassColor )`, three's default sigma 4, with its
    // `directionNode` set after construction (before anything builds it).
    let scene_pass_color_blurred = gaussian_blur(
        &scene_pass_color,
        Some(scene_pass_depth),
        4,
        GaussianBlurOptions::default(),
    );

    let vignette = distance(screen_uv(), float(0.5))
        .mul(1.25)
        .clamp(0.0, 1.0)
        .one_minus()
        .sub(0.2);

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(blend_overlay(scene_pass_color_blurred.node(), vignette));

    // tweens: started now, at the timer's zero.

    let timer = Timer::new();

    App {
        renderer,
        scene,
        camera,
        controls,
        timer,
        effector1,
        effector2,
        tree,
        instance_count,
        scene_pass,
        scene_pass_color_blurred,
        render_pipeline,
    }
}

/// `Easing.Sinusoidal.InOut`.
fn sinusoidal_in_out(amount: f64) -> f64 {
    0.5 * (1.0 - (std::f64::consts::PI * (0.5 - amount)).sin())
}

/// One of the page's tweens at `elapsed` seconds after `start()`: the start
/// value until its `delay`, then the eased sweep to [`EFFECTOR_END`] over
/// [`TWEEN_DURATION`], then (`repeat( Infinity )`, no yoyo) the end value
/// through the repeat's delay and the sweep again from the start. A tween
/// with no delay jumps straight from the end back to the start.
pub fn tween_value(elapsed: f64, delay: f64) -> f64 {
    if elapsed < delay {
        return EFFECTOR_START;
    }
    let period = TWEEN_DURATION + delay;
    let into = (elapsed - delay) % period;
    let portion = (into / TWEEN_DURATION).min(1.0);
    EFFECTOR_START + (EFFECTOR_END - EFFECTOR_START) * sinusoidal_in_out(portion)
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera.borrow_mut(), None);

    // `TWEEN.update()`
    app.timer.update();
    let elapsed = app.timer.get_elapsed();
    app.effector1.set(vec![tween_value(elapsed, TWEEN_DELAY_1)]);
    app.effector2.set(vec![tween_value(elapsed, 0.0)]);

    // Three runs the blur's `updateBefore()` as the pipeline reaches it; the
    // port's blur renders first, rendering the scene pass it samples on its
    // way.
    app.scene_pass_color_blurred.render(&mut app.renderer);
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

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

/// The film's step: none. The page turns its own camera (`autoRotate`), its
/// tweens sweep the effectors along the tree and `time` breathes the boxes,
/// so the film keeps the page's camera, as the page does until a user drags
/// it.
pub fn film(_app: &mut App, _delta: f64) -> bool {
    false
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
        .unwrap_or_else(|| "target/webgpu_reflection.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
