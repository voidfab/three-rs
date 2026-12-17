//! Port of `three.js/examples/webgpu_volume_lighting.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and `performance.now()` is pinned
//! to 0.
//!
//! # What this page is
//!
//! A white teapot over a white floor inside a 20 x 10 x 20 box of fog. Two
//! shadow-casting lights move through it: a warm point light and a spot
//! light that projects `textures/colors.png` (its `map`), so the shafts the
//! fog shows are coloured by the projected image and cut by the teapot's
//! shadows. A `VolumeNodeMaterial` on the box ray-marches both lights in 12
//! Bayer-dithered steps through three octaves of a drifting 3-D Perlin noise
//! (`createTexture3D()`, the same 128³ texture as `webgpu_volume_caustics`).
//!
//! The fog is drawn on its own: the box is on layer 10 only, and so is the
//! volumetric pass (both lights enable layer 10 too), at a quarter of the
//! resolution with no depth buffer. The box reads the scene pass's depth
//! (`depthNode`) so the teapot and the floor occlude the shafts behind them.
//! A `gaussianBlur` whose direction is the `denoiseStrength` uniform (0.6)
//! smooths the quarter-resolution march, and the composite is `scenePass +
//! blur * 1`, tone-mapped by `NeutralToneMapping` at exposure 2.
//!
//! `animate()` moves the point light along
//! `( sin 0.7t, cos 0.5t, cos 0.3t ) * 2.4`, swings the spot light's x by
//! `cos 0.3t * 2.4` (re-aiming it at the origin, which its target already
//! is), and turns the teapot by `0.2t`. The harness fires one frame, at t = 0.
//!
//! Left out: the `Inspector` and its GUI (resolution, step count, denoise,
//! the intensities), which change nothing about the graded frame.
//!
//! # Locally graded (TRS37)
//!
//! Three misses its own reference on the M2 Max, so the page is graded
//! against three's own frame (`docs/grader.md`, "Locally graded on Metal").
//! Two things kept it out of that column in TRS35. The Bayer texture's
//! `ImageBitmapLoader` starts while three's one graded frame builds its
//! shaders, so that frame marched every pixel from offset 0; three's frame
//! now waits for the page's textures (`tools/dump-webgpu.mjs`, TRS37) and is
//! drawn with the dither, as the port's always is. And three builds the spot
//! light's shadow inside the `inSpotLightMap` arm of `setupDirect()`'s
//! `select` and keeps its var for the other arm, so at the light's apex,
//! nearer than the shadow camera's near plane and so outside the map's
//! frustum, the fog reads the shadow an earlier step of the march left; the
//! port holds the shadow the same way (`setup_light_with_shadow`), where it
//! used to compute it afresh (all of the 474 pixels left after the texture
//! wait were at the apex).

use std::cell::{RefCell, RefMut};
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::improved_noise::ImprovedNoise;
use three_rs::core::Layers;
use three_rs::materials::volume::VolumeNodeMaterial;
use three_rs::materials::Side;
use three_rs::nodes::display::{bayer16, gaussian_blur, GaussianBlurNode, GaussianBlurOptions};
use three_rs::nodes::tsl::{
    float, mod_, pass_depth_texture_uv, screen_coordinate, screen_uv, texture_3d, time,
    uniform_settable, vec3_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::renderer::PassOptions;
use three_rs::textures::Wrapping;
use three_rs::{
    box_geometry, pass, plane_geometry, teapot_geometry, Color, Data3DTexture, Mesh,
    MeshStandardNodeMaterial, MinFilter, ObjectRef, PassNode, PerspectiveCamera, PointLight,
    RenderPipeline, Renderer, RendererParameters, Scene, SpotLight, TextureFilter, TextureLoader,
    ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const LAYER_VOLUMETRIC_LIGHTING = 10;`
pub const LAYER_VOLUMETRIC_LIGHTING: u32 = 10;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// `createTexture3D()`'s `size`.
pub const SIZE: u32 = 128;

/// `createTexture3D()`, the same function as `webgpu_volume_caustics`': 128³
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
    pub scene_pass: PassNode,
    pub volumetric_pass: PassNode,
    pub blurred_volumetric_pass: GaussianBlurNode,
    pub render_pipeline: RenderPipeline,
}

pub fn init() -> App {
    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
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
    // Add dithering to reduce banding
    volumetric_material.offset_node = Some(bayer16(screen_coordinate()));
    volumetric_material.scattering_node = Some(Rc::new(move |position_ray: &NodeRef| {
        // Return the amount of fog based on the noise texture

        let time_scaled = vec3_join(vec![time(), float(0.0), time().mul(0.3)]);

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

    // The volumetric mesh is built below, once the scene pass's depth exists
    // for its `depthNode`: three assigns `volumetricMaterial.depthNode` after
    // `scene.add( volumetricMesh )`, and the material is only read at the
    // first render, so the order is the page's in effect.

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
        object.layers.enable(LAYER_VOLUMETRIC_LIGHTING);
    }
    scene.add(&point_light);

    // `new THREE.TextureLoader().setPath( 'textures/' ).load( 'colors.png' )`:
    // the loader's defaults (mipmapped, no colour space).
    let colors = TextureLoader::new()
        .load(examples_dir().join("textures/colors.png"))
        .expect("three-rs: textures/colors.png");

    let spot_light = SpotLight::new(Color::from_hex(0xffffff), 100.0);
    {
        let mut object = spot_light.borrow_mut();
        object.position.set(2.5, 5.0, 2.5);
        object.cast_shadow = true;
        object.layers.enable(LAYER_VOLUMETRIC_LIGHTING);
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

    // Post-Processing

    let mut render_pipeline = RenderPipeline::new();

    // Layers

    let (volumetric_lighting_intensity, _) = uniform_settable(Type::F32, vec![1.0]);

    let mut volumetric_layer = Layers::new();
    volumetric_layer.disable_all();
    volumetric_layer.enable(LAYER_VOLUMETRIC_LIGHTING);

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));

    // Scene Pass

    let scene_pass = pass(scene.clone(), camera.clone());
    let scene_depth = scene_pass.depth_texture();

    // Material - Apply occlusion depth of volumetric lighting based on the
    // scene depth

    volumetric_material.depth_node = Some(pass_depth_texture_uv(&scene_depth, screen_uv()));

    let volumetric_mesh = Mesh::new(
        Rc::new(box_geometry(20.0, 10.0, 20.0, 1, 1, 1)),
        volumetric_material.material(),
    );
    {
        let mut object = volumetric_mesh.borrow_mut();
        object.receive_shadow = true;
        object.position.y = 2.0;
        object.layers.disable_all();
        object.layers.enable(LAYER_VOLUMETRIC_LIGHTING);
    }
    scene.borrow().add(&volumetric_mesh);

    // Volumetric Lighting Pass

    let mut options = PassOptions::default();
    options.depth_buffer = false;
    let volumetric_pass = PassNode::new_with_options(options);
    volumetric_pass.set_scene(scene.clone(), camera.clone());
    volumetric_pass.set_layers(volumetric_layer);
    volumetric_pass.set_resolution_scale(0.25);

    // Compose and Denoise

    let (denoise_strength, _) = uniform_settable(Type::F32, vec![0.6]);

    // `gaussianBlur( volumetricPass, denoiseStrength )`: three's default
    // sigma 4, the float uniform widened to `vec2` as the direction.
    let blurred_volumetric_pass = gaussian_blur(
        &volumetric_pass.texture_named("output"),
        Some(denoise_strength),
        4,
        GaussianBlurOptions::default(),
    );

    let scene_pass_color = scene_pass.node().add(
        blurred_volumetric_pass
            .node()
            .mul(volumetric_lighting_intensity),
    );

    render_pipeline.output_node = Some(scene_pass_color);

    App {
        renderer,
        scene,
        camera,
        controls,
        volumetric_mesh,
        teapot,
        point_light,
        spot_light,
        scene_pass,
        volumetric_pass,
        blurred_volumetric_pass,
        render_pipeline,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    let time = three_rs::utils::now_ms() * 0.001;
    let scale = 2.4;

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

    // Three runs the blur's `updateBefore()` as the pipeline reaches it; the
    // port's blur renders first, rendering the volumetric pass it samples on
    // its way, and that pass's box renders the scene pass whose depth it reads.
    app.blurred_volumetric_pass.render(&mut app.renderer);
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
        .unwrap_or_else(|| "target/webgpu_volume_lighting.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
