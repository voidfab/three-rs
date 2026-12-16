//! Port of `three.js/src/nodes/utils/RTTNode.js` — `rtt()` and
//! `convertToTexture()`.
//!
//! An `RTTNode` is a texture node whose texture is a render target it owns and
//! fills itself: the node it was handed becomes a full-screen quad's
//! `fragmentNode`, the quad is drawn into the target once a frame, and
//! everything downstream samples the result. It is what turns a value that
//! would otherwise be recomputed per tap — `webgpu_postprocessing_anamorphic`'s
//! bright pass, read eighty times by one horizontal blur — into a single texture
//! read.
//!
//! Two shapes worth knowing before reading the code:
//!
//! * **It is a `TextureNode`, not a pass.** `super( renderTarget.texture, uv()
//!   )` hands the base class a non-null uv node, so `setUpdateMatrix( uvNode
//!   === null )` leaves the uv matrix **off**: an `rtt()` tap carries no
//!   `mat3x3` uniform, unlike [`texture_sample`](crate::nodes::tsl::texture_sample).
//!   That is why [`RttNode::sample`] is built on
//!   [`texture_uv`](crate::nodes::tsl::texture_uv).
//! * **The target keeps a depth buffer.** `new RenderTarget( w, h, { type:
//!   HalfFloatType, ...options } )` — `depthBuffer` is not in the options an
//!   `rtt()` caller passes, so it defaults to `true`, unlike every
//!   [`BloomNode`](super::BloomNode) target. Three's anamorphic dump has the
//!   matching `depth24plus` beside the `rgba16float`.
//!
//! Three fires `updateBefore()` (`NodeUpdateType.FRAME`) from inside the
//! render that samples the texture, so the RTT pass is *recorded* after the
//! pass that reads it and *submitted* before it. The port's renderer does the
//! same (`docs/nodes.md` §57); the explicit `render()` the port used to need
//! was removed in 0.2.0 (`docs/api.md` decision 10).

use crate::materials::MeshBasicNodeMaterial;
use crate::nodes::tsl::{texture_uv, uv};
use std::cell::Cell;
use std::rc::Rc;

use crate::nodes::{NodeRef, NodeUpdate, NodeUpdateType};
use crate::objects::QuadMesh;
use crate::renderer::{RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{Texture, TextureFilter, TextureType, Wrapping};

/// `rtt( node, width, height, options )`.
///
/// A handle: clones share one node, and the renderer reaches it through its
/// texture, the way three's `RTTNode` *is* its texture node.
#[derive(Clone)]
pub struct RttNode(Rc<RttState>);

/// The handle reads through to what it shares.
impl std::ops::Deref for RttNode {
    type Target = RttState;

    fn deref(&self) -> &RttState {
        &self.0
    }
}

/// What an [`RttNode`] handle shares.
pub struct RttState {
    /// `this.renderTarget`.
    render_target: RenderTarget,
    /// `this._quadMesh`.
    quad: QuadMesh,
    /// `this.width` / `this.height` — `None` is three's `null`, the
    /// `autoResize` case that follows the drawing buffer.
    size: Cell<Option<(u32, u32)>>,
    /// `this._resolutionScale`.
    resolution_scale: Cell<f64>,
}

/// `rtt( node )` — a half-float target the size of the drawing buffer.
pub fn rtt(node: NodeRef) -> RttNode {
    RttNode::new(node)
}

/// The `options` of `rtt( node, null, null, options )` the port reads: the
/// spread `{ type: HalfFloatType, ...options }` hands the render target, and
/// the `resolutionScale` `RTTNode`'s constructor takes out of it.
///
/// `webgpu_postprocessing_fog` draws its volumetric fog at 0.4 of the canvas
/// into `{ type: UnsignedByteType, format: RedFormat }`: one 8-bit channel,
/// so the taps that read it back are `float` nodes.
#[derive(Clone, Copy, Debug)]
pub struct RttOptions {
    /// `options.type`, `HalfFloatType` unless the caller says otherwise.
    pub texture_type: TextureType,
    /// `options.format === RedFormat` — see
    /// [`RenderTarget::set_red_format`].
    pub red_format: bool,
    /// `options.resolutionScale`, 1 by default: the target is
    /// `Math.floor( size * resolutionScale )` of the drawing buffer.
    pub resolution_scale: f64,
}

impl Default for RttOptions {
    fn default() -> Self {
        Self {
            texture_type: TextureType::HalfFloat,
            red_format: false,
            resolution_scale: 1.0,
        }
    }
}

/// `rtt( node, null, null, options )` — a target the size of the drawing
/// buffer, scaled, of the options' type and format.
pub fn rtt_with_options(node: NodeRef, options: RttOptions) -> RttNode {
    RttNode::with_options(node, options)
}

/// `convertToTexture( node )` — three.js' "make sure this is a texture" helper.
///
/// Upstream it returns its argument untouched when the node is already a
/// texture or sample node, and `passNode.getTextureNode()` for a pass. The port
/// leaves the texture and pass cases to the type system — a
/// [`PassNode`](crate::renderer::PassNode) hands out its own texture node and a
/// `NodeRef` that is already a texture is already a texture — so this is a
/// spelling of [`rtt`] that says why the caller wants it.
///
/// It does not pass a [`SampleNode`](crate::nodes::tsl::SampleNode) through:
/// one converted to a `NodeRef` and handed here is drawn into the target at
/// `uv()` and sampled from there, where three would sample the callback
/// directly. Call the `SampleNode`'s own `sample( uv )` instead
/// (`docs/nodes.md` §70.4).
pub fn convert_to_texture(node: NodeRef) -> RttNode {
    rtt(node)
}

/// A node that holds an [`RttNode`] for as long as the graph holds it.
///
/// The renderer reaches an `RttNode` through its texture, and only for as
/// long as the node is alive (the registry is weak, so a dropped pass stops
/// being drawn). Three's graph keeps the `RTTNode` because the node *is* the
/// texture tap; the port's tap only names the texture. An inline effect that
/// makes an `rtt()` of its own and returns a plain [`NodeRef`] —
/// [`color_bleeding`](super::color_bleeding) — wraps its result in this, so
/// the quad keeps being drawn while anything still reads the result.
///
/// Its `setup` is the wrapped node, and it is cacheable as every node is, so
/// a result read more than once lands in one var. That is the WGSL three
/// emits for `colorBleeding`: the `Fn` call's `vec3` is a `nodeConst` that
/// `bayerDither` reads three times.
struct Owned {
    node: NodeRef,
    _owner: RttNode,
}

impl crate::nodes::CustomNode for Owned {
    fn type_name(&self) -> &'static str {
        "RTTNode"
    }

    fn node_type(&self) -> crate::nodes::Type {
        self.node.ty()
    }

    fn setup(&self, _builder: &crate::nodes::NodeBuilder) -> NodeRef {
        self.node.clone()
    }
}

/// `node`, holding `owner` alive; see [`Owned`].
pub(crate) fn owned_by(node: NodeRef, owner: RttNode) -> NodeRef {
    crate::nodes::tsl::custom(Owned {
        node,
        _owner: owner,
    })
}

impl RttNode {
    /// `new RTTNode( node )`.
    pub fn new(node: NodeRef) -> Self {
        Self::with_options(node, RttOptions::default())
    }

    /// `new RTTNode( node, null, null, options )`.
    pub fn with_options(node: NodeRef, options: RttOptions) -> Self {
        let render_target = RenderTarget::new_with_options(
            1,
            1,
            RenderTargetOptions {
                // `{ type: HalfFloatType, ...options }`.
                texture_type: options.texture_type,
                samples: 0,
                // Not `false`: `RenderTarget`'s own default, which `rtt()`
                // never overrides.
                depth_buffer: true,
                min_filter: TextureFilter::Linear,
                mag_filter: TextureFilter::Linear,
            },
        )
        .expect("three-rs: an rtt() render target is a HalfFloat or UnsignedByte colour type");
        if options.red_format {
            render_target.set_red_format();
        }

        // `RTTNode.setup()`: `material.fragmentNode = this.node; material.name
        // = 'RTT'`. The port builds the quad material here rather than in a
        // setup pass, as `BloomNode` does and for the same reason — each quad
        // material's fragment is built in its own `NodeBuilder` pass anyway,
        // so there is no shared context to keep it out of.
        let mut material = MeshBasicNodeMaterial::new();
        material.name = "RTT";
        material.fragment_node = Some(node);

        let node = Self(Rc::new(RttState {
            render_target,
            quad: QuadMesh::new(material),
            size: Cell::new(None),
            // `const { resolutionScale = 1 } = options`.
            resolution_scale: Cell::new(options.resolution_scale),
        }));
        crate::nodes::frame::register_texture_update(node.render_target.texture().id(), &node.0);
        node
    }

    /// `new RTTNode( node, width, height )` — a fixed-size target, which turns
    /// `autoResize` off.
    pub fn with_size(node: NodeRef, width: u32, height: u32) -> Self {
        let node = Self::new(node);
        node.size.set(Some((width, height)));
        node.set_size(width, height);
        node
    }

    /// `rtt( node, null, null, { wrapS, wrapT } )` — the sampler's address
    /// modes.
    ///
    /// `webgpu_postprocessing_anamorphic` passes `MirroredRepeatWrapping` on
    /// both axes, and it matters: its high pass reads `uv.x ± 4i / width` with
    /// `i` up to ±40, i.e. up to 0.2 **outside** `[0,1]`, so the streak either
    /// folds back on itself (mirrored) or smears the edge column (clamped).
    /// Three's dump has two samplers where a clamped target would have shared
    /// one, since the sampler cache keys on exactly this pair.
    pub fn set_wrapping(&self, wrap_s: Wrapping, wrap_t: Wrapping) {
        self.render_target.texture().set_wrapping(wrap_s, wrap_t);
    }

    /// `rttNode.setResolutionScale( scale )`.
    pub fn set_resolution_scale(&mut self, resolution_scale: f64) {
        self.resolution_scale.set(resolution_scale);
        if let Some((width, height)) = self.size.get() {
            self.set_size(width, height);
        }
    }

    /// `rttNode.getResolutionScale()`.
    pub fn resolution_scale(&self) -> f64 {
        self.resolution_scale.get()
    }

    /// `RTTNode.setSize( width, height )` — `Math.floor`, like every other
    /// resolution scale in the node system.
    pub fn set_size(&self, width: u32, height: u32) {
        self.0.set_size(width, height);
    }

    /// `renderTarget.texture`.
    pub fn texture(&self) -> Texture {
        self.render_target.texture()
    }

    /// The node itself: the target's texture sampled at `uv()`, which is the
    /// `super( renderTarget.texture, uv() )` an `RTTNode` *is*.
    pub fn node(&self) -> NodeRef {
        texture_uv(&self.render_target.texture(), uv())
    }

    /// `rttNode.sample( uvNode )` — a tap at an explicit uv.
    ///
    /// No uv matrix: `TextureNode.clone()` keeps the non-null uv node the
    /// `RTTNode` constructor passed, so `updateMatrix` stays false and the tap
    /// is a bare `textureSample( tex, sampler, uv )`.
    pub fn sample(&self, coord: NodeRef) -> NodeRef {
        texture_uv(&self.render_target.texture(), coord)
    }

    /// The quad's material, for `examples/dump_wgsl.rs` — the one caller that
    /// has to see a material three.js keeps private, because the generated
    /// WGSL is what the rung is graded on before a pixel is compared.
    #[doc(hidden)]
    pub fn quad_material(&self) -> &MeshBasicNodeMaterial {
        &self.quad.material
    }

    /// `RTTNode.autoResize` — true while no explicit size was given.
    pub fn auto_resize(&self) -> bool {
        self.size.get().is_none()
    }
}

impl RttState {
    /// `RTTNode.setSize( width, height )` — `Math.floor`, like every other
    /// resolution scale in the node system.
    fn set_size(&self, width: u32, height: u32) {
        self.render_target.set_size(
            (width as f64 * self.resolution_scale.get()).floor() as u32,
            (height as f64 * self.resolution_scale.get()).floor() as u32,
        );
    }

    /// `RTTNode.updateBefore( frame )`: resize if `autoResize`, then draw the
    /// quad into the target with the renderer's state reset around it.
    fn render_quad(&self, renderer: &mut Renderer) {
        if self.size.get().is_none() {
            let (width, height) = renderer.drawing_buffer_size();
            self.set_size(width, height);
        }

        // `resetRendererState( renderer, this._rendererState )`.
        let mut renderer = renderer.reset_state();

        renderer.set_render_target(Some(self.render_target.clone()));
        renderer.render_quad(&self.quad);

        // `restoreRendererState( renderer, this._rendererState )`.
        drop(renderer);
    }
}

impl NodeUpdate for RttState {
    /// `this.updateBeforeType = NodeUpdateType.FRAME`.
    fn update_before_type(&self) -> NodeUpdateType {
        NodeUpdateType::Frame
    }

    fn update_before(&self, renderer: &mut Renderer) -> bool {
        self.render_quad(renderer);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nodes::tsl::vec4;

    /// `autoResize` follows the drawing buffer; an explicit size does not, and
    /// the resolution scale floors.
    #[test]
    fn the_target_size_is_floored_and_scaled() {
        let node = RttNode::new(vec4(0.0, 0.0, 0.0, 0.0));
        assert!(node.auto_resize());
        node.set_size(800, 500);
        assert_eq!(node.texture().size(), (800, 500));

        let mut node = RttNode::with_size(vec4(0.0, 0.0, 0.0, 0.0), 800, 500);
        assert!(!node.auto_resize());
        // `Math.floor( 500 * 0.3 )` is 150, not 149.99999999999997's ceiling.
        node.set_resolution_scale(0.3);
        assert_eq!(node.texture().size(), (240, 150));
    }

    /// `rtt( node, null, null, { type: UnsignedByteType, format: RedFormat,
    /// resolutionScale: 0.4 } )`, `webgpu_postprocessing_fog`'s fog target:
    /// one 8-bit channel at `Math.floor( size * 0.4 )` of the drawing buffer,
    /// tapped as a `float`.
    #[test]
    fn the_options_set_the_type_format_and_scale() {
        let node = rtt_with_options(
            vec4(0.0, 0.0, 0.0, 0.0),
            RttOptions {
                texture_type: TextureType::UnsignedByte,
                red_format: true,
                resolution_scale: 0.4,
            },
        );
        assert!(node.auto_resize());
        assert_eq!(node.resolution_scale(), 0.4);
        node.set_size(800, 500);
        let texture = node.texture();
        assert_eq!(texture.size(), (320, 200));
        assert_eq!(texture.format(), wgpu::TextureFormat::R8Unorm);
        assert_eq!(node.sample(uv()).ty(), crate::nodes::Type::F32);

        // The default is three's `{ type: HalfFloatType }`, RGBA, unscaled.
        let node = rtt(vec4(0.0, 0.0, 0.0, 0.0));
        node.set_size(800, 500);
        assert_eq!(node.texture().size(), (800, 500));
        assert_eq!(node.texture().format(), wgpu::TextureFormat::Rgba16Float);
    }

    /// The wrapping reaches the texture the sampler is built from.
    #[test]
    fn the_wrapping_reaches_the_texture() {
        let node = RttNode::new(vec4(0.0, 0.0, 0.0, 0.0));
        node.set_wrapping(Wrapping::MirroredRepeat, Wrapping::MirroredRepeat);
        let texture = node.texture();
        let inner = texture.borrow();
        assert_eq!(inner.wrap_s, Wrapping::MirroredRepeat);
        assert_eq!(inner.wrap_t, Wrapping::MirroredRepeat);
    }
}
