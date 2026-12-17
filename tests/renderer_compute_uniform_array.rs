//! A kernel that reads a `uniformArray()`.
//!
//! Three binds a `UniformArrayNode` as a uniform buffer in every stage, a
//! compute kernel's included: `webgpu_tsl_compute_attractors_particles`'
//! update kernel loops over `attractorsPositions` and
//! `attractorsRotationAxes`, two `uniformArray`s of `Vector3`, which its WGSL
//! declares `var<uniform> NodeBuffer_N : NodeBuffer_NStruct` with `value :
//! array< vec4<f32>, 3 >`. The render path built such a buffer with
//! `UNIFORM` usage; the compute path sent every `BufferNode` to the storage
//! buffers, so the bind group failed wgpu's validation (a buffer without
//! `UNIFORM` bound to a uniform slot) before the kernel could run (TRS36).

use three_rs::nodes::tsl::{
    instance_index, instanced_array, loop_n, uniform_array_vec3, uniform_value,
};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::{Renderer, RendererParameters};

const VALUES: [[f64; 3]; 3] = [[-1.0, 0.0, 0.0], [1.0, 0.0, -0.5], [0.0, 0.5, 1.0]];

/// Each invocation copies element `instanceIndex` of the array out (the
/// padded `vec4`), so the storage buffer holds the array as the kernel read it.
#[test]
fn a_kernel_reads_a_uniform_array_by_its_invocation() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");

    let array = uniform_array_vec3(&VALUES);
    let out = instanced_array(VALUES.len(), Type::Vec4);
    let flow = ComputeFlow::new(
        vec![out
            .element(instance_index())
            .assign(array.element_vec4(instance_index()))],
        VALUES.len(),
    );
    renderer.compute(&flow).unwrap();

    let got = renderer.read_storage_buffer(&out).unwrap();
    // The whole padded element, its `w` the padding's 0.
    let want: Vec<f32> = VALUES
        .iter()
        .flat_map(|v| [v[0] as f32, v[1] as f32, v[2] as f32, 0.0])
        .collect();
    assert_eq!(got, want);
}

/// The attractors page's shape: a `Loop` over a `uint` uniform count, summing
/// every element of the array into each invocation's slot.
#[test]
fn a_kernel_loops_over_a_uniform_array() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");

    let array = uniform_array_vec3(&VALUES);
    let length = uniform_value(Type::U32, vec![VALUES.len() as f64]);
    let out = instanced_array(4, Type::Vec4);
    let slot = out.element(instance_index());
    let flow = ComputeFlow::new(
        vec![loop_n("i", length, |i| {
            vec![slot.add_assign(array.element_vec4(i.clone()))]
        })],
        4,
    );
    renderer.compute(&flow).unwrap();

    let got = renderer.read_storage_buffer(&out).unwrap();
    let sum = [
        VALUES.iter().map(|v| v[0] as f32).sum::<f32>(),
        VALUES.iter().map(|v| v[1] as f32).sum::<f32>(),
        VALUES.iter().map(|v| v[2] as f32).sum::<f32>(),
    ];
    assert_eq!(got.len(), 16);
    for c in got.chunks(4) {
        assert_eq!(c, [sum[0], sum[1], sum[2], 0.0]);
    }
}
