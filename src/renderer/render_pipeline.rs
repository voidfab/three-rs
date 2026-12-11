//! Port of `three.js/src/renderers/common/RenderPipeline.js` (`PostProcessing`
//! is a deprecated subclass of it).
//!
//! A `RenderPipeline` is a `QuadMesh` whose material's `fragmentNode` is the
//! user's `outputNode` wrapped in `renderOutput( outputNode, toneMapping,
//! outputColorSpace )`. `render()` neutralises the renderer's tone mapping and
//! output colour space for the duration of the quad's draw, so
//! `Renderer.needsFrameBufferTarget` is false and the quad draws straight into
//! the canvas — the colour transform lives in the quad's own shader instead of
//! in a second output pass.
//!
//! Before/after hooks ([`RenderPipeline::on_before_render`],
//! [`RenderPipeline::on_after_render`]) are three's `OnBeforeRenderPipeline` /
//! `OnAfterRenderPipeline` events: closures run around the quad's draw, which
//! is where `TRAANode` jitters the camera and clears the jitter again. A render
//! that builds the quad runs only the after-hooks, as three's does.

use crate::materials::{render_output, MeshBasicNodeMaterial, ToneMapping};
use crate::nodes::NodeRef;
use crate::objects::QuadMesh;

use super::Renderer;

/// A render-pipeline hook: three's `OnBeforeRenderPipeline( callback )` /
/// `OnAfterRenderPipeline( callback )` callback. It is handed the renderer; a
/// hook that jitters a camera captures that camera itself (three's TRAA
/// closes over `this`, which holds its camera).
type RenderPipelineHook = Box<dyn FnMut(&mut Renderer)>;

/// `new RenderPipeline()` — the quad that applies tone mapping and colour
/// space conversion on the way to the canvas; see the module docs.
pub struct RenderPipeline {
    /// `renderPipeline.outputNode`.
    pub output_node: Option<NodeRef>,
    /// `renderPipeline.outputColorTransform`, default true.
    pub output_color_transform: bool,
    quad_mesh: QuadMesh,
    /// What the quad material's `fragmentNode` was last built from: the
    /// `outputNode`'s identity, `outputColorTransform` and the renderer's
    /// tone mapping (`_update()` compares `this._toneMapping !==
    /// this.renderer.toneMapping` and sets `needsUpdate`). `_updateContext()`
    /// assigns the node every render; here the assignment — a fresh
    /// `renderOutput( … )` graph — happens only when either changed, with
    /// `needsUpdate` set alongside, so a steady frame's program is a cache
    /// hit rather than a rebuild.
    built_for: Option<(usize, bool, ToneMapping)>,
    /// `_contextData.onBeforePipelineCallbacks`.
    before_render: Vec<RenderPipelineHook>,
    /// `_contextData.onAfterPipelineCallbacks`.
    after_render: Vec<RenderPipelineHook>,
    /// `renderPipelineState.viewOffsetOwner !== undefined` — whether a node
    /// already jitters this pipeline's camera. See
    /// [`claim_view_offset`](Self::claim_view_offset).
    view_offset_owned: bool,
}

impl Default for RenderPipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderPipeline {
    /// `new RenderPipeline()`.
    pub fn new() -> Self {
        let mut material = MeshBasicNodeMaterial::new();
        material.name = "RenderPipeline";
        Self {
            output_node: None,
            output_color_transform: true,
            quad_mesh: QuadMesh::new(material),
            built_for: None,
            before_render: Vec::new(),
            after_render: Vec::new(),
            view_offset_owned: false,
        }
    }

    /// `OnBeforeRenderPipeline( callback )`: run `hook` at the start of every
    /// [`render`](Self::render), after the output node is (re)assigned and
    /// before the renderer's tone mapping is neutralised. Hooks run in the
    /// order they were added.
    ///
    /// three collects these from `EventNode`s while the pipeline's quad
    /// material builds, into a context that `_updateContext()` recreates, so a
    /// new `outputNode` drops the old hooks and its own nodes register fresh
    /// ones. The port has no builder context to collect into: the node that
    /// needs a hook (TRAA, issue #165) adds it here when it is built, and it
    /// stays for the pipeline's life. What three's timing makes of that is
    /// kept: a render that (re)builds the quad runs no before-hook, since
    /// three's list is empty until the build inside that render fills it.
    pub fn on_before_render(&mut self, hook: RenderPipelineHook) {
        self.before_render.push(hook);
    }

    /// `OnAfterRenderPipeline( callback )`: run `hook` at the end of every
    /// [`render`](Self::render), after the renderer's tone mapping and output
    /// colour space are restored. Hooks run in the order they were added.
    pub fn on_after_render(&mut self, hook: RenderPipelineHook) {
        self.after_render.push(hook);
    }

    /// `TRAANode.setup()`'s guard: `if ( renderPipelineState.viewOffsetOwner
    /// === undefined ) renderPipelineState.viewOffsetOwner = this`. True for
    /// the first caller, which then owns the camera's view offset and installs
    /// the hooks that set and clear it; false for every later one, so two
    /// TRAA nodes in one pipeline jitter the camera once per frame, not twice.
    pub fn claim_view_offset(&mut self) -> bool {
        !std::mem::replace(&mut self.view_offset_owned, true)
    }

    /// `RenderPipeline.render()`.
    pub fn render(&mut self, renderer: &mut Renderer) {
        // `_updateContext()`.
        let output_node = self
            .output_node
            .clone()
            .expect("three-rs: RenderPipeline.outputNode is not set");

        // `_update()` reads the renderer's tone mapping *before*
        // `render()` neutralises it, so the transform the quad bakes in is
        // the one the application set — that is how the radial-blur example's
        // `NeutralToneMapping` reaches the post-processing shader.
        let tone_mapping = renderer.tone_mapping;
        let built_for = (output_node.key(), self.output_color_transform, tone_mapping);
        let rebuilt = self.built_for != Some(built_for);
        if rebuilt {
            self.quad_mesh.material.fragment_node = Some(if self.output_color_transform {
                render_output(output_node, tone_mapping)
            } else {
                output_node
            });
            self.quad_mesh.material.set_needs_update();
            self.built_for = Some(built_for);
        }

        // `for ( const callback of this._contextData.onBeforePipelineCallbacks
        // ) callback()`: `_updateContext()` has just made both lists empty, and
        // the nodes that own hooks push into them from `setup()`, while the
        // quad's material builds inside the draw below. So on a render that
        // rebuilds the quad — the first, and any after a new `outputNode` —
        // the before-list is still empty when it is walked, and only the
        // after-hooks run: three's first TRAA frame is drawn unjittered, and
        // its `clearViewOffset()` still moves the jitter index on.
        if !rebuilt {
            for hook in &mut self.before_render {
                hook(renderer);
            }
        }

        // `renderer.toneMapping = NoToneMapping; renderer.outputColorSpace =
        // workingColorSpace;` — restored after the draw.
        let quad = &self.quad_mesh;
        renderer.with_neutral_output(|renderer| renderer.render_quad(quad));

        for hook in &mut self.after_render {
            hook(renderer);
        }
    }
}
