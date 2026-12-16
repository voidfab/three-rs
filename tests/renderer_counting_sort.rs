//! `CountingSort` on the GPU against its own `computeCPU()`.
//!
//! The four kernels (reset, histogram, prefix, scatter) over 5000 elements
//! whose bin is a multiplicative hash of the index into `0..4096`, the
//! `GaussianSplat` bin count. The scatter's atomics hand out the slots of one
//! bin in whatever order the invocations reach them, so the GPU order is
//! checked as three's is meant to be: a permutation of `0..count`, its bins
//! non-decreasing, and each bin's run the same set of indices as the CPU
//! sort's (which is stable, so its runs are ascending). Two computes in a
//! row also check that the reset kernel clears what the first one counted.

use three_rs::addons::counting_sort::CountingSort;
use three_rs::nodes::tsl::{instance_index, uint};
use three_rs::{Renderer, RendererParameters};

const COUNT: usize = 5000;
const BIN_COUNT: usize = 4096;

/// The bin the kernel computes: `( index * 2654435761 ) >> 20`, wrapping as
/// WGSL's `u32` multiply does.
fn bin_of(index: usize) -> usize {
    ((index as u32).wrapping_mul(2_654_435_761) >> 20) as usize
}

#[test]
fn the_gpu_sort_groups_every_bin_as_the_cpu_sort_does() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");

    let mut sort = CountingSort::new(COUNT, BIN_COUNT, 256);
    sort.set_bin_node(|| {
        instance_index()
            .mul(uint(2_654_435_761))
            .shift_right(uint(20))
    });

    let expected = sort.compute_cpu(bin_of);
    for pass in 0..2 {
        sort.compute(&mut renderer)
            .expect("the four kernels dispatch");
        let order = renderer
            .read_storage_buffer_u32(&sort.order_write)
            .expect("the order reads back");
        assert_eq!(order.len(), COUNT, "pass {pass}");

        let mut seen = vec![false; COUNT];
        for &index in &order {
            assert!(!seen[index as usize], "pass {pass}: {index} twice");
            seen[index as usize] = true;
        }

        let bins: Vec<usize> = order.iter().map(|&i| bin_of(i as usize)).collect();
        assert!(
            bins.windows(2).all(|pair| pair[0] <= pair[1]),
            "pass {pass}: the bins are not sorted"
        );

        let mut start = 0;
        while start < COUNT {
            let bin = bins[start];
            let end = start + bins[start..].iter().take_while(|&&b| b == bin).count();
            let mut run = order[start..end].to_vec();
            run.sort_unstable();
            assert_eq!(run, expected[start..end], "pass {pass}: bin {bin}");
            start = end;
        }
    }
}
