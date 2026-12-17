//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/jsm/lighting/DynamicLighting.js`,
//! `examples/jsm/tsl/lighting/DynamicLightsNode.js` and the five batched data
//! nodes beside it (`examples/jsm/tsl/lighting/data/`): lights whose count can
//! change without a single material being rebuilt.
//!
//! The built-in lights are unrolled into every lit material, one term each, so
//! adding a light is a new program for every material it reaches. A
//! [`DynamicLighting`] (`renderer.lighting = lighting`) takes the lights it can
//! batch out of the materials' list instead and gives each light type one
//! data node: fixed-size uniform arrays the node rewrites once per render and
//! a light count, read by one loop per type in the material. The program sees
//! only which types are present, so a light of a type already there costs no
//! build at all.
//!
//! A light is batched when it is an ambient, directional, point, spot or
//! hemisphere light (three's `constructor.name` table, so an
//! `IESSpotLight` stays out), casts no shadow, and is not a spot light with a
//! `map` or a `colorNode`. Everything else keeps the built-in path. Lights past
//! a type's maximum are left out of the arrays (three warns and ignores them).
//!
//! Each array is a uniform buffer of its own, as three's `uniformArray` is, so
//! all five types at once bind thirteen to the fragment stage: one past
//! WebGPU's default `maxUniformBuffersPerShaderStage` of twelve, which the
//! renderer asks for. Three in a browser meets the same limit.
//!
//! # What the port does differently
//!
//! * The data nodes are made when a light of their type first reaches
//!   [`DynamicLightsNode::set_lights`], where three makes them in
//!   `setupLightsNode()` when a material is built; three's
//!   `customCacheKey()` adds the present types first, so the first material
//!   build after a new type appears is the same in both.
//! * `customCacheKey()` hashes the batched types' names and, for every other
//!   light, its id, `castShadow`, `map` and `colorNode`; the port's key is the
//!   set of data-node types alone, because the built-in list those other
//!   lights stay in is already part of every material's program key.
//! * The direct loops add straight into `directDiffuse` / `directSpecular`,
//!   where three sums each type into its own `dyn*Diffuse` / `dyn*Specular`
//!   var and adds that after the loop. The sums are the same: each var starts
//!   at zero.
//! * Three runs each data node's `update()` when a material draws with it
//!   (`NodeUpdateType.RENDER`); the port runs them once per render, before any
//!   material is built, from [`Lighting::update_before`].

use std::cell::RefCell;
use std::rc::Rc;

use crate::cameras::RenderCamera;
use crate::core::ObjectRef;
use crate::lights::{LightKind, LightObject};
use crate::math::{Matrix4, Vector3};
use crate::nodes::node::SettableValue;
use crate::nodes::tsl::*;
use crate::nodes::{NodeRef, Type};
use crate::objects::Scene;
use crate::renderer::lighting::{CustomLights, CustomLightsContext, CustomLightsNode, Lighting};
use crate::renderer::Renderer;

/// `new DynamicLighting( options )`'s options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamicLightingOptions {
    /// `maxDirectionalLights` (8).
    pub max_directional_lights: usize,
    /// `maxPointLights` (16).
    pub max_point_lights: usize,
    /// `maxSpotLights` (16).
    pub max_spot_lights: usize,
    /// `maxHemisphereLights` (4).
    pub max_hemisphere_lights: usize,
}

impl Default for DynamicLightingOptions {
    fn default() -> Self {
        Self {
            max_directional_lights: 8,
            max_point_lights: 16,
            max_spot_lights: 16,
            max_hemisphere_lights: 4,
        }
    }
}

/// `new DynamicLighting( options )` — the lighting system: one
/// [`DynamicLightsNode`] per scene.
#[derive(Debug)]
pub struct DynamicLighting {
    /// `this.options`.
    pub options: DynamicLightingOptions,
    /// `Lighting._nodes`, a `WeakMap` keyed on the scene: here, the scene
    /// root's id.
    nodes: RefCell<Vec<(u32, Rc<DynamicLightsNode>)>>,
}

impl Default for DynamicLighting {
    fn default() -> Self {
        Self::new()
    }
}

impl DynamicLighting {
    /// `new DynamicLighting()`: 8 directional, 16 point, 16 spot and 4
    /// hemisphere lights.
    pub fn new() -> Self {
        Self::with_options(DynamicLightingOptions::default())
    }

    /// `new DynamicLighting( options )`.
    pub fn with_options(options: DynamicLightingOptions) -> Self {
        Self {
            options,
            nodes: RefCell::new(Vec::new()),
        }
    }

    /// `createNode()` — a fresh [`DynamicLightsNode`] with this system's
    /// options.
    pub fn create_node(&self) -> Rc<DynamicLightsNode> {
        Rc::new(DynamicLightsNode::new(self.options))
    }

    /// `getNode( scene )` — the scene's node, made the first time it is asked
    /// for.
    pub fn get_node(&self, scene: &Scene) -> Rc<DynamicLightsNode> {
        let id = scene.node.borrow().id;
        if let Some((_, node)) = self.nodes.borrow().iter().find(|(key, _)| *key == id) {
            return node.clone();
        }
        let node = self.create_node();
        self.nodes.borrow_mut().push((id, node.clone()));
        node
    }
}

impl Lighting for DynamicLighting {
    fn update_before(
        &self,
        _renderer: &mut Renderer,
        scene: &Scene,
        camera: &dyn RenderCamera,
        lights: &[ObjectRef],
    ) -> Option<CustomLights> {
        let node = self.get_node(scene);
        let taken = node.set_lights(lights);
        // `get hasLights()`: `super.hasLights || this._dataNodes.size > 0`.
        // The built-in half is the materials' own list; with no data node
        // the node adds nothing to it.
        if !node.has_data_nodes() {
            return None;
        }
        node.update(camera);
        Some(CustomLights {
            taken,
            node: CustomLightsContext(node),
        })
    }
}

/// The light types a data node batches: `_lightTypeToDataNode`'s keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BatchedType {
    /// `AmbientLight` — `AmbientLightDataNode`.
    Ambient,
    /// `DirectionalLight` — `DirectionalLightDataNode`.
    Directional,
    /// `HemisphereLight` — `HemisphereLightDataNode`.
    Hemisphere,
    /// `PointLight` — `PointLightDataNode`.
    Point,
    /// `SpotLight` — `SpotLightDataNode`.
    Spot,
}

impl BatchedType {
    /// `light.constructor.name`, for the table lookup.
    pub fn name(self) -> &'static str {
        match self {
            BatchedType::Ambient => "AmbientLight",
            BatchedType::Directional => "DirectionalLight",
            BatchedType::Hemisphere => "HemisphereLight",
            BatchedType::Point => "PointLight",
            BatchedType::Spot => "SpotLight",
        }
    }

    /// One bit per type, in the order the names sort (`[ ...typeSet ].sort()`).
    fn bit(self) -> u64 {
        1 << (self as u64)
    }
}

/// `canBatchLight( light )`: the type the light would be batched as, or
/// `None` when it keeps the built-in path.
pub fn can_batch_light(object: &crate::core::Object3D) -> Option<BatchedType> {
    let light = object.light()?;
    // `light.castShadow !== true`.
    if object.cast_shadow {
        return None;
    }
    let kind = match light.kind {
        LightKind::Ambient => BatchedType::Ambient,
        LightKind::Directional => BatchedType::Directional,
        LightKind::Hemisphere => BatchedType::Hemisphere,
        LightKind::Point => BatchedType::Point,
        LightKind::Spot => {
            // An `IESSpotLight`'s constructor is not in the table.
            if light.ies_map.is_some() {
                return None;
            }
            // `isSpecialSpotLight()`: a projected map or a colour node.
            if light.map.is_some() || light.color_node.is_some() {
                return None;
            }
            BatchedType::Spot
        }
        // `RectAreaLight` is not in `DynamicLightsNode`'s table either.
        LightKind::Probe | LightKind::ProbeGrid | LightKind::RectArea => return None,
    };
    Some(kind)
}

/// `new Color()` padded to a `uniformArray()` element.
const COLOR: [f64; 4] = [1.0, 1.0, 1.0, 0.0];
/// `new Vector3()` padded.
const VECTOR3: [f64; 4] = [0.0; 4];
/// `new Vector4()`.
const VECTOR4: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

/// A `uniformArray()` the node rewrites each render (`setGroup( renderGroup )`
/// with `NodeUpdateType.RENDER`): the array node and the padded values behind
/// it, four floats an element.
#[derive(Clone)]
struct LiveArray {
    array: UniformArray,
    values: Rc<RefCell<Vec<f64>>>,
}

impl LiveArray {
    /// `count` elements, each starting as `init` — what the JS objects the
    /// array is built over start as: `new Color()` is white, `new Vector3()`
    /// zero and `new Vector4()` `( 0, 0, 0, 1 )`.
    fn new(count: usize, init: [f64; 4]) -> Self {
        let values = Rc::new(RefCell::new(init.repeat(count)));
        let read = values.clone();
        Self {
            array: uniform_array_live(count, move || read.borrow().clone()),
            values,
        }
    }

    /// `array[ i ].set( a, b, c, d )`.
    fn set(&self, i: usize, value: [f64; 4]) {
        self.values.borrow_mut()[i * 4..i * 4 + 4].copy_from_slice(&value);
    }

    /// `array[ i ].x = value`, the rest of the element left as it was.
    fn set_x(&self, i: usize, value: f64) {
        self.values.borrow_mut()[i * 4] = value;
    }

    /// The padded values now, for a test.
    fn values(&self) -> Vec<f64> {
        self.values.borrow().clone()
    }
}

impl std::fmt::Debug for LiveArray {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveArray")
            .field("values", &self.values.borrow().len())
            .finish_non_exhaustive()
    }
}

/// A `uniform()` the node writes each render.
#[derive(Clone, Debug)]
struct Settable {
    node: NodeRef,
    cell: SettableValue,
}

impl Settable {
    fn new(ty: Type, values: Vec<f64>) -> Self {
        let (node, cell) = uniform_settable(ty, values);
        Self { node, cell }
    }
}

/// The arrays of one data node, by type.
#[derive(Debug)]
enum DataArrays {
    /// `AmbientLightDataNode`: one summed colour.
    Ambient { color: Settable },
    /// `DirectionalLightDataNode`.
    Directional {
        colors: LiveArray,
        directions: LiveArray,
    },
    /// `PointLightDataNode`.
    Point {
        colors: LiveArray,
        positions_and_cutoff: LiveArray,
        decays: LiveArray,
    },
    /// `SpotLightDataNode`.
    Spot {
        colors: LiveArray,
        positions_and_cutoff: LiveArray,
        directions_and_decay: LiveArray,
        cones: LiveArray,
    },
    /// `HemisphereLightDataNode`.
    Hemisphere {
        sky_colors: LiveArray,
        ground_colors: LiveArray,
        directions: LiveArray,
    },
}

/// One of the five batched data nodes (`<Type>LightDataNode`).
#[derive(Debug)]
pub struct LightDataNode {
    /// Which light type it batches.
    pub kind: BatchedType,
    /// `maxCount` — `None` for the ambient node, which sums every light.
    pub max_count: Option<usize>,
    /// `countNode`.
    count: Settable,
    arrays: DataArrays,
    /// `_lights`.
    lights: RefCell<Vec<ObjectRef>>,
}

/// `color.copy( light.color ).multiplyScalar( light.intensity )`.
fn color_times_intensity(light: &LightObject) -> [f64; 4] {
    let c = light.light.color;
    let i = light.light.intensity;
    [c.r * i, c.g * i, c.b * i, 0.0]
}

/// `_position.setFromMatrixPosition( light.matrixWorld ).applyMatrix4(
/// camera.matrixWorldInverse )`.
fn view_position(matrix_world: &Matrix4, view: &Matrix4) -> Vector3 {
    let mut position = Vector3::default();
    position.set_from_matrix_position(matrix_world);
    position.apply_matrix4(view);
    position
}

/// `_lightPosition.subVectors( lightPosition, targetPosition )
/// .transformDirection( camera.matrixWorldInverse )`.
fn view_direction(matrix_world: &Matrix4, light: &LightObject, view: &Matrix4) -> Vector3 {
    let mut position = Vector3::default();
    position.set_from_matrix_position(matrix_world);
    let target = light.target_world_position();
    let mut direction = Vector3::default();
    direction.sub_vectors(&position, &target);
    direction.transform_direction(view);
    direction
}

impl LightDataNode {
    /// `new <Type>LightDataNode( maxCount )`.
    pub fn new(kind: BatchedType, max_count: usize) -> Self {
        let arrays = match kind {
            BatchedType::Ambient => DataArrays::Ambient {
                color: Settable::new(Type::Vec3, vec![0.0; 3]),
            },
            BatchedType::Directional => DataArrays::Directional {
                colors: LiveArray::new(max_count, COLOR),
                directions: LiveArray::new(max_count, VECTOR3),
            },
            BatchedType::Point => DataArrays::Point {
                colors: LiveArray::new(max_count, COLOR),
                positions_and_cutoff: LiveArray::new(max_count, VECTOR4),
                decays: LiveArray::new(max_count, VECTOR4),
            },
            BatchedType::Spot => DataArrays::Spot {
                colors: LiveArray::new(max_count, COLOR),
                positions_and_cutoff: LiveArray::new(max_count, VECTOR4),
                directions_and_decay: LiveArray::new(max_count, VECTOR4),
                cones: LiveArray::new(max_count, VECTOR4),
            },
            BatchedType::Hemisphere => DataArrays::Hemisphere {
                sky_colors: LiveArray::new(max_count, COLOR),
                ground_colors: LiveArray::new(max_count, COLOR),
                directions: LiveArray::new(max_count, VECTOR3),
            },
        };
        Self {
            kind,
            max_count: (kind != BatchedType::Ambient).then_some(max_count),
            count: Settable::new(Type::I32, vec![0.0]),
            arrays,
            lights: RefCell::new(Vec::new()),
        }
    }

    /// `setLights( lights )`. A list past `maxCount` is kept whole; the
    /// update writes the first `maxCount` (three warns once per call and
    /// ignores the rest).
    pub fn set_lights(&self, lights: Vec<ObjectRef>) {
        *self.lights.borrow_mut() = lights;
    }

    /// The lights the last [`set_lights`](Self::set_lights) gave the node.
    pub fn light_count(&self) -> usize {
        self.lights.borrow().len()
    }

    /// `countNode.value` after the last update: the lights the loop shades.
    pub fn count(&self) -> usize {
        self.count.cell.get()[0] as usize
    }

    /// `update( { camera } )`: the arrays and the count from the node's
    /// lights, positions and directions in the camera's view space.
    pub fn update(&self, view: &Matrix4) {
        let lights = self.lights.borrow();
        let count = match self.max_count {
            Some(max) => lights.len().min(max),
            None => lights.len(),
        };
        self.count.cell.set(vec![count as f64]);
        match &self.arrays {
            DataArrays::Ambient { color } => {
                let mut sum = [0.0; 3];
                for node in lights.iter() {
                    let object = node.borrow();
                    let light = object
                        .light()
                        .expect("three-rs: a batched light is a light");
                    sum[0] += light.light.color.r * light.light.intensity;
                    sum[1] += light.light.color.g * light.light.intensity;
                    sum[2] += light.light.color.b * light.light.intensity;
                }
                color.cell.set(sum.to_vec());
            }
            DataArrays::Directional { colors, directions } => {
                for (i, node) in lights.iter().take(count).enumerate() {
                    let object = node.borrow();
                    let light = object
                        .light()
                        .expect("three-rs: a batched light is a light");
                    colors.set(i, color_times_intensity(light));
                    let d = view_direction(&object.matrix_world, light, view);
                    directions.set(i, [d.x, d.y, d.z, 0.0]);
                }
            }
            DataArrays::Point {
                colors,
                positions_and_cutoff,
                decays,
            } => {
                for (i, node) in lights.iter().take(count).enumerate() {
                    let object = node.borrow();
                    let light = object
                        .light()
                        .expect("three-rs: a batched light is a light");
                    colors.set(i, color_times_intensity(light));
                    let p = view_position(&object.matrix_world, view);
                    positions_and_cutoff.set(i, [p.x, p.y, p.z, light.distance]);
                    decays.set_x(i, light.decay);
                }
            }
            DataArrays::Spot {
                colors,
                positions_and_cutoff,
                directions_and_decay,
                cones,
            } => {
                for (i, node) in lights.iter().take(count).enumerate() {
                    let object = node.borrow();
                    let light = object
                        .light()
                        .expect("three-rs: a batched light is a light");
                    colors.set(i, color_times_intensity(light));
                    let p = view_position(&object.matrix_world, view);
                    positions_and_cutoff.set(i, [p.x, p.y, p.z, light.distance]);
                    let d = view_direction(&object.matrix_world, light, view);
                    directions_and_decay.set(i, [d.x, d.y, d.z, light.decay]);
                    // `cone.x` and `cone.y`; `z` and `w` stay as they were.
                    let mut cone = cones.values.borrow_mut();
                    cone[i * 4] = light.angle.cos();
                    cone[i * 4 + 1] = (light.angle * (1.0 - light.penumbra)).cos();
                }
            }
            DataArrays::Hemisphere {
                sky_colors,
                ground_colors,
                directions,
            } => {
                for (i, node) in lights.iter().take(count).enumerate() {
                    let object = node.borrow();
                    let light = object
                        .light()
                        .expect("three-rs: a batched light is a light");
                    sky_colors.set(i, color_times_intensity(light));
                    let g = light.ground_color;
                    let intensity = light.light.intensity;
                    ground_colors.set(i, [g.r * intensity, g.g * intensity, g.b * intensity, 0.0]);
                    // `setFromMatrixPosition( light.matrixWorld ).normalize()`:
                    // world space, read against `normalWorld`.
                    let mut d = Vector3::default();
                    d.set_from_matrix_position(&object.matrix_world);
                    d.normalize();
                    directions.set(i, [d.x, d.y, d.z, 0.0]);
                }
            }
        }
    }

    /// The node's uniform arrays as they stand, padded four floats an
    /// element, by three's names — for a test that holds them to three's.
    pub fn arrays(&self) -> Vec<(&'static str, Vec<f64>)> {
        match &self.arrays {
            DataArrays::Ambient { color } => vec![("color", color.cell.get())],
            DataArrays::Directional { colors, directions } => vec![
                ("colors", colors.values()),
                ("directions", directions.values()),
            ],
            DataArrays::Point {
                colors,
                positions_and_cutoff,
                decays,
            } => vec![
                ("colors", colors.values()),
                ("positionsAndCutoff", positions_and_cutoff.values()),
                ("decays", decays.values()),
            ],
            DataArrays::Spot {
                colors,
                positions_and_cutoff,
                directions_and_decay,
                cones,
            } => vec![
                ("colors", colors.values()),
                ("positionsAndCutoff", positions_and_cutoff.values()),
                ("directionsAndDecay", directions_and_decay.values()),
                ("cones", cones.values()),
            ],
            DataArrays::Hemisphere {
                sky_colors,
                ground_colors,
                directions,
            } => vec![
                ("skyColors", sky_colors.values()),
                ("groundColors", ground_colors.values()),
                ("directions", directions.values()),
            ],
        }
    }

    /// `setup( builder )`: the node's half of the material's lighting,
    /// appended to `out`. Each direct light ends in `direct( lightDirection,
    /// lightColor, body )`, the lighting model's `direct()`.
    fn setup(
        &self,
        direct: &mut dyn FnMut(NodeRef, NodeRef, &mut Vec<NodeRef>),
        out: &mut Vec<NodeRef>,
    ) {
        let count = self.count.node.clone();
        match &self.arrays {
            // `builder.context.irradiance.addAssign( this.colorNode )`.
            DataArrays::Ambient { color } => {
                out.push(irradiance().assign(irradiance().add(color.node.clone())));
            }
            DataArrays::Directional { colors, directions } => {
                out.push(loop_n("i", count, |i| {
                    let light_color = colors.array.element_xyz(i.clone());
                    let light_direction = directions.array.element_xyz(i.clone()).normalize();
                    let mut body = Vec::new();
                    direct(light_direction, light_color, &mut body);
                    body
                }));
            }
            DataArrays::Point {
                colors,
                positions_and_cutoff,
                decays,
            } => {
                out.push(loop_n("i", count, |i| {
                    let position_and_cutoff = positions_and_cutoff.array.element_vec4(i.clone());
                    let light_view_position = position_and_cutoff.xyz();
                    let cutoff_distance = position_and_cutoff.w();
                    let decay_exponent = decays.array.element_x(i.clone());

                    let light_vector = light_view_position.sub(position_view());
                    let (light_direction, light_color) =
                        crate::materials::phong::direct_point_light(
                            colors.array.element_xyz(i.clone()),
                            light_vector,
                            cutoff_distance,
                            decay_exponent,
                        );
                    let mut body = Vec::new();
                    direct(light_direction, light_color, &mut body);
                    body
                }));
            }
            DataArrays::Spot {
                colors,
                positions_and_cutoff,
                directions_and_decay,
                cones,
            } => {
                out.push(loop_n("i", count, |i| {
                    let position_and_cutoff = positions_and_cutoff.array.element_vec4(i.clone());
                    let light_view_position = position_and_cutoff.xyz();
                    let cutoff_distance = position_and_cutoff.w();

                    let direction_and_decay = directions_and_decay.array.element_vec4(i.clone());
                    let spot_direction = direction_and_decay.xyz();
                    let decay_exponent = direction_and_decay.w();

                    let cone = cones.array.element_vec4(i.clone());
                    let cone_cos = cone.x();
                    let penumbra_cos = cone.y();

                    let light_vector = light_view_position.sub(position_view());
                    let light_direction = light_vector.clone().normalize();
                    let light_distance = length(light_vector);

                    let angle_cos = light_direction.clone().dot(spot_direction);
                    let spot_attenuation = smoothstep(cone_cos, penumbra_cos, angle_cos);
                    let distance_attenuation = crate::materials::phong::distance_attenuation(
                        light_distance,
                        cutoff_distance,
                        decay_exponent,
                    );

                    let light_color = colors
                        .array
                        .element_xyz(i.clone())
                        .mul(spot_attenuation)
                        .mul(distance_attenuation);
                    let mut body = Vec::new();
                    direct(light_direction, light_color, &mut body);
                    body
                }));
            }
            DataArrays::Hemisphere {
                sky_colors,
                ground_colors,
                directions,
            } => {
                // `irradiance` is a var of the material, not of the loop:
                // declared ahead of it, as a statement of its own.
                out.push(irradiance());
                out.push(loop_n("i", count, |i| {
                    let sky_color = sky_colors.array.element_xyz(i.clone());
                    let ground_color = ground_colors.array.element_xyz(i.clone());
                    let light_direction = directions.array.element_xyz(i.clone());
                    let hemi_diffuse_weight = normal_world().dot(light_direction).mul(0.5).add(0.5);
                    let value = mix(ground_color, sky_color, hemi_diffuse_weight);
                    vec![irradiance().assign(irradiance().add(value))]
                }));
            }
        }
    }
}

#[derive(Debug, Default)]
struct State {
    /// `_dataNodes`, a `Map` keyed on the type name: insertion order.
    data_nodes: Vec<Rc<LightDataNode>>,
    /// The order `setupLightsNode()` pushes the data nodes in: the types
    /// present, in the order their first light sorts, then the rest.
    setup_order: Vec<usize>,
}

/// `DynamicLightsNode` — the `LightsNode` a [`DynamicLighting`] makes.
#[derive(Debug)]
pub struct DynamicLightsNode {
    /// `maxDirectionalLights`, `maxPointLights`, `maxSpotLights` and
    /// `maxHemisphereLights`.
    pub options: DynamicLightingOptions,
    state: RefCell<State>,
}

impl DynamicLightsNode {
    /// `new DynamicLightsNode( options )`.
    pub fn new(options: DynamicLightingOptions) -> Self {
        Self {
            options,
            state: RefCell::new(State::default()),
        }
    }

    /// `_lightTypeToMaxProp`'s value for a type.
    fn max_count(&self, kind: BatchedType) -> usize {
        match kind {
            BatchedType::Ambient => 0,
            BatchedType::Directional => self.options.max_directional_lights,
            BatchedType::Point => self.options.max_point_lights,
            BatchedType::Spot => self.options.max_spot_lights,
            BatchedType::Hemisphere => self.options.max_hemisphere_lights,
        }
    }

    /// `setLights( lights )` with `setupLightsNode()`'s grouping: every light
    /// [`can_batch_light`] accepts goes to its type's data node (made the
    /// first time the type appears), sorted by id as `sortLights()` sorts;
    /// a data node whose type is gone is given no lights and kept. Returns
    /// the batched lights' indices into `lights`, ascending: the ones the
    /// materials' built-in list leaves out.
    pub fn set_lights(&self, lights: &[ObjectRef]) -> Vec<usize> {
        let mut order: Vec<usize> = (0..lights.len()).collect();
        // `sortLights( lights )`: `lights.sort( ( a, b ) => a.id - b.id )`.
        order.sort_by_key(|&index| lights[index].borrow().id);

        let mut taken = Vec::new();
        let mut by_type: Vec<(BatchedType, Vec<ObjectRef>)> = Vec::new();
        for index in order {
            let Some(kind) = can_batch_light(&lights[index].borrow()) else {
                continue;
            };
            taken.push(index);
            match by_type.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, list)) => list.push(lights[index].clone()),
                None => by_type.push((kind, vec![lights[index].clone()])),
            }
        }
        taken.sort_unstable();

        let mut state = self.state.borrow_mut();
        let mut setup_order = Vec::new();
        for (kind, list) in by_type {
            let position = match state.data_nodes.iter().position(|node| node.kind == kind) {
                Some(position) => position,
                None => {
                    let node = LightDataNode::new(kind, self.max_count(kind));
                    state.data_nodes.push(Rc::new(node));
                    state.data_nodes.len() - 1
                }
            };
            state.data_nodes[position].set_lights(list);
            setup_order.push(position);
        }
        for position in 0..state.data_nodes.len() {
            if !setup_order.contains(&position) {
                state.data_nodes[position].set_lights(Vec::new());
                setup_order.push(position);
            }
        }
        state.setup_order = setup_order;
        taken
    }

    /// Whether any data node has been made (`_dataNodes.size > 0`).
    pub fn has_data_nodes(&self) -> bool {
        !self.state.borrow().data_nodes.is_empty()
    }

    /// Every data node's `update( frame )`, with the frame's camera.
    pub fn update(&self, camera: &dyn RenderCamera) {
        let view = camera.matrix_world_inverse();
        for node in &self.state.borrow().data_nodes {
            node.update(&view);
        }
    }

    /// The data node batching `kind`, once a light of that type has been
    /// seen.
    pub fn data_node(&self, kind: BatchedType) -> Option<Rc<LightDataNode>> {
        self.state
            .borrow()
            .data_nodes
            .iter()
            .find(|node| node.kind == kind)
            .cloned()
    }

    /// The types of the data nodes in the order the material's lighting
    /// runs them.
    pub fn setup_types(&self) -> Vec<BatchedType> {
        let state = self.state.borrow();
        state
            .setup_order
            .iter()
            .map(|&position| state.data_nodes[position].kind)
            .collect()
    }
}

impl CustomLightsNode for DynamicLightsNode {
    /// `customCacheKey()`'s batched half: the set of types with a data node.
    /// A light of a type already there leaves it — and so every program —
    /// as it was.
    fn cache_key(&self) -> u64 {
        self.state
            .borrow()
            .data_nodes
            .iter()
            .fold(0, |key, node| key | node.kind.bit())
    }

    /// `setupLightsNode()`'s data nodes, each node's `setup()` in turn.
    fn setup_lights(
        &self,
        direct: &mut dyn FnMut(NodeRef, NodeRef, &mut Vec<NodeRef>),
        out: &mut Vec<NodeRef>,
    ) {
        let state = self.state.borrow();
        for &position in &state.setup_order {
            state.data_nodes[position].setup(direct, out);
        }
    }
}
