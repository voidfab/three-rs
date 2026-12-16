//! Port of `three.js/examples/webgpu_postprocessing_fog.html`, calling the
//! three-rs API in the same order the page's `init()`, its `PLYLoader`
//! callback and `animate()` do.
//!
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! # What this page is
//!
//! Stanford's Lucy (`models/ply/binary/Lucy100k.ply`, through `PLYLoader`)
//! on a grey ground under a hemisphere light and a shadow-casting directional
//! light, ACES-mapped, wrapped in volumetric cloud fog that is drawn **after**
//! the scene, from its depth:
//!
//! 1. `pass( scene, camera )` renders the scene; its depth unprojects each
//!    pixel back to a world position (`getViewPosition` through the camera's
//!    own inverse projection and world matrix, passed in as uniforms because
//!    the quad that does this has an orthographic camera of its own).
//! 2. A low-resolution `rtt()` (0.4 of the canvas, one 8-bit channel) marches
//!    sixteen steps of each pixel's ray through the slab of fog between the
//!    ground (`y = -1`) and `fogHeight` above it, dithered by
//!    `interleavedGradientNoise`. The density is two octaves of a 96³
//!    `Data3DTexture` of turbulent tri-noise, built on the CPU, the second
//!    warped by the first, thresholded and faded with height, drifting with
//!    `cloudTimeUniform`. Beer-Lambert turns the sum into coverage, and a
//!    linear range fog takes over in the distance.
//! 3. Joint bilateral upsampling (Kopf et al. 2007) brings the fog back to
//!    full resolution: a 5×5 Gaussian over the low-resolution texels, each
//!    weighted by how close its full-resolution depth is to the centre's, so
//!    the fog keeps the statue's silhouette instead of bleeding over it.
//! 4. The output mixes the scene's colour towards white by that coverage.
//!
//! Under the e2e harness the clock is pinned: `timer.getDelta()` is 0, so
//! `cloudTimeUniform` stays at 0 on the graded frame. A film turns the page's
//! own `OrbitControls` and lets the clouds drift.
//!
//! Differences from the page:
//!
//! * `new PLYLoader().load( … )` is asynchronous on the page and adds Lucy
//!   whenever she arrives; three's grader waits for the network to settle,
//!   and the port loads her synchronously, so she is in the first frame.
//! * The Inspector GUI is not ported. The page's initial state is graded:
//!   the JBU denoiser and the solid ground. [`set_denoiser`] switches to the
//!   page's other two denoisers (`gaussianBlur( lowResFogPass, blurRadius )`
//!   and the raw low-resolution fog). The grid floor (`prototypeGrid`) is
//!   GUI-only and not ported. The fog uniforms are left at the page's values.
//! * `renderer.inspector = new Inspector()` draws no `Math.random()` here that
//!   anything reads, and `toInspector( … )` returns its node unchanged.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::PlyLoader;
use three_rs::materials::ToneMapping;
use three_rs::nodes::display::{
    gaussian_blur, rtt_with_options, GaussianBlurOptions, RttNode, RttOptions,
};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    block, depth_texture_sample, exp, float, fwidth, get_view_position, interleaved_gradient_noise,
    loop_n, mix, screen_coordinate, screen_uv, texture_3d_sampled, to_var, uniform_settable,
    uniform_value, vec2, vec3, vec3_join, vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::Wrapping;
use three_rs::{
    pass, plane_geometry, Color, Data3DTexture, DirectionalLight, HemisphereLight, Mesh,
    MeshBasicNodeMaterial, MinFilter, PassNode, PerspectiveCamera, RenderPipeline, Renderer,
    RendererParameters, Scene, TextureFilter, Timer,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `createNoise3DTexture( 96 )`.
pub const NOISE_SIZE: usize = 96;

/// `uniform( 0.4 )`, `resolutionScale`: the fog target's share of the canvas.
pub const RESOLUTION_SCALE: f64 = 0.4;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// `color( hex )` — a linear-sRGB `vec3` constant.
fn color(hex: u32) -> NodeRef {
    let c = Color::from_hex(hex);
    vec3(c.r, c.g, c.b)
}

/// The page's GUI `denoiser`: how the low-resolution fog comes back to the
/// canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denoiser {
    /// `'JBU'`, the page's default: joint bilateral upsampling.
    Jbu,
    /// `'Gaussian Blur'`: `gaussianBlur( lowResFogPass, blurRadius )`.
    GaussianBlur,
    /// `'Disabled'`: `lowResFogPass.sample( screenUV )`, raw.
    Disabled,
}

pub struct App {
    pub renderer: Renderer,
    /// Shared with the scene pass, which renders it from `updateBefore()`.
    pub scene: Rc<RefCell<Scene>>,
    /// Shared with the scene pass.
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    /// The page's `scenePass`.
    pub scene_pass: PassNode,
    /// The page's `lowResFogPass`.
    pub low_res_fog_pass: RttNode,
    pub render_pipeline: RenderPipeline,
    /// The page's module-level `timer`.
    pub timer: Timer,
    /// `cloudSpeed`, 0.04.
    pub cloud_speed: f64,
    /// `cloudTimeUniform`, advanced by `delta * cloudSpeed` each frame.
    pub cloud_time: SettableValue,
    /// `uniform( camera.matrixWorld )`: three's uniform holds the matrix
    /// object itself, so it reads the camera as it is when the frame draws;
    /// the port writes it in [`animate`].
    camera_world_matrix: SettableValue,
    /// `uniform( camera.projectionMatrixInverse )`.
    camera_projection_matrix_inverse: SettableValue,
    /// `uniform( camera.position )`.
    camera_position: SettableValue,
    /// `sceneColor`, for [`set_denoiser`].
    scene_color: NodeRef,
    /// `jbuFog`, for [`set_denoiser`].
    jbu_fog: NodeRef,
    /// `blurRadius`, `uniform( 0.5 )`, for [`set_denoiser`].
    blur_radius: NodeRef,
}

/// `tri( x )`: `Math.abs( ( ( x % 1.0 ) + 1.0 ) % 1.0 - 0.5 )`, in f64 as the
/// page computes it (JavaScript's `%` is Rust's: the sign of the dividend).
fn tri(x: f64) -> f64 {
    (((x % 1.0) + 1.0) % 1.0 - 0.5).abs()
}

/// `tri3( x, y, z )`.
fn tri3(x: f64, y: f64, z: f64) -> [f64; 3] {
    [tri(z + tri(y)), tri(z + tri(x)), tri(y + tri(x))]
}

/// `triNoise( x, y, z )`: four octaves of folded triangle waves.
fn tri_noise(x: f64, y: f64, z: f64) -> f64 {
    let (mut px, mut py, mut pz) = (x, y, z);
    let (mut bpx, mut bpy, mut bpz) = (x, y, z);
    let mut z_factor = 1.4;
    let mut rz = 0.0;

    for _ in 0..4 {
        let [dgx, dgy, dgz] = tri3(bpx * 2.0, bpy * 2.0, bpz * 2.0);
        px += dgx;
        py += dgy;
        pz += dgz;

        bpx = bpx * 1.8 + 0.14;
        bpy = bpy * 1.8 + 0.14;
        bpz = bpz * 1.8 + 0.14;

        z_factor *= 1.5;
        px *= 1.2;
        py *= 1.2;
        pz *= 1.2;

        let t = tri(pz + tri(px + tri(py)));
        rz += t / z_factor;
    }

    rz
}

/// The bytes of `createNoise3DTexture( size )`: x fastest, then y, then z.
pub fn noise_3d_data(size: usize) -> Vec<u8> {
    let mut data = Vec::with_capacity(size * size * size);
    for z in 0..size {
        for y in 0..size {
            for x in 0..size {
                let u = x as f64 / size as f64;
                let v = y as f64 / size as f64;
                let w = z as f64 / size as f64;

                // Fractal turbulent octaves with high-frequency detail
                let n1 = tri_noise(u * 4.0, v * 4.0, w * 4.0);
                let n2 = tri_noise(u * 8.0 + 1.7, v * 8.0 + 0.9, w * 8.0 + 2.5) * 0.45;

                let val = ((n1 + n2) * 1.15 * 255.0).clamp(0.0, 255.0);

                data.push(val.floor() as u8);
            }
        }
    }
    data
}

/// `createNoise3DTexture( size )`: `RedFormat`, `UnsignedByteType`,
/// `LinearFilter` both ways, `RepeatWrapping` on all three axes.
pub fn noise_3d_texture(size: usize) -> Data3DTexture {
    let n = size as u32;
    let texture = Data3DTexture::new(noise_3d_data(size), n, n, n, wgpu::TextureFormat::R8Unorm);
    texture.set_min_filter(MinFilter::Linear);
    texture.set_mag_filter(TextureFilter::Linear);
    texture.set_wrapping(Wrapping::Repeat, Wrapping::Repeat, Wrapping::Repeat);
    // `unpackAlignment = 1` is a WebGL row-alignment hint; WebGPU's
    // `writeTexture` takes the tight `bytesPerRow` it is given.
    texture.set_needs_update();
    texture
}

/// A column-major matrix's elements, as three's `uniform( matrix )` uploads
/// them.
fn elements(m: &three_rs::Matrix4) -> Vec<f64> {
    m.elements.to_vec()
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(10.0, 4.0, 1.0);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0xffffff));

    // Granite-like MeshStandardMaterial for the Lucy model

    let material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 0.3, 0.05);

    // The ground: a `MeshStandardNodeMaterial` ( roughness 1, metalness 0 )
    // whose `colorNode` is the page's `solidColorNode`, `color( 0x999999 )`.
    // The `prototypeGrid()` floor is the GUI's other choice; see the module
    // docs.

    let mut ground_material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    ground_material.color_node = Some(color(0x999999));

    let ground = Mesh::new(Rc::new(plane_geometry(200.0, 200.0, 1, 1)), ground_material);
    {
        let mut object = ground.borrow_mut();
        object.position.set(0.0, -1.0, 0.0);
        object.set_rotation(-PI / 2.0, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&ground);

    // Load Stanford Lucy model: synchronous here, so the callback's body
    // follows.

    let mut geometry = PlyLoader::new()
        .load(examples_dir().join("models/ply/binary/Lucy100k.ply"))
        .expect("Lucy100k.ply");
    geometry.scale(0.0024, 0.0024, 0.0024);
    geometry.compute_vertex_normals();

    let lucy_mesh = Mesh::new(Rc::new(geometry), material);
    {
        let mut object = lucy_mesh.borrow_mut();
        object.set_rotation(0.0, -PI / 2.0, 0.0);
        object.position.y = 0.8;
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&lucy_mesh);

    // Lights

    let ambient = HemisphereLight::new(Color::from_hex(0xffffff), Color::from_hex(0x8d8d8d), 0.5);
    scene.add(&ambient);

    let dir_light = DirectionalLight::new(Color::from_hex(0xffffff), 2.5);
    {
        let mut object = dir_light.borrow_mut();
        object.position.set(5.0, 10.0, 5.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.x = 1024.0;
        shadow.map_size.y = 1024.0;
        shadow.camera.set_near(1.0);
        shadow.camera.set_far(25.0);
        // `camera.left / right / top / bottom`.
        shadow.camera.set_bounds(-3.0, 3.0, 3.0, -3.0);
    }
    scene.add(&dir_light);

    // Renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 1.0;

    // Precomputed High-Detail Seamless 3D Fractal Tri-Noise Texture

    let noise_3d_texture = noise_3d_texture(NOISE_SIZE);

    // Post-Processing RenderPipeline

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));

    let mut render_pipeline = RenderPipeline::new();

    let scene_pass = pass(scene.clone(), camera.clone());
    let scene_color = scene_pass.texture_node("output");
    // `scenePass.getTextureNode( 'depth' )`: besides the node, it links the
    // depth attachment to the pass, so a tap of it renders the pass first.
    let _ = scene_pass.texture_node("depth");
    let scene_depth = scene_pass.depth_texture();

    // Camera Uniforms for Post-Processing (ensures perspective camera
    // matrices are used instead of quad orthographic camera)

    let (camera_world_matrix_uniform, camera_world_matrix) =
        uniform_settable(Type::Mat4, elements(&three_rs::Matrix4::identity()));
    let (camera_projection_matrix_inverse_uniform, camera_projection_matrix_inverse) =
        uniform_settable(Type::Mat4, elements(&three_rs::Matrix4::identity()));
    let (camera_position_uniform, camera_position) =
        uniform_settable(Type::Vec3, vec![10.0, 4.0, 1.0]);

    // Volumetric Cloud Fog Uniforms

    let resolution_scale = uniform_value(Type::F32, vec![RESOLUTION_SCALE]);
    let steps = uniform_value(Type::F32, vec![16.0]);
    let fog_density = uniform_value(Type::F32, vec![1.05]);
    let height_falloff = uniform_value(Type::F32, vec![1.2]);
    let fog_height = uniform_value(Type::F32, vec![3.5]);
    let cloud_scale = uniform_value(Type::F32, vec![0.019]);
    let cloud_threshold = uniform_value(Type::F32, vec![0.66]);
    let max_ray_dist = uniform_value(Type::F32, vec![70.0]);
    let spatial_sigma = uniform_value(Type::F32, vec![1.2]);
    let depth_sensitivity = uniform_value(Type::F32, vec![30.0]);
    let blur_radius = uniform_value(Type::F32, vec![0.5]);
    let cloud_speed = 0.04;
    let (cloud_time_uniform, cloud_time) = uniform_settable(Type::F32, vec![0.0]);
    let timer = Timer::new();

    let range_fog_near = uniform_value(Type::F32, vec![62.5]);
    let range_fog_far = uniform_value(Type::F32, vec![100.0]);

    let ground_level_y = float(-1.0);

    let noise = texture_3d_sampled(&noise_3d_texture);

    // 3D Procedural Volumetric Cloud Fog Density function: an inline `Fn()`,
    // so its statements land in the caller's flow (the loop body) and its
    // value is returned beside them.

    let sample_cloud_density = |pos: &NodeRef| -> (Vec<NodeRef>, NodeRef) {
        let t = cloud_time_uniform.clone();
        let p = to_var(None, vec3_join(vec![pos.mul(&cloud_scale)]));

        // Primary cloud octave with forward atmospheric wind drift
        let wind1 = vec3_join(vec![t.mul(0.3), t.mul(0.05), t.mul(0.2)]);
        let n1 = noise.sample_r(p.add(wind1));

        // Secondary octave warped by n1 with opposing counter-current drift
        // for organic shape deformation
        let wind2 = vec3_join(vec![t.negate().mul(0.15), t.mul(0.1), t.mul(0.08)]);
        let p2 = p
            .mul(2.2)
            .add(vec3(1.7, 0.9, 2.5))
            .add(wind2)
            .add(n1.mul(0.5));
        let n2 = noise.sample_r(p2).mul(0.5);

        let noise_3d = n1.add(n2);

        // Physical height in meters relative to ground level (y = -1.0)
        let rel_height = pos.y().sub(&ground_level_y).div(fog_height.max(0.01));
        let height_factor = float(1.0)
            .sub(rel_height)
            .clamp(0.0, 1.0)
            .pow(height_falloff.clone());

        // Cloud shaping via thresholding
        let cloud = noise_3d.sub(&cloud_threshold).max(0.0).mul(height_factor);

        (vec![p], cloud)
    };

    // Post-Processing Volumetric Raymarching Pass using Scene Depth

    let volumetric_fog_pass = {
        let depth = depth_texture_sample(&scene_depth, screen_uv());
        let view_pos = get_view_position(
            screen_uv(),
            depth,
            camera_projection_matrix_inverse_uniform.clone(),
        );
        let target_world_pos = camera_world_matrix_uniform
            .mul(vec4_join(vec![view_pos, float(1.0)]))
            .xyz();

        let ray_vector = target_world_pos.sub(&camera_position_uniform);
        let surface_dist = ray_vector.length();
        let ray_dir = ray_vector.normalize();

        // Ray-Slab: intersect ray with the physical fog layer [groundLevelY,
        // groundLevelY + fogHeight]
        let fog_bottom_y = ground_level_y.clone();
        let fog_top_y = ground_level_y.add(&fog_height);

        let dir_y = ray_dir
            .y()
            .greater_than_equal(0.0)
            .select(ray_dir.y().max(0.00001), ray_dir.y().min(-0.00001));
        let t0 = fog_bottom_y.sub(camera_position_uniform.y()).div(&dir_y);
        let t1 = fog_top_y.sub(camera_position_uniform.y()).div(&dir_y);

        let t_near_slab = t0.min(&t1);
        let t_far_slab = t0.max(&t1);

        // Constrain ray range exclusively to the intersection within the fog
        // volume
        let t_start = t_near_slab.max(0.0);
        let t_end = t_far_slab
            .min(&surface_dist)
            .min(t_start.add(&max_ray_dist));
        let march_dist = t_end.sub(&t_start).max(0.0);

        let step_size = march_dist.div(steps.to(Type::F32));
        let step_vector = ray_dir.mul(&step_size);

        let dither_offset = interleaved_gradient_noise(screen_coordinate());
        let position_ray = to_var(
            None,
            camera_position_uniform
                .add(ray_dir.mul(&t_start))
                .add(step_vector.mul(dither_offset)),
        );

        let accumulation = to_var(None, float(0.0));

        let fog_loop = loop_n("i", steps.clone(), |_| {
            let (mut body, density) = sample_cloud_density(&position_ray);
            body.push(accumulation.add_assign(density.mul(&step_size).mul(&fog_density)));
            body.push(position_ray.add_assign(&step_vector));
            body
        });

        // Beer-Lambert transmittance: 1 - exp(-accumulation)
        let cloud_fog = float(1.0).sub(exp(accumulation.negate()));

        // Linear range fog based on distance from camera
        let range_fog = surface_dist
            .sub(&range_fog_near)
            .div(range_fog_far.sub(&range_fog_near).max(0.001))
            .clamp(0.0, 1.0);

        // Seamlessly blend volumetric cloud fog with distant range fog
        block(
            vec![position_ray.clone(), accumulation.clone(), fog_loop],
            cloud_fog.max(range_fog),
        )
    };

    // Low-Resolution Volumetric Fog Pass RTT

    let low_res_fog_pass = rtt_with_options(
        volumetric_fog_pass,
        RttOptions {
            texture_type: three_rs::TextureType::UnsignedByte,
            red_format: true,
            resolution_scale: RESOLUTION_SCALE,
        },
    );

    // Joint Bilateral Upsampling (JBU) Pass: Kopf et al. 2007
    // Reconstructs full-resolution fog from a low-resolution buffer using
    // high-resolution scene depth as a guide
    // https://johanneskopf.de/publications/jbu/

    let jbu_fog = {
        let low_res_texture = &low_res_fog_pass;
        let spatial_sig = &spatial_sigma;
        let depth_sens = &depth_sensitivity;

        let center_coord = screen_uv();

        // High-resolution guide: Full-resolution linear scene depth at the
        // output pixel
        let center_depth = get_view_position(
            center_coord.clone(),
            depth_texture_sample(&scene_depth, center_coord.clone()),
            camera_projection_matrix_inverse_uniform.clone(),
        )
        .z()
        .negate()
        .max(0.001);

        // Low-resolution texel footprint based on resolutionScale
        let low_res_texel = fwidth(center_coord.clone()).div(&resolution_scale);

        // Precomputed Gaussian factors
        let spatial_sigma_factor = float(-0.5).div(spatial_sig.mul(spatial_sig).max(0.01));
        let depth_sigma_factor = depth_sens.mul(depth_sens).mul(-0.5);

        let sum_color = to_var(None, float(0.0));
        let sum_weight = to_var(None, float(0.0));
        let mut statements = vec![sum_color.clone(), sum_weight.clone()];

        // 5x5 spatial support over the low-resolution grid
        for y in -2..=2 {
            for x in -2..=2 {
                let offset = vec2(f64::from(x), f64::from(y));
                let spatial_dist_sq = offset.x().mul(offset.x()).add(offset.y().mul(offset.y()));
                let spatial_weight = exp(spatial_dist_sq.mul(&spatial_sigma_factor));

                let sample_uv = center_coord.add(offset.mul(&low_res_texel));
                let sample_fog = low_res_texture.sample(sample_uv.clone());
                let sample_depth = get_view_position(
                    sample_uv.clone(),
                    depth_texture_sample(&scene_depth, sample_uv),
                    camera_projection_matrix_inverse_uniform.clone(),
                )
                .z()
                .negate()
                .max(0.001);

                // Range weight based on high-resolution depth similarity
                // (preserves geometric edges)
                let depth_diff = sample_depth.sub(&center_depth).div(center_depth.max(0.1));
                let range_weight = exp(depth_diff.mul(&depth_diff).mul(&depth_sigma_factor));

                let total_weight = spatial_weight.mul(range_weight);

                statements.push(sum_color.add_assign(sample_fog.mul(&total_weight)));
                statements.push(sum_weight.add_assign(total_weight));
            }
        }

        block(statements, sum_color.div(sum_weight.max(0.0001)))
    };

    // `updateFilterMode()` at its default, `'JBU'`.
    render_pipeline.output_node = Some(jbu_fog.mix(scene_color.xyz(), color(0xffffff)));

    // Controls

    let mut controls = OrbitControls::new(&mut camera.borrow_mut());
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 2.0;
    controls.max_distance = 20.0;
    controls.max_polar_angle = PI / 2.0;
    controls.target.set(0.0, 1.0, 0.0);
    controls.enable_damping = true;
    let _ = controls.update(&mut camera.borrow_mut(), None);

    App {
        renderer,
        scene,
        camera,
        controls,
        scene_pass,
        low_res_fog_pass,
        render_pipeline,
        timer,
        cloud_speed,
        cloud_time,
        camera_world_matrix,
        camera_projection_matrix_inverse,
        camera_position,
        scene_color,
        jbu_fog,
        blur_radius,
    }
}

/// The page's `updateFilterMode()`: `renderPipeline.outputNode =
/// selectedFog.mix( sceneColor.rgb, color( 0xffffff ) )`.
pub fn set_denoiser(app: &mut App, denoiser: Denoiser) {
    let selected_fog = match denoiser {
        Denoiser::Jbu => app.jbu_fog.clone(),
        Denoiser::GaussianBlur => gaussian_blur(
            &app.low_res_fog_pass.texture(),
            Some(app.blur_radius.clone()),
            4,
            GaussianBlurOptions::default(),
        )
        .node()
        .x(),
        Denoiser::Disabled => app.low_res_fog_pass.sample(screen_uv()),
    };
    app.render_pipeline.output_node =
        Some(mix(app.scene_color.xyz(), color(0xffffff), selected_fog));
    // `renderPipeline.needsUpdate = true`: the pipeline rebuilds when the
    // output node's identity changes.
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    let delta = app.timer.get_delta();

    let time = app.cloud_time.get()[0] + delta * app.cloud_speed;
    app.cloud_time.set(vec![time]);

    let _ = app.controls.update(&mut app.camera.borrow_mut(), None);

    // The three camera uniforms read the camera as the scene pass will draw
    // it: three's uniforms hold `camera.matrixWorld`, `.projectionMatrixInverse`
    // and `.position` themselves, refreshed by that render's
    // `camera.updateMatrixWorld()`.
    {
        let mut camera = app.camera.borrow_mut();
        camera.update_matrix_world();
        let object = camera.node.borrow();
        app.camera_world_matrix.set(elements(&object.matrix_world));
        app.camera_position.set(vec![
            object.position.x,
            object.position.y,
            object.position.z,
        ]);
        drop(object);
        app.camera_projection_matrix_inverse
            .set(elements(&camera.projection_matrix_inverse));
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

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, std::cell::RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_postprocessing_fog.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
