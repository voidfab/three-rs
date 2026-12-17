//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_compute_particles_rain.html`, calling
//! the three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is 800 x 500 at a device pixel ratio of
//! 1 and `performance.now()` is pinned to 0, so on the graded frame `time`,
//! `deltaTime` and the timer's `getDelta()` are all 0: the monkey keeps its
//! quarter turn, the box does not move and no ripple ages.
//!
//! # What this page is
//!
//! Fifty thousand raindrops (two storage buffers, position and velocity)
//! and as many ripples (two more, where and when each drop last landed),
//! drawn as twenty-five thousand instances each: the drops as camera-facing
//! streaks (`billboarding( { horizontalRotation: true } )`), the ripples as
//! a flat ring plus two crossed splash planes. Every frame first renders the
//! box and the monkey — layer 1, the only layer the collision camera sees —
//! from an orthographic camera straight above into a half-float target with
//! `scene.overrideMaterial` set to a material whose colour is
//! `positionWorld`. The update kernel moves each drop by its velocity and
//! reads that map's height under it; a drop below it starts again at the
//! top at a fresh place and leaves a ripple where it hit. So no rain falls
//! under the box, and the camera, inside the box's length, looks down a dry
//! corridor at the monkey.
//!
//! `new Inspector()` draws five numbers from `Math.random` (its tabs' list
//! ids) before the kernels are built; the page's own three draws are the two
//! `randUint()`s of `computeInit` and the one of `computeUpdate`, each built
//! by the first `renderer.compute()` that runs it.
//!
//! The page's `BufferGeometryLoader.load()` is asynchronous, but the harness
//! fires its single animation frame once the network is idle, so the monkey
//! is in the graded frame; here it is loaded during `init()` and added to the
//! scene last, where the page's load callback adds it.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use three_rs::addons::buffer_geometry_utils::merge_geometries;
use three_rs::addons::controls::OrbitControls;
use three_rs::core::ObjectRef;
use three_rs::geometries::box_geometry;
use three_rs::materials::Side;
use three_rs::nodes::tsl::{
    billboarding, delta_time, distance, exp, float, hash, if_then, instance_index, instanced_array,
    position_geometry, position_world, texture_uv, time, uint, uv, vec2, Billboarding,
    StorageArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::renderer::{RenderTarget, RenderTargetOptions};
use three_rs::testing::DeterministicRandom;
use three_rs::textures::{TextureFilter, TextureType};
use three_rs::{
    plane_geometry, AmbientLight, Background, BufferGeometryLoader, Color, DirectionalLight, Mesh,
    MeshBasicNodeMaterial, OrthographicCamera, PerspectiveCamera, Renderer, RendererParameters,
    Scene, Timer, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `const maxParticleCount = 50000;`
pub const MAX_PARTICLE_COUNT: usize = 50_000;
/// `const instanceCount = maxParticleCount / 2;`
pub const INSTANCE_COUNT: usize = MAX_PARTICLE_COUNT / 2;

/// `Math.random()` draws `new Inspector()` makes before the kernels are
/// built (see `webgpu_compute_particles_snow`'s constant of the same name).
pub const INSPECTOR_RANDOM_DRAWS: usize = 5;

/// `const surfaceOffset = .05;`
const SURFACE_OFFSET: f64 = 0.05;
/// `const ripplePivotOffsetY = - .9;`
const RIPPLE_PIVOT_OFFSET_Y: f64 = -0.9;

/// The page's four storage buffers and its two kernels.
pub struct Particles {
    pub position: StorageArray,
    pub velocity: StorageArray,
    pub ripple_position: StorageArray,
    pub ripple_time: StorageArray,
    /// `computeInit`.
    pub init: ComputeFlow,
    /// `computeParticles`, `Particles`.
    pub update: ComputeFlow,
}

/// `uint( Math.random() * 0xFFFFFF )`: the draw, unrounded. Three generates
/// a `uint` constant as `Math.round( value )` where it is built as a `uint`
/// and as the plain number where it is built as a `float`.
fn rand_uint_value(random: &mut DeterministicRandom) -> f64 {
    random.next() * f64::from(0xFF_FFFF_u32)
}

/// The buffers and both kernels. `collision` is the height-map target the
/// update kernel reads; `random` stands at the draw after the Inspector's.
pub fn particles(collision: &RenderTarget, random: &mut DeterministicRandom) -> Particles {
    let position = instanced_array(MAX_PARTICLE_COUNT, Type::Vec3);
    let velocity = instanced_array(MAX_PARTICLE_COUNT, Type::Vec3);
    let ripple_position = instanced_array(MAX_PARTICLE_COUNT, Type::Vec3);
    let ripple_time = instanced_array(MAX_PARTICLE_COUNT, Type::Vec3);

    // compute

    let init = {
        let position_at = position.element(instance_index());
        let velocity_at = velocity.element(instance_index());
        let ripple_position_at = ripple_position.element(instance_index());
        let ripple_time_at = ripple_time.element(instance_index());

        // `instanceIndex.add( randUint() )`: built as a `uint`.
        let rand_x = hash(instance_index());
        let rand_y = hash(instance_index().add(uint(rand_uint_value(random).round() as u32)));
        let rand_z = hash(instance_index().add(uint(rand_uint_value(random).round() as u32)));

        ComputeFlow::new(
            vec![
                position_at.x().assign(rand_x.clone().mul(100.0).add(-50.0)),
                position_at.y().assign(rand_y.clone().mul(25.0)),
                position_at.z().assign(rand_z.clone().mul(100.0).add(-50.0)),
                velocity_at.y().assign(rand_x.mul(-0.04).add(-0.2)),
                ripple_position_at.x().assign(rand_z.mul(100.0).add(-50.0)),
                ripple_position_at.y().assign(float(-1.0)),
                ripple_position_at.z().assign(rand_y.mul(100.0).add(-50.0)),
                ripple_time_at.x().assign(float(1000.0)),
            ],
            MAX_PARTICLE_COUNT,
        )
    };

    //

    let update = {
        let get_coord = |pos: NodeRef| pos.add(50.0).div(100.0);

        let position_at = position.element(instance_index());
        let velocity_at = velocity.element(instance_index());
        let ripple_position_at = ripple_position.element(instance_index());
        let ripple_time_at = ripple_time.element(instance_index());

        //

        let collision_area = texture_uv(&collision.texture(), get_coord(position_at.xz()));

        let floor_position = collision_area.y().add(SURFACE_OFFSET);

        // `time.add( randUint() )`: a float plus a `uint` constant is a
        // float, so the constant is built as a float, unrounded.
        let fresh_z_seed = time().add(float(rand_uint_value(random)));

        let ripple_on_surface =
            texture_uv(&collision.texture(), get_coord(ripple_position_at.xz()));

        let ripple_floor_area = ripple_on_surface.y().add(SURFACE_OFFSET);

        let mut update = ComputeFlow::new(
            vec![
                position_at.assign(position_at.clone().add(velocity_at)),
                ripple_time_at
                    .x()
                    .assign(ripple_time_at.x().add(delta_time().mul(4.0))),
                // floor
                if_then(
                    position_at
                        .y()
                        .add(RIPPLE_PIVOT_OFFSET_Y)
                        .less_than(floor_position.clone()),
                    vec![
                        position_at.y().assign(float(25.0)),
                        ripple_position_at.xz().assign(position_at.xz()),
                        ripple_position_at.y().assign(floor_position),
                        // reset hit time: x = time
                        ripple_time_at.x().assign(float(1.0)),
                        // next drops will not fall in the same place
                        position_at
                            .x()
                            .assign(hash(instance_index().add(time())).mul(100.0).add(-50.0)),
                        position_at.z().assign(
                            hash(instance_index().add(fresh_z_seed))
                                .mul(100.0)
                                .add(-50.0),
                        ),
                    ],
                ),
                if_then(
                    ripple_position_at.y().greater_than(ripple_floor_area),
                    vec![ripple_time_at.x().assign(float(1000.0))],
                ),
            ],
            MAX_PARTICLE_COUNT,
        );
        update.name = Some("Particles".to_string());
        update
    };

    Particles {
        position,
        velocity,
        ripple_position,
        ripple_time,
        init,
        update,
    }
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub timer: Timer,
    pub collision_camera: OrthographicCamera,
    pub collision_pos_rt: RenderTarget,
    pub collision_pos_material: MeshBasicNodeMaterial,
    pub particles: Particles,
    pub rain_particles: ObjectRef,
    pub ripple_particles: ObjectRef,
    pub collision_box: ObjectRef,
    pub monkey: ObjectRef,
    /// `collisionBoxPosUI`: where the page's GUI puts the box.
    pub collision_box_pos_ui: Vector3,
    /// `collisionBoxPos`, the lerp's target.
    pub collision_box_pos: Vector3,
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 110.0);
    camera.node.borrow_mut().position.set(40.0, 8.0, 0.0);
    camera.look_at(&Vector3::new(0.0, 0.0, 0.0));

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x000000)));

    let dir_light = DirectionalLight::new(Color::from_hex(0xffffff), 0.5);
    dir_light.borrow_mut().position.set(3.0, 17.0, 17.0);
    scene.add(&dir_light);

    scene.add(&AmbientLight::new(Color::from_hex(0x111111), 1.0));

    //

    let mut collision_camera = OrthographicCamera::new(-50.0, 50.0, 50.0, -50.0, 0.1, 50.0);
    collision_camera.object.position.y = 50.0;
    collision_camera.look_at(&Vector3::new(0.0, 0.0, 0.0));
    collision_camera.object.layers.disable_all();
    collision_camera.object.layers.enable(1);

    // `new THREE.RenderTarget( 1024, 1024 )` with `HalfFloatType`, nearest
    // filters and no mipmaps, all set before the target is first used.
    let mut options = RenderTargetOptions::default();
    options.texture_type = TextureType::HalfFloat;
    options.min_filter = TextureFilter::Nearest;
    options.mag_filter = TextureFilter::Nearest;
    let collision_pos_rt = RenderTarget::new_with_options(1024, 1024, options).unwrap();
    collision_pos_rt.texture().set_generate_mipmaps(false);

    let mut collision_pos_material = MeshBasicNodeMaterial::new();
    collision_pos_material.color_node = Some(position_world());

    //

    let mut random = DeterministicRandom::new();
    random.skip(INSPECTOR_RANDOM_DRAWS);
    let particles = particles(&collision_pos_rt, &mut random);

    // rain

    let mut rain_material = MeshBasicNodeMaterial::new();
    rain_material.color_node =
        Some(exp(distance(uv(), vec2(0.5, 0.0)).one_minus().mul(3.0)).mul(0.1));
    rain_material.position_node = Some(position_geometry().add(particles.position.to_attribute()));
    let mut rain_billboarding = Billboarding::default();
    rain_billboarding.horizontal_rotation = true;
    rain_material.vertex_node = Some(billboarding(rain_billboarding));
    rain_material.opacity = 0.2;
    rain_material.depth_write = false;
    rain_material.depth_test = true;
    rain_material.transparent = true;

    let rain_particles = Mesh::new(Rc::new(plane_geometry(0.1, 2.0, 1, 1)), rain_material);
    rain_particles
        .borrow_mut()
        .payload
        .mesh_mut()
        .unwrap()
        .count = Some(INSTANCE_COUNT);
    scene.add(&rain_particles);

    // ripple

    let ripple_time = particles.ripple_time.element(instance_index()).x();

    let ripple_effect = {
        let center = uv().add(vec2(-0.5, -0.5)).length().mul(7.0);
        let distance = ripple_time.clone().sub(center);

        distance.clone().min(1.0).sub(distance.max(1.0).sub(1.0))
    };

    let mut ripple_material = MeshBasicNodeMaterial::new();
    ripple_material.color_node = Some(ripple_effect);
    ripple_material.position_node =
        Some(position_geometry().add(particles.ripple_position.to_attribute()));
    ripple_material.opacity_node = Some(ripple_time.mul(0.3).one_minus().max(0.0).mul(0.5));
    ripple_material.side = Side::Double;
    ripple_material.force_single_pass = true;
    ripple_material.depth_write = false;
    ripple_material.depth_test = true;
    ripple_material.transparent = true;

    // ripple geometry

    let mut surface_ripple_geometry = plane_geometry(2.5, 2.5, 1, 1);
    surface_ripple_geometry.rotate_x(-std::f64::consts::FRAC_PI_2);

    let mut x_ripple_geometry = plane_geometry(1.0, 2.0, 1, 1);
    x_ripple_geometry.rotate_y(-std::f64::consts::FRAC_PI_2);

    let z_ripple_geometry = plane_geometry(1.0, 2.0, 1, 1);

    let ripple_geometry = merge_geometries(
        &[
            &surface_ripple_geometry,
            &x_ripple_geometry,
            &z_ripple_geometry,
        ],
        false,
    )
    .expect("three planes of one shape merge");

    let ripple_particles = Mesh::new(Rc::new(ripple_geometry), ripple_material);
    ripple_particles
        .borrow_mut()
        .payload
        .mesh_mut()
        .unwrap()
        .count = Some(INSTANCE_COUNT);
    scene.add(&ripple_particles);

    // floor geometry

    let mut floor_geometry = plane_geometry(1000.0, 1000.0, 1, 1);
    floor_geometry.rotate_x(-std::f64::consts::FRAC_PI_2);

    let mut plane_material = MeshBasicNodeMaterial::new();
    plane_material.color = Color::from_hex(0x050505);
    let plane = Mesh::new(Rc::new(floor_geometry), plane_material);
    scene.add(&plane);

    //

    let collision_box = Mesh::new(
        Rc::new(box_geometry(30.0, 1.0, 15.0, 1, 1, 1)),
        MeshBasicNodeMaterial::standard(Color::from_hex(0x333333), 1.0, 0.0),
    );
    {
        let mut object = collision_box.borrow_mut();
        object.position.y = 12.0;
        object.scale.x = 3.5;
        object.layers.enable(1);
    }
    scene.add(&collision_box);

    //

    let loader = BufferGeometryLoader::new();
    let mut geometry = loader
        .load(
            three_rs::testing::three_js_dir()
                .join("examples/models/json/suzanne_buffergeometry.json"),
        )
        .unwrap();

    geometry.compute_vertex_normals();

    let monkey = Mesh::new(
        Rc::new(geometry),
        MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0),
    );

    //

    let timer = Timer::new();

    //

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    //

    renderer.compute(&particles.init).unwrap();

    //

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 5.0;
    controls.max_distance = 50.0;
    controls.update(&mut camera, None);

    // gui

    // use lerp to smooth the movement
    let collision_box_pos_ui = collision_box.borrow().position;
    let collision_box_pos = Vector3::new(0.0, 0.0, 0.0);

    // The load callback, once the network is idle: the monkey joins the
    // scene after everything `init()` added.
    {
        let mut object = monkey.borrow_mut();
        object.scale.set_scalar(5.0);
        // `monkey.rotation.y = Math.PI / 2` — three's `Euler.onChange` updates
        // the quaternion, which is what `set_rotation` is here.
        object.set_rotation(0.0, std::f64::consts::FRAC_PI_2, 0.0);
        object.position.y = 4.5;
        object.layers.enable(1); // add to collision layer
    }
    scene.add(&monkey);

    App {
        renderer,
        scene: Rc::new(RefCell::new(scene)),
        camera: Rc::new(RefCell::new(camera)),
        controls,
        timer,
        collision_camera,
        collision_pos_rt,
        collision_pos_material,
        particles,
        rain_particles,
        ripple_particles,
        collision_box,
        monkey,
        collision_box_pos_ui,
        collision_box_pos,
    }
}

/// The page's `animate()`: the timer, the monkey's turn, the box's lerp,
/// the height map from above with the override material, the update kernel,
/// then the scene.
pub fn animate(app: &mut App) {
    app.timer.update();

    let delta = app.timer.get_delta();

    {
        let mut monkey = app.monkey.borrow_mut();
        let rotation = monkey.rotation;
        monkey.set_rotation(rotation.x, rotation.y + delta, rotation.z);
    }

    app.collision_box_pos.set(
        app.collision_box_pos_ui.x,
        app.collision_box_pos_ui.y,
        -app.collision_box_pos_ui.z,
    );

    app.collision_box
        .borrow_mut()
        .position
        .lerp(&app.collision_box_pos, 10.0 * delta);

    // position

    {
        let mut scene = app.scene.borrow_mut();
        scene.override_material = Some(app.collision_pos_material.clone());
        scene.node.borrow_mut().name = "Collision Scene".to_string();
    }
    app.renderer
        .set_render_target(Some(app.collision_pos_rt.clone()));
    app.renderer
        .render(&app.scene.borrow(), &mut app.collision_camera);

    // compute

    app.renderer.compute(&app.particles.update).unwrap();

    // result

    {
        let mut scene = app.scene.borrow_mut();
        scene.override_material = None;
        scene.node.borrow_mut().name = "Scene".to_string();
    }
    app.renderer.set_render_target(None);
    app.renderer.render(&app.scene.borrow(), &app.camera);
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

/// The film's step: none. The rain falls and the monkey turns on the page's
/// own frames and clock, so the film keeps the page's camera, as the page
/// does until a user drags it.
pub fn film(_app: &mut App, _delta: f64) -> bool {
    false
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_compute_particles_rain.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
