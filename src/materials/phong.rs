//! Port of `three.js/src/nodes/functions/BSDF/BRDF_Lambert.js`,
//! `BRDF_BlinnPhong.js`, `F_Schlick.js`, `D_BlinnPhong.js` and
//! `PhongLightingModel.js`, plus the `LightsNode` per-light loop body for a
//! `PointLight`.
//!
//! Every statement here is read off the dump of `webgpu_lights_phong`'s three
//! Phong programs (`docs/rung5-progress.md` §4 quotes the WGSL); the node graph
//! below is arranged to emit exactly that.

#![allow(dead_code)] // wired into `setup()` by the next step of rung 5

use crate::lights::{
    point_shadow, point_shadow_filtered, LightKind, ShadowFilter, ShadowFilterInputs,
    ShadowFilterMap,
};
use crate::nodes::tsl::*;
use crate::nodes::{NodeRef, Type};
use crate::textures::{CubeDepthTexture, DepthTexture};

/// `1 / π` — three.js' `RECIPROCAL_PI`, which prints as
/// `0.3183098861837907` in the dumps.
pub(crate) const RECIPROCAL_PI: f64 = std::f64::consts::FRAC_1_PI;

/// `getDistanceAttenuation( lightDistance, cutoffDistance, decayExponent )` —
/// the whole thing, including the `if ( cutoffDistance > 0.0 ) { … } else { … }`
/// over a shared temp that the dump shows. `cutoffDistance` is a uniform, so the
/// branch stays in the shader; `Node::Select` already lowers to exactly that
/// shape (`builder.rs`' `Node::Select` arm), so no new node variant is needed.
pub fn distance_attenuation(
    light_distance: NodeRef,
    cutoff_distance: NodeRef,
    decay: NodeRef,
) -> NodeRef {
    cutoff_distance.greater_than(0.0).select(
        distance_attenuation_with_cutoff(
            light_distance.clone(),
            cutoff_distance.clone(),
            decay.clone(),
        ),
        distance_attenuation_no_cutoff(light_distance, decay),
    )
}

/// The `cutoffDistance > 0` branch: inverse-square falloff times the smooth
/// window `clamp( 1 - ( d / cutoff )^4, 0, 1 )^2`.
pub(crate) fn distance_attenuation_with_cutoff(
    light_distance: NodeRef,
    cutoff_distance: NodeRef,
    decay: NodeRef,
) -> NodeRef {
    let t = light_distance.clone().div(cutoff_distance);
    let f = float(1.0)
        .sub(t.clone().mul(t.clone()).mul(t.clone()).mul(t))
        .clamp(0.0, 1.0);
    float(1.0)
        .div(max(light_distance.pow(decay), float(0.01)))
        .mul(f.clone().mul(f))
}

/// `getDistanceAttenuation` with `cutoffDistance == 0`.
pub(crate) fn distance_attenuation_no_cutoff(light_distance: NodeRef, decay: NodeRef) -> NodeRef {
    float(1.0).div(max(light_distance.pow(decay), float(0.01)))
}

/// `BRDF_Lambert( { diffuseColor } )` — `RECIPROCAL_PI * diffuseColor`.
pub fn brdf_lambert(diffuse: NodeRef) -> NodeRef {
    diffuse.mul(RECIPROCAL_PI)
}

/// `F_Schlick( { f0, f90, dotVH } )` with three.js' `exp2` approximation of
/// `pow( 1 - dotVH, 5 )`.
pub fn f_schlick(f0: NodeRef, f90: NodeRef, dot_vh: NodeRef) -> NodeRef {
    let fresnel = exp2(dot_vh.clone().mul(-5.55473).sub(6.98316).mul(dot_vh));
    f0.mul(float(1.0).sub(fresnel.clone()))
        .add(f90.mul(fresnel))
}

/// `D_BlinnPhong( { shininess, dotNH } )` —
/// `RECIPROCAL_PI * ( shininess * 0.5 + 1.0 ) * pow( dotNH, shininess )`.
pub(crate) fn d_blinn_phong(shininess_value: NodeRef, dot_nh: NodeRef) -> NodeRef {
    shininess_value
        .clone()
        .mul(0.5)
        .add(1.0)
        .mul(RECIPROCAL_PI)
        .mul(dot_nh.pow(shininess_value))
}

/// `BRDF_BlinnPhong( { lightDirection, specularColor, shininess } )`.
pub(crate) fn brdf_blinn_phong(light_direction: NodeRef) -> NodeRef {
    let half_dir = light_direction.add(position_view_direction()).normalize();
    let dot_nh = normal_view().dot(half_dir.clone()).clamp(0.0, 1.0);
    let dot_vh = position_view_direction().dot(half_dir).clamp(0.0, 1.0);

    let f = f_schlick(specular_color(), float(1.0), dot_vh);
    // `G_BlinnPhong_Implicit()` is the constant 0.25.
    f.mul(0.25).mul(d_blinn_phong(shininess(), dot_nh))
}

/// One light's shadow as the material setup sees it: `ShadowNode`'s 2-D
/// depth texture for a spot or directional light, `PointShadowNode`'s cube
/// for a point light — each read through the filter
/// `renderer.shadowMap.type` (or the light's `shadow.filterNode`) picks — or
/// the light's own `shadow.shadowNode`.
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum ShadowMap {
    /// A planar depth map through `PCFShadowFilter` — the default type.
    Planar(DepthTexture),
    /// A cube depth map through `PointShadowFilter` — the default type.
    Cube(CubeDepthTexture),
    /// Any map through any filter: `BasicShadowMap`, `VSMShadowMap` (whose
    /// map is the `VSMHorizontal` moments) or `shadow.filterNode`.
    Filtered {
        map: ShadowFilterMap,
        filter: ShadowFilter,
    },
    /// `light.shadow.shadowNode` — `AnalyticLightNode.setupShadow()` uses
    /// it as the shadow factor in place of a `ShadowNode`, so no shadow
    /// position is assigned and no map is rendered.
    Node(NodeRef),
    /// `renderer.shadowMap.transmitted`: a spot or directional light's
    /// depth map (`Planar` or a non-cube `Filtered`) plus the colour target
    /// the shadow pass wrote each caster's `castShadowNode` into, which
    /// tints the shadow (`ShadowNode.setupShadow()`'s `shadowColor` branch).
    Transmitted {
        map: Box<ShadowMap>,
        color: crate::textures::Texture,
    },
    /// `builtinShadowContext( shadow, light )` on the pass drawing the
    /// receiver, for this light: `getShadow` returns `shadowColorNode.mul(
    /// shadow )`, so the light's colour is multiplied by `map`'s factor and
    /// then by `shadow`. The renderer wraps only a light's own map in it,
    /// never another `Context`.
    Context {
        map: Box<ShadowMap>,
        shadow: NodeRef,
    },
    /// A `SunLight`'s cascaded atlas (`SunShadowNode`): `cascades` tiles of
    /// one depth map, each read through the filter at its own matrix and
    /// picked by the fragment's view depth. Never `Transmitted`: the sun's
    /// `setupShadow()` has no colour branch.
    Cascaded {
        map: ShadowFilterMap,
        filter: ShadowFilter,
        cascades: usize,
    },
    /// A `CSMShadowNode`'s cascades: one map per cascade (each rendered by
    /// its own `ShadowNode`), read through the same filter, the cascade
    /// picked — or, with `fade`, blended — by the fragment's linear view
    /// depth. Never `Transmitted`: the port draws the cascades' depth only.
    Csm {
        maps: Vec<ShadowFilterMap>,
        filter: ShadowFilter,
        fade: bool,
    },
    /// A `TileShadowNode`'s tiles: one layer of an array depth map per
    /// tile (each rendered by its own `ShadowNode`), read through the same
    /// filter, the smallest of the tiles' factors taken. Never
    /// `Transmitted`: the port draws the tiles' depth only.
    Tile {
        map: ShadowFilterMap,
        filter: ShadowFilter,
        tiles: usize,
    },
}

/// By identity, as a texture contributes its `uuid` to `Node.getCacheKey()`:
/// the map's kind and which map it is are what the program depends on.
impl std::hash::Hash for ShadowMap {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            ShadowMap::Planar(texture) => texture.id().hash(state),
            ShadowMap::Cube(texture) => texture.id().hash(state),
            ShadowMap::Filtered { map, filter } => {
                map.hash(state);
                filter.hash(state);
            }
            ShadowMap::Node(node) => node.key().hash(state),
            ShadowMap::Transmitted { map, color } => {
                map.hash(state);
                color.id().hash(state);
            }
            ShadowMap::Context { map, shadow } => {
                map.hash(state);
                shadow.key().hash(state);
            }
            ShadowMap::Cascaded {
                map,
                filter,
                cascades,
            } => {
                map.hash(state);
                filter.hash(state);
                cascades.hash(state);
            }
            ShadowMap::Csm { maps, filter, fade } => {
                maps.hash(state);
                filter.hash(state);
                fade.hash(state);
            }
            ShadowMap::Tile { map, filter, tiles } => {
                map.hash(state);
                filter.hash(state);
                tiles.hash(state);
            }
        }
    }
}

/// One entry of `LightsNode`'s light list, as the material setup sees it.
///
/// `Hash` is the light's share of the render object's dynamic cache key
/// (`RenderObject.getDynamicCacheKey()` → `lightsNode.getCacheKey()`).
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct LightDesc {
    /// The light's index in the renderer's light list, which is what every
    /// `UniformSource::Light*` / `Shadow*` variant keys on.
    pub index: usize,
    pub kind: LightKind,
    /// `light.castShadow && object.receiveShadow && renderer.shadowMap.enabled`
    /// — the shadow map, read with `textureSampleCompare`.
    pub shadow_map: Option<ShadowMap>,
    /// `SpotLight.map` — the texture `SpotLightNode.setupDirect()` projects
    /// through the light's shadow matrix. `None` on every other kind.
    pub map: Option<crate::textures::Texture>,
    /// `IESSpotLight.iesMap`, which `IESSpotLightNode.getSpotAttenuation()`
    /// reads in place of the cone. `None` on every other kind.
    pub ies_map: Option<crate::textures::Texture>,
    /// `light.colorNode`, which `AnalyticLightNode` takes in place of its
    /// colour uniform (see [`LightObject::color_node`]). `None` on every
    /// light without one, and on every `Spot`.
    ///
    /// [`LightObject::color_node`]: crate::lights::LightObject::color_node
    pub color_node: Option<NodeRef>,
    /// A spot light's [`LightObject::projected_color`], which
    /// `SpotLightNode.setupDirect()` calls with the light's projected
    /// coordinate. `None` on every other kind.
    ///
    /// [`LightObject::projected_color`]: crate::lights::LightObject::projected_color
    pub projected_color: Option<crate::lights::ProjectedColor>,
    /// A `ProjectorLight` ([`LightObject::projector`]): `ProjectorLightNode`'s
    /// box attenuation in place of the cone's.
    ///
    /// [`LightObject::projector`]: crate::lights::LightObject::projector
    pub projector: bool,
}

/// By identity for the map, as a texture contributes its `uuid` to
/// `Node.getCacheKey()`.
impl std::hash::Hash for LightDesc {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.index.hash(state);
        self.kind.hash(state);
        self.shadow_map.hash(state);
        self.map
            .as_ref()
            .map(crate::textures::Texture::id)
            .hash(state);
        self.ies_map
            .as_ref()
            .map(crate::textures::Texture::id)
            .hash(state);
        self.color_node.as_ref().map(NodeRef::key).hash(state);
        self.projected_color
            .as_ref()
            .map(crate::lights::ProjectedColor::key)
            .hash(state);
        self.projector.hash(state);
    }
}

/// `ShadowBaseNode.setupShadowPosition()` (a statement, pushed here) followed
/// by the shadow node itself — `ShadowNode` or `PointShadowNode` by map.
pub(crate) fn shadow_node(
    index: usize,
    map: &ShadowMap,
    received_shadow_position: Option<&NodeRef>,
    out: &mut Vec<NodeRef>,
) -> NodeRef {
    if let ShadowMap::Node(node) = map {
        return node.clone();
    }
    let position = match received_shadow_position {
        Some(node) => node.clone(),
        None => position_world(),
    };
    out.push(shadow_position_world().assign(position));
    match map {
        ShadowMap::Planar(map) => shadow_factor(index, map),
        ShadowMap::Cube(map) => point_shadow(index, map),
        ShadowMap::Filtered {
            map: ShadowFilterMap::Cube(map),
            filter,
        } => point_shadow_filtered(index, map, filter),
        ShadowMap::Filtered { map, filter } => shadow_factor_filtered(index, map, filter),
        ShadowMap::Cascaded {
            map,
            filter,
            cascades,
        } => crate::lights::sun_shadow_factor(index, map, filter, *cascades, out),
        ShadowMap::Csm { maps, filter, fade } => {
            crate::lights::csm_shadow_factor(index, maps, filter, *fade, out)
        }
        ShadowMap::Tile { map, filter, tiles } => {
            crate::lights::tile_shadow_factor(index, map, filter, *tiles, out)
        }
        ShadowMap::Transmitted { map, color } => match &**map {
            ShadowMap::Planar(depth) => shadow_factor_transmitted(
                index,
                &ShadowFilterMap::Depth(depth.clone()),
                &ShadowFilter::Pcf,
                Some(color),
            ),
            ShadowMap::Filtered { map, filter } if !matches!(map, ShadowFilterMap::Cube(_)) => {
                shadow_factor_transmitted(index, map, filter, Some(color))
            }
            _ => unreachable!("three-rs: only a planar shadow map carries a colour target"),
        },
        ShadowMap::Node(_) => unreachable!("three-rs: returned above"),
        ShadowMap::Context { .. } => {
            unreachable!("three-rs: `setup_light` unwraps the shadow context")
        }
    }
}

/// `LightsNode.setupLightsNode()`'s per-light half that every lighting model
/// shares: an ambient, hemisphere or probe light adds straight to
/// `irradiance` and yields nothing; an analytic light yields `LightNode.setup()`'s
/// `( lightDirection, lightColor )` pair — shadow factor included — for the
/// model's `direct()`.
pub(crate) fn setup_light(
    light: &LightDesc,
    received_shadow_position: Option<&NodeRef>,
    out: &mut Vec<NodeRef>,
) -> Option<(NodeRef, NodeRef)> {
    setup_light_with_shadow(light, received_shadow_position, out)
        .map(|(light_direction, light_color, _)| (light_direction, light_color))
}

/// [`setup_light`], also handing back the light's `shadowNode` — the shadow
/// factor `AnalyticLightNode.setupShadow()` multiplied the colour by, `None`
/// for a light without a shadow on this receiver — which is what
/// `ShadowMaskModel.direct()` reads off the `lightNode`.
pub(crate) fn setup_light_with_shadow(
    light: &LightDesc,
    received_shadow_position: Option<&NodeRef>,
    out: &mut Vec<NodeRef>,
) -> Option<(NodeRef, NodeRef, Option<NodeRef>)> {
    let index = light.index;

    match light.kind {
        // `AmbientLightNode.setup()` — `irradiance += lightColor`.
        LightKind::Ambient => {
            out.push(irradiance().assign(irradiance().add(color_node(light))));
            return None;
        }
        // `HemisphereLightNode.setup()`: a sky/ground mix by the world
        // normal's hemisphere weight.
        LightKind::Hemisphere => {
            let light_direction = light_world_position(index).normalize();
            let dot_nl = normal_world().dot(light_direction);
            let hemi_diffuse_weight = dot_nl.mul(0.5).add(0.5);
            let value = mix(
                light_ground_color(index),
                color_node(light),
                hemi_diffuse_weight,
            );
            out.push(irradiance().assign(irradiance().add(value)));
            return None;
        }
        // `LightProbeNode.setup()` — `irradiance += getShIrradianceAt(
        // normalWorld, lightProbe )`, the coefficients already scaled by the
        // intensity on the CPU.
        LightKind::Probe => {
            let value = get_sh_irradiance_at(normal_world(), &light_probe_sh(index));
            out.push(irradiance().assign(irradiance().add(value)));
            return None;
        }
        // `LightProbeGridNode.setup()` — `builder.context.irradiance.addAssign(
        // irradiance )`, the grid's trilinear SH read (built by the grid,
        // carried as the light's node); nothing before the first bake.
        LightKind::ProbeGrid => {
            if let Some(value) = &light.color_node {
                out.push(irradiance().assign(irradiance().add(value.clone())));
            }
            return None;
        }
        // `RectAreaLightNode` has no `setupDirect()`: its data goes to the
        // model's `directRectArea()`, which only the physical model
        // implements (`physical::direct_light`); every other model's is the
        // base class's empty one.
        LightKind::RectArea => return None,
        _ => {}
    }

    // `AnalyticLightNode.setupShadow()`'s `colorNode = colorNode.mul( shadow )`
    // — before the light's own attenuation.
    let mut color = color_node(light);
    let mut light_shadow = None;
    let mut context_shadow = None;
    if let Some(map) = &light.shadow_map {
        let (map, context) = match map {
            ShadowMap::Context { map, shadow } => (&**map, Some(shadow)),
            map => (map, None),
        };
        let shadow = shadow_node(index, map, received_shadow_position, out);
        color = color.mul(shadow.clone());
        light_shadow = Some(shadow);
        // `builder.context.getShadow( this, builder )` —
        // `builtinShadowContext`'s `shadowColorNode.mul( shadowNode )`.
        if let Some(shadow) = context {
            color = color.mul(shadow.clone());
            context_shadow = Some(shadow.clone());
        }
    }

    let (light_direction, light_color) = match light.kind {
        LightKind::Ambient
        | LightKind::Hemisphere
        | LightKind::Probe
        | LightKind::ProbeGrid
        | LightKind::RectArea => {
            unreachable!("three-rs: the irradiance-only and rect area lights return above")
        }
        LightKind::Point => {
            let l_vector = light_view_position(index).sub(position_view());
            let attenuation = distance_attenuation(
                length(l_vector.clone()),
                light_cutoff_distance(index),
                light_decay(index),
            );
            (l_vector.normalize(), color.mul(attenuation))
        }
        LightKind::Spot => {
            let l_vector = light_view_position(index).sub(position_view());
            let light_direction = l_vector.clone().normalize();
            let angle_cos = light_direction.clone().dot(light_target_direction(index));
            let spot_attenuation = match &light.ies_map {
                _ if light.projector => projector_spot_attenuation(index),
                Some(ies_map) => ies_spot_attenuation(index, ies_map, angle_cos),
                None => smoothstep(light_cone_cos(index), light_penumbra_cos(index), angle_cos),
            };
            let attenuation = distance_attenuation(
                length(l_vector),
                light_cutoff_distance(index),
                light_decay(index),
            );
            let mut light_color = color.mul(spot_attenuation.clone()).mul(attenuation.clone());
            // `light.colorNode( lightCoord )`, else `texture( light.map,
            // lightCoord.xy )`, along `lightProjectionUV( light,
            // builder.context.positionWorld )` (the ray's point inside a
            // volume's march), multiplying the colour where the coordinate is
            // inside the light's frustum. Three multiplies the `vec3` colour
            // by a `vec4` texel, which widens it; the port takes the texel's
            // `.rgb`, the same three channels.
            let projected = if let Some(projected_color) = &light.projected_color {
                let light_coord = light_projection_uv(index, context_position_world());
                Some((light_coord.clone(), projected_color.call(light_coord)))
            } else {
                light.map.as_ref().map(|map| {
                    let light_coord = light_projection_uv(index, context_position_world());
                    let texel = texture_uv(map, light_coord.xy());
                    (light_coord, texel)
                })
            };
            if let Some((light_coord, projected)) = projected {
                let projected = if projected.ty() == Type::Vec4 {
                    projected.rgb()
                } else {
                    projected
                };
                let in_spot_light_map = all(light_coord.mul(2.0).sub(1.0).abs().less_than(1.0));
                // Three builds the shadow inside the select's first arm, the
                // first to read it, and its builder keeps the shadow's var
                // for the second: outside the map's frustum the shadow is
                // whatever the var last held, the previous step inside the
                // frustum in a volume's ray march (`webgpu_volume_lighting`,
                // where the fog at the light's apex, nearer than the shadow
                // camera's near plane, is dark in three) and else the var's
                // zero. The port holds the shadow in a private var (zero at
                // the start of each invocation, as three's function var is)
                // assigned only inside the frustum, read by both arms and by
                // the volume's own multiply (TRS37).
                if let Some(shadow) = light_shadow.take() {
                    let held = property(held_shadow_name(index), Type::F32);
                    out.push(if_then(
                        in_spot_light_map.clone(),
                        vec![held.assign(shadow)],
                    ));
                    let mut held_color = color_node(light).mul(held.clone());
                    if let Some(context) = &context_shadow {
                        held_color = held_color.mul(context.clone());
                    }
                    light_color = held_color.mul(spot_attenuation).mul(attenuation);
                    light_shadow = Some(held);
                }
                light_color = in_spot_light_map.select(light_color.mul(projected), light_color);
            }
            (light_direction, light_color)
        }
        LightKind::Directional => (light_target_direction(index), color),
    };
    Some((light_direction, light_color, light_shadow))
}

/// The private var a projecting spot light holds its shadow in
/// ([`setup_light_with_shadow`]), one per light index, named once.
fn held_shadow_name(index: usize) -> &'static str {
    thread_local! {
        static NAMES: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    NAMES.with(|names| {
        let mut names = names.borrow_mut();
        while names.len() <= index {
            let name = format!("spotLightShadow{}", names.len());
            names.push(Box::leak(name.into_boxed_str()));
        }
        names[index]
    })
}

/// `AnalyticLightNode`'s `this.colorNode = ( light && light.colorNode ) ||
/// uniform( this.color )`: the light's own node, or the render-group colour
/// uniform (`color * intensity`).
pub(crate) fn color_node(light: &LightDesc) -> NodeRef {
    light
        .color_node
        .clone()
        .unwrap_or_else(|| light_color_intensity(light.index))
}

/// `ProjectorLightNode.getSpotAttenuation( builder )`: the fragment through
/// the light's shadow matrix (`builder.context.positionWorld ||
/// positionWorld`), and, in front of the light only (`w > 0`), one minus the
/// signed distance to the frustum's `[ 0, 1 ]` box (`sdBox`), sharpened by
/// the penumbra: `saturate( boxDist * -2 * -1 / ( 1 - acos( penumbraCos ) -
/// 1 ) )`. Three assigns it to a variable inside an `If`; the port selects,
/// which is the same value.
fn projector_spot_attenuation(index: usize) -> NodeRef {
    let spot_light_coord =
        shadow_matrix(index).mul(vec4_join(vec![context_position_world(), float(1.0)]));
    let projection_uv = spot_light_coord.xyz().div(spot_light_coord.w());
    let box_dist = sd_box(projection_uv.xy().sub(vec2(0.5, 0.5)), vec2(0.5, 0.5));
    let angle_factor = float(-1.0).div(float(1.0).sub(light_penumbra_cos(index).acos()).sub(1.0));
    let attenuation = box_dist.mul(-2.0).mul(angle_factor).saturate();
    spot_light_coord
        .w()
        .greater_than(0.0)
        .select(attenuation, float(0.0))
}

/// `sdBox( p, b )` — `ProjectorLightNode.js`: the signed distance from `p` to
/// the box of half-extents `b` round the origin.
fn sd_box(p: NodeRef, b: NodeRef) -> NodeRef {
    let d = p.abs().sub(b);
    length(d.max(0.0)).add(d.x().max(d.y()).min(0.0))
}

/// `IESSpotLightNode.getSpotAttenuation( builder, angleCosine )` with an
/// `iesMap`: the profile sampled at level 0 by the tilt off the light's axis
/// (`acos( angleCosine )` over `[ 0, π ]`, inset half a texel at each end) and
/// the twist round it (`atan( lightCoord.y, lightCoord.x )` over `[ -π, π ]`,
/// offset half a texel), `lightCoord` being `lightProjectionUV()` minus 0.5.
fn ies_spot_attenuation(
    index: usize,
    ies_map: &crate::textures::Texture,
    angle_cos: NodeRef,
) -> NodeRef {
    // the light space coordinate used for projected maps, centered on the
    // forward axis twist calculation
    let light_coord = light_projection_uv(index, context_position_world()).sub(0.5);

    // get the width of half a texel in uv
    let size = texture_size(TextureSource::Texture2D(ies_map.clone()), int(0));
    let texel_inset = float(0.5).div(size.to_vec2());

    // the twist angle around the light's forward axis, mapping from [0, 359]deg
    // texels offset by half a texel so we start at the center of the first texel
    let pi = std::f64::consts::PI;
    let twist_angle =
        remap(light_coord.y().atan2(light_coord.x()), -pi, pi, 0.0, 1.0).add(texel_inset.y());

    // the tilt angle off the forward axis spanning from [0, 180]deg, inset by
    // half a texel on each side so we're clamping to the center of the extreme
    // texels
    let tilt_angle = remap(
        acos(angle_cos),
        0.0,
        pi,
        texel_inset.x(),
        float(1.0).sub(texel_inset.x()),
    );

    texture_level(
        ies_map,
        vec2_join(vec![tilt_angle, twist_angle]),
        float(0.0),
    )
    .x()
}

/// `ShadowNode.setupShadowCoord()` + `setupShadowFilter()` + the
/// `mix( 1, shadow, intensity )` of `setupShadow()`, for the light at `index`.
///
/// `shadowPositionWorld` must already have been assigned — that is
/// `ShadowBaseNode.setupShadowPosition()`, which the caller pushes because it is
/// a statement rather than an expression.
pub(crate) fn shadow_factor(index: usize, map: &DepthTexture) -> NodeRef {
    shadow_factor_filtered(
        index,
        &ShadowFilterMap::Depth(map.clone()),
        &ShadowFilter::Pcf,
    )
}

/// [`shadow_factor`] through a given filter and the texture it reads.
pub(crate) fn shadow_factor_filtered(
    index: usize,
    map: &ShadowFilterMap,
    filter: &ShadowFilter,
) -> NodeRef {
    shadow_factor_transmitted(index, map, filter, None)
}

/// [`shadow_factor_filtered`], and with `color` — the shadow pass's colour
/// target under `renderer.shadowMap.transmitted` — tinted by what the casters
/// wrote there:
///
/// ```js
/// shadowColor = texture( shadowMap.texture, shadowCoord );
/// shadowOutput = mix( 1, shadowNode.rgb.mix( shadowColor, 1 ), shadowIntensity.mul( shadowColor.a ) ).toVar();
/// ```
///
/// Where nothing was cast the target keeps its `( 0, 0, 0, 0 )` clear, so
/// the alpha zeroes the weight and the light is untouched; where a caster is
/// the nearest surface the depth test passes and the inner mix is 1.
///
/// **Divergence** (`docs/nodes.md` §43): the output is a `vec4` in three, and
/// `lightColor.mul( shadow )` then widens the whole direct term to `vec4`
/// (`vec4( lightColor, 1 ) * shadow`, and `( vec4( directDiffuse, 1 ) + … ).xyz`
/// in the dump). The port takes the `.xyz` here, so the light colour stays a
/// `vec3`; the three channels are the same numbers.
pub(crate) fn shadow_factor_transmitted(
    index: usize,
    map: &ShadowFilterMap,
    filter: &ShadowFilter,
    color: Option<&crate::textures::Texture>,
) -> NodeRef {
    // `shadowPosition = shadowMatrix * vec4( shadowPositionWorld +
    // normalWorld * normalBias, 1 )`.
    let position = shadow_matrix(index).mul(vec4_join(vec![
        shadow_position_world().add(normal_world().mul(shadow_normal_bias(index))),
        float(1.0),
    ]));

    let coord = shadow_coord(index, position);
    let shadow = shadow_filter_test(index, map, filter, coord.clone());

    match color {
        None => mix(float(1.0), shadow, shadow_intensity(index)),
        Some(color) => {
            let shadow_color = texture_uv(color, coord.xy());
            let tinted = mix(
                shadow_color.clone(),
                vec4(1.0, 1.0, 1.0, 1.0),
                shadow.to(Type::Vec4),
            );
            mix(
                vec4(1.0, 1.0, 1.0, 1.0),
                tinted,
                shadow_intensity(index).mul(shadow_color.w()),
            )
            .xyz()
        }
    }
}

/// `ShadowNode.setupShadowCoord( builder, shadowPosition )`: the perspective
/// divide, then the Y flip WebGPU needs and `bias` added to the depth. Every
/// camera takes this branch — `logarithmicDepthBuffer` is off.
pub(crate) fn shadow_coord(index: usize, position: NodeRef) -> NodeRef {
    let divided = position.clone().xyz().div(position.w());
    vec3_join(vec![
        divided.clone().x(),
        float(1.0).sub(divided.clone().y()),
        divided.z().add(shadow_bias(index)),
    ])
}

/// `ShadowNode.setupShadowFilter()`: the filter at `coord`, behind the
/// frustum test. Note there is no `z >= 0` term.
pub(crate) fn shadow_filter_test(
    index: usize,
    map: &ShadowFilterMap,
    filter: &ShadowFilter,
    coord: NodeRef,
) -> NodeRef {
    shadow_filter_test_layer(index, map, filter, coord, 0)
}

/// [`shadow_filter_test`] reading layer `depth_layer` of an array shadow map
/// — `setupShadowFilter( builder, { …, depthLayer } )` of a `ShadowNode`
/// whose `setupRenderTarget()` hands back a layered target
/// (`TileShadowNode`'s tiles).
pub(crate) fn shadow_filter_test_layer(
    index: usize,
    map: &ShadowFilterMap,
    filter: &ShadowFilter,
    coord: NodeRef,
    depth_layer: u32,
) -> NodeRef {
    let frustum_test = coord
        .clone()
        .x()
        .greater_than_equal(float(0.0))
        .and(coord.clone().x().less_than_equal(float(1.0)))
        .and(coord.clone().y().greater_than_equal(float(0.0)))
        .and(coord.clone().y().less_than_equal(float(1.0)))
        .and(coord.clone().z().less_than_equal(float(1.0)));

    let filtered = filter.apply(&ShadowFilterInputs {
        index,
        map: map.clone(),
        shadow_coord: coord,
        dp: None,
        depth_layer,
    });
    frustum_test.select(filtered, float(1.0))
}

/// [`shadow_coord`] then [`shadow_filter_test`] — one cascade of
/// `SunShadowNode._setupCascades()`, `position` already through the
/// cascade's matrix.
pub(crate) fn shadow_coord_test(
    index: usize,
    map: &ShadowFilterMap,
    filter: &ShadowFilter,
    position: NodeRef,
) -> NodeRef {
    shadow_filter_test(index, map, filter, shadow_coord(index, position))
}

/// `AmbientLightNode.setup()` — `irradiance += lightColor`, no attenuation;
/// `lightColor` is the light's `colorNode` when it has one.
/// The first one's assign emits `irradiance`'s zero initialiser above it.
pub(crate) fn ambient_lights(lights: &[&LightDesc], out: &mut Vec<NodeRef>) {
    for light in lights {
        out.push(irradiance().assign(irradiance().add(color_node(light))));
    }
}

/// One direct light's contribution: its `lightDirection` / `lightColor` pair
/// (including the shadow factor when it casts one) fed through
/// `PhongLightingModel.direct()`.
///
/// `specular` is `PhongLightingModel`'s own constructor flag:
/// `MeshLambertNodeMaterial.setupLightingModel()` returns
/// `new PhongLightingModel( false )` — "( specular ) -> force lambert" — and
/// the `if ( this.specular === true )` around the `directSpecular` accumulation
/// is the whole difference between the two materials' direct term.
///
/// `specular` is the lobe's `materialSpecularStrength` — the `specularMap`'s
/// red channel, else `1` — or `None` under `new PhongLightingModel( false )`.
pub(crate) fn direct_light(
    light: &LightDesc,
    received_shadow_position: Option<&NodeRef>,
    specular: Option<&NodeRef>,
    out: &mut Vec<NodeRef>,
) {
    let Some((light_direction, light_color)) = setup_light(light, received_shadow_position, out)
    else {
        return;
    };

    // `irradiance = dotNL * lightColor`, clamped — `getLightingIrradiance`.
    let dot_nl = normal_view().dot(light_direction.clone()).clamp(0.0, 1.0);
    let irr = dot_nl.mul(light_color);

    // `PhongLightingModel.direct()`.
    out.push(
        direct_diffuse()
            .assign(direct_diffuse().add(irr.clone().mul(brdf_lambert(diffuse_color().xyz())))),
    );
    if let Some(strength) = specular {
        out.push(
            direct_specular().assign(
                direct_specular().add(
                    irr.mul(brdf_blinn_phong(light_direction))
                        .mul(strength.clone()),
                ),
            ),
        );
    }
}

/// `PhongLightingModel.direct( { lightDirection, lightColor } )` on its own,
/// for a light that is not one of `LightsNode`'s built-in list: a custom
/// lights node (`ClusteredLightsNode`) hands each of its lights' pair here
/// through `LightsNode.setupDirectLight()`. The same statements as the tail
/// of [`direct_light`]; `specular` as there.
pub(crate) fn direct(
    light_direction: NodeRef,
    light_color: NodeRef,
    specular: Option<&NodeRef>,
    out: &mut Vec<NodeRef>,
) {
    let dot_nl = normal_view().dot(light_direction.clone()).clamp(0.0, 1.0);
    let irr = dot_nl.mul(light_color);

    out.push(
        direct_diffuse()
            .assign(direct_diffuse().add(irr.clone().mul(brdf_lambert(diffuse_color().xyz())))),
    );
    if let Some(strength) = specular {
        out.push(
            direct_specular().assign(
                direct_specular().add(
                    irr.mul(brdf_blinn_phong(light_direction))
                        .mul(strength.clone()),
                ),
            ),
        );
    }
}

/// `directPointLight( { color, lightVector, cutoffDistance, decayExponent } )`
/// (`src/nodes/lighting/PointLightNode.js`): a point light's direction and
/// attenuated colour from the vector to it, for a light whose parameters are
/// nodes rather than its own uniforms — `ClusteredLightsNode` reads them out
/// of a data texture.
pub fn direct_point_light(
    color: NodeRef,
    light_vector: NodeRef,
    cutoff_distance: NodeRef,
    decay_exponent: NodeRef,
) -> (NodeRef, NodeRef) {
    let light_direction = light_vector.clone().normalize();
    let light_distance = length(light_vector);
    let attenuation = distance_attenuation(light_distance, cutoff_distance, decay_exponent);
    (light_direction, color.mul(attenuation))
}
