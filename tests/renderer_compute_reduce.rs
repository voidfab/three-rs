//! `webgpu_compute_reduce`'s six algorithms on a real device (TRS45): each
//! reduces the page's 262144 ones and leaves the sum in element 0, which is
//! what the page validates (the plane turns green when it is 262144). The
//! incorrect baseline leaves 99999 there, as on the page. Reduce 3 and 4 use
//! `subgroupAdd()` and need `wgpu::Features::SUBGROUP`; on a device without
//! it the test says so and checks the other four (`docs/nodes.md` §84.3).
//!
//! The WGSL is gated against three's in `tests/nodes_compute_reduce_wgsl.rs`;
//! this is the arithmetic.

use three_rs::{Renderer, RendererParameters};

#[path = "../examples/webgpu_compute_reduce.rs"]
#[allow(dead_code)]
mod example;

use example::{StorageArrays, Unified, ALGORITHMS, NUM_ROWS, ROW_SIZE, SIZE};

/// Runs `algorithm` (an index of [`ALGORITHMS`]) on fresh buffers of ones,
/// as the page's `stepAnimation()` does, and reads back the input buffer.
fn run(renderer: &mut Renderer, algorithm: usize) -> Vec<u32> {
    let m = renderer.limits().max_compute_workgroup_size_x;
    assert_eq!(m, 256, "three's maxWorkgroupSize on a default device");
    let a = StorageArrays::new(Unified::new());
    let calls = match algorithm {
        0 => {
            let calls = a.reduce0(m);
            let mut stride = f64::from(SIZE / 2);
            for call in &calls {
                a.num_threads_dispatched.set(vec![stride]);
                renderer.compute(call).unwrap();
                stride /= 2.0;
            }
            Vec::new()
        }
        1 => vec![
            example::create_reduce1(m * m, SIZE, &a.input, m),
            example::create_reduce1(m, m * m, &a.input, m),
            example::create_reduce1(1, m, &a.input, 1),
        ],
        2 => vec![
            example::create_reduce2(m, m * m, SIZE, &a.input),
            example::create_reduce2(m, m, m, &a.input),
        ],
        3 => vec![
            example::create_reduce3(
                m,
                4,
                &a.input,
                &a.workgroup_sums,
                ROW_SIZE,
                (m * NUM_ROWS) as usize,
            ),
            example::create_reduce3(32, 4, &a.workgroup_sums, &a.input, ROW_SIZE, 32),
        ],
        4 => vec![
            example::create_reduce4(SIZE, 4, m, m, &a.input_vectorized, &a.workgroup_sums),
            example::create_reduce3(32, 4, &a.workgroup_sums, &a.input, ROW_SIZE, 32),
        ],
        _ => vec![example::create_incorrect_baseline(&a.input)],
    };
    for call in &calls {
        renderer.compute(call).unwrap();
    }
    renderer.read_storage_buffer_u32(&a.input).unwrap()
}

#[test]
fn every_algorithm_leaves_the_sum_in_element_zero() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    let subgroups = renderer.features().contains(wgpu::Features::SUBGROUP);
    if !subgroups {
        eprintln!(
            "renderer_compute_reduce: the device has no wgpu::Features::SUBGROUP; Reduce 3 and 4 are skipped"
        );
    }
    for (i, name) in ALGORITHMS.iter().enumerate() {
        if (i == 3 || i == 4) && !subgroups {
            continue;
        }
        let out = run(&mut renderer, i);
        assert_eq!(out.len(), SIZE as usize, "{name}");
        let expected = if i == 5 { 99999 } else { SIZE };
        assert_eq!(out[0], expected, "{name}: element 0");
    }
}

/// Reduce 0 halves the array in place, so element `2^k` ends at `2^(17 -
/// k)`: the ladder of greys the 'Input Log2' display draws on the left of the
/// graded frame.
#[test]
fn reduce0_leaves_the_log2_ladder() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    let out = run(&mut renderer, 0);
    for k in 0..18 {
        assert_eq!(out[1 << k], 1 << (17 - k), "element 2^{k}");
    }
}
