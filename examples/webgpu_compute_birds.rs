//! Port of `three.js/examples/webgpu_compute_birds.html`, calling the
//! three-rs API in the same order the page's `init()` and `render()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. `Math.random()` is three's
//! deterministic one (`test/e2e/deterministic-injection.js`), and the
//! inspector draws five values from it before the page's own: the birds'
//! start positions and velocities are the draws after those. The clock is
//! pinned, so `performance.now()` never moves, `deltaTime` is 0 and the
//! first frame's two kernels change nothing but the speed limit's clamp
//! (no start speed reaches it): the graded frame is the flock as it starts.
//!
//! # What this page is
//!
//! A flock of 8192 birds steered by the boids rules in a compute kernel:
//!
//! * **`computeVelocity`**, one invocation per bird, loops over every other
//!   bird: inside the separation radius it steers away, in the alignment band
//!   it turns toward the neighbour's heading, further out it is drawn in; the
//!   flock is pulled toward the centre (twice as hard vertically), the
//!   pointer's ray pushes birds aside, and the speed is clamped to 9 (14 near
//!   the ray).
//! * **`computePosition`** moves each bird along its velocity and advances
//!   its wing phase by its speed and climb.
//! * **The birds** are one `InstancedMesh` of a three-triangle bird whose
//!   material is a `vertexNode` alone: the two wing tips (vertices 4 and 7)
//!   flap on `sin( phase )`, the bird turns to face its velocity and moves to
//!   its stored position. A plain `NodeMaterial` has no colour: the birds are
//!   black, in a white `Fog( 700, 3000 )`.
//! * **The sky** is a back-facing sphere of 1200 coloured by its local
//!   height, violet to peach.
//!
//! The inspector (`renderer.inspector`) and its GUI draw nothing into the
//! frame and are left out.
//!
//! A host with a pointer delivers it through [`pointer_move`], the page's
//! `pointermove` listener; a host's film sweeps one through the flock
//! ([`film`]), so the ray scatters the birds as a user's would.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::{BufferAttribute, BufferGeometry, ObjectRef, Raycaster};
use three_rs::geometries::icosahedron_geometry;
use three_rs::materials::{Side, ToneMapping};
use three_rs::math::Vector2;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    block, camera_projection_matrix, camera_view_matrix, continue_loop, dot, float, if_else,
    if_then, instance_index, length, loop_options, mat3_join, max, model_world_matrix,
    position_local, sqrt, storage_f32, to_const, to_var, to_varying, uint, uniform_settable,
    vec4_join, vertex_index, StorageArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::testing::DeterministicRandom;
use three_rs::{
    Color, Fog, InstancedMesh, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `Math.random()` draws `new Inspector()` makes before the page's own — the
/// same five `webgpu_clearcoat` and `webgpu_mesh_batch` document.
pub const INSPECTOR_RANDOM_DRAWS: usize = 5;

const BIRDS: usize = 8192;
const SPEED_LIMIT: f64 = 9.0;
const BOUNDS: f64 = 800.0;
const BOUNDS_HALF: f64 = BOUNDS / 2.0;

/// `effectController`: the uniforms the kernels read, and what the page
/// writes into them each frame.
pub struct EffectController {
    pub separation: SettableValue,
    pub alignment: SettableValue,
    pub cohesion: SettableValue,
    pub freedom: SettableValue,
    pub now: SettableValue,
    pub delta_time: SettableValue,
    pub ray_origin: SettableValue,
    pub ray_direction: SettableValue,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub compute_velocity: ComputeFlow,
    pub compute_position: ComputeFlow,
    pub effect_controller: EffectController,
    pub pointer: Vector2,
    pub raycaster: Raycaster,
    pub bird_mesh: ObjectRef,
    /// `last`, the previous frame's `performance.now()`, ms.
    pub last: f64,
    /// The film's own clock, s; never read on the graded frame.
    pub film_time: f64,
}

/// `new BirdGeometry()`: three triangles, a body and two wings, scaled by
/// 0.2; no normals.
fn bird_geometry() -> BufferGeometry {
    let wings_span = 20.0;
    #[rustfmt::skip]
    let vertices: [f32; 27] = [
        // Body
        0.0, 0.0, -20.0,
        0.0, -8.0, 10.0,
        0.0, 0.0, 30.0,
        // Left Wing
        0.0, 0.0, -15.0,
        -wings_span, 0.0, 5.0,
        0.0, 0.0, 15.0,
        // Right Wing
        0.0, 0.0, 15.0,
        wings_span, 0.0, 5.0,
        0.0, 0.0, -15.0,
    ];
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(vertices.to_vec(), 3));
    geometry.scale(0.2, 0.2, 0.2);
    geometry
}

/// The node behind one `uniform( … )` of `effectController`.
struct Uniforms {
    alignment: NodeRef,
    separation: NodeRef,
    cohesion: NodeRef,
    delta_time: NodeRef,
    ray_origin: NodeRef,
    ray_direction: NodeRef,
}

/// `birdVertexTSL()`: flap, turn to the velocity, move to the position, and
/// project.
fn bird_vertex(
    position_storage: &StorageArray,
    velocity_storage: &StorageArray,
    phase_storage: &StorageArray,
) -> NodeRef {
    let position = to_var(None, position_local());
    let new_phase = to_var(None, phase_storage.element(instance_index()));
    let new_velocity = to_var(None, velocity_storage.element(instance_index()).normalize());

    let flap = if_then(
        vertex_index().equal(4).or(vertex_index().equal(7)),
        // flap wings
        vec![position.y().assign(new_phase.sin().mul(5.0))],
    );

    let new_position = model_world_matrix().mul(vec4_join(vec![position.clone(), float(1.0)]));

    let flip_z = new_velocity.z().mul_assign(-1.0);
    let xz = length(new_velocity.xz());
    let xyz = float(1.0);
    let x = sqrt(new_velocity.y().mul(new_velocity.y()).one_minus());

    let cosry = to_var(None, new_velocity.x().div(&xz));
    let sinry = to_var(None, new_velocity.z().div(&xz));

    let cosrz = x.div(&xyz);
    let sinrz = to_var(None, new_velocity.y().div(&xyz));

    let maty = mat3_join(vec![
        cosry.clone(),
        float(0.0),
        sinry.negate(),
        float(0.0),
        float(1.0),
        float(0.0),
        sinry.clone(),
        float(0.0),
        cosry.clone(),
    ]);

    let matz = mat3_join(vec![
        cosrz.clone(),
        sinrz.clone(),
        float(0.0),
        sinrz.negate(),
        cosrz,
        float(0.0),
        float(0.0),
        float(0.0),
        float(1.0),
    ]);

    let final_vert = to_var(None, maty.mul(matz).mul(new_position.xyz()));
    let add_position = final_vert.add_assign(position_storage.element(instance_index()));

    block(
        vec![
            position.clone(),
            new_phase,
            new_velocity,
            flap,
            flip_z,
            cosry,
            sinry,
            sinrz,
            final_vert.clone(),
            add_position,
        ],
        camera_projection_matrix()
            .mul(camera_view_matrix())
            .mul(vec4_join(vec![final_vert, float(1.0)])),
    )
}

/// `computeVelocity`, `.compute( BIRDS )`.
fn compute_velocity(
    position_storage: &StorageArray,
    velocity_storage: &StorageArray,
    u: &Uniforms,
) -> ComputeFlow {
    // Define consts
    let pi = float(std::f64::consts::PI);
    let pi_2 = pi.mul(2.0);
    let limit = to_var(Some("limit"), float(SPEED_LIMIT));

    let zone_radius = to_const(None, u.separation.add(&u.alignment).add(&u.cohesion));
    let separation_thresh = to_const(None, u.separation.div(&zone_radius));
    let alignment_thresh = to_const(None, u.separation.add(&u.alignment).div(&zone_radius));
    let zone_radius_sq = to_const(None, zone_radius.mul(&zone_radius));

    // Cache current bird's position and velocity outside the loop
    let bird_index = to_const(Some("birdIndex"), instance_index());
    let position = to_var(None, position_storage.element(&bird_index));
    let velocity = to_var(None, velocity_storage.element(&bird_index));

    // Add influence of pointer position to velocity using cached position
    let direction_to_ray = to_const(None, u.ray_origin.sub(&position));
    let projection_length = to_const(None, dot(&direction_to_ray, &u.ray_direction));
    let closest_point = to_const(
        None,
        u.ray_origin.sub(u.ray_direction.mul(&projection_length)),
    );
    let direction_to_closest_point = to_const(None, closest_point.sub(&position));
    let distance_to_closest_point = to_const(None, length(&direction_to_closest_point));
    let distance_to_closest_point_sq = to_const(
        None,
        distance_to_closest_point.mul(&distance_to_closest_point),
    );

    let ray_radius = to_const(None, float(150.0));
    let ray_radius_sq = to_const(None, ray_radius.mul(&ray_radius));

    let near_ray = if_then(
        distance_to_closest_point_sq.less_than(&ray_radius_sq),
        vec![
            velocity.add_assign(
                direction_to_closest_point.normalize().mul(
                    distance_to_closest_point_sq
                        .div(&ray_radius_sq)
                        .sub(1.0)
                        .mul(&u.delta_time)
                        .mul(100.0),
                ),
            ),
            limit.add_assign(5.0),
        ],
    );

    // Attract flocks to center
    let dir_to_center = to_var(None, position.clone());
    let squash = dir_to_center.y().mul_assign(2.5);
    let to_center = velocity.sub_assign(dir_to_center.normalize().mul(&u.delta_time).mul(5.0));

    let flock = loop_options("i", Type::U32, uint(0), uint(BIRDS as u32), "<", |i| {
        // Cache bird's position and velocity
        let bird_position = position_storage.element(i);
        let dir_to_bird = bird_position.sub(&position);
        let dist_to_bird = length(&dir_to_bird);
        let dist_to_bird_sq = dist_to_bird.mul(&dist_to_bird);

        // Determine which threshold the bird is flying within and adjust its
        // velocity accordingly
        let percent = dist_to_bird_sq.div(&zone_radius_sq);

        // Separation - Move apart for comfort
        let separation = velocity.sub_assign(
            dir_to_bird
                .normalize()
                .mul(separation_thresh.div(&percent).sub(1.0).mul(&u.delta_time)),
        );

        // Alignment - fly the same direction
        let alignment = {
            let thresh_delta = alignment_thresh.sub(&separation_thresh);
            let adjusted_percent = percent.sub(&separation_thresh).div(thresh_delta);
            let bird_velocity = velocity_storage.element(i);

            let cos_range = adjusted_percent.mul(&pi_2).cos();
            let cos_range_adjust = float(0.5).sub(cos_range.mul(0.5)).add(0.5);
            let velocity_adjust = cos_range_adjust.mul(&u.delta_time);
            velocity.add_assign(bird_velocity.normalize().mul(velocity_adjust))
        };

        // Attraction / Cohesion - move closer
        let cohesion = {
            let thresh_delta = alignment_thresh.one_minus();
            let adjusted_percent = thresh_delta
                .equal(0.0)
                .select(1.0, percent.sub(&alignment_thresh).div(&thresh_delta));

            let cos_range = adjusted_percent.mul(&pi_2).cos();
            let adj1 = cos_range.mul(-0.5);
            let adj2 = adj1.add(0.5);
            let adj3 = float(0.5).sub(adj2);

            let velocity_adjust = adj3.mul(&u.delta_time);
            velocity.add_assign(dir_to_bird.normalize().mul(velocity_adjust))
        };

        vec![
            if_then(i.equal(&bird_index), vec![continue_loop()]),
            if_then(dist_to_bird.less_than(0.0001), vec![continue_loop()]),
            // Don't apply any changes to velocity if changes if the bird is
            // outsize the zone's radius.
            if_then(
                dist_to_bird_sq.greater_than(&zone_radius_sq),
                vec![continue_loop()],
            ),
            if_else(
                percent.less_than(&separation_thresh),
                vec![separation],
                vec![if_else(
                    percent.less_than(&alignment_thresh),
                    vec![alignment],
                    vec![cohesion],
                )],
            ),
        ]
    });

    let clamp = if_then(
        length(&velocity).greater_than(&limit),
        vec![velocity.assign(velocity.normalize().mul(&limit))],
    );

    // Write back the final velocity to storage
    let write = velocity_storage.element(&bird_index).assign(&velocity);

    let mut flow = ComputeFlow::new(
        vec![
            limit.clone(),
            position.clone(),
            velocity.clone(),
            near_ray,
            dir_to_center,
            squash,
            to_center,
            flock,
            clamp,
            write,
        ],
        BIRDS,
    );
    flow.name = Some("Birds Velocity".to_string());
    flow
}

/// `computePosition`, `.compute( BIRDS )`.
fn compute_position(
    position_storage: &StorageArray,
    velocity_storage: &StorageArray,
    phase_storage: &StorageArray,
    delta_time: &NodeRef,
) -> ComputeFlow {
    let advance = position_storage.element(instance_index()).add_assign(
        velocity_storage
            .element(instance_index())
            .mul(delta_time)
            .mul(15.0),
    );

    let velocity = velocity_storage.element(instance_index());
    let phase = phase_storage.element(instance_index());

    let mod_value = phase
        .add(delta_time)
        .add(length(velocity.xz()).mul(delta_time).mul(3.0))
        .add(max(velocity.y(), 0.0).mul(delta_time).mul(6.0));
    let write = phase_storage
        .element(instance_index())
        .assign(mod_value.mod_(62.83));

    let mut flow = ComputeFlow::new(vec![advance, write], BIRDS);
    flow.name = Some("Birds Position".to_string());
    flow
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 5000.0);
    camera.node.borrow_mut().position.z = 1000.0;

    let mut scene = Scene::new();
    scene.fog = Some(Fog::new(Color::from_hex(0xffffff), 700.0, 3000.0).into());

    // Pointer

    let pointer = Vector2::new(0.0, 0.0);
    let raycaster = Raycaster::default();

    // Sky

    let mut material = MeshBasicNodeMaterial::new();
    // Use vertex positions to create atmosphere colors
    material.color_node = Some(to_varying(
        None,
        vec4_join(vec![
            float(0.25).sub(position_local().y()),
            float(-0.25).sub(position_local().y()),
            float(1.5).add(position_local().y()),
            float(1.0),
        ]),
    ));
    material.side = Side::Back;

    let mesh = Mesh::new(Rc::new(icosahedron_geometry(1.0, 6)), material);
    {
        let mut object = mesh.borrow_mut();
        let rotation = object.rotation;
        object.set_rotation(rotation.x, rotation.y, 0.75);
        object.scale.set_scalar(1200.0);
    }
    scene.add(&mesh);

    //

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);

    // Initialize position, velocity, and phase values

    let mut random = DeterministicRandom::new();
    random.skip(INSPECTOR_RANDOM_DRAWS);

    let mut position_array = vec![0f32; BIRDS * 3];
    let mut velocity_array = vec![0f32; BIRDS * 3];
    let mut phase_array = vec![0f32; BIRDS];

    for i in 0..BIRDS {
        let pos_x = random.next() * BOUNDS - BOUNDS_HALF;
        let pos_y = random.next() * BOUNDS - BOUNDS_HALF;
        let pos_z = random.next() * BOUNDS - BOUNDS_HALF;

        position_array[i * 3] = pos_x as f32;
        position_array[i * 3 + 1] = pos_y as f32;
        position_array[i * 3 + 2] = pos_z as f32;

        let vel_x = random.next() - 0.5;
        let vel_y = random.next() - 0.5;
        let vel_z = random.next() - 0.5;

        velocity_array[i * 3] = (vel_x * 10.0) as f32;
        velocity_array[i * 3 + 1] = (vel_y * 10.0) as f32;
        velocity_array[i * 3 + 2] = (vel_z * 10.0) as f32;

        phase_array[i] = 1.0;
    }

    // `instancedArray( array, 'vec3' )`; `setPBO( true )` is for the WebGL2
    // fallback only.
    let position_storage = storage_f32(&position_array, Type::Vec3);
    let velocity_storage = storage_f32(&velocity_array, Type::Vec3);
    let phase_storage = storage_f32(&phase_array, Type::F32);

    // Define Uniforms. Uniforms only need to be defined once rather than per
    // shader.

    let (separation_node, separation) = uniform_settable(Type::F32, vec![15.0]);
    let (alignment_node, alignment) = uniform_settable(Type::F32, vec![20.0]);
    let (cohesion_node, cohesion) = uniform_settable(Type::F32, vec![20.0]);
    let (_freedom_node, freedom) = uniform_settable(Type::F32, vec![0.75]);
    let (_now_node, now) = uniform_settable(Type::F32, vec![0.0]);
    let (delta_time_node, delta_time) = uniform_settable(Type::F32, vec![0.0]);
    let (ray_origin_node, ray_origin) = uniform_settable(Type::Vec3, vec![0.0, 0.0, 0.0]);
    let (ray_direction_node, ray_direction) = uniform_settable(Type::Vec3, vec![0.0, 0.0, 0.0]);

    let uniforms = Uniforms {
        alignment: alignment_node,
        separation: separation_node,
        cohesion: cohesion_node,
        delta_time: delta_time_node,
        ray_origin: ray_origin_node,
        ray_direction: ray_direction_node,
    };

    // Create geometry

    let bird_geometry = bird_geometry();

    // `new THREE.NodeMaterial()`: no `color`, so `materialColor` is `vec3( 0
    // )` and the birds are black.
    let mut bird_material = MeshBasicNodeMaterial::new();
    bird_material.color = Color::from_hex(0x000000);

    // Animate bird mesh within vertex shader, then apply position offset to
    // vertices.
    bird_material.vertex_node = Some(bird_vertex(
        &position_storage,
        &velocity_storage,
        &phase_storage,
    ));
    bird_material.side = Side::Double;

    let bird_mesh = InstancedMesh::new(Rc::new(bird_geometry), bird_material, BIRDS);
    {
        let mut object = bird_mesh.borrow_mut();
        let rotation = object.rotation;
        object.set_rotation(rotation.x, PI / 2.0, rotation.z);
        object.matrix_auto_update = false;
        object.frustum_culled = false;
        object.update_matrix();
    }

    // Define GPU Compute shaders.

    let compute_velocity = compute_velocity(&position_storage, &velocity_storage, &uniforms);
    let compute_position = compute_position(
        &position_storage,
        &velocity_storage,
        &phase_storage,
        &uniforms.delta_time,
    );

    scene.add(&bird_mesh);

    App {
        renderer,
        scene,
        camera,
        controls,
        compute_velocity,
        compute_position,
        effect_controller: EffectController {
            separation,
            alignment,
            cohesion,
            freedom,
            now,
            delta_time,
            ray_origin,
            ray_direction,
        },
        pointer,
        raycaster,
        bird_mesh,
        last: three_rs::utils::now_ms(),
        film_time: 0.0,
    }
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    let now = three_rs::utils::now_ms();
    let mut delta_time = (now - app.last) / 1000.0;

    if delta_time > 1.0 {
        delta_time = 1.0; // safety cap on large deltas
    }
    app.last = now;

    app.raycaster.set_from_camera(&app.pointer, &app.camera);

    let fx = &app.effect_controller;
    fx.now.set(vec![now]);
    fx.delta_time.set(vec![delta_time]);
    let ray = &app.raycaster.ray;
    fx.ray_origin
        .set(vec![ray.origin.x, ray.origin.y, ray.origin.z]);
    fx.ray_direction
        .set(vec![ray.direction.x, ray.direction.y, ray.direction.z]);

    app.renderer.compute(&app.compute_velocity).unwrap();
    app.renderer.compute(&app.compute_position).unwrap();

    app.renderer.render(&app.scene, &mut app.camera);

    // Move pointer away so we only affect birds when moving the mouse
    app.pointer.y = 10.0;
}

/// The page's `onPointerMove( event )` at a pointer's client position (a
/// mouse is always `isPrimary`). The next `animate()` casts the ray through
/// it, `computeVelocity` pushes the birds within 150 of the ray aside and
/// lets them fly faster, and `animate()` then moves the pointer off the
/// canvas (`pointer.y = 10`), so only a moving pointer scatters them. No
/// pointer moves on the graded frame.
pub fn pointer_move(app: &mut App, client_x: f64, client_y: f64) {
    let (width, height) = app.renderer.size();
    app.pointer.x = (client_x / width) * 2.0 - 1.0;
    app.pointer.y = 1.0 - (client_y / height) * 2.0;
}

/// One step of `delta` seconds of the film's pointer: a pointer swept
/// through the middle of the flock in a slow figure of eight, every frame,
/// as a user's hand would, so the ray keeps cutting a lane through the
/// birds. The camera stays where the page put it. Never called for the
/// graded frame.
pub fn film(app: &mut App, delta: f64) -> bool {
    app.film_time += delta;
    let (width, height) = app.renderer.size();
    let t = app.film_time * 2.0 * PI;
    let x = width * (0.5 + 0.22 * (t / 4.0).sin());
    let y = height * (0.5 + 0.18 * (t / 2.0).sin());
    pointer_move(app, x, y);
    true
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
        .unwrap_or_else(|| "target/webgpu_compute_birds.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
