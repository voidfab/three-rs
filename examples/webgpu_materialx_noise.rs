//! Port of `three.js/examples/webgpu_materialx_noise.html`, calling the
//! three-rs API in the same order the page's `init()`, `createNoiseGrid()`
//! and `render()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and `Date.now()` and `time` are
//! pinned to 0.
//!
//! # What this page is
//!
//! A grid of 21 `MeshPhysicalNodeMaterial` spheres, three rows of seven, each
//! one coloured by a MaterialX noise as its `colorNode`: Perlin, cell, Worley
//! (both styles), fractal, the four `mx_unifiednoise` kinds, each in 2D over
//! `uv()` and in 3D over `normalWorld`, and a checkerboard hex-tiled by
//! `MaterialXHextile` ([`mx_hextile_coord`]), with a white `TextGeometry`
//! label under each. The Pisa HDR cube is the background and, PMREM-filtered,
//! the environment; a `PointLight` rides a small white sphere.
//!
//! Under the pinned clock every noise sits at its `time = 0` phase and the
//! light at `( 0, 40, 30 )`.
//!
//! The page wraps each 3D unified noise in `Fn( () => … )()`, which makes it a
//! WGSL function of its own; here the same node graph is inlined, which
//! computes the same values.
//!
//! `Math.random` is never called (`new Inspector()`'s five draws touch
//! nothing on the page).

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::materialx_hextile::{mx_hextile_compute_blend_weights, mx_hextile_coord};
use three_rs::addons::text_geometry::{text_geometry, TextGeometryOptions};
use three_rs::geometries::sphere_geometry;
use three_rs::loaders::{Font, FontLoader, HdrCubeTextureLoader};
use three_rs::materials::ToneMapping;
use three_rs::nodes::materialx::{
    mx_cell_noise_float, mx_fractal_noise_vec3, mx_modulo, mx_noise_vec3, mx_unifiednoise2d,
    mx_unifiednoise3d, mx_worley_noise_float_2d, mx_worley_noise_float_3d, UnifiedNoise,
};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    float, int, mix, normal_world, time, uv, vec2, vec2_join, vec3, vec3_join,
};
use three_rs::nodes::NodeRef;
use three_rs::objects::Background;
use three_rs::{
    BufferGeometry, Color, Group, Mesh, MeshBasicNodeMaterial, MeshPhysicalNodeMaterial, ObjectRef,
    PerspectiveCamera, PointLight, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `new OrbitControls( camera, renderer.domElement )`.
    pub controls: OrbitControls,
    pub environment: PmremEnvironment,
    /// The page's `particleLight`.
    pub particle_light: ObjectRef,
    /// The page's `group`.
    pub group: ObjectRef,
    /// The page's `spheres`.
    pub spheres: Vec<ObjectRef>,
}

/// One entry of the page's `noiseExamples`.
struct NoiseExample {
    label: [&'static str; 2],
    node: NodeRef,
}

/// The page's `checkerboard( color1, color2, uvtiling, uvoffset, texcoord )`.
fn checkerboard(
    color1: &NodeRef,
    color2: &NodeRef,
    uvtiling: &NodeRef,
    uvoffset: &NodeRef,
    texcoord: &NodeRef,
) -> NodeRef {
    let tiled_uv = texcoord.mul(uvtiling.clone()).sub(uvoffset.clone());
    let checker_mix = mx_modulo(tiled_uv.floor().dot(vec2(1.0, 1.0)), float(2.0));
    mix(color2.clone(), color1.clone(), checker_mix)
}

/// The page's `hextiledCheckerboard( texcoord, { … } )`, with the options
/// its one caller passes and the rest at their defaults.
fn hextiled_checkerboard(texcoord: NodeRef) -> NodeRef {
    let color1 = vec3(1.0, 1.0, 1.0);
    let color2 = vec3(0.0, 0.0, 0.0);
    let uvtiling = vec2(8.0, 8.0);
    let uvoffset = vec2(0.0, 0.0);
    let tiling = vec2(2.2, 2.2);
    let rotation = 0.25;
    let rotationrange = vec2(0.0, 360.0);
    let scale = 0.1;
    let scalerange = vec2(0.5, 2.0);
    let offset = 0.2;
    let offsetrange = vec2(0.0, 1.0);
    let falloff = 0.35;
    let falloffcontrast = 0.25;
    let lumacoeffs = vec3(0.2722287, 0.6740818, 0.0536895);

    let tile_data = mx_hextile_coord(
        texcoord.mul(tiling),
        rotation,
        rotationrange,
        scale,
        scalerange,
        offset,
        offsetrange,
    );
    let c: Vec<NodeRef> = tile_data
        .coords
        .iter()
        .map(|coord| checkerboard(&color1, &color2, &uvtiling, &uvoffset, coord))
        .collect();
    let luminance_weights = mix(
        vec3(1.0, 1.0, 1.0),
        vec3_join(vec![
            c[0].dot(lumacoeffs.clone()),
            c[1].dot(lumacoeffs.clone()),
            c[2].dot(lumacoeffs),
        ]),
        vec3(falloffcontrast, falloffcontrast, falloffcontrast),
    );
    let blend_weights =
        mx_hextile_compute_blend_weights(luminance_weights, tile_data.weights, falloff);
    blend_weights
        .element(0)
        .mul(c[0].clone())
        .add(blend_weights.element(1).mul(c[1].clone()))
        .add(blend_weights.element(2).mul(c[2].clone()))
}

fn noise_examples() -> Vec<NoiseExample> {
    let position_2d = uv()
        .mul(12.0)
        .add(vec2_join(vec![time().mul(0.35), time().mul(0.19)]));
    let position_3d = normal_world().mul(4.0).add(vec3_join(vec![
        time().mul(0.35),
        time().mul(0.19),
        time().mul(0.27),
    ]));
    let fractal_2d = vec3_join(vec![position_2d.x(), position_2d.y(), float(0.0)]).mul(0.35);
    let fractal_3d = position_3d.mul(0.35);
    let unified_offset_2d = vec2_join(vec![time().mul(0.35), time().mul(0.19)]);
    let unified_offset_3d = vec3_join(vec![time().mul(0.35), time().mul(0.19), time().mul(0.27)]);

    // `mx_unifiednoise2d( int( kind ), position2D, vec2( 1, 1 ),
    // unifiedOffset2D, … )`; `style` and `octaves` are the only arguments past
    // the offset any entry sets to other than its default.
    let unified_2d = |kind: i64, octaves: i32, style: i32| {
        let mut params = UnifiedNoise::new_2d(int(kind), position_2d.clone());
        params.freq = vec2(1.0, 1.0);
        params.offset = unified_offset_2d.clone();
        params.octaves = octaves.into();
        params.style = style.into();
        mx_unifiednoise2d(params)
    };
    let unified_3d = |kind: i64, octaves: i32, style: i32| {
        let mut params = UnifiedNoise::new_3d(int(kind), position_3d.clone());
        params.freq = vec3(1.0, 1.0, 1.0);
        params.offset = unified_offset_3d.clone();
        params.octaves = octaves.into();
        params.style = style.into();
        mx_unifiednoise3d(params)
    };
    // `textileTexcoord( .08, .04 )`.
    let textile_texcoord = uv()
        .mul(3.0)
        .add(vec2_join(vec![time().mul(0.08), time().mul(0.04)]));

    let p2 = || position_2d.clone();
    let p3 = || position_3d.clone();
    vec![
        NoiseExample {
            label: ["Noise", "2D"],
            node: mx_noise_vec3(p2(), 1.0, 0.0),
        },
        NoiseExample {
            label: ["Noise", "3D"],
            node: mx_noise_vec3(p3(), 1.0, 0.0),
        },
        NoiseExample {
            label: ["Cellnoise", "2D"],
            node: mx_cell_noise_float(p2()),
        },
        NoiseExample {
            label: ["Cellnoise", "3D"],
            node: mx_cell_noise_float(p3()),
        },
        NoiseExample {
            label: ["Worley", "2D style 0"],
            node: mx_worley_noise_float_2d(p2(), 1.0, 0),
        },
        NoiseExample {
            label: ["Worley", "3D style 0"],
            node: mx_worley_noise_float_3d(p3(), 1.0, 0),
        },
        NoiseExample {
            label: ["Worley", "2D style 1"],
            node: mx_worley_noise_float_2d(p2(), 1.0, 1),
        },
        NoiseExample {
            label: ["Worley", "3D style 1"],
            node: mx_worley_noise_float_3d(p3(), 1.0, 1),
        },
        NoiseExample {
            label: ["Fractal", "2D"],
            node: mx_fractal_noise_vec3(fractal_2d, 3, 2.0, 0.5, 1.0),
        },
        NoiseExample {
            label: ["Fractal", "3D"],
            node: mx_fractal_noise_vec3(fractal_3d, 3, 2.0, 0.5, 1.0),
        },
        NoiseExample {
            label: ["Unified Perlin", "2D"],
            node: unified_2d(0, 1, 0),
        },
        NoiseExample {
            label: ["Unified Perlin", "3D"],
            node: unified_3d(0, 1, 0),
        },
        NoiseExample {
            label: ["Unified Cell", "2D"],
            node: unified_2d(1, 1, 0),
        },
        NoiseExample {
            label: ["Unified Cell", "3D"],
            node: unified_3d(1, 1, 0),
        },
        NoiseExample {
            label: ["Unified Worley", "2D style 0"],
            node: unified_2d(2, 1, 0),
        },
        NoiseExample {
            label: ["Unified Worley", "3D style 0"],
            node: unified_3d(2, 1, 0),
        },
        NoiseExample {
            label: ["Unified Worley", "2D style 1"],
            node: unified_2d(2, 1, 1),
        },
        NoiseExample {
            label: ["Unified Worley", "3D style 1"],
            node: unified_3d(2, 1, 1),
        },
        NoiseExample {
            label: ["Unified Fractal", "2D"],
            node: unified_2d(3, 3, 0),
        },
        NoiseExample {
            label: ["Unified Fractal", "3D"],
            node: unified_3d(3, 3, 0),
        },
        NoiseExample {
            label: ["Hex Tiled", "checkerboard"],
            node: hextiled_checkerboard(textile_texcoord),
        },
    ]
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(27.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.z = 190.0;

    let mut scene = Scene::new();

    let group = Group::new();
    scene.add(&group);

    // `renderer = new THREE.WebGPURenderer( { antialias: true } )`. The page
    // builds it after the grid; here it is first, because the PMREM below
    // takes it.
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 1.25;

    // `await Promise.all( [ HDRCubeTextureLoader…loadAsync( … ),
    // FontLoader().loadAsync( … ) ] )`, synchronous here.
    let hdr_texture = HdrCubeTextureLoader::new()
        .set_path(examples_dir().join("textures/cube/pisaHDR/"))
        .load(["px.hdr", "nx.hdr", "py.hdr", "ny.hdr", "pz.hdr", "nz.hdr"])
        .unwrap();
    let font = FontLoader::new()
        .load(examples_dir().join("fonts/helvetiker_regular.typeface.json"))
        .unwrap();

    let geometry = Rc::new(sphere_geometry(5.0, 64, 32));
    let label_material = MeshBasicNodeMaterial {
        color: Color::from_hex(0xffffff),
        ..MeshBasicNodeMaterial::default()
    };

    let spheres = create_noise_grid(&group, noise_examples(), &geometry, &font, &label_material);

    // `scene.background = hdrTexture`: the raw HDR cube as the skybox.
    scene.background = Some(Background::CubeTexture(hdr_texture.clone()));
    // `scene.environment = hdrTexture`: the same cube, PMREM-filtered.
    let mut environment = PmremEnvironment::new(&hdr_texture);
    environment.update(&mut renderer).unwrap();
    scene.environment = Some(environment.handle());

    // LIGHTS

    let particle_light = Mesh::new(
        Rc::new(sphere_geometry(0.4, 8, 8)),
        MeshBasicNodeMaterial {
            color: Color::from_hex(0xffffff),
            ..MeshBasicNodeMaterial::default()
        },
    );
    scene.add(&particle_light);

    particle_light.add(&PointLight::new(Color::from_hex(0xffffff), 1000.0, 0.0));

    // EVENTS

    let mut controls = OrbitControls::new(&mut camera);
    // The renderer's canvas stands in for the element's `clientWidth` /
    // `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);

    App {
        renderer,
        scene,
        camera,
        controls,
        environment,
        particle_light,
        group,
        spheres,
    }
}

/// The page's `createNoiseGrid( noiseExamples, geometry, font,
/// labelMaterial )`. Every example builds, so none takes the page's red
/// `errorMaterial` or its "Failed" label line.
fn create_noise_grid(
    group: &ObjectRef,
    noise_examples: Vec<NoiseExample>,
    geometry: &Rc<BufferGeometry>,
    font: &Font,
    label_material: &MeshBasicNodeMaterial,
) -> Vec<ObjectRef> {
    let columns = 7;
    let spacing_x = 15.5;
    let spacing_y = 18.0;
    let rows = noise_examples.len().div_ceil(columns);
    let row_offset = (rows as f64 - 1.0) * spacing_y * 0.5;
    let column_offset = (columns as f64 - 1.0) * spacing_x * 0.5;

    let mut spheres = Vec::with_capacity(noise_examples.len());
    for (i, example) in noise_examples.into_iter().enumerate() {
        let column = i % columns;
        let row = i / columns;
        let x = column as f64 * spacing_x - column_offset;
        let y = row_offset - row as f64 * spacing_y;

        // `new THREE.MeshPhysicalNodeMaterial()`: white, roughness 1,
        // metalness 0.
        let material = MeshPhysicalNodeMaterial {
            color_node: Some(example.node),
            ..MeshPhysicalNodeMaterial::physical(Color::new(1.0, 1.0, 1.0), 1.0, 0.0)
        };

        let mesh = Mesh::new(geometry.clone(), material);
        mesh.borrow_mut().position.set(x, y, 0.0);
        group.add(&mesh);
        spheres.push(mesh);

        let label = create_label(&example.label, font, label_material);
        label.borrow_mut().position.set(x, y - 7.5, 0.0);
        group.add(&label);
    }
    spheres
}

/// The page's `createLabel( lines, font, material )`: one centred
/// `TextGeometry` per line, stacked `1.55` apart.
fn create_label(lines: &[&str], font: &Font, material: &MeshBasicNodeMaterial) -> ObjectRef {
    let label = Group::new();
    let line_height = 1.55;
    let start_y = (lines.len() as f64 - 1.0) * line_height * 0.5;

    for (i, line) in lines.iter().enumerate() {
        let mut parameters = TextGeometryOptions::new();
        parameters.size = 1.15;
        parameters.extrude.depth = 0.02;
        parameters.extrude.curve_segments = 2;
        let mut text_geometry = text_geometry(line, font, &parameters);

        let bounding_box = text_geometry
            .compute_bounding_box()
            .expect("a label has positions");
        let offset_x = -0.5 * (bounding_box.max.x - bounding_box.min.x);
        let offset_y = -0.5 * (bounding_box.max.y - bounding_box.min.y);
        text_geometry.translate(offset_x, offset_y, 0.0);

        let text_mesh = Mesh::new(Rc::new(text_geometry), material.clone());
        text_mesh.borrow_mut().position.y = start_y - i as f64 * line_height;
        label.add(&text_mesh);
    }

    label
}

/// The page's `render()`, its animation loop.
pub fn animate(app: &mut App) {
    // `Date.now() * 0.00025`.
    let timer = three_rs::utils::date_now_ms() * 0.00025;

    {
        let mut light = app.particle_light.borrow_mut();
        light.position.x = (timer * 7.0).sin() * 30.0;
        light.position.y = (timer * 5.0).cos() * 40.0;
        light.position.z = (timer * 3.0).cos() * 30.0;
    }

    for child in &app.spheres {
        let mut child = child.borrow_mut();
        let rotation = child.rotation;
        child.set_rotation(rotation.x, rotation.y + 0.005, rotation.z);
    }

    app.environment.update(&mut app.renderer).unwrap();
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

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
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
        .unwrap_or_else(|| "target/webgpu_materialx_noise.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
