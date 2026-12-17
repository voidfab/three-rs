//! Port of `three.js/src/materials/nodes/VolumeNodeMaterial.js` and
//! `three.js/src/nodes/functions/VolumetricLightingModel.js`.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! A `VolumeNodeMaterial` draws the back faces of a mesh (a box, usually)
//! and ray-marches the volume between the camera and each fragment: at every
//! step it lights a point of the medium with the scene's analytic lights,
//! their shadows included, scales that by the material's `scatteringNode`
//! (the medium's density at the point) and adds it up front to back, falling
//! off by Beer's law. It is how `webgpu_volume_lighting` and
//! `webgpu_volume_caustics` draw light shafts: a shadow-casting spot light
//! lights the fog only where its shadow map says it reaches, and with
//! `renderer.shadowMap.transmitted` the casters' colour target tints it.
//!
//! Three's `VolumetricLightingModel.start()` re-enters `LightingModel.start()`
//! inside its `Loop`, with `builder.context.positionView`,
//! `shadowPositionWorld` and `positionWorld` set to the ray's point, so every
//! light node it builds there reads the ray, not the fragment. The port's
//! lights are built eagerly, so the loop body is built inside an override of
//! `positionView` and of the context's `positionWorld`
//! ([`OverrideNodes`](crate::nodes::tsl::OverrideNodes)), and hands the ray's
//! point to the shadow as its received position. The context's
//! `positionWorld` is what a spot light's `map` is projected from
//! (`webgpu_volume_lighting`'s `colors.png`, TRS35).

use std::rc::Rc;

use super::lighting_model::{DirectLightData, LightingBuilder, LightingModel};
use super::{MeshBasicNodeMaterial, Side};
use crate::lights::LightKind;
use crate::nodes::node::Type;
use crate::nodes::tsl::*;
use crate::nodes::NodeRef;

/// `material.scatteringNode` / `scatteringEmissiveNode`: three's `Fn( ( {
/// positionRay } ) => … )`, called once per build with the ray's point. The
/// scattering node's value multiplies the light gathered at the point; the
/// emissive one is added to it.
pub type ScatteringFn = Rc<dyn Fn(&NodeRef) -> NodeRef>;

/// `new VolumeNodeMaterial()`'s own fields. [`material`](Self::material)
/// turns it into the port's material: a `MeshBasicNodeMaterial` whose
/// `LightsNode` runs a [`VolumetricLightingModel`], as
/// [`MeshBasicNodeMaterial::shadow`] is one whose model is the
/// `ShadowMaskModel`.
#[derive(Clone)]
pub struct VolumeNodeMaterial {
    /// `steps` — the ray-march steps, 25 by default. A uniform in three
    /// (`uniform( 'int' ).onRenderUpdate( … material.steps )`), so the loop
    /// bound is read in the shader, not unrolled.
    pub steps: u32,
    /// `offsetNode` — added to the distance travelled before the first step,
    /// in steps: `bayer16( screenCoordinate )` dithers the start to trade
    /// banding for noise.
    pub offset_node: Option<NodeRef>,
    /// `scatteringNode`.
    pub scattering_node: Option<ScatteringFn>,
    /// `scatteringEmissiveNode`.
    pub scattering_emissive_node: Option<ScatteringFn>,
    /// `depthNode` — the scene's depth at the fragment (a depth texture read,
    /// `sceneDepth.sample( screenUV )`). A step behind it gathers no light,
    /// so opaque geometry occludes the fog. `NodeMaterial.setupDepth()`
    /// would also write it as the fragment depth, but only under
    /// `depthWrite || depthTest`, both of which a volume turns off.
    pub depth_node: Option<NodeRef>,
}

impl std::fmt::Debug for VolumeNodeMaterial {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VolumeNodeMaterial")
            .field("steps", &self.steps)
            .field("offset_node", &self.offset_node)
            .field("scattering_node", &self.scattering_node.is_some())
            .field(
                "scattering_emissive_node",
                &self.scattering_emissive_node.is_some(),
            )
            .field("depth_node", &self.depth_node)
            .finish()
    }
}

impl Default for VolumeNodeMaterial {
    fn default() -> Self {
        Self::new()
    }
}

impl VolumeNodeMaterial {
    /// `new VolumeNodeMaterial()`: 25 steps and no nodes.
    pub fn new() -> Self {
        Self {
            steps: 25,
            offset_node: None,
            scattering_node: None,
            scattering_emissive_node: None,
            depth_node: None,
        }
    }

    /// The material: `lights = true`, `transparent = true`, `side =
    /// BackSide`, `depthTest = depthWrite = false`, and
    /// `setupLightingModel()` returning a [`VolumetricLightingModel`] over
    /// these fields.
    pub fn material(&self) -> MeshBasicNodeMaterial {
        let model = VolumetricLightingModel {
            steps: self.steps,
            offset_node: self.offset_node.clone(),
            scattering_node: self.scattering_node.clone(),
            scattering_emissive_node: self.scattering_emissive_node.clone(),
            depth_node: self.depth_node.clone(),
        };
        MeshBasicNodeMaterial {
            name: "VolumeNodeMaterial",
            lights: true,
            transparent: true,
            side: Side::Back,
            depth_test: false,
            depth_write: false,
            depth_node: self.depth_node.clone(),
            lighting_model: Some(Rc::new(model)),
            refraction_ratio: 0.0,
            ..MeshBasicNodeMaterial::default()
        }
    }
}

/// `VolumetricLightingModel` — see the module documentation.
#[derive(Clone)]
pub struct VolumetricLightingModel {
    steps: u32,
    offset_node: Option<NodeRef>,
    scattering_node: Option<ScatteringFn>,
    scattering_emissive_node: Option<ScatteringFn>,
    depth_node: Option<NodeRef>,
}

impl std::fmt::Debug for VolumetricLightingModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VolumetricLightingModel")
            .field("steps", &self.steps)
            .finish_non_exhaustive()
    }
}

/// The module-level properties three's model shares between its methods:
/// `scatteringDensity`, `linearDepthRay` and `outgoingRayLight`.
fn scattering_density() -> NodeRef {
    property("scatteringDensity", Type::Vec3)
}

fn linear_depth_ray() -> NodeRef {
    property("linearDepthRay", Type::F32)
}

fn outgoing_ray_light() -> NodeRef {
    property("outgoingRayLight", Type::Vec3)
}

impl VolumetricLightingModel {
    /// `scatteringLight( lightColor, builder )`: the light reaches the
    /// medium at this step only in front of the scene's depth, when there is
    /// one.
    fn scattering_light(
        light_color: NodeRef,
        scene_depth: Option<&NodeRef>,
        out: &mut Vec<NodeRef>,
    ) {
        let add = scattering_density().add_assign(light_color);
        match scene_depth {
            Some(scene_depth) => out.push(if_then(
                scene_depth.greater_than_equal(linear_depth_ray()),
                vec![add],
            )),
            None => out.push(add),
        }
    }

    /// `direct( { lightNode, lightColor }, builder )`: only analytic lights
    /// with a `distance` (point and spot; a directional light has none), the
    /// colour multiplied by the light's shadow once more ("it no should be
    /// necessary if used in the same render pass": the colour already
    /// carries it, so a shadowed volume is darkened by its square).
    fn direct_light(
        kind: LightKind,
        light_color: NodeRef,
        shadow_node: Option<NodeRef>,
        scene_depth: Option<&NodeRef>,
        out: &mut Vec<NodeRef>,
    ) {
        if !matches!(kind, LightKind::Point | LightKind::Spot) {
            return;
        }
        let direct_light = to_var(None, light_color);
        out.push(direct_light.clone());
        if let Some(shadow) = shadow_node {
            out.push(direct_light.mul_assign(shadow));
        }
        Self::scattering_light(direct_light, scene_depth, out);
    }
}

impl VolumetricLightingModel {
    /// `directRectArea( { lightColor, lightPosition, halfWidth, halfHeight },
    /// builder )`: the rectangle's corners in view space (counter-clockwise;
    /// the light shines down its local -z), the light reaching the ray's
    /// point through `LTC_Evaluate_Volume` (no LTC table: the medium scatters
    /// evenly), raised to 1.5. `RectAreaLightNode.setupDirectRectArea()`
    /// hands the model the colour uniform, the light's view position and its
    /// two half extents; a rect area light casts no shadow.
    fn direct_rect_area(
        light: &crate::materials::phong::LightDesc,
        position_view_ray: NodeRef,
        scene_depth: Option<&NodeRef>,
        out: &mut Vec<NodeRef>,
    ) {
        let light_position = light_view_position(light.index);
        let half_width = light_half_width(light.index);
        let half_height = light_half_height(light.index);

        // counterclockwise; light shines in local neg z direction
        let p0 = light_position.add(&half_width).sub(&half_height);
        let p1 = light_position.sub(&half_width).sub(&half_height);
        let p2 = light_position.sub(&half_width).add(&half_height);
        let p3 = light_position.add(&half_width).add(&half_height);

        let direct_light = crate::materials::phong::color_node(light)
            .xyz()
            .mul(ltc_evaluate_volume(position_view_ray, p0, p1, p2, p3))
            .pow(1.5);

        Self::scattering_light(direct_light, scene_depth, out);
    }
}

impl LightingModel for VolumetricLightingModel {
    fn start(&self, builder: &mut LightingBuilder) {
        let start_pos = property("volumeStartPos", Type::Vec3);
        let end_pos = property("volumeEndPos", Type::Vec3);

        // This approach dynamically changes the direction of the ray,
        // prioritizing the ray from the camera to the object if it is inside
        // the mesh, and from the object to the camera if it is far away.
        let is_front_to_back = property("volumeIsFrontToBack", Type::Bool);

        builder.push(if_else(
            camera_position()
                .sub(position_world())
                .length()
                .greater_than(model_radius().mul(2.0)),
            vec![
                start_pos.assign(camera_position()),
                end_pos.assign(position_world()),
                is_front_to_back.assign(boolean(true)),
            ],
            vec![
                start_pos.assign(position_world()),
                end_pos.assign(camera_position()),
                is_front_to_back.assign(boolean(false)),
            ],
        ));

        let view_vector = end_pos.sub(&start_pos);

        let steps = uniform_value(Type::I32, vec![f64::from(self.steps)]);
        let step_size = to_var(None, view_vector.clone().length().div(steps.to(Type::F32)));
        builder.push(step_size.clone());

        let ray_dir = to_var(None, view_vector.normalize());
        builder.push(ray_dir.clone());

        let dist_travelled = to_var(None, float(0.0));
        builder.push(dist_travelled.clone());
        let transmittance = to_var(None, vec3(1.0, 1.0, 1.0));
        builder.push(transmittance.clone());

        if let Some(offset) = &self.offset_node {
            // reduce banding
            builder.push(dist_travelled.add_assign(to_float(offset.clone()).mul(&step_size)));
        }

        let lights = builder.lights().to_vec();

        let body = loop_n("i", steps, |_| {
            let mut body = Vec::new();

            let position_ray = start_pos.add(ray_dir.mul(&dist_travelled));
            let position_view_ray = camera_view_matrix()
                .mul(vec4_join(vec![position_ray.clone(), float(1.0)]))
                .xyz();

            let scene_depth = self.depth_node.as_ref().map(|depth| {
                body.push(
                    linear_depth_ray().assign(linear_depth_of(view_z_to_perspective_depth(
                        position_view_ray.z(),
                        camera_near(),
                        camera_far(),
                    ))),
                );
                let scene_depth = to_var(None, linear_depth_of(depth.clone()));
                body.push(scene_depth.clone());
                scene_depth
            });

            body.push(scattering_density().assign(vec3(0.0, 0.0, 0.0)));

            let scattering = self.scattering_node.as_ref().map(|f| f(&position_ray));
            let scattering_emissive = self
                .scattering_emissive_node
                .as_ref()
                .map(|f| f(&position_ray));

            // `super.start( builder )` — the lights, built with the ray's
            // point as `positionView`, as the context's `positionWorld` and
            // as the shadow's position.
            with_ray_position(position_view_ray.clone(), position_ray.clone(), || {
                for light in &lights {
                    if light.kind == LightKind::RectArea {
                        Self::direct_rect_area(
                            light,
                            position_view_ray.clone(),
                            scene_depth.as_ref(),
                            &mut body,
                        );
                        continue;
                    }
                    let Some((_, light_color, shadow_node)) =
                        crate::materials::phong::setup_light_with_shadow(
                            light,
                            Some(&position_ray),
                            &mut body,
                        )
                    else {
                        continue;
                    };
                    Self::direct_light(
                        light.kind,
                        light_color,
                        shadow_node,
                        scene_depth.as_ref(),
                        &mut body,
                    );
                }
            });

            if let Some(scattering) = scattering {
                body.push(scattering_density().mul_assign(scattering));
            }

            let step_light = to_var(None, scattering_density().mul(0.01));
            body.push(step_light.clone());

            if let Some(emissive) = scattering_emissive {
                body.push(step_light.add_assign(emissive.mul(0.01)));
            }

            // beer's law
            let falloff = exp(scattering_density().mul(0.01).negate().mul(&step_size));

            body.push(if_else(
                is_front_to_back.clone(),
                vec![
                    outgoing_ray_light().add_assign(step_light.mul(&transmittance).mul(&step_size))
                ],
                vec![outgoing_ray_light().assign(
                    outgoing_ray_light()
                        .mul(falloff.clone())
                        .add(step_light.mul(&step_size)),
                )],
            ));

            body.push(transmittance.mul_assign(falloff));

            // move along the ray
            body.push(dist_travelled.add_assign(&step_size));

            body
        });
        builder.push(body);
    }

    /// Unused: [`start`](LightingModel::start) builds the lights itself,
    /// inside the loop. Three's `direct()` is
    /// [`VolumetricLightingModel::direct_light`].
    fn direct(&self, _data: &DirectLightData, _builder: &mut LightingBuilder) {}

    fn finish(&self, builder: &mut LightingBuilder) {
        builder.push(outgoing_light().assign(outgoing_ray_light()));
    }
}

/// `float( node )`: a vector's first component, as three's `OperatorNode`
/// narrows `vec4 * float` added to a `float` var (`bayer16()` is a `vec4`).
fn to_float(node: NodeRef) -> NodeRef {
    match node.ty() {
        Type::F32 => node,
        Type::Vec2 | Type::Vec3 | Type::Vec4 => node.x(),
        _ => node.to(Type::F32),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::phong::LightDesc;
    use crate::materials::{setup, SetupContext};
    use crate::nodes::NodeBuilder;

    fn light(kind: LightKind) -> LightDesc {
        LightDesc {
            index: 0,
            kind,
            shadow_map: None,
            map: None,
            ies_map: None,
            color_node: None,
            projected_color: None,
            projector: false,
        }
    }

    fn fragment(volume: &VolumeNodeMaterial, kind: LightKind) -> String {
        let ctx = SetupContext {
            lights: vec![light(kind)],
            ..SetupContext::default()
        };
        NodeBuilder::new()
            .build(&setup(&volume.material(), &ctx, None))
            .fragment_wgsl
    }

    /// The loop body of `wgsl`: the lines between the `for` and the
    /// `outgoingLight` assignments after it.
    fn loop_body(wgsl: &str) -> String {
        let start = wgsl
            .find("for ( var i : i32 = 0; i < ")
            .unwrap_or_else(|| panic!("no loop: {wgsl}"));
        let end = wgsl[start..]
            .find("outgoingLight = ")
            .unwrap_or_else(|| panic!("no outgoingLight: {wgsl}"));
        wgsl[start..start + end].to_owned()
    }

    /// `VolumetricLightingModel.start()`: one `Loop( steps )` whose bound is
    /// the `steps` uniform (an `i32`, not unrolled), the spot light built
    /// inside it (its cone's `smoothstep` reads the ray's point), Beer's-law
    /// `exp` falloff, and `outgoingLight` taken from the ray's light last.
    #[test]
    fn a_spot_light_is_gathered_inside_the_ray_march() {
        let wgsl = fragment(&VolumeNodeMaterial::new(), LightKind::Spot);
        let body = loop_body(&wgsl);
        assert!(
            body.starts_with("for ( var i : i32 = 0; i < object.nodeUniform"),
            "{wgsl}"
        );
        assert!(body.contains("smoothstep("), "{wgsl}");
        assert!(
            body.contains("render.cameraViewMatrix * vec4<f32>("),
            "{wgsl}"
        );
        assert_eq!(body.matches("exp(").count(), 2, "{wgsl}");
        assert_eq!(wgsl.matches("for ( var i").count(), 1, "{wgsl}");
        let last = wgsl.rfind("outgoingLight = ").expect("outgoingLight");
        assert!(
            wgsl[last..].starts_with("outgoingLight = outgoingRayLight;"),
            "{wgsl}"
        );
    }

    /// `directRectArea()` (TRS37, `webgpu_volume_lighting_rectarea`): a rect
    /// area light reaches the ray's point through `LTC_Evaluate_Volume`,
    /// called inside the loop with the ray's view position, and the result
    /// is raised to 1.5 before it scatters.
    #[test]
    fn a_rect_area_light_is_gathered_inside_the_ray_march() {
        let wgsl = fragment(&VolumeNodeMaterial::new(), LightKind::RectArea);
        let body = loop_body(&wgsl);
        assert!(body.contains("LTC_Evaluate_Volume( "), "{wgsl}");
        assert!(body.contains("pow("), "{wgsl}");
        assert!(
            wgsl.contains("fn LTC_Evaluate_Volume ( P : vec3<f32>"),
            "{wgsl}"
        );
    }

    /// `direct()` returns early for a light with no `distance`: a
    /// directional light adds nothing to the medium, so its loop never reads
    /// a light direction.
    #[test]
    fn a_directional_light_scatters_nothing() {
        let wgsl = fragment(&VolumeNodeMaterial::new(), LightKind::Directional);
        let body = loop_body(&wgsl);
        assert!(!body.contains("smoothstep("), "{wgsl}");
        assert!(!body.contains("dot( normalize("), "{wgsl}");
    }

    /// A spot light's `map` is projected from the ray's point, not from the
    /// fragment: three's `start()` sets `builder.context.positionWorld =
    /// positionRay` before it builds the lights, and
    /// `SpotLightNode.getLightCoord()` reads that. Built from the fragment's
    /// `v_positionWorld`, every step of a ray would read the one texel where
    /// the box's back face is, and `webgpu_volume_lighting`'s shafts would
    /// lose the projected image.
    #[test]
    fn a_spot_light_map_is_projected_from_the_ray() {
        let mut spot = light(LightKind::Spot);
        spot.map = Some(crate::textures::Texture::new(1, 1, Some(vec![255; 4])));
        let ctx = SetupContext {
            lights: vec![spot],
            ..SetupContext::default()
        };
        let wgsl = NodeBuilder::new()
            .build(&setup(&VolumeNodeMaterial::new().material(), &ctx, None))
            .fragment_wgsl;
        let body = loop_body(&wgsl);
        assert!(body.contains("textureSample"), "{wgsl}");
        assert!(!body.contains("v_positionWorld"), "{wgsl}");
    }

    /// A depth node makes each step compare the scene's linear depth with
    /// the ray's: the light is gathered only under an `if`.
    #[test]
    fn a_depth_node_occludes_the_light() {
        let mut volume = VolumeNodeMaterial::new();
        let plain = loop_body(&fragment(&volume, LightKind::Point));
        volume.depth_node = Some(float(0.5));
        let wgsl = fragment(&volume, LightKind::Point);
        let occluded = loop_body(&wgsl);
        assert!(
            occluded.matches("if ( ").count() > plain.matches("if ( ").count(),
            "{wgsl}"
        );
        assert!(occluded.contains(">= "), "{wgsl}");
    }
}
