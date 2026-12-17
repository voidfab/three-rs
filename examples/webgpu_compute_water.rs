//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_compute_water.html`, calling the
//! three-rs API in the same order the page's `init()` / `render()` do.
//!
//! # What this page is
//!
//! A 128 × 128 height field simulated by two compute kernels that ping-pong
//! between two storage buffers (`HeightA`, `HeightB`) with a third holding
//! the previous step, drawn as a 127 × 127-segment plane whose
//! `positionNode` reads the current buffer at `vertexIndex` and whose
//! `normalNode` takes the slope from the four neighbours there, in the
//! vertex stage. A third kernel floats a hundred rubber ducks on it: an
//! array of `{ position: vec3, velocity: vec2 }` structs that the ducks'
//! own `positionNode` reads per instance. The water starts as fifteen
//! octaves of CPU simplex noise; a pointer drag pushes it down where the
//! ray meets the pool.
//!
//! # The graded frame
//!
//! `renderer.setAnimationLoop( render )` first awaits `renderer.init()`,
//! whose `Animation.start()` runs its `update()` once with no loop set yet;
//! the deterministic `requestAnimationFrame` then fires `render()` exactly
//! once. That call counts `frame` to 1, which is under `7 - speed` (2), so
//! **no kernel runs** before the graded draw: the frame is the noise
//! itself (read from `HeightA`, `readFromA` 1) with the ducks at their
//! initial `y = 0`, under a 0.3-blurred `blouberg_sunrise_2_1k.hdr` and
//! `ACESFilmicToneMapping` at exposure 0.5.
//!
//! `Math.random` is drawn 256 times by `new SimplexNoise()` at module load,
//! then twice per duck (`x`, `z`) in `init()`; `new Inspector()` draws after
//! both and changes nothing here.
//!
//! # Not ported
//!
//! The Inspector GUI (mouse size and depth, viscosity, speed, ducks,
//! wireframe) is the `EffectController` fields and the setters below.
//! `requiredLimits: { maxStorageBuffersInVertexStage: 2 }` is not asked for:
//! the port's device has wgpu's default limits, eight storage buffers per
//! stage.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::simplex_noise::SimplexNoise;
use three_rs::core::Raycaster;
use three_rs::geometries::torus_geometry;
use three_rs::loaders::{GltfLoader, HdrLoader};
use three_rs::materials::{Side, ToneMapping};
use three_rs::math::{Vector2, Vector3};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    float, global_id, if_else_if, instance_index, instanced_struct_array, int, length, max,
    position_local, storage_f32, struct_type, to_var, transform_normal_to_view, uint,
    uniform_settable, vec2, vec2_join, vec3_join, vertex_index, StorageArray, StructMember,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::objects::Background;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    plane_geometry, Color, DirectionalLight, InstancedMesh, Mesh, MeshBasicNodeMaterial, ObjectRef,
    PerspectiveCamera, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `const WIDTH = 128;` — the simulation grid's side.
pub const WIDTH: usize = 128;
/// `const BOUNDS = 6;` — the water's side in world units.
pub const BOUNDS: f64 = 6.0;
const BOUNDS_HALF: f64 = BOUNDS * 0.5;
/// `const limit = BOUNDS_HALF - 0.2;` — where a duck bounces off the rim.
const LIMIT: f64 = BOUNDS_HALF - 0.2;
/// `const waterMaxHeight = 0.1;`
const WATER_MAX_HEIGHT: f64 = 0.1;
/// `const NUM_DUCKS = 100;`
pub const NUM_DUCKS: usize = 100;
/// `const duckStride = 8;` — `position<vec3>` padded to four floats, then
/// `velocity<vec2>` and two unused: the struct's WGSL size.
pub const DUCK_STRIDE: usize = 8;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// The page's `effectController`: five uniforms and the GUI's plain values.
pub struct EffectController {
    /// `mousePos: uniform( new THREE.Vector2() )` — where the pointer meets
    /// the pool, in world `x` / `z`.
    pub mouse_pos: SettableValue,
    /// `mouseSpeed: uniform( new THREE.Vector2() )` — its movement since the
    /// last frame.
    pub mouse_speed: SettableValue,
    /// `mouseDeep: uniform( .5 )`.
    pub mouse_deep: SettableValue,
    /// `mouseSize: uniform( 0.12 )`.
    pub mouse_size: SettableValue,
    /// `viscosity: uniform( 0.96 )`.
    pub viscosity: SettableValue,
    /// `ducksEnabled: true`.
    pub ducks_enabled: bool,
    /// `wireframe: false`.
    pub wireframe: bool,
    /// `speed: 5` — a step every `7 - speed` frames.
    pub speed: u32,
}

/// The five uniforms as graph nodes, which the kernels read.
struct EffectNodes {
    mouse_pos: NodeRef,
    mouse_speed: NodeRef,
    mouse_deep: NodeRef,
    mouse_size: NodeRef,
    viscosity: NodeRef,
}

/// The page's storage buffers: the two ping-pong height arrays, the previous
/// heights and the ducks.
pub struct Storage {
    /// `heightStorageA`, `HeightA`.
    pub height_a: StorageArray,
    /// `heightStorageB`, `HeightB`.
    pub height_b: StorageArray,
    /// `prevHeightStorage`, `PrevHeight`.
    pub prev_height: StorageArray,
    /// `duckInstanceDataStorage`, `DuckInstanceData`.
    pub ducks: StorageArray,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub environment: PmremEnvironment,
    /// The page's `controls`.
    pub controls: OrbitControls,
    pub effect_controller: EffectController,
    pub storage: Storage,
    /// `readFromA = uniform( 1 )`: 1 while the material reads `HeightA`.
    pub read_from_a: SettableValue,
    /// `computeHeightAtoB`, `Update Height A→B`.
    pub compute_height_a_to_b: ComputeFlow,
    /// `computeHeightBtoA`, `Update Height B→A`.
    pub compute_height_b_to_a: ComputeFlow,
    /// `computeDucks`, `Update Ducks`.
    pub compute_ducks: ComputeFlow,
    pub water_mesh: ObjectRef,
    pub pool_border: ObjectRef,
    pub mesh_ray: ObjectRef,
    pub duck_mesh: ObjectRef,
    /// `let frame = 0;`
    pub frame: u32,
    /// `let pingPong = 0;`
    pub ping_pong: u32,
    /// `mouseDown`, `firstClick`, `updateOriginMouseDown`.
    pub mouse_down: bool,
    pub first_click: bool,
    pub update_origin_mouse_down: bool,
    /// `mouseCoords`, in normalised device coordinates.
    pub mouse_coords: Vector2,
    pub raycaster: Raycaster,
    /// Seconds into a host's film ([`film`]); never read for the graded frame.
    pub film_time: f64,
}

/// The page's `noise( x, y )`: fifteen octaves of `simplex.noise`, each 0.53
/// to 0.88 of the last's height and 1.25 times its frequency.
fn noise(simplex: &SimplexNoise, x: f64, y: f64) -> f64 {
    let mut mult_r = WATER_MAX_HEIGHT;
    let mut mult = 0.025;
    let mut r = 0.0;
    for i in 0..15 {
        r += mult_r * simplex.noise(x * mult, y * mult);
        mult_r *= 0.53 + 0.025 * i as f64;
        mult *= 1.25;
    }
    r
}

/// The page's height arrays, `heightArray[ j * WIDTH + i ] = noise( i, j )`
/// (the `prevHeightArray` is the same numbers), from the page's own
/// `SimplexNoise`.
pub fn initial_heights(simplex: &SimplexNoise) -> Vec<f32> {
    let mut heights = vec![0f32; WIDTH * WIDTH];
    let mut p = 0;
    for j in 0..WIDTH {
        for i in 0..WIDTH {
            let x = (i * 128 / WIDTH) as f64;
            let y = (j * 128 / WIDTH) as f64;
            heights[p] = noise(simplex, x, y) as f32;
            p += 1;
        }
    }
    heights
}

/// `getNeighborIndicesTSL( index )`: the four neighbours of a grid index,
/// clamped to the edge as a `DataTexture`'s `ClampToEdgeWrapping` would.
///
/// Three mixes `int` and `uint` here (`min( x.add( 1 ), width.sub( 1 ) )` is a
/// `uint` by `MathNode`'s rule); every value is a small non-negative
/// integer, so the port keeps the arithmetic in `int`, which is the same
/// numbers.
fn neighbor_indices(index: &NodeRef) -> [NodeRef; 4] {
    let width = int(WIDTH as i64);

    // Cast to int to prevent unintended index overflow upon subtraction.
    let x = index.modulo(uint(WIDTH as u32)).to_int();
    let y = index.div(uint(WIDTH as u32)).to_int();

    let left_x = max(int(0), x.sub(int(1)));
    let right_x = x.add(int(1)).min(width.sub(int(1)));

    let bottom_y = max(int(0), y.sub(int(1)));
    let top_y = y.add(int(1)).min(width.sub(int(1)));

    let west_index = y.mul(width.clone()).add(left_x);
    let east_index = y.mul(width.clone()).add(right_x);

    let south_index = bottom_y.mul(width.clone()).add(x.clone());
    let north_index = top_y.mul(width).add(x);

    [north_index, south_index, east_index, west_index]
}

/// `getNeighborValuesTSL( index, store )`: north, south, east, west.
fn neighbor_values(index: &NodeRef, store: &StorageArray) -> [NodeRef; 4] {
    neighbor_indices(index).map(|i| store.element(i))
}

/// `createComputeHeight( readBuffer, writeBuffer )`: one step of the wave
/// equation, `( n + s + e + w ) / 2 - previous`, damped by `viscosity`, plus
/// the pointer's push `( cos( phase ) + 1 ) * mouseDeep * |mouseSpeed|`
/// within `mouseSize` of `mousePos`. `.compute( WIDTH * WIDTH, [ 16, 16 ] )`.
///
/// `neighborHeight` and `newHeight` are expressions three assigns to
/// (`mulAssign`, `subAssign`, `addAssign`), which `TempNode` turns into vars;
/// the port declares them as vars.
fn compute_height(
    read: &StorageArray,
    write: &StorageArray,
    prev: &StorageArray,
    fx: &EffectNodes,
    name: &str,
) -> ComputeFlow {
    let height = to_var(None, read.element(instance_index()));
    let prev_height = to_var(None, prev.element(instance_index()));

    let [north, south, east, west] = neighbor_values(&instance_index(), read);

    let neighbor_height = to_var(None, north.add(south).add(east).add(west));
    let half = neighbor_height.mul_assign(0.5);
    let minus_prev = neighbor_height.sub_assign(prev_height);

    let new_height = to_var(None, neighbor_height.mul(fx.viscosity.clone()));

    // Get x and y position of the coordinate in the water plane
    let x = global_id().x().to_float().mul(1.0 / WIDTH as f64);
    let y = global_id().y().to_float().mul(1.0 / WIDTH as f64);

    // Mouse influence
    let center_vec = vec2(0.5, 0.5);

    // Get length of position in range [ -BOUNDS / 2, BOUNDS / 2 ], offset by
    // mousePos, then scale.
    let mouse_phase = length(
        vec2_join(vec![x, y])
            .sub(center_vec)
            .mul(BOUNDS)
            .sub(fx.mouse_pos.clone()),
    )
    .mul(PI)
    .div(fx.mouse_size.clone())
    .clamp(0.0, PI);

    // "Indent" water down by scaled distance from center of mouse impact
    let indent = new_height.add_assign(
        mouse_phase
            .cos()
            .add(1.0)
            .mul(fx.mouse_deep.clone())
            .mul(length(fx.mouse_speed.clone())),
    );

    let keep_prev = prev.element(instance_index()).assign(height);
    let write_new = write.element(instance_index()).assign(new_height);

    let mut flow = ComputeFlow::new(
        vec![half, minus_prev, indent, keep_prev, write_new],
        WIDTH * WIDTH,
    );
    flow.workgroup_size = [16, 16, 1];
    flow.name = Some(name.to_string());
    flow
}

/// `getCurrentHeight( index )`: `select( readFromA, A[ index ], B[ index ] )`.
fn current_height(read_from_a: &NodeRef, storage: &Storage, index: NodeRef) -> NodeRef {
    read_from_a.select(
        storage.height_a.element(index.clone()),
        storage.height_b.element(index),
    )
}

/// `getCurrentNormals( index )`: the slope across the four neighbours of the
/// buffer the material reads, `( west - east, south - north ) * WIDTH /
/// BOUNDS`.
fn current_normals(read_from_a: &NodeRef, storage: &Storage, index: &NodeRef) -> [NodeRef; 2] {
    let [north_index, south_index, east_index, west_index] = neighbor_indices(index);

    let north = current_height(read_from_a, storage, north_index);
    let south = current_height(read_from_a, storage, south_index);
    let east = current_height(read_from_a, storage, east_index);
    let west = current_height(read_from_a, storage, west_index);

    let normal_x = west.sub(east).mul(WIDTH as f64 / BOUNDS);
    let normal_y = south.sub(north).mul(WIDTH as f64 / BOUNDS);

    [normal_x, normal_y]
}

/// `computeDucks`: each duck eases to the water height under it (less 0.04),
/// is pushed down the slope, damped, moved, and bounced off the rim.
/// `.compute( NUM_DUCKS )`.
fn compute_ducks(read_from_a: &NodeRef, storage: &Storage) -> ComputeFlow {
    let ducks = &storage.ducks;
    let y_offset = float(-0.04);
    let vertical_response_factor = float(0.98);
    let water_push_factor = float(0.015);
    let linear_damping = float(0.92);
    let bounce_damping = float(-0.4);

    // Get 2-D compute coordinate from one-dimensional instanceIndex.
    let instance_position = to_var(None, ducks.element_member(instance_index(), "position"));
    let velocity = to_var(None, ducks.element_member(instance_index(), "velocity"));

    let grid_coord_x = instance_position.x().div(BOUNDS).add(0.5).mul(WIDTH as f64);
    let grid_coord_z = instance_position.z().div(BOUNDS).add(0.5).mul(WIDTH as f64);

    // Cast to int to prevent unintended index overflow upon subtraction.
    let x_coord = grid_coord_x
        .floor()
        .clamp(0.0, (WIDTH - 1) as f64)
        .to_uint();
    let z_coord = grid_coord_z
        .floor()
        .clamp(0.0, (WIDTH - 1) as f64)
        .to_uint();
    let height_instance_index = z_coord.mul(uint(WIDTH as u32)).add(x_coord);

    // Get height of water at the duck's position (use current read buffer)
    let water_height = current_height(read_from_a, storage, height_instance_index.clone());
    let [normal_x, normal_y] = current_normals(read_from_a, storage, &height_instance_index);

    // Calculate the target Y position based on the water height and the
    // duck's vertical offset
    let target_y = water_height.add(y_offset);

    let delta_y = target_y.sub(instance_position.y());
    // Gradually update position
    let ease = instance_position
        .y()
        .add_assign(delta_y.mul(vertical_response_factor));

    // Get the normal of the water surface at the duck's position
    let push_x = normal_x.mul(water_push_factor.clone());
    let push_z = normal_y.mul(water_push_factor);

    // Apply the water push to the duck's velocity
    let damp_x = velocity.x().mul_assign(linear_damping.clone());
    let damp_y = velocity.y().mul_assign(linear_damping);

    let push_vx = velocity.x().add_assign(push_x);
    let push_vy = velocity.y().add_assign(push_z);

    // update position based on velocity
    let move_x = instance_position.x().add_assign(velocity.x());
    let move_z = instance_position.z().add_assign(velocity.y());

    // Clamp position to the pool bounds

    let clamp_x = if_else_if(
        instance_position.x().less_than(-LIMIT),
        vec![
            instance_position.x().assign(float(-LIMIT)),
            velocity.x().mul_assign(bounce_damping.clone()),
        ],
        instance_position.x().greater_than(LIMIT),
        vec![
            instance_position.x().assign(float(LIMIT)),
            velocity.x().mul_assign(bounce_damping.clone()),
        ],
    );

    let clamp_z = if_else_if(
        instance_position.z().less_than(-LIMIT),
        vec![
            instance_position.z().assign(float(-LIMIT)),
            // Invert and damp vz (velocity.y)
            velocity.y().mul_assign(bounce_damping.clone()),
        ],
        instance_position.z().greater_than(LIMIT),
        vec![
            instance_position.z().assign(float(LIMIT)),
            velocity.y().mul_assign(bounce_damping),
        ],
    );

    // assignment of new values to the instance data storage

    let store_position = ducks
        .element_member(instance_index(), "position")
        .assign(instance_position);
    let store_velocity = ducks
        .element_member(instance_index(), "velocity")
        .assign(velocity);

    let mut flow = ComputeFlow::new(
        vec![
            ease,
            damp_x,
            damp_y,
            push_vx,
            push_vy,
            move_x,
            move_z,
            clamp_x,
            clamp_z,
            store_position,
            store_velocity,
        ],
        NUM_DUCKS,
    );
    flow.name = Some("Update Ducks".to_string());
    flow
}

/// The ducks' initial `Float32Array`: `( random - 0.5 ) * BOUNDS * 0.7` in
/// `x` and `z`, `y` and the velocity 0, eight floats each.
pub fn initial_ducks(random: &mut DeterministicRandom) -> Vec<f32> {
    let mut data = vec![0f32; NUM_DUCKS * DUCK_STRIDE];
    for i in 0..NUM_DUCKS {
        data[i * DUCK_STRIDE] = ((random.next() - 0.5) * BOUNDS * 0.7) as f32;
        data[i * DUCK_STRIDE + 1] = 0.0;
        data[i * DUCK_STRIDE + 2] = ((random.next() - 0.5) * BOUNDS * 0.7) as f32;
    }
    data
}

pub fn init() -> App {
    // `const simplex = new SimplexNoise();` at module load: the first 256
    // `Math.random()` draws.
    let mut random = DeterministicRandom::new();
    let simplex = SimplexNoise::new(|| random.next());

    let mut camera = PerspectiveCamera::new(75.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 3000.0);
    camera.node.borrow_mut().position.set(0.0, 2.00, 4.0);
    camera.look_at(&Vector3::new(0.0, 0.0, 0.0));

    let mut scene = Scene::new();

    let sun = DirectionalLight::new(Color::from_hex(0xFFFFFF), 4.0);
    sun.borrow_mut().position.set(-1.0, 2.6, 1.4);
    scene.add(&sun);

    //

    let (mouse_pos_node, mouse_pos) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);
    let (mouse_speed_node, mouse_speed) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);
    let (mouse_deep_node, mouse_deep) = uniform_settable(Type::F32, vec![0.5]);
    let (mouse_size_node, mouse_size) = uniform_settable(Type::F32, vec![0.12]);
    let (viscosity_node, viscosity) = uniform_settable(Type::F32, vec![0.96]);
    let fx = EffectNodes {
        mouse_pos: mouse_pos_node,
        mouse_speed: mouse_speed_node,
        mouse_deep: mouse_deep_node,
        mouse_size: mouse_size_node,
        viscosity: viscosity_node,
    };
    let effect_controller = EffectController {
        mouse_pos,
        mouse_speed,
        mouse_deep,
        mouse_size,
        viscosity,
        ducks_enabled: true,
        wireframe: false,
        speed: 5,
    };
    let (read_from_a_node, read_from_a) = uniform_settable(Type::F32, vec![1.0]);

    // Initialize height storage buffers
    let heights = initial_heights(&simplex);

    // Ping-pong height storage buffers
    let height_a = storage_f32(&heights, Type::F32);
    let height_b = storage_f32(&heights, Type::F32);
    let prev_height = storage_f32(&heights, Type::F32);

    // Initialize sphere mesh instance position and velocity (below, after
    // the pool, as the page does); the ducks' storage is made here so the
    // kernels and materials can name it.
    let duck_data = initial_ducks(&mut random);
    let duck_struct = struct_type(
        // `struct( { position: 'vec3', velocity: 'vec2' } )` has no name;
        // `getStructTypeFromNode()` names it `StructType` + its index, and it
        // is the page's first struct.
        "StructType0",
        vec![
            StructMember::new("position", Type::Vec3),
            StructMember::new("velocity", Type::Vec2),
        ],
    );
    let ducks = instanced_struct_array(&duck_data, duck_struct);

    let storage = Storage {
        height_a,
        height_b,
        prev_height,
        ducks,
    };

    // Create both ping-pong compute shaders
    let compute_height_a_to_b = compute_height(
        &storage.height_a,
        &storage.height_b,
        &storage.prev_height,
        &fx,
        "Update Height A→B",
    );
    let compute_height_b_to_a = compute_height(
        &storage.height_b,
        &storage.height_a,
        &storage.prev_height,
        &fx,
        "Update Height B→A",
    );

    // Water Geometry corresponds with buffered compute grid.
    let water_geometry = plane_geometry(BOUNDS, BOUNDS, WIDTH - 1, WIDTH - 1);

    let mut water_material = MeshBasicNodeMaterial::standard(Color::from_hex(0x9bd2ec), 0.0, 0.9);
    water_material.transparent = true;
    water_material.opacity = 0.8;
    water_material.side = Side::Double;

    // To correct the lighting as our mesh undulates, we have to reassign the
    // normals in the normal shader.
    let [normal_x, normal_y] = current_normals(&read_from_a_node, &storage, &vertex_index());
    water_material.normal_node = Some(
        transform_normal_to_view(vec3_join(vec![normal_x, normal_y.negate(), float(1.0)]))
            .to_vertex_stage(),
    );

    water_material.position_node = Some(vec3_join(vec![
        position_local().x(),
        position_local().y(),
        current_height(&read_from_a_node, &storage, vertex_index()),
    ]));

    let water_mesh = Mesh::new(Rc::new(water_geometry), water_material);
    {
        let mut object = water_mesh.borrow_mut();
        object.set_rotation(-PI * 0.5, 0.0, 0.0);
        object.matrix_auto_update = false;
        object.update_matrix();
    }

    scene.add(&water_mesh);

    // Pool border
    let mut border_geom = torus_geometry(4.2, 0.1, 12, 4);
    border_geom.rotate_x(PI * 0.5);
    border_geom.rotate_y(PI * 0.25);
    let pool_border = Mesh::new(
        Rc::new(border_geom),
        MeshBasicNodeMaterial::standard(Color::from_hex(0x908877), 0.2, 0.0),
    );
    scene.add(&pool_border);

    // THREE.Mesh just for mouse raycasting
    let geometry_ray = plane_geometry(BOUNDS, BOUNDS, 1, 1);
    let mut ray_material = MeshBasicNodeMaterial::new();
    ray_material.color = Color::from_hex(0xFFFFFF);
    ray_material.visible = false;
    let mesh_ray = Mesh::new(Rc::new(geometry_ray), ray_material);
    {
        let mut object = mesh_ray.borrow_mut();
        object.set_rotation(-PI / 2.0, 0.0, 0.0);
        object.matrix_auto_update = false;
        object.update_matrix();
    }
    scene.add(&mesh_ray);

    let compute_ducks = compute_ducks(&read_from_a_node, &storage);

    // Models / Textures

    // `hdrLoader.loadAsync( 'blouberg_sunrise_2_1k.hdr' )` and
    // `glbloader.loadAsync( 'duck.glb' )`; the loader decodes
    // `KHR_draco_mesh_compression` itself (the page's `DRACOLoader`).
    let env = HdrLoader::new()
        .load(examples_dir().join("textures/equirectangular/blouberg_sunrise_2_1k.hdr"))
        .expect("three-rs: textures/equirectangular/blouberg_sunrise_2_1k.hdr");
    let model = GltfLoader::load(examples_dir().join("models/gltf/duck.glb"))
        .expect("three-rs: models/gltf/duck.glb");

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 0.5;

    // `env.mapping = THREE.EquirectangularReflectionMapping;
    // scene.environment = env; scene.background = env;` — with a non-zero
    // `backgroundBlurriness` the skybox is a cubeUV read of the same PMREM
    // the environment is.
    let mut environment = PmremEnvironment::from_equirectangular(&env);
    environment.update(&mut renderer).unwrap();
    scene.environment = Some(environment.handle());
    scene.background = Some(Background::Pmrem(environment.handle()));
    scene.background_blurriness = 0.3;
    scene.environment_intensity = 1.25;

    // `duckModel = model.scene.children[ 0 ]`, its material's positionNode
    // set to the instance's position from the duck storage; the
    // `InstancedMesh` shares its geometry and material.
    let duck_model = model.scene.children()[0].clone();
    let (duck_geometry, mut duck_material) = {
        let object = duck_model.borrow();
        let mesh = object.mesh().expect("three-rs: the duck is a mesh");
        (
            mesh.geometry.clone(),
            mesh.material
                .clone()
                .expect("three-rs: the duck has a material"),
        )
    };
    let instance_position = storage.ducks.element_member(instance_index(), "position");
    duck_material.position_node = Some(position_local().add(instance_position));

    let duck_mesh = InstancedMesh::new(duck_geometry, duck_material, NUM_DUCKS);
    scene.add(&duck_mesh);

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);

    App {
        renderer,
        scene,
        camera,
        environment,
        controls,
        effect_controller,
        storage,
        read_from_a,
        compute_height_a_to_b,
        compute_height_b_to_a,
        compute_ducks,
        water_mesh,
        pool_border,
        mesh_ray,
        duck_mesh,
        frame: 0,
        ping_pong: 0,
        mouse_down: false,
        first_click: true,
        update_origin_mouse_down: false,
        mouse_coords: Vector2::new(0.0, 0.0),
        raycaster: Raycaster::default(),
        film_time: 0.0,
    }
}

/// The page's `setMouseCoords( x, y )`, `client_x` / `client_y` in the
/// canvas' own `width` x `height` (the page's `onPointerMove`).
pub fn pointer_move(app: &mut App, client_x: f64, client_y: f64, width: f64, height: f64) {
    app.mouse_coords.x = (client_x / width) * 2.0 - 1.0;
    app.mouse_coords.y = -(client_y / height) * 2.0 + 1.0;
}

/// The page's `onPointerDown()`.
pub fn pointer_down(app: &mut App) {
    app.mouse_down = true;
    app.first_click = true;
    app.update_origin_mouse_down = true;
}

/// The page's `onPointerUp()`.
pub fn pointer_up(app: &mut App) {
    app.mouse_down = false;
    app.first_click = false;
    app.update_origin_mouse_down = false;

    app.controls.enabled = true;
}

/// The page's `raycast()`: while the pointer is down over the pool, the
/// point under it becomes `mousePos` and its movement `mouseSpeed`, and the
/// controls let go of the pointer; otherwise the speed is zero.
fn raycast(app: &mut App) {
    let fx = &app.effect_controller;
    if app.mouse_down && (app.first_click || !app.controls.enabled) {
        app.raycaster
            .set_from_camera(&app.mouse_coords, &app.camera);

        let intersects = app.raycaster.intersect_object(&app.mesh_ray, false);

        if let Some(intersect) = intersects.first() {
            let point = intersect.point;

            if app.update_origin_mouse_down {
                fx.mouse_pos.set(vec![point.x, point.z]);

                app.update_origin_mouse_down = false;
            }

            let mouse_pos = fx.mouse_pos.get();
            fx.mouse_speed
                .set(vec![point.x - mouse_pos[0], point.z - mouse_pos[1]]);

            fx.mouse_pos.set(vec![point.x, point.z]);

            if app.first_click {
                app.controls.enabled = false;
            }
        } else {
            app.update_origin_mouse_down = true;

            fx.mouse_speed.set(vec![0.0, 0.0]);
        }

        app.first_click = false;
    } else {
        app.update_origin_mouse_down = true;

        fx.mouse_speed.set(vec![0.0, 0.0]);
    }
}

/// The page's `render()`: the raycast, then every `7 - speed` frames one
/// height step (A→B or B→A, the material switched to read what was just
/// written) and one duck step, then the draw.
pub fn animate(app: &mut App) {
    raycast(app);

    app.frame += 1;

    if app.frame >= 7 - app.effect_controller.speed {
        // Ping-pong: alternate which buffer we read from and write to
        if app.ping_pong == 0 {
            app.renderer
                .compute_with_dispatch_size(&app.compute_height_a_to_b, [8, 8, 1])
                .unwrap();
            app.read_from_a.set(vec![0.0]); // Material now reads from B (just written)
        } else {
            app.renderer
                .compute_with_dispatch_size(&app.compute_height_b_to_a, [8, 8, 1])
                .unwrap();
            app.read_from_a.set(vec![1.0]); // Material now reads from A (just written)
        }

        app.ping_pong = 1 - app.ping_pong;

        if app.effect_controller.ducks_enabled {
            app.renderer.compute(&app.compute_ducks).unwrap();
        }

        app.frame = 0;
    }

    app.environment.update(&mut app.renderer).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// A host's film, never the graded frame: the page's own `OrbitControls`
/// turn the camera slowly round the pool (`autoRotate` at 2, one turn in
/// 30 s, the page's settings put back after), and a held pointer sweeps an
/// ellipse over the water every four seconds, as a user's drag would: the
/// page's own `raycast()` turns its movement into `mouseSpeed`, which
/// pushes the water down along the stroke, and the ducks ride the waves.
pub fn film(app: &mut App, delta: f64) -> bool {
    let (auto_rotate, speed) = (app.controls.auto_rotate, app.controls.auto_rotate_speed);
    app.controls.auto_rotate = true;
    app.controls.auto_rotate_speed = 2.0;
    app.controls.update(&mut app.camera, Some(delta));
    app.controls.auto_rotate = auto_rotate;
    app.controls.auto_rotate_speed = speed;

    if !app.mouse_down {
        pointer_down(app);
    }
    app.film_time += delta;
    let phase = app.film_time * std::f64::consts::TAU / 4.0;
    let x = INNER_WIDTH / 2.0 + 180.0 * phase.cos();
    let y = INNER_HEIGHT * 0.6 + 60.0 * phase.sin();
    pointer_move(app, x, y, INNER_WIDTH, INNER_HEIGHT);
    true
}

/// The GUI's `ducksEnabled` checkbox.
pub fn set_ducks_enabled(app: &mut App, enabled: bool) {
    app.effect_controller.ducks_enabled = enabled;
    app.duck_mesh.borrow_mut().visible = enabled;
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

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs.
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
        .unwrap_or_else(|| "target/webgpu_compute_water.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
