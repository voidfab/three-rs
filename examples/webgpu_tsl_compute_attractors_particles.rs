//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_tsl_compute_attractors_particles.html`,
//! calling the three-rs API in the same order the page's `init()` /
//! `animate()` do.
//!
//! Under the e2e harness the viewport is 800 x 500 at a device pixel ratio of
//! 1, and the frame graded is the first `animate()`.
//!
//! # What this page is
//!
//! Three attractors, each a point with a spin axis, pull 2^18 particles. A
//! kernel run once scatters the particles over a thin 5 x 0.2 x 5 slab with a
//! small random velocity; every frame a second kernel adds each attractor's
//! gravity (`G m1 m2 / d^2` toward it) and spin (the gravity times the axis,
//! crossed with the way to the attractor), clamps the speed, damps it, moves
//! the particle by a fixed 1/60 s step and wraps it into an 8-wide box. Each
//! particle is a sprite on an `InstancedMesh`, added onto the frame, coloured
//! from violet to peach by its speed and sized by its hashed mass.
//!
//! Each attractor carries a helper (a three-quarter ring and an arrow, white,
//! double sided) and a `TransformControls` in rotate mode at size 0.5, whose
//! gizmo (the X, Y, Z, E and XYZE rings, drawn over everything) is in the
//! graded frame. The page moves an attractor only when the user drags its
//! gizmo: each gizmo's `change` listener copies its attractor's position and
//! axis into the uniform arrays ([`attractor_changed`]), and its
//! `dragging-changed` listener turns the orbit controls off for the drag.
//! [`pointer_down`], [`pointer_move`] and [`pointer_up`] are the gizmos'
//! pointer listeners for a host with a pointer; no pointer moves on the
//! graded frame. A host's [`film`] drags the gizmos as a user would.
//!
//! # `Math.random`
//!
//! The init kernel's five seeds and the mass hash's one are
//! `uint( Math.random() * 0xffffff )`, which three writes as the rounded
//! number. `new Inspector()` draws five first (five `List`s, as in
//! `webgpu_tsl_galaxy`), so the page's draws are the sixth to the eleventh of
//! [`DeterministicRandom`]: the seeds 2952395, 11127864, 8233502, 16418961,
//! 7614984 and 975641 in three's own WGSL on Metal.
//!
//! The `Inspector` panel is DOM the harness hides; the parameters it would
//! edit are plain uniforms here.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::{
    Axis, Mode, OrbitControls, Pointer, PointerType, TransformControls, TransformControlsEvent,
    TransformPointerEvent,
};
use three_rs::geometries::{cone_geometry_full, ring_geometry_full};
use three_rs::materials::{Blending, Side};
use three_rs::nodes::tsl::{
    cross, float, hash, if_then, instance_index, instanced_array, loop_n, mix, mod_, pi, to_var,
    uint, uniform_array_vec3, uniform_value, vec3, vec3_join, vec4_join, StorageArray,
    UniformArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::testing::DeterministicRandom;
use three_rs::{
    plane_geometry, AmbientLight, Color, DirectionalLight, Group, InstancedMesh, Mesh,
    MeshBasicNodeMaterial, Object3D, ObjectRef, PerspectiveCamera, Renderer, RendererParameters,
    Scene, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const count = Math.pow( 2, 18 );`
pub const COUNT: usize = 1 << 18;

/// `Math.random()` draws `new Inspector()` makes before the page's own: one
/// per `List` its tabs build (`examples/jsm/inspector/ui/List.js:11`).
pub const INSPECTOR_RANDOM_DRAWS: usize = 5;

/// `const gravityConstant = 6.67e-11;`
const GRAVITY_CONSTANT: f64 = 6.67e-11;

/// The attractors' starting positions and spin axes (the third axis is
/// normalised by the page).
const ATTRACTOR_POSITIONS: [[f64; 3]; 3] = [[-1.0, 0.0, 0.0], [1.0, 0.0, -0.5], [0.0, 0.5, 1.0]];

/// `node.toVar()` with no name: three's `nodeVarN`.
trait ToVarAnon {
    fn to_var_anon(&self) -> NodeRef;
}

impl ToVarAnon for NodeRef {
    fn to_var_anon(&self) -> NodeRef {
        to_var(None, self.clone())
    }
}

/// `uint( Math.random() * 0xffffff )`: three generates a `uint` constant as
/// `Math.round( value )`.
fn random_uint(random: &mut DeterministicRandom) -> NodeRef {
    uint((random.next() * f64::from(0xFF_FFFF_u32)).round() as u32)
}

/// `hash( instanceIndex.add( uint( Math.random() * 0xffffff ) ) )`.
fn random_hash(random: &mut DeterministicRandom) -> NodeRef {
    hash(instance_index().add(random_uint(random)))
}

/// The page's buffers, uniforms and kernels.
pub struct Particles {
    pub positions: StorageArray,
    pub velocities: StorageArray,
    /// `attractorsPositions`.
    pub attractors_positions: UniformArray,
    /// `attractorsRotationAxes`.
    pub attractors_rotation_axes: UniformArray,
    /// `uniform( 1e7 )`
    pub attractor_mass: NodeRef,
    /// `uniform( 1e4 )`
    pub particle_global_mass: NodeRef,
    /// `uniform( 1 )`
    pub time_scale: NodeRef,
    /// `uniform( 2.75 )`
    pub spinning_strength: NodeRef,
    /// `uniform( 8 )`
    pub max_speed: NodeRef,
    /// `uniform( 0.1 )`
    pub velocity_damping: NodeRef,
    /// `uniform( 0.008 )`
    pub scale: NodeRef,
    /// `uniform( 8 )`
    pub bound_half_extent: NodeRef,
    /// `uniform( color( '#5900ff' ) )`
    pub color_a: NodeRef,
    /// `uniform( color( '#ffa575' ) )`
    pub color_b: NodeRef,
    /// `particleMassMultiplier`, the hashed mass in [0.25, 1], shared by the
    /// update kernel and the sprite's scale.
    pub particle_mass_multiplier: NodeRef,
    /// `initCompute`.
    pub init: ComputeFlow,
    /// `updateCompute`, `Update Particles`.
    pub update: ComputeFlow,
}

/// The rotation axes the page starts with: up, up, and ( 1, 0, -0.5 )
/// normalised.
pub fn attractor_axes() -> [Vector3; 3] {
    let mut third = Vector3::new(1.0, 0.0, -0.5);
    third.normalize();
    [
        Vector3::new(0.0, 1.0, 0.0),
        Vector3::new(0.0, 1.0, 0.0),
        third,
    ]
}

/// `sphericalToVec3( phi, theta )`, inlined as three inlines a `Fn` with no
/// layout.
fn spherical_to_vec3(phi: NodeRef, theta: NodeRef) -> NodeRef {
    let sin_phi_radius = phi.sin();
    vec3_join(vec![
        sin_phi_radius.mul(theta.sin()),
        phi.cos(),
        sin_phi_radius.mul(theta.cos()),
    ])
}

/// The buffers, the uniforms and both kernels. `random` stands at the draw
/// after the Inspector's.
pub fn particles(random: &mut DeterministicRandom) -> Particles {
    let axes = attractor_axes();
    let attractors_positions = uniform_array_vec3(&ATTRACTOR_POSITIONS);
    let attractors_rotation_axes = uniform_array_vec3(&axes.map(|a| [a.x, a.y, a.z]));
    let attractors_length = uniform_value(Type::U32, vec![ATTRACTOR_POSITIONS.len() as f64]);

    let attractor_mass = uniform_value(Type::F32, vec![1e7]);
    let particle_global_mass = uniform_value(Type::F32, vec![1e4]);
    let time_scale = uniform_value(Type::F32, vec![1.0]);
    let spinning_strength = uniform_value(Type::F32, vec![2.75]);
    let max_speed = uniform_value(Type::F32, vec![8.0]);
    let velocity_damping = uniform_value(Type::F32, vec![0.1]);
    let scale = uniform_value(Type::F32, vec![0.008]);
    let bound_half_extent = uniform_value(Type::F32, vec![8.0]);
    let a = Color::from_hex(0x5900ff);
    let b = Color::from_hex(0xffa575);
    let color_a = uniform_value(Type::Vec3, vec![a.r, a.g, a.b]);
    let color_b = uniform_value(Type::Vec3, vec![b.r, b.g, b.b]);

    let positions = instanced_array(COUNT, Type::Vec3);
    let velocities = instanced_array(COUNT, Type::Vec3);

    // init compute

    let init = {
        let position = positions.element(instance_index());
        let velocity = velocities.element(instance_index());

        let base_position = vec3_join(vec![
            random_hash(random),
            random_hash(random),
            random_hash(random),
        ])
        .sub(float(0.5))
        .mul(vec3(5.0, 0.2, 5.0));

        let phi = random_hash(random).mul(pi()).mul(2.0);
        let theta = random_hash(random).mul(pi());
        let base_velocity = spherical_to_vec3(phi, theta).mul(0.05);

        ComputeFlow::new(
            vec![
                position.assign(base_position),
                velocity.assign(base_velocity),
            ],
            COUNT,
        )
    };

    // update compute

    let particle_mass_multiplier = random_hash(random)
        .remap(float(0.25), float(1.0), float(0.0), float(1.0))
        .to_var_anon();
    let particle_mass = particle_mass_multiplier
        .mul(particle_global_mass.clone())
        .to_var_anon();

    let update = {
        let delta = float(1.0 / 60.0).mul(time_scale.clone()).to_var_anon();
        let position = positions.element(instance_index());
        let velocity = velocities.element(instance_index());

        // force

        let force = vec3(0.0, 0.0, 0.0).to_var_anon();

        let force_loop = loop_n("i", attractors_length, |i| {
            let attractor_position = attractors_positions.element_xyz(i.clone());
            let attractor_rotation_axis = attractors_rotation_axes.element_xyz(i.clone());
            let to_attractor = attractor_position.sub(position.clone());
            let distance = to_attractor.length();
            let direction = to_attractor.normalize();

            // gravity
            let gravity_strength = attractor_mass
                .mul(particle_mass.clone())
                .mul(GRAVITY_CONSTANT)
                .div(distance.pow(2.0))
                .to_var_anon();
            let gravity_force = direction.mul(gravity_strength.clone());

            // spinning
            let spinning_force = attractor_rotation_axis
                .mul(gravity_strength)
                .mul(spinning_strength.clone());
            let spinning_velocity = cross(spinning_force, to_attractor);

            vec![
                force.add_assign(gravity_force),
                force.add_assign(spinning_velocity),
            ]
        });

        // velocity

        let speed = velocity.length();

        // position

        let half_half_extent = bound_half_extent.div(2.0).to_var_anon();

        // Inside a `Fn`, `toVar()` puts the var's assignment on the stack
        // where it is made, so `delta` and `force` are set before the loop
        // and `halfHalfExtent` after the move; the port lists them as
        // statements there. (`force` first built inside the loop would be
        // reset on every pass and be another var after it.)
        let mut update = ComputeFlow::new(
            vec![
                delta.clone(),
                force.clone(),
                force_loop,
                velocity.add_assign(force.mul(delta.clone())),
                if_then(
                    speed.greater_than(max_speed.clone()),
                    vec![velocity.assign(velocity.normalize().mul(max_speed.clone()))],
                ),
                velocity.mul_assign(velocity_damping.one_minus()),
                position.add_assign(velocity.mul(delta)),
                // box loop
                half_half_extent.clone(),
                position.assign(
                    mod_(
                        position.add(half_half_extent.clone()),
                        bound_half_extent.clone(),
                    )
                    .sub(half_half_extent),
                ),
            ],
            COUNT,
        );
        update.name = Some("Update Particles".to_string());
        update
    };

    Particles {
        positions,
        velocities,
        attractors_positions,
        attractors_rotation_axes,
        attractor_mass,
        particle_global_mass,
        time_scale,
        spinning_strength,
        max_speed,
        velocity_damping,
        scale,
        bound_half_extent,
        color_a,
        color_b,
        particle_mass_multiplier,
        init,
        update,
    }
}

/// The page's sprite material: the particle's position from the position
/// buffer, its colour from its speed, its size from its mass.
pub fn particles_material(particles: &Particles) -> MeshBasicNodeMaterial {
    //   new THREE.SpriteNodeMaterial( { blending: THREE.AdditiveBlending, depthWrite: false } )
    let mut material = MeshBasicNodeMaterial::sprite();
    material.blending = Blending::Additive;
    material.depth_write = false;

    material.position_node = Some(particles.positions.to_attribute());

    let velocity = particles.velocities.to_attribute();
    let speed = velocity.length();
    let color_mix = speed.div(particles.max_speed.clone()).smoothstep(0.0, 0.5);
    let final_color = mix(
        particles.color_a.clone(),
        particles.color_b.clone(),
        color_mix,
    );
    material.color_node = Some(vec4_join(vec![final_color, float(1.0)]));

    material.scale_node = Some(
        particles
            .particle_mass_multiplier
            .mul(particles.scale.clone()),
    );
    material
}

/// One attractor: the object the gizmo turns, its helper and its controls.
pub struct Attractor {
    /// `attractor.reference`.
    pub reference: ObjectRef,
    /// `attractor.helper`.
    pub helper: ObjectRef,
    /// `attractor.controls`.
    pub controls: TransformControls,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub attractors: Vec<Attractor>,
    pub particles: Particles,
    pub mesh: ObjectRef,
    /// The film's clock and the gizmo drag it holds, never set on the graded
    /// frame.
    pub film_time: f64,
    pub film_drag: Option<FilmDrag>,
}

/// A drag the film holds on one gizmo: where the pointer went down, in client
/// pixels, and when.
#[derive(Clone, Copy, Debug)]
pub struct FilmDrag {
    pub attractor: usize,
    pub x: f64,
    pub y: f64,
    pub from: f64,
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(25.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(3.0, 5.0, 8.0);

    let scene = Scene::new();

    // ambient light

    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 0.5));

    // directional light

    let directional_light = DirectionalLight::new(Color::from_hex(0xffffff), 1.5);
    directional_light.borrow_mut().position.set(4.0, 2.0, 0.0);
    scene.add(&directional_light);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.set_clear_color(Color::from_hex(0x000000), 1.0);

    // `renderer.inspector = new Inspector()`: its only effect on the graded
    // frame is the five `Math.random` draws it makes.
    let mut random = DeterministicRandom::new();
    random.skip(INSPECTOR_RANDOM_DRAWS);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.min_distance = 0.1;
    controls.max_distance = 50.0;

    // attractors

    let axes = attractor_axes();
    let helpers_ring_geometry = Rc::new(ring_geometry_full(1.0, 1.02, 32, 1, 0.0, PI * 1.5));
    let helpers_arrow_geometry = Rc::new(cone_geometry_full(0.1, 0.4, 12, 1, false, 0.0, PI * 2.0));
    let mut helpers_material = MeshBasicNodeMaterial::new();
    helpers_material.side = Side::Double;

    let mut attractors = Vec::new();
    for (position, orientation) in ATTRACTOR_POSITIONS.iter().zip(axes) {
        let reference = Object3D::new_node();
        {
            let mut r = reference.borrow_mut();
            r.position.set(position[0], position[1], position[2]);
            r.quaternion
                .set_from_unit_vectors(&Vector3::new(0.0, 1.0, 0.0), &orientation);
        }
        scene.add(&reference);

        let helper = Group::new();
        helper.borrow_mut().scale.set_scalar(0.325);
        reference.add(&helper);

        let ring = Mesh::new(helpers_ring_geometry.clone(), helpers_material.clone());
        ring.borrow_mut().set_rotation(-PI * 0.5, 0.0, 0.0);
        helper.add(&ring);

        let arrow = Mesh::new(helpers_arrow_geometry.clone(), helpers_material.clone());
        {
            let mut a = arrow.borrow_mut();
            a.position.x = 1.0;
            a.position.z = 0.2;
            a.set_rotation(PI * 0.5, 0.0, 0.0);
        }
        helper.add(&arrow);

        let mut transform = TransformControls::new();
        transform.set_element_size(INNER_WIDTH, INNER_HEIGHT);
        transform.set_mode(Mode::Rotate);
        transform.set_size(0.5);
        transform.attach(&reference);
        // `attractor.controls.visible = true; enabled = visible;`
        transform.enabled = true;
        scene.add(transform.get_helper());

        attractors.push(Attractor {
            reference,
            helper,
            controls: transform,
        });
    }

    // particles

    let particles = particles(&mut random);

    // `reset()`
    renderer.compute(&particles.init).unwrap();

    let material = particles_material(&particles);

    // mesh

    let mesh = InstancedMesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material, COUNT);
    scene.add(&mesh);

    App {
        renderer,
        scene,
        camera,
        controls,
        attractors,
        particles,
        mesh,
        film_time: 0.0,
        film_drag: None,
    }
}

/// The page's `animate()`. The gizmos' `updateMatrixWorld` overrides, which
/// three's renderer runs inside `render()`, are each controls' `update()`,
/// after the camera has moved.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera, None);

    app.renderer.compute(&app.particles.update).unwrap();
    for attractor in &mut app.attractors {
        attractor.controls.update(&mut app.camera);
    }
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The `change` listener of attractor `index`'s gizmo:
///
/// ```js
/// attractor.position.copy( attractor.reference.position );
/// attractor.orientation.copy( new THREE.Vector3( 0, 1, 0 ).applyQuaternion( attractor.reference.quaternion ) );
/// ```
///
/// `attractor.position` and `attractor.orientation` are the very `Vector3`s
/// in `attractorsPositions.array` and `attractorsRotationAxes.array`, so the
/// copies are writes to the arrays, which the next `compute` uploads.
pub fn attractor_changed(app: &mut App, index: usize) {
    let (position, quaternion) = {
        let r = app.attractors[index].reference.borrow();
        (r.position, r.quaternion)
    };
    let mut orientation = Vector3::new(0.0, 1.0, 0.0);
    orientation.apply_quaternion(&quaternion);
    app.particles
        .attractors_positions
        .set(index, &[position.x, position.y, position.z]);
    app.particles
        .attractors_rotation_axes
        .set(index, &[orientation.x, orientation.y, orientation.z]);
}

/// Each gizmo's listeners for the events its handler sent, in the order three
/// dispatches them: `dragging-changed` turns the orbit controls off for the
/// drag, `change` copies the attractor into the arrays.
fn dispatch(app: &mut App, index: usize, events: &[TransformControlsEvent]) {
    for event in events {
        match event {
            TransformControlsEvent::PropertyChanged("dragging") => {
                app.controls.enabled = !app.attractors[index].controls.dragging();
            }
            TransformControlsEvent::Change => attractor_changed(app, index),
            _ => {}
        }
    }
}

fn mouse(button: i32, x: f64, y: f64) -> TransformPointerEvent {
    TransformPointerEvent {
        pointer_type: PointerType::Mouse,
        button,
        x,
        y,
    }
}

/// `pointerdown` on the canvas at a client position, through every gizmo's
/// listener in the order the page made them. (The orbit controls, made
/// first, take the host's pointer through [`controls_and_camera`], as on
/// every page; a drag that starts on a gizmo turns them off.)
pub fn pointer_down(app: &mut App, x: f64, y: f64) {
    for index in 0..app.attractors.len() {
        let events = app.attractors[index]
            .controls
            .on_pointer_down(&mouse(0, x, y), &mut app.camera);
        dispatch(app, index, &events);
    }
}

/// `pointermove` on the canvas at a client position: each gizmo hovers, and
/// the one held drags its attractor.
pub fn pointer_move(app: &mut App, x: f64, y: f64) {
    for index in 0..app.attractors.len() {
        let events = app.attractors[index]
            .controls
            .on_pointer_move(&mouse(-1, x, y), &mut app.camera);
        dispatch(app, index, &events);
    }
}

/// `pointerup` on the canvas at a client position.
pub fn pointer_up(app: &mut App, x: f64, y: f64) {
    for index in 0..app.attractors.len() {
        let events = app.attractors[index]
            .controls
            .on_pointer_up(&mouse(0, x, y));
        dispatch(app, index, &events);
    }
}

/// How long the film holds each drag, and the whole cycle, s.
const FILM_DRAG_S: f64 = 3.0;
const FILM_CYCLE_S: f64 = 4.0;
/// How far each drag carries the pointer, client pixels right and down.
const FILM_DRAG_PX: (f64, f64) = (110.0, 70.0);

/// A client position over attractor `index`'s X or Z ring (the rings that
/// tilt its axis), found as a user's mouse would find it: hovering out from
/// the attractor's centre on screen until the gizmo lights a ring.
fn film_grab(app: &mut App, index: usize) -> Option<(f64, f64)> {
    let (width, height) = app.renderer.size();
    let mut centre = app.attractors[index].reference.borrow().position;
    centre.project(&app.camera);
    let cx = (centre.x + 1.0) / 2.0 * width;
    let cy = (1.0 - centre.y) / 2.0 * height;
    for step in 1..60 {
        let radius = f64::from(step) * 2.0;
        for turn in 0..36 {
            let angle = f64::from(turn) * PI / 18.0;
            let (x, y) = (cx + radius * angle.cos(), cy + radius * angle.sin());
            let pointer = Pointer {
                x: x / width * 2.0 - 1.0,
                y: -(y / height) * 2.0 + 1.0,
                button: -1,
            };
            let controls = &mut app.attractors[index].controls;
            controls.pointer_hover(Some(&pointer), &app.camera);
            if matches!(controls.axis(), Some(Axis::X | Axis::Z)) {
                return Some((x, y));
            }
        }
    }
    None
}

/// A host's film, never the graded frame: three's page moves an attractor
/// only under the user's drag, so every four seconds the film takes the
/// next attractor's gizmo by its X or Z ring and drags it for three seconds,
/// as a user's mouse would. The ring tilts the attractor, its `change`
/// listener writes the new axis into `attractorsRotationAxes`, and the
/// particles' swirl turns with it.
pub fn film(app: &mut App, delta: f64) -> bool {
    let t = app.film_time;
    app.film_time += delta;
    if let Some(drag) = app.film_drag {
        let held = t - drag.from;
        if held >= FILM_DRAG_S {
            pointer_up(app, drag.x + FILM_DRAG_PX.0, drag.y + FILM_DRAG_PX.1);
            app.film_drag = None;
        } else {
            let k = held / FILM_DRAG_S;
            pointer_move(
                app,
                drag.x + FILM_DRAG_PX.0 * k,
                drag.y + FILM_DRAG_PX.1 * k,
            );
        }
        return true;
    }
    // A grab is tried through the first second of each cycle: until the
    // first `animate()` has placed the gizmos, no ring is under the pointer.
    let cycle = (t / FILM_CYCLE_S).floor();
    if t - cycle * FILM_CYCLE_S < 1.0 {
        let index = (cycle as usize) % app.attractors.len();
        if let Some((x, y)) = film_grab(app, index) {
            pointer_move(app, x, y);
            pointer_down(app, x, y);
            if app.attractors[index].controls.dragging() {
                app.film_drag = Some(FilmDrag {
                    attractor: index,
                    x,
                    y,
                    from: t,
                });
            }
        }
    }
    true
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
    for attractor in &mut app.attractors {
        attractor.controls.set_element_size(width, height);
    }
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
        .unwrap_or_else(|| "target/webgpu_tsl_compute_attractors_particles.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
