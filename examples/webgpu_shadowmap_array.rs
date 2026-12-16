//! Port of `three.js/examples/webgpu_shadowmap_array.html`, calling the
//! three-rs API in the same order the page's `init()`, `createScenery()` and
//! `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. `renderer.inspector = new
//! Inspector()` comes before any scenery and draws five times from the
//! harness's seeded `Math.random()` ([`INSPECTOR_RANDOM_DRAWS`]), so the
//! columns start at the sixth draw.
//!
//! `performance.now()` is pinned to 0, so `Timer.update()`'s first delta is
//! 0 and `animate( time )`'s `time` is 0: the torus knot keeps its zero
//! rotation, and `dirLight.position` is `( sin( 0 ) * 30, 80, cos( 0 ) * 30
//! )`, where `init()` put it.
//!
//! # What this page is
//!
//! A bright meadow of instanced columns, cubes, spheres and tori and a
//! batched forest under a yellow sun whose 360 x 340-unit shadow camera is a
//! [`TileShadowNode`] of 2 x 2 tiles, each tile a 4096² layer of one array
//! depth texture read through `BasicShadowMap`, so the sun's shadows are as
//! sharp as one 8192² map's. A spinning tomato torus knot sits in the middle;
//! ACES at exposure 1.2 and a lavender fog far out.
//!
//! # Left out
//!
//! `TileShadowNodeHelper`: three adds it, and its `update()` builds its four
//! debug quads and camera helpers after the first frame's render, so the
//! graded frame draws none of them; the port does not build them at all.
//! The inspector draws nothing into the frame. `scene.add( dirLight )` before
//! `dirGroup.add( dirLight )` moves the light into the group; the port adds
//! it to the group only.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::tile_shadow::{TileShadowNode, TileShadowNodeRef, TileShadowOptions};
use three_rs::core::ObjectRef;
use three_rs::geometries::{
    box_geometry, cone_geometry, cylinder_geometry, plane_geometry, sphere_geometry,
    torus_geometry, torus_knot_geometry,
};
use three_rs::lights::ShadowMapType;
use three_rs::math::Matrix4;
use three_rs::nodes::materialx::mx_fractal_noise_vec3;
use three_rs::nodes::tsl::{mix, position_world, vec3};
use three_rs::objects::{Background, BatchedMesh, InstancedMesh};
use three_rs::testing::DeterministicRandom;
use three_rs::utils::now_ms;
use three_rs::Timer;
use three_rs::{
    AmbientLight, Color, DirectionalLight, Fog, Group, Mesh, MeshPhongNodeMaterial,
    PerspectiveCamera, Renderer, RendererParameters, Scene, ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `Math.random()` draws `new Inspector()` makes — the same five
/// `webgpu_mesh_batch` documents, from the `List` constructors of the
/// inspector's tabs.
pub const INSPECTOR_RANDOM_DRAWS: usize = 5;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`.
    pub controls: OrbitControls,
    pub torus_knot: ObjectRef,
    pub dir_light: ObjectRef,
    /// The page's `tsm`.
    pub tsm: TileShadowNodeRef,
    /// The page's module-level `timer`.
    pub timer: Timer,
}

/// `new THREE.MeshPhongMaterial( { color, shininess } )`.
fn phong(color: u32, shininess: f64) -> MeshPhongNodeMaterial {
    let mut material = MeshPhongNodeMaterial::phong(Color::from_hex(color));
    material.shininess = shininess;
    material
}

pub fn init() -> App {
    // Renderer setup
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // `renderer.inspector = new Inspector()` — its `Math.random()` draws.
    let mut random = DeterministicRandom::new();
    random.skip(INSPECTOR_RANDOM_DRAWS);

    renderer.shadow_map_enabled = true;
    renderer.shadow_map_type = ShadowMapType::Basic;

    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 1.2;

    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.set(45.0, 60.0, 100.0);

    let mut scene = Scene::new();
    // `scene.backgroundNode = color( 0xCCCCFF )` — brighter blue sky.
    scene.background = Some(Background::Node(Color::from_hex(0xccccff).into()));
    scene.fog = Some(Fog::new(Color::from_hex(0xccccff), 700.0, 1000.0).into());

    // Enhanced lighting for a brighter scene
    scene.add(&AmbientLight::new(Color::from_hex(0xccccff), 3.0));

    // Main directional light (sun)
    let dir_light = DirectionalLight::new(Color::from_hex(0xffffaa), 5.0);
    let tsm = {
        let mut object = dir_light.borrow_mut();
        object.position.set(0.0, 80.0, 30.0);
        object.cast_shadow = true;
        let shadow = object
            .light_mut()
            .expect("a light")
            .shadow
            .as_mut()
            .expect("a DirectionalLightShadow");
        shadow.camera.set_near(1.0);
        shadow.camera.set_far(200.0);
        // `right = 180`, `left = - 180`, `top = 180`, `bottom = - 160`.
        shadow.camera.set_bounds(-180.0, 180.0, 180.0, -160.0);
        shadow.map_size.x = 1024.0 * 4.0;
        shadow.map_size.y = 1024.0 * 4.0;
        shadow.radius = 1.0;

        // Set up the tile shadow mapping: the light at its position, its
        // target at the origin (`updateLightDirection()`).
        let tsm = TileShadowNode::new(
            shadow,
            &Vector3::new(0.0, 80.0, 30.0),
            &Vector3::ZERO,
            TileShadowOptions {
                tiles_x: 2,
                tiles_y: 2,
                ..TileShadowOptions::default()
            },
        );

        // `dirLight.shadow.shadowNode = tsm`.
        shadow.tile = Some(tsm.clone());
        tsm
    };

    // `tsmHelper = new TileShadowNodeHelper( tsm ); scene.add( tsmHelper )`
    // — not ported; see the module comment.

    let dir_group = Group::new();
    dir_group.add(&dir_light);
    scene.add(&dir_group);

    // Create the ground with enhanced texture
    let plane_geometry = Rc::new(plane_geometry(1500.0, 1500.0, 2, 2));
    let mut plane_material = phong(0x88aa44, 5.0);
    plane_material.specular = Color::from_hex(0x222222);

    // `Fn( () => { const noise = mx_fractal_noise_vec3( positionWorld.mul(
    // 0.05 ) ).saturate(); … return noise.x.mix( green, brown ); } )()` —
    // `x.mix( a, b )` is `mixElement`, `mix( a, b, x )`. A mix of greens and
    // browns for a more natural ground.
    let noise = mx_fractal_noise_vec3(position_world().mul(0.05), 3, 2.0, 0.5, 1.0).saturate();
    let green = vec3(0.4, 0.7, 0.3);
    let brown = vec3(0.6, 0.5, 0.3);
    plane_material.color_node = Some(mix(green, brown, noise.x()));

    let ground = Mesh::new(plane_geometry, plane_material);
    {
        let mut object = ground.borrow_mut();
        object.set_rotation(-PI / 2.0, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&ground);

    // Spread various objects across the scene
    let torus_knot = create_scenery(&mut scene, &mut random);

    // Camera controls
    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 5.0, 0.0);
    controls.min_distance = 0.01;
    controls.max_distance = 400.0;
    // Prevent camera from going below ground.
    controls.max_polar_angle = PI / 2.0 - 0.1;
    let _ = controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
        torus_knot,
        dir_light,
        tsm,
        // `timer = new THREE.Timer(); timer.connect( document );`.
        timer: Timer::new(),
    }
}

/// `createScenery()`: the columns, the torus knot, the cubes, the spheres,
/// the trees and the tori, drawing from `random` in the page's order.
/// Returns the torus knot.
fn create_scenery(scene: &mut Scene, random: &mut DeterministicRandom) -> ObjectRef {
    let mut matrix = Matrix4::identity();

    // 1. Columns using instanced mesh
    let column_geometry = Rc::new(cylinder_geometry(0.8, 1.0, 1.0, 16));
    let column_material = phong(0xdddddd, 20.0);

    let mut column_positions = Vec::new();
    let mut column_scales = Vec::new();

    let mut x = -100;
    while x <= 100 {
        let mut z = -100;
        while z <= 100 {
            if random.next() > 0.3 {
                let height = 5.0 + random.next() * 10.0;
                let pos_x = f64::from(x) + (random.next() * 10.0 - 5.0);
                let pos_y = height / 2.0;
                let pos_z = f64::from(z) + (random.next() * 10.0 - 5.0);

                column_positions.push([pos_x, pos_y, pos_z]);
                // Only scale Y to match height.
                column_scales.push([1.0, height, 1.0]);
            }
            z += 40;
        }
        x += 40;
    }

    let column_count = column_positions.len();
    let column_instanced_mesh = InstancedMesh::new(column_geometry, column_material, column_count);

    for (i, (position, scale)) in column_positions.iter().zip(&column_scales).enumerate() {
        matrix.make_scale(1.0, scale[1], 1.0);
        matrix.set_position(position[0], position[1], position[2]);
        column_instanced_mesh.borrow_mut().set_matrix_at(i, &matrix);
    }

    {
        let mut object = column_instanced_mesh.borrow_mut();
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&column_instanced_mesh);

    // 2. Add a central feature - the torus knot (kept as regular mesh for
    // animation)
    let torus_knot_geometry = Rc::new(torus_knot_geometry(25.0, 8.0, 100, 30, 2.0, 3.0));
    // Tomato color.
    let torus_knot_material = phong(0xff6347, 30.0);

    let torus_knot = Mesh::new(torus_knot_geometry, torus_knot_material);
    {
        let mut object = torus_knot.borrow_mut();
        object.scale.multiply_scalar(1.0 / 18.0);
        object.position.x = 5.0;
        object.position.y = 5.0;
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&torus_knot);

    // 3. Cubes using instanced mesh
    let cube_geometry = Rc::new(box_geometry(3.0, 3.0, 3.0, 1, 1, 1));
    let cube_materials = [
        phong(0x6699cc, 20.0),
        phong(0xcc6666, 20.0),
        phong(0xcccc66, 20.0),
    ];

    let cube_count = 10;
    let cube_instances: Vec<ObjectRef> = cube_materials
        .into_iter()
        .map(|material| InstancedMesh::new(cube_geometry.clone(), material, cube_count))
        .collect();

    for i in 0..30 {
        let material_index = i % 3;
        let instance_index = i / 3;

        let x = random.next() * 300.0 - 150.0;
        let y = 1.5;
        let z = random.next() * 300.0 - 150.0;
        let rot_y = random.next() * PI * 2.0;

        matrix.make_rotation_y(rot_y);
        matrix.set_position(x, y, z);

        cube_instances[material_index]
            .borrow_mut()
            .set_matrix_at(instance_index, &matrix);
    }

    for instance in &cube_instances {
        {
            let mut object = instance.borrow_mut();
            object.cast_shadow = true;
            object.receive_shadow = true;
        }
        scene.add(instance);
    }

    // 4. Spheres using instanced mesh
    let sphere_geometry = Rc::new(sphere_geometry(2.0, 32, 32));
    let sphere_material = phong(0x88ccaa, 40.0);

    let sphere_count = 25;
    let sphere_instanced_mesh = InstancedMesh::new(sphere_geometry, sphere_material, sphere_count);

    for i in 0..sphere_count {
        let x = random.next() * 180.0 - 90.0;
        let y = 2.0;
        let z = random.next() * 180.0 - 90.0;

        matrix.make_scale(1.0, 1.0, 1.0);
        matrix.set_position(x, y, z);
        sphere_instanced_mesh.borrow_mut().set_matrix_at(i, &matrix);
    }

    {
        let mut object = sphere_instanced_mesh.borrow_mut();
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&sphere_instanced_mesh);

    // 5. Trees using instanced mesh for trunks and tops separately
    let trunk_geometry = cylinder_geometry(0.5, 0.5, 2.0, 8);
    let top_geometry = cone_geometry(2.0, 8.0, 8, 1);
    let mut tree_material = phong(0xffffff, 5.0);
    tree_material.vertex_colors = true;

    let tree_count = 40;
    let total_instance_count = tree_count * 2;

    let vertex_count = |geometry: &three_rs::core::BufferGeometry| {
        geometry
            .get_attribute("position")
            .expect("a geometry has a position")
            .count()
    };
    let index_count = |geometry: &three_rs::core::BufferGeometry| {
        geometry.index.as_ref().map_or(0, |index| index.count())
    };
    let trunk_vertex_count = vertex_count(&trunk_geometry);
    let trunk_index_count = index_count(&trunk_geometry);
    let top_vertex_count = vertex_count(&top_geometry);
    let top_index_count = index_count(&top_geometry);

    // Multiple for safety.
    let total_vertex_count = (trunk_vertex_count + top_vertex_count) * 2;
    let total_index_count = (trunk_index_count + top_index_count) * 2;
    let tree_batched_mesh = BatchedMesh::new(
        total_instance_count,
        total_vertex_count,
        total_index_count,
        tree_material,
    );
    {
        let mut object = tree_batched_mesh.borrow_mut();
        object.cast_shadow = true;
        let batched = object
            .payload
            .batched_mesh_mut()
            .expect("three-rs: BatchedMesh::new builds a batched payload");
        batched.per_object_frustum_culled = false;
        let trunk_geometry_id = batched.add_geometry(&trunk_geometry);
        let top_geometry_id = batched.add_geometry(&top_geometry);

        let trunk_color = Color::from_hex(0x8b4513);
        let top_color = Color::from_hex(0x336633);

        for _ in 0..tree_count {
            let x = random.next() * 300.0 - 150.0;
            let z = random.next() * 300.0 - 150.0;

            let trunk_id = batched.add_instance(trunk_geometry_id);
            matrix.make_scale(1.0, 1.0, 1.0);
            matrix.set_position(x, 1.0, z);
            batched.set_matrix_at(trunk_id, &matrix);
            batched.set_color_at(trunk_id, &trunk_color);

            let top_id = batched.add_instance(top_geometry_id);
            matrix.make_scale(1.0, 1.0, 1.0);
            matrix.set_position(x, 6.0, z);
            batched.set_matrix_at(top_id, &matrix);
            batched.set_color_at(top_id, &top_color);
        }
    }

    scene.add(&tree_batched_mesh);

    // 6. Torus shapes using instanced mesh
    let torus_geometry = Rc::new(torus_geometry(3.0, 1.0, 16, 50));
    let torus_material = phong(0xff99cc, 30.0);

    let torus_count = 15;
    let torus_instanced_mesh = InstancedMesh::new(torus_geometry, torus_material, torus_count);

    for i in 0..torus_count {
        let x = random.next() * 320.0 - 160.0;
        let y = 2.0;
        let z = random.next() * 320.0 - 160.0;
        let rot_z = random.next() * PI * 2.0;

        // Apply rotation (PI/2 on X-axis and random on Z-axis)
        matrix.make_rotation_x(PI / 2.0);
        let mut rot_matrix = Matrix4::identity();
        rot_matrix.make_rotation_z(rot_z);
        matrix.multiply(&rot_matrix);
        matrix.set_position(x, y, z);

        torus_instanced_mesh.borrow_mut().set_matrix_at(i, &matrix);
    }

    {
        let mut object = torus_instanced_mesh.borrow_mut();
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&torus_instanced_mesh);

    torus_knot
}

/// The page's `animate( time )`: the torus knot spun by the timer's delta,
/// the sun moved round its circle by `time`, the render (and the helper's
/// `update()`, not ported).
pub fn animate(app: &mut App) {
    app.timer.update();

    let delta = app.timer.get_delta();
    // `animate( time )`'s argument is `requestAnimationFrame`'s, which is
    // `performance.now()` at the start of the frame.
    let time = now_ms();

    // Rotate the central torus knot
    {
        let mut object = app.torus_knot.borrow_mut();
        let r = object.rotation;
        object.set_rotation(r.x + 0.25 * delta, r.y + 0.5 * delta, r.z + 1.0 * delta);
    }

    {
        let mut object = app.dir_light.borrow_mut();
        object.position.x = (time * 0.0001).sin() * 30.0;
        object.position.z = (time * 0.0001).cos() * 30.0;
    }

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `resize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once (see `webgpu_shadowmap`'s).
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
        .unwrap_or_else(|| "target/webgpu_shadowmap_array.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
