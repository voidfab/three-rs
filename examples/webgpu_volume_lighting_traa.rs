//! Port of `three.js/examples/webgpu_volume_lighting_traa.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` are 800 and
//! 500 (the page does not set a pixel ratio), and `performance.now()` is
//! pinned to 0.
//!
//! # What this page is
//!
//! `webgpu_volume_lighting`'s teapot, floor, fog and two shadow-casting
//! lights, with the fog drawn in the scene pass rather than a pass of its own:
//! the `VolumeNodeMaterial` box is transparent and blends additively, and it
//! reads the depth of an opaque-only `depthPass` (`prePass.transparent =
//! false`). The march starts at a temporal offset, `fract( IGN(
//! screenCoordinate + ( offset, rotation ) * 100 ) + offset )`
//! (interleaved gradient noise in place of the Bayer texture), whose two
//! uniforms step through the same 32-sample Halton (2, 3) sequence as TRAA's
//! jitter. The scene pass writes an `output` + `velocity` MRT and `traa(
//! color, prePassDepth, velocity, camera )` resolves it; `NeutralToneMapping`
//! at exposure 2.
//!
//! `animate()` advances `animationTime` by the frame's delta (0 under the
//! harness, whose one frame takes Halton index 0: offset 1/2, rotation 1/3)
//! and moves the lights and the teapot as `webgpu_volume_lighting` does.
//!
//! Left out: the `Inspector` and its GUI (animated, TRAA, step count, the
//! intensities), which change nothing about the graded frame.

use std::cell::{RefCell, RefMut};
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::improved_noise::ImprovedNoise;
use three_rs::materials::volume::VolumeNodeMaterial;
use three_rs::materials::{Blending, Side};
use three_rs::nodes::display::{traa, TraaNode};
use three_rs::nodes::mrt;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    float, fract, interleaved_gradient_noise, mod_, output_property, pass_depth_texture_uv,
    screen_coordinate, screen_uv, texture_3d, uniform_settable, vec2_join, vec3_join,
};
use three_rs::nodes::velocity::velocity;
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::Wrapping;
use three_rs::{
    box_geometry, depth_pass, pass, plane_geometry, teapot_geometry, Color, Data3DTexture, Mesh,
    MeshStandardNodeMaterial, MinFilter, ObjectRef, PassNode, PerspectiveCamera, PointLight,
    RenderPipeline, Renderer, RendererParameters, Scene, SpotLight, TextureFilter, TextureLoader,
    ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// `halton( index, base )`: the radical inverse of `index` in `base`.
pub fn halton(mut index: u32, base: u32) -> f64 {
    let mut result = 0.0;
    let mut f = 1.0;
    while index > 0 {
        f /= f64::from(base);
        result += f * f64::from(index % base);
        index /= base;
    }
    result
}

/// `_haltonOffsets`: 32 Halton (2, 3) pairs, from index 1, the same length
/// as TRAA's jitter.
pub fn halton_offsets() -> Vec<[f64; 2]> {
    (0..32)
        .map(|i| [halton(i + 1, 2), halton(i + 1, 3)])
        .collect()
}

/// `createTexture3D()`'s `size`.
pub const SIZE: u32 = 128;

/// `createTexture3D()`, the same function as `webgpu_volume_lighting`'s and
/// `webgpu_volume_caustics`': 128³
/// texels of `ImprovedNoise` at `x / size * 5 * 10` (and the same for y and
/// z), x fastest, stored as `128 + 128 * noise` into a `Uint8Array` —
/// ECMAScript's `ToUint8`, truncation then modulo 256, so an exact 1 wraps
/// to 0. `RedFormat` (`r8unorm`), `LinearFilter` both ways and `RepeatWrapping`
/// on s and t (r keeps `ClampToEdgeWrapping`).
pub fn create_texture_3d() -> Data3DTexture {
    let size = SIZE as usize;
    let mut data = Vec::with_capacity(size * size * size);

    let scale = 10.0;
    let perlin = ImprovedNoise::new();

    let repeat_factor = 5.0;

    let s = f64::from(SIZE);
    for z in 0..size {
        for y in 0..size {
            for x in 0..size {
                let nx = (x as f64 / s) * repeat_factor;
                let ny = (y as f64 / s) * repeat_factor;
                let nz = (z as f64 / s) * repeat_factor;

                let noise_value = perlin.noise(nx * scale, ny * scale, nz * scale);

                let v = (128.0 + 128.0 * noise_value).trunc() as i64;
                data.push(v.rem_euclid(256) as u8);
            }
        }
    }

    let texture = Data3DTexture::new(data, SIZE, SIZE, SIZE, wgpu::TextureFormat::R8Unorm);
    texture.set_min_filter(MinFilter::Linear);
    texture.set_mag_filter(TextureFilter::Linear);
    texture.set_wrapping(Wrapping::Repeat, Wrapping::Repeat, Wrapping::ClampToEdge);
    // `texture.unpackAlignment = 1` is a WebGL row-alignment hint; WebGPU's
    // `writeTexture` takes the tight `bytesPerRow` it is given.
    texture.set_needs_update();
    texture
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub volumetric_mesh: ObjectRef,
    pub teapot: ObjectRef,
    pub point_light: ObjectRef,
    pub spot_light: ObjectRef,
    pub temporal_offset: SettableValue,
    pub temporal_rotation: SettableValue,
    pub shader_time: SettableValue,
    pub halton_offsets: Vec<[f64; 2]>,
    pub frame_count: usize,
    pub animation_time: f64,
    pub last_time: f64,
    pub pre_pass: PassNode,
    pub scene_pass: PassNode,
    pub traa_pass: TraaNode,
    pub render_pipeline: RenderPipeline,
}

pub fn init() -> App {
    let last_time = three_rs::utils::now_ms();

    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).unwrap();
    // renderer.setPixelRatio( window.devicePixelRatio ); // Disable DPR for performance
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 2.0;
    renderer.shadow_map_enabled = true;

    let scene = Scene::new();

    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(-8.0, 1.0, -6.0);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.max_distance = 40.0;
    controls.min_distance = 2.0;

    // Volumetric Fog Area

    let noise_texture_3d = create_texture_3d();

    let (smoke_amount, _) = uniform_settable(Type::F32, vec![2.0]);

    let mut volumetric_material = VolumeNodeMaterial::new();
    volumetric_material.steps = 12;

    // Temporal dithering using Interleaved Gradient Noise (IGN) + Halton sequence
    let (temporal_offset_node, temporal_offset) = uniform_settable(Type::F32, vec![0.0]);
    let (temporal_rotation_node, temporal_rotation) = uniform_settable(Type::F32, vec![0.0]);
    let (shader_time_node, shader_time) = uniform_settable(Type::F32, vec![0.0]);

    let temporal_jitter_2d = vec2_join(vec![temporal_offset_node.clone(), temporal_rotation_node]);
    volumetric_material.offset_node = Some(fract(
        interleaved_gradient_noise(screen_coordinate().add(temporal_jitter_2d.mul(100.0)))
            .add(temporal_offset_node),
    ));
    volumetric_material.scattering_node = Some(Rc::new(move |position_ray: &NodeRef| {
        let time_scaled = vec3_join(vec![
            shader_time_node.clone(),
            float(0.0),
            shader_time_node.mul(0.3),
        ]);

        let sample_grain = |scale: f64, time_scale: f64| {
            texture_3d(&noise_texture_3d, float(0.0))
                .sample(mod_(
                    position_ray.add(time_scaled.mul(time_scale)).mul(scale),
                    1.0,
                ))
                .x()
                .add(0.5)
        };

        let mut density = sample_grain(0.1, 1.0);
        density = density.mul(sample_grain(0.05, 1.0));
        density = density.mul(sample_grain(0.02, 2.0));

        smoke_amount.mix(1.0, density)
    }));

    // The volumetric mesh is built below, once the pre-pass's depth exists for
    // its `depthNode` (three assigns it after `scene.add()`; the material is
    // only read at the first render).

    // Objects

    let mut teapot_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    teapot_material.side = Side::Double;
    let teapot = Mesh::new(Rc::new(teapot_geometry(0.8, 18)), teapot_material);
    teapot.borrow_mut().cast_shadow = true;
    scene.add(&teapot);

    let floor = Mesh::new(
        Rc::new(plane_geometry(100.0, 100.0, 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0),
    );
    {
        let mut object = floor.borrow_mut();
        let rotation = object.rotation;
        object.set_rotation(-PI / 2.0, rotation.y, rotation.z);
        object.position.y = -3.0;
        object.receive_shadow = true;
    }
    scene.add(&floor);

    // Lights

    let point_light = PointLight::new(Color::from_hex(0xf9bb50), 3.0, 100.0);
    {
        let mut object = point_light.borrow_mut();
        object.cast_shadow = true;
        object.position.set(0.0, 1.4, 0.0);
    }
    scene.add(&point_light);

    let colors = TextureLoader::new()
        .load(examples_dir().join("textures/colors.png"))
        .expect("three-rs: textures/colors.png");

    let spot_light = SpotLight::new(Color::from_hex(0xffffff), 100.0);
    {
        let mut object = spot_light.borrow_mut();
        object.position.set(2.5, 5.0, 2.5);
        object.cast_shadow = true;
        let light = object.light_mut().unwrap();
        light.angle = PI / 6.0;
        light.penumbra = 1.0;
        light.decay = 2.0;
        light.distance = 0.0;
        light.map = Some(colors);
        let shadow = light.shadow.as_mut().unwrap();
        shadow.intensity = 0.98;
        shadow.map_size.x = 1024.0;
        shadow.map_size.y = 1024.0;
        shadow.camera.set_near(1.0);
        shadow.camera.set_far(15.0);
        shadow.focus = 1.0;
    }
    scene.add(&spot_light);

    // Render Pipeline

    let mut render_pipeline = RenderPipeline::new();

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));

    // Pre-Pass: Opaque objects only (volumetric is transparent, excluded automatically)

    let mut pre_pass = depth_pass(scene.clone(), camera.clone());
    pre_pass.set_transparent(false);

    let pre_pass_depth = pre_pass.depth_texture();

    // Apply depth to volumetric material for proper occlusion

    volumetric_material.depth_node = Some(pass_depth_texture_uv(&pre_pass_depth, screen_uv()));

    let mut material = volumetric_material.material();
    material.transparent = true;
    material.blending = Blending::Additive;
    let volumetric_mesh = Mesh::new(Rc::new(box_geometry(20.0, 10.0, 20.0, 1, 1, 1)), material);
    {
        let mut object = volumetric_mesh.borrow_mut();
        object.receive_shadow = true;
        object.position.y = 2.0;
    }
    scene.borrow().add(&volumetric_mesh);

    // Scene Pass: Full scene including volumetric with MRT

    let scene_pass = pass(scene.clone(), camera.clone());
    scene_pass.set_mrt(mrt(vec![
        ("output", output_property()),
        ("velocity", velocity()),
    ]));

    let _ = scene_pass.texture_node("output");
    let _ = scene_pass.texture_node("velocity");

    // TRAA with scene pass depth/velocity (includes volumetric)

    let traa_pass = traa(
        &scene_pass.texture(),
        &pre_pass_depth,
        &scene_pass.texture_named("velocity"),
        camera.clone(),
    );
    traa_pass.attach(&mut render_pipeline);

    render_pipeline.output_node = Some(traa_pass.node());

    App {
        renderer,
        scene,
        camera,
        controls,
        volumetric_mesh,
        teapot,
        point_light,
        spot_light,
        temporal_offset,
        temporal_rotation,
        shader_time,
        halton_offsets: halton_offsets(),
        frame_count: 0,
        animation_time: 0.0,
        last_time,
        pre_pass,
        scene_pass,
        traa_pass,
        render_pipeline,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    let current_time = three_rs::utils::now_ms();
    let delta = (current_time - app.last_time) * 0.001;
    app.last_time = current_time;

    // Update temporal uniforms - synced with TRAA's Halton sequence for optimal accumulation
    let halton_index = app.frame_count % 32;
    app.temporal_offset
        .set(vec![app.halton_offsets[halton_index][0]]);
    app.temporal_rotation
        .set(vec![app.halton_offsets[halton_index][1]]);
    app.frame_count += 1;

    // `params.animated` is true.
    app.animation_time += delta;

    app.shader_time.set(vec![app.animation_time]);

    let scale = 2.4;
    let time = app.animation_time;

    {
        let mut object = app.point_light.borrow_mut();
        object.position.x = (time * 0.7).sin() * scale;
        object.position.y = (time * 0.5).cos() * scale;
        object.position.z = (time * 0.3).cos() * scale;
    }

    app.spot_light.borrow_mut().position.x = (time * 0.3).cos() * scale;
    app.spot_light.look_at(&Vector3::new(0.0, 0.0, 0.0));

    {
        let mut object = app.teapot.borrow_mut();
        let rotation = object.rotation;
        object.set_rotation(rotation.x, time * 0.2, rotation.z);
    }

    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_volume_lighting_traa.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
