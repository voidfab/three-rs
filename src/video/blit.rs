//! The one GPU pass that puts a shared video frame ([`VideoSurface`]) into
//! the texture a material samples (TRS53).
//!
//! A texture fed bytes holds the frame with three's `flipY` applied on upload
//! (`copyExternalImageToTexture( { flipY } )`, rows bottom-up) and in RGBA
//! order. A frame shared with the GPU is a `bgra8unorm` texture over the
//! decoder's buffer, rows top-down. This pass copies the one into the other
//! texel for texel: `textureLoad` (no filtering, so no texel is mixed with
//! another) at the row `flipY` puts there, written to an `rgba8unorm` target
//! whose channels a BGRA source fills in RGBA order by itself, alpha 1 as the
//! copy path's. 8-bit unorm in, 8-bit unorm out: the texel's value comes
//! back exactly, so the target holds what the copy path's upload would have
//! put there (`tests/video_zero_copy.rs`). A target tagged sRGB
//! (`rgba8unorm-srgb`, a page's `colorSpace = SRGBColorSpace`) is written
//! through an `rgba8unorm` view of it, so no transfer function touches the
//! bytes; the renderer creates such a texture with that view format.
//!
//! It is a copy on the GPU, of a frame already in its memory: what replaces
//! the copy on the CPU and the upload over the bus.
//!
//! [`VideoSurface`]: super::VideoSurface

const SHADER: &str = r"
@group(0) @binding(0) var frame: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    // one triangle over the whole target
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_flip(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let rows = i32(textureDimensions(frame).y);
    let texel = vec2<i32>(i32(at.x), rows - 1 - i32(at.y));
    return vec4<f32>(textureLoad(frame, texel, 0).rgb, 1.0);
}

@fragment
fn fs_keep(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(textureLoad(frame, vec2<i32>(at.xy), 0).rgb, 1.0);
}
";

/// The format the pass writes: a `Texture`'s own (`Texture::new`), or the
/// view of it without the sRGB tag.
pub(crate) const TARGET: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The pass's pipelines, made once per device.
pub(crate) struct SurfacePass {
    layout: wgpu::BindGroupLayout,
    flip: wgpu::RenderPipeline,
    keep: wgpu::RenderPipeline,
}

impl SurfacePass {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("three-rs video surface pass"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("three-rs video surface pass"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("three-rs video surface pass"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("three-rs video surface pass"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: TARGET,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            flip: pipeline("fs_flip"),
            keep: pipeline("fs_keep"),
            layout,
        }
    }

    /// Whether the pass can fill `target` from `frame`: a single-plane
    /// `bgra8unorm` frame (`PixelLayout::Rgba8`), an `rgba8unorm` target of
    /// its size that can be rendered into, or an `rgba8unorm-srgb` one
    /// created with the `rgba8unorm` view format.
    pub(crate) fn fits(
        frame: &wgpu::Texture,
        target: &wgpu::Texture,
        view_formats: &[wgpu::TextureFormat],
    ) -> bool {
        frame.format() == wgpu::TextureFormat::Bgra8Unorm
            && (target.format() == TARGET
                || (target.format() == TARGET.add_srgb_suffix() && view_formats.contains(&TARGET)))
            && target
                .usage()
                .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
            && (frame.width(), frame.height()) == (target.width(), target.height())
            && target.depth_or_array_layers() == 1
    }

    /// Records the copy of `frame` into mip 0 of `target`, turned over when
    /// `flip_y`. The caller checked [`SurfacePass::fits`].
    pub(crate) fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::Texture,
        target: &wgpu::Texture,
        flip_y: bool,
    ) {
        let source = frame.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("three-rs video surface pass"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&source),
            }],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor {
            format: Some(TARGET),
            base_mip_level: 0,
            mip_level_count: Some(1),
            ..Default::default()
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("three-rs video surface pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(if flip_y { &self.flip } else { &self.keep });
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
