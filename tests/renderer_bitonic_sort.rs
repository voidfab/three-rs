//! `BitonicSort` on the GPU (`examples/jsm/gpgpu/BitonicSort.js`, r187).
//!
//! 16384 shuffled `u32`s, `webgpu_compute_sort_bitonic`'s size, with three's
//! workgroup of 64. After the first step (the local swap) every block of 128
//! is sorted and the info buffer says a global flip over 256 comes next, as
//! `_getSetAlgoFn()` writes it; after every step of the sort the buffer is
//! the sorted permutation and the info is reset. The local swap's loops step
//! their block heights by `<<= 1` and `>>= 1` (`Loop( { update } )`'s string
//! form), which [`a_loop_with_a_string_update_steps_by_it`] counts: stepped
//! by one instead the sort still ends sorted, a thousand times slower, so the
//! count is the test that tells the two apart.

use three_rs::addons::bitonic_sort::{step_type, BitonicSort};
use three_rs::core::{ArrayKind, StorageBufferAttribute, TypedArray};
use three_rs::nodes::tsl::{instanced_array, loop_update, storage, uint};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::testing::DeterministicRandom;
use three_rs::{Renderer, RendererParameters};

const SIZE: usize = 16384;

/// The page's `randomizeDataArray()` over `0..SIZE`, on three's
/// deterministic `Math.random()`.
fn shuffled() -> Vec<u32> {
    let mut random = DeterministicRandom::new();
    let mut array: Vec<u32> = (0..SIZE as u32).collect();
    let mut current = array.len();
    while current != 0 {
        let pick = (random.next() * current as f64).floor() as usize;
        current -= 1;
        array.swap(current, pick);
    }
    array
}

/// `Loop( { start: 2, end: 128, condition: '<=', update: '<<= 1' } )` runs
/// for 2, 4, …, 128 (seven times) and `{ start: 64, end: 1, condition: '>',
/// update: '>>= 1' }` for 64, 32, …, 2 (six); the default `++` / `--` would
/// run them 127 and 63 times.
#[test]
fn a_loop_with_a_string_update_steps_by_it() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    let out = instanced_array(2, Type::U32);
    let count = |slot: u32| {
        let cell = out.element(uint(slot));
        cell.assign(cell.add(uint(1)))
    };
    let up = loop_update("i", Type::U32, uint(2), uint(128), "<=", "<<= 1", |_| {
        vec![count(0)]
    });
    let down = loop_update("j", Type::U32, uint(64), uint(1), ">", ">>= 1", |_| {
        vec![count(1)]
    });
    renderer
        .compute(&ComputeFlow::new(vec![up, down], 1))
        .expect("the counting kernel");
    let got = renderer
        .read_storage_buffer_u32(&out)
        .expect("the counts read back");
    assert_eq!(got, vec![7, 6], "the loops step by `<<= 1` and `>>= 1`");
}

#[test]
fn a_bitonic_sort_sorts_step_by_step_as_three_does() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    let input = shuffled();
    let attribute =
        StorageBufferAttribute::new_instanced(TypedArray::U32(input.clone()), 1, ArrayKind::U32);
    let elements = storage(&attribute, Type::U32, SIZE);
    let mut sort = BitonicSort::new(&elements, Some(64));
    assert_eq!(sort.workgroup_size, 64);
    assert_eq!(sort.swap_op_count, 105, "log2(16384) = 14: 14 * 15 / 2");
    // One local swap, then for each of the 7 spans past 128 a global flip,
    // its global disperses (0 to 6) and a local disperse: 1 + 14 + 21.
    assert_eq!(sort.step_count, 36);

    sort.compute_step(&mut renderer).expect("the local swap");
    let after = renderer
        .read_storage_buffer_u32(&elements)
        .expect("the elements read back");
    for (block, chunk) in after.chunks(128).enumerate() {
        let mut want = input[block * 128..block * 128 + 128].to_vec();
        want.sort_unstable();
        assert_eq!(chunk, &want[..], "block {block} after the local swap");
    }
    let info = renderer
        .read_storage_buffer_u32(&sort.info)
        .expect("the info reads back");
    assert_eq!(
        info,
        vec![step_type::FLIP_GLOBAL, 256, 256],
        "after the local swap a global flip over 256 comes next"
    );

    for _ in 1..sort.step_count {
        sort.compute_step(&mut renderer).expect("a step");
    }
    let sorted = renderer
        .read_storage_buffer_u32(&elements)
        .expect("the elements read back");
    let want: Vec<u32> = (0..SIZE as u32).collect();
    assert_eq!(sorted, want, "the whole sort");
    let info = renderer
        .read_storage_buffer_u32(&sort.info)
        .expect("the info reads back");
    assert_eq!(info, vec![step_type::SWAP_LOCAL, 2, 2], "the info is reset");
    assert_eq!(sort.current_dispatch, 0);
}
