//! Port of `three.js/examples/webgpu_volume_lighting_rectarea.html`, calling
//! the three-rs API in the same order the page's `init()` / `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and `performance.now()` is pinned
//! to 0.
//!
//! # What this page is
//!
//! `webgpu_lights_rectarealight`'s stage (three 4 x 10 `RectAreaLight`s, red,
//! green and blue, behind a white torus knot over a dark floor whose
//! roughness is a `checker( uv() * 400 )`) inside a 50 x 40 x 50 box of
//! `webgpu_volume_lighting`'s fog. Each light carries its own two-sided panel
//! as children: a back-sided `MeshBasicMaterial` in the light's colour 0.01
//! in front and a dark standard one 0.08 behind, where the lights page uses a
//! `RectAreaLightHelper`. A `VolumeNodeMaterial` on the box ray-marches the
//! three lights in 12 Bayer-dithered steps through three octaves of the 128³
//! Perlin texture: `VolumetricLightingModel.directRectArea()` lights each
//! step by `LTC_Evaluate_Volume` from the light's corners, raised to 1.5.
//!
//! As on `webgpu_volume_lighting`, the box and the lights are on layer 10,
//! the volumetric pass draws layer 10 alone at a quarter of the resolution
//! with no depth buffer, the box reads the scene pass's depth, and a
//! `gaussianBlur( pass, 0.6 )` is added to the scene pass, tone-mapped by
//! `NeutralToneMapping` at exposure 2. The OrbitControls aim at the knot.
//!
//! `animate()` turns the lights about y by `-delta`, `delta / 2` and `delta`,
//! from a `THREE.Timer`; the harness fires one frame, whose delta is 0.
//!
//! Left out: the `Inspector` and its GUI (resolution, step count, denoise,
//! the intensities), which change nothing about the graded frame.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::improved_noise::ImprovedNoise;
use three_rs::addons::lights::RectAreaLightTexturesLib;
use three_rs::core::Layers;
use three_rs::geometries::torus_knot_geometry;
use three_rs::lights::set_ltc;
use three_rs::materials::volume::VolumeNodeMaterial;
use three_rs::materials::{MeshBasicNodeMaterial, Side};
use three_rs::nodes::display::{bayer16, gaussian_blur, GaussianBlurNode, GaussianBlurOptions};
use three_rs::nodes::tsl::{
    checker, float, mod_, pass_depth_texture_uv, screen_coordinate, screen_uv, texture_3d, time,
    uniform_settable, uv, vec3_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::renderer::PassOptions;
use three_rs::textures::Wrapping;
use three_rs::{
    box_geometry, pass, plane_geometry, Color, Data3DTexture, Mesh, MeshStandardNodeMaterial,
    MinFilter, ObjectRef, PassNode, PerspectiveCamera, RectAreaLight, RenderPipeline, Renderer,
    RendererParameters, Scene, TextureFilter, Timer, ToneMapping,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const LAYER_VOLUMETRIC_LIGHTING = 10;`
pub const LAYER_VOLUMETRIC_LIGHTING: u32 = 10;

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
    pub rect_light_1: ObjectRef,
    pub rect_light_2: ObjectRef,
    pub rect_light_3: ObjectRef,
    pub timer: Timer,
    pub scene_pass: PassNode,
    pub volumetric_pass: PassNode,
    pub blurred_volumetric_pass: GaussianBlurNode,
    pub render_pipeline: RenderPipeline,
}

/// `createRectLightMesh( rectLight )`: the light's panel, two 4 x 10 planes
/// parented to the light: the back-sided front face in the light's colour at
/// z 0.01 and the dark standard back at z 0.08.
fn create_rect_light_mesh(rect_light: &ObjectRef, color: Color) {
    let geometry = Rc::new(plane_geometry(4.0, 10.0, 1, 1));
    let front_material = MeshBasicNodeMaterial {
        color,
        side: Side::Back,
        ..MeshBasicNodeMaterial::new()
    };
    let back_material = MeshStandardNodeMaterial::standard(Color::from_hex(0x111111), 1.0, 0.0);

    let back_side = Mesh::new(geometry.clone(), back_material);
    back_side.borrow_mut().position.set(0.0, 0.0, 0.08);

    let front_side = Mesh::new(geometry, front_material);
    front_side.borrow_mut().position.set(0.0, 0.0, 0.01);

    rect_light.add(&back_side);
    rect_light.add(&front_side);
}

pub fn init() -> App {
    set_ltc(RectAreaLightTexturesLib::init().ltc());

    let timer = Timer::new();

    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 2.0;
    renderer.shadow_map_enabled = true;

    let scene = Scene::new();

    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 250.0);
    camera.node.borrow_mut().position.set(0.0, 5.0, -15.0);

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
    // for its `depthNode` (three assigns it after `scene.add()`; the material
    // is only read at the first render).

    // Objects

    let colors = [0xff0000, 0x00ff00, 0x0000ff];
    let xs = [-5.0, 0.0, 5.0];
    let [rect_light_1, rect_light_2, rect_light_3] = std::array::from_fn(|i| {
        let rect_light = RectAreaLight::new(Color::from_hex(colors[i]), 5.0, 4.0, 10.0);
        {
            let mut object = rect_light.borrow_mut();
            object.layers.enable(LAYER_VOLUMETRIC_LIGHTING);
            object.position.set(xs[i], 6.0, 5.0);
        }
        scene.add(&rect_light);
        rect_light
    });

    create_rect_light_mesh(&rect_light_1, Color::from_hex(colors[0]));
    create_rect_light_mesh(&rect_light_2, Color::from_hex(colors[1]));
    create_rect_light_mesh(&rect_light_3, Color::from_hex(colors[2]));

    let geo_floor = Rc::new(box_geometry(2000.0, 0.1, 2000.0, 1, 1, 1));
    let mut mat_std_floor = MeshStandardNodeMaterial::standard(Color::from_hex(0x444444), 1.0, 0.0);
    mat_std_floor.roughness_node = Some(checker(uv().mul(400.0)));
    let msh_std_floor = Mesh::new(geo_floor, mat_std_floor);
    scene.add(&msh_std_floor);

    let geo_knot = Rc::new(torus_knot_geometry(1.5, 0.5, 200, 16, 2.0, 3.0));
    let mat_knot = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.0, 0.0);
    let mesh_knot = Mesh::new(geo_knot, mat_knot);
    mesh_knot.borrow_mut().position.set(0.0, 5.5, 0.0);
    scene.add(&mesh_knot);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 5.0;
    controls.max_distance = 200.0;
    controls.target = mesh_knot.borrow().position;
    controls.update(&mut camera, None);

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
        Rc::new(box_geometry(50.0, 40.0, 50.0, 1, 1, 1)),
        volumetric_material.material(),
    );
    {
        let mut object = volumetric_mesh.borrow_mut();
        object.receive_shadow = true;
        object.position.y = 20.0;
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
        rect_light_1,
        rect_light_2,
        rect_light_3,
        timer,
        scene_pass,
        volumetric_pass,
        blurred_volumetric_pass,
        render_pipeline,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    let delta = app.timer.get_delta();

    let turn = |light: &ObjectRef, by: f64| {
        let mut object = light.borrow_mut();
        let rotation = object.rotation;
        object.set_rotation(rotation.x, rotation.y + by, rotation.z);
    };
    turn(&app.rect_light_1, -delta);
    turn(&app.rect_light_2, delta * 0.5);
    turn(&app.rect_light_3, delta);

    // As on `webgpu_volume_lighting`: the blur renders the volumetric pass it
    // samples (whose box renders the scene pass whose depth it reads) first.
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
        .unwrap_or_else(|| "target/webgpu_volume_lighting_rectarea.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
