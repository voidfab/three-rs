//! `trackTimestamp` and `renderer.resolveTimestampsAsync( type )` on a real
//! device (`src/renderer/timestamps.rs`): every render and compute pass gets a
//! pair of timestamp queries, and a resolve reads the last frame's GPU time.
//!
//! The renderer asks for `wgpu::Features::TIMESTAMP_QUERY` when the adapter
//! has it (`TIMESTAMP_FEATURES`). On one that does not, tracking is off, as
//! three turns it off, and a resolve answers `None`: the test checks exactly
//! that and says so, so "unsupported" is never read as a time of zero.

use std::rc::Rc;
use std::time::Duration;

use three_rs::nodes::tsl::{instance_index, instanced_array, uint};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer,
    RendererParameters, Scene, TimestampQuery,
};

const W: f64 = 64.0;
const H: f64 = 64.0;

fn renderer(track: bool) -> Renderer {
    let mut parameters = RendererParameters::default();
    parameters.track_timestamp = track;
    let mut renderer = Renderer::new(parameters).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W, H);
    renderer
}

fn scene() -> (Scene, OrthographicCamera) {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 100.0);
    camera.object.position.z = 10.0;
    camera.update_matrix_world();
    let scene = Scene::new();
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        MeshBasicNodeMaterial::line(Color::from_hex(0x336699)),
    ));
    (scene, camera)
}

fn kernel() -> ComputeFlow {
    let out = instanced_array(4096, Type::U32);
    ComputeFlow::new(
        vec![out
            .element(instance_index())
            .assign(instance_index().mul(uint(3)))],
        4096,
    )
}

/// `trackTimestamp: false`, three's default: nothing is tracked, and a
/// resolve is `undefined` (three warns), never `0`.
#[test]
fn untracked_resolves_to_none() {
    let mut renderer = renderer(false);
    let (scene, mut camera) = scene();
    renderer.render(&scene, &mut camera);
    renderer.compute(&kernel()).unwrap();

    assert!(!renderer.has_timestamp());
    assert_eq!(renderer.resolve_timestamps(TimestampQuery::Render), None);
    assert_eq!(renderer.resolve_timestamps(TimestampQuery::Compute), None);
    assert_eq!(renderer.info().timestamp.render, None);
    assert_eq!(renderer.info().timestamp.compute, None);
}

/// `trackTimestamp: true`: the render and compute passes resolve to a GPU
/// time, stored as `info.render.timestamp` / `info.compute.timestamp`, and a
/// second resolve with no new pass returns the last value (`lastValue`).
#[test]
fn tracked_passes_resolve_to_a_gpu_time() {
    let mut renderer = renderer(true);
    if !renderer
        .features()
        .contains(wgpu::Features::TIMESTAMP_QUERY)
    {
        assert!(!renderer.has_timestamp());
        assert_eq!(renderer.resolve_timestamps(TimestampQuery::Render), None);
        eprintln!(
            "renderer_timestamps: unsupported, the device has no wgpu::Features::TIMESTAMP_QUERY"
        );
        return;
    }
    assert!(renderer.has_timestamp());

    let (scene, mut camera) = scene();
    // Before any pass: nothing to read, still not a number.
    assert_eq!(renderer.resolve_timestamps(TimestampQuery::Render), None);

    for _ in 0..3 {
        renderer.compute(&kernel()).unwrap();
        renderer.render(&scene, &mut camera);
    }

    let render = renderer
        .resolve_timestamps(TimestampQuery::Render)
        .expect("a render time");
    let compute = renderer
        .resolve_timestamps(TimestampQuery::Compute)
        .expect("a compute time");
    eprintln!("renderer_timestamps: render {render:?}, compute {compute:?}");
    for time in [render, compute] {
        assert!(
            time > Duration::ZERO && time < Duration::from_secs(1),
            "{time:?}"
        );
    }
    assert_eq!(renderer.info().timestamp.render, Some(render));
    assert_eq!(renderer.info().timestamp.compute, Some(compute));

    // `if ( this.currentQueryIndex === 0 ) return this.lastValue;`
    assert_eq!(
        renderer.resolve_timestamps(TimestampQuery::Render),
        Some(render)
    );

    // `resolve_timestamps_all` sums every pass since the last resolve: two
    // renders in one frame are at least the last frame's time.
    renderer.render(&scene, &mut camera);
    renderer.render(&scene, &mut camera);
    let all = renderer
        .resolve_timestamps_all(TimestampQuery::Render)
        .expect("a render time");
    let last = renderer.info().timestamp.render.expect("stored");
    assert!(all >= last, "{all:?} < {last:?}");
}

/// Turned on after construction (the viewer's `--perf`), tracking starts
/// with the next pass.
#[test]
fn tracking_can_start_after_construction() {
    let mut renderer = renderer(false);
    let supported = renderer
        .features()
        .contains(wgpu::Features::TIMESTAMP_QUERY);
    renderer.set_track_timestamp(true);
    assert_eq!(renderer.has_timestamp(), supported);
    let (scene, mut camera) = scene();
    renderer.render(&scene, &mut camera);
    let time = renderer.resolve_timestamps(TimestampQuery::Render);
    assert_eq!(time.is_some(), supported, "{time:?}");
}
