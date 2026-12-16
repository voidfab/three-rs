//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/jsm/materials/WoodNodeMaterial.js` — a
//! procedural wood `MeshPhysicalMaterial` whose `colorNode` grows rings,
//! warped grain, splotches and pores from `positionLocal`, with ten genus
//! presets ([`WOOD_GENUSES`]) and four finishes ([`FINISHES`]) that set the
//! clearcoat. Its helpers are, as three's comment says, "ported from Blender
//! and converted to TSL": `mapRange`, a soft-light mix, a 3D Voronoi
//! (`voronoi3d`, a `wgslFn` with its own `hash3d`) and single-octave
//! MaterialX Perlin noise.
//!
//! # One graph per material
//!
//! Three builds the `colorNode` once, at module load, over module-level
//! `uniform()`s whose `onObjectUpdate()` callbacks read the drawn object's
//! material (`material.centerSize`, …), so every wood material shares one
//! node graph and one program. The port's `onObjectUpdate` is handed the
//! renderer rather than three's `NodeFrame` (`docs/parity.md`), so each
//! [`WoodNodeMaterial`] builds the same graph over uniforms of its own
//! ([`uniform_settable`]). The WGSL is the same text for every material, so
//! the renderer still compiles one program (it keys programs by their WGSL
//! and bindings), and each draw reads its own material's values: what three's
//! per-object update writes.
//!
//! Three multiplies the colour by the module's own preset's
//! `clearcoatDarken` (teak, raw: 1), never the material's; the port keeps
//! that factor as three has it.

use std::rc::Rc;

use crate::materials::MeshPhysicalNodeMaterial;
use crate::math::{Color, Matrix4};
use crate::nodes::code::{wgsl_fn, CodeDef};
use crate::nodes::materialx::{mx_noise_float, mx_noise_vec3};
use crate::nodes::node::{NodeRef, SettableValue, Type};
use crate::nodes::tsl::{
    bool, call_wgsl, float, mix, pi2, position_local, position_view, smoothstep, uniform_settable,
    vec3, vec3_join, vec4_join,
};

/// `WoodGenuses`, in three's order.
pub const WOOD_GENUSES: [&str; 10] = [
    "teak",
    "walnut",
    "white_oak",
    "pine",
    "poplar",
    "maple",
    "red_oak",
    "cherry",
    "cedar",
    "mahogany",
];

/// `Finishes`, in three's order.
pub const FINISHES: [&str; 4] = ["raw", "matte", "semigloss", "gloss"];

/// One wood's parameters: an entry of three's `woodParams` with the finish's
/// clearcoat, which is what `GetWoodPreset()` returns and what
/// `new WoodNodeMaterial( params )` takes.
#[derive(Debug, Clone, PartialEq)]
pub struct WoodParams {
    /// Applied to `positionLocal` before the grain is grown, so two blocks of
    /// one wood show different cuts. Three's presets all hold the identity.
    pub transformation_matrix: Matrix4,
    /// `centerSize`: how far the rings' centre wanders from the axis.
    pub center_size: f64,
    /// `largeWarpScale`: the scale of the grain's large warp.
    pub large_warp_scale: f64,
    /// `largeGrainStretch`: how far the large warp stretches the grain along it.
    pub large_grain_stretch: f64,
    /// `smallWarpStrength`: the strength of the small warp.
    pub small_warp_strength: f64,
    /// `smallWarpScale`: the scale of the small warp.
    pub small_warp_scale: f64,
    /// `fineWarpStrength`: the strength of the fine warp.
    pub fine_warp_strength: f64,
    /// `fineWarpScale`: the scale of the fine warp.
    pub fine_warp_scale: f64,
    /// `ringThickness`: the rings' spacing.
    pub ring_thickness: f64,
    /// `ringBias`: the rings' bias between dark and light.
    pub ring_bias: f64,
    /// `ringSizeVariance`: how much ring widths vary.
    pub ring_size_variance: f64,
    /// `ringVarianceScale`: the scale of that variance.
    pub ring_variance_scale: f64,
    /// `barkThickness`: the dark band at the rings' outer edge.
    pub bark_thickness: f64,
    /// `splotchScale`: the scale of the colour splotches.
    pub splotch_scale: f64,
    /// `splotchIntensity`: how strongly the splotches show.
    pub splotch_intensity: f64,
    /// `cellScale`: the scale of the cell (pore) structure.
    pub cell_scale: f64,
    /// `cellSize`: the cells' size threshold.
    pub cell_size: f64,
    /// Three's presets give `'#rrggbb'` strings, which the constructor turns
    /// into `new THREE.Color( string )`: sRGB, converted to linear.
    pub dark_grain_color: Color,
    /// `lightGrainColor`, as `darkGrainColor`.
    pub light_grain_color: Color,
    /// `clearcoat`: the finish's clearcoat (0 raw, 1 otherwise).
    pub clearcoat: f64,
    /// `clearcoatRoughness`: the finish's clearcoat roughness.
    pub clearcoat_roughness: f64,
    /// `clearcoatDarken`: the colour's factor under the finish.
    pub clearcoat_darken: f64,
}

/// `woodParams[ genus ]` without the finish: the seventeen numbers and the
/// two colours, `transformationMatrix` the identity.
#[allow(clippy::too_many_arguments)]
fn wood(
    center_size: f64,
    large_warp_scale: f64,
    large_grain_stretch: f64,
    small_warp_strength: f64,
    small_warp_scale: f64,
    fine_warp_strength: f64,
    fine_warp_scale: f64,
    ring_thickness: f64,
    ring_bias: f64,
    ring_size_variance: f64,
    ring_variance_scale: f64,
    bark_thickness: f64,
    splotch_scale: f64,
    splotch_intensity: f64,
    cell_scale: f64,
    cell_size: f64,
    dark_grain_color: u32,
    light_grain_color: u32,
) -> WoodParams {
    WoodParams {
        transformation_matrix: Matrix4::identity(),
        center_size,
        large_warp_scale,
        large_grain_stretch,
        small_warp_strength,
        small_warp_scale,
        fine_warp_strength,
        fine_warp_scale,
        ring_thickness,
        ring_bias,
        ring_size_variance,
        ring_variance_scale,
        bark_thickness,
        splotch_scale,
        splotch_intensity,
        cell_scale,
        cell_size,
        dark_grain_color: Color::from_hex(dark_grain_color),
        light_grain_color: Color::from_hex(light_grain_color),
        clearcoat: 0.0,
        clearcoat_roughness: 0.0,
        clearcoat_darken: 1.0,
    }
}

/// `woodParams[ genus ]`, or `None` for a name three's table does not have.
/// Kept as three's table, one wood a row.
#[rustfmt::skip]
fn wood_params(genus: &str) -> Option<WoodParams> {
    // The ring thicknesses are three's `1 / n` doubles, written the same way.
    Some(match genus {
        "teak" => wood(
            1.11, 0.32, 0.24, 0.059, 2.0, 0.006, 32.8, 1.0 / 34.0, 0.03, 0.03, 4.4, 0.3, 0.2,
            0.541, 910.0, 0.1, 0x0c0504, 0x926c50,
        ),
        "walnut" => wood(
            1.07, 0.42, 0.34, 0.016, 10.3, 0.028, 12.7, 1.0 / 32.0, 0.08, 0.03, 5.5, 0.98, 1.84,
            0.97, 710.0, 0.31, 0x311e13, 0x523424,
        ),
        "white_oak" => wood(
            1.23, 0.21, 0.21, 0.034, 2.44, 0.01, 14.3, 1.0 / 34.0, 0.82, 0.16, 1.4, 0.7, 0.2,
            0.541, 800.0, 0.28, 0x8b4c21, 0xc57e43,
        ),
        "pine" => wood(
            1.23, 0.21, 0.18, 0.041, 2.44, 0.006, 23.2, 1.0 / 24.0, 0.1, 0.07, 5.0, 0.35, 0.51,
            3.32, 1480.0, 0.07, 0xc58355, 0xd19d61,
        ),
        "poplar" => wood(
            1.43, 0.33, 0.18, 0.04, 4.3, 0.004, 33.6, 1.0 / 37.0, 0.07, 0.03, 3.8, 0.3, 1.92,
            0.71, 830.0, 0.04, 0x716347, 0x998966,
        ),
        "maple" => wood(
            1.4, 0.38, 0.25, 0.067, 2.5, 0.005, 33.6, 1.0 / 35.0, 0.1, 0.07, 4.6, 0.61, 0.46,
            1.49, 800.0, 0.03, 0xb08969, 0xbc9d7d,
        ),
        "red_oak" => wood(
            1.21, 0.24, 0.25, 0.044, 2.54, 0.01, 14.5, 1.0 / 34.0, 0.92, 0.03, 5.6, 1.01, 0.28,
            3.48, 800.0, 0.25, 0xaf613b, 0xe0a27a,
        ),
        "cherry" => wood(
            1.33, 0.11, 0.33, 0.024, 2.48, 0.01, 15.3, 1.0 / 36.0, 0.02, 0.04, 6.5, 0.09, 1.27,
            1.24, 1530.0, 0.15, 0x913f27, 0xb45837,
        ),
        "cedar" => wood(
            1.11, 0.39, 0.12, 0.061, 1.9, 0.006, 4.8, 1.0 / 25.0, 0.01, 0.07, 6.7, 0.1, 0.61,
            2.54, 630.0, 0.19, 0x9a5b49, 0xae745e,
        ),
        "mahogany" => wood(
            1.25, 0.26, 0.29, 0.044, 2.54, 0.01, 15.3, 1.0 / 38.0, 0.01, 0.33, 1.2, 0.07, 0.77,
            1.39, 1400.0, 0.23, 0x501d12, 0x6d3722,
        ),
        _ => return None,
    })
}

/// `GetWoodPreset( genus, finish )`: the genus's parameters with the
/// finish's clearcoat. An unknown finish is `raw`, as three's `switch`
/// `default` is.
///
/// # Panics
///
/// On a genus three's table does not have: three spreads `undefined` there
/// and every parameter comes out `undefined`.
pub fn get_wood_preset(genus: &str, finish: &str) -> WoodParams {
    let params =
        wood_params(genus).unwrap_or_else(|| panic!("three-rs: no wood preset named `{genus}`"));
    let (clearcoat_darken, clearcoat_roughness, clearcoat) = match finish {
        "gloss" => (0.2, 0.1, 1.0),
        "semigloss" => (0.4, 0.4, 1.0),
        "matte" => (0.6, 1.0, 1.0),
        _ => (1.0, 0.0, 0.0),
    };
    WoodParams {
        clearcoat,
        clearcoat_roughness,
        clearcoat_darken,
        ..params
    }
}

/// The module's `uniforms`, one material's set: each the cell a draw reads.
struct WoodUniforms {
    center_size: SettableValue,
    large_warp_scale: SettableValue,
    large_grain_stretch: SettableValue,
    small_warp_strength: SettableValue,
    small_warp_scale: SettableValue,
    fine_warp_strength: SettableValue,
    fine_warp_scale: SettableValue,
    ring_thickness: SettableValue,
    ring_bias: SettableValue,
    ring_size_variance: SettableValue,
    ring_variance_scale: SettableValue,
    bark_thickness: SettableValue,
    splotch_scale: SettableValue,
    splotch_intensity: SettableValue,
    cell_scale: SettableValue,
    cell_size: SettableValue,
    dark_grain_color: SettableValue,
    light_grain_color: SettableValue,
    transformation_matrix: SettableValue,
}

/// `new WoodNodeMaterial( params )`: a physical material (three's
/// `MeshPhysicalMaterial`, which `WebGPURenderer` draws as a
/// `MeshPhysicalNodeMaterial`) with the wood `colorNode`, `clearcoatNode =
/// params.clearcoat` and `clearcoatRoughness`.
pub struct WoodNodeMaterial {
    /// The material to hand a `Mesh`. Its node graph reads this wood's
    /// uniforms, so [`set_params`](Self::set_params) and
    /// [`set_transformation_matrix`](Self::set_transformation_matrix) reach
    /// meshes already built from it.
    pub material: MeshPhysicalNodeMaterial,
    uniforms: WoodUniforms,
}

impl WoodNodeMaterial {
    /// `new WoodNodeMaterial( params )`. Three merges the given keys over
    /// `GetWoodPreset( 'teak', 'raw' )`; in Rust that is struct update
    /// syntax: `WoodParams { center_size: 1.2, ..get_wood_preset( "teak",
    /// "raw" ) }`.
    pub fn new(params: &WoodParams) -> Self {
        let scalar = |v: f64| uniform_settable(Type::F32, vec![v]);
        let colour = |c: &Color| uniform_settable(Type::Vec3, vec![c.r, c.g, c.b]);

        // `uniforms.<name> = TSL.uniform( … )`, in three's order.
        let (center_size, center_size_cell) = scalar(params.center_size);
        let (large_warp_scale, large_warp_scale_cell) = scalar(params.large_warp_scale);
        let (large_grain_stretch, large_grain_stretch_cell) = scalar(params.large_grain_stretch);
        let (small_warp_strength, small_warp_strength_cell) = scalar(params.small_warp_strength);
        let (small_warp_scale, small_warp_scale_cell) = scalar(params.small_warp_scale);
        let (fine_warp_strength, fine_warp_strength_cell) = scalar(params.fine_warp_strength);
        let (fine_warp_scale, fine_warp_scale_cell) = scalar(params.fine_warp_scale);
        let (ring_thickness, ring_thickness_cell) = scalar(params.ring_thickness);
        let (ring_bias, ring_bias_cell) = scalar(params.ring_bias);
        let (ring_size_variance, ring_size_variance_cell) = scalar(params.ring_size_variance);
        let (ring_variance_scale, ring_variance_scale_cell) = scalar(params.ring_variance_scale);
        let (bark_thickness, bark_thickness_cell) = scalar(params.bark_thickness);
        let (splotch_scale, splotch_scale_cell) = scalar(params.splotch_scale);
        let (splotch_intensity, splotch_intensity_cell) = scalar(params.splotch_intensity);
        let (cell_scale, cell_scale_cell) = scalar(params.cell_scale);
        let (cell_size, cell_size_cell) = scalar(params.cell_size);
        let (dark_grain_color, dark_grain_color_cell) = colour(&params.dark_grain_color);
        let (light_grain_color, light_grain_color_cell) = colour(&params.light_grain_color);
        let (transformation_matrix, transformation_matrix_cell) =
            uniform_settable(Type::Mat4, params.transformation_matrix.elements.to_vec());

        // const colorNode = wood(
        //     uniforms.transformationMatrix.mul( TSL.vec4( TSL.positionLocal, 1 ) ).xyz,
        //     uniforms.centerSize, … uniforms.lightGrainColor
        // ).mul( params.clearcoatDarken );
        let p = transformation_matrix
            .mul(vec4_join(vec![position_local(), float(1.0)]))
            .xyz();
        let color_node = wood_color(&WoodInputs {
            p,
            center_size,
            large_warp_scale,
            large_grain_stretch,
            small_warp_strength,
            small_warp_scale,
            fine_warp_strength,
            fine_warp_scale,
            ring_thickness,
            ring_bias,
            ring_size_variance,
            ring_variance_scale,
            bark_thickness,
            splotch_scale,
            splotch_intensity,
            cell_scale,
            cell_size,
            dark_grain_color,
            light_grain_color,
        })
        .mul(float(
            get_wood_preset(WOOD_GENUSES[0], FINISHES[0]).clearcoat_darken,
        ));

        // `extends THREE.MeshPhysicalMaterial`: white, roughness 1, metalness 0.
        let mut material = MeshPhysicalNodeMaterial::physical(Color::new(1.0, 1.0, 1.0), 1.0, 0.0);
        material.color_node = Some(color_node);
        // `this.clearcoatNode = finalParams.clearcoat` — a number, which
        // `setupVariants()` reads through `float()` when it is truthy and
        // otherwise falls back to `materialClearcoat`, the `clearcoat` the
        // constructor's loop also copied: the same value either way.
        material.clearcoat = params.clearcoat;
        material.clearcoat_roughness = params.clearcoat_roughness;

        Self {
            material,
            uniforms: WoodUniforms {
                center_size: center_size_cell,
                large_warp_scale: large_warp_scale_cell,
                large_grain_stretch: large_grain_stretch_cell,
                small_warp_strength: small_warp_strength_cell,
                small_warp_scale: small_warp_scale_cell,
                fine_warp_strength: fine_warp_strength_cell,
                fine_warp_scale: fine_warp_scale_cell,
                ring_thickness: ring_thickness_cell,
                ring_bias: ring_bias_cell,
                ring_size_variance: ring_size_variance_cell,
                ring_variance_scale: ring_variance_scale_cell,
                bark_thickness: bark_thickness_cell,
                splotch_scale: splotch_scale_cell,
                splotch_intensity: splotch_intensity_cell,
                cell_scale: cell_scale_cell,
                cell_size: cell_size_cell,
                dark_grain_color: dark_grain_color_cell,
                light_grain_color: light_grain_color_cell,
                transformation_matrix: transformation_matrix_cell,
            },
        }
    }

    /// `WoodNodeMaterial.fromPreset( genus, finish )`.
    pub fn from_preset(genus: &str, finish: &str) -> Self {
        Self::new(&get_wood_preset(genus, finish))
    }

    /// `material.transformationMatrix = m`, which three's `onObjectUpdate`
    /// copies into the uniform at the next draw.
    pub fn set_transformation_matrix(&self, m: &Matrix4) {
        self.uniforms.transformation_matrix.set(m.elements.to_vec());
    }

    /// Every grain parameter at once (`material.centerSize = …` and the rest,
    /// as the page's GUI writes them). The clearcoat is the material's own
    /// field: set it on [`material`](Self::material).
    pub fn set_params(&self, params: &WoodParams) {
        let u = &self.uniforms;
        u.center_size.set(vec![params.center_size]);
        u.large_warp_scale.set(vec![params.large_warp_scale]);
        u.large_grain_stretch.set(vec![params.large_grain_stretch]);
        u.small_warp_strength.set(vec![params.small_warp_strength]);
        u.small_warp_scale.set(vec![params.small_warp_scale]);
        u.fine_warp_strength.set(vec![params.fine_warp_strength]);
        u.fine_warp_scale.set(vec![params.fine_warp_scale]);
        u.ring_thickness.set(vec![params.ring_thickness]);
        u.ring_bias.set(vec![params.ring_bias]);
        u.ring_size_variance.set(vec![params.ring_size_variance]);
        u.ring_variance_scale.set(vec![params.ring_variance_scale]);
        u.bark_thickness.set(vec![params.bark_thickness]);
        u.splotch_scale.set(vec![params.splotch_scale]);
        u.splotch_intensity.set(vec![params.splotch_intensity]);
        u.cell_scale.set(vec![params.cell_scale]);
        u.cell_size.set(vec![params.cell_size]);
        let c = &params.dark_grain_color;
        u.dark_grain_color.set(vec![c.r, c.g, c.b]);
        let c = &params.light_grain_color;
        u.light_grain_color.set(vec![c.r, c.g, c.b]);
        self.set_transformation_matrix(&params.transformation_matrix);
    }
}

/// `wood()`'s arguments, the uniforms in three's call order.
struct WoodInputs {
    p: NodeRef,
    center_size: NodeRef,
    large_warp_scale: NodeRef,
    large_grain_stretch: NodeRef,
    small_warp_strength: NodeRef,
    small_warp_scale: NodeRef,
    fine_warp_strength: NodeRef,
    fine_warp_scale: NodeRef,
    ring_thickness: NodeRef,
    ring_bias: NodeRef,
    ring_size_variance: NodeRef,
    ring_variance_scale: NodeRef,
    bark_thickness: NodeRef,
    splotch_scale: NodeRef,
    splotch_intensity: NodeRef,
    cell_scale: NodeRef,
    cell_size: NodeRef,
    dark_grain_color: NodeRef,
    light_grain_color: NodeRef,
}

/// `mapRange( x, fromMin, fromMax, toMin, toMax, clmp )` — Blender's Map
/// Range node, linear, with an optional clamp to `[ toMin, toMax ]` written
/// as `max( min( result, toMax ), toMin )` (so a reversed range clamps to
/// `toMin`, as three's does).
fn map_range(
    x: NodeRef,
    from_min: NodeRef,
    from_max: NodeRef,
    to_min: NodeRef,
    to_max: NodeRef,
    clmp: NodeRef,
) -> NodeRef {
    let factor = x.sub(from_min.clone()).div(from_max.sub(from_min));
    let result = to_min.add(factor.mul(to_max.sub(to_min.clone())));
    // `TSL.select( clmp, TSL.max( TSL.min( result, toMax ), toMin ), result )`.
    clmp.select(result.min(to_max).max(to_min), result)
}

/// `TSL.wgslFn( … )`: three's 3D Voronoi, smoothed by a Gaussian weight,
/// with its `hash3d` after it in the same source.
fn voronoi3d_wgsl() -> Rc<CodeDef> {
    thread_local! {
        static DEF: Rc<CodeDef> = wgsl_fn(VORONOI3D_WGSL, vec![]);
    }
    DEF.with(Rc::clone)
}

/// The source three's `wgslFn` is given, byte for byte (the template
/// literal's own indentation and trailing spaces included).
const VORONOI3D_WGSL: &str = "
    fn voronoi3d(x: vec3<f32>, smoothness: f32, randomness: f32) -> f32
    {
        let p = floor(x);
        let f = fract(x);

        var res = 0.0;
        var totalWeight = 0.0;

        for (var k = -1; k <= 1; k++)
        {
            for (var j = -1; j <= 1; j++)
            {
                for (var i = -1; i <= 1; i++)
                {
                    let b = vec3<f32>(f32(i), f32(j), f32(k));
                    let hashOffset = hash3d(p + b) * randomness;
                    let r = b - f + hashOffset;
                    let d = length(r);

                    let weight = exp(-d * d / max(smoothness * smoothness, 0.001));
                    res += d * weight;
                    totalWeight += weight;
                }
            }
        }

        if (totalWeight > 0.0)
        {
            res /= totalWeight;
        }

        return smoothstep(0.0, 1.0, res);
    }

    fn hash3d(p: vec3<f32>) -> vec3<f32>
    {
        var p3 = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
        p3 += dot(p3, p3.yzx + 33.33);
        return fract((p3.xxy + p3.yzz) * p3.zyx);
    }
";

/// `voronoi3d( x, smoothness, randomness )`, positionally.
fn voronoi3d(x: NodeRef, smoothness: NodeRef, randomness: NodeRef) -> NodeRef {
    call_wgsl(
        &voronoi3d_wgsl(),
        vec![
            ("x", x),
            ("smoothness", smoothness),
            ("randomness", randomness),
        ],
    )
}

/// `softLightMix( t, col1, col2 )`.
fn soft_light_mix(t: NodeRef, col1: NodeRef, col2: NodeRef) -> NodeRef {
    let tm = float(1.0).sub(t.clone());

    let one = || vec3(1.0, 1.0, 1.0);
    let scr = one().sub(one().sub(col2.clone()).mul(one().sub(col1.clone())));

    tm.mul(col1.clone()).add(
        t.mul(
            one()
                .sub(col1.clone())
                .mul(col2)
                .mul(col1.clone())
                .add(col1.mul(scr)),
        ),
    )
}

/// `noise1Norm( p )`: `mx_noise_float( p )` mapped to `[ 0, 1 ]`.
fn noise1_norm(p: NodeRef) -> NodeRef {
    mx_noise_float(p, float(1.0), float(0.0))
        .mul(float(0.5))
        .add(float(0.5))
}

/// `noise3Norm( p )`: `mx_noise_vec3( p )` mapped to `[ 0, 1 ]`.
fn noise3_norm(p: NodeRef) -> NodeRef {
    mx_noise_vec3(p, float(1.0), float(0.0))
        .mul(float(0.5))
        .add(float(0.5))
}

/// `woodCenter( p, centerSize )`.
fn wood_center(p: &NodeRef, center_size: &NodeRef) -> NodeRef {
    let pxy_center = p.mul(vec3(1.0, 1.0, 0.0)).length();
    map_range(
        pxy_center,
        float(0.0),
        float(1.0),
        float(0.0),
        center_size.clone(),
        bool(true),
    )
}

/// `spaceWarp( p, warpStrength, xyScale, zScale )`.
fn space_warp(p: &NodeRef, warp_strength: NodeRef, xy_scale: NodeRef, z_scale: NodeRef) -> NodeRef {
    let combined_xyz = vec3_join(vec![xy_scale.clone(), xy_scale, z_scale]).mul(p.clone());
    // `noise3Norm( combinedXyz.mul( 1.6 * 1.5 ) )`: the product is the JS
    // double 2.4000000000000004.
    let noise = noise3_norm(combined_xyz.mul(float(1.6 * 1.5)))
        .sub(float(0.5))
        .mul(warp_strength);
    let p_xy = p.mul(vec3(1.0, 1.0, 0.0));
    let normalized_xy = p_xy.normalize();
    noise.mul(normalized_xy).add(p_xy)
}

/// `woodRings( w, ringThickness, ringBias, ringSizeVariance,
/// ringVarianceScale, barkThickness )`.
fn wood_rings(
    w: NodeRef,
    ring_thickness: NodeRef,
    ring_bias: &NodeRef,
    ring_size_variance: &NodeRef,
    ring_variance_scale: &NodeRef,
    bark_thickness: &NodeRef,
) -> NodeRef {
    let rings = noise1_norm(w.mul(ring_variance_scale.clone()))
        .mul(ring_size_variance.clone())
        .add(w)
        .mul(ring_thickness)
        .fract()
        .mul(bark_thickness.clone());

    let sharp_rings = map_range(
        rings.clone(),
        float(0.0),
        ring_bias.clone(),
        float(0.0),
        float(1.0),
        bool(true),
    )
    .min(map_range(
        rings,
        ring_bias.clone(),
        float(1.0),
        float(1.0),
        float(0.0),
        bool(true),
    ));

    let blur_amount = position_view().length().div(float(10.0)).max(float(1.0));
    smoothstep(
        blur_amount.negate(),
        blur_amount,
        sharp_rings.sub(float(0.5)),
    )
    .mul(float(0.5))
    .add(float(0.5))
}

/// `woodDetail( warp, p, y, splotchScale )`.
fn wood_detail(warp: &NodeRef, p: &NodeRef, y: NodeRef, splotch_scale: &NodeRef) -> NodeRef {
    let radial_coords = warp
        .y()
        .atan2(warp.x())
        .div(pi2())
        .add(float(0.5))
        .clamp(float(0.0), float(1.0))
        .mul(pi2().mul(float(3.0)));
    let combined_xyz = vec3_join(vec![radial_coords.sin(), y, radial_coords.cos().mul(p.z())]);
    let scaled = vec3(0.1, 1.19, 0.05).mul(combined_xyz);

    noise1_norm(scaled.mul(splotch_scale.clone()))
}

/// `cellStructure( p, cellScale, cellSize )`.
fn cell_structure(p: &NodeRef, cell_scale: &NodeRef, cell_size: NodeRef) -> NodeRef {
    let warp = space_warp(
        &p.mul(cell_scale.div(float(50.0))),
        cell_scale.div(float(1000.0)),
        float(0.1),
        float(1.77),
    );
    let cells = voronoi3d(warp.xy().mul(float(75.0)), float(0.5), float(1.0));

    map_range(
        cells,
        cell_size.clone(),
        cell_size.add(float(0.21)),
        float(0.0),
        float(1.0),
        bool(true),
    )
}

/// `wood( p, … )`: the colour three's material shows.
fn wood_color(w: &WoodInputs) -> NodeRef {
    let p = &w.p;
    let center = wood_center(p, &w.center_size);
    let main_warp = space_warp(
        &space_warp(
            p,
            center,
            w.large_warp_scale.clone(),
            w.large_grain_stretch.clone(),
        ),
        w.small_warp_strength.clone(),
        w.small_warp_scale.clone(),
        float(0.17),
    );
    let detail_warp = space_warp(
        &main_warp,
        w.fine_warp_strength.clone(),
        w.fine_warp_scale.clone(),
        float(0.17),
    );
    let rings = wood_rings(
        detail_warp.length(),
        float(1.0).div(w.ring_thickness.clone()),
        &w.ring_bias,
        &w.ring_size_variance,
        &w.ring_variance_scale,
        &w.bark_thickness,
    );
    let detail = wood_detail(&detail_warp, p, detail_warp.length(), &w.splotch_scale);
    let cells = cell_structure(
        &main_warp,
        &w.cell_scale,
        w.cell_size
            .div(position_view().length().mul(float(10.0)).max(float(1.0))),
    );
    let base_color = mix(
        w.dark_grain_color.clone(),
        w.light_grain_color.clone(),
        rings,
    );

    soft_light_mix(
        w.splotch_intensity.clone(),
        soft_light_mix(float(0.407), base_color, cells),
        detail,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `GetWoodPreset( 'teak', 'raw' )`'s colours as three's page logged them
    /// (`material.darkGrainColor.toArray()`, the instrumented copy of
    /// `webgpu_tsl_wood` on the M2 Max, TRS23).
    #[test]
    fn the_teak_preset_matches_three() {
        let teak = get_wood_preset("teak", "raw");
        assert_eq!(
            teak.dark_grain_color.to_array(),
            [
                0.0036765073221525194,
                0.0015176349176470587,
                0.001214107934117647
            ]
        );
        assert_eq!(
            teak.light_grain_color.to_array(),
            [0.2874408377161099, 0.1499597898006365, 0.08021982030622662]
        );
        assert_eq!(teak.ring_thickness, 1.0 / 34.0);
        assert_eq!(
            (
                teak.clearcoat,
                teak.clearcoat_roughness,
                teak.clearcoat_darken
            ),
            (0.0, 0.0, 1.0)
        );
    }

    /// The four finishes' clearcoat, from `GetWoodPreset()`'s `switch`;
    /// anything else falls to `raw`'s.
    #[test]
    fn the_finishes_set_the_clearcoat() {
        let coat = |finish| {
            let p = get_wood_preset("walnut", finish);
            (p.clearcoat, p.clearcoat_roughness, p.clearcoat_darken)
        };
        assert_eq!(coat("gloss"), (1.0, 0.1, 0.2));
        assert_eq!(coat("semigloss"), (1.0, 0.4, 0.4));
        assert_eq!(coat("matte"), (1.0, 1.0, 0.6));
        assert_eq!(coat("raw"), (0.0, 0.0, 1.0));
        assert_eq!(coat("satin"), (0.0, 0.0, 1.0));
        for genus in WOOD_GENUSES {
            assert!(wood_params(genus).is_some(), "{genus}");
        }
        assert!(wood_params("oak").is_none());
    }

    /// The wood's `wgslFn` parses as three's declaration: `voronoi3d`, three
    /// value parameters, `f32` back.
    #[test]
    fn voronoi3d_is_three_wgsl_fn() {
        let def = voronoi3d_wgsl();
        assert_eq!(def.name, "voronoi3d");
        assert!(def.code.contains("fn hash3d(p: vec3<f32>) -> vec3<f32>"));
        assert!(def
            .code
            .starts_with("fn voronoi3d ( x: vec3<f32>, smoothness: f32, randomness: f32 ) -> f32"));
    }
}
