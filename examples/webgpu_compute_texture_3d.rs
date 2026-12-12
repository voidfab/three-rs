//! Port of `three.js/examples/webgpu_compute_texture_3d.html`, calling the
//! three-rs API in the same order the page's `init()` and `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The clock is pinned at 0, so the
//! kernel's `time` is 0 and every dispatch writes the same volume.
//!
//! # What this page is
//!
//! `webgpu_volume_cloud`'s raymarched cloud with its volume made on the GPU:
//! a compute kernel over 200³ invocations writes `mx_noise_vec3` of the texel
//! falling off from the centre into a `Storage3DTexture`, which the same
//! `RaymarchingBox` composite then samples at level 0. The box is 10 units on
//! a side (the camera sits inside it, so its `BackSide` faces are the ones
//! drawn) and turned a quarter about y, in front of the 1x32 canvas-gradient
//! sky.
//!
//! 200³ invocations in groups of 64 is 125 000 workgroups, past WebGPU's
//! 65 535 per dimension, so the dispatch is the one `WebGPUBackend.compute()`
//! splits across `x` and `y`.
//!
//! # The graded frame
//!
//! `renderer.setAnimationLoop( animate )` comes before `await
//! renderer.init()`, so the loop's first call runs before `computeNode`
//! exists and dispatches nothing. [`init`] dispatches once, as the page's
//! `init()` does, and [`animate`] is the harness' frame: dispatch, render.
//! The inspector's sliders only change uniforms the port holds at their
//! defaults.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::raymarching::raymarching_box;
use three_rs::geometries::sphere_geometry;
use three_rs::materials::Side;
use three_rs::nodes::materialx::mx_noise_vec3;
use three_rs::nodes::tsl::{
    break_loop, float, if_then, instance_index, smoothstep, storage_texture_3d, texture_3d,
    texture_store, time, to_const, to_var, uint, uniform_value, vec3, vec3_join, vec4, vec4_join,
    Texture3DNode,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::textures::Texture;
use three_rs::{
    box_geometry, Color, ColorSpace, Data3DTexture, Mesh, MeshBasicNodeMaterial, PerspectiveCamera,
    Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `const size = 200;`
pub const SIZE: u32 = 200;

/// The sky's canvas: 1x32, `createLinearGradient( 0, 0, 0, 32 )` with stops
/// `#014a84` at 0, `#0561a0` at 0.5 and `#437ab6` at 1, filled over the whole
/// canvas. Each row is the gradient at its centre, `( y + 0.5 ) / 32`, in
/// 8-bit sRGB, top row first; `Texture`'s `flipY` (true, as on a
/// `CanvasTexture`) turns it on upload. `webgpu_volume_cloud`'s sky.
pub fn sky_canvas() -> Vec<u8> {
    const STOPS: [(f64, [f64; 3]); 3] = [
        (0.0, [0x01 as f64, 0x4a as f64, 0x84 as f64]),
        (0.5, [0x05 as f64, 0x61 as f64, 0xa0 as f64]),
        (1.0, [0x43 as f64, 0x7a as f64, 0xb6 as f64]),
    ];
    let mut data = Vec::with_capacity(32 * 4);
    for y in 0..32 {
        let t = (f64::from(y) + 0.5) / 32.0;
        let (a, b) = if t < STOPS[1].0 {
            (STOPS[0], STOPS[1])
        } else {
            (STOPS[1], STOPS[2])
        };
        let f = (t - a.0) / (b.0 - a.0);
        for c in 0..3 {
            data.push((a.1[c] + (b.1[c] - a.1[c]) * f).round() as u8);
        }
        data.push(255);
    }
    data
}

/// `computeCloud( { storageTexture } ).compute( size * size * size )`.
pub fn compute_cloud(storage_texture: &Data3DTexture) -> ComputeFlow {
    let storage = storage_texture_3d(storage_texture);

    // `const scale = float( 0.05 ); const id = instanceIndex;`
    let scale = float(0.05);
    let id = instance_index;

    // `id.mod( size )`, `id.div( size ).mod( size )`, `id.div( size * size )`
    let x = id().modulo(uint(SIZE));
    let y = id().div(uint(SIZE)).modulo(uint(SIZE));
    let z = id().div(uint(SIZE * SIZE));

    // `const coord3d = vec3( x, y, z );`
    let coord_3d = vec3_join(vec![x.clone(), y.clone(), z.clone()]);
    // `coord3d.sub( size / 2 ).div( size )`
    let centered = coord_3d.sub(f64::from(SIZE) / 2.0).div(f64::from(SIZE));
    // `float( 1.0 ).sub( centered.length() )`
    let d = float(1.0).sub(centered.length());

    // `coord3d.mul( scale.div( 1.5 ) ).add( time )`
    let noise_coord = coord_3d.mul(scale.div(1.5)).add(time());

    // `mx_noise_vec3( noiseCoord ).toConst( 'noise' )`
    let noise = to_const(Some("noise"), mx_noise_vec3(noise_coord, 1.0, 0.0));
    // `noise.mul( d ).mul( d ).toConst( 'data' )`
    let data = to_const(Some("data"), noise.mul(d.clone()).mul(d));

    // `textureStore( storageTexture, vec3( x, y, z ), vec4( vec3( data.x ), 1.0 ) )`
    let x_value = data.x();
    let store = texture_store(
        &storage,
        vec3_join(vec![x, y, z]),
        vec4_join(vec![x_value.clone(), x_value.clone(), x_value, float(1.0)]),
    );

    ComputeFlow::new(vec![store], (SIZE * SIZE * SIZE) as usize)
}

/// `transparentRaymarchingTexture( { texture, range, threshold, opacity,
/// steps } )` — the page's `Fn()` without a layout, inlined into the
/// fragment flow as three does. Returns `finalColor`.
pub fn transparent_raymarching_texture(
    texture: &Texture3DNode,
    range: &NodeRef,
    threshold: &NodeRef,
    opacity: &NodeRef,
    steps: &NodeRef,
) -> NodeRef {
    // `const finalColor = vec4( 0 ).toVar();`
    let final_color = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
    let mut statements = vec![final_color.clone()];
    statements.extend(raymarching_box(steps, |position_ray, _step_size| {
        // `float( texture.sample( positionRay.add( 0.5 ) ).r ).toVar()`
        let map_value = to_var(None, texture.sample_r(position_ray.add(0.5)));
        // `smoothstep( threshold.sub( range ), threshold.add( range ), mapValue ).mul( opacity )`
        let smoothed = smoothstep(
            threshold.sub(range),
            threshold.add(range),
            map_value.clone(),
        )
        .mul(opacity.clone());
        // `texture.sample( positionRay.add( vec3( - 0.01 ) ) ).r.sub( texture.sample(
        // positionRay.add( vec3( 0.01 ) ) ).r )`
        let shading = texture
            .sample_r(position_ray.add(vec3(-0.01, -0.01, -0.01)))
            .sub(texture.sample_r(position_ray.add(vec3(0.01, 0.01, 0.01))));
        // `shading.mul( 4.0 ).add( positionRay.x.add( positionRay.y ).mul( 0.5 ) ).add( 0.3 )`
        let col = shading
            .mul(4.0)
            .add(position_ray.x().add(position_ray.y()).mul(0.5))
            .add(0.3);
        vec![
            map_value.clone(),
            map_value.assign(smoothed),
            final_color
                .rgb()
                .add_assign(final_color.a().one_minus().mul(map_value.clone()).mul(col)),
            final_color
                .a()
                .add_assign(final_color.a().one_minus().mul(map_value)),
            if_then(final_color.a().greater_than_equal(0.95), vec![break_loop()]),
        ]
    }));
    three_rs::nodes::tsl::block(statements, final_color)
}

/// The page's `NodeMaterial`: `colorNode` the cloud plus `baseColor`,
/// `BackSide`, `transparent`. Unlit with no maps once `colorNode` replaces
/// `materialColor`, so the port's basic material stands in for it, as on
/// `webgpu_volume_cloud`.
pub fn material(texture: &Data3DTexture) -> MeshBasicNodeMaterial {
    // `uniform( new THREE.Color( 0x798aa0 ) )` and the four scalar uniforms.
    let base = Color::from_hex(0x798aa0);
    let base_color = uniform_value(Type::Vec3, vec![base.r, base.g, base.b]);
    let range = uniform_value(Type::F32, vec![0.1]);
    let threshold = uniform_value(Type::F32, vec![0.08]);
    let opacity = uniform_value(Type::F32, vec![0.08]);
    let steps = uniform_value(Type::F32, vec![100.0]);

    // `texture3D( storageTexture, null, 0 )`
    let volume = texture_3d(texture, float(0.0));
    let cloud_3d = transparent_raymarching_texture(&volume, &range, &threshold, &opacity, &steps);

    // `cloud3d.setRGB( cloud3d.rgb.add( baseColor ) )`
    let final_cloud = vec4_join(vec![cloud_3d.rgb().add(base_color), cloud_3d.a()]);

    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(final_cloud);
    material.side = Side::Back;
    material.transparent = true;
    material
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub mesh: three_rs::ObjectRef,
    pub compute_node: ComputeFlow,
    pub storage_texture: Data3DTexture,
}

pub fn init() -> App {
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let scene = Scene::new();

    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 1.0, 1.5);

    // `new OrbitControls( camera, renderer.domElement )` — its constructor's
    // `update()` turns the camera to the origin.
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);

    // Sky

    let sky_map = Texture::new(1, 32, Some(sky_canvas()));
    sky_map.set_color_space(ColorSpace::Srgb);

    let mut sky_material = MeshBasicNodeMaterial::new();
    sky_material.map = Some(sky_map);
    sky_material.side = Side::Back;
    let sky = Mesh::new(Rc::new(sphere_geometry(10.0, 32, 16)), sky_material);
    scene.add(&sky);

    // Texture

    // `new THREE.Storage3DTexture( size, size, size )`, `generateMipmaps =
    // false`, named `cloud`.
    let storage_texture = Data3DTexture::storage(SIZE, SIZE, SIZE);

    let compute_node = compute_cloud(&storage_texture);

    // Material

    let mesh = Mesh::new(
        Rc::new(box_geometry(10.0, 10.0, 10.0, 1, 1, 1)),
        material(&storage_texture),
    );
    scene.add(&mesh);

    // `mesh.rotation.y = Math.PI / 2;`
    mesh.borrow_mut()
        .set_rotation(0.0, std::f64::consts::FRAC_PI_2, 0.0);

    // `renderer.compute( computeNode )` — once, in `init()`.
    renderer.compute(&compute_node).unwrap();

    App {
        renderer,
        scene,
        camera,
        controls,
        mesh,
        compute_node,
        storage_texture,
    }
}

/// The page's `animate()`: dispatch, render.
pub fn animate(app: &mut App) {
    app.renderer.compute(&app.compute_node).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_compute_texture_3d.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
