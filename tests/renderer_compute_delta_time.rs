//! A kernel that reads `deltaTime` and `frameId`.
//!
//! Three's `deltaTime` and `frameId` (`Timer.js`) are render-group uniforms
//! updated from the `NodeFrame` on each render id, and `compute()` takes a
//! render id too, so a kernel reads the frame's own values: the seconds since
//! the previous frame and the frame's id. `webgpu_tsl_vfx_linkedparticles`'
//! update kernel moves and ages every particle by `deltaTime`, and
//! `webgpu_compute_particles_rain`'s ripples grow by it. The port's compute
//! path bound only `time` and left both at 0, so the linked particles never
//! moved from where they spawned and never aged (TRS42).

use three_rs::nodes::tsl::vec4_join;
use three_rs::nodes::tsl::{delta_time, frame_id, instance_index, instanced_array, time};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::{PerspectiveCamera, Renderer, RendererParameters, Scene};

/// Two frames 50 ms apart, then a kernel that copies the clock out: its
/// `deltaTime` is the frame's 0.05 s, its `time` the frame's and its
/// `frameId` the frame's id, as the renderer's `NodeFrame` holds them.
#[test]
fn a_kernel_reads_the_frames_delta_time_and_id() {
    three_rs::testing::pin_time(Some(0.0));
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_size(4.0, 4.0);
    let scene = Scene::new();
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0);
    renderer.render(&scene, &mut camera);
    three_rs::testing::pin_time(Some(50.0));
    renderer.render(&scene, &mut camera);
    three_rs::testing::pin_time(None);

    let out = instanced_array(1, Type::Vec4);
    let flow = ComputeFlow::new(
        vec![out.element(instance_index()).assign(vec4_join(vec![
            delta_time(),
            time(),
            frame_id().to(Type::F32),
            three_rs::nodes::tsl::float(1.0),
        ]))],
        1,
    );
    renderer.compute(&flow).unwrap();

    let got = renderer.read_storage_buffer(&out).unwrap();
    let frame = renderer.node_frame();
    let want = [
        frame.delta_time as f32,
        frame.time as f32,
        frame.frame_id as f32,
        1.0,
    ];
    assert!(
        (frame.delta_time - 0.05).abs() < 1e-9,
        "the second frame is 50 ms after the first: {}",
        frame.delta_time
    );
    assert_eq!(got, want, "the kernel's deltaTime, time and frameId");
}

/// The clock out of a kernel, as [`a_kernel_reads_the_frames_delta_time_and_id`]
/// reads it: `[ deltaTime, time, frameId, 1 ]`.
fn clock_kernel() -> (three_rs::nodes::tsl::StorageArray, ComputeFlow) {
    let out = instanced_array(1, Type::Vec4);
    let flow = ComputeFlow::new(
        vec![out.element(instance_index()).assign(vec4_join(vec![
            delta_time(),
            time(),
            frame_id().to(Type::F32),
            three_rs::nodes::tsl::float(1.0),
        ]))],
        1,
    );
    (out, flow)
}

/// Three's animation loop opens a frame before the page's callback runs
/// (`Animation`'s `nodeFrame.update()`), so a kernel the callback dispatches
/// before its render reads that frame: 50 ms after a first frame at 0 (frame
/// 2, since `renderer.init()` has already taken the id to 1), a `compute()`
/// then `render()` callback's kernel reads a `deltaTime` of 0.05, a `time` of
/// 0.05 and frame 3, and the render draws in the same frame. The port opened
/// frames only on renders, so that kernel read frame 2's clock (TRS42's known
/// difference). A kernel at the same clock reading as the frame it follows (a
/// page that renders, then computes) stays in it, and a kernel before the
/// loop starts reads `init()`'s frame 1, as three's `init()` kernels do.
#[test]
fn a_kernel_before_the_render_reads_its_own_frame() {
    three_rs::testing::pin_time(Some(0.0));
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_size(4.0, 4.0);
    let scene = Scene::new();
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0);
    let (out, flow) = clock_kernel();

    // `init()`: a kernel before the loop starts reads `init()`'s frame 1.
    renderer.compute(&flow).unwrap();
    let got = renderer.read_storage_buffer(&out).unwrap();
    assert_eq!(got, [0.0, 0.0, 1.0, 1.0], "a kernel before the loop");

    // Frame 2 at 0 ms: compute, then render. On a clock that has not moved
    // since `init()` the kernel cannot tell the loop has started and stays in
    // frame 1 (three's reads frame 2: the same clock, another id); the render
    // opens frame 2.
    renderer.compute(&flow).unwrap();
    let got = renderer.read_storage_buffer(&out).unwrap();
    assert_eq!(
        got,
        [0.0, 0.0, 1.0, 1.0],
        "the first frame's kernel, same clock"
    );
    renderer.render(&scene, &mut camera);
    assert_eq!(renderer.node_frame().frame_id, 2);

    // Frame 3 at 50 ms: compute, then render.
    three_rs::testing::pin_time(Some(50.0));
    renderer.compute(&flow).unwrap();
    let got = renderer.read_storage_buffer(&out).unwrap();
    renderer.render(&scene, &mut camera);
    assert_eq!(
        got,
        [0.05, 0.05, 3.0, 1.0],
        "the kernel before the render reads frame 3, opened at 50 ms"
    );
    assert_eq!(
        renderer.node_frame().frame_id,
        3,
        "the render draws in the frame the kernel opened"
    );

    // A kernel after the render at the same clock reading stays in frame 3.
    renderer.compute(&flow).unwrap();
    let got = renderer.read_storage_buffer(&out).unwrap();
    three_rs::testing::pin_time(None);
    assert_eq!(got, [0.05, 0.05, 3.0, 1.0], "a kernel after the render");
    assert_eq!(renderer.node_frame().frame_id, 3);
}
