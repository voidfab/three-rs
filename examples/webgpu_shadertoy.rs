//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js. The two
//! fragment shaders are three's example text, credited there to
//! <https://www.shadertoy.com/view/Mt2SzR> and
//! <https://www.shadertoy.com/view/3tcBzH>; see THIRD_PARTY_NOTICES.md.
//!
//! Port of `three.js/examples/webgpu_shadertoy.html`, calling the three-rs API
//! in the same order the page's `init()` and `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! Two Shadertoy fragment shaders, written in GLSL in the page's `<script>`
//! tags, transpiled to TSL at run time by three's `Transpiler`
//! (`ShaderToyDecoder` in, `TSLEncoder` out) and evaluated into
//! `ShaderToyNode`s, mixed by `oscSine( time * 0.3 )` on one full-screen
//! quad: a `MeshBasicNodeMaterial` under an orthographic camera,
//! `outputColorSpace = LinearSRGBColorSpace`, so the colour reaches the canvas
//! with no transfer.
//!
//! - **Example 1** (`Mt2SzR`): blue water, a value noise nested three deep,
//!   each level two fractal noises of five octaves moving with `iTime`.
//! - **Example 2** (`3tcBzH`): a flame, five octaves of a hermite value noise
//!   scrolling up at `iTime * 0.3125`, stepped into three colour bands.
//!
//! The port does not carry the transpiler. Its two shaders are the TSL three's
//! own transpiler emits for the page's GLSL at 5f610f5 (run under node over the
//! two `<script>` texts, TRS31), written here with the port's TSL calls, each
//! `Fn` with a layout a real WGSL `fn`, in the same order. Three's WGSL for the
//! page (its dump, TRS31) is the check on the reading: `fn4` to `fn17` are
//! `random` to `pnoise` below.
//!
//! The graded frame is the first, at the harness's frozen time 0:
//! `oscSine( 0 )` is 0, so the frame is example 1 alone, and example 2 is
//! computed and weighted out. The page moves by itself after that (the
//! water's noise, the flame's scroll and the mix between them), with no
//! controls.

use std::rc::Rc;

// `PerspectiveCamera` only names the type in `controls_and_camera`'s signature,
// which is uniform across the examples; this page's camera is orthographic and
// it creates no controls, so the function returns `None`.
use three_rs::addons::controls::OrbitControls;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::ColorSpace;
use three_rs::nodes::node::FnDef;
use three_rs::nodes::tsl::{
    block, call, ceil, dot, float, floor, fract, inline_fn, int, loop_n, mix, osc_sine,
    screen_coordinate, screen_size, shader_fn, smoothstep, time, to_var, vec2, vec2_join, vec3,
    vec3_join, vec4, vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::PerspectiveCamera;
use three_rs::{plane_geometry, Mesh, OrthographicCamera, Renderer, RendererParameters, Scene};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `const dpr = window.devicePixelRatio`.
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: OrthographicCamera,
}

/// The transpiler's polyfill, emitted at the top of each shader:
/// `fragCoord = vec3( screenCoordinate.x, screenSize.y.sub( screenCoordinate.y
/// ), screenCoordinate.z )`, Shadertoy's `fragCoord` with y up. Three's
/// `screenCoordinate` is a `vec2`, so its `.z` reads three's padding of it,
/// `vec3<f32>( fragCoord.xy, 0.0 ).z`, 0; only `.xy` is read.
fn frag_coord() -> NodeRef {
    let screen = screen_coordinate();
    vec3_join(vec![
        screen.x(),
        screen_size().y().sub(screen.y()),
        vec3_join(vec![screen.clone(), float(0.0)]).z(),
    ])
}

/// The page's first shader, `Mt2SzR`, as three's transpiler writes it:
/// `{ random, noise, sw, se, nw, ne, smoothNoise, fractalNoise, movingNoise,
/// nestedNoise, mainImage }`. Returns `mainImage`, a `Fn` with no layout.
pub fn example1() -> Rc<FnDef> {
    // const iTime = time; const iResolution = screenSize;

    // float random(float x) { return fract(sin(x) * 10000.); }
    let random = shader_fn(None, vec![("x", Type::F32)], Type::F32, |a| {
        fract(a[0].sin().mul(10000.0))
    });

    // float noise(vec2 p) { return random(p.x + p.y * 10000.); }
    let noise = {
        let random = random.clone();
        shader_fn(None, vec![("p", Type::Vec2)], Type::F32, move |a| {
            let p = &a[0];
            call(&random, vec![p.x().add(p.y().mul(10000.0))])
        })
    };

    // vec2 sw(vec2 p) { return vec2(floor(p.x), floor(p.y)); } and its three
    // siblings, the cell's four corners.
    let corner = |ceil_x: bool, ceil_y: bool| {
        shader_fn(None, vec![("p", Type::Vec2)], Type::Vec2, move |a| {
            let p = &a[0];
            let x = if ceil_x { ceil(p.x()) } else { floor(p.x()) };
            let y = if ceil_y { ceil(p.y()) } else { floor(p.y()) };
            vec2_join(vec![x, y])
        })
    };
    let sw = corner(false, false);
    let se = corner(true, false);
    let nw = corner(false, true);
    let ne = corner(true, true);

    // float smoothNoise(vec2 p) {
    //   vec2 interp = smoothstep(0., 1., fract(p));
    //   float s = mix(noise(sw(p)), noise(se(p)), interp.x);
    //   float n = mix(noise(nw(p)), noise(ne(p)), interp.x);
    //   return mix(s, n, interp.y);
    // }
    let smooth_noise = {
        let noise = noise.clone();
        shader_fn(None, vec![("p", Type::Vec2)], Type::F32, move |a| {
            let p = a[0].clone();
            let interp = smoothstep(0.0, 1.0, fract(p.clone()));
            let corner = |def: &Rc<FnDef>| call(&noise, vec![call(def, vec![p.clone()])]);
            let s = mix(corner(&sw), corner(&se), interp.x());
            let n = mix(corner(&nw), corner(&ne), interp.x());
            mix(s, n, interp.y())
        })
    };

    // float fractalNoise(vec2 p) {
    //   float x = 0.;
    //   x += smoothNoise(p); x += smoothNoise(p * 2.) / 2.; … / 16.;
    //   x /= 1. + 1./2. + 1./4. + 1./8. + 1./16.;
    //   return x;
    // }
    let fractal_noise = {
        let smooth_noise = smooth_noise.clone();
        shader_fn(None, vec![("p", Type::Vec2)], Type::F32, move |a| {
            let p = a[0].clone();
            let x = to_var(None, float(0.0));
            let mut statements = vec![
                x.clone(),
                x.add_assign(call(&smooth_noise, vec![p.clone()])),
            ];
            for scale in [2.0, 4.0, 8.0, 16.0] {
                statements.push(x.add_assign(call(&smooth_noise, vec![p.mul(scale)]).div(scale)));
            }
            // The JS folds the divisor: 1.9375.
            statements.push(x.div_assign(1.0 + 1.0 / 2.0 + 1.0 / 4.0 + 1.0 / 8.0 + 1.0 / 16.0));
            block(statements, x)
        })
    };

    // float movingNoise(vec2 p) {
    //   float x = fractalNoise(p + iTime);
    //   float y = fractalNoise(p - iTime);
    //   return fractalNoise(p + vec2(x, y));
    // }
    let moving_noise = {
        let fractal_noise = fractal_noise.clone();
        shader_fn(None, vec![("p", Type::Vec2)], Type::F32, move |a| {
            let p = a[0].clone();
            let x = call(&fractal_noise, vec![p.add(time())]);
            let y = call(&fractal_noise, vec![p.sub(time())]);
            call(&fractal_noise, vec![p.add(vec2_join(vec![x, y]))])
        })
    };

    // // call this for water noise function
    // float nestedNoise(vec2 p) {
    //   float x = movingNoise(p);
    //   float y = movingNoise(p + 100.);
    //   return movingNoise(p + vec2(x, y));
    // }
    let nested_noise = shader_fn(None, vec![("p", Type::Vec2)], Type::F32, move |a| {
        let p = a[0].clone();
        let x = call(&moving_noise, vec![p.clone()]);
        let y = call(&moving_noise, vec![p.add(100.0)]);
        call(&moving_noise, vec![p.add(vec2_join(vec![x, y]))])
    });

    // void mainImage( out vec4 fragColor, in vec2 fragCoord ) {
    //   vec2 uv = fragCoord.xy / iResolution.xy;
    //   float n = nestedNoise(uv * 6.);
    //   fragColor = vec4(mix(vec3(.4, .6, 1.), vec3(.1, .2, 1.), n), 1.);
    // }
    inline_fn(0, Type::Vec4, move |_| {
        let uv = frag_coord().xy().div(screen_size().xy());
        let n = call(&nested_noise, vec![uv.mul(6.0)]);
        vec4_join(vec![
            mix(vec3(0.4, 0.6, 1.0), vec3(0.1, 0.2, 1.0), n),
            float(1.0),
        ])
    })
}

/// The page's second shader, `3tcBzH`, as three's transpiler writes it:
/// `{ rand, hermite, noise, pnoise, mainImage }`. Returns `mainImage`, a `Fn`
/// with no layout.
pub fn example2() -> Rc<FnDef> {
    // float rand(vec2 co) { return fract(sin(dot(co.xy, vec2(12.9898, 78.233))) * 43758.5453); }
    let rand = shader_fn(None, vec![("co", Type::Vec2)], Type::F32, |a| {
        fract(dot(a[0].xy(), vec2(12.9898, 78.233)).sin().mul(43758.5453))
    });

    // float hermite(float t) { return t * t * (3.0 - 2.0 * t); }
    let hermite = shader_fn(None, vec![("t", Type::F32)], Type::F32, |a| {
        let t = &a[0];
        t.mul(t.clone())
            .mul(float(3.0).sub(float(2.0).mul(t.clone())))
    });

    // float noise(vec2 co, float frequency) {
    //   vec2 v = vec2(co.x * frequency, co.y * frequency);
    //   float ix1 = floor(v.x); float iy1 = floor(v.y);
    //   float ix2 = floor(v.x + 1.0); float iy2 = floor(v.y + 1.0);
    //   float fx = hermite(fract(v.x)); float fy = hermite(fract(v.y));
    //   float fade1 = mix(rand(vec2(ix1, iy1)), rand(vec2(ix2, iy1)), fx);
    //   float fade2 = mix(rand(vec2(ix1, iy2)), rand(vec2(ix2, iy2)), fx);
    //   return mix(fade1, fade2, fy);
    // }
    let noise = shader_fn(
        None,
        vec![("co", Type::Vec2), ("frequency", Type::F32)],
        Type::F32,
        move |a| {
            let (co, frequency) = (&a[0], &a[1]);
            let v = vec2_join(vec![
                co.x().mul(frequency.clone()),
                co.y().mul(frequency.clone()),
            ]);
            let ix1 = floor(v.x());
            let iy1 = floor(v.y());
            let ix2 = floor(v.x().add(1.0));
            let iy2 = floor(v.y().add(1.0));
            let fx = call(&hermite, vec![fract(v.x())]);
            let fy = call(&hermite, vec![fract(v.y())]);
            let at =
                |x: &NodeRef, y: &NodeRef| call(&rand, vec![vec2_join(vec![x.clone(), y.clone()])]);
            let fade1 = mix(at(&ix1, &iy1), at(&ix2, &iy1), fx.clone());
            let fade2 = mix(at(&ix1, &iy2), at(&ix2, &iy2), fx);
            mix(fade1, fade2, fy)
        },
    );

    // float pnoise(vec2 co, float freq, int steps, float persistence) {
    //   float value = 0.0; float ampl = 1.0; float sum = 0.0;
    //   for(int i=0 ; i<steps ; i++) {
    //     sum += ampl; value += noise(co, freq) * ampl;
    //     freq *= 2.0; ampl *= persistence;
    //   }
    //   return value / sum;
    // }
    // The transpiler copies the assigned parameter first: `freq_immutable.toVar()`.
    let pnoise = shader_fn(
        None,
        vec![
            ("co", Type::Vec2),
            ("freq", Type::F32),
            ("steps", Type::I32),
            ("persistence", Type::F32),
        ],
        Type::F32,
        move |a| {
            let (co, freq_immutable, steps, persistence) = (&a[0], &a[1], &a[2], &a[3]);
            let freq = to_var(None, freq_immutable.clone());
            let value = to_var(None, float(0.0));
            let ampl = to_var(None, float(1.0));
            let sum = to_var(None, float(0.0));
            let octaves = loop_n("i", steps.clone(), |_| {
                vec![
                    sum.add_assign(ampl.clone()),
                    value
                        .add_assign(call(&noise, vec![co.clone(), freq.clone()]).mul(ampl.clone())),
                    freq.mul_assign(2.0),
                    ampl.mul_assign(persistence.clone()),
                ]
            });
            block(
                vec![
                    freq.clone(),
                    value.clone(),
                    ampl.clone(),
                    sum.clone(),
                    octaves,
                ],
                value.div(sum.clone()),
            )
        },
    );

    // void mainImage( out vec4 fragColor, in vec2 fragCoord ) {
    //   vec2 uv = fragCoord.xy / iResolution.xy;
    //   float gradient = 1.0 - uv.y;
    //   float gradientStep = 0.2;
    //   vec2 pos = fragCoord.xy / iResolution.x;
    //   pos.y -= iTime * 0.3125;
    //   vec4 brighterColor = vec4(1.0, 0.65, 0.1, 0.25);
    //   vec4 darkerColor = vec4(1.0, 0.0, 0.15, 0.0625);
    //   vec4 middleColor = mix(brighterColor, darkerColor, 0.5);
    //   float noiseTexel = pnoise(pos, 10.0, 5, 0.5);
    //   float firstStep = smoothstep(0.0, noiseTexel, gradient);
    //   float darkerColorStep = smoothstep(0.0, noiseTexel, gradient - gradientStep);
    //   float darkerColorPath = firstStep - darkerColorStep;
    //   vec4 color = mix(brighterColor, darkerColor, darkerColorPath);
    //   float middleColorStep = smoothstep(0.0, noiseTexel, gradient - 0.2 * 2.0);
    //   color = mix(color, middleColor, darkerColorStep - middleColorStep);
    //   color = mix(vec4(0.0), color, firstStep);
    //   fragColor = color;
    // }
    inline_fn(0, Type::Vec4, move |_| {
        let uv = frag_coord().xy().div(screen_size().xy());
        let gradient = float(1.0).sub(uv.y());
        let gradient_step = float(0.2);
        let pos = to_var(None, frag_coord().xy().div(screen_size().x()));
        let scroll = pos.y().sub_assign(time().mul(0.3125));
        let brighter_color = vec4(1.0, 0.65, 0.1, 0.25);
        let darker_color = vec4(1.0, 0.0, 0.15, 0.0625);
        let middle_color = mix(brighter_color.clone(), darker_color.clone(), 0.5);
        let noise_texel = call(&pnoise, vec![pos.clone(), float(10.0), int(5), float(0.5)]);
        let first_step = smoothstep(0.0, noise_texel.clone(), gradient.clone());
        let darker_color_step = smoothstep(0.0, noise_texel.clone(), gradient.sub(gradient_step));
        let darker_color_path = first_step.sub(darker_color_step.clone());
        let color = to_var(None, mix(brighter_color, darker_color, darker_color_path));
        // The JS folds `0.2 * 2.0`.
        let middle_color_step = smoothstep(0.0, noise_texel, gradient.sub(0.2 * 2.0));
        let banded = color.assign(mix(
            color.clone(),
            middle_color,
            darker_color_step.sub(middle_color_step),
        ));
        let faded = color.assign(mix(vec4(0.0, 0.0, 0.0, 0.0), color.clone(), first_step));
        block(vec![pos, scroll, color.clone(), banded, faded], color)
    })
}

/// The quad's material, which `tests/nodes_display_wgsl.rs` builds without a
/// renderer: `shaderToy1Node.parse( example1Code )`,
/// `shaderToy2Node.parse( example2Code )` (each node's `setup()` returns
/// `mainImage()`), and `material.colorNode = TSL.oscSine( TSL.time.mul( .3 )
/// ).mix( shaderToy1Node, shaderToy2Node )`, where a node's `.mix( a, b )` is
/// `mix( a, b, node )`.
pub fn material() -> MeshBasicNodeMaterial {
    let shader_toy1_node = call(&example1(), vec![]);
    let shader_toy2_node = call(&example2(), vec![]);
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(osc_sine(time().mul(0.3)).mix(shader_toy1_node, shader_toy2_node));
    material
}

pub fn init() -> App {
    let material = material();

    // `new THREE.OrthographicCamera( - 1, 1, 1, - 1, 0, 1 )`.
    let camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.0, 1.0);
    let scene = Scene::new();

    let geometry = Rc::new(plane_geometry(2.0, 2.0, 1, 1));
    let quad = Mesh::new(geometry, material);
    scene.add(&quad);

    // `new THREE.WebGPURenderer( { antialias: true } )`.
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.set_output_color_space(ColorSpace::LinearSrgb);

    App {
        renderer,
        scene,
        camera,
    }
}

/// The page's `animate()`: `renderer.render( scene, camera )`.
pub fn animate(app: &mut App) {
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`. It sets `camera.aspect`, which an
/// orthographic camera does not read, then `renderer.setSize()`: the quad
/// fills any canvas.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer. `None` here: the
/// page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once. `None` here: the page creates none,
/// and it moves by itself.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so that the frame this writes is the frame the rung
    // grades no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_shadertoy.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
