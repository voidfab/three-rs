//! A pass into one slice of a 3D colour attachment, drawn through a 2D
//! texture where the backend cannot name the slice.
//!
//! wgpu 30's browser WebGPU backend (`backend/webgpu.rs`, `begin_render_pass`)
//! never copies `RenderPassColorAttachment::depth_slice` into the
//! `GPURenderPassColorAttachment` it hands the browser, so Chrome refuses
//! every pass into a `RenderTarget3D` ("depthSlice is required for a 3D
//! attachment") and the frame is never submitted. There, the pass draws into
//! a 2D texture of the slice's size instead: the slice is copied into it
//! first, so a pass that loads sees what the slice held, and copied back
//! once the pass ends. `copyTextureToTexture` between a 2D and a 3D texture
//! is valid WebGPU: its validation asks for copy-compatible formats and equal
//! sample counts, not equal dimensions.
//!
//! wgpu 31 sets `depthSlice` on the browser backend, so the round that moves
//! the fork to wgpu 31 retires this module and draws into the slice itself
//! everywhere, as native backends already do.

/// Whether the backend draws into a 3D colour attachment's `depth_slice`.
pub(super) fn depth_slice_supported(backend: wgpu::Backend) -> bool {
    backend != wgpu::Backend::BrowserWebGpu
}

/// The 2D texture one pass draws in place of a 3D attachment's slice.
pub(super) struct SliceScratch {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    volume: wgpu::Texture,
    slice: u32,
    level: u32,
    extent: wgpu::Extent3d,
}

impl SliceScratch {
    /// A 2D texture of `width x height` in `format` for slice `slice` of
    /// mip level `level` of `volume`.
    pub(super) fn new(
        device: &wgpu::Device,
        volume: &wgpu::Texture,
        slice: u32,
        level: u32,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) -> Self {
        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("three-rs 3d slice"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            texture,
            view,
            volume: volume.clone(),
            slice,
            level,
            extent,
        }
    }

    /// The view the pass draws into, in place of the volume's.
    pub(super) fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    fn volume_copy(&self) -> wgpu::TexelCopyTextureInfo<'_> {
        wgpu::TexelCopyTextureInfo {
            texture: &self.volume,
            mip_level: self.level,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: self.slice,
            },
            aspect: wgpu::TextureAspect::All,
        }
    }

    fn scratch_copy(&self) -> wgpu::TexelCopyTextureInfo<'_> {
        wgpu::TexelCopyTextureInfo {
            texture: &self.texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        }
    }

    /// Before the pass: the slice as it stands, into the 2D texture.
    pub(super) fn copy_in(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.copy_texture_to_texture(self.volume_copy(), self.scratch_copy(), self.extent);
    }

    /// After the pass: the 2D texture, back into the slice.
    pub(super) fn copy_out(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.copy_texture_to_texture(self.scratch_copy(), self.volume_copy(), self.extent);
    }
}

#[cfg(test)]
mod tests {
    use super::depth_slice_supported;

    #[test]
    fn only_the_browser_backend_draws_through_a_2d_slice() {
        assert!(!depth_slice_supported(wgpu::Backend::BrowserWebGpu));
        for backend in [
            wgpu::Backend::Metal,
            wgpu::Backend::Vulkan,
            wgpu::Backend::Dx12,
            wgpu::Backend::Gl,
        ] {
            assert!(depth_slice_supported(backend), "{backend:?}");
        }
    }
}
