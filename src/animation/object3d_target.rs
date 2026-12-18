//! The getter/setter half of `three.js/src/animation/PropertyBinding.js`, for
//! the `Object3D` tree: `findNode` plus the `GetterByBindingType` /
//! `SetterByBindingTypeAndVersioning` pair for the property paths glTF
//! produces.
//!
//! [`SceneResolver`] is the [`TargetResolver`] the mixer wants:
//! `mixer.clipAction( clip, root ).play(); mixer.update( 0 )` writes into
//! `position` / `quaternion` / `scale` / `morphTargetInfluences`.
//!
//! Those four paths are what glTF emits (`GLTFLoader`'s `PATH_PROPERTIES`),
//! on the node itself or on one of its skeleton's bones
//! (`.bones[ name ].quaternion`, which `SkeletonUtils.retargetClip` writes);
//! `visible` is the fifth (TRS46), a boolean track's, which
//! `KHR_node_visibility` animates through `KHR_animation_pointer`. Everything
//! else is an explicit TODO in [`SceneResolver::resolve`]: three.js also binds
//! `material.*` (via `objectName = 'material'`),
//! `.morphTargetInfluences[ name ]` by morph-target name, and any
//! `fromArray`-able property by index.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::animation::binding_target::{BindingTarget, TargetResolver};
use crate::animation::property_binding::ParsedTrackName;
use crate::core::ObjectRef;
use crate::objects::Skeleton;

/// Which `Object3D` property a [`NodeTarget`] is bound to. Three picks one of
/// sixteen closures by binding type and versioning; these are the three
/// `HasFromToArray` cases plus the `EntireArray` case, all with
/// `Versioning.MatrixWorldNeedsUpdate` (every `Object3D` has
/// `matrixWorldNeedsUpdate`, which is the flag Three's setter raises).
#[derive(Clone, Debug)]
pub(crate) enum NodeProperty {
    /// `.position`.
    Position,
    /// `.quaternion`.
    Quaternion,
    /// `.scale`.
    Scale,
    /// `.morphTargetInfluences` — shared, because the influences live on the
    /// `SkinnedMesh`/`Mesh` beside the node, not on `Object3D` itself.
    MorphTargetInfluences(Rc<RefCell<Vec<f64>>>),
    /// `.visible`, a `BooleanKeyframeTrack`'s: three's `BindingType.Direct`
    /// with `Versioning.None` (a `bool` has no `fromArray`; nothing is
    /// flagged). The buffer holds 1 and 0, and any value but 0 is `true`.
    Visible,
}

/// One resolved `Object3D` property.
pub(crate) struct NodeTarget {
    node: ObjectRef,
    property: NodeProperty,
}

impl NodeTarget {
    /// The binding for `node.<property>`.
    pub fn new(node: ObjectRef, property: NodeProperty) -> Self {
        Self { node, property }
    }
}

impl BindingTarget for NodeTarget {
    fn get_value(&self, buffer: &mut [f64], offset: usize) {
        let object = self.node.borrow();

        match &self.property {
            NodeProperty::Position => write(buffer, offset, &object.position.to_array()),
            NodeProperty::Quaternion => write(buffer, offset, &object.quaternion.to_array()),
            NodeProperty::Scale => write(buffer, offset, &object.scale.to_array()),
            NodeProperty::MorphTargetInfluences(influences) => {
                // A plain `Mesh` owns the array the renderer and user code
                // see, so the pose saved before the clip plays is read from
                // it (the shared cell may still hold the loader's weights).
                // From erkamyaman's oneilltomhq/three-rs#375; MIT, see
                // THIRD_PARTY_NOTICES.md.
                if let crate::objects::Payload::Mesh(mesh) = &object.payload {
                    if mesh.morph_target_influences.len() == influences.borrow().len() {
                        return write(buffer, offset, &mesh.morph_target_influences);
                    }
                }
                write(buffer, offset, &influences.borrow())
            }
            NodeProperty::Visible => buffer[offset] = if object.visible { 1.0 } else { 0.0 },
        }
    }

    fn set_value(&mut self, buffer: &[f64], offset: usize) {
        let mut object = self.node.borrow_mut();

        match &self.property {
            // `Versioning.None`: no `matrixWorldNeedsUpdate`.
            NodeProperty::Visible => {
                object.visible = buffer[offset] != 0.0;
                return;
            }
            NodeProperty::Position => {
                object.position.from_array(buffer, offset);
            }
            NodeProperty::Quaternion => {
                object.quaternion.from_array(buffer, offset);
                // `Quaternion.fromArray` fires `_onChangeCallback`, which is
                // what keeps `Object3D.rotation` in step.
                object.sync_rotation_from_quaternion();
            }
            NodeProperty::Scale => {
                object.scale.from_array(buffer, offset);
            }
            NodeProperty::MorphTargetInfluences(influences) => {
                let mut influences = influences.borrow_mut();
                let n = influences.len();
                influences.copy_from_slice(&buffer[offset..offset + n]);
                // A `SkinnedMesh` draws from this shared cell; a plain `Mesh`
                // keeps its own array, which three's binding writes in place,
                // so it is written here too.
                if let crate::objects::Payload::Mesh(mesh) = &mut object.payload {
                    if mesh.morph_target_influences.len() == n {
                        mesh.morph_target_influences
                            .copy_from_slice(&buffer[offset..offset + n]);
                    }
                }
            }
        }

        // `Versioning.MatrixWorldNeedsUpdate`
        object.matrix_world_needs_update = true;
    }

    fn value_size(&self) -> usize {
        match &self.property {
            NodeProperty::Position | NodeProperty::Scale => 3,
            NodeProperty::Quaternion => 4,
            NodeProperty::MorphTargetInfluences(influences) => influences.borrow().len(),
            NodeProperty::Visible => 1,
        }
    }
}

/// `PropertyBinding.bind()`'s `case 'bones':` and the `objectIndex` lookup
/// after it: `targetObject.skeleton.bones`, the bone named `objectIndex` if one
/// is (three's "resolving morphTarget names into indices"), else
/// `bones[ objectIndex ]` read as a JavaScript array index. `None` where three
/// logs an error and leaves the binding unbound: a node with no skeleton, no
/// `objectIndex` (the property would be looked up on the array), or an index
/// that names no bone.
fn bone_of(node: &ObjectRef, object_index: Option<&str>) -> Option<ObjectRef> {
    let skeleton = match &node.borrow().payload {
        crate::objects::Payload::SkinnedMesh(skin) => skin.skeleton.clone(),
        _ => None,
    }?;
    let index = object_index?;
    let skeleton = skeleton.borrow();
    if let Some(bone) = skeleton
        .bones
        .iter()
        .find(|bone| bone.borrow().name == index)
    {
        return Some(bone.clone());
    }
    // `array[ "3" ]` is `array[ 3 ]` only for a canonical index string.
    let position: usize = index.parse().ok()?;
    if position.to_string() != index {
        return None;
    }
    skeleton.bones.get(position).cloned()
}

fn write(buffer: &mut [f64], offset: usize, values: &[f64]) {
    buffer[offset..offset + values.len()].copy_from_slice(values);
}

/// The tracks `KHR_animation_pointer` names (`.materials.<name>.color`,
/// `.lights.<name>.intensity`, `.cameras.<name>.fov`, `.nodes.<name>.position`)
/// resolve through this: the `PropertyBinding.findNode` patch three's pointer
/// plugin installs, with the binding beyond it. A [`SceneResolver`] a glTF
/// hands out carries one (`Gltf::scene_resolver`); see
/// `loaders::gltf_animation_pointer`.
pub(crate) trait PointerResolver {
    /// The binding for a parsed pointer track name, or `None` where three's
    /// binding fails (a target or property it cannot find).
    fn resolve(
        &self,
        scene: &SceneResolver,
        parsed: &ParsedTrackName,
    ) -> Option<Box<dyn BindingTarget>>;
}

/// The node names the patched `findNode` takes over.
fn is_pointer_path(node_name: &str) -> bool {
    [".materials.", ".nodes.", ".lights.", ".cameras."]
        .iter()
        .any(|prefix| node_name.starts_with(prefix))
}

/// `PropertyBinding`'s tree side: an `Object3D` root plus the side table of
/// `morphTargetInfluences`, which this crate keeps beside the node rather than
/// on it.
pub struct SceneResolver {
    root: ObjectRef,
    /// `root.skeleton`, searched by `findNode` before the subtree.
    skeleton: Option<Rc<RefCell<Skeleton>>>,
    /// `node.id` to that node's `morphTargetInfluences`.
    morph_target_influences: HashMap<u32, Rc<RefCell<Vec<f64>>>>,
    /// The `KHR_animation_pointer` targets of the glTF this resolver is for.
    pointer: Option<Rc<dyn PointerResolver>>,
}

impl SceneResolver {
    /// A resolver over `root`.
    pub fn new(root: ObjectRef) -> Self {
        Self {
            root,
            skeleton: None,
            morph_target_influences: HashMap::new(),
            pointer: None,
        }
    }

    /// Resolve `KHR_animation_pointer` track names through `pointer`.
    pub(crate) fn with_pointer(mut self, pointer: Rc<dyn PointerResolver>) -> Self {
        self.pointer = Some(pointer);
        self
    }

    /// The mixer's root.
    pub(crate) fn root(&self) -> &ObjectRef {
        &self.root
    }

    /// The `morphTargetInfluences` registered for `node`.
    pub(crate) fn morph_target_influences(
        &self,
        node: &ObjectRef,
    ) -> Option<Rc<RefCell<Vec<f64>>>> {
        self.morph_target_influences.get(&node.borrow().id).cloned()
    }

    /// `root.skeleton`, so `findNode` can reach a bone that is not under the
    /// root (Three searches the skeleton first).
    pub fn with_skeleton(mut self, skeleton: Rc<RefCell<Skeleton>>) -> Self {
        self.skeleton = Some(skeleton);
        self
    }

    /// Register a node's `morphTargetInfluences`, so a
    /// `<node>.morphTargetInfluences` track can resolve.
    pub fn add_morph_target_influences(
        &mut self,
        node: &ObjectRef,
        influences: Rc<RefCell<Vec<f64>>>,
    ) -> &mut Self {
        self.morph_target_influences
            .insert(node.borrow().id, influences);
        self
    }

    /// `PropertyBinding.findNode( root, nodeName )`.
    pub fn find_node(&self, node_name: Option<&str>) -> Option<ObjectRef> {
        let name = match node_name {
            // `nodeName === undefined || nodeName === '' || nodeName === '.' ||
            //  nodeName === - 1 || nodeName === root.name || nodeName === root.uuid`
            None | Some("") | Some(".") | Some("-1") => return Some(self.root.clone()),
            Some(name) if name == self.root.borrow().name || name == self.root.borrow().uuid() => {
                return Some(self.root.clone())
            }
            Some(name) => name,
        };

        // `// search into skeleton bones.`
        if let Some(skeleton) = &self.skeleton {
            if let Some(bone) = skeleton.borrow().get_bone_by_name(name) {
                return Some(bone);
            }
        }

        // `// search into node subtree.`
        search_node_subtree(&self.root.children(), name)
    }
}

/// `PropertyBinding.findNode`'s inner `searchNodeSubtree`. Note it does *not*
/// test the root itself, and does not look at nested skeletons.
fn search_node_subtree(children: &[ObjectRef], name: &str) -> Option<ObjectRef> {
    for child in children {
        // `childNode.name === nodeName || childNode.uuid === nodeName`
        if child.borrow().name == name || child.borrow().uuid() == name {
            return Some(child.clone());
        }

        if let Some(result) = search_node_subtree(&child.children(), name) {
            return Some(result);
        }
    }

    None
}

impl TargetResolver for SceneResolver {
    fn resolve(&mut self, parsed: &ParsedTrackName) -> Option<Box<dyn BindingTarget>> {
        if let (Some(pointer), Some(name)) = (&self.pointer, parsed.node_name.as_deref()) {
            if is_pointer_path(name) {
                return pointer.clone().resolve(self, parsed);
            }
        }

        let mut node = self.find_node(parsed.node_name.as_deref())?;

        // `objectName`: three's `material`, `materials`, `bones` and `map`
        // cases re-target `targetObject` before the property lookup. `bones`
        // is ported (`SkeletonUtils.retargetClip` writes `.bones[ name ]`
        // tracks); the other three are TODO, glTF emitting none of them.
        match parsed.object_name.as_deref() {
            None => {}
            Some("bones") => node = bone_of(&node, parsed.object_index.as_deref())?,
            Some(_) => return None,
        }

        // TODO: `propertyIndex` — `.position[x]`, and
        // `.morphTargetInfluences[ <morph target name> ]`, which Three resolves
        // through `targetObject.morphTargetDictionary`.
        if parsed.property_index.is_some() {
            return None;
        }

        let property = match parsed.property_name.as_str() {
            "position" => NodeProperty::Position,
            "quaternion" => NodeProperty::Quaternion,
            "scale" => NodeProperty::Scale,
            "morphTargetInfluences" => NodeProperty::MorphTargetInfluences(
                self.morph_target_influences.get(&node.borrow().id)?.clone(),
            ),
            "visible" => NodeProperty::Visible,
            // `THREE.PropertyBinding: Trying to update property for track: …
            // but it wasn't found.` — TODO: `material.*`, and the generic
            // number/array/fromArray cases.
            _ => return None,
        };

        Some(Box::new(NodeTarget::new(node, property)))
    }
}
