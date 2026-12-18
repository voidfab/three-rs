//! Port of `three.js/examples/webgpu_compute_reduce.html`, calling the
//! three-rs API in the same order the page's `init()` / `stepAnimation()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js. The
//! kernel constructors follow the page's own, which credit zcbenz's betann
//! `reduce_ops.wgsl` (Reduce 3's row reduce) and b0nes164 (Reduce 4).
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What the page is
//!
//! 262144 ones in a storage buffer, summed on the GPU by one of six
//! algorithms, on each of two canvases side by side: Reduce 0 halves the
//! array in place eighteen times; Reduce 1 accumulates with strided loops;
//! Reduce 2 sums in workgroup memory with a tree; Reduce 3 sums rows with
//! `subgroupAdd()` and a workgroup array of subgroup sums; Reduce 4 reads the
//! same buffer as `uvec4`s and folds the subgroup sums in a spine of
//! `subgroupAdd()`s; and an "Incorrect Baseline" writes 99999 everywhere.
//! Each canvas draws a unit plane whose colour shows the buffer: "Input
//! Log2" reads elements 1, 2, 4, … 2^17 across the plane, "Input Element 0"
//! the result alone, "Input Grid" every element and "Workgroup Sum Grid" the
//! 128 workgroup sums, each as `1 - value / 262144` grey. Once a second the
//! page steps a state machine per canvas: run the algorithm (and time its
//! dispatches with `trackTimestamp`), validate (the plane turns green when
//! element 0 is 262144, red when not), reset the buffer to ones.
//!
//! The left canvas runs Reduce 0 under "Input Log2" on `#313131`; the right
//! one Reduce 4 under "Input Element 0" on `#212121`.
//!
//! # The graded frame
//!
//! Three's e2e hands `requestAnimationFrame` exactly one callback, so each
//! canvas shows the last `renderer.render()` its `stepAnimation()` called
//! itself: after the first step, the reduction run and the highlight not yet
//! on. The left plane is a ladder of greys (element 2^k holds 2^(17 - k)),
//! the right one the grey of 131072 (element 0, 262144, clamped to half).
//! The page's own frame carries a DOM panel over the lower half of both
//! canvases (the subgroup explanation, with `Math.random()` digits) and the
//! timestamp text; the port draws the canvases only, so the page is graded on
//! the canvas alone (`docs/grader.md`, "Locally graded on Metal, canvas
//! only").
//!
//! # Two canvases, one renderer
//!
//! The page calls `init()` and `init( false )`, each with its own renderer and
//! an `innerWidth / 2` canvas. The port has one renderer and draws both into
//! the halves of its canvas through the viewport and the scissor, as
//! `webgpu_storage_buffer` does; each half keeps its own buffers, kernels,
//! uniforms and state.
//!
//! # Subgroups
//!
//! Reduce 3 and Reduce 4 need `wgpu::Features::SUBGROUP` (Metal and Vulkan
//! have it; wgpu's WebGPU backend does not, `docs/nodes.md` §84.3). Without
//! it the renderer logs three's line once and skips those kernels, as three's
//! browser rejects them, and the right plane shows the unreduced buffer.
//! `maxWorkgroupSize` is the device's `maxComputeWorkgroupSizeX`, which the
//! page reads after its first dispatch: 256 on the default limits both three
//! and the port ask for.

use std::rc::Rc;
use std::time::Duration;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::{ArrayKind, StorageBufferAttribute, TypedArray};
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    block, call, dot, float, if_else, if_then, instance_index, instanced_array,
    invocation_local_index, invocation_subgroup_index, join, loop_options, loop_shift_update,
    loop_while, return_statement, shader_fn, storage, subgroup_add, subgroup_size, to_var,
    to_var_intent, uint, uniform_settable, uv, uvec4, vec2, vec3, vec3_join, workgroup_array,
    workgroup_barrier, workgroup_id, StorageArray, WorkgroupArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::{
    plane_geometry, Color, Mesh, OrthographicCamera, PerspectiveCamera, Renderer,
    RendererParameters, Scene, Timer, TimestampQuery,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const size = 262144;`
pub const SIZE: u32 = 262144;
/// `const vecSize = divRoundUp( size, 4 );`
pub const VEC_SIZE: u32 = SIZE.div_ceil(4);
/// `const gridDim = Math.sqrt( size );`
pub const GRID_DIM: f64 = 512.0;
/// `const workPerThread = 4;` (Reduce 3's, passed to every constructor).
pub const WORK_PER_THREAD: u32 = 4;
/// `const numRows = workPerThread * 32;`
pub const NUM_ROWS: u32 = WORK_PER_THREAD * 32;
/// `const rowSize = divRoundUp( size, numRows );`
pub const ROW_SIZE: u32 = SIZE.div_ceil(NUM_ROWS);
/// `setTimeout( stepAnimation, 1000 )`.
pub const STEP_SECONDS: f64 = 1.0;

/// `const algorithms = [ … ];` — "Algorithm speed increase as you iterate
/// through algorithms array".
pub const ALGORITHMS: [&str; 6] = [
    "Reduce 0 (N/2)",
    "Reduce 1 (Naive Accumulate)",
    "Reduce 2 (Workgroup Reduction)",
    "Reduce 3 (Subgroup Reduce)",
    "Reduce 4 (Subgroup Optimized)",
    "Incorrect Baseline",
];

/// `const displayModes = [ … ];`
pub const DISPLAY_MODES: [&str; 4] = [
    "Input Grid",
    "Input Log2",
    "Input Element 0",
    "Workgroup Sum Grid",
];

/// The state a canvas's `stepAnimation()` is in: the GUI's disabled
/// "Left / Right Display State" field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    RunAlgo,
    Validate,
    Reset,
}

/// The page's `unifiedEffectController` uniforms, shared by both canvases.
#[derive(Clone)]
pub struct Unified {
    pub grid_element_width: NodeRef,
    pub grid_element_height: NodeRef,
    pub grid_display_width: NodeRef,
    pub grid_display_height: NodeRef,
}

impl Unified {
    /// `gridElementWidth` / `Height` and `gridDisplayWidth` / `Height`, each
    /// `uniform( gridDim )` — a JS number, so an `f32` uniform.
    pub fn new() -> Self {
        Self {
            grid_element_width: uniform_settable(Type::F32, vec![GRID_DIM]).0,
            grid_element_height: uniform_settable(Type::F32, vec![GRID_DIM]).0,
            grid_display_width: uniform_settable(Type::F32, vec![GRID_DIM]).0,
            grid_display_height: uniform_settable(Type::F32, vec![GRID_DIM]).0,
        }
    }
}

impl Default for Unified {
    fn default() -> Self {
        Self::new()
    }
}

/// `pow2Ceil` — `Fn( ( [ x ] ) => { … } ).setLayout( { name: 'pow2Ceil', type:
/// 'uint', inputs: [ { name: 'x', type: 'uint' } ] } )`.
pub fn pow2_ceil(x: NodeRef) -> NodeRef {
    let def = shader_fn(
        Some("pow2Ceil"),
        vec![("x", Type::U32)],
        Type::U32,
        |args| {
            let x = args[0].clone();
            let val = to_var(Some("val"), x.sub(1.0));
            let mut statements = vec![
                if_then(x.equal(uint(0)), vec![return_statement(uint(1))]),
                val.clone(),
            ];
            for shift in [1.0, 2.0, 4.0, 8.0, 16.0] {
                statements.push(val.assign(val.bit_or(val.shift_right(shift))));
            }
            block(statements, val.add(1.0))
        },
    );
    call(&def, vec![x])
}

/// `createReduce1Fn( { dispatchSize, numElements, inputBuffer, workgroupSize
/// } )`: each invocation sums every `dispatchSize`-th element from its own
/// index and writes the sum back at its index.
pub fn create_reduce1(
    dispatch_size: u32,
    num_elements: u32,
    input: &StorageArray,
    workgroup_size: u32,
) -> ComputeFlow {
    let dispatch = to_var(Some("dispatchSize"), uint(dispatch_size));
    let t_sum = to_var(None, uint(0));
    let k = to_var(Some("k"), instance_index());
    let statements = vec![
        dispatch.clone(),
        t_sum.clone(),
        k.clone(),
        loop_while(
            k.less_than(uint(num_elements)),
            vec![
                t_sum.add_assign(input.element(k.clone())),
                k.add_assign(dispatch.clone()),
            ],
        ),
        input.element(instance_index()).assign(t_sum),
    ];
    let mut flow = ComputeFlow::new(statements, dispatch_size as usize);
    flow.workgroup_size = [workgroup_size, 1, 1];
    flow
}

/// `createReduce2Fn( { workgroupSize, dispatchSize, numElements, inputBuffer
/// } )`: the strided sums go into workgroup memory, then a tree halves them
/// to one per workgroup, written at the workgroup's index.
pub fn create_reduce2(
    workgroup_size: u32,
    dispatch_size: u32,
    num_elements: u32,
    input: &StorageArray,
) -> ComputeFlow {
    let t_sum = workgroup_array(Type::U32, workgroup_size as usize);
    let lid = invocation_local_index;
    let k = to_var(Some("k"), instance_index());
    let statements = vec![
        k.clone(),
        t_sum.element(lid()).assign(uint(0)),
        loop_while(
            k.less_than(uint(num_elements)),
            vec![
                t_sum.element(lid()).add_assign(input.element(k.clone())),
                k.add_assign(uint(dispatch_size)),
            ],
        ),
        workgroup_barrier(),
        // Reset the loop condition (account for numWorkgroups % 2 != 0)
        k.assign(pow2_ceil(uint(workgroup_size)).div(2.0)),
        loop_while(
            k.greater_than(0.0),
            vec![
                if_then(
                    lid()
                        .less_than(k.clone())
                        .and(lid().add(k.clone()).less_than(f64::from(workgroup_size))),
                    vec![t_sum
                        .element(lid())
                        .add_assign(t_sum.element(lid().add(k.clone())))],
                ),
                workgroup_barrier(),
                k.div_assign(2.0),
            ],
        ),
        if_then(
            lid().equal(uint(0)),
            vec![input
                .element(workgroup_id().x())
                .assign(t_sum.element(uint(0)))],
        ),
    ];
    let mut flow = ComputeFlow::new(statements, dispatch_size as usize);
    flow.workgroup_size = [workgroup_size, 1, 1];
    flow
}

/// `createSubgroupArray( type, workgroupSize, minSubgroupSize = 4 )`:
/// "Create array with enough indices for worst-case subgroup size".
fn create_subgroup_array(workgroup_size: u32) -> WorkgroupArray {
    workgroup_array(Type::U32, (workgroup_size / 4) as usize)
}

/// `RowReduce( { workgroupSize, inputBuffer, total, rowOffset,
/// currentRowSize, workPerThread } )`, unvectorized (the page passes
/// `vectorized: false` everywhere, and its vectorized branch is never built).
fn row_reduce(
    workgroup_size: u32,
    input: &StorageArray,
    total: &NodeRef,
    row_offset: &NodeRef,
    current_row_size: NodeRef,
    work_per_thread: u32,
) -> Vec<NodeRef> {
    // Number of unvectorized elements each workgroup can ingest
    let block_size = uint(workgroup_size).mul(f64::from(work_per_thread));
    let block_ = to_var(Some("block"), uint(0));
    let block_limiter = to_var(
        Some("blockLimiter"),
        current_row_size.div(block_size.clone()),
    );
    let block_offset = block_.mul(block_size);
    let start_thread = block_offset.add(invocation_local_index().mul(f64::from(work_per_thread)));
    let local_thread_offset = to_var(Some("localThreadOffset"), uint(0));
    vec![
        block_.clone(),
        block_limiter.clone(),
        loop_while(
            block_.less_than(block_limiter),
            vec![
                local_thread_offset.clone(),
                loop_while(
                    local_thread_offset.less_than(f64::from(work_per_thread)),
                    vec![
                        total.add_assign(
                            input.element(
                                row_offset
                                    .add(start_thread)
                                    .add(local_thread_offset.clone()),
                            ),
                        ),
                        // Increment up a thread
                        local_thread_offset.add_assign(1.0),
                    ],
                ),
                // Increment up a block
                block_.add_assign(1.0),
            ],
        ),
    ]
}

/// `WorkgroupReduce( { total, workgroupSize } )`: `subgroupAdd()` the totals,
/// then fold the subgroup sums through a workgroup array until one subgroup
/// holds them all.
fn workgroup_reduce(total: &NodeRef, workgroup_size: u32) -> Vec<NodeRef> {
    let subgroup_sums = create_subgroup_array(workgroup_size);
    let lid = invocation_local_index;
    let delta = to_var(Some("delta"), uint(workgroup_size).div(subgroup_size()));
    let subgroup_meta_rank = lid().div(subgroup_size());
    vec![
        // Assign sum of all values in subgroup to total
        total.assign(subgroup_add(total.clone())),
        delta.clone(),
        loop_while(
            delta.to(Type::F32).greater_than(1.0),
            vec![
                // Each subgroup will populate the subgroupSums array
                if_then(
                    invocation_subgroup_index().equal(0.0),
                    vec![subgroup_sums
                        .element(subgroup_meta_rank)
                        .assign(total.clone())],
                ),
                // Ensure that all subgroups in the workgroup have populated
                // the workgroup memory array
                workgroup_barrier(),
                total.assign(
                    lid()
                        .less_than(delta.clone())
                        .select(subgroup_sums.element(lid()), uint(0))
                        .uniform_flow(),
                ),
                total.assign(subgroup_add(total.clone())),
                delta.div_assign(subgroup_size()),
            ],
        ),
    ]
}

/// `createReduce3Fn( { workgroupSize, workPerThread, inputBuffer,
/// intermediateBuffer, rowSize } )( ).compute( count, [ workgroupSize ] )`:
/// one row per workgroup, summed by [`row_reduce`] and [`workgroup_reduce`],
/// its total written at the workgroup's index of `intermediate`.
pub fn create_reduce3(
    workgroup_size: u32,
    work_per_thread: u32,
    input: &StorageArray,
    intermediate: &StorageArray,
    row_size: u32,
    count: usize,
) -> ComputeFlow {
    let input_size = uint(input.count() as u32);
    let row_offset = workgroup_id().x().mul(f64::from(row_size));
    // If the current rows elements exceed the bounds of the input, select
    // either 0 or number of elements left, otherwise, select existing ROW_SIZE
    let current_row_size = row_offset
        .add(f64::from(row_size))
        .greater_than(input_size.clone())
        .select(
            input_size
                .greater_than(row_offset.clone())
                .select(input_size.sub(row_offset.clone()), uint(0))
                .uniform_flow(),
            uint(row_size),
        )
        .uniform_flow();
    let total = to_var(Some("total"), uint(0));
    let mut statements = vec![total.clone()];
    statements.extend(row_reduce(
        workgroup_size,
        input,
        &total,
        &row_offset,
        current_row_size,
        work_per_thread,
    ));
    statements.extend(workgroup_reduce(&total, workgroup_size));
    // Populate each workgroup with its reduction
    statements.push(if_then(
        invocation_local_index().equal(0.0),
        vec![intermediate.element(workgroup_id().x()).assign(total)],
    ));
    let mut flow = ComputeFlow::new(statements, count);
    flow.workgroup_size = [workgroup_size, 1, 1];
    flow
}

/// `createReduce4Fn( { size, workPerThread, workgroupSize, inputBuffer,
/// intermediateBuffer } )`: each invocation adds `workPerThread` `uvec4`s a
/// subgroup apart, the subgroup sums them, and a spine of `subgroupAdd()`s
/// over the workgroup array leaves the workgroup's sum in its last slot.
pub fn create_reduce4(
    size: u32,
    work_per_thread: u32,
    workgroup_size: u32,
    max_workgroup_size: u32,
    input: &StorageArray,
    intermediate: &StorageArray,
) -> ComputeFlow {
    const ELEMENTS_PER_VEC4: u32 = 4;
    // The number of individual elements a single workgroup will access
    let partition_size = workgroup_size * work_per_thread * ELEMENTS_PER_VEC4;
    let vec_size = size.div_ceil(ELEMENTS_PER_VEC4);
    let num_workgroups = size.div_ceil(partition_size);
    // Currently no way to specify dispatch size in increments of workgroups,
    // so we convert to numInvocations
    let num_invocations = num_workgroups * workgroup_size;

    let per_subgroup_reduction_array = create_subgroup_array(workgroup_size);
    let lid = invocation_local_index;

    // Get the index of the subgroup within the workgroup
    let subgroup_meta_rank = lid().div(subgroup_size());
    // Each subgroup block scans across 4 subgroups. So when we move into a
    // new subgroup, align that subgroups' accesses to the next 4 subgroups
    let subgroup_offset = to_var_intent(
        subgroup_meta_rank
            .mul(subgroup_size())
            .mul(f64::from(work_per_thread)),
    );
    // Per workgroup, offset by number of vectorized elements scanned per
    // workgroup
    let workgroup_offset = workgroup_id()
        .x()
        .mul(uint(max_workgroup_size).mul(f64::from(work_per_thread)));
    let start_thread = to_var_intent(subgroup_offset.add(workgroup_offset));
    let subgroup_reduction = to_var_intent(uint(0));
    // `uint( numWorkgroups ).sub( 1 )`, built afresh in each `If` as the page
    // writes it: one node read twice would be a temp of its own.
    let last = || uint(num_workgroups).sub(1.0);

    let loop_over_block = |value: Box<dyn Fn() -> NodeRef>| {
        loop_options(
            "currentSubgroupInBlock",
            Type::U32,
            uint(0),
            float(f64::from(work_per_thread)),
            "<",
            |_| {
                vec![
                    subgroup_reduction.add_assign(value()),
                    // Increment so thread will scan value in next subgroup
                    start_thread.add_assign(subgroup_size()),
                ]
            },
        )
    };

    // Three declares `startThread` and `subgroupReduction` where they are
    // made, ahead of the two `If`s whose loops first assign them.
    let mut statements = vec![
        subgroup_offset.add_assign(invocation_subgroup_index()),
        start_thread.clone(),
        subgroup_reduction.clone(),
    ];
    // Each thread will accumulate values from across 'workPerThread' subgroups
    let st = start_thread.clone();
    let inp = input.clone();
    statements.push(if_then(
        workgroup_id().x().less_than(last()),
        vec![loop_over_block(Box::new(move || {
            // Sum values within vec4 together by using result of dot product
            dot(uvec4(1, 1, 1, 1), inp.element(st.clone()))
        }))],
    ));
    // Ensure that the last workgroup does not access out of bounds indices
    let st = start_thread.clone();
    let inp = input.clone();
    statements.push(if_then(
        workgroup_id().x().equal(last()),
        vec![loop_over_block(Box::new(move || {
            // Ensure index is less than number of available vectors in
            // inputBuffer
            let val = st
                .less_than(uint(vec_size))
                .select(inp.element(st.clone()), uvec4(0, 0, 0, 0))
                .uniform_flow();
            dot(val, uvec4(1, 1, 1, 1))
        }))],
    ));
    statements.push(subgroup_reduction.assign(subgroup_add(subgroup_reduction.clone())));
    // Delegate one thread per subgroup to assign each subgroup's reduction to
    // the workgroup array
    statements.push(if_then(
        invocation_subgroup_index().equal(uint(0)),
        vec![per_subgroup_reduction_array
            .element(subgroup_meta_rank)
            .assign(subgroup_reduction.clone())],
    ));
    // Ensure that each workgroup has populated the perSubgroupReductionArray
    // with data from each of it's subgroups
    statements.push(workgroup_barrier());

    // WORKGROUP LEVEL REDUCE
    let subgroup_size_log = to_var(
        Some("subgroupSizeLog"),
        subgroup_size().count_trailing_zeros(),
    );
    let spine_size = uint(workgroup_size).shift_right(subgroup_size_log.clone());
    let spine_size_log = to_var(Some("spineSizeLog"), spine_size.count_trailing_zeros());
    // Align size to powers of subgroupSize
    let squared_subgroup_log =
        to_var_intent(spine_size_log.add(subgroup_size_log.clone()).sub(1.0));
    let aligned_size = to_var(
        Some("alignedSize"),
        uint(1).shift_left(squared_subgroup_log.clone()),
    );
    let offset = to_var_intent(uint(0));
    statements.push(subgroup_size_log.clone());
    statements.push(spine_size_log.clone());
    statements.push(squared_subgroup_log.div_assign(subgroup_size_log.clone()));
    statements.push(squared_subgroup_log.mul_assign(subgroup_size_log.clone()));
    statements.push(aligned_size.clone());
    statements.push(offset.clone());

    // In cases where the number of subgroups in a workgroup is greater than
    // the subgroup size itself, we need to iterate over the array again to
    // capture all the data in the workgroup array buffer
    let spine = spine_size.clone();
    let array = per_subgroup_reduction_array.clone();
    let size_log = subgroup_size_log.clone();
    let off = offset.clone();
    statements.push(loop_shift_update(
        "j",
        Type::U32,
        subgroup_size(),
        aligned_size,
        "<=",
        "<<= subgroupSizeLog",
        move |_| {
            let subgroup_index = lid().add(1.0).shift_left(off.clone()).sub(1.0);
            let is_valid = to_var(
                Some("isValidSubgroupIndex"),
                subgroup_index.less_than(spine.clone()),
            );
            // Reduce values within the local workgroup memory. Set toVar to
            // ensure subgroupAdd executes before (not within) the if
            // statement.
            let t = to_var(
                Some("t"),
                subgroup_add(
                    is_valid
                        .select(array.element(subgroup_index.clone()), uint(0))
                        .uniform_flow(),
                ),
            );
            vec![
                is_valid.clone(),
                t.clone(),
                // Can assign back to workgroupArray since all subgroup threads
                // work in lockstop for subgroupAdd
                if_then(is_valid, vec![array.element(subgroup_index).assign(t)]),
                // Ensure all threads have completed work
                workgroup_barrier(),
                off.add_assign(size_log.clone()),
            ]
        },
    ));

    // Assign single thread from workgroup to assign workgroup reduction
    statements.push(if_then(
        lid().equal(uint(0)),
        vec![intermediate
            .element(workgroup_id().x())
            .assign(per_subgroup_reduction_array.element(spine_size.to(Type::U32).sub(1.0)))],
    ));

    let mut flow = ComputeFlow::new(statements, num_invocations as usize);
    flow.workgroup_size = [max_workgroup_size, 1, 1];
    flow
}

/// `createIncorrectBaselineFn( { inputBuffer } )( ).compute( size )`.
pub fn create_incorrect_baseline(input: &StorageArray) -> ComputeFlow {
    ComputeFlow::new(
        vec![input.element(instance_index()).assign(99999.0)],
        SIZE as usize,
    )
}

/// One side's storage, its `effectController` uniforms and what the page
/// builds from them alone: the buffers `init()` makes (all ones), the two
/// reset kernels, Reduce 0's dispatches and the four display nodes.
pub struct StorageArrays {
    /// `inputStorage`: `instancedArray( array, 'uint' )` over the ones.
    pub input: StorageArray,
    /// `inputVectorizedStorage`: `storage( new
    /// THREE.StorageInstancedBufferAttribute( array, 4 ), 'uvec4', vecSize )`,
    /// the same JS array behind a second attribute, so a second GPU buffer.
    pub input_vectorized: StorageArray,
    /// `workgroupSumsStorage`: `numRows` zeros.
    pub workgroup_sums: StorageArray,
    /// `highlight: uniform( 0 )` — whether the plane shows the validation.
    pub highlight: SettableValue,
    highlight_node: NodeRef,
    /// `numThreadsDispatched: uniform( size / 2 )` — Reduce 0's stride.
    pub num_threads_dispatched: SettableValue,
    num_threads_node: NodeRef,
    unified: Unified,
}

impl StorageArrays {
    pub fn new(unified: Unified) -> Self {
        // `const array = new Uint32Array( Array.from( { length: size }, () => 1 ) );`
        let ones = || TypedArray::U32(vec![1; SIZE as usize]);
        // Represents array of data as uints in compute shader.
        // `.setPBO( true )` picks how the WebGL backend reads it; `.setName(
        // … )` names three's binding (the port's are `NodeBuffer_N`).
        let input_attribute = StorageBufferAttribute::new_instanced(ones(), 1, ArrayKind::U32);
        let input = storage(&input_attribute, Type::U32, SIZE as usize);
        // Represents array of data as vec4s in compute shader;
        let vec4_attribute = StorageBufferAttribute::new_instanced(ones(), 4, ArrayKind::U32);
        let input_vectorized = storage(&vec4_attribute, Type::UVec4, VEC_SIZE as usize);
        // Reduce 3 Calculations
        let workgroup_sums = instanced_array(NUM_ROWS as usize, Type::U32);
        let (highlight_node, highlight) = uniform_settable(Type::F32, vec![0.0]);
        let (num_threads_node, num_threads_dispatched) =
            uniform_settable(Type::F32, vec![f64::from(SIZE / 2)]);
        Self {
            input,
            input_vectorized,
            workgroup_sums,
            highlight,
            highlight_node,
            num_threads_dispatched,
            num_threads_node,
            unified,
        }
    }

    /// `computeResetBufferFn().compute( size )`: every element back to 1.
    pub fn reset_buffer(&self) -> ComputeFlow {
        ComputeFlow::new(
            vec![self.input.element(instance_index()).assign(1.0)],
            SIZE as usize,
        )
    }

    /// `computeResetWorkgroupSumsFn().compute( 256 )`.
    pub fn reset_workgroup_sums(&self) -> ComputeFlow {
        ComputeFlow::new(
            vec![self.workgroup_sums.element(instance_index()).assign(0.0)],
            256,
        )
    }

    /// `computeReduce0Fn.compute( i, [ maxWorkgroupSize ] )` for `i = size /
    /// 2` down to 1: one kernel, its stride uniform halved between dispatches.
    pub fn reduce0(&self, max_workgroup_size: u32) -> Vec<ComputeFlow> {
        let body = vec![self.input.element(instance_index()).add_assign(
            self.input
                .element(instance_index().add(self.num_threads_node.clone())),
        )];
        let mut calls = Vec::new();
        let mut i = SIZE / 2;
        while i >= 1 {
            let mut flow = ComputeFlow::new(body.clone(), i as usize);
            flow.workgroup_size = [max_workgroup_size, 1, 1];
            calls.push(flow);
            i /= 2;
        }
        calls
    }

    /// `displayNodes`, in [`DISPLAY_MODES`]' order.
    pub fn display_nodes(&self) -> Vec<NodeRef> {
        display_nodes(
            &self.input,
            &self.workgroup_sums,
            &self.unified,
            &self.highlight_node,
        )
    }
}

/// One side's `effectController`.
pub struct Controller {
    /// The algorithm this side runs, an entry of [`ALGORITHMS`].
    pub algo: &'static str,
    /// `state`, the GUI's display-state field.
    pub state: State,
    /// The display mode, an entry of [`DISPLAY_MODES`].
    pub display_mode: &'static str,
}

/// What one `init( leftSideDisplay )` call makes.
pub struct Canvas {
    pub scene: Scene,
    pub camera: OrthographicCamera,
    /// `leftSideDisplay`; the right canvas is styled `left: 50%`.
    pub left: bool,
    pub controller: Controller,
    pub arrays: StorageArrays,
    pub reset_buffer: ComputeFlow,
    pub reset_workgroup_sums: ComputeFlow,
    /// `reduce0Calls`: one kernel, dispatched eighteen times with its stride
    /// uniform halved each time.
    pub reduce0: Vec<ComputeFlow>,
    /// `calls[ algorithm ]` for the other five, in [`ALGORITHMS`]' order.
    pub calls: Vec<Vec<ComputeFlow>>,
    /// `displayNodes`, in [`DISPLAY_MODES`]' order.
    pub display_nodes: Vec<NodeRef>,
}

pub struct App {
    pub renderer: Renderer,
    /// `init()` then `init( false )`.
    pub canvases: [Canvas; 2],
    pub unified: Unified,
    /// The `#left_side_display` / `#right_side_display` text after each
    /// canvas's last run.
    pub timestamps: [String; 2],
    /// Steps taken, the first by the first [`animate`].
    pub steps: u64,
    /// The page's clock: `setTimeout( stepAnimation, 1000 )` reads real time;
    /// under the harness it is pinned at zero, so the graded frame follows
    /// exactly one step.
    pub timer: Timer,
    width: f64,
    height: f64,
}

/// `getColor( bufferToCheck, colorChanger, width, height )`.
fn get_color(
    buffer_to_check: &StorageArray,
    color_changer: &NodeRef,
    width: &NodeRef,
    height: &NodeRef,
    highlight: &NodeRef,
) -> (Vec<NodeRef>, NodeRef) {
    let subtracter = color_changer.to(Type::F32).div(width.mul(height.clone()));
    let color = to_var(None, subtracter.one_minus().to(Type::Vec3));
    // Validate that element 0 is equal to expected result of reduction
    let statements = vec![
        color.clone(),
        if_then(
            highlight.equal(1.0),
            vec![if_else(
                buffer_to_check.element(uint(0)).equal(f64::from(SIZE)),
                vec![color.assign(vec3_join(vec![
                    float(0.0),
                    subtracter.one_minus(),
                    float(0.0),
                ]))],
                vec![color.assign(vec3_join(vec![
                    subtracter.one_minus(),
                    float(0.0),
                    float(0.0),
                ]))],
            )],
        ),
    ];
    (statements, color)
}

/// The four `displayNodes[ mode ] = Fn( () => { … } )()`, in
/// [`DISPLAY_MODES`]' order.
fn display_nodes(
    input: &StorageArray,
    workgroup_sums: &StorageArray,
    unified: &Unified,
    highlight: &NodeRef,
) -> Vec<NodeRef> {
    let display = |element: Box<dyn Fn(&NodeRef) -> NodeRef>,
                   width: NodeRef,
                   height: NodeRef,
                   pre: Vec<NodeRef>| {
        let color_changer = to_var(None, uint(0));
        let color = to_var(Some("color"), vec3(0.0, 0.0, 0.0));
        let (get, got) = get_color(input, &color_changer, &width, &height, highlight);
        let mut statements = pre;
        statements.push(color_changer.clone());
        statements.push(color.clone());
        statements.push(color_changer.assign(element(&color_changer)));
        statements.extend(get);
        statements.push(color.assign(got));
        block(statements, color)
    };

    // 'Input Grid'
    let grid = {
        let new_uv = uv().mul(join(
            Type::Vec2,
            vec![
                unified.grid_display_width.clone(),
                unified.grid_display_height.clone(),
            ],
        ));
        let pixel = join(
            Type::UVec2,
            vec![uint_of(new_uv.x().floor()), uint_of(new_uv.y().floor())],
        );
        let element_index = uint_of(unified.grid_display_width.clone())
            .mul(pixel.y())
            .add(pixel.x());
        let input = input.clone();
        display(
            Box::new(move |_| input.element(element_index.clone())),
            unified.grid_element_width.clone(),
            unified.grid_element_height.clone(),
            Vec::new(),
        )
    };

    // 'Input Log2'
    let log2 = {
        let new_uv = uv().mul(vec2(18.0, 18.0)).mul(1.0);
        let input = input.clone();
        display(
            Box::new(move |_| input.element(uint(1).shift_left(new_uv.x()))),
            unified.grid_element_width.clone(),
            unified.grid_element_height.clone(),
            Vec::new(),
        )
    };

    // 'Input Element 0' — "Clamp display of single element to shade where
    // green is still readable"
    let element0 = {
        let input = input.clone();
        display(
            Box::new(move |_| input.element(uint(0)).clamp(0.0, f64::from(SIZE / 2))),
            unified.grid_element_width.clone(),
            unified.grid_element_height.clone(),
            Vec::new(),
        )
    };

    // 'Workgroup Sum Grid'
    let sums = {
        let width = uint(8);
        let height = uint(16);
        let new_uv = uv().mul(join(Type::Vec2, vec![width.clone(), height.clone()]));
        let pixel = join(
            Type::UVec2,
            vec![uint_of(new_uv.x().floor()), uint_of(new_uv.y().floor())],
        );
        let element_index = uint_of(width.clone()).mul(pixel.y()).add(pixel.x());
        let workgroup_sums = workgroup_sums.clone();
        display(
            Box::new(move |_| workgroup_sums.element(element_index.clone())),
            width,
            height,
            Vec::new(),
        )
    };

    vec![grid, log2, element0, sums]
}

/// `uint( node )` — a conversion node, written `u32( … )` when the operand is
/// not already a `u32`.
fn uint_of(node: NodeRef) -> NodeRef {
    node.to(Type::U32)
}

/// The scene half of one `init( leftSideDisplay )`, with its buffers and
/// kernels; `max_workgroup_size` is the device's, read after the first
/// dispatch as the page does.
fn init_canvas(left: bool, unified: &Unified, max_workgroup_size: u32) -> Canvas {
    let aspect = (INNER_WIDTH / 2.0) / INNER_HEIGHT;
    let mut camera = OrthographicCamera::new(-aspect, aspect, 1.0, -1.0, 0.0, 2.0);
    camera.object.position.z = 1.0;

    let mut scene = Scene::new();

    let arrays = StorageArrays::new(unified.clone());
    let reset_buffer = arrays.reset_buffer();
    let reset_workgroup_sums = arrays.reset_workgroup_sums();
    let reduce0 = arrays.reduce0(max_workgroup_size);
    let (input, input_vectorized, workgroup_sums) = (
        &arrays.input,
        &arrays.input_vectorized,
        &arrays.workgroup_sums,
    );

    let m = max_workgroup_size;
    let reduce1 = vec![
        // Accumulation
        create_reduce1(m * m, SIZE, input, m),
        // 1 Block accumulation
        create_reduce1(m, m * m, input, m),
        // Final result
        create_reduce1(1, m, input, 1),
    ];
    let reduce2 = vec![
        // Accumulate within workgroups
        create_reduce2(m, m * m, SIZE, input),
        // 1 Block accumulation
        create_reduce2(m, m, m, input),
    ];
    let reduce3 = vec![
        create_reduce3(
            m,
            4,
            input,
            workgroup_sums,
            ROW_SIZE,
            (m * NUM_ROWS) as usize,
        ),
        create_reduce3(32, 4, workgroup_sums, input, ROW_SIZE, 32),
    ];
    let reduce4 = vec![
        create_reduce4(SIZE, 4, m, m, input_vectorized, workgroup_sums),
        create_reduce3(32, 4, workgroup_sums, input, ROW_SIZE, 32),
    ];
    let incorrect = vec![create_incorrect_baseline(input)];

    let display_nodes = arrays.display_nodes();

    let controller = if left {
        Controller {
            algo: ALGORITHMS[0],
            state: State::RunAlgo,
            display_mode: DISPLAY_MODES[1],
        }
    } else {
        Controller {
            algo: ALGORITHMS[4],
            state: State::RunAlgo,
            display_mode: DISPLAY_MODES[2],
        }
    };

    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0x00ff00);
    let mode = DISPLAY_MODES
        .iter()
        .position(|&d| d == controller.display_mode)
        .expect("a display mode");
    material.color_node = Some(display_nodes[mode].clone());

    let plane = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);
    scene.add(&plane);

    scene.set_background(Color::from_hex(if left { 0x313131 } else { 0x212121 }));

    Canvas {
        scene,
        camera,
        left,
        controller,
        arrays,
        reset_buffer,
        reset_workgroup_sums,
        reduce0,
        calls: vec![reduce1, reduce2, reduce3, reduce4, incorrect],
        display_nodes,
    }
}

pub fn init() -> App {
    // `unifiedEffectController`'s uniforms.
    let unified = Unified::new();

    // `new THREE.WebGPURenderer( { antialias: false, trackTimestamp: true } )`,
    // one for both canvases: see the module docs.
    let mut parameters = RendererParameters::default();
    parameters.track_timestamp = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // "Unfortunately, need to arbitrarily run compute shader to get access
    // to device limits": the page reads them after its first dispatch.
    let max_workgroup_size = renderer.limits().max_compute_workgroup_size_x;

    let left = init_canvas(true, &unified, max_workgroup_size);
    let right = init_canvas(false, &unified, max_workgroup_size);

    // `renderer.compute( computeResetBuffer );`, once per canvas.
    renderer.compute(&left.reset_buffer).unwrap();
    renderer.compute(&right.reset_buffer).unwrap();

    App {
        renderer,
        canvases: [left, right],
        unified,
        timestamps: [String::new(), String::new()],
        steps: 0,
        timer: Timer::new(),
        width: INNER_WIDTH,
        height: INNER_HEIGHT,
    }
}

/// `stepAnimation()` for both canvases: run, validate or reset, render into
/// the canvas's half, and move to the next state.
pub fn step_animation(app: &mut App) {
    let half = app.width / 2.0;
    app.renderer.set_scissor_test(true);
    for (canvas, panel) in app.canvases.iter_mut().zip(&mut app.timestamps) {
        let controller = &mut canvas.controller;
        match controller.state {
            State::Reset => {
                app.renderer.compute(&canvas.reset_buffer).unwrap();
                app.renderer.compute(&canvas.reset_workgroup_sums).unwrap();
            }
            State::RunAlgo => {
                // `renderer.info.reset()` with `autoReset = false`.
                app.renderer.info_mut().reset();
                let mut compute = Duration::ZERO;
                let mut measured = true;
                let mut resolve = |renderer: &mut Renderer| match renderer
                    .resolve_timestamps(TimestampQuery::Compute)
                {
                    Some(t) => compute += t,
                    None => measured = false,
                };
                if controller.algo == ALGORITHMS[0] {
                    let mut m = f64::from(SIZE / 2);
                    for reduce0 in &canvas.reduce0 {
                        canvas.arrays.num_threads_dispatched.set(vec![m]);
                        // Do a reduction step
                        app.renderer.compute(reduce0).unwrap();
                        resolve(&mut app.renderer);
                        m /= 2.0;
                    }
                } else {
                    let index = ALGORITHMS
                        .iter()
                        .position(|&a| a == controller.algo)
                        .expect("an algorithm");
                    for call in &canvas.calls[index - 1] {
                        app.renderer.compute(call).unwrap();
                        resolve(&mut app.renderer);
                    }
                }
                *panel = run_text(
                    controller.algo,
                    app.renderer.info().compute.calls,
                    measured.then_some(compute),
                );
            }
            State::Validate => {}
        }

        let left = if canvas.left { 0.0 } else { half };
        app.renderer.set_viewport(left, 0.0, half, app.height);
        app.renderer.set_scissor(left, 0.0, half, app.height);
        app.renderer.render(&canvas.scene, &mut canvas.camera);
        let _ = app.renderer.resolve_timestamps(TimestampQuery::Render);

        // Validate next state
        controller.state = match controller.state {
            State::RunAlgo => {
                canvas.arrays.highlight.set(vec![1.0]);
                State::Validate
            }
            State::Validate => {
                canvas.arrays.highlight.set(vec![0.0]);
                State::Reset
            }
            State::Reset => State::RunAlgo,
        };
    }
    app.renderer.set_scissor_test(false);
    app.steps += 1;
}

/// The side panel's line after a run: `Compute <algo>: N pass in T ms`, with
/// "unsupported" in place of a time the device cannot measure (TRS41's rule:
/// never an estimate).
pub fn run_text(algo: &str, passes: u64, compute: Option<Duration>) -> String {
    let time = match compute {
        Some(t) => format!("{:.6}ms", t.as_secs_f64() * 1000.0),
        None => "unsupported".to_string(),
    };
    format!("Compute {algo}: {passes} pass in {time}")
}

/// One frame at the page's clock: a step at load and once a second after,
/// as the page's `setTimeout` chain runs, and in between a plain re-render of
/// both halves, which is what the page's animation loop draws in a browser.
pub fn animate(app: &mut App) {
    app.timer.update();
    let seconds = app.timer.get_elapsed();
    frame(app, seconds);
}

/// The frame at `seconds` since the page loaded.
pub fn frame(app: &mut App, seconds: f64) {
    let due = (seconds / STEP_SECONDS).floor() as u64 + 1;
    if app.steps < due {
        step_animation(app);
        return;
    }
    let half = app.width / 2.0;
    app.renderer.set_scissor_test(true);
    for canvas in &mut app.canvases {
        let left = if canvas.left { 0.0 } else { half };
        app.renderer.set_viewport(left, 0.0, half, app.height);
        app.renderer.set_scissor(left, 0.0, half, app.height);
        app.renderer.render(&canvas.scene, &mut canvas.camera);
    }
    app.renderer.set_scissor_test(false);
}

/// The page's `onWindowResize()`, once per canvas: each keeps its frustum
/// height and takes half the window's aspect.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.width = width;
    app.height = height;
    app.renderer.set_size(width, height);
    let aspect = (width / 2.0) / height;
    for canvas in &mut app.canvases {
        let camera = &mut canvas.camera;
        let frustum_height = camera.top - camera.bottom;
        camera.left = -frustum_height * aspect / 2.0;
        camera.right = frustum_height * aspect / 2.0;
        camera.update_projection_matrix();
    }
}

/// The example's controls, for a host that has a pointer. `None` here: the
/// page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once, for a host delivering pointer
/// events. `None` here: the page creates no controls.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

#[allow(dead_code)]
fn main() {
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);
    println!("{}", app.timestamps.join("\n"));

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_compute_reduce.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_says_unsupported_rather_than_a_number() {
        assert_eq!(
            run_text(ALGORITHMS[4], 2, None),
            "Compute Reduce 4 (Subgroup Optimized): 2 pass in unsupported"
        );
        assert_eq!(
            run_text(ALGORITHMS[0], 18, Some(Duration::from_micros(1500))),
            "Compute Reduce 0 (N/2): 18 pass in 1.500000ms"
        );
    }

    #[test]
    fn the_sizes_are_the_pages() {
        assert_eq!(VEC_SIZE, 65536);
        assert_eq!(ROW_SIZE, 2048);
        assert_eq!(NUM_ROWS, 128);
    }
}
