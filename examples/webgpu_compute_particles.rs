//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_compute_particles.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is 800 x 500 at a device pixel ratio of
//! 1, and the frame graded is the first `animate()`.
//!
//! # What this page is
//!
//! Two hundred thousand particles, one `Sprite` drawn `count` times, on a
//! 447-wide grid at the height of the floor. A kernel run once lays them out
//! and gives each a red and a green from `hash()`; every frame a second
//! kernel adds gravity to each velocity, the velocity to the position, damps
//! it by `friction`, and bounces a particle that went below the floor. The
//! sprite's colour is its quad's `uv()` times the particle's colour, its
//! opacity `shapeCircle()`, under `alphaToCoverage` with the canvas'
//! multisampling. A pointer over the (invisible) floor plane runs a third
//! kernel that pushes the particles near it away ([`pointer_move`]); no
//! pointer moves on the graded frame. Left alone the particles settle on the
//! floor and the page is still, so a host's film moves a pointer over it
//! ([`film`]), as a user's mouse would.
//!
//! The `Inspector` panel is DOM the harness hides; the parameters it would
//! edit are plain uniforms here.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::{ObjectRef, Raycaster};
use three_rs::math::Vector2;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::node::Type;
use three_rs::nodes::tsl::{
    distance, float, hash, if_then, instance_index, instanced_array, shape_circle, uint,
    uniform_settable, uniform_value, uv, vec3_join, StorageArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef};
use three_rs::{
    plane_geometry, Background, Color, GridHelper, Mesh, MeshBasicNodeMaterial, PerspectiveCamera,
    Renderer, RendererParameters, Scene, Sprite,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const particleCount = 200000;`
pub const PARTICLE_COUNT: usize = 200_000;

/// `const separation = 0.2;`
const SEPARATION: f64 = 0.2;

/// The page's three storage buffers, its uniforms and its kernels.
pub struct Particles {
    pub positions: StorageArray,
    pub velocities: StorageArray,
    pub colors: StorageArray,
    /// `uniform( - .00098 )`
    pub gravity: NodeRef,
    /// `uniform( .8 )`
    pub bounce: NodeRef,
    /// `uniform( .99 )`
    pub friction: NodeRef,
    /// `uniform( .12 )`
    pub size: NodeRef,
    /// `computeInit`, `Init Particles`.
    pub init: ComputeFlow,
    /// `computeParticles`, `Update Particles`.
    pub update: ComputeFlow,
    /// `computeHit`, `Hit Particles`: built as the page builds it, run by no
    /// path of the port's (the page runs it on `pointermove`).
    pub hit: ComputeFlow,
    /// `clickPosition`, the uniform `computeHit` reads.
    pub click_position: NodeRef,
    /// The value behind `clickPosition`, which `onMove` writes.
    pub click: SettableValue,
}

/// The buffers, the uniforms and the three kernels.
pub fn particles() -> Particles {
    let gravity = uniform_value(Type::F32, vec![-0.00098]);
    let bounce = uniform_value(Type::F32, vec![0.8]);
    let friction = uniform_value(Type::F32, vec![0.99]);
    let size = uniform_value(Type::F32, vec![0.12]);
    let (click_position, click) = uniform_settable(Type::Vec3, vec![0.0, 0.0, 0.0]);

    let positions = instanced_array(PARTICLE_COUNT, Type::Vec3);
    let velocities = instanced_array(PARTICLE_COUNT, Type::Vec3);
    let colors = instanced_array(PARTICLE_COUNT, Type::Vec3);

    // `const amount = Math.sqrt( particleCount );` — a float, which a uint
    // operand makes a uint constant: three generates it as
    // `Math.round( value )`, `447u`.
    let amount = (PARTICLE_COUNT as f64).sqrt();
    let amount_u = uint(amount.round() as u32);
    // `const offset = float( amount / 2 );`
    let offset = float(amount / 2.0);

    let init = {
        let position = positions.element(instance_index());
        let color = colors.element(instance_index());

        let x = instance_index().modulo(amount_u.clone());
        let z = instance_index().div(amount_u);

        let mut init = ComputeFlow::new(
            vec![
                position.x().assign(offset.sub(x).mul(SEPARATION)),
                position.z().assign(offset.sub(z).mul(SEPARATION)),
                color.x().assign(hash(instance_index())),
                color.y().assign(hash(instance_index().add(uint(2)))),
            ],
            PARTICLE_COUNT,
        );
        init.name = Some("Init Particles".to_string());
        init
    };

    let update = {
        let position = positions.element(instance_index());
        let velocity = velocities.element(instance_index());

        let mut update = ComputeFlow::new(
            vec![
                velocity.add_assign(vec3_join(vec![float(0.0), gravity.clone(), float(0.0)])),
                position.add_assign(velocity.clone()),
                velocity.mul_assign(friction.clone()),
                // floor
                if_then(
                    position.y().less_than(0.0),
                    vec![
                        position.y().assign(0.0),
                        velocity
                            .y()
                            .assign(velocity.y().negate().mul(bounce.clone())),
                        // floor friction
                        velocity.x().assign(velocity.x().mul(0.9)),
                        velocity.z().assign(velocity.z().mul(0.9)),
                    ],
                ),
            ],
            PARTICLE_COUNT,
        );
        update.name = Some("Update Particles".to_string());
        update
    };

    let hit = {
        let position = positions.element(instance_index());
        let velocity = velocities.element(instance_index());

        let dist = distance(position.clone(), click_position.clone());
        let direction = position.sub(click_position.clone()).normalize();
        let dist_area = float(3.0).sub(dist).max(0.0);

        let power = dist_area.mul(0.01);
        let relative_power = power.mul(hash(instance_index()).mul(1.5).add(0.5));

        let mut hit = ComputeFlow::new(
            vec![velocity.assign(velocity.add(direction.mul(relative_power)))],
            PARTICLE_COUNT,
        );
        hit.name = Some("Hit Particles".to_string());
        hit
    };

    Particles {
        positions,
        velocities,
        colors,
        gravity,
        bounce,
        friction,
        size,
        init,
        update,
        hit,
        click_position,
        click,
    }
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub particles: Particles,
    pub sprites: ObjectRef,
    pub plane: ObjectRef,
    pub raycaster: Raycaster,
    pub pointer: Vector2,
    /// The film's own clock, s.
    pub film_time: f64,
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 1000.0);
    camera.node.borrow_mut().position.set(0.0, 5.0, 20.0);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x000000)));

    // compute
    let particles = particles();

    // create particles
    let mut material = MeshBasicNodeMaterial::sprite();
    material.color_node = Some(uv().mul(particles.colors.element(instance_index())));
    material.position_node = Some(particles.positions.to_attribute());
    material.scale_node = Some(particles.size.clone());
    material.opacity_node = Some(shape_circle());
    material.alpha_to_coverage = true;
    material.transparent = true;

    let sprites = Sprite::new(material);
    {
        let mut object = sprites.borrow_mut();
        if let three_rs::objects::Payload::Sprite(sprite) = &mut object.payload {
            sprite.count = PARTICLE_COUNT;
        }
        object.frustum_culled = false;
    }
    scene.add(&sprites);

    //

    let helper = GridHelper::new(
        90.0,
        45,
        Color::from_hex(0x303030),
        Color::from_hex(0x303030),
    );
    scene.add(&helper);

    let mut geometry = plane_geometry(200.0, 200.0, 1, 1);
    geometry.rotate_x(-std::f64::consts::FRAC_PI_2);

    let mut plane_material = MeshBasicNodeMaterial::new();
    plane_material.visible = false;
    let plane = Mesh::new(Rc::new(geometry), plane_material);
    scene.add(&plane);

    //

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    //

    renderer.compute(&particles.init).unwrap();

    // controls
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.min_distance = 5.0;
    controls.max_distance = 200.0;
    controls.target.set(0.0, -8.0, 0.0);
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
        particles,
        sprites,
        plane,
        raycaster: Raycaster::default(),
        pointer: Vector2::new(0.0, 0.0),
        film_time: 0.0,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera, None);

    app.renderer.compute(&app.particles.update).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onMove( event )` at a pointer's client position: the point
/// of the floor plane under it, lowered to `y = -1`, becomes `clickPosition`,
/// and `computeHit` pushes the particles within 3 of it away. (The page skips
/// it while the orbit controls hold the pointer; a host without a drag never
/// does.)
pub fn pointer_move(app: &mut App, client_x: f64, client_y: f64) {
    let (width, height) = app.renderer.size();
    app.pointer.x = (client_x / width) * 2.0 - 1.0;
    app.pointer.y = -(client_y / height) * 2.0 + 1.0;

    app.raycaster.set_from_camera(&app.pointer, &app.camera);

    let intersects = app.raycaster.intersect_object(&app.plane, false);

    if let Some(intersect) = intersects.first() {
        let point = intersect.point;

        // move to uniform
        app.particles.click.set(vec![point.x, -1.0, point.z]);

        // compute
        app.renderer.compute(&app.particles.hit).unwrap();
    }
}

/// A host's film, never the graded frame: three's particles settle on the
/// floor and move again only under the user's mouse, so the film moves a
/// pointer over the canvas in a figure eight every six seconds, as a user's
/// mouse would, and the particles under it are pushed away.
pub fn film(app: &mut App, delta: f64) -> bool {
    app.film_time += delta;
    let (width, height) = app.renderer.size();
    let t = app.film_time * std::f64::consts::TAU;
    let x = width * (0.5 + 0.36 * (t / 6.0).sin());
    let y = height * (0.62 + 0.2 * (t / 3.0).sin());
    pointer_move(app, x, y);
    true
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
        .unwrap_or_else(|| "target/webgpu_compute_particles.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
