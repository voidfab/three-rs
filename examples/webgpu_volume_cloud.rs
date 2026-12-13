//! Port of `three.js/examples/webgpu_volume_cloud.html`, calling the three-rs
//! API in the same order the page's `init()` does.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A cloud: a 128³ `Data3DTexture` of `ImprovedNoise` falling off from the
//! centre, raymarched inside a unit box drawn `BackSide` and composited front
//! to back (each step adds its colour by the alpha still left, and the march
//! stops at 0.95), lit by the volume's own gradient along a fixed axis and
//! tinted by `baseColor`, in front of a sky sphere whose map is a 1x32 canvas
//! gradient. No `Math.random` is drawn — `ImprovedNoise` has a fixed
//! permutation table — and the inspector's sliders only change uniforms the
//! port holds at their defaults.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::improved_noise::ImprovedNoise;
use three_rs::addons::raymarching::raymarching_box;
use three_rs::geometries::sphere_geometry;
use three_rs::materials::Side;
use three_rs::nodes::tsl::{
    break_loop, float, if_then, smoothstep, texture_3d, to_var, uniform_value, vec3, vec4,
    vec4_join, Texture3DNode,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::Texture;
use three_rs::{
    box_geometry, Color, ColorSpace, Data3DTexture, Mesh, MeshBasicNodeMaterial, MinFilter,
    PerspectiveCamera, Renderer, RendererParameters, Scene, TextureFilter,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `const size = 128;`
pub const SIZE: u32 = 128;

/// The sky's canvas: 1x32, `createLinearGradient( 0, 0, 0, 32 )` with stops
/// `#014a84` at 0, `#0561a0` at 0.5 and `#437ab6` at 1, filled over the whole
/// canvas. Each row is the gradient at its centre, `( y + 0.5 ) / 32`, in
/// 8-bit sRGB, top row first; `Texture`'s `flipY` (true, as on a
/// `CanvasTexture`) turns it on upload.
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

/// The page's volume, x fastest: `( 128 + 128 * perlin.noise( x * scale / 1.5,
/// y * scale, z * scale / 1.5 ) ) * d * d` with `d` one less the texel's
/// distance from the centre over `size`, stored by ECMAScript's `ToUint8`
/// (truncate toward zero, then modulo 256).
pub fn volume_data() -> Vec<u8> {
    let size = SIZE as usize;
    let s = f64::from(SIZE);
    let scale = 0.05;
    let perlin = ImprovedNoise::new();
    let mut data = Vec::with_capacity(size * size * size);
    for z in 0..size {
        for y in 0..size {
            for x in 0..size {
                let (x, y, z) = (x as f64, y as f64, z as f64);
                // `vector.set( x, y, z ).subScalar( size / 2 ).divideScalar( size ).length()`:
                // `divideScalar` multiplies by `1 / size`, exact for 128.
                let inv = 1.0 / s;
                let (vx, vy, vz) = (
                    (x - s / 2.0) * inv,
                    (y - s / 2.0) * inv,
                    (z - s / 2.0) * inv,
                );
                let d = 1.0 - (vx * vx + vy * vy + vz * vz).sqrt();
                let n = perlin.noise(x * scale / 1.5, y * scale, z * scale / 1.5);
                let v = ((128.0 + 128.0 * n) * d * d).trunc() as i64;
                data.push(v.rem_euclid(256) as u8);
            }
        }
    }
    data
}

/// `new THREE.Data3DTexture( data, size, size, size )`, `RedFormat`,
/// `LinearFilter` both ways.
pub fn volume_texture() -> Data3DTexture {
    let texture = Data3DTexture::new(
        volume_data(),
        SIZE,
        SIZE,
        SIZE,
        wgpu::TextureFormat::R8Unorm,
    );
    texture.set_min_filter(MinFilter::Linear);
    texture.set_mag_filter(TextureFilter::Linear);
    // `unpackAlignment = 1` is a WebGL row-alignment hint; WebGPU's
    // `writeTexture` takes the tight `bytesPerRow` it is given.
    texture.set_needs_update();
    texture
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
        // `shading.mul( 3.0 ).add( positionRay.x.add( positionRay.y ).mul( 0.25 ) ).add( 0.2 )`
        let col = shading
            .mul(3.0)
            .add(position_ray.x().add(position_ray.y()).mul(0.25))
            .add(0.2);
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
/// `webgpu_volume_perlin`.
pub fn material(texture: &Data3DTexture) -> MeshBasicNodeMaterial {
    // `uniform( new THREE.Color( 0x798aa0 ) )` and the four scalar uniforms.
    let base = Color::from_hex(0x798aa0);
    let base_color = uniform_value(Type::Vec3, vec![base.r, base.g, base.b]);
    let range = uniform_value(Type::F32, vec![0.1]);
    let threshold = uniform_value(Type::F32, vec![0.25]);
    let opacity = uniform_value(Type::F32, vec![0.25]);
    let steps = uniform_value(Type::F32, vec![100.0]);

    // `texture3D( texture, null, 0 )`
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
}

pub fn init() -> App {
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let scene = Scene::new();

    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 1.5);

    // `new OrbitControls( camera, renderer.domElement )` — its constructor's
    // `update()` looks the camera at the origin, which it already faces.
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

    let texture = volume_texture();

    // Material

    let mesh = Mesh::new(
        Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)),
        material(&texture),
    );
    scene.add(&mesh);

    App {
        renderer,
        scene,
        camera,
        controls,
        mesh,
    }
}

/// The page's `animate()`: `mesh.rotation.y = - performance.now() / 7500`,
/// then one render. Under the pinned clock the turn is 0 on the graded frame.
pub fn animate(app: &mut App) {
    {
        let mut object = app.mesh.borrow_mut();
        let rotation = object.rotation;
        object.set_rotation(rotation.x, -three_rs::utils::now_ms() / 7500.0, rotation.z);
    }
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
        .unwrap_or_else(|| "target/webgpu_volume_cloud.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
