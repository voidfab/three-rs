//! Port of `three.js/examples/webgpu_storage_buffer.html`, calling the
//! three-rs API in the same order the page's `init()` / `stepAnimation()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Four storage buffers of 32 elements (`float`, `vec2`, `vec3`, `vec4`),
//! filled with their own index by one kernel and turned back to front by
//! another, drawn as four bands of 32 bars on a unit plane: red, green, blue
//! and grey from the bottom up, each bar as bright as the element it reads.
//!
//! # The step and its timestamps
//!
//! The page's `stepAnimation()` runs the invert kernel, renders, and asks for
//! both kinds of GPU time with `renderer.resolveTimestampsAsync()` (the
//! renderer is made with `trackTimestamp: true`), writing them into the
//! `#timestamps` panel; then it calls itself again a second later. The port's
//! [`step_animation`] does the same through
//! [`Renderer::resolve_timestamps`], and keeps the panel's text in
//! [`App::timestamps`]: a device without `wgpu::Features::TIMESTAMP_QUERY`
//! says so there and never shows a number. Three's e2e turns timestamp
//! tracking off, and the panel is page DOM, so neither shows in a graded
//! frame. The graded frame is the one after the first step; the viewer steps
//! once a second, as the page does.
//!
//! # Two canvases, one renderer
//!
//! The page calls `init()` for a WebGPU backend and `init( true )` for a WebGL
//! one, each with its own `innerWidth / 2` canvas, the WebGL one on the right
//! half with a darker background. The port has one canvas and draws both
//! `init()`s into its two halves through the viewport and the scissor, as
//! `webgpu_texturegrad` does, and gives each half the kernels its backend
//! runs:
//!
//! - The WebGPU half runs the page's invert kernel as WGSL, unchanged. Its
//!   `workgroupBarrier()` drops the kernel's bounds check (`docs/nodes.md`
//!   §84.6), so all 64 invocations of the one workgroup run, and the 32 past
//!   the buffer read and write out of range. What an out-of-range access does
//!   is the implementation's choice (WGSL §14.4.1): Chrome's Tint clamps the
//!   index to the last element, so in three's frame the last bar is written
//!   by invocation 31 (a dark value) and by the 32 extra invocations (the
//!   bright value they read there before the barrier), in no set order. Which
//!   write lands is a race: three's reference has the bright bar in every
//!   band, three's own frame on an M2 Max (Chrome 153, Metal) in the green
//!   band only. wgpu on Metal drops an out-of-range write, so the port's last
//!   bar is always the dark one. That race is why the page is not graded
//!   (`docs/parity.md`, the ignored table).
//! - The WebGL half's compute is transform feedback: 32 vertices, no barrier,
//!   reading one copy of the buffer and writing the other. The port runs that
//!   as two bounded kernels, a copy and an inversion read from the copy, so
//!   the right plane inverts cleanly, as three's does.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::{ArrayKind, StorageBufferAttribute};
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::nodes::tsl::{
    block, float, if_then, instance_index, instanced_array, storage, to_var, uint, uv, vec3,
    vec3_join, workgroup_barrier, StorageArray,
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

/// `const size = 32;` — "non power of two buffer size is not well supported
/// in WebGPU".
pub const SIZE: usize = 32;
/// `const barCount = 32;`
pub const BAR_COUNT: f64 = 32.0;
/// `const type = [ 'float', 'vec2', 'vec3', 'vec4' ];`
pub const TYPES: [Type; 4] = [Type::F32, Type::Vec2, Type::Vec3, Type::Vec4];
/// `setTimeout( stepAnimation, 1000 )`.
pub const STEP_SECONDS: f64 = 1.0;

/// What one `init( forceWebGL )` call makes.
pub struct Canvas {
    pub scene: Scene,
    pub camera: OrthographicCamera,
    /// `forceWebGL`: the canvas styled `left: 50%`.
    pub force_webgl: bool,
    /// `arrayBufferNodes`, one per entry of [`TYPES`].
    pub buffers: Vec<StorageArray>,
    /// `computeInvertOrder().compute( size )` as this half's backend runs it,
    /// in order.
    pub invert: Vec<ComputeFlow>,
}

pub struct App {
    pub renderer: Renderer,
    /// `init()` then `init( true )`.
    pub canvases: [Canvas; 2],
    /// The `#timestamps` and `#timestamps_webgl` panels' text after the last
    /// step, in the canvases' order.
    pub timestamps: [String; 2],
    /// Steps taken, the first one by the first [`animate`].
    pub steps: u64,
    /// The page's clock: `setTimeout( stepAnimation, 1000 )` reads real time,
    /// pinned to zero under the e2e harness as three's deterministic
    /// injection pins it, so the graded frame follows exactly one step.
    pub timer: Timer,
    width: f64,
    height: f64,
}

/// `storage( new StorageInstancedBufferAttribute( new Float32Array( size *
/// typeSize ), typeSize ), type, size ).setPBO( true )`. `setPBO()` only picks
/// how the WebGL backend reads the buffer; the WebGPU one reads it as storage
/// either way.
fn array_buffer_node(ty: Type) -> StorageArray {
    let item_size = ty.components();
    let attribute = StorageBufferAttribute::new_instanced(
        vec![0.0_f32; SIZE * item_size],
        item_size,
        ArrayKind::F32,
    );
    storage(&attribute, ty, SIZE)
}

/// `computeInitOrder().compute( size )`: each element its own index. No
/// barrier, so the kernel keeps its bounds check.
pub fn compute_init(buffers: &[StorageArray]) -> ComputeFlow {
    ComputeFlow::new(
        buffers
            .iter()
            .map(|buffer| buffer.element(instance_index()).assign(instance_index()))
            .collect(),
        SIZE,
    )
}

/// `computeInvertOrder().compute( size )` as WGSL: per buffer, read the
/// mirrored element into a variable, `workgroupBarrier()`, write it back.
pub fn compute_invert_webgpu(buffers: &[StorageArray]) -> ComputeFlow {
    let mut statements = Vec::new();
    for buffer in buffers {
        // `const invertIndex = arrayBufferNodes[ i ].element( uint( size - 1 ).sub( instanceIndex ) ).toVar();`
        let invert_index = to_var(
            None,
            buffer.element(uint(SIZE as u32 - 1).sub(instance_index())),
        );
        statements.push(invert_index.clone());
        statements.push(workgroup_barrier());
        statements.push(buffer.element(instance_index()).assign(invert_index));
    }
    ComputeFlow::new(statements, SIZE)
}

/// The same kernel as the WebGL backend runs it: transform feedback over 32
/// vertices reads the buffer and writes its other copy, and GLSL has no
/// workgroup barrier. Two bounded kernels: copy, then write each element from
/// the copy's mirrored one.
pub fn compute_invert_webgl(buffers: &[StorageArray]) -> Vec<ComputeFlow> {
    let copies: Vec<StorageArray> = buffers
        .iter()
        .map(|buffer| instanced_array(SIZE, buffer.element_ty()))
        .collect();
    let copy = ComputeFlow::new(
        buffers
            .iter()
            .zip(&copies)
            .map(|(buffer, copy)| {
                copy.element(instance_index())
                    .assign(buffer.element(instance_index()))
            })
            .collect(),
        SIZE,
    );
    let invert = ComputeFlow::new(
        buffers
            .iter()
            .zip(&copies)
            .map(|(buffer, copy)| {
                buffer
                    .element(instance_index())
                    .assign(copy.element(uint(SIZE as u32 - 1).sub(instance_index())))
            })
            .collect(),
        SIZE,
    );
    vec![copy, invert]
}

/// `material.colorNode = Fn( () => { … } )()`: the bar under `uv().x` of the
/// band under `uv().y`.
pub fn color_node(buffers: &[StorageArray]) -> NodeRef {
    // `const index = uint( uv().x.mul( size ).floor() ).toVar();`
    let index = to_var(None, uv().x().mul(SIZE as f64).floor().to(Type::U32));
    // `const color = vec3( 0, 0, 0 ).toVar();`
    let color = to_var(None, vec3(0.0, 0.0, 0.0));

    let mut statements = vec![
        index.clone(),
        // `If( index.greaterThanEqual( size ), () => { index.assign( uint( size ).sub( 1 ) ); } );`
        if_then(
            index.greater_than_equal(uint(SIZE as u32)),
            vec![index.assign(uint(SIZE as u32).sub(uint(1)))],
        ),
        color.clone(),
    ];

    for (band, buffer) in buffers.iter().enumerate() {
        // `const indexValue = arrayBufferNodes[ i ].element( index ).toVar();`
        let index_value = to_var(None, buffer.element(index.clone()));
        // `float( indexValue ).div( float( size ) ).mul( barCount ).floor().div( barCount )`
        let value = index_value
            .to(Type::F32)
            .div(float(SIZE as f64))
            .mul(BAR_COUNT)
            .floor()
            .div(BAR_COUNT);
        let zero = || float(0.0);
        let rgb = match band {
            0 => vec3_join(vec![value, zero(), zero()]),
            1 => vec3_join(vec![zero(), value, zero()]),
            2 => vec3_join(vec![zero(), zero(), value]),
            _ => vec3_join(vec![value.clone(), value.clone(), value]),
        };
        // `If( uv().y.greaterThan( 0.0 | 0.25 | 0.5 | 0.75 ), () => { … } );`
        statements.push(if_then(
            uv().y().greater_than(band as f64 * 0.25),
            vec![index_value.clone(), color.assign(rgb)],
        ));
    }

    block(statements, color)
}

/// The scene half of one `init( forceWebGL )`, with its storage and kernels.
fn init_canvas(force_webgl: bool) -> (Canvas, ComputeFlow) {
    let aspect = (INNER_WIDTH / 2.0) / INNER_HEIGHT;
    let mut camera = OrthographicCamera::new(-aspect, aspect, 1.0, -1.0, 0.0, 2.0);
    camera.object.position.z = 1.0;

    let mut scene = Scene::new();

    // texture

    let buffers: Vec<StorageArray> = TYPES.iter().map(|&ty| array_buffer_node(ty)).collect();

    // compute

    let compute_init = compute_init(&buffers);
    let invert = if force_webgl {
        compute_invert_webgl(&buffers)
    } else {
        vec![compute_invert_webgpu(&buffers)]
    };

    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0x00ff00);
    material.color_node = Some(color_node(&buffers));

    let plane = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);
    scene.add(&plane);

    scene.set_background(Color::from_hex(if force_webgl {
        0x212121
    } else {
        0x313131
    }));

    (
        Canvas {
            scene,
            camera,
            force_webgl,
            buffers,
            invert,
        },
        compute_init,
    )
}

pub fn init() -> App {
    let (webgpu, init_webgpu) = init_canvas(false);
    let (webgl, init_webgl) = init_canvas(true);

    // `new THREE.WebGPURenderer( { antialias: false, forceWebGL, trackTimestamp: true } )`,
    // sized to the whole window: see the module docs.
    let mut parameters = RendererParameters::default();
    parameters.track_timestamp = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // `renderer.compute( computeInit );`, once per canvas.
    renderer.compute(&init_webgpu).unwrap();
    renderer.compute(&init_webgl).unwrap();

    App {
        renderer,
        canvases: [webgpu, webgl],
        timestamps: [String::new(), String::new()],
        steps: 0,
        timer: Timer::new(),
        width: INNER_WIDTH,
        height: INNER_HEIGHT,
    }
}

/// `stepAnimation()` for both canvases: invert, render into the canvas's
/// half, resolve both kinds of timestamp and write the panel.
pub fn step_animation(app: &mut App) {
    let half = app.width / 2.0;
    app.renderer.set_scissor_test(true);
    for (canvas, panel) in app.canvases.iter_mut().zip(&mut app.timestamps) {
        // `renderer.info.reset();` with `autoReset = false`. The panel's
        // counts are `info.compute.calls` and `info.render.calls`: three's
        // `frameCalls` is not ported, so the compute count runs from startup.
        app.renderer.info_mut().reset();

        for flow in &canvas.invert {
            app.renderer.compute(flow).unwrap();
        }
        let left = if canvas.force_webgl { half } else { 0.0 };
        app.renderer.set_viewport(left, 0.0, half, app.height);
        app.renderer.set_scissor(left, 0.0, half, app.height);
        app.renderer.render(&canvas.scene, &mut canvas.camera);

        let compute = app.renderer.resolve_timestamps(TimestampQuery::Compute);
        let render = app.renderer.resolve_timestamps(TimestampQuery::Render);
        *panel = timestamps_text(
            app.renderer.info().compute.calls,
            compute,
            app.renderer.info().render.calls,
            render,
        );
    }
    app.renderer.set_scissor_test(false);
    app.steps += 1;
}

/// The panel's two lines, `Compute N pass in T ms` and `Draw N pass in T ms`,
/// with "unsupported" in place of a time the device cannot measure.
pub fn timestamps_text(
    compute_calls: u64,
    compute: Option<std::time::Duration>,
    draw_calls: u64,
    render: Option<std::time::Duration>,
) -> String {
    let ms = |t: Option<std::time::Duration>| match t {
        Some(t) => format!("{:.6}ms", t.as_secs_f64() * 1000.0),
        None => "unsupported".to_string(),
    };
    format!(
        "Compute {compute_calls} pass in {}\nDraw {draw_calls} pass in {}",
        ms(compute),
        ms(render)
    )
}

/// One frame at the page's clock: the frame three's grader captures follows
/// the first `stepAnimation()`, and the viewer steps once a second.
pub fn animate(app: &mut App) {
    app.timer.update();
    let seconds = app.timer.get_elapsed();
    frame(app, seconds);
}

/// The frame at `seconds` since the page loaded: a step at load and
/// once a second after, as the page's `setTimeout` chain runs, and a plain
/// re-render of both halves in between.
pub fn frame(app: &mut App, seconds: f64) {
    let due = (seconds / STEP_SECONDS).floor() as u64 + 1;
    if app.steps < due {
        step_animation(app);
        return;
    }
    let half = app.width / 2.0;
    app.renderer.set_scissor_test(true);
    for canvas in &mut app.canvases {
        let left = if canvas.force_webgl { half } else { 0.0 };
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

#[allow(dead_code)]
fn main() {
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);
    println!("{}", app.timestamps.join("\n"));

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_storage_buffer.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_says_unsupported_rather_than_a_number() {
        assert_eq!(
            timestamps_text(1, None, 1, Some(std::time::Duration::from_micros(1500))),
            "Compute 1 pass in unsupported\nDraw 1 pass in 1.500000ms"
        );
    }
}
