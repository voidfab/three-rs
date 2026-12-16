//! Port of `three.js/examples/webgpu_volume_caustics.html`, calling the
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
//! `webgpu_caustics`' gold glass duck under its shadow-casting spot light,
//! standing in fog. The duck writes its caustics into the shadow pass's
//! colour target (`castShadowNode`, `renderer.shadowMap.transmitted`, a
//! half-float map), and a `VolumeNodeMaterial` box around it ray-marches the
//! spot light through a drifting 3-D Perlin noise, so the light shafts are
//! cut by the duck's shadow and tinted by its caustics. The same caustic
//! term, as `emissiveNode`, lights the duck's far side by how directly the
//! viewer looks into the light through it.
//!
//! The fog is drawn on its own: the box is on layer 10 only, the volumetric
//! pass sees layer 10 only (the spot light enables it too), at half
//! resolution, with no depth buffer and no MSAA. The box reads the scene
//! pass's depth (`depthNode`) so the duck occludes the shafts behind it. A
//! bloom of strength 1 and radius 1 blurs the half-resolution, Bayer-dithered
//! march, and the composite is `scenePass + bloom * 0.7`.
//!
//! `animate()` turns each child of the glTF scene by -0.01 about y and calls
//! `controls.update()`, whose `lookAt` of the target is what aims the camera
//! (the page never calls `lookAt` itself). The harness fires one frame.
//!
//! **Graded frame:** three loads `bayer16()`'s texture through an
//! `ImageBitmapLoader` from a data URL, and on the graded frame it has not
//! arrived: three's dump binds a 1×1 placeholder that is never written, so
//! three marches every pixel from offset 0. The port decodes the texture at
//! once and dithers; that is 40 of the page's 54 different pixels (14 with
//! the offset forced to 0, an experiment not kept).
//!
//! Left out: the `Inspector`, its GUI (the caustic occlusion and the colour)
//! and `toInspector()`, which change nothing about the graded frame.

use std::cell::{RefCell, RefMut};
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::improved_noise::ImprovedNoise;
use three_rs::core::Layers;
use three_rs::loaders::GltfLoader;
use three_rs::materials::volume::VolumeNodeMaterial;
use three_rs::materials::Side;
use three_rs::nodes::display::{bayer16, bloom, BloomNode};
use three_rs::nodes::tsl::{
    float, frame_id, light_view_position, mod_, normal_view, pass_depth_texture_uv, position_view,
    position_view_direction, refract, screen_coordinate, screen_uv, texture_3d, texture_uv, time,
    to_var, uniform_settable, vec2_join, vec3_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::renderer::PassOptions;
use three_rs::textures::Wrapping;
use three_rs::{
    box_geometry, pass, plane_geometry, Color, ColorSpace, Data3DTexture, Mesh,
    MeshPhysicalNodeMaterial, MeshStandardNodeMaterial, MinFilter, ObjectRef, PassNode,
    PerspectiveCamera, RenderPipeline, Renderer, RendererParameters, Scene, SpotLight, Texture,
    TextureFilter, TextureLoader, TextureType,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const LAYER_VOLUMETRIC_LIGHTING = 10;`
pub const LAYER_VOLUMETRIC_LIGHTING: u32 = 10;

/// `createTexture3D()`'s `size`.
pub const SIZE: u32 = 128;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    /// `gltf` — the loaded scene, whose children `animate()` turns.
    pub gltf: ObjectRef,
    pub scene_pass: PassNode,
    pub volumetric_pass: PassNode,
    pub bloom_pass: BloomNode,
    pub render_pipeline: RenderPipeline,
}

/// The page's `causticEffect`: `refract( positionViewDirection.negate(),
/// normalView, 1 / ior )` picks a texel of the caustic map per channel, a
/// small chromatic offset between the three, scaled by `normalView.z ^
/// causticOcclusion` times 60 and tinted by the duck's colour. `.toVar()`:
/// the duck's shadow pass and its emissive term each read it once.
fn caustic_effect(caustic_map: &Texture, color: Color, ior: f64) -> NodeRef {
    // `const causticOcclusion = uniform( 1 )`.
    let (caustic_occlusion, _) = uniform_settable(Type::F32, vec![1.0]);

    let refraction_vector = refract(
        position_view_direction().negate(),
        normal_view(),
        float(1.0).div(float(ior)),
    )
    .normalize();
    let view_z = normal_view().z().pow(caustic_occlusion);

    let texture_uv_node = refraction_vector.xy().mul(0.6);

    // `uniform( duck.material.color )`.
    let (caustic_color, _) = uniform_settable(Type::Vec3, vec![color.r, color.g, color.b]);
    let chromatic_aberration_offset = normal_view().z().pow(-0.9).mul(0.004);

    let tap = |offset: NodeRef| texture_uv(caustic_map, texture_uv_node.add(offset));
    let caustic_projection = vec3_join(vec![
        tap(vec2_join(vec![
            chromatic_aberration_offset.negate(),
            float(0.0),
        ]))
        .x(),
        tap(vec2_join(vec![
            float(0.0),
            chromatic_aberration_offset.negate(),
        ]))
        .y(),
        tap(vec2_join(vec![
            chromatic_aberration_offset.clone(),
            chromatic_aberration_offset.clone(),
        ]))
        .z(),
    ]);

    to_var(
        None,
        caustic_projection
            .mul(view_z.mul(60.0))
            .add(view_z)
            .mul(caustic_color),
    )
}

/// `createTexture3D()`: 128³ texels of `ImprovedNoise` at `x / size * 5 *
/// 10` (and the same for y and z), x fastest, stored as `128 + 128 * noise`
/// into a `Uint8Array` — ECMAScript's `ToUint8`, truncation then modulo 256,
/// so an exact 1 wraps to 0. `RedFormat` (`r8unorm`), `LinearFilter` both
/// ways and `RepeatWrapping` on s and t (r keeps `ClampToEdgeWrapping`).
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

pub fn init() -> App {
    let camera = PerspectiveCamera::new(25.0, INNER_WIDTH / INNER_HEIGHT, 0.025, 5.0);
    camera.node.borrow_mut().position.set(-0.7, 0.2, 0.2);

    let scene = Scene::new();

    // Light

    let spot_light = SpotLight::new(Color::from_hex(0xffffff), 1.0);
    {
        let mut object = spot_light.borrow_mut();
        object.position.set(0.2, 0.3, 0.2);
        object.cast_shadow = true;
        object.layers.enable(LAYER_VOLUMETRIC_LIGHTING);
        let light = object.light_mut().unwrap();
        light.angle = PI / 6.0;
        light.penumbra = 1.0;
        light.decay = 2.0;
        light.distance = 0.0;
        let shadow = light.shadow.as_mut().unwrap();
        shadow.map_type = TextureType::HalfFloat; // For HDR Caustics
        shadow.map_size.x = 1024.0;
        shadow.map_size.y = 1024.0;
        shadow.camera.set_near(0.1);
        shadow.camera.set_far(1.0);
        shadow.intensity = 0.95;
    }
    scene.add(&spot_light);

    // Model / Textures

    let gltf = GltfLoader::load(examples_dir().join("models/gltf/duck.glb"))
        .expect("three-rs: models/gltf/duck.glb")
        .scene;
    gltf.borrow_mut().scale.set(0.5, 0.5, 0.5);
    scene.add(&gltf);

    let caustic_map = TextureLoader::new()
        .load(examples_dir().join("textures/opengameart/Caustic_Free.jpg"))
        .expect("three-rs: textures/opengameart/Caustic_Free.jpg");
    caustic_map.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    caustic_map.set_color_space(ColorSpace::Srgb);

    // Material

    let duck = gltf.children()[0].clone();
    {
        let mut material = MeshPhysicalNodeMaterial::physical(Color::from_hex(0xffffff), 1.0, 0.0);
        material.side = Side::Double;
        material.transparent = true;
        material.color = Color::from_hex(0xFFD700);
        material.transmission = 1.0;
        material.thickness = 0.25;
        material.ior = 1.5;
        material.metalness = 0.0;
        material.roughness = 0.1;

        // TSL Shader

        let caustic_effect = caustic_effect(&caustic_map, material.color, material.ior);

        material.cast_shadow_node = Some(caustic_effect.clone());

        // Custom emissive for illuminating backside of the mesh based on the
        // caustic effect and light direction. `lightViewPosition( spotLight
        // )`: the spot light is the renderer's light 0, the only light.
        let thickness_power_node = float(3.0);

        let scattering_half = light_view_position(0).sub(position_view()).normalize();
        let scattering_dot = position_view_direction()
            .dot(scattering_half.negate())
            .saturate()
            .pow(thickness_power_node);

        material.emissive_node = Some(caustic_effect.mul(scattering_dot.add(0.1)).mul(0.02));

        let mut object = duck.borrow_mut();
        object.cast_shadow = true;
        *object
            .mesh_mut()
            .expect("three-rs: the duck is a mesh")
            .material
            .as_mut()
            .expect("three-rs: the duck has a material") = material;
    }

    // Ground

    // The page loads `hardwood2_diffuse.jpg` (repeat 10) and never assigns
    // it: the ground is a plain black `MeshStandardMaterial`.
    let texture_loader = TextureLoader::new();
    let map = texture_loader
        .load(examples_dir().join("textures/hardwood2_diffuse.jpg"))
        .expect("three-rs: textures/hardwood2_diffuse.jpg");
    map.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    map.set_repeat(10.0, 10.0);

    let geometry = Rc::new(plane_geometry(2.0, 2.0, 1, 1));
    let material = MeshStandardNodeMaterial::standard(Color::from_hex(0), 1.0, 0.0);

    let ground = Mesh::new(geometry, material);
    {
        let mut object = ground.borrow_mut();
        let rotation = object.rotation;
        object.set_rotation(-PI / 2.0, rotation.y, rotation.z);
        object.receive_shadow = true;
    }
    scene.add(&ground);

    // Renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.shadow_map_enabled = true;
    renderer.shadow_map_transmitted = true;
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // Post-Processing

    let mut render_pipeline = RenderPipeline::new();

    // Layers

    let (volumetric_lighting_intensity, _) = uniform_settable(Type::F32, vec![0.7]);

    let mut volumetric_layer = Layers::new();
    volumetric_layer.disable_all();
    volumetric_layer.enable(LAYER_VOLUMETRIC_LIGHTING);

    // Volumetric Fog Area

    let noise_texture_3d = create_texture_3d();

    let (smoke_amount, _) = uniform_settable(Type::F32, vec![3.0]);

    let mut volumetric_material = VolumeNodeMaterial::new();
    volumetric_material.steps = 20;
    // Add dithering to reduce banding
    volumetric_material.offset_node = Some(bayer16(screen_coordinate().add(frame_id())));
    volumetric_material.scattering_node = Some(Rc::new(move |position_ray: &NodeRef| {
        // Return the amount of fog based on the noise texture

        let time_scaled = vec3_join(vec![time().mul(0.01), float(0.0), time().mul(0.03)]);

        let sample_grain = |scale: f64, time_scale: f64| {
            texture_3d(&noise_texture_3d, float(0.0))
                .sample(mod_(
                    position_ray.add(time_scaled.mul(time_scale)).mul(scale),
                    1.0,
                ))
                .x()
                .add(0.5)
        };

        let mut density = sample_grain(1.0, 1.0);
        density = density.mul(sample_grain(0.5, 1.0));
        density = density.mul(sample_grain(0.2, 2.0));

        smoke_amount.mix(1.0, density)
    }));

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));

    // Scene Pass

    let scene_pass = pass(scene.clone(), camera.clone());

    let scene_depth = scene_pass.depth_texture();

    // Material - Apply occlusion depth of volumetric lighting based on the
    // scene depth

    volumetric_material.depth_node = Some(pass_depth_texture_uv(&scene_depth, screen_uv()));

    let volumetric_mesh = Mesh::new(
        Rc::new(box_geometry(1.5, 0.5, 1.5, 1, 1, 1)),
        volumetric_material.material(),
    );
    {
        let mut object = volumetric_mesh.borrow_mut();
        object.receive_shadow = true;
        object.position.y = 0.25;
        object.layers.disable_all();
        object.layers.enable(LAYER_VOLUMETRIC_LIGHTING);
    }
    scene.borrow().add(&volumetric_mesh);

    // Volumetric Lighting Pass

    let mut options = PassOptions::default();
    options.depth_buffer = false;
    options.samples = Some(0);
    let volumetric_pass = PassNode::new_with_options(options);
    volumetric_pass.set_scene(scene.clone(), camera.clone());
    volumetric_pass.set_layers(volumetric_layer);
    volumetric_pass.set_resolution_scale(0.5);

    // Compose and Denoise

    let bloom_pass = bloom(volumetric_pass.node());
    bloom_pass.strength.set(vec![1.0]);
    bloom_pass.radius.set(vec![1.0]);
    bloom_pass.threshold.set(vec![0.0]);

    let scene_pass_color = scene_pass
        .node()
        .add(bloom_pass.node().mul(volumetric_lighting_intensity));

    render_pipeline.output_node = Some(scene_pass_color);

    // Controls

    let mut controls = OrbitControls::new(&mut camera.borrow_mut());
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.z = -0.05;
    controls.target.y = 0.02;
    controls.max_distance = 1.0;

    App {
        renderer,
        scene,
        camera,
        controls,
        gltf,
        scene_pass,
        volumetric_pass,
        bloom_pass,
        render_pipeline,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    for mesh in app.gltf.children() {
        let mut object = mesh.borrow_mut();
        let rotation = object.rotation;
        object.set_rotation(rotation.x, rotation.y - 0.01, rotation.z);
    }

    let _ = app.controls.update(&mut app.camera.borrow_mut(), None);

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
        .unwrap_or_else(|| "target/webgpu_volume_caustics.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
