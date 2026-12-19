//! Ports of `three.js/src/textures/Data3DTexture.js` and
//! `src/renderers/common/Storage3DTexture.js` — the two volume textures.
//!
//! One Rust type covers both, the way `Texture` covers `StorageTexture`: they
//! differ in their constructor defaults and in whether the GPU texture is
//! created with `STORAGE_BINDING`, and nothing else the port reads.
//!
//! - `Data3DTexture` holds CPU bytes, is `NearestFilter` on both filters,
//!   `ClampToEdgeWrapping` on all three axes, `generateMipmaps = false`,
//!   `flipY = false` and `unpackAlignment = 1`. `webgpu_volume_perlin` sets
//!   `format = RedFormat` and both filters to `LinearFilter` on it.
//! - `Storage3DTexture` holds no bytes — a compute kernel writes it — and is
//!   `LinearFilter` on both filters with `mipmapsAutoUpdate = false`.
//!
//! Sampled, either is a `texture_3d<f32>` read through `texture3D()`
//! ([`crate::nodes::tsl::texture_3d`]); stored to, a
//! `texture_storage_3d<format, access>` ([`crate::nodes::tsl::texture_store`]).

use super::texture::DataLen;
use super::{MinFilter, TextureFilter, TextureId, Wrapping};
use std::cell::{Ref, RefCell};
use std::rc::Rc;

/// The state behind a [`Data3DTexture`] handle.
pub struct Data3DTextureInner {
    /// `image.width`.
    pub width: u32,
    /// `image.height`.
    pub height: u32,
    /// `image.depth`.
    pub depth: u32,
    /// `image.data`, tightly packed texel rows, slice after slice — the
    /// `Uint8Array` of `webgpu_volume_perlin` for an `r8unorm` texture. `None`
    /// for a storage texture, which the GPU fills.
    pub data: Option<Vec<u8>>,
    /// `texture.format` + `texture.type`, spelled as the GPU format
    /// `WebGPUTextureUtils.getFormat()` would pick.
    pub format: wgpu::TextureFormat,
    /// `texture.magFilter`.
    pub mag_filter: TextureFilter,
    /// `texture.minFilter`.
    pub min_filter: MinFilter,
    /// `texture.wrapS`.
    pub wrap_s: Wrapping,
    /// `texture.wrapT`.
    pub wrap_t: Wrapping,
    /// `texture.wrapR` — the third axis, unique to a volume texture.
    pub wrap_r: Wrapping,
    /// `texture.isStorageTexture` — created with `STORAGE_BINDING` and bound
    /// as `texture_storage_3d` by `storageTexture()` / `textureStore()`.
    pub is_storage: bool,
    /// `texture.isRenderTargetTexture` — a `RenderTarget3D`'s colour
    /// attachment: created with `RENDER_ATTACHMENT`, drawn into a slice at a
    /// time, never uploaded to.
    pub is_render_target: bool,
    /// `texture.generateMipmaps`: allocate the whole mip chain. Only a
    /// storage texture sets it (`webgpu_vxgi`'s volumes), and kernels write
    /// its levels; nothing generates them.
    pub generate_mipmaps: bool,
    /// `texture.version`, bumped by `needsUpdate = true`.
    pub version: u32,
    uploaded: u32,
    pub(crate) gpu: Option<wgpu::Texture>,
}

impl Data3DTextureInner {
    /// See [`Data3DTexture::mip_level_count`].
    pub fn mip_level_count(&self) -> u32 {
        if self.generate_mipmaps {
            self.width.max(self.height).max(self.depth).ilog2() + 1
        } else {
            1
        }
    }
}

/// Cloning is a handle copy, as in JS.
#[derive(Clone)]
pub struct Data3DTexture(Rc<RefCell<Data3DTextureInner>>, TextureId);

impl std::fmt::Debug for Data3DTexture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Data3DTexture").field(&self.0).finish()
    }
}

impl Data3DTexture {
    /// `data3DTexture.dispose()` — drops this handle, and nothing more: a texture
    /// handle is an `Rc`, so the renderer frees the GPU side once every handle
    /// is gone, at the top of the next render (`docs/scene-graph.md`,
    /// "Identity and eviction"). Dropping the handle does the same; this
    /// exists so three.js code ports line for line.
    pub fn dispose(self) {}

    /// `new Data3DTexture( data, width, height, depth )` with
    /// `texture.format` already applied as `format`: `RedFormat` +
    /// `UnsignedByteType` is [`wgpu::TextureFormat::R8Unorm`], the default
    /// `RGBAFormat` is [`wgpu::TextureFormat::Rgba8Unorm`].
    ///
    /// Panics if `data` is not exactly `width * height * depth` texels of
    /// `format` — a short volume would shear every slice after the first.
    pub fn new(
        data: Vec<u8>,
        width: u32,
        height: u32,
        depth: u32,
        format: wgpu::TextureFormat,
    ) -> Self {
        let texel = format
            .block_copy_size(None)
            .expect("three-rs: the texture format has no single block size");
        assert_eq!(
            data.len(),
            (width * height * depth * texel) as usize,
            "three-rs: a {width}x{height}x{depth} {format:?} Data3DTexture holds {} bytes",
            width * height * depth * texel
        );
        Self::with(Some(data), width, height, depth, format, false)
    }

    /// `new Storage3DTexture( width, height, depth )`: `rgba8unorm` until
    /// [`set_format`](Self::set_format) says otherwise (`texture.type =
    /// HalfFloatType` is `rgba16float`), `LinearFilter` on both filters.
    ///
    /// `mipmapsAutoUpdate = false`, and the port allocates one level unless
    /// [`set_generate_mipmaps`](Self::set_generate_mipmaps) asks for the
    /// chain: three allocates the chain for `generateMipmaps` and leaves it
    /// empty, and a page that reads past level 0 (`webgpu_vxgi`) fills it
    /// with kernels.
    pub fn storage(width: u32, height: u32, depth: u32) -> Self {
        let texture = Self::with(
            None,
            width,
            height,
            depth,
            wgpu::TextureFormat::Rgba8Unorm,
            true,
        );
        {
            let mut inner = texture.0.borrow_mut();
            inner.mag_filter = TextureFilter::Linear;
            inner.min_filter = MinFilter::Linear;
        }
        texture
    }

    /// A `RenderTarget3D`'s attachment (`new Data3DTexture( null, width,
    /// height, depth )` with `isRenderTargetTexture = true`); see
    /// [`RenderTarget::new_3d`](crate::renderer::RenderTarget::new_3d).
    pub(crate) fn render_target(
        width: u32,
        height: u32,
        depth: u32,
        format: wgpu::TextureFormat,
    ) -> Self {
        let texture = Self::with(None, width, height, depth, format, false);
        texture.0.borrow_mut().is_render_target = true;
        texture
    }

    fn with(
        data: Option<Vec<u8>>,
        width: u32,
        height: u32,
        depth: u32,
        format: wgpu::TextureFormat,
        is_storage: bool,
    ) -> Self {
        Self(
            Rc::new(RefCell::new(Data3DTextureInner {
                width,
                height,
                depth,
                data,
                format,
                mag_filter: TextureFilter::Nearest,
                min_filter: MinFilter::Nearest,
                wrap_s: Wrapping::ClampToEdge,
                wrap_t: Wrapping::ClampToEdge,
                wrap_r: Wrapping::ClampToEdge,
                is_storage,
                is_render_target: false,
                generate_mipmaps: false,
                version: 1,
                uploaded: 0,
                gpu: None,
            })),
            TextureId::next(),
        )
    }

    /// `texture.id` — unique per texture, stable for its lifetime.
    pub fn id(&self) -> usize {
        self.1.get()
    }

    /// The liveness handle the renderer's caches sweep on; see
    /// [`TextureOwner`].
    ///
    /// [`TextureOwner`]: super::TextureOwner
    pub(crate) fn owner(&self) -> super::TextureOwner {
        Rc::downgrade(&self.0) as super::TextureOwner
    }

    /// Borrows the texture's data, size, format and sampling state.
    pub fn borrow(&self) -> Ref<'_, Data3DTextureInner> {
        self.0.borrow()
    }

    /// `( image.width, image.height, image.depth )`.
    pub fn size(&self) -> (u32, u32, u32) {
        let inner = self.0.borrow();
        (inner.width, inner.height, inner.depth)
    }

    /// The GPU format `texture.format` / `texture.type` was translated to.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.0.borrow().format
    }

    /// `texture.generateMipmaps = true` on a `Storage3DTexture`, before its
    /// first use: the GPU texture gets every level down to 1x1x1
    /// ([`mip_level_count`](Self::mip_level_count)), for kernels to fill
    /// through [`StorageTextureNode::set_mip_level`] and materials to read
    /// through `texture3D( t, uv, level )`. `mipmapsAutoUpdate` stays false:
    /// the port, like three, generates no 3-D mips itself.
    ///
    /// [`StorageTextureNode::set_mip_level`]: crate::nodes::tsl::StorageTextureNode::set_mip_level
    pub fn set_generate_mipmaps(&self, generate_mipmaps: bool) {
        let mut inner = self.0.borrow_mut();
        assert!(
            inner.gpu.is_none(),
            "three-rs: generateMipmaps changed after the 3D texture's first use"
        );
        assert!(
            !generate_mipmaps || inner.is_storage,
            "three-rs: only a Storage3DTexture has a mip chain in the port"
        );
        inner.generate_mipmaps = generate_mipmaps;
    }

    /// The levels the GPU texture has: `getMipLevels()`'s
    /// `floor( log2( max( width, height, depth ) ) ) + 1` with
    /// `generateMipmaps`, else 1.
    pub fn mip_level_count(&self) -> u32 {
        self.0.borrow().mip_level_count()
    }

    /// `texture.format` / `texture.type` before the first upload.
    pub fn set_format(&self, format: wgpu::TextureFormat) {
        let mut inner = self.0.borrow_mut();
        assert!(
            inner.gpu.is_none(),
            "three-rs: the format of a Data3DTexture is fixed once it is on the GPU"
        );
        inner.format = format;
    }

    /// `texture.isStorageTexture`.
    pub fn is_storage(&self) -> bool {
        self.0.borrow().is_storage
    }

    /// `texture.minFilter = value`.
    pub fn set_min_filter(&self, min_filter: MinFilter) {
        self.0.borrow_mut().min_filter = min_filter;
    }

    /// `texture.magFilter = value`.
    pub fn set_mag_filter(&self, mag_filter: TextureFilter) {
        self.0.borrow_mut().mag_filter = mag_filter;
    }

    /// `texture.wrapS = wrap_s; texture.wrapT = wrap_t; texture.wrapR = wrap_r`.
    pub fn set_wrapping(&self, wrap_s: Wrapping, wrap_t: Wrapping, wrap_r: Wrapping) {
        let mut inner = self.0.borrow_mut();
        inner.wrap_s = wrap_s;
        inner.wrap_t = wrap_t;
        inner.wrap_r = wrap_r;
    }

    /// `WGSLNodeBuilder.isUnfilterable()` for this texture: `NearestFilter` on
    /// both filters (the `Data3DTexture` default), or a format the GPU cannot
    /// filter.
    pub(crate) fn is_unfilterable(&self) -> bool {
        let inner = self.0.borrow();
        let nearest =
            inner.mag_filter == TextureFilter::Nearest && inner.min_filter == MinFilter::Nearest;
        nearest
            || !matches!(
                inner.format.sample_type(None, None),
                Some(wgpu::TextureSampleType::Float { filterable: true })
            )
    }

    /// `texture.needsUpdate = true`.
    pub fn set_needs_update(&self) {
        self.0.borrow_mut().version += 1;
    }

    /// `texture.image.data.set( data ); texture.needsUpdate = true`.
    pub fn set_data(&self, data: Vec<u8>) {
        let mut inner = self.0.borrow_mut();
        assert!(
            !inner.is_storage,
            "three-rs: a Storage3DTexture is written by the GPU, not from the CPU"
        );
        let expected = inner.data.as_ref().map_or(0, Vec::len);
        assert_eq!(
            data.len(),
            expected,
            "three-rs: set_data got {} bytes for a Data3DTexture that holds {expected}",
            data.len()
        );
        inner.data = Some(data);
        inner.version += 1;
    }

    /// `texture.version`.
    pub fn version(&self) -> u32 {
        self.0.borrow().version
    }

    pub(crate) fn set_gpu(&self, gpu: wgpu::Texture) {
        self.0.borrow_mut().gpu = Some(gpu);
    }

    pub(crate) fn has_gpu(&self) -> bool {
        self.0.borrow().gpu.is_some()
    }

    /// True when the GPU texture is missing, or — for a data texture — the
    /// bytes have moved on since the last upload. A storage texture or a
    /// render target's is never uploaded to, so once it exists it is current.
    pub(crate) fn needs_upload(&self) -> bool {
        let inner = self.0.borrow();
        inner.gpu.is_none()
            || (!inner.is_storage && !inner.is_render_target && inner.uploaded != inner.version)
    }

    pub(crate) fn mark_uploaded(&self) {
        let mut inner = self.0.borrow_mut();
        inner.uploaded = inner.version;
    }

    /// Runs `f` with the uploaded GPU texture. Panics if the texture has not
    /// been uploaded yet.
    pub fn with_gpu<R>(&self, f: impl FnOnce(&wgpu::Texture) -> R) -> R {
        let inner = self.0.borrow();
        f(inner
            .gpu
            .as_ref()
            .expect("three-rs: 3D texture not uploaded"))
    }
}

impl std::fmt::Debug for Data3DTextureInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Data3DTextureInner")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("depth", &self.depth)
            .field("data", &self.data.as_ref().map(|data| DataLen(data.len())))
            .field("format", &self.format)
            .field("mag_filter", &self.mag_filter)
            .field("min_filter", &self.min_filter)
            .field("wrap_s", &self.wrap_s)
            .field("wrap_t", &self.wrap_t)
            .field("wrap_r", &self.wrap_r)
            .field("is_storage", &self.is_storage)
            .field("is_render_target", &self.is_render_target)
            .field("generate_mipmaps", &self.generate_mipmaps)
            .field("gpu", &self.gpu)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Data3DTexture`'s constructor defaults (`Data3DTexture.js`).
    #[test]
    fn a_data_3d_texture_is_nearest_and_clamped() {
        let texture = Data3DTexture::new(vec![0; 8], 2, 2, 2, wgpu::TextureFormat::R8Unorm);
        let inner = texture.borrow();
        assert_eq!(inner.mag_filter, TextureFilter::Nearest);
        assert_eq!(inner.min_filter, MinFilter::Nearest);
        assert_eq!(inner.wrap_r, Wrapping::ClampToEdge);
        assert!(!inner.is_storage);
        drop(inner);
        assert!(texture.is_unfilterable());
        assert!(texture.needs_upload());
    }

    /// `webgpu_volume_perlin` turns both filters to `LinearFilter`, which is
    /// what makes the volume `textureSampleLevel`-able.
    #[test]
    fn linear_filters_make_it_filterable() {
        let texture = Data3DTexture::new(vec![0; 8], 2, 2, 2, wgpu::TextureFormat::R8Unorm);
        texture.set_min_filter(MinFilter::Linear);
        texture.set_mag_filter(TextureFilter::Linear);
        assert!(!texture.is_unfilterable());
    }

    #[test]
    #[should_panic(expected = "holds 32 bytes")]
    fn the_byte_count_follows_the_format() {
        Data3DTexture::new(vec![0; 8], 2, 2, 2, wgpu::TextureFormat::Rgba8Unorm);
    }

    /// `Storage3DTexture`'s constructor defaults (`Storage3DTexture.js`).
    #[test]
    fn a_storage_3d_texture_is_linear_and_empty() {
        let texture = Data3DTexture::storage(4, 4, 4);
        assert!(texture.is_storage());
        assert!(!texture.is_unfilterable());
        assert!(texture.borrow().data.is_none());
        assert_eq!(texture.format(), wgpu::TextureFormat::Rgba8Unorm);
    }

    #[test]
    fn set_data_bumps_the_version() {
        let texture = Data3DTexture::new(vec![0; 8], 2, 2, 2, wgpu::TextureFormat::R8Unorm);
        let before = texture.version();
        texture.set_data(vec![1; 8]);
        assert_eq!(texture.version(), before + 1);
    }
}
