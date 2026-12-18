//! Port of `three.js/examples/webgpu_lights_pointlights.html`, calling the
//! three-rs API in the same order the page's `init()` and `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and the frame graded is the first
//! `animate()`. `Math.random()` is three's deterministic one
//! (`test/e2e/deterministic-injection.js`); the page has no inspector, so its
//! draws are the first.
//!
//! # What this page is
//!
//! `WaltHead.obj`, every triangle turned into a tetrahedron (the triangle
//! and three faces to its centre pushed one unit in), each tetrahedron with
//! a random time and seed. A `MeshPhongNodeMaterial`'s `positionNode` pushes
//! each tetrahedron out along its face normal by a pulse of the clock and by
//! how close the two lights are (within 20 units), so the head breaks up
//! where a light passes. Two point lights of 2000, red and blue, each with a
//! small sphere of its own colour, circle the head on the clock, over a dim
//! ambient light, on black.
//!
//! # Divergences
//!
//! - `modelWorldMatrixInverse.mul( effector )` is a `mat4` times a `vec3`,
//!   which three builds as the matrix times `vec4( effector, 1.0 )`, and
//!   `distance()` then meets `positionLocal` padded the same way; both `w`
//!   are 1, so the distance is the `xyz` one. The port writes the `vec4` and
//!   takes its `xyz`.
//! - `OBJLoader.load()` is asynchronous on the page; the harness fires its
//!   RAF only once the network is idle, so the load is synchronous here.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::BufferAttribute;
use three_rs::geometries::sphere_geometry;
use three_rs::loaders::ObjLoader;
use three_rs::math::Plane;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    abs, attribute, distance, float, max, model_world_matrix_inverse, position_local, time, to_var,
    uniform_settable, vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::testing::DeterministicRandom;
use three_rs::{
    AmbientLight, Background, BufferGeometry, Color, Mesh, MeshBasicNodeMaterial,
    MeshPhongNodeMaterial, ObjectRef, PerspectiveCamera, PointLight, Renderer, RendererParameters,
    Scene, Timer, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub timer: Timer,
    pub light1: ObjectRef,
    pub light2: ObjectRef,
    /// `uniform( light1.position )` and `uniform( light2.position )`: three's
    /// uniforms read the lights' own vectors, so `animate()` copies them in.
    pub effector1: SettableValue,
    pub effector2: SettableValue,
    pub mesh: ObjectRef,
}

/// `createMaterial()`.
fn create_material(effector1: &NodeRef, effector2: &NodeRef) -> MeshPhongNodeMaterial {
    let mut material = MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff));

    let seed_attribute = attribute("seed", Type::F32);
    let displace_normal_attribute = attribute("displaceNormal", Type::Vec3);

    let local_time = attribute("time", Type::F32).add(time());

    let effector1 = to_var(None, effector1.clone());
    let effector2 = to_var(None, effector2.clone());

    let local = |effector: NodeRef| {
        model_world_matrix_inverse()
            .mul(vec4_join(vec![effector, float(1.0)]))
            .xyz()
    };
    let distance1 = distance(position_local(), local(effector1));
    let distance2 = distance(position_local(), local(effector2));

    let inv_distance1 = max(float(0.0), float(20.0).sub(distance1)).div(2.0);
    let inv_distance2 = max(float(0.0), float(20.0).sub(distance2)).div(2.0);

    let s = abs(local_time.mul(2.0).add(seed_attribute).sin().mul(0.5))
        .add(inv_distance1)
        .add(inv_distance2);

    material.position_node = Some(position_local().add(displace_normal_attribute.mul(s)));

    material
}

/// `createGeometry( geometry )`: a tetrahedron per triangle, its fourth
/// corner the triangle's centre pushed one unit against the face normal, and
/// per vertex the tetrahedron's random `time` and `seed` and the face normal
/// as `displaceNormal`.
fn create_geometry(geometry: &BufferGeometry, random: &mut DeterministicRandom) -> BufferGeometry {
    let position_attribute = geometry
        .get_attribute("position")
        .expect("three-rs: the head has positions");
    let at = |i: usize| {
        Vector3::new(
            position_attribute.get_x(i),
            position_attribute.get_y(i),
            position_attribute.get_z(i),
        )
    };

    let mut plane = Plane::default();

    let mut vertices: Vec<f32> = Vec::new();
    let mut times: Vec<f32> = Vec::new();
    let mut seeds: Vec<f32> = Vec::new();
    let mut displace_normal: Vec<f32> = Vec::new();

    let count = position_attribute.count();
    let mut i = 0;
    while i < count {
        let (v0, v1, v2) = (at(i), at(i + 1), at(i + 2));

        plane.set_from_coplanar_points(&v0, &v1, &v2);

        let mut v3 = v0;
        v3.add(&v1).add(&v2).divide_scalar(3.0); // compute center
        let mut n = plane.normal;
        v3.add(n.multiply_scalar(-1.0)); // displace center inwards

        // generate tetrahedron for each triangle

        for v in [v0, v1, v2, v3, v1, v0, v3, v2, v1, v3, v0, v2] {
            vertices.extend([v.x as f32, v.y as f32, v.z as f32]);
        }

        let t = random.next();
        let s = random.next();
        let n = plane.normal;

        times.extend([t as f32; 12]);
        seeds.extend([s as f32; 12]);

        for _ in 0..12 {
            displace_normal.extend([n.x as f32, n.y as f32, n.z as f32]);
        }

        i += 3;
    }

    let mut new_geometry = BufferGeometry::new();
    new_geometry.set_attribute("position", BufferAttribute::new(vertices, 3));
    new_geometry.set_attribute("time", BufferAttribute::new(times, 1));
    new_geometry.set_attribute("seed", BufferAttribute::new(seeds, 1));
    new_geometry.set_attribute("displaceNormal", BufferAttribute::new(displace_normal, 3));

    new_geometry.compute_vertex_normals();

    new_geometry
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.z = 100.0;

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x000000)));

    // `timer.connect( document )` registers a visibility listener only.
    let timer = Timer::new();

    let mut random = DeterministicRandom::new();

    let (effector1_node, effector1) = uniform_settable(Type::Vec3, vec![0.0, 0.0, 0.0]);
    let (effector2_node, effector2) = uniform_settable(Type::Vec3, vec![0.0, 0.0, 0.0]);

    // model

    let group = ObjLoader::new()
        .load(examples_dir().join("models/obj/walt/WaltHead.obj"))
        .expect("WaltHead.obj")
        .group;
    let child = group.borrow().children[0].clone();
    let geometry = create_geometry(
        &child
            .borrow()
            .mesh()
            .expect("the OBJ's first child is a mesh")
            .geometry,
        &mut random,
    );
    let mesh = Mesh::new(
        Rc::new(geometry),
        create_material(&effector1_node, &effector2_node),
    );
    {
        let mut node = mesh.borrow_mut();
        node.scale.multiply_scalar(0.8);
        node.position.y = -30.0;
    }

    let sphere = Rc::new(sphere_geometry(0.5, 16, 8));

    // lights

    let light1 = PointLight::new(Color::from_hex(0xff0040), 2000.0, 0.0);
    let mut red = MeshBasicNodeMaterial::new();
    red.color = Color::from_hex(0xff0040);
    light1.add(&Mesh::new(sphere.clone(), red));
    scene.add(&light1);

    let light2 = PointLight::new(Color::from_hex(0x0040ff), 2000.0, 0.0);
    let mut blue = MeshBasicNodeMaterial::new();
    blue.color = Color::from_hex(0x0040ff);
    light2.add(&Mesh::new(sphere, blue));
    scene.add(&light2);

    scene.add(&AmbientLight::new(Color::from_hex(0xaaaaaa), 0.1));

    // The load callback runs before the first frame (see the module docs);
    // the head is added after the lights, as the callback adds it then.
    scene.add(&mesh);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;

    App {
        renderer,
        scene,
        camera,
        controls,
        timer,
        light1,
        light2,
        effector1,
        effector2,
        mesh,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    let time = app.timer.get_elapsed() * 0.5;

    app.controls.update(&mut app.camera, None);

    {
        let mut light1 = app.light1.borrow_mut();
        light1.position.x = time.sin() * 20.0;
        light1.position.y = (time * 0.75).cos() * -30.0;
        light1.position.z = (time * 0.5).cos() * 20.0;
        let p = light1.position;
        app.effector1.set(vec![p.x, p.y, p.z]);
    }
    {
        let mut light2 = app.light2.borrow_mut();
        light2.position.x = (time * 0.5).cos() * 20.0;
        light2.position.y = (time * 0.75).sin() * -30.0;
        light2.position.z = time.sin() * 20.0;
        let p = light2.position;
        app.effector2.set(vec![p.x, p.y, p.z]);
    }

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
        .unwrap_or_else(|| "target/webgpu_lights_pointlights.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
