//! `Renderer::canvas_view()` (TRS60): a host that draws the canvas through a
//! pass of its own (a post look over the frame) samples the canvas in place
//! instead of having `Renderer::present()` blit it into a texture of the
//! host's first.
//!
//! The view must be the canvas itself: what a host reads through it is what
//! `read_canvas_pixels()` reads back, single-sampled (the resolved colour
//! under `antialias`), at the drawing buffer's size, in `canvas_format()`.
//! Each case draws a frame, samples the view with its own `textureLoad` pass
//! into a texture of the test's, reads that back and compares it byte for
//! byte with the canvas.

use std::rc::Rc;

use three_rs::{
    box_geometry, Color, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene,
};

/// The test's copy of a view: a `textureLoad` of each texel into an
/// `rgba8unorm` target, so the bytes are the view's bytes, nothing filtered.
const LOAD_WGSL: &str = r#"
@vertex
fn vs_main( @builtin(vertex_index) index: u32 ) -> @builtin(position) vec4<f32> {
    var xy = array<vec2<f32>, 3>( vec2<f32>( -1.0, -1.0 ), vec2<f32>( 3.0, -1.0 ), vec2<f32>( -1.0, 3.0 ) );
    return vec4<f32>( xy[ index ], 0.0, 1.0 );
}

@group(0) @binding(0) var canvas_texture: texture_2d<f32>;

@fragment
fn fs_main( @builtin(position) position: vec4<f32> ) -> @location(0) vec4<f32> {
    return textureLoad( canvas_texture, vec2<i32>( position.xy ), 0 );
}
"#;

/// A frame worth comparing: a turned, coloured box on a coloured ground, so a
/// flipped, scaled or stale view would not match.
fn scene() -> (Scene, PerspectiveCamera) {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x203040));
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xff8800);
    let cube = Mesh::new(Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)), material);
    cube.borrow_mut().set_rotation(0.4, 0.7, 0.0);
    scene.add(&cube);
    let camera = PerspectiveCamera::new(50.0, 1.5, 0.1, 10.0);
    camera.node.borrow_mut().position.set(0.3, 0.2, 2.5);
    (scene, camera)
}

/// The view's texels, loaded through a pass of the test's own on the
/// renderer's device and read back as tightly packed RGBA bytes.
fn sample(renderer: &Renderer, view: &wgpu::TextureView) -> (u32, u32, Vec<u8>) {
    let device = renderer.device();
    let size = view.texture().size();
    let (width, height) = (size.width, size.height);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("canvas_view test load"),
        source: wgpu::ShaderSource::Wgsl(LOAD_WGSL.into()),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("canvas_view test load"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("canvas_view test load"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(view),
        }],
    });
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("canvas_view test copy"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let padded = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
        * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("canvas_view test readback"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("canvas_view test"),
    });
    {
        let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("canvas_view test load"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
    }
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &target,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    renderer.queue().submit(Some(encoder.finish()));
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the readback finished");
    let mapped = buffer
        .slice(..)
        .get_mapped_range()
        .expect("the mapped readback");
    let bytes = mapped
        .chunks(padded as usize)
        .flat_map(|row| &row[..(width * 4) as usize])
        .copied()
        .collect();
    (width, height, bytes)
}

/// Draws the scene at `width` x `height` and checks the canvas view against
/// the canvas readback.
fn assert_view_is_the_canvas(renderer: &mut Renderer, width: u32, height: u32) {
    let (scene, mut camera) = scene();
    renderer.set_size(f64::from(width), f64::from(height));
    renderer.render(&scene, &mut camera);
    let view = renderer
        .canvas_view()
        .expect("a frame was rendered: the canvas has a view");
    let texture = view.texture();
    assert_eq!(
        (texture.width(), texture.height()),
        (width, height),
        "the view is the canvas at the drawing buffer's size"
    );
    assert_eq!(texture.sample_count(), 1, "the resolved, sampleable colour");
    assert_eq!(texture.format(), renderer.canvas_format());
    assert!(
        texture
            .usage()
            .contains(wgpu::TextureUsages::TEXTURE_BINDING),
        "a host can bind it"
    );
    let (w, h, canvas) = renderer.read_canvas_pixels().expect("the canvas");
    let sampled = sample(renderer, &view);
    assert_eq!((sampled.0, sampled.1), (w, h));
    let wrong = canvas
        .chunks(4)
        .zip(sampled.2.chunks(4))
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(
        wrong,
        0,
        "{wrong} of {} texels read through the view differ from the canvas",
        w * h
    );
    let corner = &canvas[..4];
    let centre = ((h / 2 * w + w / 2) * 4) as usize;
    assert_ne!(
        corner,
        &canvas[centre..centre + 4],
        "the frame has the box on its ground (not a blank canvas)"
    );
}

#[test]
fn the_canvas_view_is_none_until_a_frame_is_drawn_then_the_canvas_itself() {
    let mut renderer = Renderer::new(RendererParameters::default()).expect("a wgpu adapter");
    assert!(
        renderer.canvas_view().is_none(),
        "nothing drawn yet: no canvas to hand out"
    );
    assert_view_is_the_canvas(&mut renderer, 96, 64);
    // A resize rebuilds the canvas: the view taken after the next frame is
    // the new canvas, at its new size.
    assert_view_is_the_canvas(&mut renderer, 120, 80);
}

#[test]
fn under_antialias_the_canvas_view_is_the_resolved_colour() {
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).expect("a wgpu adapter");
    assert_view_is_the_canvas(&mut renderer, 96, 64);
}
