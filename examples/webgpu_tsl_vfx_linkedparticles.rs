//! Port of `three.js/examples/webgpu_tsl_vfx_linkedparticles.html`, calling
//! the three-rs API in the same order the page's `init()` and `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js. Three's
//! page is based on Christophe Choffel's `webgpu-tsl-linkedparticles`
//! experiment (MIT).
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and the frame graded is the first
//! `animate()`.
//!
//! # What this page is
//!
//! 8192 particles live in two storage buffers (position and life in one
//! `vec4`, velocity in the other). Each frame two kernels run:
//!
//! * **`updateParticles`**, one invocation per particle: a live particle is
//!   pushed by a MaterialX fractal-noise turbulence field scaled by its life,
//!   damped by the friction, moved and aged; it then finds its two nearest
//!   live neighbours (a loop over every particle) and writes two thin quads,
//!   one to each, into the links' vertex buffer, coloured by its own hue and
//!   faded by the smaller life of the pair.
//! * **`spawnParticles`**, five invocations: five particles from a ring index
//!   come alive along the segment from the previous spawn point to the
//!   current one, each flung out on a hashed direction.
//!
//! The spawn point follows the pointer: the pointer's ray meets a plane
//! through the origin ([`pointer_move`]; the page turns the plane's normal by
//! the camera's rotation every frame), and the spawn point eases a tenth of
//! the way there each frame. The particles are additive sprites on an
//! `InstancedMesh`, hued by a fractal noise of their index plus a rotating
//! offset and pulsing on the clock; the links are one indexed mesh whose
//! positions and colours *are* the kernel's storage buffers. A flat-shaded,
//! black, metallic inverted icosahedron of radius 100 surrounds them, lit by
//! a point light of 3000 circling on the clock, and the scene pass gets
//! `bloom( 0.75, 0.1, 0.5 )` under ACES. The orbit controls turn on their
//! own (`autoRotate`).
//!
//! **The graded frame** is the first `animate()` under a pinned clock: the
//! update kernel finds no live particle (it runs before the spawn), the five
//! new particles sit at the origin with a life of 1, where `pcurve( 1 - life,
//! 8, 1 )` is 0, so they are black and add nothing, and every link has an
//! opacity of 0. What three draws is the lit shell. The particles, their
//! links and the trail are what a host's [`film`] shows, moving the pointer
//! as a user would.
//!
//! The `Inspector` and its parameter panel draw nothing into the frame and
//! are left out; the uniforms keep the panel's starting values.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::{ArrayKind, ObjectRef, Raycaster, StorageBufferAttribute};
use three_rs::geometries::icosahedron_geometry;
use three_rs::materials::{Blending, MeshBasicNodeMaterial, Side, ToneMapping};
use three_rs::math::{Plane, Vector2};
use three_rs::nodes::display::{bloom, BloomNode};
use three_rs::nodes::materialx::{mx_fractal_noise_float, mx_fractal_noise_vec3};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    color, float, hash, hue, if_else_if, if_then, instance_index, instanced_array, loop_n, max,
    mix, pcurve, step, storage, time, to_var, two_pi, uniform_settable, uniform_value, uv,
    vec2_join, vec3, StorageArray,
};
use three_rs::nodes::tsl::{delta_time, pi as tsl_pi};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::{
    pass, plane_geometry, BufferGeometry, Color, InstancedMesh, Matrix4, Mesh,
    MeshStandardNodeMaterial, PassNode, PerspectiveCamera, PointLight, RenderPipeline, Renderer,
    RendererParameters, Scene, Timer, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const nbParticles = Math.pow( 2, 13 );`
pub const NB_PARTICLES: usize = 1 << 13;

/// The uniforms the page's panel would edit, the ones its `animate()` writes,
/// and the kernels' storage.
pub struct Particles {
    /// `particlePositions`: `xyz` the position, `w` the life (below 0 dead).
    pub positions: StorageArray,
    /// `particleVelocities`.
    pub velocities: StorageArray,
    /// `linksVerticesSBA`, the links' `position` attribute.
    pub links_vertices: StorageBufferAttribute,
    /// `linksColorsSBA`, the links' `color` attribute.
    pub links_colors: StorageBufferAttribute,
    /// `uniform( 0.0 )`, the hue's rotating offset.
    pub color_offset: SettableValue,
    /// `uniform( 0 )`, the ring index the next spawn starts at.
    pub spawn_index: SettableValue,
    /// `uniform( vec3( 0.0 ) )`, where this frame's spawn ends.
    pub spawn_position: SettableValue,
    /// `uniform( vec3( 0.0 ) )`, where it starts.
    pub previous_spawn_position: SettableValue,
    /// `updateParticles`, `Update Particles`.
    pub update: ComputeFlow,
    /// `spawnParticles`, `Spawn Particles`.
    pub spawn: ComputeFlow,
}

/// The panel's starting values (`timeScale`, `nbToSpawn`, `colorRotationSpeed`).
const TIME_SCALE: f64 = 1.0;
const NB_TO_SPAWN: usize = 5;
const COLOR_ROTATION_SPEED: f64 = 1.0;

/// The page's uniforms that the panel alone would change, as nodes.
struct Uniforms {
    time_scale: NodeRef,
    particle_lifetime: NodeRef,
    particle_size: NodeRef,
    links_width: NodeRef,
    color_offset: NodeRef,
    color_variance: NodeRef,
    spawn_index: NodeRef,
    nb_to_spawn: NodeRef,
    spawn_position: NodeRef,
    previous_spawn_position: NodeRef,
    turb_frequency: NodeRef,
    turb_amplitude: NodeRef,
    turb_octaves: NodeRef,
    turb_lacunarity: NodeRef,
    turb_gain: NodeRef,
    turb_friction: NodeRef,
}

/// `getInstanceColor( i )`: `hue( color( 0x0000ff ), colorOffset.add(
/// mx_fractal_noise_float( i.toFloat().mul( .1 ), 2, 2.0, 0.5,
/// colorVariance ) ) )`. The noise's position is a float, which three's
/// `mx_fractal_noise_float` takes as `vec3( p )`.
fn instance_color(u: &Uniforms, i: NodeRef) -> NodeRef {
    let p = i.to_float().mul(0.1).to(Type::Vec3);
    hue(
        color(0x0000ff),
        u.color_offset.add(mx_fractal_noise_float(
            p,
            float(2.0),
            float(2.0),
            float(0.5),
            u.color_variance.clone(),
        )),
    )
}

/// The storage buffers and the two kernels, as the page's `init()` builds
/// them.
fn particles(renderer: &mut Renderer, u: &Uniforms, cells: [SettableValue; 4]) -> Particles {
    // storage buffers
    let positions = instanced_array(NB_PARTICLES, Type::Vec4);
    let velocities = instanced_array(NB_PARTICLES, Type::Vec4);

    // init particles buffers
    {
        let position = positions.element(instance_index());
        let init = ComputeFlow::new(
            vec![
                position.xyz().assign(vec3(10000.0, 10000.0, 10000.0)),
                // `.w.assign( vec3( - 1.0 ) )`: the `vec3` is converted to the
                // `float` it is assigned to, its `x`.
                position.w().assign(float(-1.0)),
            ],
            NB_PARTICLES,
        );
        renderer.compute(&init).unwrap();
    }

    // storage buffers attributes for the links
    let nb_vertices = NB_PARTICLES * 8;
    let links_vertices = StorageBufferAttribute::new(nb_vertices, 4, ArrayKind::F32);
    let links_colors = StorageBufferAttribute::new(nb_vertices, 4, ArrayKind::F32);

    // compute nodes
    let update = {
        let element = positions.element(instance_index());
        let position = element.xyz();
        let life = element.w();
        let velocity = velocities.element(instance_index()).xyz();
        let dt = delta_time().mul(0.1).mul(u.time_scale.clone());

        // first we update the particles positions and velocities
        // velocity comes from a turbulence field, and is multiplied by the
        // particle lifetime so that it slows down over time
        let local_vel = mx_fractal_noise_vec3(
            position.mul(u.turb_frequency.clone()),
            u.turb_octaves.clone(),
            u.turb_lacunarity.clone(),
            u.turb_gain.clone(),
            u.turb_amplitude.clone(),
        )
        .mul(life.add(0.01));

        // then we find the two closest particles and set a quad to each of them
        let closest_dist1 = to_var(None, float(10000.0));
        let closest_pos1 = to_var(None, vec3(0.0, 0.0, 0.0));
        let closest_life1 = to_var(None, float(0.0));
        let closest_dist2 = to_var(None, float(10000.0));
        let closest_pos2 = to_var(None, vec3(0.0, 0.0, 0.0));
        let closest_life2 = to_var(None, float(0.0));

        let search = loop_n("i", float(NB_PARTICLES as f64).to_int(), |i| {
            let other_part = positions.element(i.clone());
            let other_position = other_part.xyz();
            let dist = position.sub(other_position.clone()).length_sq();
            let more_than_zero = dist.greater_than(0.0);
            vec![if_then(
                i.not_equal(instance_index())
                    .and(other_part.w().greater_than(0.0)),
                vec![if_else_if(
                    dist.less_than(closest_dist1.clone())
                        .and(more_than_zero.clone()),
                    vec![
                        closest_dist1.assign(dist.clone()),
                        closest_pos1.assign(other_position.clone()),
                        closest_life1.assign(other_part.w()),
                    ],
                    dist.less_than(closest_dist2.clone()).and(more_than_zero),
                    vec![
                        closest_dist2.assign(dist),
                        closest_pos2.assign(other_position),
                        closest_life2.assign(other_part.w()),
                    ],
                )],
            )]
        });

        // then we update the links correspondingly
        let links_positions = storage(&links_vertices, Type::Vec4, nb_vertices);
        let links_colors_storage = storage(&links_colors, Type::Vec4, nb_vertices);
        let first_link_index = instance_index().mul(8u32);
        let second_link_index = first_link_index.add(4u32);
        let corner = |base: &NodeRef, k: u32| links_positions.element(base.add(k));
        let width = u.links_width.clone();

        let mut statements = vec![
            velocity.add_assign(local_vel),
            velocity.mul_assign(u.turb_friction.one_minus()),
            position.add_assign(velocity.mul(dt.clone())),
            // then we decrease the lifetime
            life.sub_assign(dt.mul(u.particle_lifetime.reciprocal())),
            closest_dist1.clone(),
            closest_pos1.clone(),
            closest_life1.clone(),
            closest_dist2.clone(),
            closest_pos2.clone(),
            closest_life2.clone(),
            search,
        ];
        for (base, closest) in [
            (&first_link_index, &closest_pos1),
            (&second_link_index, &closest_pos2),
        ] {
            statements.extend([
                corner(base, 0).xyz().assign(position.clone()),
                corner(base, 0).y().add_assign(width.clone()),
                corner(base, 1).xyz().assign(position.clone()),
                corner(base, 1).y().add_assign(width.negate()),
                corner(base, 2).xyz().assign(closest.clone()),
                corner(base, 2).y().add_assign(width.negate()),
                corner(base, 3).xyz().assign(closest.clone()),
                corner(base, 3).y().add_assign(width.clone()),
            ]);
        }

        // colors are the same for all vertices of both quads
        let link_color = instance_color(u, instance_index());

        // store the minimum lifetime of the closest particles in the w
        // component of colors
        let l1 = max(float(0.0), closest_life1.min(life.clone())).pow(0.8);
        let l2 = max(float(0.0), closest_life2.min(life.clone())).pow(0.8);

        statements.push(loop_n("i", float(4.0).to_int(), |i| {
            let first = links_colors_storage.element(first_link_index.add(i.to_uint()));
            let second = links_colors_storage.element(second_link_index.add(i.to_uint()));
            vec![
                first.xyz().assign(link_color.clone()),
                first.w().assign(l1),
                second.xyz().assign(link_color),
                second.w().assign(l2),
            ]
        }));

        let mut update = ComputeFlow::new(
            vec![if_then(life.greater_than(0.0), statements)],
            NB_PARTICLES,
        );
        update.name = Some("Update Particles".to_string());
        update
    };

    let spawn = {
        let particle_index = to_var(
            None,
            u.spawn_index
                .add(instance_index().to_float())
                .mod_(float(NB_PARTICLES as f64))
                .to_int(),
        );
        let element = positions.element(particle_index.clone());
        let position = element.xyz();
        let life = element.w();
        let velocity = velocities.element(particle_index.clone()).xyz();

        // random spherical direction
        let r_range = float(0.01);
        let r_theta = hash(particle_index.clone()).mul(two_pi());
        let r_phi = hash(particle_index.add(1)).mul(tsl_pi());
        let rx = r_theta.sin().mul(r_phi.cos());
        let ry = r_theta.sin().mul(r_phi.sin());
        let rz = r_theta.cos();
        let r_dir = vec3_of(rx, ry, rz);

        // position is interpolated between the previous cursor position and
        // the current one over the number of particles spawned
        let pos = mix(
            u.previous_spawn_position.clone(),
            u.spawn_position.clone(),
            instance_index()
                .to_float()
                .div(u.nb_to_spawn.sub(1.0).to_float())
                .clamp(0.0, 1.0),
        );

        let mut spawn = ComputeFlow::new(
            vec![
                particle_index,
                life.assign(float(1.0)), // sets it alive
                position.assign(pos.add(r_dir.mul(r_range))),
                // start in that direction
                velocity.assign(r_dir.mul(5.0)),
            ],
            NB_TO_SPAWN,
        );
        spawn.name = Some("Spawn Particles".to_string());
        spawn
    };

    let [color_offset, spawn_index, spawn_position, previous_spawn_position] = cells;
    Particles {
        positions,
        velocities,
        links_vertices,
        links_colors,
        color_offset,
        spawn_index,
        spawn_position,
        previous_spawn_position,
        update,
        spawn,
    }
}

fn vec3_of(x: NodeRef, y: NodeRef, z: NodeRef) -> NodeRef {
    three_rs::nodes::tsl::vec3_join(vec![x, y, z])
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub timer: Timer,
    pub light: ObjectRef,
    pub particles: Particles,
    pub scene_pass: PassNode,
    pub bloom_pass: BloomNode,
    pub render_pipeline: RenderPipeline,
    /// `screenPointer`, in normalized device coordinates.
    pub screen_pointer: Vector2,
    /// `scenePointer`, where the pointer's ray last met the plane.
    pub scene_pointer: Vector3,
    /// `raycastPlane`, `( 0, 0, 1 )` through the origin to begin with.
    pub raycast_plane: Plane,
    pub raycaster: Raycaster,
    /// `spawnIndex.value`, as the page keeps it.
    pub spawn_index: usize,
    /// `spawnPosition.value` and `previousSpawnPosition.value`.
    pub spawn_position: Vector3,
    pub previous_spawn_position: Vector3,
    /// `colorOffset.value`.
    pub color_offset: f64,
    /// The film's own clock, s; never read on the graded frame.
    pub film_time: f64,
}

pub fn init() -> App {
    let camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 200.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);

    let scene = Scene::new();

    // `timer.connect( document )` registers a visibility listener only.
    let timer = Timer::new();

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_clear_color(Color::from_hex(0x14171a), 1.0);
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    // Set before the `RenderPipeline` is built, so the tone mapper is in the
    // output quad's shader (`docs/postprocessing.md`).
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    // the page's uniforms
    let (color_offset_node, color_offset) = uniform_settable(Type::F32, vec![0.0]);
    let (spawn_index_node, spawn_index) = uniform_settable(Type::F32, vec![0.0]);
    let (spawn_position_node, spawn_position) = uniform_settable(Type::Vec3, vec![0.0, 0.0, 0.0]);
    let (previous_spawn_position_node, previous_spawn_position) =
        uniform_settable(Type::Vec3, vec![0.0, 0.0, 0.0]);
    let u = Uniforms {
        time_scale: uniform_value(Type::F32, vec![TIME_SCALE]),
        particle_lifetime: uniform_value(Type::F32, vec![0.5]),
        particle_size: uniform_value(Type::F32, vec![1.0]),
        links_width: uniform_value(Type::F32, vec![0.005]),
        color_offset: color_offset_node,
        color_variance: uniform_value(Type::F32, vec![2.0]),
        spawn_index: spawn_index_node,
        nb_to_spawn: uniform_value(Type::F32, vec![NB_TO_SPAWN as f64]),
        spawn_position: spawn_position_node,
        previous_spawn_position: previous_spawn_position_node,
        turb_frequency: uniform_value(Type::F32, vec![0.5]),
        turb_amplitude: uniform_value(Type::F32, vec![0.5]),
        turb_octaves: uniform_value(Type::F32, vec![2.0]),
        turb_lacunarity: uniform_value(Type::F32, vec![2.0]),
        turb_gain: uniform_value(Type::F32, vec![0.5]),
        turb_friction: uniform_value(Type::F32, vec![0.01]),
    };

    // Particles
    let particles = particles(
        &mut renderer,
        &u,
        [
            color_offset,
            spawn_index,
            spawn_position,
            previous_spawn_position,
        ],
    );

    // particles output
    let particle_quad_size = 0.05;
    let particle_geom = plane_geometry(particle_quad_size, particle_quad_size, 1, 1);

    let mut particle_material = MeshBasicNodeMaterial::sprite();
    particle_material.blending = Blending::Additive;
    particle_material.depth_write = false;
    particle_material.position_node = Some(particles.positions.to_attribute());
    particle_material.scale_node = Some(vec2_join(vec![
        u.particle_size.clone(),
        u.particle_size.clone(),
    ]));
    let velocity_attribute = particles.velocities.to_attribute();
    particle_material.rotation_node = Some(velocity_attribute.y().atan2(velocity_attribute.x()));

    particle_material.color_node = Some({
        let life = particles.positions.to_attribute().w();
        let mod_life = pcurve(life.one_minus(), float(8.0), float(1.0));
        let pulse = pcurve(
            hash(instance_index())
                .mul(two_pi())
                .add(time().mul(0.5).mul(two_pi()))
                .sin()
                .mul(0.5)
                .add(0.5),
            float(0.25),
            float(0.25),
        )
        .mul(10.0)
        .add(1.0);

        instance_color(&u, instance_index()).mul(pulse.mul(mod_life))
    });

    particle_material.opacity_node = Some({
        let circle = step(uv().sub(0.5).length(), float(0.5));
        let life = particles.positions.to_attribute().w();
        circle.mul(life)
    });

    let particle_mesh = InstancedMesh::new(Rc::new(particle_geom), particle_material, NB_PARTICLES);
    particle_mesh.borrow_mut().frustum_culled = false;
    scene.add(&particle_mesh);

    // Links between particles
    // first, we define the indices for the links, 2 quads per particle, the
    // indexation is fixed
    let mut links_indices = Vec::with_capacity(NB_PARTICLES * 12);
    for i in 0..NB_PARTICLES as u32 {
        let base_index = i * 8;
        for j in 0..2 {
            let offset = base_index + j * 4;
            links_indices.extend([
                offset,
                offset + 1,
                offset + 2,
                offset,
                offset + 2,
                offset + 3,
            ]);
        }
    }

    // links output
    let mut links_geom = BufferGeometry::new();
    links_geom.set_attribute("position", particles.links_vertices.clone().into());
    links_geom.set_attribute("color", particles.links_colors.clone().into());
    links_geom.set_index(&links_indices);

    let mut links_material = MeshBasicNodeMaterial::new();
    links_material.vertex_colors = true;
    links_material.side = Side::Double;
    links_material.transparent = true;
    links_material.depth_write = false;
    links_material.depth_test = false;
    links_material.blending = Blending::Additive;
    links_material.opacity_node = Some(
        storage(
            &particles.links_colors,
            Type::Vec4,
            particles.links_colors.count(),
        )
        .to_attribute()
        .w(),
    );

    let links_mesh = Mesh::new(Rc::new(links_geom), links_material);
    links_mesh.borrow_mut().frustum_culled = false;
    scene.add(&links_mesh);

    // background , an inverted icosahedron
    let mut background_geom = icosahedron_geometry(100.0, 5);
    let mut flip = Matrix4::default();
    flip.make_scale(-1.0, 1.0, 1.0);
    background_geom.apply_matrix4(&flip);
    let mut background_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.4, 0.9);
    background_material.flat_shading = true;
    background_material.color_node = Some(color(0x0));

    let background_mesh = Mesh::new(Rc::new(background_geom), background_material);
    scene.add(&background_mesh);

    // light for the background
    let light = PointLight::new(Color::from_hex(0xffffff), 3000.0, 0.0);
    scene.add(&light);

    // post processing

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene.clone(), camera.clone());
    let scene_pass_color = scene_pass.texture_node("output");

    //   const bloomPass = bloom( scenePassColor, 0.75, 0.1, 0.5 );
    let bloom_pass = bloom(scene_pass_color.clone());
    bloom_pass.strength.set(vec![0.75]);
    bloom_pass.radius.set(vec![0.1]);
    bloom_pass.threshold.set(vec![0.5]);

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(scene_pass_color.add(bloom_pass.node()));

    // controls

    let mut controls = OrbitControls::new(&mut camera.borrow_mut());
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.auto_rotate = true;
    controls.max_distance = 75.0;

    App {
        renderer,
        scene,
        camera,
        controls,
        timer,
        light,
        particles,
        scene_pass,
        bloom_pass,
        render_pipeline,
        screen_pointer: Vector2::new(0.0, 0.0),
        scene_pointer: Vector3::new(0.0, 0.0, 0.0),
        raycast_plane: Plane::new(Vector3::new(0.0, 0.0, 1.0), 0.0),
        raycaster: Raycaster::default(),
        spawn_index: 0,
        spawn_position: Vector3::new(0.0, 0.0, 0.0),
        previous_spawn_position: Vector3::new(0.0, 0.0, 0.0),
        color_offset: 0.0,
        film_time: 0.0,
    }
}

/// The page's `onPointerMove( e )` at a pointer's client position.
pub fn pointer_move(app: &mut App, client_x: f64, client_y: f64) {
    let (width, height) = app.renderer.size();
    app.screen_pointer.x = (client_x / width) * 2.0 - 1.0;
    app.screen_pointer.y = -(client_y / height) * 2.0 + 1.0;
}

/// `updatePointer()`: the pointer's ray onto the plane. Where they do not
/// meet, three's `intersectPlane` returns `null` and leaves `scenePointer`
/// as it was.
fn update_pointer(app: &mut App) {
    app.raycaster
        .set_from_camera(&app.screen_pointer, &*app.camera.borrow());
    if let Some(point) = app.raycaster.ray.intersect_plane(&app.raycast_plane) {
        app.scene_pointer = point;
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    // compute particles
    app.renderer.compute(&app.particles.update).unwrap();
    app.renderer.compute(&app.particles.spawn).unwrap();

    // update particle index for next spawn
    app.spawn_index = (app.spawn_index + NB_TO_SPAWN) % NB_PARTICLES;
    app.particles.spawn_index.set(vec![app.spawn_index as f64]);

    // update raycast plane to face camera
    let rotation = app.camera.borrow().node.borrow().rotation;
    app.raycast_plane.normal.apply_euler(&rotation);
    update_pointer(app);

    // lerping spawn position
    app.previous_spawn_position = app.spawn_position;
    app.spawn_position.lerp(&app.scene_pointer, 0.1);
    let (p, s) = (app.previous_spawn_position, app.spawn_position);
    app.particles
        .previous_spawn_position
        .set(vec![p.x, p.y, p.z]);
    app.particles.spawn_position.set(vec![s.x, s.y, s.z]);

    // rotating colors
    app.color_offset += app.timer.get_delta() * COLOR_ROTATION_SPEED * TIME_SCALE;
    app.particles.color_offset.set(vec![app.color_offset]);

    let elapsed_time = app.timer.get_elapsed();
    app.light.borrow_mut().position.set(
        (elapsed_time * 0.5).sin() * 30.0,
        (elapsed_time * 0.3).cos() * 30.0,
        (elapsed_time * 0.2).sin() * 30.0,
    );

    app.controls.update(&mut app.camera.borrow_mut(), None);

    app.render_pipeline.render(&mut app.renderer);
}

/// One step of `delta` seconds of the film's pointer: the pointer drawn
/// round the canvas in a slow Lissajous figure, as a user's hand would, so
/// the spawn point trails across the view and the links show. Never called
/// for the graded frame.
pub fn film(app: &mut App, delta: f64) -> bool {
    app.film_time += delta;
    let (width, height) = app.renderer.size();
    let t = app.film_time * PI * 2.0;
    let x = width * (0.5 + 0.3 * (t / 5.0).sin());
    let y = height * (0.5 + 0.3 * (t / 3.5).sin());
    pointer_move(app, x, y);
    true
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();
    drop(camera);
    app.renderer.set_size(width, height);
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
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_tsl_vfx_linkedparticles.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
