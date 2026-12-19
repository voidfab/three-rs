//! Storage atomics as `webgpu_vxgi`'s voxeliser uses them
//! (`VXGIVolume.js`): `atomicOr( occupancy.element( voxelIndex ), uint( 1
//! ).shiftLeft( bit ) )` into a `uint` storage array declared atomic, then
//! `countOneBits()` over the words a later kernel reads with `atomicLoad`.
//! A prerequisite of the page (TRS49): every invocation sets its own bit of a
//! shared word, so without the atomic the read-modify-writes race and lose
//! bits.

use three_rs::nodes::tsl::{atomic_load, atomic_or, instance_index, instanced_array, uint};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::{Renderer, RendererParameters};

#[test]
fn atomic_or_sets_every_bit_and_count_one_bits_counts_them() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");

    // 8 words, 256 invocations: invocation i sets bit ( i % 32 ) of word
    // ( i / 32 ), twice over (the second dispatch ORs the same bits again).
    let occupancy = instanced_array(8, Type::U32).to_atomic();
    let set_bits = ComputeFlow::new(
        vec![atomic_or(
            occupancy.element(instance_index().div(uint(32))),
            uint(1).shift_left(instance_index().bit_and(uint(31))),
        )],
        256,
    );
    renderer.compute(&set_bits).unwrap();
    renderer.compute(&set_bits).unwrap();
    assert_eq!(
        renderer.read_storage_buffer_u32(&occupancy).unwrap(),
        vec![u32::MAX; 8],
        "every bit of every word is set"
    );

    // Half the invocations again, into a fresh array: even bits only.
    let even = instanced_array(8, Type::U32).to_atomic();
    let set_even = ComputeFlow::new(
        vec![atomic_or(
            even.element(instance_index().div(uint(16))),
            uint(1).shift_left(instance_index().bit_and(uint(15)).mul(uint(2))),
        )],
        128,
    );
    renderer.compute(&set_even).unwrap();

    let counts = instanced_array(8, Type::U32);
    renderer
        .compute(&ComputeFlow::new(
            vec![counts
                .element(instance_index())
                .assign(atomic_load(even.element(instance_index())).count_one_bits())],
            8,
        ))
        .unwrap();
    assert_eq!(
        renderer.read_storage_buffer_u32(&even).unwrap(),
        vec![0x5555_5555; 8]
    );
    assert_eq!(
        renderer.read_storage_buffer_u32(&counts).unwrap(),
        vec![16; 8]
    );
}
