//! Port of `three.js/examples/webgpu_compute_sort_bitonic.html`, calling the
//! three-rs API in the same order the page's `initBitonicSort()` and
//! `initGlobalSwapOnly()` do. Ported from three.js r187 (5f610f5), MIT; see
//! LICENSE-three.js. The bitonic sort itself is
//! [`BitonicSort`](three_rs::addons::bitonic_sort::BitonicSort), three's
//! `examples/jsm/gpgpu/BitonicSort.js`.
//!
//! # What this page is
//!
//! Two canvases side by side, each half the window wide, each sorting the
//! same 16384 numbers (`0..16384`, shuffled) one step at a time and showing
//! them as a 128 × 128 grid on a unit plane, a value's grey `1 - v / 16384`.
//! The left sorts with `BitonicSort` (its first step sorts every block of 128
//! in workgroup memory); the right swaps only in storage buffers, three
//! kernels a step (a flip or disperse into a temporary buffer, the buffer
//! copied back, the next span set). In the page's "Swap Zone Highlight" mode
//! the two halves of every block being compared are tinted red and green, and
//! blue joins them while the left's step is local. Each side steps on its own
//! `setTimeout`: 100 ms between steps and a second's pause on the sorted grid
//! before the shuffled numbers come back.
//!
//! # The frame
//!
//! Under the e2e harness the window is 800 × 500, so each canvas is 400 × 500
//! with its own renderer (`antialias: false`). The port has one 800 × 500
//! canvas: each side renders its scene, over its own background, into a
//! 400 × 500 target of its own (its canvas), and the target's pixels are then
//! copied one for one into the side's half of the canvas (`textureLoad` at the
//! fragment's pixel, viewport and scissor on the half). Drawing the right
//! side straight into the right half, through a viewport 400 pixels in, put
//! its 128 × 128 grid's cell edges (one every 1.953125 pixels, some on pixel
//! centres) through another rasterizer offset than three's own canvas has, and
//! two pixel columns of cells landed on the other side of an edge. The
//! targets are `HalfFloatType`, so the colours keep their precision to the
//! canvas, which applies the output colour transform as three's canvases do.
//!
//! Three's deterministic injection freezes `performance.now()` but not
//! `setTimeout`, so three's own frame shows however many steps the browser
//! ran before the harness grabbed it (three's e2e list has the page under
//! "Timing issues?"). Its frame here is taken with the page's timers held to
//! the frozen clock (`tools/dump-webgpu.mjs --hold-timers`; docs/grader.md,
//! "Locally graded on Metal, timers held"): at time 0 each side has run its
//! `computeInit` and its first step, and no timer is due. The port's timers
//! run on the page's clock ([`animate`] fires the ones due), so at time 0 it
//! draws the same: the left's local swap done, the right's first flip.
//!
//! `Math.random()` is three's deterministic one; the left's shuffle takes
//! draws 0 to 16383 and the right's 16384 to 32767, in the order the two
//! `async` inits reach `randomizeDataArray()`. The GUI (lil-gui) and the DOM
//! captions are not drawn.

use std::rc::Rc;

use three_rs::addons::bitonic_sort::{disperse_indices, flip_indices, step_type, BitonicSort};
use three_rs::addons::controls::OrbitControls;
use three_rs::cameras::OrthographicCamera;
use three_rs::core::{ArrayKind, StorageBufferAttribute, TypedArray};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    block, float, if_else, if_then, instance_index, int, screen_coordinate, storage, texture_load,
    to_var, uint, uniform_settable, uv, vec2_join, vec3_join, StorageArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::renderer::RenderTargetOptions;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    plane_geometry, Background, Color, Mesh, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera,
    RenderTarget, Renderer, RendererParameters, Scene, TextureType,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const size = 16384`.
pub const SIZE: usize = 16384;
/// `const gridDim = Math.sqrt( size )`.
pub const GRID_DIM: f64 = 128.0;
/// `MAX_STEPS`: `n ( n + 1 ) / 2` for `n = log2( size )`.
pub const MAX_STEPS: u32 = 105;

/// The page's `effectController` uniforms: `gridWidth`, `gridHeight` and
/// `highlight` (1, "Swap Zone Highlight").
struct EffectController {
    grid_width: NodeRef,
    grid_height: NodeRef,
    highlight: NodeRef,
}

/// One canvas: its scene and camera, and where its step timer stands.
pub struct Side {
    pub scene: Scene,
    pub camera: OrthographicCamera,
    pub current_step: u32,
    /// When the side's pending `setTimeout( stepAnimation, … )` is due, in
    /// the page's milliseconds.
    pub next_step_at: f64,
    /// The side's canvas: its scene is rendered here, at the canvas's size.
    pub target: RenderTarget,
    /// A plane over the side's half of the window that copies `target` into
    /// it, pixel for pixel.
    copy: Scene,
    /// Where the side's half starts, in canvas pixels: `( left, 0 )`.
    copy_offset: SettableValue,
}

impl Side {
    fn new(scene: Scene, camera: OrthographicCamera, width: f64, height: f64) -> Self {
        let mut options = RenderTargetOptions::default();
        options.texture_type = TextureType::HalfFloat;
        let target = RenderTarget::new_with_options(width as u32, height as u32, options)
            .expect("three-rs: HalfFloatType is a colour type");
        let (offset, copy_offset) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node = Some(texture_load(
            &target.texture(),
            screen_coordinate().sub(offset),
        ));
        let copy = Scene::new();
        copy.add(&Mesh::new(
            Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
            material,
        ));
        Self {
            scene,
            camera,
            current_step: 0,
            next_step_at: 0.0,
            target,
            copy,
            copy_offset,
        }
    }
}

/// The left canvas, `initBitonicSort()`.
pub struct Local {
    pub side: Side,
    pub sort: BitonicSort,
    pub elements: StorageArray,
    compute_reset: ComputeFlow,
}

/// The right canvas, `initGlobalSwapOnly()`.
pub struct Global {
    pub side: Side,
    pub elements: StorageArray,
    pub info: StorageArray,
    pub next_block_height: StorageArray,
    compute_bitonic_step: ComputeFlow,
    compute_set_algo: ComputeFlow,
    compute_align_current: ComputeFlow,
    compute_reset_buffers: ComputeFlow,
    compute_reset_algo: ComputeFlow,
}

pub struct App {
    pub renderer: Renderer,
    pub local: Local,
    pub global: Global,
    pub inner_width: f64,
    pub inner_height: f64,
    /// The camera the sides' copies are drawn with: the copy plane fills it.
    copy_camera: OrthographicCamera,
}

/// `randomizeDataArray( array )`: a Fisher-Yates shuffle from the end.
fn randomize_data_array(array: &mut [u32], random: &mut DeterministicRandom) {
    let mut current = array.len();
    while current != 0 {
        let pick = (random.next() * current as f64).floor() as usize;
        current -= 1;
        array.swap(current, pick);
    }
}

/// `new THREE.StorageInstancedBufferAttribute( array, 1 )` and `storage(
/// it, 'uint', count )`.
fn uint_storage(array: Vec<u32>) -> StorageArray {
    let count = array.len();
    let attribute =
        StorageBufferAttribute::new_instanced(TypedArray::U32(array), 1, ArrayKind::U32);
    storage(&attribute, Type::U32, count)
}

/// `getElementIndex( uv(), gridWidth, gridHeight )`: the grid cell under the
/// fragment, as the `uint` index of its element.
fn element_index(effect: &EffectController) -> NodeRef {
    let width = effect.grid_width.to(Type::U32);
    let height = effect.grid_height.to(Type::U32);
    let new_uv = uv().mul(vec2_join(vec![width.to(Type::F32), height.to(Type::F32)]));
    let pixel_x = new_uv.x().floor().to(Type::U32);
    let pixel_y = new_uv.y().floor().to(Type::U32);
    width.mul(pixel_y).add(pixel_x)
}

/// `createDisplayMesh2()` (left) and `createDisplayMesh()` (right): the
/// grid's greys, and in highlight mode the compared halves of each block red
/// and green (blue too while the step is local). `skip` is the algorithm
/// value that turns the highlight off (`SWAP_LOCAL` on the left, `NONE` on
/// the right); `block_height` the block the halves are counted in.
fn display_mesh(
    effect: &EffectController,
    elements: &StorageArray,
    algorithm: NodeRef,
    block_height: NodeRef,
    skip: u32,
) -> ObjectRef {
    let index = to_var(None, element_index(effect));
    // `getColor( colorChanger, gridWidth, gridHeight )`.
    let value = elements.element(index.clone()).to(Type::F32);
    let grey = float(1.0).sub(value.div(effect.grid_width.mul(effect.grid_height.clone())));
    let color = to_var(None, vec3_join(vec![grey.clone(), grey.clone(), grey]));

    let bool_check = to_var(
        None,
        index
            .modulo(block_height.clone())
            .less_than(block_height.div(uint(2)))
            .to(Type::I32),
    );
    let highlight = if_then(
        effect
            .highlight
            .equal(float(1.0))
            .and(algorithm.equal(uint(skip)).not()),
        vec![
            color.z().assign(
                algorithm
                    .less_than_equal(uint(step_type::DISPERSE_LOCAL))
                    .to(Type::F32),
            ),
            bool_check.clone(),
            color.x().mul_assign(bool_check.to(Type::F32)),
            color
                .y()
                .mul_assign(bool_check.sub(int(1)).abs().to(Type::F32)),
        ],
    );

    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0x00ff00);
    material.color_node = Some(block(vec![index, color.clone(), highlight], color));
    Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material)
}

/// The camera both inits make for a canvas half the window wide.
fn half_camera(inner_width: f64, inner_height: f64) -> OrthographicCamera {
    let aspect = (inner_width / 2.0) / inner_height;
    let mut camera = OrthographicCamera::new(-aspect, aspect, 1.0, -1.0, 0.0, 2.0);
    camera.object.position.z = 1.0;
    camera.update_matrix_world();
    camera
}

/// `Fn( () => { a.element( instanceIndex ).assign( b.element( instanceIndex ) ) } )().compute( size )`.
fn copy_kernel(to: &StorageArray, from: &StorageArray) -> ComputeFlow {
    ComputeFlow::new(
        vec![to
            .element(instance_index())
            .assign(from.element(instance_index()))],
        SIZE,
    )
}

/// `initGlobalSwapOnly()`'s kernels over its buffers.
fn global_kernels(
    elements: &StorageArray,
    temp: &StorageArray,
    info: &StorageArray,
    next_block_height: &StorageArray,
) -> (ComputeFlow, ComputeFlow, ComputeFlow) {
    // `globalCompareAndSwap( idxBefore, idxAfter )`.
    let compare_and_swap = |before: NodeRef, after: NodeRef| {
        vec![if_else(
            elements
                .element(after.clone())
                .less_than(elements.element(before.clone())),
            vec![
                temp.element(before.clone())
                    .assign(elements.element(after.clone())),
                temp.element(after.clone())
                    .assign(elements.element(before.clone())),
            ],
            vec![
                temp.element(before.clone())
                    .assign(elements.element(before.clone())),
                temp.element(after.clone()).assign(elements.element(after)),
            ],
        )]
    };

    // `computeBitonicStepFn`.
    let block_height = to_var(None, next_block_height.element(uint(0)));
    let algorithm = to_var(None, info.element(uint(0)));
    let index = instance_index();
    let (fx, fy) = flip_indices(&index, &block_height);
    let (dx, dy) = disperse_indices(&index, &block_height);
    let step = ComputeFlow::new(
        vec![
            block_height.clone(),
            algorithm.clone(),
            if_else(
                algorithm.equal(uint(step_type::FLIP_GLOBAL)),
                compare_and_swap(fx, fy),
                vec![if_then(
                    algorithm.equal(uint(step_type::DISPERSE_GLOBAL)),
                    compare_and_swap(dx, dy),
                )],
            ),
        ],
        SIZE / 2,
    );

    // `computeSetAlgoFn`.
    let block_height = to_var(None, next_block_height.element(uint(0)));
    let algorithm = info.element(uint(0));
    let highest = to_var(None, info.element(uint(2)));
    let set_algo = ComputeFlow::new(
        vec![
            block_height.clone(),
            highest.clone(),
            block_height.div_assign(uint(2)),
            if_else(
                block_height.equal(uint(1)),
                vec![
                    highest.mul_assign(uint(2)),
                    if_else(
                        highest.equal(uint((SIZE * 2) as u32)),
                        vec![
                            algorithm.assign(uint(step_type::NONE)),
                            block_height.assign(uint(0)),
                        ],
                        vec![
                            algorithm.assign(uint(step_type::FLIP_GLOBAL)),
                            block_height.assign(highest.clone()),
                        ],
                    ),
                ],
                vec![algorithm.assign(uint(step_type::DISPERSE_GLOBAL))],
            ),
            next_block_height
                .element(uint(0))
                .assign(block_height.clone()),
            info.element(uint(2)).assign(highest),
        ],
        1,
    );

    // `computeResetAlgoFn`.
    let reset_algo = ComputeFlow::new(
        vec![
            info.element(uint(0)).assign(uint(step_type::FLIP_GLOBAL)),
            next_block_height.element(uint(0)).assign(uint(2)),
            info.element(uint(2)).assign(uint(2)),
        ],
        1,
    );
    (step, set_algo, reset_algo)
}

pub fn init() -> App {
    let (inner_width, inner_height) = (INNER_WIDTH, INNER_HEIGHT);
    let mut random = DeterministicRandom::new();

    let effect = {
        let (grid_width, _) = uniform_settable(Type::F32, vec![GRID_DIM]);
        let (grid_height, _) = uniform_settable(Type::F32, vec![GRID_DIM]);
        let (highlight, _) = uniform_settable(Type::F32, vec![1.0]);
        EffectController {
            grid_width,
            grid_height,
            highlight,
        }
    };

    // `initBitonicSort()`, up to its `await renderer.init()`.
    let local_camera = half_camera(inner_width, inner_height);
    let local_scene = Scene::new();
    let mut array: Vec<u32> = (0..SIZE as u32).collect();
    randomize_data_array(&mut array, &mut random);
    let local_elements = uint_storage(array);
    let local_randomized = uint_storage(vec![0; SIZE]);

    // `initGlobalSwapOnly()`, up to its `await renderer.init()`.
    let global_camera = half_camera(inner_width, inner_height);
    let global_scene = Scene::new();
    let info = uint_storage(vec![3, 2, 2]);
    let next_block_height = uint_storage(vec![2]);
    let next_block_height_read = next_block_height.to_read_only();
    let mut array: Vec<u32> = (0..SIZE as u32).collect();
    randomize_data_array(&mut array, &mut random);
    let global_elements = uint_storage(array.clone());
    let temp = uint_storage(array);
    let global_randomized = uint_storage(vec![0; SIZE]);
    let (compute_bitonic_step, compute_set_algo, compute_reset_algo) =
        global_kernels(&global_elements, &temp, &info, &next_block_height);
    let compute_align_current = copy_kernel(&global_elements, &temp);
    let compute_reset_buffers = copy_kernel(&global_elements, &global_randomized);
    let global_init = copy_kernel(&global_randomized, &global_elements);
    global_scene.add(&display_mesh(
        &effect,
        &global_elements,
        info.element(uint(0)),
        next_block_height_read.element(uint(0)),
        step_type::NONE,
    ));

    // One renderer stands in for the page's two (see the module docs).
    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(inner_width, inner_height);

    // The rest of `initBitonicSort()`.
    let mut local_scene_background = local_scene;
    local_scene_background.background = Some(Background::Color(Color::from_hex(0x313131)));
    let sort = BitonicSort::new(&local_elements, Some(64));
    local_scene_background.add(&display_mesh(
        &effect,
        &local_elements,
        sort.info.element(uint(0)),
        sort.info.element(uint(1)),
        step_type::SWAP_LOCAL,
    ));
    let local_init = copy_kernel(&local_randomized, &local_elements);
    let compute_reset = copy_kernel(&local_elements, &local_randomized);
    renderer.compute(&local_init).unwrap();

    let mut local = Local {
        side: Side::new(
            local_scene_background,
            local_camera,
            (inner_width / 2.0).floor(),
            inner_height,
        ),
        sort,
        elements: local_elements,
        compute_reset,
    };
    step_local(&mut local, &mut renderer, 0.0);

    // The rest of `initGlobalSwapOnly()`.
    let mut global_scene = global_scene;
    global_scene.background = Some(Background::Color(Color::from_hex(0x212121)));
    renderer.compute(&global_init).unwrap();
    let mut global = Global {
        side: Side::new(
            global_scene,
            global_camera,
            (inner_width / 2.0).floor(),
            inner_height,
        ),
        elements: global_elements,
        info,
        next_block_height,
        compute_bitonic_step,
        compute_set_algo,
        compute_align_current,
        compute_reset_buffers,
        compute_reset_algo,
    };
    step_global(&mut global, &mut renderer, 0.0);

    let mut copy_camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.0, 2.0);
    copy_camera.object.position.z = 1.0;
    copy_camera.update_matrix_world();

    App {
        renderer,
        local,
        global,
        inner_width,
        inner_height,
        copy_camera,
    }
}

/// The left's `stepAnimation()` at `now`: a step of the sort, or the
/// shuffled numbers back after a whole one; the next in 100 ms, or in a
/// second once sorted.
fn step_local(local: &mut Local, renderer: &mut Renderer, now: f64) {
    if (local.side.current_step as usize) < local.sort.step_count {
        local.sort.compute_step(renderer).unwrap();
        local.side.current_step += 1;
    } else {
        renderer.compute(&local.compute_reset).unwrap();
        local.side.current_step = 0;
    }
    let sorted = local.side.current_step as usize == local.sort.step_count;
    local.side.next_step_at = now + if sorted { 1000.0 } else { 100.0 };
}

/// The right's `stepAnimation()` at `now`: a global step (swap, align, next
/// span), or the buffers and algorithm reset after the last.
fn step_global(global: &mut Global, renderer: &mut Renderer, now: f64) {
    if global.side.current_step != MAX_STEPS {
        renderer.compute(&global.compute_bitonic_step).unwrap();
        renderer.compute(&global.compute_align_current).unwrap();
        renderer.compute(&global.compute_set_algo).unwrap();
        global.side.current_step += 1;
    } else {
        renderer.compute(&global.compute_reset_buffers).unwrap();
        renderer.compute(&global.compute_reset_algo).unwrap();
        global.side.current_step = 0;
    }
    let sorted = global.side.current_step == MAX_STEPS;
    global.side.next_step_at = now + if sorted { 1000.0 } else { 100.0 };
}

/// One display frame: the step timers due on the page's clock fire (the
/// left's first, as it was scheduled first), then each canvas renders its
/// scene, and the canvas is copied into its half (see the module docs).
pub fn animate(app: &mut App) {
    let now = three_rs::utils::now_ms();
    while app.local.side.next_step_at <= now || app.global.side.next_step_at <= now {
        if app.local.side.next_step_at <= app.global.side.next_step_at {
            let at = app.local.side.next_step_at;
            step_local(&mut app.local, &mut app.renderer, at);
        } else {
            let at = app.global.side.next_step_at;
            step_global(&mut app.global, &mut app.renderer, at);
        }
    }

    let half = (app.inner_width / 2.0).floor();
    for (left, side) in [(0.0, &mut app.local.side), (half, &mut app.global.side)] {
        app.renderer.set_render_target(Some(side.target.clone()));
        app.renderer.render(&side.scene, &mut side.camera);
        app.renderer.set_render_target(None);
        side.copy_offset.set(vec![left * DPR, 0.0]);
        app.renderer.set_viewport(left, 0.0, half, app.inner_height);
        app.renderer.set_scissor(left, 0.0, half, app.inner_height);
        app.renderer.set_scissor_test(true);
        app.renderer.render(&side.copy, &mut app.copy_camera);
    }
}

/// `windowResizeCallback()` for both canvases: each half the new width, its
/// frustum widened to the new aspect.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.inner_width = width;
    app.inner_height = height;
    app.renderer.set_size(width, height);
    let aspect = (width / 2.0) / height;
    for side in [&mut app.local.side, &mut app.global.side] {
        side.target
            .set_size(((width / 2.0).floor() * DPR) as u32, (height * DPR) as u32);
        let camera = &mut side.camera;
        let frustum_height = camera.top - camera.bottom;
        camera.left = -frustum_height * aspect / 2.0;
        camera.right = frustum_height * aspect / 2.0;
        camera.update_projection_matrix();
    }
}

/// The example's controls, for a host that has a pointer. `None` here:
/// the page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once, for a host delivering pointer events.
/// `None` here: the page creates no controls.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_compute_sort_bitonic.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
