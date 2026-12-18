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

use three_rs::nodes::tsl::{delta_time, frame_id, instance_index, instanced_array, time};
use three_rs::nodes::tsl::vec4_join;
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
