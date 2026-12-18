//! Port of `three.js/examples/webgpu_skinning_instancing_individual.html`,
//! calling the three-rs API in the same order the page's `init()`, its glTF
//! callback and `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! Thirty Michelles dancing in two rings, each at her own point in the clip
//! and with her own proportions (five body types: head, belly, chest, arm and
//! leg bones scaled, a belly morph, and an instance scale), all drawn by one
//! `Mesh` with `count = 30`. Every frame the page poses the one glTF skeleton
//! thirty times on the CPU (`mixer.setTime( elapsed + timeOffsets[ i ] )`, the
//! proportions, `skeleton.update()`), copies each pose's bone matrices and an
//! instance matrix (feet on the ground) into storage buffers, and one compute
//! kernel skins every vertex of every instance into a `vec4` array that the
//! material reads back by `instanceIndex` and `vertexIndex` as its
//! `positionNode` and `normalNode`; the shadow pass draws the same positions.
//! Lit by a hemisphere light, a shadow-casting key and a rim light over a
//! `ShadowMaterial` floor, with a `RoomEnvironment` PMREM and
//! `NeutralToneMapping`; the background is `screenUV.y` between two greys.
//!
//! # The storage writes
//!
//! Three writes `boneMatrices.array` and `instanceMatrices.array` and sets
//! `needsUpdate = true`; the port writes [`StorageBufferAttribute::data_mut`]
//! and calls `renderer.update_storage_attribute()` at the same two places
//! (and once for `bellyWeights`, which the page also flags).
//!
//! # The graded frame
//!
//! The clock is pinned, so `timer.getElapsed()` is 0 and instance `i` is at
//! `duration * i / 30` into the clip. The page draws no `Math.random`.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::animation::AnimationMixer;
use three_rs::core::{ArrayKind, StorageBufferAttribute, TypedArray};
use three_rs::loaders::GltfLoader;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    attribute_array, color, float, instance_index, mat3_join, screen_uv, storage, to_varying,
    transform_normal, transform_normal_to_view, uint, uniform_value, vec4_join, vertex_index,
    StorageArray,
};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::{
    plane_geometry, Background, Color, DirectionalLight, HemisphereLight, Mesh, ObjectRef,
    PerspectiveCamera, Renderer, RendererParameters, RoomEnvironment, Scene, ShadowNodeMaterial,
    Timer, ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const instanceCount = 30`.
const INSTANCE_COUNT: usize = 30;

/// One of the page's `bodyTypes`.
#[derive(Clone, Copy, Debug)]
pub struct BodyType {
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    pub belly: f64,
    pub head_scale: f64,
    pub belly_width: f64,
    pub chest_width: f64,
    pub arm_length: f64,
    pub leg_length: f64,
}

const BODY_TYPES: [BodyType; 5] = [
    BodyType {
        width: 0.92,
        height: 1.09,
        depth: 0.92,
        belly: 0.0,
        head_scale: 0.96,
        belly_width: 0.98,
        chest_width: 0.98,
        arm_length: 1.03,
        leg_length: 1.04,
    },
    BodyType {
        width: 1.0,
        height: 1.05,
        depth: 0.99,
        belly: 0.0,
        head_scale: 0.98,
        belly_width: 1.0,
        chest_width: 1.03,
        arm_length: 1.02,
        leg_length: 1.02,
    },
    BodyType {
        width: 1.0,
        height: 1.0,
        depth: 1.0,
        belly: 0.0,
        head_scale: 1.0,
        belly_width: 1.0,
        chest_width: 1.0,
        arm_length: 1.0,
        leg_length: 1.0,
    },
    BodyType {
        width: 1.08,
        height: 0.9,
        depth: 1.1,
        belly: 0.75,
        head_scale: 1.06,
        belly_width: 1.12,
        chest_width: 1.0,
        arm_length: 0.9,
        leg_length: 0.9,
    },
    BodyType {
        width: 1.2,
        height: 0.8,
        depth: 1.22,
        belly: 1.6,
        head_scale: 1.12,
        belly_width: 1.24,
        chest_width: 1.04,
        arm_length: 0.72,
        leg_length: 0.7,
    },
];

/// `{ ...bodyType, size, x, y }`, one per instance.
#[derive(Clone, Copy, Debug)]
pub struct Variation {
    pub body: BodyType,
    pub size: f64,
    pub x: f64,
    pub y: f64,
}

/// The page's `proportionBones`.
pub struct ProportionBones {
    pub head: ObjectRef,
    pub belly: ObjectRef,
    pub chest: ObjectRef,
    pub arms: Vec<ObjectRef>,
    pub legs: Vec<ObjectRef>,
    pub base_scales: Vec<Vector3>,
}

/// One entry of `skeletonStates`.
pub struct SkeletonState {
    pub skeleton: Rc<std::cell::RefCell<three_rs::objects::Skeleton>>,
    pub bone_count: usize,
    pub bone_matrices: StorageBufferAttribute,
    pub bone_matrices_node: StorageArray,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    /// The page's module-level `timer`.
    pub timer: Timer,
    pub mixer: AnimationMixer,
    /// `animatedObject`, the glTF's scene.
    pub animated_object: ObjectRef,
    pub proportion_bones: ProportionBones,
    /// `referenceMesh`, the first skinned mesh.
    pub reference_mesh: ObjectRef,
    pub foot_bones: [ObjectRef; 2],
    pub ground_foot: f64,
    pub instance_matrices: StorageBufferAttribute,
    pub skeleton_states: Vec<SkeletonState>,
    /// `computeSkinning`: the last skinned mesh's kernel, as the page keeps it.
    pub compute_skinning: ComputeFlow,
    pub time_offsets: Vec<f64>,
    pub variations: Vec<Variation>,
    /// `scene.environment`'s PMREM, kept alive.
    pub environment: PmremEnvironment,
}

/// `createSourceVertexAttribute( geometry )`: per vertex three `vec4`s — the
/// position, the normal and the belly offset (x and z pushed out around
/// y = 0.94).
fn create_source_vertex_attribute(geometry: &three_rs::BufferGeometry) -> StorageBufferAttribute {
    let position = geometry.get_attribute("position").expect("positions");
    let normal = geometry.get_attribute("normal").expect("normals");
    let count = position.count();

    let mut data = vec![0f32; count * 12];

    for i in 0..count {
        let amount = (1.0 - (position.get_y(i) - 0.94).abs() / 0.3).max(0.0) * 0.8;

        // `bellyPosition` is a clone of `position`, so a `Float32Array`.
        let belly = [
            (position.get_x(i) * amount) as f32,
            0.0,
            (position.get_z(i) * amount) as f32,
        ];

        let offset = i * 12;
        data[offset] = position.get_x(i) as f32;
        data[offset + 1] = position.get_y(i) as f32;
        data[offset + 2] = position.get_z(i) as f32;
        data[offset + 4] = normal.get_x(i) as f32;
        data[offset + 5] = normal.get_y(i) as f32;
        data[offset + 6] = normal.get_z(i) as f32;
        data[offset + 8] = belly[0];
        data[offset + 9] = belly[1];
        data[offset + 10] = belly[2];
    }

    StorageBufferAttribute::new(data, 4, ArrayKind::F32)
}

/// `createComputedMesh( source, instanceCount )`: the kernel that skins
/// `source` once per instance, and the `Mesh` that draws its output, added
/// beside `source` (which is hidden).
fn create_computed_mesh(
    source: &ObjectRef,
    state: &SkeletonState,
    belly_weights_node: &StorageArray,
    instance_matrices_node: &StorageArray,
) -> ComputeFlow {
    let (geometry, mut material, bind_matrix, bind_matrix_inverse) = {
        let object = source.borrow();
        let skin = object.skinned_mesh().expect("a skinned mesh");
        (
            skin.mesh.geometry.clone(),
            skin.mesh.material.clone().expect("a material"),
            skin.bind_matrix,
            skin.bind_matrix_inverse,
        )
    };
    let vertex_count = geometry
        .get_attribute("position")
        .expect("positions")
        .count();

    let source_vertices = storage(
        &create_source_vertex_attribute(&geometry),
        Type::Vec4,
        vertex_count * 3,
    )
    .to_read_only();

    // `new Uint32Array( geometry.getAttribute( 'skinIndex' ).array )`.
    let skin_index = geometry.get_attribute("skinIndex").expect("skin indices");
    let skin_index_array: Vec<u32> = (0..skin_index.count() * 4)
        .map(|k| skin_index.get_component(k / 4, k % 4) as u32)
        .collect();
    let skin_indices = storage(
        &StorageBufferAttribute::new(TypedArray::U32(skin_index_array), 4, ArrayKind::U32),
        Type::UVec4,
        vertex_count,
    )
    .to_read_only();

    let skin_weight = geometry.get_attribute("skinWeight").expect("skin weights");
    let skin_weight_array: Vec<f32> = (0..skin_weight.count() * 4)
        .map(|k| skin_weight.get_component(k / 4, k % 4) as f32)
        .collect();
    let skin_weights = storage(
        &StorageBufferAttribute::new(skin_weight_array, 4, ArrayKind::F32),
        Type::Vec4,
        vertex_count,
    )
    .to_read_only();

    let bind_matrix = uniform_value(Type::Mat4, bind_matrix.elements.to_vec());
    let bind_matrix_inverse = uniform_value(Type::Mat4, bind_matrix_inverse.elements.to_vec());

    let vertices = attribute_array(INSTANCE_COUNT * vertex_count * 2, Type::Vec4);

    let compute_skinning = {
        let source_vertex = instance_index().modulo(uint(vertex_count as u32));
        let mesh_instance = instance_index().div(uint(vertex_count as u32));
        let source_offset = source_vertex.mul(uint(3));
        let target_offset = instance_index().mul(uint(2));
        let bone_offset = mesh_instance.mul(uint(state.bone_count as u32));

        let skin_index = skin_indices.element(source_vertex.clone());
        let skin_weight = skin_weights.element(source_vertex);

        let morph_position = source_vertices.element(source_offset.clone()).xyz().add(
            source_vertices
                .element(source_offset.add(uint(2)))
                .xyz()
                .mul(belly_weights_node.element(mesh_instance.clone())),
        );

        let skin_vertex = bind_matrix.mul(morph_position);

        let bones = &state.bone_matrices_node;
        let bone_mat_x = bones.element(bone_offset.add(skin_index.x()));
        let bone_mat_y = bones.element(bone_offset.add(skin_index.y()));
        let bone_mat_z = bones.element(bone_offset.add(skin_index.z()));
        let bone_mat_w = bones.element(bone_offset.add(skin_index.w()));

        // `add( a, b, c, d )` is `( ( a + b ) + c ) + d`.
        let skin_matrix = skin_weight
            .x()
            .mul(bone_mat_x.clone())
            .add(skin_weight.y().mul(bone_mat_y.clone()))
            .add(skin_weight.z().mul(bone_mat_z.clone()))
            .add(skin_weight.w().mul(bone_mat_w.clone()));

        let skin_position = bind_matrix_inverse
            .mul(
                bone_mat_x
                    .mul(skin_weight.x())
                    .mul(skin_vertex.clone())
                    .add(bone_mat_y.mul(skin_weight.y()).mul(skin_vertex.clone()))
                    .add(bone_mat_z.mul(skin_weight.z()).mul(skin_vertex.clone()))
                    .add(bone_mat_w.mul(skin_weight.w()).mul(skin_vertex)),
            )
            .xyz();

        let skin_matrix3 = mat3_join(vec![bind_matrix_inverse
            .mul(skin_matrix)
            .mul(bind_matrix.clone())]);
        let skin_normal =
            skin_matrix3.mul(source_vertices.element(source_offset.add(uint(1))).xyz());

        let instance_matrix = instance_matrices_node.element(mesh_instance);

        let mut flow = ComputeFlow::new(
            vec![
                vertices
                    .element(target_offset.clone())
                    .assign(vec4_join(vec![
                        instance_matrix.mul(skin_position).xyz(),
                        float(1.0),
                    ])),
                vertices
                    .element(target_offset.add(uint(1)))
                    .assign(vec4_join(vec![
                        transform_normal(skin_normal, instance_matrix),
                        float(0.0),
                    ])),
            ],
            INSTANCE_COUNT * vertex_count,
        );
        flow.name = Some("Compute Instanced Skinning".to_string());
        flow
    };

    let mesh_vertex = instance_index()
        .mul(uint(vertex_count as u32))
        .add(vertex_index())
        .mul(uint(2));

    material.position_node = Some(vertices.element(mesh_vertex.clone()).xyz());
    material.normal_node = Some(to_varying(
        None,
        transform_normal_to_view(vertices.element(mesh_vertex.add(uint(1))).xyz()),
    ));

    let mesh = Mesh::new(geometry, material);
    {
        let mut object = mesh.borrow_mut();
        object.mesh_mut().expect("a mesh").count = Some(INSTANCE_COUNT);
        object.cast_shadow = true;
        object.frustum_culled = false;
    }

    source
        .parent()
        .expect("the skinned mesh's parent")
        .add(&mesh);
    source.borrow_mut().visible = false;

    compute_skinning
}

pub fn init() -> App {
    let three = three_rs::testing::three_js_dir();

    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.01, 60.0);
    camera.node.borrow_mut().position.set(4.6, 3.3, 6.2);

    let mut scene = Scene::new();
    scene.background = Some(Background::Node(
        screen_uv().y().mix(color(0x8f989c), color(0xe7eaeb)),
    ));

    // `const timer = new THREE.Timer(); timer.connect( document );`
    let timer = Timer::new();

    scene.add(&HemisphereLight::new(
        Color::from_hex(0xffffff),
        Color::from_hex(0x939b9e),
        1.2,
    ));

    let directional_light = DirectionalLight::new(Color::from_hex(0xfffbf4), 2.8);
    {
        let mut object = directional_light.borrow_mut();
        object.position.set(-4.0, 10.0, 8.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.x = 2048.0;
        shadow.map_size.y = 2048.0;
        shadow.camera.set_bounds(-5.0, 5.0, 5.0, -5.0);
        shadow.camera.set_near(0.1);
        shadow.camera.set_far(30.0);
        shadow.camera.update_projection_matrix();
    }
    scene.add(&directional_light);

    let rim_light = DirectionalLight::new(Color::from_hex(0xe8f4ff), 0.85);
    rim_light.borrow_mut().position.set(7.0, 5.0, -5.0);
    scene.add(&rim_light);

    let ground = Mesh::new(
        Rc::new(plane_geometry(400.0, 400.0, 1, 1)),
        ShadowNodeMaterial::shadow(Color::from_hex(0x5d6568), 0.3),
    );
    {
        let mut object = ground.borrow_mut();
        object.set_rotation(-PI / 2.0, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&ground);

    // `new GLTFLoader().load( 'models/gltf/Michelle.glb', function ( gltf ) { … } )`
    // — the callback runs before the harness's frame.
    let gltf = GltfLoader::load(three.join("examples/models/gltf/Michelle.glb"))
        .expect("three-rs: Michelle.glb loads");

    let object = gltf.scene.clone();
    let duration = gltf.animations[0].duration;
    let mut skinned_meshes = Vec::new();

    let animated_object = object.clone();
    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);

    object.traverse(&mut |child| {
        if child.borrow().skinned_mesh().is_some() {
            skinned_meshes.push(child.clone());
        }
    });

    let reference_mesh = skinned_meshes[0].clone();
    let skeleton = reference_mesh
        .borrow()
        .skinned_mesh()
        .unwrap()
        .skeleton
        .clone()
        .expect("Michelle is bound to a skeleton");
    let get_bone = |name: &str| -> ObjectRef {
        skeleton
            .borrow()
            .bones
            .iter()
            .find(|bone| bone.borrow().name.ends_with(name))
            .cloned()
            .unwrap_or_else(|| panic!("three-rs: Michelle has a bone ending {name}"))
    };

    let proportion_targets: Vec<ObjectRef> = [
        "Head",
        "Spine",
        "Spine2",
        "LeftArm",
        "RightArm",
        "LeftForeArm",
        "RightForeArm",
        "LeftUpLeg",
        "RightUpLeg",
        "LeftLeg",
        "RightLeg",
    ]
    .iter()
    .map(|name| get_bone(name))
    .collect();

    let proportion_bones = ProportionBones {
        head: proportion_targets[0].clone(),
        belly: proportion_targets[1].clone(),
        chest: proportion_targets[2].clone(),
        arms: proportion_targets[3..7].to_vec(),
        legs: proportion_targets[7..].to_vec(),
        base_scales: proportion_targets
            .iter()
            .map(|bone| bone.borrow().scale)
            .collect(),
    };

    let foot_bones = [get_bone("LeftFoot"), get_bone("RightFoot")];

    let belly_weights = StorageBufferAttribute::new(INSTANCE_COUNT, 1, ArrayKind::F32);
    let instance_matrices = StorageBufferAttribute::new(INSTANCE_COUNT, 16, ArrayKind::F32);
    let belly_weights_node = storage(&belly_weights, Type::F32, INSTANCE_COUNT).to_read_only();
    let instance_matrices_node =
        storage(&instance_matrices, Type::Mat4, INSTANCE_COUNT).to_read_only();

    let mut time_offsets = Vec::with_capacity(INSTANCE_COUNT);
    let mut variations = Vec::with_capacity(INSTANCE_COUNT);

    for i in 0..INSTANCE_COUNT {
        let body = BODY_TYPES[i % BODY_TYPES.len()];
        let is_child = i % 2 == 0;
        let size = if is_child {
            if i % 4 == 0 {
                0.68
            } else {
                0.78
            }
        } else {
            1.0
        };
        let inner_ring = i < 10;
        let ring_index = if inner_ring { i } else { i - 10 };
        let ring_count = if inner_ring { 10 } else { 20 };
        let angle = ring_index as f64 / ring_count as f64 * PI * 2.0;
        let radius = if inner_ring { 175.0 } else { 340.0 };

        time_offsets.push(duration * i as f64 / INSTANCE_COUNT as f64);
        variations.push(Variation {
            body,
            size,
            x: angle.sin() * radius,
            y: angle.cos() * radius,
        });

        if let TypedArray::F32(array) = &mut *belly_weights.data_mut() {
            array[i] = body.belly as f32;
        }
    }

    animated_object.update_matrix_world(true);
    skeleton.borrow_mut().update();

    let ground_foot = get_foot_coordinate(&foot_bones, &reference_mesh);

    // `getSkeletonState( source.skeleton, instanceCount )`, per distinct
    // skeleton.
    let mut skeleton_states: Vec<SkeletonState> = Vec::new();
    let mut compute_skinning = None;
    for child in &skinned_meshes {
        let child_skeleton = child
            .borrow()
            .skinned_mesh()
            .unwrap()
            .skeleton
            .clone()
            .expect("a skeleton");
        let index = match skeleton_states
            .iter()
            .position(|state| Rc::ptr_eq(&state.skeleton, &child_skeleton))
        {
            Some(index) => index,
            None => {
                let bone_count = child_skeleton.borrow().bones.len();
                let bone_matrices =
                    StorageBufferAttribute::new(INSTANCE_COUNT * bone_count, 16, ArrayKind::F32);
                let bone_matrices_node =
                    storage(&bone_matrices, Type::Mat4, bone_matrices.count()).to_read_only();
                skeleton_states.push(SkeletonState {
                    skeleton: child_skeleton,
                    bone_count,
                    bone_matrices,
                    bone_matrices_node,
                });
                skeleton_states.len() - 1
            }
        };
        compute_skinning = Some(create_computed_mesh(
            child,
            &skeleton_states[index],
            &belly_weights_node,
            &instance_matrices_node,
        ));
    }

    scene.add(&object);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 0.96;

    // `bellyWeights.needsUpdate = true`.
    renderer.update_storage_attribute(&belly_weights);

    let mut room = RoomEnvironment::new();
    let environment = PmremEnvironment::from_scene(&mut renderer, &mut room, 0.04).unwrap();
    scene.environment = Some(environment.handle());

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 0.75, 0.0);
    controls.enable_damping = true;
    controls.min_distance = 3.0;
    controls.max_distance = 25.0;
    controls.max_polar_angle = PI / 2.0;
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
        timer,
        mixer,
        animated_object,
        proportion_bones,
        reference_mesh,
        foot_bones,
        ground_foot,
        instance_matrices,
        skeleton_states,
        compute_skinning: compute_skinning.expect("Michelle has a skinned mesh"),
        time_offsets,
        variations,
        environment,
    }
}

/// `applyProportions( variation )`.
fn apply_proportions(bones: &ProportionBones, variation: &Variation) {
    let all: Vec<&ObjectRef> = [&bones.head, &bones.belly, &bones.chest]
        .into_iter()
        .chain(bones.arms.iter())
        .chain(bones.legs.iter())
        .collect();
    for (bone, base) in all.iter().zip(&bones.base_scales) {
        bone.borrow_mut().scale.copy(base);
    }

    let body = &variation.body;
    bones
        .head
        .borrow_mut()
        .scale
        .multiply_scalar(body.head_scale);
    {
        let mut belly = bones.belly.borrow_mut();
        belly.scale.x *= body.belly_width;
        belly.scale.z *= body.belly_width;
    }
    {
        let mut chest = bones.chest.borrow_mut();
        chest.scale.x *= body.chest_width;
        chest.scale.z *= body.chest_width;
    }
    for bone in &bones.arms {
        bone.borrow_mut().scale.y *= body.arm_length;
    }
    for bone in &bones.legs {
        bone.borrow_mut().scale.y *= body.leg_length;
    }
}

/// `getFootCoordinate()`: the higher of the two feet's z in the reference
/// mesh's space (Michelle's mesh is z-up).
fn get_foot_coordinate(foot_bones: &[ObjectRef; 2], reference_mesh: &ObjectRef) -> f64 {
    let mut left_foot = foot_bones[0].get_world_position();
    let mut right_foot = foot_bones[1].get_world_position();
    reference_mesh.world_to_local(&mut left_foot);
    reference_mesh.world_to_local(&mut right_foot);
    left_foot.z.max(right_foot.z)
}

/// `updateInstanceMatrix( index, variation )`: the instance's place on its
/// ring, its scale, and its feet put on the ground.
fn update_instance_matrix(app: &App, index: usize, variation: &Variation) {
    let foot = get_foot_coordinate(&app.foot_bones, &app.reference_mesh);
    let body = &variation.body;
    let mut dummy = three_rs::core::Object3D::default();
    dummy.position.set(
        variation.x,
        variation.y,
        app.ground_foot - foot * body.height * variation.size,
    );
    dummy
        .scale
        .set(body.width, body.depth, body.height)
        .multiply_scalar(variation.size);
    dummy.update_matrix();
    let elements = dummy.matrix.to_array();
    if let TypedArray::F32(array) = &mut *app.instance_matrices.data_mut() {
        for (slot, e) in array[index * 16..index * 16 + 16].iter_mut().zip(elements) {
            *slot = e as f32;
        }
    }
}

/// The page's `animate()`: thirty poses into the storage buffers, the
/// skinning kernel, then `renderer.render()`.
pub fn animate(app: &mut App) {
    app.timer.update();
    app.controls.update(&mut app.camera, None);

    let elapsed = app.timer.get_elapsed();

    let poses: Vec<(f64, Variation)> = app
        .time_offsets
        .iter()
        .copied()
        .zip(app.variations.iter().copied())
        .collect();

    for (i, (offset, variation)) in poses.into_iter().enumerate() {
        app.mixer.set_time(elapsed + offset);
        apply_proportions(&app.proportion_bones, &variation);
        app.animated_object.update_matrix_world(true);

        for state in &app.skeleton_states {
            state.skeleton.borrow_mut().update();
            let skeleton = state.skeleton.borrow();
            if let TypedArray::F32(array) = &mut *state.bone_matrices.data_mut() {
                let offset = i * state.bone_count * 16;
                array[offset..offset + skeleton.bone_matrices.len()]
                    .copy_from_slice(&skeleton.bone_matrices);
            }
        }

        update_instance_matrix(app, i, &variation);
    }

    for state in &app.skeleton_states {
        app.renderer.update_storage_attribute(&state.bone_matrices);
    }
    app.renderer
        .update_storage_attribute(&app.instance_matrices);
    app.renderer.compute(&app.compute_skinning).unwrap();

    app.renderer.render(&app.scene, &mut app.camera);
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
        .unwrap_or_else(|| "target/webgpu_skinning_instancing_individual.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
