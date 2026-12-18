//! Port of `three.js/examples/jsm/gpgpu/BitonicSort.js`: an in-place GPU
//! bitonic sort of a `u32` storage buffer, run whole or one step at a time.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! The sort is three's, kernel for kernel. Its first step sorts every block of
//! `workgroupSize * 2` elements in workgroup memory (a local swap: each
//! block's flips and disperses, with a `workgroupBarrier()` before each
//! compare). Each later span starts with a global flip into a temporary
//! buffer, follows it with the span's global disperses (the read and write
//! buffers trading places after each one) and ends with one local disperse in
//! workgroup memory. After every step a one-invocation kernel sets the next
//! step's algorithm and swap span in a three-word info buffer
//! (`[ algorithm, swap span, highest swap span ]`), which a display reads to
//! highlight the zones it compares; after the last step the data is aligned
//! with the temporary buffer if the sort ended there, and the info is reset.
//!
//! [`getBitonicFlipIndices`](flip_indices) and
//! [`getBitonicDisperseIndices`](disperse_indices) are three's index maths,
//! inlined rather than emitted as WGSL functions (three's `setLayout`): the
//! integer arithmetic, and so the sort, is the same.

use crate::core::{ArrayKind, StorageBufferAttribute, TypedArray};
use crate::nodes::tsl::{
    instance_index, instanced_array, invocation_local_index, loop_update, storage, to_var, uint,
    workgroup_array, workgroup_barrier, workgroup_id, StorageArray, WorkgroupArray,
};
use crate::nodes::{ComputeFlow, NodeRef, Type};
use crate::renderer::Renderer;
use crate::Error;

/// `StepType` in `BitonicSort.js` and in `webgpu_compute_sort_bitonic`.
pub mod step_type {
    /// No swap.
    pub const NONE: u32 = 0;
    /// Swap all values within the local range of `workgroupSize * 2`.
    pub const SWAP_LOCAL: u32 = 1;
    /// Disperse within the local range.
    pub const DISPERSE_LOCAL: u32 = 2;
    /// Flip within the global data buffer.
    pub const FLIP_GLOBAL: u32 = 3;
    /// Disperse within the global data buffer.
    pub const DISPERSE_GLOBAL: u32 = 4;
}

/// `getBitonicFlipIndices( index, blockHeight )`: the two elements a flip
/// compares, mirrored about the middle of their block.
pub fn flip_indices(index: &NodeRef, block_height: &NodeRef) -> (NodeRef, NodeRef) {
    let block_offset = index
        .mul(uint(2))
        .div(block_height.clone())
        .mul(block_height.clone());
    let half_height = block_height.div(uint(2));
    let x = index.modulo(half_height.clone());
    let y = block_height.sub(index.modulo(half_height)).sub(uint(1));
    (x.add(block_offset.clone()), y.add(block_offset))
}

/// `getBitonicDisperseIndices( index, swapSpan )`: the two elements a
/// disperse compares, half a span apart.
pub fn disperse_indices(index: &NodeRef, swap_span: &NodeRef) -> (NodeRef, NodeRef) {
    let block_offset = index
        .mul(uint(2))
        .div(swap_span.clone())
        .mul(swap_span.clone());
    let half_height = swap_span.div(uint(2));
    let x = index.modulo(half_height.clone());
    let y = index.modulo(half_height.clone()).add(half_height);
    (x.add(block_offset.clone()), y.add(block_offset))
}

/// Which buffer the next global swap reads (`readBufferName`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Read {
    Data,
    Temp,
}

/// A pair of kernels, one reading the data buffer and one the temporary one
/// (three's `{ 'Data': …, 'Temp': … }`).
struct Pair {
    data: ComputeFlow,
    temp: ComputeFlow,
}

impl Pair {
    fn get(&self, read: Read) -> &ComputeFlow {
        match read {
            Read::Data => &self.data,
            Read::Temp => &self.temp,
        }
    }
}

/// `new BitonicSort( renderer, dataBuffer, { workgroupSize } )`.
pub struct BitonicSort {
    /// `count`: the number of elements, a power of two.
    pub count: usize,
    /// `dispatchSize`: `count / 2`, one invocation per compared pair.
    pub dispatch_size: usize,
    /// `workgroupSize`: `min( dispatchSize, workgroupSize )`, 64 by default.
    pub workgroup_size: u32,
    /// `dataBuffer`, the storage sorted in place.
    pub data: StorageArray,
    /// `tempBuffer`, where a global swap writes.
    pub temp: StorageArray,
    /// `infoStorage`: `[ algorithm, swap span, highest swap span ]`,
    /// `[ 1, 2, 2 ]` at the start; what a display reads.
    pub info: StorageArray,
    /// `swapOpCount`: the flips and disperses of a whole sort.
    pub swap_op_count: usize,
    /// `stepCount`: the steps of a whole sort.
    pub step_count: usize,
    local: WorkgroupArray,
    flip_global: Pair,
    disperse_global: Pair,
    swap_local: ComputeFlow,
    disperse_local: Pair,
    set_algo: ComputeFlow,
    align: ComputeFlow,
    reset: ComputeFlow,
    read: Read,
    /// `currentDispatch`.
    pub current_dispatch: usize,
    /// `globalOpsRemaining`.
    pub global_ops_remaining: usize,
    /// `globalOpsInSpan`.
    pub global_ops_in_span: usize,
}

impl BitonicSort {
    /// `new BitonicSort( renderer, dataBuffer, { workgroupSize } )`. `data`
    /// is a `uint` storage node of `count` elements, `count` a power of two;
    /// `workgroup_size` is three's option, 64 when `None`.
    pub fn new(data: &StorageArray, workgroup_size: Option<u32>) -> Self {
        let count = data.count();
        assert!(
            count.is_power_of_two() && count >= 2,
            "three-rs: a bitonic sort wants a power-of-two count, got {count}"
        );
        let element_ty = data.element_ty();
        let dispatch_size = count / 2;
        let workgroup_size = (workgroup_size.unwrap_or(64) as usize).min(dispatch_size) as u32;
        let local = workgroup_array(element_ty, workgroup_size as usize * 2);
        let temp = instanced_array(count, element_ty);
        let info_attribute = StorageBufferAttribute::new_instanced(
            TypedArray::U32(vec![step_type::SWAP_LOCAL, 2, 2]),
            1,
            ArrayKind::U32,
        );
        let info = storage(&info_attribute, Type::U32, 3);

        let mut sort = Self {
            count,
            dispatch_size,
            workgroup_size,
            data: data.clone(),
            temp: temp.clone(),
            info,
            swap_op_count: 0,
            step_count: 0,
            local,
            flip_global: Pair {
                data: ComputeFlow::new(Vec::new(), 0),
                temp: ComputeFlow::new(Vec::new(), 0),
            },
            disperse_global: Pair {
                data: ComputeFlow::new(Vec::new(), 0),
                temp: ComputeFlow::new(Vec::new(), 0),
            },
            swap_local: ComputeFlow::new(Vec::new(), 0),
            disperse_local: Pair {
                data: ComputeFlow::new(Vec::new(), 0),
                temp: ComputeFlow::new(Vec::new(), 0),
            },
            set_algo: ComputeFlow::new(Vec::new(), 0),
            align: ComputeFlow::new(Vec::new(), 0),
            reset: ComputeFlow::new(Vec::new(), 0),
            read: Read::Data,
            current_dispatch: 0,
            global_ops_remaining: 0,
            global_ops_in_span: 0,
        };
        sort.swap_op_count = sort.swap_op_count_of();
        sort.step_count = sort.step_count_of();
        sort.flip_global = Pair {
            data: sort.global_swap(&sort.data, &temp, true),
            temp: sort.global_swap(&temp, &sort.data, true),
        };
        sort.disperse_global = Pair {
            data: sort.global_swap(&sort.data, &temp, false),
            temp: sort.global_swap(&temp, &sort.data, false),
        };
        sort.swap_local = sort.swap_local_kernel();
        sort.disperse_local = Pair {
            data: sort.disperse_local_kernel(&sort.data),
            temp: sort.disperse_local_kernel(&temp),
        };
        sort.set_algo = sort.set_algo_kernel();
        sort.align = sort.align_kernel();
        sort.reset = sort.reset_kernel();
        sort
    }

    /// `_getSwapOpCount()`: `n ( n + 1 ) / 2` for `n = log2( count )`.
    fn swap_op_count_of(&self) -> usize {
        let n = self.count.trailing_zeros() as usize;
        n * (n + 1) / 2
    }

    /// `_getStepCount()`: one local swap, then for each span past the local
    /// range a global flip, its global disperses and a local disperse.
    fn step_count_of(&self) -> usize {
        let log_elements = self.count.trailing_zeros() as usize;
        let log_swap_span = (self.workgroup_size as usize * 2).trailing_zeros() as usize;
        let global_flips = log_elements.saturating_sub(log_swap_span);
        // Three's loop: each flip, then the disperses before it (one fewer
        // than the flips so far), then a local disperse.
        let mut steps = 1;
        for global_disperses in 0..global_flips {
            steps += 1;
            steps += global_disperses;
            steps += 1;
        }
        steps
    }

    fn kernel(&self, statements: Vec<NodeRef>, count: usize) -> ComputeFlow {
        let mut flow = ComputeFlow::new(statements, count);
        flow.workgroup_size = [self.workgroup_size, 1, 1];
        flow
    }

    /// `_globalCompareAndSwapTSL()` inside `_getFlipGlobal()` /
    /// `_getDisperseGlobal()`: the pair's smaller value to the first index of
    /// the write buffer and the larger to the second.
    fn global_swap(&self, read: &StorageArray, write: &StorageArray, flip: bool) -> ComputeFlow {
        let span = self.info.element(uint(1));
        let index = instance_index();
        let (x, y) = if flip {
            flip_indices(&index, &span)
        } else {
            disperse_indices(&index, &span)
        };
        let data1 = read.element(x.clone());
        let data2 = read.element(y.clone());
        self.kernel(
            vec![
                write.element(x).assign(data1.min(data2.clone())),
                write.element(y).assign(data1.max(data2)),
            ],
            self.dispatch_size,
        )
    }

    /// `_localCompareAndSwapTSL()`: both values read into vars first, then
    /// the smaller written to the first index and the larger to the second.
    fn local_swap(&self, x: NodeRef, y: NodeRef) -> Vec<NodeRef> {
        let data1 = to_var(None, self.local.element(x.clone()));
        let data2 = to_var(None, self.local.element(y.clone()));
        vec![
            data1.clone(),
            data2.clone(),
            self.local.element(x).assign(data1.min(data2.clone())),
            self.local.element(y).assign(data1.max(data2)),
        ]
    }

    /// The block of `workgroupSize * 2` elements a workgroup holds in local
    /// memory: its offset (a var) and each invocation's two slots.
    fn local_block(&self) -> (NodeRef, NodeRef, NodeRef) {
        let offset = to_var(
            None,
            uint(self.workgroup_size)
                .mul(uint(2))
                .mul(workgroup_id().x()),
        );
        let id1 = invocation_local_index().mul(uint(2));
        let id2 = invocation_local_index().mul(uint(2)).add(uint(1));
        (offset, id1, id2)
    }

    /// `_getSwapLocal()`: every flip and disperse of the first
    /// `workgroupSize * 2` span, in workgroup memory.
    fn swap_local_kernel(&self) -> ComputeFlow {
        let (offset, id1, id2) = self.local_block();
        let data = &self.data;
        let lii = invocation_local_index();

        // `const flipBlockHeight = uint( 2 )`, a var three declares before the
        // loop and shifts left at the end of each pass.
        let flip_block_height = to_var(None, uint(2));
        let outer = loop_update(
            "i",
            Type::U32,
            uint(2),
            uint(self.workgroup_size * 2),
            "<=",
            "<<= 1",
            |_| {
                let (fx, fy) = flip_indices(&lii, &flip_block_height);
                // `const localBlockHeight = flipBlockHeight.div( 2 )`, a var
                // declared in this pass and halved by the inner loop.
                let local_block_height = to_var(None, flip_block_height.div(uint(2)));
                let inner = loop_update(
                    "i",
                    Type::U32,
                    local_block_height.clone(),
                    uint(1),
                    ">",
                    ">>= 1",
                    |_| {
                        let (dx, dy) = disperse_indices(&lii, &local_block_height);
                        let mut body = vec![workgroup_barrier()];
                        body.extend(self.local_swap(dx, dy));
                        body.push(local_block_height.div_assign(uint(2)));
                        body
                    },
                );
                let mut body = vec![workgroup_barrier()];
                body.extend(self.local_swap(fx, fy));
                body.push(local_block_height.clone());
                body.push(inner);
                body.push(flip_block_height.assign(flip_block_height.shift_left(uint(1))));
                body
            },
        );

        self.kernel(
            vec![
                offset.clone(),
                self.local
                    .element(id1.clone())
                    .assign(data.element(offset.add(id1.clone()))),
                self.local
                    .element(id2.clone())
                    .assign(data.element(offset.add(id2.clone()))),
                workgroup_barrier(),
                flip_block_height.clone(),
                outer,
                workgroup_barrier(),
                data.element(offset.add(id1.clone()))
                    .assign(self.local.element(id1)),
                data.element(offset.add(id2.clone()))
                    .assign(self.local.element(id2)),
            ],
            self.dispatch_size,
        )
    }

    /// `_getDisperseLocal( readWriteBuffer )`: the last disperses of a span,
    /// from `workgroupSize * 2` down, in workgroup memory.
    fn disperse_local_kernel(&self, read_write: &StorageArray) -> ComputeFlow {
        let (offset, id1, id2) = self.local_block();
        let lii = invocation_local_index();
        let local_block_height = to_var(None, uint(self.workgroup_size * 2));
        let walk = loop_update(
            "i",
            Type::U32,
            local_block_height.clone(),
            uint(1),
            ">",
            ">>= 1",
            |_| {
                let (dx, dy) = disperse_indices(&lii, &local_block_height);
                let mut body = vec![workgroup_barrier()];
                body.extend(self.local_swap(dx, dy));
                body.push(local_block_height.div_assign(uint(2)));
                body
            },
        );
        self.kernel(
            vec![
                offset.clone(),
                self.local
                    .element(id1.clone())
                    .assign(read_write.element(offset.add(id1.clone()))),
                self.local
                    .element(id2.clone())
                    .assign(read_write.element(offset.add(id2.clone()))),
                workgroup_barrier(),
                local_block_height,
                walk,
                workgroup_barrier(),
                read_write
                    .element(offset.add(id1.clone()))
                    .assign(self.local.element(id1)),
                read_write
                    .element(offset.add(id2.clone()))
                    .assign(self.local.element(id2)),
            ],
            self.dispatch_size,
        )
    }

    /// `_getResetFn()`: the info back to `[ SWAP_LOCAL, 2, 2 ]`, one
    /// invocation.
    fn reset_kernel(&self) -> ComputeFlow {
        ComputeFlow::new(
            vec![
                self.info
                    .element(uint(0))
                    .assign(uint(step_type::SWAP_LOCAL)),
                self.info.element(uint(1)).assign(uint(2)),
                self.info.element(uint(2)).assign(uint(2)),
            ],
            1,
        )
    }

    /// `_getAlignFn()`: the temporary buffer copied into the data buffer.
    fn align_kernel(&self) -> ComputeFlow {
        self.kernel(
            vec![self
                .data
                .element(instance_index())
                .assign(self.temp.element(instance_index()))],
            self.count,
        )
    }

    /// `_getSetAlgoFn()`: the next step's algorithm and swap span, one
    /// invocation.
    fn set_algo_kernel(&self) -> ComputeFlow {
        use crate::nodes::tsl::if_else;
        let algo = self.info.element(uint(0));
        let span = self.info.element(uint(1));
        let max_span = self.info.element(uint(2));
        let wg = self.workgroup_size;

        let next_highest = uint(wg * 4);
        let after_swap_local = vec![
            algo.assign(uint(step_type::FLIP_GLOBAL)),
            span.assign(next_highest.clone()),
            max_span.assign(next_highest),
        ];
        let doubled = to_var(None, max_span.mul(uint(2)));
        let after_disperse_local = vec![
            algo.assign(uint(step_type::FLIP_GLOBAL)),
            doubled.clone(),
            span.assign(doubled.clone()),
            max_span.assign(doubled),
        ];
        let next_span = to_var(None, span.div(uint(2)));
        let otherwise = vec![
            next_span.clone(),
            algo.assign(next_span.less_than_equal(uint(wg * 2)).select(
                uint(step_type::DISPERSE_LOCAL),
                uint(step_type::DISPERSE_GLOBAL),
            )),
            span.assign(next_span),
        ];
        ComputeFlow::new(
            // `If( … ).ElseIf( … ).Else( … )`: the `ElseIf` is an `If` nested
            // in the first one's `Else`, and the `Else` belongs to it.
            vec![if_else(
                algo.equal(uint(step_type::SWAP_LOCAL)),
                after_swap_local,
                vec![if_else(
                    algo.equal(uint(step_type::DISPERSE_LOCAL)),
                    after_disperse_local,
                    otherwise,
                )],
            )],
            1,
        )
    }

    /// `computeStep( renderer )`: one step of the sort, then either the next
    /// step's algorithm or, after the last, the alignment and the reset.
    pub fn compute_step(&mut self, renderer: &mut Renderer) -> Result<(), Error> {
        if self.current_dispatch == 0 {
            // Swap local only runs once.
            renderer.compute(&self.swap_local)?;
            self.global_ops_remaining = 1;
            self.global_ops_in_span = 1;
        } else if self.global_ops_remaining > 0 {
            let flow = if self.global_ops_remaining == self.global_ops_in_span {
                self.flip_global.get(self.read)
            } else {
                self.disperse_global.get(self.read)
            };
            renderer.compute(flow)?;
            self.read = match self.read {
                Read::Data => Read::Temp,
                Read::Temp => Read::Data,
            };
            self.global_ops_remaining -= 1;
        } else {
            // Then run local disperses when we've finished all global swaps.
            renderer.compute(self.disperse_local.get(self.read))?;
            let next = self.global_ops_in_span + 1;
            self.global_ops_in_span = next;
            self.global_ops_remaining = next;
        }

        self.current_dispatch += 1;

        if self.current_dispatch == self.step_count {
            // If the last swap addressed only the temp buffer, re-align it
            // with the data buffer for an in-place sort.
            if self.read == Read::Temp {
                renderer.compute(&self.align)?;
                self.read = Read::Data;
            }
            // Just reset the algorithm information.
            renderer.compute(&self.reset)?;
            self.current_dispatch = 0;
            self.global_ops_remaining = 0;
            self.global_ops_in_span = 0;
        } else {
            // Otherwise, determine what the next swap span is.
            renderer.compute(&self.set_algo)?;
        }
        Ok(())
    }

    /// `compute( renderer )`: a whole sort, step by step.
    pub fn compute(&mut self, renderer: &mut Renderer) -> Result<(), Error> {
        self.global_ops_remaining = 0;
        self.global_ops_in_span = 0;
        self.current_dispatch = 0;
        for _ in 0..self.step_count {
            self.compute_step(renderer)?;
        }
        Ok(())
    }
}
