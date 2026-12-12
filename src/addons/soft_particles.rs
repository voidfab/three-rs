//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/jsm/tsl/utils/SoftParticles.js` — `softParticles`,
//! the opacity of a sprite fading out as it nears the opaque scene behind it
//! ("Soft Particles", NVIDIA, Tristan Lorach), and its private
//! `contrastCurve`.

use std::rc::Rc;

use crate::nodes::display::viewport_depth_texture;
use crate::nodes::node::Type;
use crate::nodes::node::{FnDef, Lazy, NodeRef};
use crate::nodes::tsl::{
    call, camera_far, camera_near, float, inline_fn, perspective_depth_to_view_z, position_view,
    shader_fn, to_const,
};

/// `contrastCurve( input, power )` — a symmetric contrast curve on `[0, 1]`,
/// declared with `setLayout( { name: 'contrastCurve', type: 'float', inputs:
/// [ input: float, power: float ] } )`, so it is a WGSL `fn`.
pub fn contrast_curve(input: impl Into<NodeRef>, power: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(
                Some("contrastCurve"),
                vec![("input", Type::F32), ("power", Type::F32)],
                Type::F32,
                |args| {
                    let (input, power) = (args[0].clone(), args[1].clone());
                    let above_half = to_const(None, input.greater_than(0.5));
                    let folded = to_const(None, above_half.select(input.one_minus(), input));
                    let output = to_const(None, folded.mul(2.0).saturate().pow(power).mul(0.5));
                    above_half.select(output.one_minus(), output)
                },
            )
        })
    });
    call(&def, vec![input.into(), power.into()])
}

/// `softParticles( { opacity, distance, contrast, viewportDepth } )`'s
/// parameters, with three's defaults.
pub struct SoftParticles {
    /// The sprite's base opacity; `float( 1 )`.
    pub opacity: NodeRef,
    /// The world-space distance over which the sprite fades; `1`.
    pub distance: NodeRef,
    /// The fade curve's contrast power; `2`.
    pub contrast: NodeRef,
    /// The opaque scene depth the sprite fades against; `viewportDepthTexture()`.
    pub viewport_depth: NodeRef,
}

impl Default for SoftParticles {
    fn default() -> Self {
        SoftParticles {
            opacity: float(1.0),
            distance: float(1.0),
            contrast: float(2.0),
            viewport_depth: viewport_depth_texture(),
        }
    }
}

/// `softParticles( parameters )` — the opacity node for `material.opacityNode`:
/// the gap between the particle's view depth and the opaque scene's, over
/// `distance`, saturated and put through [`contrast_curve`], times `opacity`.
pub fn soft_particles(parameters: SoftParticles) -> NodeRef {
    let SoftParticles {
        opacity,
        distance,
        contrast,
        viewport_depth,
    } = parameters;
    let scene_view_z = to_const(
        None,
        perspective_depth_to_view_z(viewport_depth, camera_near(), camera_far()),
    );
    // `positionView` is a lazy node in three, resolved in the build of the
    // material that reads it: a sprite's billboarded `vec4`, not the base
    // class' `vec3`. The port's `position_view()` is eager, so the read is
    // held in an argument-less inline `Fn()` the builder expands inside the
    // material's own position-view context (`MaterialFlow::position_view`).
    let view_z = call(
        &inline_fn(0, Type::F32, |_| position_view().z()),
        Vec::new(),
    );
    let depth_delta = view_z.sub(scene_view_z).div(distance).saturate();
    opacity.mul(contrast_curve(depth_delta, contrast))
}
