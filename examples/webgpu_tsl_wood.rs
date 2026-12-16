//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_tsl_wood.html`, calling the three-rs API
//! in the same order the page's `init()`, `add_custom_wood()` and `render()`
//! do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` are 800 and
//! 500; the page sets its pixel ratio to 1 itself.
//!
//! # What this page is
//!
//! A board of procedural wood seen from above: `WoodNodeMaterial`'s ten
//! genera in columns and its four finishes (raw, matte, semigloss, gloss) in
//! rows, forty `RoundedBoxGeometry` blocks, plus a forty-first "custom" block
//! built from parameters rather than a preset. Black `TextGeometry` labels
//! (helvetiker) name the rows and columns. Under them a `CircleGeometry` disc
//! carries a `MeshBasicNodeMaterial` grid of dots and lines, antialiased by
//! `fwidth()` and faded out radially, transparent over the white background.
//! The only light is `san_giuseppe_bridge_2k.hdr` as the environment at
//! intensity 2; `NeutralToneMapping`.
//!
//! The page's `await`s (the font, the HDR, a `setTimeout( 0 )` after each
//! block) all settle before the harness's one frame; here the loads are
//! synchronous and come in the same order.
//!
//! # `Math.random()`
//!
//! Each block's `transformationMatrix` is a translation by `( - 0.1, 0,
//! Math.random() )`, so each block shows another cut of its wood. Three's
//! page draws them after `new Inspector()`'s five ([`INSPECTOR_RANDOM_DRAWS`];
//! `createParameters()` draws none): the blocks take draws 5 to 44 in loop
//! order (genus outer, finish inner) and the custom block draw 45. An
//! instrumented copy of the page logged every one (TRS23, the M2 Max).
//!
//! The Inspector and its "Parameters" GUI draw nothing into the frame and
//! are left out.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::text_geometry::{text_geometry, TextGeometryOptions};
use three_rs::addons::wood_node_material::{
    get_wood_preset, WoodNodeMaterial, WoodParams, FINISHES, WOOD_GENUSES,
};
use three_rs::geometries::{circle_geometry, rounded_box_geometry};
use three_rs::loaders::{Font, FontLoader, HdrLoader};
use three_rs::materials::ToneMapping;
use three_rs::math::Matrix4;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    abs, color, float, fract, fwidth, length, mix, position_world, smoothstep, vec4,
};
use three_rs::nodes::NodeRef;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    BufferGeometry, Color, Group, Mesh, MeshBasicNodeMaterial, MeshStandardNodeMaterial, ObjectRef,
    PerspectiveCamera, Renderer, RendererParameters, Scene, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( 1.0 ); // important for performance`.
pub const DPR: f64 = 1.0;

/// `Math.random()` draws `new Inspector()` makes before the first block's
/// (the same five `webgpu_sandbox` and `webgpu_mesh_batch` document).
pub const INSPECTOR_RANDOM_DRAWS: usize = 5;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub environment: PmremEnvironment,
    /// Every block's material, the custom one last, kept for a host that
    /// changes a wood after `init()` (the page's GUI edits the custom one).
    pub woods: Vec<WoodNodeMaterial>,
}

/// `getGridPosition( woodIndex, finishIndex )`.
fn get_grid_position(wood_index: f64, finish_index: f64) -> Vector3 {
    Vector3::new(
        0.0,
        (finish_index - FINISHES.len() as f64 / 2.0) * 1.0,
        (wood_index - WOOD_GENUSES.len() as f64 / 2.0 + 0.45) * 1.0,
    )
}

/// `createGridPlane()`'s `colorNode`: `gridXZ( 1.0, 0.03, 0.005 )` mixing a
/// clear white into a grey, times `radialGradient( 30.0, 20.0 )`.
pub fn grid_color_node() -> NodeRef {
    // const gridXZ = TSL.Fn( ( [ gridSize, dotWidth, lineWidth ] ) => { … } );
    let grid_xz = |grid_size: NodeRef, dot_width: NodeRef, line_width: NodeRef| {
        let coord = position_world().xz().div(grid_size);
        let grid = fract(coord.clone());

        // Screen-space derivative for automatic antialiasing
        let fw = fwidth(coord);
        let smoothing = fw.x().max(fw.y()).mul(float(0.5));

        // Create squares at cell centers
        let square_dist = abs(grid.x().sub(float(0.5))).max(abs(grid.y().sub(float(0.5))));
        let dots = smoothstep(
            dot_width.add(smoothing.clone()),
            dot_width.sub(smoothing.clone()),
            square_dist,
        );

        // Create grid lines
        let line_x = smoothstep(
            line_width.add(smoothing.clone()),
            line_width.sub(smoothing.clone()),
            abs(grid.x().sub(float(0.5))),
        );
        let line_z = smoothstep(
            line_width.add(smoothing.clone()),
            line_width.sub(smoothing),
            abs(grid.y().sub(float(0.5))),
        );
        let lines = line_x.max(line_z);

        dots.max(lines)
    };

    // const radialGradient = TSL.Fn( ( [ radius, falloff ] ) =>
    //     TSL.smoothstep( radius, radius.sub( falloff ), TSL.length( TSL.positionWorld ) ) );
    let radial_gradient = |radius: NodeRef, falloff: NodeRef| {
        smoothstep(
            radius.clone(),
            radius.sub(falloff),
            length(position_world()),
        )
    };

    let grid_pattern = grid_xz(float(1.0), float(0.03), float(0.005));
    let base_color = vec4(1.0, 1.0, 1.0, 0.0);
    let grid_color = vec4(0.5, 0.5, 0.5, 1.0);

    // `gridPattern.mix( baseColor, gridColor )` is `mix( baseColor,
    // gridColor, gridPattern )` (`mixElement`).
    mix(base_color, grid_color, grid_pattern).mul(radial_gradient(float(30.0), float(20.0)))
}

/// `createGridPlane()`.
fn create_grid_plane() -> ObjectRef {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(grid_color_node());
    material.transparent = true;

    let plane = Mesh::new(Rc::new(circle_geometry(40.0, 32)), material);
    {
        let mut plane = plane.borrow_mut();
        plane.set_rotation(-PI / 2.0, 0.0, 0.0);
        plane.render_order = -1.0;
    }
    plane
}

/// `createLabel( text, font, material, position )`.
fn create_label(
    base: &ObjectRef,
    text: &str,
    font: &Font,
    material: &MeshStandardNodeMaterial,
    position: Vector3,
) {
    let mut parameters = TextGeometryOptions::new();
    parameters.size = 0.1;
    parameters.extrude.depth = 0.001;
    parameters.extrude.curve_segments = 12;
    parameters.extrude.bevel_enabled = false;
    let mut txt_geo: BufferGeometry = text_geometry(text, font, &parameters);

    // Half the extent, not the centre: three's offsets ignore `min`.
    let bb = txt_geo
        .compute_bounding_box()
        .expect("three-rs: a text geometry has positions");
    let offx = -0.5 * (bb.max.x - bb.min.x);
    let offy = -0.5 * (bb.max.y - bb.min.y);
    let offz = -0.5 * (bb.max.z - bb.min.z);
    txt_geo.translate(offx, offy, offz);

    let label = Group::new();
    let mesh = Mesh::new(Rc::new(txt_geo), material.clone());
    label.add(&mesh);

    // Apply default rotation for labels
    {
        let mut label = label.borrow_mut();
        label.rotate_y(-PI / 2.0);
        label.position = position;
    }
    base.add(&label);
}

/// The page's `init()` and `add_custom_wood()`, with the harness's
/// `Math.random`.
pub fn init() -> App {
    init_with_random(&mut DeterministicRandom::new())
}

/// [`init`] reading `Math.random()` from `random`, so a host other than the
/// harness can draw other cuts.
pub fn init_with_random(random: &mut DeterministicRandom) -> App {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0xffffff));

    let mut camera = PerspectiveCamera::new(75.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 1000.0);
    camera.node.borrow_mut().position.set(-0.1, 5.0, 0.548);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 1.0;
    // `renderer.inspector = new Inspector()`.
    random.skip(INSPECTOR_RANDOM_DRAWS);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 0.0, 0.548);

    // font = await new FontLoader().loadAsync( './fonts/helvetiker_regular.typeface.json' );
    let font = FontLoader::new()
        .load(examples_dir().join("fonts/helvetiker_regular.typeface.json"))
        .expect("helvetiker_regular.typeface.json");

    // Create shared block geometry
    let block_geometry = Rc::new(rounded_box_geometry(0.125, 0.9, 0.9, 10, 0.02));

    let base = Group::new();
    {
        let mut base = base.borrow_mut();
        base.set_rotation(0.0, 0.0, -PI / 2.0);
        base.position.set(0.0, 0.0, 0.548);
    }
    scene.add(&base);

    // const text_mat = new THREE.MeshStandardMaterial();
    // text_mat.colorNode = TSL.color( '#000000' );
    let mut text_mat = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    text_mat.color_node = Some(color(0x000000));

    // Create finish labels (using negative wood index for left column)
    for (y, finish) in FINISHES.iter().enumerate() {
        create_label(
            &base,
            finish,
            &font,
            &text_mat,
            get_grid_position(-1.0, y as f64),
        );
    }

    // Create and add the grid plane
    scene.add(&create_grid_plane());

    // await new HDRLoader().setPath( 'textures/equirectangular/' )
    //     .loadAsync( 'san_giuseppe_bridge_2k.hdr' ) …
    let texture = HdrLoader::new()
        .load(examples_dir().join("textures/equirectangular/san_giuseppe_bridge_2k.hdr"))
        .expect("san_giuseppe_bridge_2k.hdr");
    // texture.mapping = THREE.EquirectangularReflectionMapping;
    // scene.environment = texture; scene.environmentIntensity = 2;
    let environment = PmremEnvironment::from_equirectangular(&texture);
    scene.environment = Some(environment.handle());
    scene.environment_intensity = 2.0;

    // Create wood labels (using negative finish index for top row)
    for (x, genus) in WOOD_GENUSES.iter().enumerate() {
        create_label(
            &base,
            genus,
            &font,
            &text_mat,
            get_grid_position(x as f64, -1.0),
        );
    }

    // Create wood blocks
    let mut woods = Vec::new();
    for (x, genus) in WOOD_GENUSES.iter().enumerate() {
        for (y, finish) in FINISHES.iter().enumerate() {
            let wood = WoodNodeMaterial::from_preset(genus, finish);
            let cube = Mesh::new(block_geometry.clone(), wood.material.clone());

            cube.borrow_mut().position = get_grid_position(x as f64, y as f64);
            let mut m = Matrix4::identity();
            m.set_position(-0.1, 0.0, random.next());
            wood.set_transformation_matrix(&m);
            base.add(&cube);
            woods.push(wood);
        }
    }

    add_custom_wood(&base, &font, &text_mat, &block_geometry, random, &mut woods);

    App {
        renderer,
        scene,
        camera,
        controls,
        environment,
        woods,
    }
}

/// The page's `add_custom_wood( text_mat )`.
fn add_custom_wood(
    base: &ObjectRef,
    font: &Font,
    text_mat: &MeshStandardNodeMaterial,
    block_geometry: &Rc<BufferGeometry>,
    random: &mut DeterministicRandom,
    woods: &mut Vec<WoodNodeMaterial>,
) {
    // Add "Custom" label (positioned at the end of the grid)
    create_label(
        base,
        "custom",
        font,
        text_mat,
        get_grid_position((WOOD_GENUSES.len() as f64 / 2.0 - 1.0).round(), 5.0),
    );

    // Create custom wood material with unique parameters, merged over
    // `GetWoodPreset( 'teak', 'raw' )` as the constructor does.
    let custom_material = WoodNodeMaterial::new(&WoodParams {
        center_size: 1.11,
        large_warp_scale: 0.32,
        large_grain_stretch: 0.24,
        small_warp_strength: 0.059,
        small_warp_scale: 2.0,
        fine_warp_strength: 0.006,
        fine_warp_scale: 32.8,
        ring_thickness: 1.0 / 34.0,
        ring_bias: 0.03,
        ring_size_variance: 0.03,
        ring_variance_scale: 4.4,
        bark_thickness: 0.3,
        splotch_scale: 0.2,
        splotch_intensity: 0.541,
        cell_scale: 910.0,
        cell_size: 0.1,
        dark_grain_color: Color::from_hex(0x0c0504),
        light_grain_color: Color::from_hex(0x926c50),
        clearcoat: 1.0,
        clearcoat_roughness: 0.2,
        ..get_wood_preset("teak", "raw")
    });

    // The page's `gui.add( … )` rows are left out (see the module docs).

    let cube = Mesh::new(block_geometry.clone(), custom_material.material.clone());

    let mut m = Matrix4::identity();
    m.set_position(-0.1, 0.0, random.next());
    custom_material.set_transformation_matrix(&m);
    cube.borrow_mut().position = get_grid_position((WOOD_GENUSES.len() as f64 / 2.0).round(), 5.0);

    base.add(&cube);
    woods.push(custom_material);
}

/// The page's `render()`: `controls.update()` then `renderer.render()`. The
/// environment's PMREM is filtered on its first use, inside the first render
/// (`PMREMNode.updateBefore()`).
pub fn animate(app: &mut App) {
    let _ = app.controls.update(&mut app.camera, None);

    app.environment.update(&mut app.renderer).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `resize` listener. The rung harness never calls this.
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
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_tsl_wood.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
