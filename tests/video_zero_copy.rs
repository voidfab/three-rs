//! The zero-copy video upload (TRS53): a decoded frame left in the decoder's
//! own IOSurface-backed `CVPixelBuffer` ([`VideoSurface`]) and handed to the
//! GPU as a Metal texture over the same memory (`CVMetalTextureCache`, then
//! wgpu's `create_texture_from_hal`), against the copy path TRS50 built (the
//! rows copied out on the CPU, then `write_texture`).
//!
//! Both paths read the same decoded pixels, so nothing here has a tolerance:
//!
//! - **The planes the GPU sees are the copy path's bytes.** Every frame of
//!   the fixture, both layouts: the luma (`r8unorm`) and interleaved chroma
//!   (`rg8unorm`) planes of an NV12 frame, and the `bgra8unorm` texture of an
//!   RGBA frame, read back from the GPU, equal the copy path's Y, U, V and
//!   RGBA bytes. A surface's own copy ([`VideoSurface::to_bytes`], the
//!   fallback where the GPU cannot share the memory) equals them too.
//! - **A texture fed surfaces holds the texels a texture fed bytes holds.**
//!   Through the renderer, `Texture::set_surface` (the import, then one GPU
//!   pass that turns the frame over for `flipY` and puts it in RGBA order)
//!   against `Texture::set_data` (TRS50's path: the rows flipped on the CPU
//!   and written): the two GPU textures read back equal, frame after frame,
//!   and the renderer counts each surface as shared, not copied, so a silent
//!   fallback to the copy cannot pass for the new path. The textures are
//!   tagged sRGB, as the video pages' are (`rgba8unorm-srgb`): the pass
//!   writes through an untagged view, so the bytes are not converted.
//!
//! The last test (ignored; `THREE_RS_VIDEO_BENCH_CLIP` names a clip, TRS53
//! used a 1080p `testsrc2`) times one frame's way from the decoder into the
//! texture both ways.
//!
//! macOS only: AVFoundation is the decoder and Metal the only backend whose
//! textures can be made over a `CVPixelBuffer`.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use three_rs::geometries::plane_geometry;
use three_rs::math::ColorSpace;
use three_rs::nodes::tsl::texture;
use three_rs::video::{self, PixelLayout, VideoDecoder, VideoFrame};
use three_rs::{
    Color, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer, RendererParameters, Scene,
    Texture,
};

const FRAMES: usize = 72;

fn clip() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/video/testsrc2_320x192.mp4")
}

/// The suite's adapter (the integrated GPU, as every grader test picks it)
/// and a device on it.
fn device() -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: three_rs::BACKENDS,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapters = pollster::block_on(instance.enumerate_adapters(three_rs::BACKENDS));
    let adapter = adapters
        .iter()
        .find(|a| a.get_info().device_type == wgpu::DeviceType::IntegratedGpu)
        .or_else(|| adapters.first())
        .expect("no wgpu adapter")
        .clone();
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("video zero-copy"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        trace: wgpu::Trace::Off,
    }))
    .expect("no wgpu device");
    (adapter, device, queue)
}

/// Mip 0 of `texture`, its rows tightly packed.
fn read_back(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Vec<u8> {
    let (width, height) = (texture.width(), texture.height());
    let texel = texture
        .format()
        .block_copy_size(None)
        .expect("a plain colour format");
    let row = width * texel;
    let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("read back"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the read-back finishes");
    let mapped = buffer
        .slice(..)
        .get_mapped_range()
        .expect("the read-back is mapped");
    let mut out = Vec::with_capacity((row * height) as usize);
    for y in 0..height {
        let start = (y * padded) as usize;
        out.extend_from_slice(&mapped[start..start + row as usize]);
    }
    out
}

/// Two decoders over the clip: the copy path, and one that keeps its frames
/// in the decoder's memory.
fn decoders(layout: PixelLayout) -> (Box<dyn VideoDecoder>, Box<dyn VideoDecoder>) {
    let copy = video::open(clip(), layout).expect("AVFoundation opens the fixture");
    let mut shared = video::open(clip(), layout).expect("AVFoundation opens the fixture");
    assert!(
        shared.keep_surfaces(true),
        "AVFoundation's frames can stay in their IOSurfaces"
    );
    (copy, shared)
}

fn both(
    copy: &mut dyn VideoDecoder,
    shared: &mut dyn VideoDecoder,
) -> Option<(VideoFrame, VideoFrame)> {
    let a = copy.next_frame().unwrap();
    let b = shared.next_frame().unwrap();
    assert_eq!(a.is_some(), b.is_some(), "both paths end together");
    Some((a?, b?))
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "AVFoundation and Metal")]
fn every_plane_the_gpu_sees_is_the_copy_paths_to_the_byte() {
    let (_, device, queue) = device();
    for layout in [PixelLayout::Nv12, PixelLayout::Rgba8] {
        let (mut copy, mut shared) = decoders(layout);
        let mut n = 0;
        while let Some((bytes, frame)) = both(&mut *copy, &mut *shared) {
            assert!(bytes.surface.is_none(), "the copy path copies");
            assert_eq!(frame.time, bytes.time, "frame {n}: one presentation order");
            assert!(
                frame.data.is_empty(),
                "frame {n}: a surface frame copies nothing"
            );
            let surface = frame.surface.as_ref().expect("a surface frame");
            assert_eq!(surface.layout(), layout);
            assert_eq!(
                (surface.width(), surface.height()),
                (bytes.width, bytes.height)
            );
            assert_eq!(
                surface.to_bytes(),
                bytes.data,
                "{layout:?} frame {n}: the surface's own copy is the copy path's"
            );
            let planes = surface
                .textures(&device)
                .expect("Metal makes textures over the frame's IOSurface");
            match layout {
                PixelLayout::Nv12 => {
                    assert_eq!(planes.len(), 2);
                    assert_eq!(planes[0].format(), wgpu::TextureFormat::R8Unorm);
                    assert_eq!(planes[1].format(), wgpu::TextureFormat::Rg8Unorm);
                    assert_eq!(
                        read_back(&device, &queue, &planes[0]),
                        bytes.y_plane(),
                        "frame {n}: Y"
                    );
                    assert_eq!(
                        read_back(&device, &queue, &planes[1]),
                        bytes.uv_plane(),
                        "frame {n}: U and V"
                    );
                }
                PixelLayout::Rgba8 => {
                    assert_eq!(planes.len(), 1);
                    assert_eq!(planes[0].format(), wgpu::TextureFormat::Bgra8Unorm);
                    let rgba: Vec<u8> = read_back(&device, &queue, &planes[0])
                        .chunks_exact(4)
                        .flat_map(|bgra| [bgra[2], bgra[1], bgra[0], bgra[3]])
                        .collect();
                    assert_eq!(rgba, bytes.data, "frame {n}: RGBA");
                }
            }
            n += 1;
        }
        assert_eq!(n, FRAMES, "{layout:?}: every frame");
    }
}

/// A full-frame quad sampling `map`, so the renderer uploads it.
fn scene_with(map: &Texture, width: u32, height: u32) -> Scene {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(texture(map));
    let quad = Mesh::new(
        Rc::new(plane_geometry(f64::from(width), f64::from(height), 1, 1)),
        material,
    );
    quad.borrow_mut()
        .position
        .set(f64::from(width) / 2.0, f64::from(height) / 2.0, 0.0);
    scene.add(&quad);
    scene
}

/// A renderer on `device`, its canvas `width` x `height`, and the pixel
/// camera over it.
fn renderer(
    adapter: &wgpu::Adapter,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
) -> (Renderer, OrthographicCamera) {
    let mut renderer = Renderer::with_device(
        RendererParameters::default(),
        adapter.clone(),
        device.clone(),
        queue.clone(),
    );
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(width), f64::from(height));
    let camera = OrthographicCamera::new(0.0, f64::from(width), f64::from(height), 0.0, -1.0, 1.0);
    (renderer, camera)
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "AVFoundation and Metal")]
fn a_texture_fed_surfaces_holds_the_texels_a_texture_fed_bytes_holds() {
    let (adapter, device, queue) = device();
    let (mut copy, mut shared) = decoders(PixelLayout::Rgba8);
    let info = copy.info();
    let (width, height) = (info.width, info.height);
    let (mut renderer, mut camera) = renderer(&adapter, &device, &queue, width, height);

    let first = both(&mut *copy, &mut *shared).unwrap();
    let by_bytes = Texture::new(width, height, Some(first.0.data.clone()));
    let by_surface = Texture::new(width, height, None);
    by_surface.set_surface(first.1.surface.clone().unwrap());
    // as the video pages do (`colorSpace = SRGBColorSpace`): the texture is
    // `rgba8unorm-srgb`, and the shared frame must still go in unconverted
    by_bytes.set_color_space(ColorSpace::Srgb);
    by_surface.set_color_space(ColorSpace::Srgb);
    let scenes = [
        scene_with(&by_bytes, width, height),
        scene_with(&by_surface, width, height),
    ];
    let mut frame = Some(first);
    let mut n = 0;
    while let Some((bytes, surface)) = frame {
        if n > 0 {
            by_bytes.set_data(bytes.data);
            by_surface.set_surface(surface.surface.unwrap());
        }
        // `info.build` counts one frame's work (`autoReset`)
        renderer.render(&scenes[0], &mut camera);
        assert_eq!(renderer.info().build.textures_shared, 0, "frame {n}: bytes");
        renderer.render(&scenes[1], &mut camera);
        assert_eq!(
            renderer.info().build.textures_shared,
            1,
            "frame {n}: the surface went to the GPU with no copy"
        );
        let a = by_bytes.with_gpu(|gpu| read_back(&device, &queue, gpu));
        let b = by_surface.with_gpu(|gpu| read_back(&device, &queue, gpu));
        assert_eq!(a.len(), (width * height * 4) as usize);
        let differ = a.iter().zip(&b).filter(|(a, b)| a != b).count();
        assert_eq!(
            differ, 0,
            "frame {n}: {differ} bytes differ between the paths"
        );
        n += 1;
        frame = both(&mut *copy, &mut *shared);
    }
    assert_eq!(n, FRAMES);
}

/// One frame's way into the texture, in ms, both ways: TRS53's before and
/// after. The copy path is the decoder's copy out of the pixel buffer
/// ([`VideoSurface::to_bytes`], what `next_frame` did for every frame) plus
/// the renderer's upload of the bytes; the shared path the renderer's import
/// and its one pass. The renderer's part is a frame rendered and waited on
/// with a new frame in the texture, less the same frame with none (the draw
/// itself, which both paths pay).
///
/// [`VideoSurface::to_bytes`]: three_rs::video::VideoSurface::to_bytes
#[test]
#[ignore = "a timing, not a check: THREE_RS_VIDEO_BENCH_CLIP=<clip> --ignored --nocapture"]
fn upload_ms_per_frame_copy_and_shared() {
    const TIMED: usize = 120;
    let path = std::env::var("THREE_RS_VIDEO_BENCH_CLIP").expect("THREE_RS_VIDEO_BENCH_CLIP");
    let (adapter, device, queue) = device();
    // decoding is not timed: each frame is decoded, then its way in is
    let frames = || {
        let mut decoder = video::open(&path, PixelLayout::Rgba8).unwrap();
        assert!(decoder.keep_surfaces(true));
        std::iter::from_fn(move || decoder.next_frame().unwrap())
            .map(|frame| frame.surface.unwrap())
            .take(TIMED)
    };
    let first = frames().next().unwrap();
    let (width, height) = (first.width(), first.height());
    let (mut renderer, mut camera) = renderer(&adapter, &device, &queue, width, height);
    let wait = |renderer: &mut Renderer, scene: &Scene, camera: &mut OrthographicCamera| {
        let start = Instant::now();
        renderer.render(scene, camera);
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the frame finishes");
        start.elapsed().as_secs_f64() * 1000.0
    };
    let median = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };

    // TRS50's path: the frame copied out of the pixel buffer, then uploaded
    let by_bytes = Texture::new(width, height, Some(first.to_bytes()));
    by_bytes.set_generate_mipmaps(false);
    let scene = scene_with(&by_bytes, width, height);
    for _ in 0..3 {
        wait(&mut renderer, &scene, &mut camera);
    }
    let (mut copy_out, mut upload, mut idle) = (Vec::new(), Vec::new(), Vec::new());
    for surface in frames() {
        let start = Instant::now();
        let bytes = surface.to_bytes();
        copy_out.push(start.elapsed().as_secs_f64() * 1000.0);
        drop(surface);
        by_bytes.set_data(bytes);
        upload.push(wait(&mut renderer, &scene, &mut camera));
        assert_eq!(renderer.info().build.textures_shared, 0, "copied");
        idle.push(wait(&mut renderer, &scene, &mut camera));
    }
    let count = upload.len();
    let (copy_out, upload, idle_bytes) = (median(copy_out), median(upload), median(idle));

    // TRS53's: the frame shared with the GPU, one pass into the texture
    let by_surface = Texture::new(width, height, None);
    by_surface.set_generate_mipmaps(false);
    by_surface.set_surface(first.clone());
    let scene = scene_with(&by_surface, width, height);
    for _ in 0..3 {
        wait(&mut renderer, &scene, &mut camera);
    }
    let (mut import, mut idle) = (Vec::new(), Vec::new());
    for surface in frames() {
        by_surface.set_surface(surface);
        import.push(wait(&mut renderer, &scene, &mut camera));
        assert_eq!(
            renderer.info().build.textures_shared,
            1,
            "shared, not copied"
        );
        idle.push(wait(&mut renderer, &scene, &mut camera));
    }
    let (import, idle_shared) = (median(import), median(idle));

    let before = copy_out + (upload - idle_bytes);
    let after = import - idle_shared;
    println!(
        "{width}x{height}, {count} frames, medians: copy path {before:.3} ms a frame \
         (copy out of the pixel buffer {copy_out:.3}, frame with the upload {upload:.3}, \
         without {idle_bytes:.3}); shared path {after:.3} ms a frame (frame with the import \
         {import:.3}, without {idle_shared:.3})"
    );
}

#[path = "../examples/webgpu_materials_video.rs"]
#[allow(dead_code)] // the example's own `main()` is unused here
mod webgpu_materials_video;

#[path = "../examples/webgpu_video_panorama.rs"]
#[allow(dead_code)]
mod webgpu_video_panorama;

/// The frames the renderer took from the decoder's own buffer and the
/// textures it uploaded, summed over the page's first `frames` frames
/// (`info.build` starts again every frame).
fn shared_and_uploaded<A>(
    frames: usize,
    app: &mut A,
    animate: fn(&mut A),
    renderer: fn(&A) -> &Renderer,
) -> (u64, u64) {
    let (mut shared, mut uploaded) = (0, 0);
    for _ in 0..frames {
        animate(app);
        let build = renderer(app).info().build;
        shared += build.textures_shared;
        uploaded += build.textures_uploaded;
    }
    (shared, uploaded)
}

/// The two video pages the grader passes (`tests/e2e`, TRS50) take their
/// frames on the shared path, not the copy. Their textures are tagged sRGB
/// (`rgba8unorm-srgb`), which a surface fits only through the untagged view,
/// and a page graded on the copy looks the same, so only the count tells.
/// The uploads the pages make besides their frames are printed beside it.
#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "AVFoundation and Metal")]
fn the_video_pages_take_their_frames_on_the_shared_path() {
    let mut app = webgpu_materials_video::init();
    let (shared, uploaded) =
        shared_and_uploaded(8, &mut app, webgpu_materials_video::animate, |a| {
            &a.renderer
        });
    println!("webgpu_materials_video: {shared} of {uploaded} uploads shared over 8 frames");
    assert!(shared >= 1, "webgpu_materials_video: no frame was shared");

    let mut app = webgpu_video_panorama::init();
    let (shared, uploaded) =
        shared_and_uploaded(8, &mut app, webgpu_video_panorama::animate, |a| &a.renderer);
    println!("webgpu_video_panorama: {shared} of {uploaded} uploads shared over 8 frames");
    assert!(shared >= 1, "webgpu_video_panorama: no frame was shared");
}
