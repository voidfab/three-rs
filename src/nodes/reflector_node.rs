//! Port of `three.js/src/nodes/utils/ReflectorNode.js`: `reflector()`, a
//! planar mirror.
//!
//! Three splits it in two. `ReflectorNode` is a `TextureNode` whose uv is
//! `screenUV.flipX()`; `ReflectorBaseNode` holds the virtual cameras and render
//! targets and, as an `updateBefore` node of type `RENDER`, renders the scene
//! from the mirrored camera into a target before the object that carries it is
//! drawn, then points the texture node's `value` at that target.
//!
//! The port keeps the split. [`ReflectorNode`] is what the page holds: its
//! [`uv_node`](ReflectorNode::uv_node) is public to be reassigned exactly as
//! the page does (`groundReflector.uvNode = groundReflector.uvNode.add( … )`),
//! and [`ReflectorNode::node`] is the `TextureNode` a material's graph takes.
//! [`Reflector`] is `ReflectorBaseNode`; the renderer runs its
//! `updateBefore()` (`Renderer::update_reflectors`, `src/renderer/reflector.rs`),
//! because that is a nested `renderer.render()`.
//!
//! **Divergence** (`docs/nodes.md` §55): three samples one module-level
//! `_defaultRT.texture` from every reflector and rewrites `textureNode.value`
//! in place; a draw binds whatever `value` is when it is recorded. The port's
//! bindings are resolved from the program, so each reflector has its own
//! default texture, which the renderer finds in this module's registry and
//! replaces, per draw, with the `value` the reflector had when that draw's
//! object came up in the render list. The draw sees the texture three's
//! would.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::cameras::PerspectiveCamera;
use crate::core::{Object3D, ObjectRef, WeakObjectRef};
use crate::nodes::tsl::{pass_depth_texture_uv, screen_uv, texture_uv};
use crate::nodes::NodeRef;
use crate::renderer::RenderTarget;
use crate::textures::{DepthTexture, Texture};

/// `reflector( parameters )`'s options.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ReflectorParameters {
    /// `target` — `new Object3D()` when `None`.
    pub target: Option<ObjectRef>,
    /// `resolutionScale`.
    pub resolution_scale: f64,
    /// `bounces` — whether this reflector renders while another one is
    /// rendering.
    pub bounces: bool,
    /// `samples` — the internal render target's MSAA sample count.
    pub samples: u32,
    /// `generateMipmaps` — give each mirrored camera's render target a full
    /// mip chain (`LinearMipMapLinearFilter`), regenerated after every
    /// reflection render, so a material can read the reflection blurred
    /// (`textureBicubic( reflection, … )` in `webgpu_reflection_roughness`).
    pub generate_mipmaps: bool,
    /// `depth` — give each mirrored camera's render target a `DepthTexture`,
    /// read through [`ReflectorNode::depth_node`]
    /// (`webgpu_reflection_blurred` masks its blurred reflection by it).
    pub depth: bool,
}

impl Default for ReflectorParameters {
    fn default() -> Self {
        Self {
            target: None,
            resolution_scale: 1.0,
            bounces: true,
            samples: 0,
            generate_mipmaps: false,
            depth: false,
        }
    }
}

/// `ReflectorBaseNode`'s state.
pub struct ReflectorBase {
    /// `target` — the object whose world transform is the mirror plane: its
    /// position is a point on the plane and its +Z the normal.
    pub target: ObjectRef,
    /// `resolutionScale`.
    pub resolution_scale: f64,
    /// `bounces`.
    pub bounces: bool,
    /// `samples`.
    pub samples: u32,
    /// `generateMipmaps`.
    pub generate_mipmaps: bool,
    /// `depth`.
    pub depth: bool,
    /// `forceUpdate`.
    pub force_update: bool,
    /// `hasOutput`.
    pub has_output: bool,
    /// `virtualCameras`, keyed on the id of the camera being mirrored.
    pub(crate) virtual_cameras: HashMap<u32, PerspectiveCamera>,
    /// `renderTargets`, keyed on the id of the *virtual* camera.
    pub(crate) render_targets: HashMap<u32, RenderTarget>,
    /// `_defaultRT` — what the texture node samples before this reflector has
    /// rendered anything. One per reflector here; see the module docs.
    pub(crate) default_render_target: RenderTarget,
    /// `textureNode.value`.
    pub(crate) value: Texture,
    /// `textureNode.getDepthNode().value` — the default target's depth
    /// texture until the reflector renders, then the mirrored camera's.
    /// `None` without `depth`.
    pub(crate) depth_value: Option<DepthTexture>,
    /// The object [`ReflectorNode::add_target_on_setup`] defers
    /// `object.add( target )` to, until the reflector is first set up.
    pub(crate) add_target_to: Option<WeakObjectRef>,
}

impl std::fmt::Debug for ReflectorBase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReflectorBase")
            .field("resolution_scale", &self.resolution_scale)
            .field("bounces", &self.bounces)
            .field("samples", &self.samples)
            .field("virtual_cameras", &self.virtual_cameras.len())
            .finish_non_exhaustive()
    }
}

/// `ReflectorBaseNode` — a shared handle, as a JS object is.
#[derive(Clone, Debug)]
pub struct Reflector(Rc<RefCell<ReflectorBase>>);

impl Reflector {
    /// Borrows the shared [`ReflectorBase`].
    pub fn borrow(&self) -> std::cell::Ref<'_, ReflectorBase> {
        self.0.borrow()
    }

    /// Mutably borrows the shared [`ReflectorBase`].
    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, ReflectorBase> {
        self.0.borrow_mut()
    }

    /// Identity, for the renderer's once-per-render bookkeeping.
    pub(crate) fn key(&self) -> usize {
        Rc::as_ptr(&self.0) as *const u8 as usize
    }

    /// The id of the texture the texture node was built over — the binding
    /// the renderer swaps for [`value`](Self::value).
    pub(crate) fn default_texture_id(&self) -> usize {
        self.0.borrow().default_render_target.texture().id()
    }

    /// `textureNode.value`.
    pub fn value(&self) -> Texture {
        self.0.borrow().value.clone()
    }

    /// The id of the depth texture the depth node was built over — the
    /// default target's — when the reflector was made with `depth`.
    pub(crate) fn default_depth_texture_id(&self) -> Option<usize> {
        self.0
            .borrow()
            .default_render_target
            .depth_texture()
            .map(|texture| texture.id())
    }

    /// `textureNode.getDepthNode().value`.
    pub fn depth_value(&self) -> Option<DepthTexture> {
        self.0.borrow().depth_value.clone()
    }
}

thread_local! {
    /// Default texture id → reflector, so the renderer can tell a reflector's
    /// binding from any other texture's.
    ///
    /// The entries are strong. In three the material graph keeps the
    /// `ReflectorBaseNode` alive through the `ReflectorNode` it holds; here
    /// the graph holds only the texture node over the default texture, so the
    /// registry keeps the reflector until nothing but the reflector itself
    /// holds that texture any more ([`prune`]).
    static REGISTRY: RefCell<HashMap<usize, Rc<RefCell<ReflectorBase>>>> =
        RefCell::new(HashMap::new());
    /// `const _defaultUV = screenUV.flipX()` — one node for every reflector.
    static DEFAULT_UV: NodeRef = screen_uv().flip_x();
}

impl ReflectorBase {
    /// Whether anything outside this reflector — a material graph, a built
    /// program's bindings — still holds its default texture, or with `depth`
    /// its default depth texture (a graph may read the depth node alone).
    fn is_sampled(&self) -> bool {
        let texture = self.default_render_target.texture();
        // This clone, the render target's own handle, and `value` when it is
        // still the default texture.
        let own = 2 + usize::from(self.value.id() == texture.id());
        texture.handle_count() > own
            || self
                .default_render_target
                .depth_texture()
                .is_some_and(|depth| {
                    // The same three, for the depth texture and `depth_value`.
                    let own = 2 + usize::from(
                        self.depth_value.as_ref().map(DepthTexture::id) == Some(depth.id()),
                    );
                    depth.handle_count() > own
                })
    }
}

/// Drops every reflector nothing samples any more.
fn prune(registry: &mut HashMap<usize, Rc<RefCell<ReflectorBase>>>) {
    registry.retain(|_, base| base.try_borrow().map_or(true, |base| base.is_sampled()));
}

/// The reflector whose default texture is `texture_id`, if there is one.
pub(crate) fn lookup(texture_id: usize) -> Option<Reflector> {
    REGISTRY.with(|registry| registry.borrow().get(&texture_id).cloned().map(Reflector))
}

/// Whether any reflector is still sampled — the renderer skips the per-item
/// lookup entirely on every page that has none.
pub(crate) fn any() -> bool {
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        prune(&mut registry);
        !registry.is_empty()
    })
}

/// `reflectorNode.getDepthNode()` — a second `ReflectorNode` over the
/// default target's `depthTexture`, sharing the reflector: the renderer swaps
/// its binding for the mirrored camera's depth texture as it swaps the
/// colour. A depth texture is unfilterable, so a read is three's
/// `textureLoad` at the uv's texel, with no sampler and (as every
/// `ReflectorNode`, `setUpdateMatrix( false )`) no uv matrix.
#[derive(Clone, Debug)]
pub struct ReflectorDepthNode {
    /// `uvNode` — `screenUV.flipX()`, the depth node's own default.
    pub uv_node: NodeRef,
    depth_texture: DepthTexture,
}

impl ReflectorDepthNode {
    /// The node as a graph uses it: the depth at [`uv_node`](Self::uv_node).
    pub fn node(&self) -> NodeRef {
        pass_depth_texture_uv(&self.depth_texture, self.uv_node.clone())
    }

    /// `depthNode.sample( uv )`: the depth at `uv`.
    pub fn sample(&self, uv: impl Into<NodeRef>) -> NodeRef {
        pass_depth_texture_uv(&self.depth_texture, uv.into())
    }
}

impl From<&ReflectorDepthNode> for NodeRef {
    fn from(node: &ReflectorDepthNode) -> Self {
        node.node()
    }
}

/// `ReflectorNode` — the `TextureNode` half.
#[derive(Clone, Debug)]
pub struct ReflectorNode {
    /// `uvNode` — `screenUV.flipX()` until the page reassigns it.
    pub uv_node: NodeRef,
    reflector: Reflector,
}

impl ReflectorNode {
    /// `reflectorNode.reflector`.
    pub fn reflector(&self) -> &Reflector {
        &self.reflector
    }

    /// `reflectorNode.target` — add it to the mirror's mesh
    /// (`plane.add( groundReflector.target )`).
    pub fn target(&self) -> ObjectRef {
        self.reflector.0.borrow().target.clone()
    }

    /// `object.add( reflectorNode.target )` run when the reflector is first
    /// set up rather than now — for a mirror created inside a `colorNode`
    /// `Fn()`, whose body three runs when the material is first built
    /// (`WaterMesh`). That build is part of the first frame's render, after
    /// the scene's `updateMatrixWorld()`, so the frame's mirror is placed by
    /// the target's matrixWorld as it stands then — identity, with +Z as the
    /// normal — and only the next frame's sees the target where the object
    /// puts it. The renderer does the add in `update_reflectors`, just before
    /// the reflector's first `updateBefore()`.
    pub fn add_target_on_setup(&self, object: &ObjectRef) {
        self.reflector.0.borrow_mut().add_target_to = Some(object.downgrade());
    }

    /// The texture the node was built over — `_defaultRT.texture`, which the
    /// renderer swaps for the reflection on every draw that samples it — for
    /// the TSL functions that take a map rather than a texture node:
    /// `textureBicubic( reflection, strength )` is
    /// `texture_bicubic( &reflection.texture(), reflection.uv_node.clone(),
    /// strength )` (`webgpu_reflection_roughness`).
    pub fn texture(&self) -> Texture {
        self.reflector.0.borrow().default_render_target.texture()
    }

    /// The node itself, as a material graph uses it: a sample of the
    /// reflection at [`uv_node`](Self::uv_node). `setUpdateMatrix( false )`,
    /// so no uv transform.
    pub fn node(&self) -> NodeRef {
        let texture = self.reflector.0.borrow().default_render_target.texture();
        texture_uv(&texture, self.uv_node.clone())
    }

    /// `reflectorNode.sample( uv )` — the reflection at `uv`: a clone of the
    /// node with that uv (`ReflectorNode.clone()` keeps
    /// `setUpdateMatrix( false )`, so still no uv transform).
    pub fn sample(&self, uv: impl Into<NodeRef>) -> NodeRef {
        let texture = self.reflector.0.borrow().default_render_target.texture();
        texture_uv(&texture, uv.into())
    }

    /// `reflectorNode.getDepthNode()` — the mirror's depth, for a reflector
    /// made with `depth: true`; `None` otherwise, where three throws.
    pub fn depth_node(&self) -> Option<ReflectorDepthNode> {
        let depth_texture = self
            .reflector
            .0
            .borrow()
            .default_render_target
            .depth_texture()?;
        Some(ReflectorDepthNode {
            uv_node: DEFAULT_UV.with(|uv| uv.clone()),
            depth_texture,
        })
    }
}

impl From<&ReflectorNode> for NodeRef {
    fn from(node: &ReflectorNode) -> Self {
        node.node()
    }
}

/// `reflector( parameters )`.
pub fn reflector(parameters: ReflectorParameters) -> ReflectorNode {
    // `const _defaultRT = new RenderTarget()`; `setup()` resizes it to the
    // drawing buffer before it can be sampled.
    let default_render_target = RenderTarget::new(1, 1);
    let value = default_render_target.texture();
    let texture_id = value.id();
    // `_defaultRT.depthTexture = new DepthTexture( 1, 1 )` — one shared by
    // every reflector in three; one each here, as the colour is.
    let depth_value = parameters.depth.then(|| {
        default_render_target.set_depth_texture(DepthTexture::new());
        default_render_target
            .depth_texture()
            .expect("three-rs: just set")
    });
    let depth_texture_id = depth_value.as_ref().map(DepthTexture::id);

    let base = Rc::new(RefCell::new(ReflectorBase {
        target: parameters
            .target
            .unwrap_or_else(|| Object3D::default().into_node()),
        resolution_scale: parameters.resolution_scale,
        bounces: parameters.bounces,
        samples: parameters.samples,
        generate_mipmaps: parameters.generate_mipmaps,
        depth: parameters.depth,
        force_update: false,
        has_output: false,
        virtual_cameras: HashMap::new(),
        render_targets: HashMap::new(),
        default_render_target,
        value,
        depth_value,
        add_target_to: None,
    }));

    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        registry.insert(texture_id, base.clone());
        if let Some(depth_texture_id) = depth_texture_id {
            registry.insert(depth_texture_id, base.clone());
        }
    });

    ReflectorNode {
        uv_node: DEFAULT_UV.with(|uv| uv.clone()),
        reflector: Reflector(base),
    }
}
