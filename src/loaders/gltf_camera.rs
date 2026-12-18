//! The scene-graph half of `GLTFLoader` beyond meshes: `GLTFParser.loadCamera`
//! and `GLTFLightsExtension` (`KHR_lights_punctual`), ported from
//! `three.js/examples/jsm/loaders/GLTFLoader.js` (r187).
//!
//! In three a node with one camera or one light *is* that camera or light
//! (`_loadNodeShallow`: `objects.length === 1` → `node = objects[ 0 ]`), and a
//! node with more than one thing (a mesh and a camera, say) is a `Group` that
//! holds them. [`GltfLoader`](super::GltfLoader) builds its nodes first and
//! turns them into what they hold afterwards, so the helpers here dress an
//! existing [`ObjectRef`] rather than make a new one.

use serde_json::Value;

use crate::cameras::{OrthographicCamera, PerspectiveCamera};
use crate::core::{Object3D, ObjectRef};
use crate::lights::{DirectionalLight, PointLight, SpotLight};
use crate::math::{Color, ColorSpace, Matrix4};

/// A camera a glTF file defines (`gltf.cameras[ i ]`), or one of its uses in
/// the scene graph.
///
/// three's `PerspectiveCamera` is an `Object3D`; the port's
/// [`PerspectiveCamera`] holds its scene-graph node, which here is the glTF
/// node itself, so moving the node (or animating it) moves the camera. The
/// port's [`OrthographicCamera`] holds its transform by value (see
/// `docs/scene-graph.md`), so an orthographic glTF camera is the node plus a
/// camera that [`GltfOrthographicCamera::sync_from_node`] brings up to the
/// node's world transform.
#[derive(Clone)]
// Matched by value (`GltfCamera::Perspective(camera)`); a file holds a handful.
#[allow(clippy::large_enum_variant)]
pub enum GltfCamera {
    /// `cameraDef.type === 'perspective'`.
    Perspective(PerspectiveCamera),
    /// `cameraDef.type === 'orthographic'`.
    Orthographic(GltfOrthographicCamera),
}

/// An orthographic glTF camera: the scene-graph node and the projection.
#[derive(Clone)]
pub struct GltfOrthographicCamera {
    /// The node in the tree (`object_type` `"OrthographicCamera"`).
    pub node: ObjectRef,
    /// `new OrthographicCamera( - xmag, xmag, ymag, - ymag, znear, zfar )`.
    pub camera: OrthographicCamera,
}

impl GltfCamera {
    /// The camera's node: in the scene graph for a camera a node uses.
    pub fn node(&self) -> &ObjectRef {
        match self {
            Self::Perspective(camera) => &camera.node,
            Self::Orthographic(camera) => &camera.node,
        }
    }

    /// `camera.name`.
    pub fn name(&self) -> String {
        self.node().borrow().name.clone()
    }
}

impl GltfOrthographicCamera {
    /// Copies the node's world matrix into the camera, decomposed into a
    /// transform of a parentless object, and refreshes its
    /// `matrixWorldInverse`; call it after the tree's `update_matrix_world` and
    /// before rendering through the camera.
    pub fn sync_from_node(&mut self) -> &OrthographicCamera {
        let world: Matrix4 = self.node.borrow().matrix_world;
        let object = &mut self.camera.object;
        world.decompose(
            &mut object.position,
            &mut object.quaternion,
            &mut object.scale,
        );
        object.sync_rotation_from_quaternion();
        self.camera.update_matrix_world();
        &self.camera
    }
}

/// `GLTFParser.loadCamera( cameraIndex )`'s numbers, before any node: the
/// projection a camera definition describes, or `None` where three warns
/// `Missing camera parameters` (no `perspective` / `orthographic` object, or
/// an unknown `type`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CameraDef {
    /// `new PerspectiveCamera( radToDeg( yfov ), aspectRatio || 1, znear || 1, zfar || 2e6 )`.
    Perspective {
        fov: f64,
        aspect: f64,
        near: f64,
        far: f64,
    },
    /// `new OrthographicCamera( - xmag, xmag, ymag, - ymag, znear, zfar )`.
    Orthographic {
        xmag: f64,
        ymag: f64,
        near: f64,
        far: f64,
    },
}

/// JS `x || fallback` for a number: `undefined`, `0` and `NaN` fall back.
fn or(value: Option<f64>, fallback: f64) -> f64 {
    match value {
        Some(v) if v != 0.0 && !v.is_nan() => v,
        _ => fallback,
    }
}

impl CameraDef {
    pub(crate) fn parse(def: &Value) -> Option<Self> {
        let kind = def.get("type").and_then(Value::as_str)?;
        let params = def.get(kind)?;
        let number = |key: &str| params.get(key).and_then(Value::as_f64);
        match kind {
            "perspective" => Some(Self::Perspective {
                fov: number("yfov").unwrap_or(f64::NAN).to_degrees(),
                aspect: or(number("aspectRatio"), 1.0),
                near: or(number("znear"), 1.0),
                far: or(number("zfar"), 2e6),
            }),
            // three passes `znear` / `zfar` straight through: a missing one is
            // `undefined`, which the constructor's defaults (0.1, 2000) fill.
            "orthographic" => Some(Self::Orthographic {
                xmag: number("xmag").unwrap_or(f64::NAN),
                ymag: number("ymag").unwrap_or(f64::NAN),
                near: number("znear").unwrap_or(0.1),
                far: number("zfar").unwrap_or(2000.0),
            }),
            _ => None,
        }
    }

    /// Turns `node` into this camera (`_loadNodeShallow` with the camera as
    /// the node's only object) and returns the camera around it.
    pub(crate) fn dress(self, node: &ObjectRef) -> GltfCamera {
        match self {
            Self::Perspective {
                fov,
                aspect,
                near,
                far,
            } => {
                let mut camera = PerspectiveCamera::new(fov, aspect, near, far);
                {
                    let mut object = node.borrow_mut();
                    object.object_type = "PerspectiveCamera";
                    object.is_camera = true;
                }
                camera.node = node.clone();
                GltfCamera::Perspective(camera)
            }
            Self::Orthographic {
                xmag,
                ymag,
                near,
                far,
            } => {
                {
                    let mut object = node.borrow_mut();
                    object.object_type = "OrthographicCamera";
                    object.is_camera = true;
                }
                GltfCamera::Orthographic(GltfOrthographicCamera {
                    node: node.clone(),
                    camera: OrthographicCamera::new(-xmag, xmag, ymag, -ymag, near, far),
                })
            }
        }
    }
}

/// `GLTFLightsExtension._loadLight( lightIndex )`: the light a
/// `KHR_lights_punctual` definition describes, as a fresh scene-graph node
/// (its name is set by the caller, which owns `createUniqueName`). `None` for
/// an unknown `type`, where three throws `Unexpected light type`.
///
/// - `color` is linear (`setRGB( r, g, b, LinearSRGBColorSpace )`), white
///   when absent.
/// - `intensity` is taken as it is (candela for point and spot lights, lux for
///   directional ones, which is what three's physically based lights read);
///   absent, the constructor's 1.
/// - `range` becomes `distance` on point and spot lights (absent: 0, no
///   cutoff), with the constructors' `decay` of 2.
/// - A spot light's `angle` is `outerConeAngle` (default π/4) and its
///   `penumbra` `1 - innerConeAngle / outerConeAngle` (inner default 0).
/// - Spot and directional lights get their `target` as a child at
///   `( 0, 0, -1 )`, so they shine down the node's local -z as glTF says.
/// - The position is reset to the origin (the spot and directional
///   constructors put the light one unit up); the node's own transform is
///   applied after.
pub(crate) fn load_light(def: &Value) -> Option<ObjectRef> {
    let color = match def.get("color").and_then(Value::as_array) {
        Some(rgb) => {
            let c = |i: usize| rgb.get(i).and_then(Value::as_f64).unwrap_or(0.0);
            let mut color = Color::default();
            color.set_rgb(c(0), c(1), c(2), ColorSpace::LinearSrgb);
            color
        }
        None => Color::from_hex(0xffffff),
    };
    let range = def.get("range").and_then(Value::as_f64).unwrap_or(0.0);

    let node = match def.get("type").and_then(Value::as_str)? {
        "directional" => {
            let node = DirectionalLight::new(color, 1.0);
            add_target(&node);
            node
        }
        "point" => PointLight::new(color, 1.0, range),
        "spot" => {
            let node = SpotLight::new(color, 1.0);
            let spot = def.get("spot");
            let angle = |key: &str| spot.and_then(|s| s.get(key)).and_then(Value::as_f64);
            let inner = angle("innerConeAngle").unwrap_or(0.0);
            let outer = angle("outerConeAngle").unwrap_or(std::f64::consts::FRAC_PI_4);
            {
                let mut object = node.borrow_mut();
                let light = object.light_mut().expect("SpotLight::new makes a light");
                light.distance = range;
                light.angle = outer;
                light.penumbra = 1.0 - inner / outer;
            }
            add_target(&node);
            node
        }
        _ => return None,
    };

    {
        let mut object = node.borrow_mut();
        object.position.set(0.0, 0.0, 0.0);
        if let Some(intensity) = def.get("intensity").and_then(Value::as_f64) {
            object
                .light_mut()
                .expect("a light constructor makes a light")
                .light
                .intensity = intensity;
        }
    }

    Some(node)
}

/// `_loadNodeShallow` with a light as the node's only object: `node =
/// objects[ 0 ]`. The port's node already exists (the skin, the children and
/// the animations point at it), so it takes the light's type, payload and
/// children (the target) instead.
pub(crate) fn adopt(node: &ObjectRef, light: &ObjectRef) {
    {
        let mut made = light.borrow_mut();
        let mut object = node.borrow_mut();
        object.object_type = made.object_type;
        object.is_light = made.is_light;
        object.payload = std::mem::take(&mut made.payload);
    }
    for child in light.children() {
        node.add(&child);
    }
}

/// `lightNode.target.position.set( 0, 0, - 1 ); lightNode.add( lightNode.target );`
fn add_target(node: &ObjectRef) {
    let target = node
        .borrow()
        .light()
        .and_then(|light| light.target.clone())
        .unwrap_or_else(Object3D::new_node);
    target.borrow_mut().position.set(0.0, 0.0, -1.0);
    node.add(&target);
}

/// `Object3D.clone()` of a loaded light, for `_getNodeRef`'s uses of a light
/// more than one node names. `SpotLight.copy` / `DirectionalLight.copy` run
/// `Object3D.copy( source, recursive )`, which copies the light's children
/// (at that point only the target `GLTFLightsExtension` added), and then set
/// `this.target = source.target.clone()`: a second copy that is *not* in the
/// tree. Both are mirrored: the clone has a child at `( 0, 0, -1 )` and a
/// detached target there, as three's does.
pub(crate) fn clone_light(source: &ObjectRef) -> ObjectRef {
    let object = source.borrow();
    let mut copy = Object3D {
        name: object.name.clone(),
        object_type: object.object_type,
        is_light: true,
        payload: object.payload.clone(),
        ..Default::default()
    };
    copy.position = object.position;
    copy.quaternion = object.quaternion;
    copy.rotation = object.rotation;
    copy.scale = object.scale;
    let target_position = object
        .light()
        .and_then(|light| light.target.as_ref())
        .map(|target| target.borrow().position);
    let children: Vec<(String, crate::math::Vector3)> = source
        .children()
        .iter()
        .map(|child| (child.borrow().name.clone(), child.borrow().position))
        .collect();
    drop(object);

    let node = copy.into_node();
    if let Some(position) = target_position {
        let target = Object3D::new_node();
        target.borrow_mut().position = position;
        node.borrow_mut()
            .light_mut()
            .expect("a light payload")
            .target = Some(target);
    }
    for (name, position) in children {
        let child = Object3D::new_node();
        {
            let mut object = child.borrow_mut();
            object.name = name;
            object.position = position;
        }
        node.add(&child);
    }
    node
}
