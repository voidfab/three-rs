//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/jsm/utils/SkeletonUtils.js`: [`retarget`],
//! [`retarget_clip`] and [`clone`].
//!
//! Three's options object is [`RetargetOptions`]. Three fills in its defaults
//! by writing them into the object the caller passed, and `retarget()` on a
//! skeleton target also turns `useTargetMatrix` on and `preserveBoneMatrix` off
//! there for good; both functions here take the options mutably and do the
//! same, so a caller reusing one options value sees what three's caller sees.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::animation::{
    AnimationBlendMode, AnimationClip, AnimationMixer, KeyframeTrack, SceneResolver,
};
use crate::core::ObjectRef;
use crate::helpers::SkeletonHelper;
use crate::math::{Matrix4, Quaternion, Vector3};
use crate::objects::{Payload, Skeleton, SkinnedMesh};

/// How `getBoneName` maps a target bone to the name of its source bone.
/// `None` is three's `undefined`.
pub type BoneNameFn = Rc<dyn Fn(&ObjectRef) -> Option<String>>;

/// `SkeletonUtils~RetargetOptions`. [`Default`] is three's defaults.
#[derive(Clone)]
pub struct RetargetOptions {
    /// `useFirstFramePosition`: [`retarget_clip`] subtracts the hip's
    /// position on the first frame from every frame's.
    pub use_first_frame_position: bool,
    /// `fps`: the rate the clip is resampled at. `None` is three's
    /// `undefined`, which [`retarget_clip`] fills in from the track with the
    /// most keys.
    pub fps: Option<f64>,
    /// `names`: target bone name to source bone name.
    pub names: HashMap<String, String>,
    /// `getBoneName`: used in place of [`names`](Self::names) when set.
    pub get_bone_name: Option<BoneNameFn>,
    /// `trim`: the start and end of the part of the clip to resample, in
    /// seconds.
    pub trim: Option<[f64; 2]>,
    /// `preserveBoneMatrix`.
    pub preserve_bone_matrix: bool,
    /// `preserveBonePositions`: every bone but the hip keeps its position.
    pub preserve_bone_positions: bool,
    /// `useTargetMatrix`.
    pub use_target_matrix: bool,
    /// `hip`: the name of the source's hip bone.
    pub hip: String,
    /// `hipInfluence`.
    pub hip_influence: Vector3,
    /// `scale`.
    pub scale: f64,
    /// `localOffsets`: per target bone name, a matrix applied after the
    /// retargeted rotation.
    pub local_offsets: Option<HashMap<String, Matrix4>>,
    /// `hipPosition`: added to the hip's position, times `scale`.
    pub hip_position: Option<Vector3>,
}

impl Default for RetargetOptions {
    fn default() -> Self {
        Self {
            use_first_frame_position: false,
            fps: None,
            names: HashMap::new(),
            get_bone_name: None,
            trim: None,
            preserve_bone_matrix: true,
            preserve_bone_positions: true,
            use_target_matrix: false,
            hip: "hip".to_string(),
            hip_influence: Vector3::new(1.0, 1.0, 1.0),
            scale: 1.0,
            local_offsets: None,
            hip_position: None,
        }
    }
}

impl std::fmt::Debug for RetargetOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RetargetOptions")
            .field("use_first_frame_position", &self.use_first_frame_position)
            .field("fps", &self.fps)
            .field("names", &self.names)
            .field("get_bone_name", &self.get_bone_name.is_some())
            .field("trim", &self.trim)
            .field("preserve_bone_matrix", &self.preserve_bone_matrix)
            .field("preserve_bone_positions", &self.preserve_bone_positions)
            .field("use_target_matrix", &self.use_target_matrix)
            .field("hip", &self.hip)
            .field("hip_influence", &self.hip_influence)
            .field("scale", &self.scale)
            .field("local_offsets", &self.local_offsets)
            .field("hip_position", &self.hip_position)
            .finish()
    }
}

/// What three's `target` and `source` may be: "a 3D object with a skeleton
/// property (e.g. a skinned mesh) or a `Skeleton` directly".
#[derive(Clone, Debug)]
pub enum SkeletonSource {
    /// An object with a skeleton: a node whose payload is a skinned mesh.
    Object(ObjectRef),
    /// A skeleton itself.
    Skeleton(Rc<RefCell<Skeleton>>),
}

/// Where three would throw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RetargetError {
    /// An object given for its skeleton has none (three reads
    /// `undefined.bones` and throws a `TypeError`).
    NoSkeleton {
        /// The object's name.
        name: String,
    },
    /// A source skeleton with no bones, which `retargetClip` builds its helper
    /// on (`skeleton.bones[ 0 ]`).
    EmptySkeleton,
}

impl std::fmt::Display for RetargetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoSkeleton { name } => {
                write!(f, "three-rs: '{name}' has no skeleton to retarget")
            }
            Self::EmptySkeleton => write!(f, "three-rs: the source skeleton has no bones"),
        }
    }
}

impl std::error::Error for RetargetError {}

/// `object.skeleton`, for a skinned mesh.
fn skeleton_of(object: &ObjectRef) -> Result<Rc<RefCell<Skeleton>>, RetargetError> {
    let node = object.borrow();
    node.payload
        .skinned_mesh()
        .and_then(|skin| skin.skeleton.clone())
        .ok_or_else(|| RetargetError::NoSkeleton {
            name: node.name.clone(),
        })
}

impl SkeletonSource {
    fn skeleton(&self) -> Result<Rc<RefCell<Skeleton>>, RetargetError> {
        match self {
            Self::Object(object) => skeleton_of(object),
            Self::Skeleton(skeleton) => Ok(skeleton.clone()),
        }
    }
}

/// The module's `getBoneName( bone, options )`.
fn get_bone_name(bone: &ObjectRef, options: &RetargetOptions) -> Option<String> {
    if let Some(get_bone_name) = &options.get_bone_name {
        return get_bone_name(bone);
    }

    options.names.get(&bone.borrow().name).cloned()
}

/// `getBoneName( bone, options ) || bone.name`: an empty name is falsy too.
fn get_bone_name_or_own(bone: &ObjectRef, options: &RetargetOptions) -> String {
    get_bone_name(bone, options)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| bone.borrow().name.clone())
}

/// The module's `getBoneByName( name, skeleton )`.
fn get_bone_by_name(name: &str, bones: &[ObjectRef]) -> Option<ObjectRef> {
    bones
        .iter()
        .find(|bone| bone.borrow().name == name)
        .cloned()
}

/// JavaScript's `Math.round`: halves round up.
fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

/// `SkeletonUtils.retarget( target, source, options )`: pose `target`'s
/// skeleton as `source`'s is posed, bone by bone, by name (see
/// [`RetargetOptions::names`] and [`RetargetOptions::get_bone_name`]).
pub fn retarget(
    target: &SkeletonSource,
    source: &SkeletonSource,
    options: &mut RetargetOptions,
) -> Result<(), RetargetError> {
    let source_bones = source.skeleton()?.borrow().bones.clone();
    retarget_bones(target, &source_bones, options)
}

/// `retarget()` with `source`'s bones already read (three's
/// `source.isObject3D ? source.skeleton.bones : getBones( source )`).
fn retarget_bones(
    target: &SkeletonSource,
    source_bones: &[ObjectRef],
    options: &mut RetargetOptions,
) -> Result<(), RetargetError> {
    let mut quat = Quaternion::default();
    let mut scale = Vector3::ZERO;

    let target_skeleton = target.skeleton()?;
    let target_object = match target {
        SkeletonSource::Object(object) => Some(object.clone()),
        SkeletonSource::Skeleton(_) => None,
    };
    let bones = target_skeleton.borrow().bones.clone();

    // reset bones

    if target_object.is_some() {
        target_skeleton.borrow_mut().pose();
    } else {
        options.use_target_matrix = true;
        options.preserve_bone_matrix = false;
    }

    let bones_position: Option<Vec<Vector3>> = options
        .preserve_bone_positions
        .then(|| bones.iter().map(|bone| bone.borrow().position).collect());

    if let Some(target) = target_object
        .as_ref()
        .filter(|_| options.preserve_bone_matrix)
    {
        // reset matrix

        target.update_matrix_world(false);

        target.borrow_mut().matrix_world.set_identity();

        // reset children matrix

        for child in target.children() {
            child.update_matrix_world(true);
        }
    }

    for bone in &bones {
        let name = get_bone_name(bone, options);

        let bone_to = name
            .as_deref()
            .and_then(|name| get_bone_by_name(name, source_bones));

        let mut global_matrix = bone.borrow().matrix_world;

        if let Some(bone_to) = bone_to {
            bone_to.update_matrix_world(false);

            let mut relative_matrix = match &target_object {
                Some(target) if !options.use_target_matrix => {
                    let mut relative = target.borrow().matrix_world;
                    relative.invert();
                    relative.multiply(&bone_to.borrow().matrix_world);
                    relative
                }
                _ => bone_to.borrow().matrix_world,
            };

            // ignore scale to extract rotation

            scale.set_from_matrix_scale(&relative_matrix);
            scale.set(1.0 / scale.x, 1.0 / scale.y, 1.0 / scale.z);
            relative_matrix.scale(&scale);

            // apply to global matrix

            quat.set_from_rotation_matrix(&relative_matrix);
            global_matrix.make_rotation_from_quaternion(&quat);

            // `if ( target.isObject3D ) { … localOffsets … }`
            if let Some(offset) = options
                .local_offsets
                .as_ref()
                .filter(|_| target_object.is_some())
                .and_then(|offsets| offsets.get(&bone.borrow().name))
            {
                global_matrix.multiply(offset);
            }

            global_matrix.copy_position(&relative_matrix);
        }

        if name.as_deref() == Some(options.hip.as_str()) {
            let e = &mut global_matrix.elements;
            e[12] *= options.scale * options.hip_influence.x;
            e[13] *= options.scale * options.hip_influence.y;
            e[14] *= options.scale * options.hip_influence.z;

            if let Some(hip_position) = &options.hip_position {
                e[12] += hip_position.x * options.scale;
                e[13] += hip_position.y * options.scale;
                e[14] += hip_position.z * options.scale;
            }
        }

        let matrix = match bone.parent() {
            Some(parent) => {
                let mut matrix = parent.borrow().matrix_world;
                matrix.invert();
                matrix.multiply(&global_matrix);
                matrix
            }
            None => global_matrix,
        };

        {
            let mut object = bone.borrow_mut();
            object.matrix = matrix;
            let (mut position, mut quaternion, mut bone_scale) =
                (object.position, object.quaternion, object.scale);
            matrix.decompose(&mut position, &mut quaternion, &mut bone_scale);
            object.position = position;
            object.quaternion = quaternion;
            object.scale = bone_scale;
            object.sync_rotation_from_quaternion();
        }

        bone.update_matrix_world(false);
    }

    if let Some(bones_position) = bones_position {
        for (bone, position) in bones.iter().zip(bones_position) {
            let name = get_bone_name_or_own(bone, options);

            if name != options.hip {
                bone.borrow_mut().position = position;
            }
        }
    }

    if let Some(target) = target_object
        .as_ref()
        .filter(|_| options.preserve_bone_matrix)
    {
        // restore matrix

        target.update_matrix_world(true);
    }

    Ok(())
}

/// One target bone's sampled keys (three's `boneDatas[ j ]`), stored as
/// `Float32Array`s are: each value rounded to `f32`.
struct BoneData {
    bone: ObjectRef,
    pos: Option<(Vec<f64>, Vec<f64>)>,
    quat: Option<(Vec<f64>, Vec<f64>)>,
}

fn f32_round(value: f64) -> f64 {
    value as f32 as f64
}

/// `SkeletonUtils.retargetClip( target, source, clip, options )`: play `clip`
/// on `source`, retarget `target` onto it at every frame of the resampled
/// clip, and return the target's bones' rotations (and the hip's position) as
/// a new clip of `.bones[ name ]` tracks named after the target's bones, to
/// play with a mixer on `target`.
///
/// `target` is a skinned mesh's node. A `source` skeleton is wrapped in a
/// [`SkeletonHelper`] over its first bone, as three's is, and the clip is
/// played through that helper.
pub fn retarget_clip(
    target: &ObjectRef,
    source: &SkeletonSource,
    clip: &AnimationClip,
    options: &mut RetargetOptions,
) -> Result<AnimationClip, RetargetError> {
    // Calculate the fps from the source clip based on the track with the
    // most frames, unless fps is already provided.
    let fps = *options.fps.get_or_insert_with(|| {
        clip.tracks
            .iter()
            .map(|track| track.times.len() as f64)
            .fold(f64::NEG_INFINITY, f64::max)
            / clip.duration
    });

    let source_skeleton = source.skeleton()?;
    // `if ( ! source.isObject3D ) source = getHelperFromSkeleton( source );`
    // The helper is kept alive for the mixer: its node is the mixer's root.
    let (root, _helper) = match source {
        SkeletonSource::Object(object) => (object.clone(), None),
        SkeletonSource::Skeleton(skeleton) => {
            let first = skeleton
                .borrow()
                .bones
                .first()
                .cloned()
                .ok_or(RetargetError::EmptySkeleton)?;
            let helper = SkeletonHelper::new(&first);
            (helper.node.clone(), Some(helper))
        }
    };
    let source_bones = source_skeleton.borrow().bones.clone();

    let num_frames = js_round(clip.duration * (fps / 1000.0) * 1000.0);
    let delta = clip.duration / (num_frames - 1.0);
    let mut converted_tracks = Vec::new();
    let mut mixer = AnimationMixer::new(Box::new(
        SceneResolver::new(root.clone()).with_skeleton(source_skeleton.clone()),
    ));
    let bones = skeleton_of(target)?.borrow().bones.clone();
    let mut bone_datas: Vec<Option<BoneData>> = (0..bones.len()).map(|_| None).collect();

    let mut position_offset: Option<Vector3> = None;

    let action = mixer.clip_action(clip, None, None);
    mixer.play(action);

    // trim

    let mut end = num_frames;

    if let Some([trim_start, trim_end]) = options.trim {
        let start = js_round(trim_start * fps);
        end = js_round(trim_end * fps).min(num_frames) - start;

        mixer.update(trim_start);
    } else {
        mixer.update(0.0);
    }

    root.update_matrix_world(false);

    let target_source = SkeletonSource::Object(target.clone());
    let end_frames = end.max(0.0) as usize;

    for frame in 0..end_frames {
        let time = frame as f64 * delta;

        retarget_bones(&target_source, &source_bones, options)?;

        for (j, bone) in bones.iter().enumerate() {
            let name = get_bone_name_or_own(bone, options);
            if get_bone_by_name(&name, &source_bones).is_none() {
                continue;
            }

            let bone_data = bone_datas[j].get_or_insert_with(|| BoneData {
                bone: bone.clone(),
                pos: None,
                quat: None,
            });

            if options.hip == name {
                let (times, values) = bone_data
                    .pos
                    .get_or_insert_with(|| (vec![0.0; end_frames], vec![0.0; end_frames * 3]));

                if options.use_first_frame_position {
                    if frame == 0 {
                        position_offset = Some(bone.borrow().position);
                    }

                    if let Some(offset) = &position_offset {
                        bone.borrow_mut().position.sub(offset);
                    }
                }

                times[frame] = f32_round(time);

                let position = bone.borrow().position.to_array();
                for (k, value) in position.iter().enumerate() {
                    values[frame * 3 + k] = f32_round(*value);
                }
            }

            let (times, values) = bone_data
                .quat
                .get_or_insert_with(|| (vec![0.0; end_frames], vec![0.0; end_frames * 4]));

            times[frame] = f32_round(time);

            let quaternion = bone.borrow().quaternion.to_array();
            for (k, value) in quaternion.iter().enumerate() {
                values[frame * 4 + k] = f32_round(*value);
            }
        }

        if frame as f64 == end - 2.0 {
            // last mixer update before final loop iteration
            // make sure we do not go over or equal to clip duration
            mixer.update(delta - 0.0000001);
        } else {
            mixer.update(delta);
        }

        root.update_matrix_world(false);
    }

    for bone_data in bone_datas.into_iter().flatten() {
        let name = bone_data.bone.borrow().name.clone();

        if let Some((times, values)) = bone_data.pos {
            converted_tracks.push(
                KeyframeTrack::vector(&format!(".bones[{name}].position"), times, values, None)
                    .expect("three-rs: a retargeted track has keys"),
            );
        }

        if let Some((times, values)) = bone_data.quat {
            converted_tracks.push(
                KeyframeTrack::quaternion(
                    &format!(".bones[{name}].quaternion"),
                    times,
                    values,
                    None,
                )
                .expect("three-rs: a retargeted track has keys"),
            );
        }
    }

    mixer.uncache_action(clip, None);

    Ok(AnimationClip::new(
        &clip.name,
        -1.0,
        converted_tracks,
        AnimationBlendMode::Normal,
    ))
}

/// `SkeletonUtils.clone( source )`: `source.clone()` (the whole tree), then
/// every `SkinnedMesh` in the copy gets a skeleton of its own over the copy's
/// bones and is bound with the source mesh's `bindMatrix`, so the copy can be
/// posed and animated apart from the source.
///
/// The tree copy is `Object3D.clone( true )` with each payload's own `Clone`
/// (see [`clone_tree`]). Where three would stop:
///
/// - a source `SkinnedMesh` with no skeleton throws in three
///   (`sourceMesh.skeleton.bones`); here its copy is left unbound, as the
///   source is;
/// - a bone that is not under `source` maps to `undefined` in three's
///   `cloneLookup`; here the copy's skeleton keeps the source's bone there.
///
/// Three's `Skeleton.clone()` hands the copy the source's `boneInverses`
/// array itself; here the copy gets its own copy of the matrices, which differ
/// only if one of the two skeletons later recalculates its inverses in place.
pub fn clone(source: &ObjectRef) -> ObjectRef {
    let cloned = clone_tree(source);

    // `parallelTraverse( source, clone, … )`: both lookups, by node.
    let mut source_lookup: HashMap<*const RefCell<crate::core::Object3D>, ObjectRef> =
        HashMap::new();
    let mut clone_lookup: HashMap<*const RefCell<crate::core::Object3D>, ObjectRef> =
        HashMap::new();
    parallel_traverse(source, &cloned, &mut |source_node, cloned_node| {
        source_lookup.insert(cloned_node.as_ptr(), source_node.clone());
        clone_lookup.insert(source_node.as_ptr(), cloned_node.clone());
    });

    let mut skinned = Vec::new();
    cloned.traverse(&mut |node| {
        if node.borrow().payload.is_skinned_mesh() {
            skinned.push(node.clone());
        }
    });

    for cloned_mesh in skinned {
        let Some(source_mesh) = source_lookup.get(&cloned_mesh.as_ptr()) else {
            continue;
        };
        let (source_skeleton, bind_matrix) = {
            let object = source_mesh.borrow();
            let Some(skin) = object.payload.skinned_mesh() else {
                continue;
            };
            (skin.skeleton.clone(), skin.bind_matrix)
        };
        let Some(source_skeleton) = source_skeleton else {
            continue;
        };

        // `sourceMesh.skeleton.clone()`: `new Skeleton( this.bones,
        // this.boneInverses )`, whose `init()` calculates the inverses only when
        // there are none.
        let mut skeleton = {
            let source_skeleton = source_skeleton.borrow();
            let inverses = if source_skeleton.bone_inverses.is_empty() {
                None
            } else {
                Some(source_skeleton.bone_inverses.clone())
            };
            Skeleton::new(source_skeleton.bones.clone(), inverses)
        };

        // `clonedMesh.skeleton.bones = sourceBones.map( bone =>
        // cloneLookup.get( bone ) )`
        skeleton.bones = skeleton
            .bones
            .iter()
            .map(|bone| {
                clone_lookup
                    .get(&bone.as_ptr())
                    .cloned()
                    .unwrap_or_else(|| bone.clone())
            })
            .collect();

        // `clonedMesh.bindMatrix.copy( sourceMesh.bindMatrix );
        // clonedMesh.bind( clonedMesh.skeleton, clonedMesh.bindMatrix );`
        SkinnedMesh::bind(
            &cloned_mesh,
            Rc::new(RefCell::new(skeleton)),
            Some(bind_matrix),
        );
    }

    cloned
}

/// `Object3D.clone( true )`, as [`clone`] needs it: each node's
/// `Object3D::clone` (a fresh id, the same name, transform and payload), its
/// children cloned and added in order. `Mesh.copy` gives the copy its own
/// `morphTargetInfluences` (`slice()`); the port's `SkinnedMesh` keeps them in
/// a shared cell, so the copy's cell is a new one with the same weights.
/// `SkinnedMesh.copy` shares the source's skeleton, which [`clone`] then
/// replaces.
fn clone_tree(source: &ObjectRef) -> ObjectRef {
    let mut object = source.borrow().clone();
    if let Payload::SkinnedMesh(skin) = &mut object.payload {
        let weights = skin.morph_target_influences.borrow().clone();
        skin.morph_target_influences = Rc::new(RefCell::new(weights));
    }
    let cloned = ObjectRef::new(object);

    for child in source.children() {
        cloned.add(&clone_tree(&child));
    }

    cloned
}

/// `parallelTraverse( a, b, callback )`.
fn parallel_traverse(
    a: &ObjectRef,
    b: &ObjectRef,
    callback: &mut dyn FnMut(&ObjectRef, &ObjectRef),
) {
    callback(a, b);

    let (a_children, b_children) = (a.children(), b.children());
    for (i, a_child) in a_children.iter().enumerate() {
        // three reads `b.children[ i ]`, which a tree cloned from `a` has.
        if let Some(b_child) = b_children.get(i) {
            parallel_traverse(a_child, b_child, callback);
        }
    }
}
