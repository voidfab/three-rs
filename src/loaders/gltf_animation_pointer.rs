//! `KHR_animation_pointer`: animation channels that drive a material, light
//! or camera value (or a node's transform) named by a JSON pointer into the
//! file, as `/materials/0/pbrMetallicRoughness/baseColorFactor`.
//!
//! three's `GLTFLoader` reads none of it; three's
//! `webgl_loader_gltf_animation_pointer` page registers
//! `GLTFAnimationPointerExtension` from `@needle-tools/three-animation-pointer`
//! (1.0.7), and this is a port of that plugin. Ported from
//! `src/GLTFLoaderAnimationPointer.js` of @needle-tools/three-animation-pointer
//! 1.0.7, MIT, (c) 2025 Needle Tools GmbH; see THIRD_PARTY_NOTICES.md.
//!
//! The plugin does three things, each mirrored here:
//!
//! 1. `loadAnimationTargetFromChannelWithAnimationPointer` maps a pointer to
//!    a target (a node, a material, a light or a camera, by index) and a
//!    three.js property path ([`map_pointer`]).
//! 2. `createAnimationTracksWithAnimationPointer` names the track
//!    `.<kind>.<target name>.<property path>` and picks its type from the
//!    output's item size ([`pointer_tracks`]); a 4-wide material colour
//!    also gets an `opacity` track.
//! 3. It patches `PropertyBinding.findNode` so such a name resolves: a
//!    material by name or uuid among the meshes under the mixer's root, a
//!    node, light or camera by name ([`GltfPointerTargets`]).
//!
//! What three's plugin does that the port keeps, though a DCC author may not
//! expect it: `spot/innerConeAngle` is written to `penumbra` as it is (three's
//! loader sets `1 - inner / outer` at load), `orthographic/xmag` and `ymag`
//! to `zoom`, and a pointer it does not map (a texture transform's
//! `rotation`, `perspective/aspectRatio`, any texture slot but `map` and
//! `emissiveMap`) makes a track that binds to nothing. Nothing calls
//! `updateProjectionMatrix` on an animated camera; read it through
//! [`Gltf::animated_camera`](super::Gltf::animated_camera), which does.
//!
//! What the port does differently: a `CUBICSPLINE` pointer sampler plays
//! through `GLTFCubicSplineInterpolant`, as a `CUBICSPLINE` node channel does.
//! The plugin passes `INTERPOLATION.CUBICSPLINE` (`undefined`) to the track
//! and then compares it with the string `'CUBICSPLINE'`, so in three such a
//! track plays its tangent triples linearly, the in-tangent first.
//!
//! `KHR_node_visibility` (TRS46): `/nodes/<i>/extensions/KHR_node_visibility/visible`
//! maps to `visible`, and a scalar `UNSIGNED_BYTE` output on a node's boolean
//! property becomes a `BooleanKeyframeTrack` of `v > 0` (the plugin's
//! `isBooleanTarget`), played discretely whatever the sampler says, as
//! three's `BooleanKeyframeTrack` drops the interpolation it is given. What
//! the port does differently: it hides the node. The plugin builds its
//! booleans with `Uint8Array.map`, which keeps a `Uint8Array`, so three's
//! track holds 1 and 0, the mixer sets `visible` to those numbers, and three's
//! renderers, which hide an object only when `visible === false`, never hide
//! it. A `CUBICSPLINE` boolean output plays its values (the middle of each
//! triple) discretely; the plugin hands three's cubic interpolant a boolean
//! track. A `FLOAT` output on `visible` is a number track, as in three, and
//! the port hides the node at 0. A node's own `KHR_node_visibility`
//! (`visible: false` in the node) is read by neither three r187's loader nor
//! the plugin, nor here.

use std::cell::RefCell;
use std::rc::Rc;

use crate::animation::object3d_target::{NodeProperty, NodeTarget, PointerResolver};
use crate::animation::property_binding::ParsedTrackName;
use crate::animation::{BindingTarget, InterpolationMode, KeyframeTrack, SceneResolver};
use crate::core::ObjectRef;
use crate::loaders::gltf_camera::GltfCamera;
use crate::materials::{MaterialKind, MeshBasicNodeMaterial};
use crate::textures::Texture;

const KHR_ANIMATION_POINTER: &str = "KHR_animation_pointer";

/// `ANIMATION_TARGET_TYPE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PointerKind {
    Node,
    Material,
    Light,
    Camera,
}

/// What a pointer resolved to: the target's kind and index, and the path the
/// plugin writes back into `target.extensions.KHR_animation_pointer.pointer`
/// (`/materials/0/color`), which becomes the track name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MappedPointer {
    pub kind: PointerKind,
    pub index: usize,
    pub path: String,
}

/// `loadAnimationTargetFromChannelWithAnimationPointer`'s path rewriting, or
/// `None` where it warns and returns (an empty pointer, an index that is not
/// a number).
pub(crate) fn map_pointer(pointer: &str) -> Option<MappedPointer> {
    if pointer.is_empty() {
        return None;
    }
    let (kind, prefix) = if pointer.starts_with("/materials/") {
        (PointerKind::Material, "/materials/")
    } else if pointer.starts_with("/extensions/KHR_lights_punctual/lights/") {
        (
            PointerKind::Light,
            "/extensions/KHR_lights_punctual/lights/",
        )
    } else if pointer.starts_with("/cameras/") {
        (PointerKind::Camera, "/cameras/")
    } else {
        // `_tryResolveTargetId( path, 'node' )` cuts `'/nodes/'.length`
        // characters whatever the path starts with.
        (PointerKind::Node, "/nodes/")
    };

    // `_tryResolveTargetId`: the text between the prefix and the next `/`,
    // through `Number.parseInt`.
    let rest = pointer.get(prefix.len()..).unwrap_or("");
    let id_text = match rest.find('/') {
        Some(end) => &rest[..end],
        // `name.substring( 0, -1 )` is the empty string.
        None => "",
    };
    let index = parse_int(id_text)?;

    let start = format!("{prefix}{index}/");
    // `path.substring( pathIndex )`: the property after `<prefix><id>/`,
    // measured with the id as `toString()` spells it.
    let property = pointer.get(start.len()..).unwrap_or("").to_string();

    let path = match kind {
        PointerKind::Material => {
            let mapped = match property.as_str() {
                "pbrMetallicRoughness/baseColorFactor" => "color",
                "pbrMetallicRoughness/roughnessFactor" => "roughness",
                "pbrMetallicRoughness/metallicFactor" => "metalness",
                "emissiveFactor" => "emissive",
                "alphaCutoff" => "alphaTest",
                "occlusionTexture/strength" => "aoMapIntensity",
                "normalTexture/scale" => "normalScale",
                "pbrMetallicRoughness/baseColorTexture/extensions/KHR_texture_transform/scale" => {
                    "map/repeat"
                }
                "pbrMetallicRoughness/baseColorTexture/extensions/KHR_texture_transform/offset" => {
                    "map/offset"
                }
                "emissiveTexture/extensions/KHR_texture_transform/scale" => "emissiveMap/repeat",
                "emissiveTexture/extensions/KHR_texture_transform/offset" => "emissiveMap/offset",
                "extensions/KHR_materials_emissive_strength/emissiveStrength" => {
                    "emissiveIntensity"
                }
                "extensions/KHR_materials_transmission/transmissionFactor" => "transmission",
                "extensions/KHR_materials_ior/ior" => "ior",
                "extensions/KHR_materials_volume/thicknessFactor" => "thickness",
                "extensions/KHR_materials_volume/attenuationColor" => "attenuationColor",
                "extensions/KHR_materials_volume/attenuationDistance" => "attenuationDistance",
                "extensions/KHR_materials_iridescence/iridescenceFactor" => "iridescence",
                "extensions/KHR_materials_iridescence/iridescenceIor" => "iridescenceIOR",
                "extensions/KHR_materials_iridescence/iridescenceThicknessMinimum" => {
                    "iridescenceThicknessRange[0]"
                }
                "extensions/KHR_materials_iridescence/iridescenceThicknessMaximum" => {
                    "iridescenceThicknessRange[1]"
                }
                "extensions/KHR_materials_clearcoat/clearcoatFactor" => "clearcoat",
                "extensions/KHR_materials_clearcoat/clearcoatRoughnessFactor" => {
                    "clearcoatRoughness"
                }
                "extensions/KHR_materials_sheen/sheenColorFactor" => "sheenColor",
                "extensions/KHR_materials_sheen/sheenRoughnessFactor" => "sheenRoughness",
                "extensions/KHR_materials_specular/specularFactor" => "specularIntensity",
                "extensions/KHR_materials_specular/specularColorFactor" => "specularColor",
                other => other,
            };
            format!("{start}{mapped}")
        }
        PointerKind::Node => {
            let mapped = match property.as_str() {
                "translation" => "position",
                "rotation" => "quaternion",
                "scale" => "scale",
                "weights" => "morphTargetInfluences",
                "extensions/KHR_node_visibility/visible" => "visible",
                other => other,
            };
            // `pathStartNode` is cut from the path as written, whatever its
            // prefix was.
            format!("{}{mapped}", pointer.get(..start.len()).unwrap_or(""))
        }
        PointerKind::Light => {
            let mapped = match property.as_str() {
                "spot/innerConeAngle" => "penumbra",
                "spot/outerConeAngle" => "angle",
                "range" => "distance",
                other => other,
            };
            format!("/lights/{index}/{mapped}")
        }
        PointerKind::Camera => {
            let mapped = match property.as_str() {
                "perspective/yfov" => "fov",
                "perspective/znear" | "orthographic/znear" => "near",
                "perspective/zfar" | "orthographic/zfar" => "far",
                "perspective/aspect" => "aspect",
                "orthographic/xmag" | "orthographic/ymag" => "zoom",
                other => other,
            };
            format!("{start}{mapped}")
        }
    };

    Some(MappedPointer { kind, index, path })
}

/// `Number.parseInt( text )` for the non-negative decimals a pointer holds:
/// leading digits, the rest ignored; `None` for `NaN`.
fn parse_int(text: &str) -> Option<usize> {
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The target object the plugin names a track after: its `name` (an empty
/// name counts, as `node.name !== undefined` does), and for a node whether it
/// is a `Group` and the children the weights case reaches.
pub(crate) struct PointerTarget<'a> {
    pub name: String,
    /// For a node: the node, so a `weights` pointer can reach a `Group`'s
    /// skinned children.
    pub node: Option<&'a ObjectRef>,
}

/// The `Object3D` properties that are booleans in three, which a node's
/// `isBooleanTarget( node, trackPath )` finds (`typeof node[ name ] ===
/// 'boolean'`): `visible`, the shadow and culling flags, the matrix flags and
/// the `is*` type flags an `Object3D` and its subclasses carry.
fn is_node_boolean(property: &str) -> bool {
    matches!(
        property,
        "visible"
            | "castShadow"
            | "receiveShadow"
            | "frustumCulled"
            | "matrixAutoUpdate"
            | "matrixWorldAutoUpdate"
            | "matrixWorldNeedsUpdate"
    ) || (property.starts_with("is") && property[2..].starts_with(char::is_uppercase))
}

/// `__createTrack`'s `looksLikeBool`: a one-wide `UNSIGNED_BYTE` output whose
/// track names a boolean property of its target. Only a node's are known
/// here; the plugin maps no pointer to a material's, light's or camera's
/// boolean, so those tracks bind to nothing either way.
pub(crate) fn looks_like_bool(
    mapped: &MappedPointer,
    item_size: usize,
    unsigned_byte: bool,
) -> bool {
    if item_size != 1 || !unsigned_byte || mapped.kind != PointerKind::Node {
        return false;
    }
    // The last section, without an indexer (`[0]`).
    let last = mapped.path.rsplit(['/', '.']).next().unwrap_or("");
    let property = last.split('[').next().unwrap_or("");
    is_node_boolean(property)
}

/// `createAnimationTracksWithAnimationPointer`: the tracks one pointer
/// channel makes, given the mapped pointer, the target's name, the keyframe
/// times and the output values (`_getArrayFromAccessor`'s, normalized
/// already) with their item size.
pub(crate) fn pointer_tracks(
    mapped: &MappedPointer,
    target: &PointerTarget<'_>,
    times: &[f64],
    values: &[f64],
    item_size: usize,
    sampler_interpolation: &str,
    boolean: bool,
) -> Vec<KeyframeTrack> {
    let dotted = mapped.path.replace('/', ".");
    let mut parts: Vec<String> = dotted.split('.').map(str::to_string).collect();
    while parts.len() < 3 {
        parts.push(String::new());
    }
    parts[2] = target.name.clone();

    // The weights of a multi-material skinned mesh: `node.type === 'Group'`,
    // one track per skinned child with morph targets, and no other.
    if parts.get(3).map(String::as_str) == Some("morphTargetInfluences") {
        if let Some(node) = target
            .node
            .filter(|node| node.borrow().object_type == "Group")
        {
            let mut out = Vec::new();
            for child in node.children() {
                let skinned = {
                    let object = child.borrow();
                    match &object.payload {
                        crate::objects::Payload::SkinnedMesh(skin) => {
                            !skin.morph_target_influences.borrow().is_empty()
                        }
                        _ => false,
                    }
                };
                if skinned {
                    let mut named = parts.clone();
                    named.truncate(3);
                    named.push(child.borrow().name.clone());
                    named.push("morphTargetInfluences".to_string());
                    out.extend(one_track(
                        &named.join("."),
                        times,
                        values,
                        item_size,
                        sampler_interpolation,
                        false,
                    ));
                }
            }
            return out;
        }
    }

    one_track(
        &parts.join("."),
        times,
        values,
        item_size,
        sampler_interpolation,
        boolean,
    )
}

/// `__createTrack`: one track (and, for a material's 4-wide `color`, its
/// `opacity` track).
fn one_track(
    name: &str,
    times: &[f64],
    values: &[f64],
    item_size: usize,
    sampler_interpolation: &str,
    boolean: bool,
) -> Vec<KeyframeTrack> {
    let cubic = sampler_interpolation == "CUBICSPLINE";

    // `TypedKeyframeTrack = BooleanKeyframeTrack; convertToBoolean = true`:
    // `v > 0`, discrete (module docs for a cubic one).
    if boolean {
        let keys: Vec<bool> = if cubic {
            values
                .chunks_exact(3)
                .map(|triple| triple[1] > 0.0)
                .collect()
        } else {
            values.iter().map(|&v| v > 0.0).collect()
        };
        return KeyframeTrack::boolean(name, times.to_vec(), &keys)
            .ok()
            .into_iter()
            .collect();
    }
    let interpolation = match sampler_interpolation {
        "STEP" => Some(InterpolationMode::Discrete),
        "CUBICSPLINE" => None,
        _ => Some(InterpolationMode::Linear),
    };

    // `// convert fov values from radians to degrees`, into the output's
    // `Float32Array` (`TypedArray.map` keeps the type).
    let values: Vec<f64> = if name.ends_with(".fov") {
        values
            .iter()
            .map(|&v| f64::from((v / std::f64::consts::PI * 180.0) as f32))
            .collect()
    } else {
        values.to_vec()
    };

    let make = |name: &str, values: Vec<f64>| -> Option<KeyframeTrack> {
        let track = match item_size {
            1 => KeyframeTrack::number(name, times.to_vec(), values, interpolation),
            2 | 3 => KeyframeTrack::vector(name, times.to_vec(), values, interpolation),
            4 if name.ends_with(".quaternion") => {
                KeyframeTrack::quaternion(name, times.to_vec(), values, interpolation)
            }
            4 => KeyframeTrack::color(name, times.to_vec(), values, interpolation),
            // `'Unsupported output accessor format'`
            _ => return None,
        };
        let mut track = track.ok()?;
        if cubic {
            track.set_gltf_cubic_spline();
        }
        Some(track)
    };

    let mut out = Vec::new();
    out.extend(make(name, values.clone()));

    // `// glTF has opacity animation as last component of baseColorFactor`:
    // a `ColorKeyframeTrack` of the fourth components. With CUBICSPLINE the
    // values are [ in, value, out ] per key, so the fourth component of each.
    if item_size == 4 && name.starts_with(".materials.") && name.ends_with(".color") {
        let opacity: Vec<f64> = values.chunks_exact(4).map(|rgba| rgba[3]).collect();
        let opacity_name = name.replacen(".color", ".opacity", 1);
        out.extend(
            KeyframeTrack::color(&opacity_name, times.to_vec(), opacity, interpolation)
                .ok()
                .map(|mut track| {
                    if cubic {
                        track.set_gltf_cubic_spline();
                    }
                    track
                }),
        );
    }

    out
}

/// One mesh a material can be found on: the node, the glTF material's name,
/// and the material object it holds in three (`assignFinalMaterial`'s clone,
/// shared by every mesh with the same glTF material and the same variant).
#[derive(Clone)]
pub(crate) struct MaterialUse {
    pub node: ObjectRef,
    pub name: String,
    /// `( material index, derivative tangents, vertex colours, flat shading )`.
    pub key: (usize, bool, bool, bool),
}

/// The `findNode` patch's tables for one glTF: which meshes carry which
/// material, and the cells the cameras' projection values are written to.
pub(crate) struct GltfPointerTargets {
    pub materials: Vec<MaterialUse>,
    pub cameras: Vec<(ObjectRef, Rc<RefCell<GltfCamera>>)>,
}

impl GltfPointerTargets {
    /// The patched `findNode` for `.materials.<name or uuid>[.map|.emissiveMap]`:
    /// the first mesh under `root` (the root included) whose material is
    /// called that, and the meshes sharing its material object.
    fn find_material(&self, root: &ObjectRef, path: &str) -> Option<MaterialTarget> {
        // `path.substring( '.materials.'.length ).substring( path.indexOf( '.' ) )`:
        // `indexOf` is 0, so the rest after the prefix.
        let remaining = &path[".materials.".len()..];
        let uuid = match remaining.find('.') {
            Some(next) => &remaining[..next],
            None => remaining,
        };

        let mut found: Option<MaterialUse> = None;
        root.traverse(&mut |object| {
            if found.is_some() {
                return;
            }
            let id = object.borrow().id;
            if let Some(entry) = self
                .materials
                .iter()
                .find(|entry| entry.node.borrow().id == id)
            {
                if entry.name == uuid {
                    found = Some(entry.clone());
                }
            }
        });
        let found = found?;
        let nodes: Vec<ObjectRef> = self
            .materials
            .iter()
            .filter(|entry| entry.key == found.key)
            .map(|entry| entry.node.clone())
            .collect();

        let slot = if remaining.ends_with(".map") {
            MaterialSlot::Map
        } else if remaining.ends_with(".emissiveMap") {
            MaterialSlot::EmissiveMap
        } else {
            MaterialSlot::Material
        };
        Some(MaterialTarget { nodes, slot })
    }

    /// The patched `findNode` for `.nodes.`, `.lights.` and `.cameras.`
    /// paths: walk the sections after the first, each a uuid (36
    /// characters) or a name looked up from `root` (the last one found
    /// wins); if none is found, three's own `findNode` for the third
    /// section.
    fn find_object(&self, scene: &SceneResolver, path: &str) -> Option<ObjectRef> {
        let root = scene.root();
        let sections: Vec<&str> = path.split('.').collect();
        let mut current: Option<ObjectRef> = None;
        for section in sections.iter().skip(1) {
            let found = if section.chars().count() == 36 {
                root.get_object_by_property(&|object| object.uuid() == *section)
            } else {
                root.get_object_by_name(section)
            };
            if found.is_some() {
                current = found;
            }
        }
        current.or_else(|| scene.find_node(sections.get(2).copied()))
    }

    fn camera_cell(&self, node: &ObjectRef) -> Option<Rc<RefCell<GltfCamera>>> {
        self.cameras
            .iter()
            .find(|(camera_node, _)| ObjectRef::ptr_eq(camera_node, node))
            .map(|(_, cell)| cell.clone())
    }
}

impl PointerResolver for GltfPointerTargets {
    fn resolve(
        &self,
        scene: &SceneResolver,
        parsed: &ParsedTrackName,
    ) -> Option<Box<dyn BindingTarget>> {
        let path = parsed.node_name.as_deref()?;
        let property = parsed.property_name.as_str();

        if path.starts_with(".materials.") {
            let mut target = self.find_material(scene.root(), path)?;
            // `PropertyBinding.bind`'s `objectName` cases: `map` re-targets to
            // the material's map (`material.map.offset`).
            match parsed.object_name.as_deref() {
                None => {}
                Some("map") if target.slot == MaterialSlot::Material => {
                    target.slot = MaterialSlot::Map
                }
                Some(_) => return None,
            }
            let index = match parsed.property_index.as_deref() {
                None => None,
                Some(text) => Some(text.parse::<usize>().ok()?),
            };
            let slot = target.slot;
            let field = target
                .with_first(|material| MaterialField::resolve(material, slot, property, index))??;
            return Some(Box::new(MaterialBinding { target, field }));
        }

        let object = self.find_object(scene, path)?;
        if parsed.object_name.is_some() {
            return None;
        }

        // A light's or a camera's own values.
        if let Some(light) = LightField::resolve(&object, property) {
            if parsed.property_index.is_some() {
                return None;
            }
            return Some(Box::new(LightBinding {
                node: object,
                field: light,
            }));
        }
        if let Some(cell) = self.camera_cell(&object) {
            let field = CameraField::resolve(&cell.borrow(), property);
            if let Some(field) = field {
                if parsed.property_index.is_some() {
                    return None;
                }
                return Some(Box::new(CameraBinding { cell, field }));
            }
        }

        if parsed.property_index.is_some() {
            return None;
        }
        let node_property = match property {
            "position" => NodeProperty::Position,
            "quaternion" => NodeProperty::Quaternion,
            "scale" => NodeProperty::Scale,
            "morphTargetInfluences" => {
                NodeProperty::MorphTargetInfluences(scene.morph_target_influences(&object)?)
            }
            "visible" => NodeProperty::Visible,
            _ => return None,
        };
        Some(Box::new(NodeTarget::new(object, node_property)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MaterialSlot {
    Material,
    Map,
    EmissiveMap,
}

/// The meshes that share one material object in three, and which part of it.
struct MaterialTarget {
    nodes: Vec<ObjectRef>,
    slot: MaterialSlot,
}

impl MaterialTarget {
    /// `f` over the first mesh's material, the one three's `findNode` found.
    fn with_first<R>(&self, f: impl FnOnce(&MeshBasicNodeMaterial) -> R) -> Option<R> {
        let node = self.nodes.first()?;
        let object = node.borrow();
        Some(f(object.payload.mesh()?.material.as_ref()?))
    }
}

/// A material property the bindings write, by its three.js name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MaterialField {
    Color,
    Opacity,
    Roughness,
    Metalness,
    Emissive,
    EmissiveIntensity,
    AlphaTest,
    AoMapIntensity,
    Transmission,
    Ior,
    Thickness,
    AttenuationColor,
    AttenuationDistance,
    Iridescence,
    IridescenceIor,
    IridescenceThicknessRange(usize),
    Clearcoat,
    ClearcoatRoughness,
    SheenColor,
    SheenRoughness,
    SpecularIntensity,
    SpecularColor,
    MapOffset,
    MapRepeat,
}

impl MaterialField {
    /// `targetObject[ propertyName ]` on the material three builds (standard,
    /// physical or basic) or on its map: `None` where it is `undefined` (a
    /// physical property on a standard material, a map the material lacks)
    /// and the binding fails.
    fn resolve(
        material: &MeshBasicNodeMaterial,
        slot: MaterialSlot,
        property: &str,
        index: Option<usize>,
    ) -> Option<Self> {
        if slot != MaterialSlot::Material {
            let map = match slot {
                MaterialSlot::Map => material.map.as_ref(),
                _ => material.emissive_map.as_ref(),
            };
            map?;
            return match (property, index) {
                ("offset", None) => Some(Self::MapOffset),
                ("repeat", None) => Some(Self::MapRepeat),
                _ => None,
            };
        }

        let physical = material.kind == MaterialKind::Physical;
        let standard = physical || material.kind == MaterialKind::Standard;
        let field = match (property, index) {
            ("color", None) => Self::Color,
            ("opacity", None) => Self::Opacity,
            ("alphaTest", None) => Self::AlphaTest,
            ("aoMapIntensity", None) => Self::AoMapIntensity,
            ("roughness", None) if standard => Self::Roughness,
            ("metalness", None) if standard => Self::Metalness,
            ("emissive", None) if standard => Self::Emissive,
            ("emissiveIntensity", None) if standard => Self::EmissiveIntensity,
            ("transmission", None) if physical => Self::Transmission,
            ("ior", None) if physical => Self::Ior,
            ("thickness", None) if physical => Self::Thickness,
            ("attenuationColor", None) if physical => Self::AttenuationColor,
            ("attenuationDistance", None) if physical => Self::AttenuationDistance,
            ("iridescence", None) if physical => Self::Iridescence,
            ("iridescenceIOR", None) if physical => Self::IridescenceIor,
            ("iridescenceThicknessRange", Some(i)) if physical && i < 2 => {
                Self::IridescenceThicknessRange(i)
            }
            ("clearcoat", None) if physical => Self::Clearcoat,
            ("clearcoatRoughness", None) if physical => Self::ClearcoatRoughness,
            ("sheenColor", None) if physical => Self::SheenColor,
            ("sheenRoughness", None) if physical => Self::SheenRoughness,
            ("specularIntensity", None) if physical => Self::SpecularIntensity,
            ("specularColor", None) if physical => Self::SpecularColor,
            // `normalScale` (a `Vector2` a scalar track would fill from the
            // next slot of the mixer's buffer) and everything unmapped.
            _ => return None,
        };
        Some(field)
    }
}

/// The material half of `PropertyBinding`: `getValue` reads the first mesh's
/// material, `setValue` writes every mesh that shares it in three, and raises
/// `needsUpdate` (`Versioning.NeedsUpdate`: `material.version`) on each.
struct MaterialBinding {
    target: MaterialTarget,
    field: MaterialField,
}

fn map_of(material: &MeshBasicNodeMaterial, slot: MaterialSlot) -> Option<&Texture> {
    match slot {
        MaterialSlot::Map => material.map.as_ref(),
        MaterialSlot::EmissiveMap => material.emissive_map.as_ref(),
        MaterialSlot::Material => None,
    }
}

/// `getValue` of one material field: the value three's getter copies out.
fn material_value(
    material: &MeshBasicNodeMaterial,
    field: MaterialField,
    slot: MaterialSlot,
) -> Option<Vec<f64>> {
    let rgb = |c: crate::math::Color| vec![c.r, c.g, c.b];
    Some(match field {
        MaterialField::Color => rgb(material.color),
        MaterialField::Opacity => vec![material.opacity],
        MaterialField::Roughness => vec![material.roughness],
        MaterialField::Metalness => vec![material.metalness],
        MaterialField::Emissive => rgb(material.emissive),
        MaterialField::EmissiveIntensity => vec![material.emissive_intensity],
        MaterialField::AlphaTest => vec![material.alpha_test],
        MaterialField::AoMapIntensity => vec![material.ao_map_intensity],
        MaterialField::Transmission => vec![material.transmission],
        MaterialField::Ior => vec![material.ior],
        MaterialField::Thickness => vec![material.thickness],
        MaterialField::AttenuationColor => rgb(material.attenuation_color),
        MaterialField::AttenuationDistance => vec![material.attenuation_distance],
        MaterialField::Iridescence => vec![material.iridescence],
        MaterialField::IridescenceIor => vec![material.iridescence_ior],
        MaterialField::IridescenceThicknessRange(i) => {
            vec![material.iridescence_thickness_range[i]]
        }
        MaterialField::Clearcoat => vec![material.clearcoat],
        MaterialField::ClearcoatRoughness => vec![material.clearcoat_roughness],
        MaterialField::SheenColor => rgb(material.sheen_color),
        MaterialField::SheenRoughness => vec![material.sheen_roughness],
        MaterialField::SpecularIntensity => vec![material.specular_intensity],
        MaterialField::SpecularColor => rgb(material.specular_color),
        MaterialField::MapOffset | MaterialField::MapRepeat => {
            let texture = map_of(material, slot)?.borrow();
            let v = if field == MaterialField::MapOffset {
                texture.offset
            } else {
                texture.repeat
            };
            vec![v.x, v.y]
        }
    })
}

impl BindingTarget for MaterialBinding {
    fn get_value(&self, buffer: &mut [f64], offset: usize) {
        let field = self.field;
        let slot = self.target.slot;
        if let Some(values) = self
            .target
            .with_first(|material| material_value(material, field, slot))
            .flatten()
        {
            buffer[offset..offset + values.len()].copy_from_slice(&values);
        }
    }

    fn set_value(&mut self, buffer: &[f64], offset: usize) {
        let at = |i: usize| buffer[offset + i];
        let rgb = || crate::math::Color::new(at(0), at(1), at(2));
        for node in &self.target.nodes {
            let mut object = node.borrow_mut();
            let Some(material) = object
                .payload
                .mesh_mut()
                .and_then(|mesh| mesh.material.as_mut())
            else {
                continue;
            };
            match self.field {
                MaterialField::Color => material.color = rgb(),
                MaterialField::Opacity => material.opacity = at(0),
                MaterialField::Roughness => material.roughness = at(0),
                MaterialField::Metalness => material.metalness = at(0),
                MaterialField::Emissive => material.emissive = rgb(),
                MaterialField::EmissiveIntensity => material.emissive_intensity = at(0),
                MaterialField::AlphaTest => material.alpha_test = at(0),
                MaterialField::AoMapIntensity => material.ao_map_intensity = at(0),
                MaterialField::Transmission => material.transmission = at(0),
                MaterialField::Ior => material.ior = at(0),
                MaterialField::Thickness => material.thickness = at(0),
                MaterialField::AttenuationColor => material.attenuation_color = rgb(),
                MaterialField::AttenuationDistance => material.attenuation_distance = at(0),
                MaterialField::Iridescence => material.iridescence = at(0),
                MaterialField::IridescenceIor => material.iridescence_ior = at(0),
                MaterialField::IridescenceThicknessRange(i) => {
                    material.iridescence_thickness_range[i] = at(0)
                }
                MaterialField::Clearcoat => material.clearcoat = at(0),
                MaterialField::ClearcoatRoughness => material.clearcoat_roughness = at(0),
                MaterialField::SheenColor => material.sheen_color = rgb(),
                MaterialField::SheenRoughness => material.sheen_roughness = at(0),
                MaterialField::SpecularIntensity => material.specular_intensity = at(0),
                MaterialField::SpecularColor => material.specular_color = rgb(),
                MaterialField::MapOffset | MaterialField::MapRepeat => {
                    // A map is a shared handle: every mesh's clone of the
                    // material holds the same texture, as three's one material
                    // object does. `setValue_fromArray` on the `Vector2`, then
                    // the texture's `needsUpdate` (here its UV matrix, which is
                    // what an offset or repeat changes).
                    if let Some(map) = map_of(material, self.target.slot) {
                        if self.field == MaterialField::MapOffset {
                            map.set_offset(at(0), at(1));
                        } else {
                            map.set_repeat(at(0), at(1));
                        }
                    }
                    continue;
                }
            }
            // `Versioning.NeedsUpdate`: `material.needsUpdate = true`.
            material.version = material.version.wrapping_add(1);
        }
    }

    fn value_size(&self) -> usize {
        match self.field {
            MaterialField::Color
            | MaterialField::Emissive
            | MaterialField::AttenuationColor
            | MaterialField::SheenColor
            | MaterialField::SpecularColor => 3,
            MaterialField::MapOffset | MaterialField::MapRepeat => 2,
            _ => 1,
        }
    }
}

/// A `KHR_lights_punctual` light's value: `color`, `intensity`, `distance`,
/// `decay`, `angle`, `penumbra`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LightField {
    Color,
    Intensity,
    Distance,
    Decay,
    Angle,
    Penumbra,
}

impl LightField {
    fn resolve(node: &ObjectRef, property: &str) -> Option<Self> {
        use crate::lights::LightKind;
        let object = node.borrow();
        let light = object.light()?;
        let ranged = matches!(light.kind, LightKind::Point | LightKind::Spot);
        let spot = light.kind == LightKind::Spot;
        Some(match property {
            "color" => Self::Color,
            "intensity" => Self::Intensity,
            "distance" if ranged => Self::Distance,
            "decay" if ranged => Self::Decay,
            "angle" if spot => Self::Angle,
            "penumbra" if spot => Self::Penumbra,
            _ => return None,
        })
    }
}

struct LightBinding {
    node: ObjectRef,
    field: LightField,
}

impl BindingTarget for LightBinding {
    fn get_value(&self, buffer: &mut [f64], offset: usize) {
        let object = self.node.borrow();
        let Some(light) = object.light() else {
            return;
        };
        let values: Vec<f64> = match self.field {
            LightField::Color => vec![
                light.light.color.r,
                light.light.color.g,
                light.light.color.b,
            ],
            LightField::Intensity => vec![light.light.intensity],
            LightField::Distance => vec![light.distance],
            LightField::Decay => vec![light.decay],
            LightField::Angle => vec![light.angle],
            LightField::Penumbra => vec![light.penumbra],
        };
        buffer[offset..offset + values.len()].copy_from_slice(&values);
    }

    fn set_value(&mut self, buffer: &[f64], offset: usize) {
        let mut object = self.node.borrow_mut();
        if let Some(light) = object.light_mut() {
            let at = |i: usize| buffer[offset + i];
            match self.field {
                LightField::Color => {
                    light.light.color = crate::math::Color::new(at(0), at(1), at(2))
                }
                LightField::Intensity => light.light.intensity = at(0),
                LightField::Distance => light.distance = at(0),
                LightField::Decay => light.decay = at(0),
                LightField::Angle => light.angle = at(0),
                LightField::Penumbra => light.penumbra = at(0),
            }
        }
        // `Versioning.MatrixWorldNeedsUpdate`: a light is an `Object3D`.
        object.matrix_world_needs_update = true;
    }

    fn value_size(&self) -> usize {
        if self.field == LightField::Color {
            3
        } else {
            1
        }
    }
}

/// A camera's value: `fov`, `aspect`, `near`, `far`, `zoom`, and an
/// orthographic camera's `left`, `right`, `top`, `bottom`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CameraField {
    Fov,
    Aspect,
    Near,
    Far,
    Zoom,
    Left,
    Right,
    Top,
    Bottom,
}

impl CameraField {
    fn resolve(camera: &GltfCamera, property: &str) -> Option<Self> {
        let perspective = matches!(camera, GltfCamera::Perspective(_));
        Some(match property {
            "fov" if perspective => Self::Fov,
            "aspect" if perspective => Self::Aspect,
            "near" => Self::Near,
            "far" => Self::Far,
            "zoom" => Self::Zoom,
            "left" if !perspective => Self::Left,
            "right" if !perspective => Self::Right,
            "top" if !perspective => Self::Top,
            "bottom" if !perspective => Self::Bottom,
            _ => return None,
        })
    }

    fn slot(self, camera: &mut GltfCamera) -> &mut f64 {
        match camera {
            GltfCamera::Perspective(camera) => match self {
                Self::Fov => &mut camera.fov,
                Self::Aspect => &mut camera.aspect,
                Self::Near => &mut camera.near,
                Self::Far => &mut camera.far,
                _ => &mut camera.zoom,
            },
            GltfCamera::Orthographic(ortho) => {
                let camera = &mut ortho.camera;
                match self {
                    Self::Near => &mut camera.near,
                    Self::Far => &mut camera.far,
                    Self::Left => &mut camera.left,
                    Self::Right => &mut camera.right,
                    Self::Top => &mut camera.top,
                    Self::Bottom => &mut camera.bottom,
                    _ => &mut camera.zoom,
                }
            }
        }
    }
}

struct CameraBinding {
    cell: Rc<RefCell<GltfCamera>>,
    field: CameraField,
}

impl BindingTarget for CameraBinding {
    fn get_value(&self, buffer: &mut [f64], offset: usize) {
        let mut camera = self.cell.borrow_mut();
        buffer[offset] = *self.field.slot(&mut camera);
    }

    fn set_value(&mut self, buffer: &[f64], offset: usize) {
        let mut camera = self.cell.borrow_mut();
        *self.field.slot(&mut camera) = buffer[offset];
        // `Versioning.MatrixWorldNeedsUpdate`: a camera is an `Object3D`.
        camera.node().borrow_mut().matrix_world_needs_update = true;
    }

    fn value_size(&self) -> usize {
        1
    }
}

/// `node.name` for each glTF index of a kind, as the plugin reads it when it
/// names a track: built once per load.
pub(crate) struct PointerNames<'a> {
    pub nodes: &'a [ObjectRef],
    pub materials: Vec<String>,
    pub lights: Vec<String>,
    pub cameras: Vec<String>,
}

impl PointerNames<'_> {
    /// The target object a mapped pointer names, or `None` where the plugin's
    /// `getDependency` has nothing at that index.
    pub(crate) fn target(&self, mapped: &MappedPointer) -> Option<PointerTarget<'_>> {
        Some(match mapped.kind {
            PointerKind::Node => {
                let node = self.nodes.get(mapped.index)?;
                PointerTarget {
                    name: node.borrow().name.clone(),
                    node: Some(node),
                }
            }
            PointerKind::Material => PointerTarget {
                name: self.materials.get(mapped.index)?.clone(),
                node: None,
            },
            PointerKind::Light => PointerTarget {
                name: self.lights.get(mapped.index)?.clone(),
                node: None,
            },
            PointerKind::Camera => PointerTarget {
                name: self.cameras.get(mapped.index)?.clone(),
                node: None,
            },
        })
    }
}

/// The JSON pointer of a channel that uses the extension:
/// `target.extensions.KHR_animation_pointer.pointer` with `target.path ===
/// 'pointer'`; `None` sends the channel down the plain path.
pub(crate) fn channel_pointer(target: &serde_json::Value) -> Option<&str> {
    if target.get("path").and_then(serde_json::Value::as_str) != Some("pointer") {
        return None;
    }
    target
        .get("extensions")?
        .get(KHR_ANIMATION_POINTER)?
        .get("pointer")?
        .as_str()
        .filter(|pointer| !pointer.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointers_map_as_the_plugin_maps_them() {
        let map = |p: &str| map_pointer(p).map(|m| (m.kind, m.index, m.path));
        assert_eq!(
            map("/materials/3/pbrMetallicRoughness/baseColorFactor"),
            Some((PointerKind::Material, 3, "/materials/3/color".into()))
        );
        assert_eq!(
            map("/extensions/KHR_lights_punctual/lights/1/spot/innerConeAngle"),
            Some((PointerKind::Light, 1, "/lights/1/penumbra".into()))
        );
        assert_eq!(
            map("/cameras/0/orthographic/ymag"),
            Some((PointerKind::Camera, 0, "/cameras/0/zoom".into()))
        );
        assert_eq!(
            map("/nodes/12/weights"),
            Some((
                PointerKind::Node,
                12,
                "/nodes/12/morphTargetInfluences".into()
            ))
        );
        // Unmapped properties keep their glTF path.
        assert_eq!(
            map("/cameras/0/perspective/aspectRatio"),
            Some((
                PointerKind::Camera,
                0,
                "/cameras/0/perspective/aspectRatio".into()
            ))
        );
        // `Number.parseInt` of nothing is `NaN`.
        assert_eq!(map("/materials/x/color"), None);
        assert_eq!(map("/materials/0"), None);
        assert_eq!(map(""), None);
    }

    /// `isBooleanTarget`: a one-wide `UNSIGNED_BYTE` output on a node's
    /// boolean property, and nothing else.
    #[test]
    fn a_node_visibility_pointer_of_bytes_is_a_boolean_track() {
        let visible = map_pointer("/nodes/3/extensions/KHR_node_visibility/visible").unwrap();
        assert_eq!(visible.path, "/nodes/3/visible");
        assert!(looks_like_bool(&visible, 1, true));
        assert!(!looks_like_bool(&visible, 1, false));
        let roughness = map_pointer("/materials/0/pbrMetallicRoughness/roughnessFactor").unwrap();
        assert!(!looks_like_bool(&roughness, 1, true));
        let target = PointerTarget {
            name: "Lamp".into(),
            node: None,
        };
        let tracks = pointer_tracks(
            &visible,
            &target,
            &[0.0, 1.0, 2.0],
            &[1.0, 0.0, 0.2],
            1,
            "LINEAR",
            true,
        );
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].name, ".nodes.Lamp.visible");
        assert_eq!(tracks[0].value_type().value_type_name(), "bool");
        assert_eq!(tracks[0].values, [1.0, 0.0, 1.0]);
    }

    #[test]
    fn a_four_wide_material_colour_also_makes_an_opacity_track() {
        let mapped = map_pointer("/materials/0/pbrMetallicRoughness/baseColorFactor").unwrap();
        let target = PointerTarget {
            name: "Paint".into(),
            node: None,
        };
        let tracks = pointer_tracks(
            &mapped,
            &target,
            &[0.0, 1.0],
            &[1.0, 0.0, 0.0, 0.5, 0.0, 1.0, 0.0, 0.25],
            4,
            "LINEAR",
            false,
        );
        let names: Vec<_> = tracks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            [".materials.Paint.color", ".materials.Paint.opacity"]
        );
        assert_eq!(tracks[1].values, [0.5, 0.25]);
        assert_eq!(tracks[1].get_value_size(), 1);
    }
}
