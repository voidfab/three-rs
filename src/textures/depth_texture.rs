//! Port of `three.js/src/textures/DepthTexture.js` (rung 1 subset).
//!
//! The handle is an `Rc` so that the JS pattern in the example — one
//! `DepthTexture` referenced both by the render target and by the quad
//! material's colour node — maps across directly.

use super::TextureId;
use crate::error::Error;
use std::cell::RefCell;
use std::rc::Rc;

/// `three.js/src/constants.js` texture types, as far as the port needs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextureType {
    /// `UnsignedByteType`.
    UnsignedByte,
    /// `HalfFloatType`.
    HalfFloat,
    /// `UnsignedIntType`.
    UnsignedInt,
    /// `FloatType`.
    Float,
}

impl TextureType {
    /// Whether this type can back a render target's colour attachment.
    pub(crate) fn is_color(self) -> bool {
        matches!(self, TextureType::UnsignedByte | TextureType::HalfFloat)
    }

    /// Whether this type can back a depth attachment.
    pub(crate) fn is_depth(self) -> bool {
        matches!(self, TextureType::UnsignedInt | TextureType::Float)
    }

    /// `WebGPUTextureUtils.getFormat()` for a colour texture with
    /// `RGBAFormat` and `NoColorSpace`.
    ///
    /// `pub(crate)`: the type is checked where the caller supplies it
    /// (`RenderTarget::new_with_options`), which is what turns the mismatch
    /// into an [`Error`] rather than the panic below.
    pub(crate) fn color_gpu_format(self) -> wgpu::TextureFormat {
        match self {
            TextureType::UnsignedByte => wgpu::TextureFormat::Rgba8Unorm,
            TextureType::HalfFloat => wgpu::TextureFormat::Rgba16Float,
            other => panic!(
                "three-rs: the render target's texture type is a colour type \
                 (RenderTarget::new_with_options checks it), got {other:?}"
            ),
        }
    }
}

/// `three.js/src/constants.js` texture filters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextureFilter {
    /// `NearestFilter`.
    Nearest,
    /// `LinearFilter`.
    Linear,
}

/// The state behind a [`DepthTexture`] handle.
#[derive(Debug)]
pub struct DepthTextureInner {
    /// `texture.type` — `UnsignedIntType` or `FloatType`.
    pub texture_type: TextureType,
    /// `texture.magFilter`.
    pub mag_filter: TextureFilter,
    /// `texture.minFilter`.
    pub min_filter: TextureFilter,
    /// `texture.image.width`.
    pub width: u32,
    /// `texture.image.height`.
    pub height: u32,
    /// The GPU texture, created by the renderer when the owning render target
    /// is first used.
    pub(crate) gpu: Option<wgpu::Texture>,
    /// `depthTexture.renderTarget`, weak so the attachment cannot keep its
    /// producer alive. A second target may share this texture.
    pub(crate) render_target: Option<super::TextureOwner>,
    /// `texture.isMultisampleRenderTargetTexture` — set when the owning render
    /// target's `samples` is raised above 1, which is what makes the node
    /// builder declare the binding `texture_depth_multisampled_2d` and the
    /// bind-group layout entry `multisampled: true`.
    pub multisample: bool,
    /// Whether the GPU texture is also a copy source and destination — see
    /// `DepthTexture::set_copyable`.
    pub copyable: bool,
    /// `texture.image.depth` — the number of array layers, `1` for an
    /// ordinary depth texture. More than one makes it an array texture
    /// (`isArrayTexture`), bound as `texture_depth_2d_array` and read one
    /// layer at a time (`TileShadowNode`'s `ShadowDepthArrayTexture`).
    pub depth: u32,
    /// `texture.compareFunction` when the texture is read as a shadow map —
    /// `None` is `ShadowNode.setupRenderTarget()`'s `LessEqualCompare`;
    /// `TileShadowNode` sets `LessCompare`.
    pub compare_function: Option<wgpu::CompareFunction>,
}

/// three.js' `DepthTexture`.
#[derive(Clone)]
pub struct DepthTexture(Rc<RefCell<DepthTextureInner>>, TextureId);

/// The id is identity, not content: leaving it out keeps the `Debug` of a
/// binding description — what `examples/dump_wgsl.rs` prints beside the WGSL —
/// a function of the texture itself.
impl std::fmt::Debug for DepthTexture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("DepthTexture").field(&self.0).finish()
    }
}

impl Default for DepthTexture {
    fn default() -> Self {
        Self::new()
    }
}

impl DepthTexture {
    /// `depthTexture.dispose()` — drops this handle, and nothing more: a texture
    /// handle is an `Rc`, so the renderer frees the GPU side once every handle
    /// is gone, at the top of the next render (`docs/scene-graph.md`,
    /// "Identity and eviction"). Dropping the handle does the same; this
    /// exists so three.js code ports line for line.
    pub fn dispose(self) {}

    /// `new DepthTexture()`: `UnsignedIntType`, `NearestFilter`, no size yet.
    pub fn new() -> Self {
        Self(
            Rc::new(RefCell::new(DepthTextureInner {
                texture_type: TextureType::UnsignedInt,
                mag_filter: TextureFilter::Nearest,
                min_filter: TextureFilter::Nearest,
                width: 0,
                height: 0,
                gpu: None,
                render_target: None,
                multisample: false,
                copyable: false,
                depth: 1,
                compare_function: None,
            })),
            TextureId::next(),
        )
    }

    /// `new DepthTexture( width, height, …, depth )` with `depth` array
    /// layers: what `TileShadowNode.init()` makes for its tiles, one layer
    /// each. `depth` is at least 1.
    pub fn new_array(width: u32, height: u32, depth: u32) -> Self {
        let texture = Self::new();
        {
            let mut inner = texture.0.borrow_mut();
            inner.width = width;
            inner.height = height;
            inner.depth = depth.max(1);
        }
        texture
    }

    /// `texture.image.depth` — the number of array layers.
    pub fn depth(&self) -> u32 {
        self.0.borrow().depth
    }

    /// `texture.isArrayTexture` — `image.depth > 1`.
    pub fn is_array(&self) -> bool {
        self.depth() > 1
    }

    /// `depthTexture.compareFunction = compare` — the comparison a shadow
    /// read makes. `ShadowNode`'s own maps keep `LessEqualCompare`.
    pub fn set_compare_function(&self, compare: wgpu::CompareFunction) {
        self.0.borrow_mut().compare_function = Some(compare);
    }

    /// `texture.compareFunction`, `LessEqualCompare` when unset.
    pub fn compare_function(&self) -> wgpu::CompareFunction {
        self.0
            .borrow()
            .compare_function
            .unwrap_or(wgpu::CompareFunction::LessEqual)
    }

    /// `depthTexture.minFilter = depthTexture.magFilter = LinearFilter` —
    /// what `ShadowNode.setupRenderTarget()` sets for PCF, so that the
    /// comparison sampler gives four bilinear-weighted comparisons per tap.
    pub fn set_filters(&self, min_filter: TextureFilter, mag_filter: TextureFilter) {
        let mut inner = self.0.borrow_mut();
        inner.min_filter = min_filter;
        inner.mag_filter = mag_filter;
    }

    /// `texture.isMultisampleRenderTargetTexture`, which
    /// `RenderTarget::set_samples` keeps in step with the target's sample
    /// count. A multisampled depth attachment is never resolved — the fog
    /// composite reads sample 0 of it directly.
    pub fn set_multisample(&self, multisample: bool) {
        let mut inner = self.0.borrow_mut();
        if inner.multisample != multisample {
            inner.multisample = multisample;
            inner.gpu = None;
        }
    }

    /// Let this depth texture be copied from and into
    /// (`COPY_SRC | COPY_DST`): `TRAANode` copies the scene pass's depth into
    /// its history's every frame. Off by default, so the usage of every other
    /// depth attachment is what it was. Drops the GPU texture if it was
    /// created without the flags.
    pub(crate) fn set_copyable(&self) {
        let mut inner = self.0.borrow_mut();
        if !inner.copyable {
            inner.copyable = true;
            inner.gpu = None;
        }
    }

    /// Whether this depth texture is a multisampled render-target attachment.
    pub fn is_multisample(&self) -> bool {
        self.0.borrow().multisample
    }

    /// `depthTexture.type = type`. Errors rather than deferring the failure to
    /// the pass that would have used the texture: only `UnsignedIntType` and
    /// `FloatType` have a depth format.
    pub fn set_type(&self, texture_type: TextureType) -> Result<(), Error> {
        if !texture_type.is_depth() {
            return Err(Error::UnsupportedTextureType {
                what: "depth",
                texture_type,
            });
        }

        self.0.borrow_mut().texture_type = texture_type;

        Ok(())
    }

    /// `texture.type`.
    pub fn texture_type(&self) -> TextureType {
        self.0.borrow().texture_type
    }

    /// `WebGPUTextureUtils.getFormat()` for `DepthFormat`.
    ///
    /// `pub(crate)`: [`Self::set_type`] is the only way in and it rejects a
    /// non-depth type, so the panic below is an invariant.
    pub(crate) fn gpu_format(&self) -> wgpu::TextureFormat {
        match self.texture_type() {
            TextureType::UnsignedInt => wgpu::TextureFormat::Depth24Plus,
            TextureType::Float => wgpu::TextureFormat::Depth32Float,
            other => panic!(
                "three-rs: the depth texture's type is a depth type \
                 (DepthTexture::set_type checks it), got {other:?}"
            ),
        }
    }

    /// `texture.id` — unique per texture, stable for its lifetime.
    pub fn id(&self) -> usize {
        self.1.get()
    }

    /// How many handles share this texture — how the reflector registry
    /// tells a reflector some graph samples through its depth node.
    pub(crate) fn handle_count(&self) -> usize {
        Rc::strong_count(&self.0)
    }

    /// The handle's liveness, without the handle; see [`TextureOwner`].
    ///
    /// [`TextureOwner`]: super::TextureOwner
    pub(crate) fn owner(&self) -> super::TextureOwner {
        Rc::downgrade(&self.0) as super::TextureOwner
    }

    pub(crate) fn inner(&self) -> &RefCell<DepthTextureInner> {
        &self.0
    }
}
