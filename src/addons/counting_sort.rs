//! Port of `three.js/examples/jsm/gpgpu/CountingSort.js`: a reusable GPU
//! counting sort, the permutation of `0..count` that orders the elements by a
//! `u32` key ("bin") in `0..binCount` a caller's TSL function gives each.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Four kernels, whatever `count` is: reset (the histogram and the offsets to
//! zero), histogram (each element's bin, kept, and an `atomicAdd` into its
//! bin's count), prefix (one invocation walks the bins and writes each one's
//! exclusive prefix sum into the offsets) and scatter (each element takes the
//! next slot of its bin's offset with an `atomicAdd` and writes its index
//! there). Elements in one bin end in whatever order the scatter's atomics
//! hand out their slots, as on three's GPU: an approximate sort to the
//! resolution of `binCount`, which is what `GaussianSplat` draws back to
//! front by.
//!
//! [`compute_cpu`](CountingSort::compute_cpu) is three's `computeCPU()`, the
//! same sort on the CPU, stable within a bin. Three runs it for the WebGL
//! backend, which has no compute; the port has no WebGL backend, so here it
//! is the reference the GPU sort is checked against, and it returns the
//! order rather than re-uploading it (a `StorageBufferAttribute`'s array is
//! its buffer's initial contents only).

use crate::core::{ArrayKind, StorageBufferAttribute, TypedArray};
use crate::nodes::tsl::{
    atomic_add, atomic_load, atomic_store, instance_index, loop_options, storage, to_var, uint,
    StorageArray,
};
use crate::nodes::{ComputeFlow, NodeRef, Type};
use crate::renderer::Renderer;
use crate::Error;

/// `new CountingSort( count, { binCount, workgroupSize } )`.
pub struct CountingSort {
    /// The number of elements to sort.
    pub count: usize,
    /// The number of bins the sort key is quantized into.
    pub bin_count: usize,
    /// The workgroup size of the sort's kernels.
    pub workgroup_size: u32,
    /// The sorted order (a permutation of `0..count`), initially the
    /// identity.
    pub order_attribute: StorageBufferAttribute,
    /// A read-only storage node over the sorted order.
    pub order_read: StorageArray,
    /// A writable storage node over the sorted order.
    pub order_write: StorageArray,
    /// A read-only storage node over each element's bin.
    pub bin_read: StorageArray,
    /// A writable storage node over each element's bin.
    pub bin_write: StorageArray,
    /// The per-bin histogram, atomic.
    pub histogram_atomic: StorageArray,
    /// The exclusive prefix sum of the histogram and, in the scatter, each
    /// bin's write cursor; atomic.
    pub offset_atomic: StorageArray,
    reset: Option<ComputeFlow>,
    histogram: Option<ComputeFlow>,
    prefix: Option<ComputeFlow>,
    scatter: Option<ComputeFlow>,
}

impl CountingSort {
    /// `new CountingSort( count, { binCount, workgroupSize } )`; three's
    /// defaults are 4096 bins and a workgroup of 256.
    pub fn new(count: usize, bin_count: usize, workgroup_size: u32) -> Self {
        let order: Vec<u32> = (0..count as u32).collect();
        let order_attribute =
            StorageBufferAttribute::new(TypedArray::U32(order), 1, ArrayKind::U32);
        let bin_attribute = StorageBufferAttribute::new(count, 1, ArrayKind::U32);
        let histogram_attribute = StorageBufferAttribute::new(bin_count, 1, ArrayKind::U32);
        let offset_attribute = StorageBufferAttribute::new(bin_count, 1, ArrayKind::U32);

        let order_write = storage(&order_attribute, Type::U32, count);
        let bin_write = storage(&bin_attribute, Type::U32, count);
        Self {
            count,
            bin_count,
            workgroup_size,
            order_read: order_write.to_read_only(),
            order_write,
            bin_read: bin_write.to_read_only(),
            bin_write,
            histogram_atomic: storage(&histogram_attribute, Type::U32, bin_count).to_atomic(),
            offset_atomic: storage(&offset_attribute, Type::U32, bin_count).to_atomic(),
            order_attribute,
            reset: None,
            histogram: None,
            prefix: None,
            scatter: None,
        }
    }

    /// `setBinNode( binNode )`: the TSL function mapping the current
    /// `instanceIndex` to its bin in `0..binCount`, and the four kernels
    /// built over it.
    pub fn set_bin_node(&mut self, bin_node: impl FnOnce() -> NodeRef) {
        let workgroup = [self.workgroup_size, 1, 1];
        let kernel = |statements: Vec<NodeRef>, count: usize, size: [u32; 3], name: &str| {
            let mut flow = ComputeFlow::new(statements, count);
            flow.workgroup_size = size;
            flow.name = Some(name.to_owned());
            flow
        };

        self.reset = Some(kernel(
            vec![
                atomic_store(self.histogram_atomic.element(instance_index()), uint(0)),
                atomic_store(self.offset_atomic.element(instance_index()), uint(0)),
            ],
            self.bin_count,
            workgroup,
            "CountingSortReset",
        ));

        // Each `toVar()` is a statement where three calls it (it stacks the
        // declaration), so every var below leads the statements it is
        // declared among; left to its first use, `sum`'s would land inside
        // the loop and restart at 0 for every bin.
        let bin = to_var(Some("bin"), bin_node());
        self.histogram = Some(kernel(
            vec![
                bin.clone(),
                self.bin_write.element(instance_index()).assign(bin.clone()),
                atomic_add(self.histogram_atomic.element(bin), uint(1)),
            ],
            self.count,
            workgroup,
            "CountingSortHistogram",
        ));

        // `Loop( { start: 0, end: binCount, type: 'uint', name: 'bin',
        // condition: '<' }, … )` in one invocation, three's default
        // workgroup of 64.
        let sum = to_var(Some("sum"), uint(0));
        let histogram = self.histogram_atomic.clone();
        let offsets = self.offset_atomic.clone();
        let walk = loop_options(
            "bin",
            Type::U32,
            uint(0),
            uint(self.bin_count as u32),
            "<",
            |bin| {
                let count = to_var(Some("count"), atomic_load(histogram.element(bin.clone())));
                vec![
                    count.clone(),
                    atomic_store(offsets.element(bin.clone()), sum.clone()),
                    sum.add_assign(count),
                ]
            },
        );
        self.prefix = Some(kernel(vec![sum, walk], 1, [64, 1, 1], "CountingSortPrefix"));

        let bin = to_var(Some("bin"), self.bin_read.element(instance_index()));
        let target = to_var(
            Some("targetIndex"),
            atomic_add(self.offset_atomic.element(bin.clone()), uint(1)),
        );
        self.scatter = Some(kernel(
            vec![
                bin,
                target.clone(),
                self.order_write.element(target).assign(instance_index()),
            ],
            self.count,
            workgroup,
            "CountingSortScatter",
        ));
    }

    /// `compute( renderer )`: the four kernels, in order.
    ///
    /// # Panics
    ///
    /// Before [`set_bin_node`](Self::set_bin_node).
    pub fn compute(&self, renderer: &mut Renderer) -> Result<(), Error> {
        for flow in [&self.reset, &self.histogram, &self.prefix, &self.scatter] {
            renderer.compute(
                flow.as_ref()
                    .expect("three-rs: CountingSort.compute() before setBinNode()"),
            )?;
        }
        Ok(())
    }

    /// `computeCPU( binFn )`: the same sort on the CPU, stable within a bin,
    /// returned as the order (see the module docs).
    pub fn compute_cpu(&self, mut bin_fn: impl FnMut(usize) -> usize) -> Vec<u32> {
        let mut bins = vec![0usize; self.count];
        let mut offsets = vec![0u32; self.bin_count];
        for (i, slot) in bins.iter_mut().enumerate() {
            let bin = bin_fn(i);
            *slot = bin;
            offsets[bin] += 1;
        }
        let mut sum = 0;
        for offset in &mut offsets {
            let count = *offset;
            *offset = sum;
            sum += count;
        }
        let mut order = vec![0u32; self.count];
        for (i, &bin) in bins.iter().enumerate() {
            order[offsets[bin] as usize] = i as u32;
            offsets[bin] += 1;
        }
        order
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cpu_sort_is_stable_within_a_bin() {
        let sort = CountingSort::new(6, 4, 64);
        let bins = [3, 0, 3, 1, 0, 2];
        assert_eq!(sort.compute_cpu(|i| bins[i]), vec![1, 4, 3, 5, 0, 2]);
    }
}
