//! Port of `three.js/examples/webgpu_shadowmap_csm.html`, calling the
//! three-rs API in the same order the page's `init()` and `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js. The page
//! and its `CSMShadowNode` are by StrandedKitty
//! (<https://github.com/strandedkitty/three-csm>).
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` are 800 and
//! 500; the page never sets a pixel ratio. `renderer.inspector = new
//! Inspector()` comes before the columns and draws five times from the
//! harness's seeded `Math.random()` ([`INSPECTOR_RANDOM_DRAWS`]), so the
//! columns' heights start at the sixth draw.
//!
//! # What this page is
//!
//! Two rows of forty boxes, cyan and pink, stretched to random heights along
//! a 10 000-unit floor, under a white `DirectionalLight` whose shadow is a
//! [`CsmShadowNode`]: four cascades split by the practical scheme out to a
//! `maxFar` of 1000, each a 2048² map fitted to its slice of the view and
//! snapped to its texels, the receivers picking a cascade by their linear
//! view depth. A navy directional light from the same side and a white
//! ambient light fill the rest; the camera looks down the rows through
//! `OrbitControls`.
//!
//! # Left out
//!
//! The inspector and its GUI draw nothing into the frame. The GUI's
//! orthographic camera (off), the light direction, margin and shadow-range
//! sliders (at their defaults) and the `CSMHelper` (added invisible, and
//! `update()`d every frame to no effect on the frame) are not ported.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::csm::{CsmData, CsmMode, CsmShadowNode, CsmShadowNodeRef};
use three_rs::core::ObjectRef;
use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::objects::Background;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    AmbientLight, Color, DirectionalLight, Mesh, MeshPhongNodeMaterial, PerspectiveCamera,
    Renderer, RendererParameters, Scene, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// The page never calls `renderer.setPixelRatio()`, so the canvas is at CSS
/// size.
pub const DPR: f64 = 1.0;

/// `Math.random()` draws `new Inspector()` makes — the same five
/// `webgpu_mesh_batch` documents, from the `List` constructors of the
/// inspector's tabs.
pub const INSPECTOR_RANDOM_DRAWS: usize = 5;

/// The page's `params`, at the values the graded frame renders with: the
/// ones `init()` reads. The rest (`orthographic: false`, `fade: false`,
/// `margin: 100`, `autoUpdateHelper: true`) only take effect through the GUI
/// (`margin` is not `CSMShadowNode`'s default margin, 200, until its slider
/// moves).
#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub shadows: bool,
    pub max_far: f64,
    pub mode: CsmMode,
    pub light_x: f64,
    pub light_y: f64,
    pub light_z: f64,
    pub shadow_near: f64,
    pub shadow_far: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            shadows: true,
            max_far: 1000.0,
            mode: CsmMode::Practical,
            light_x: -1.0,
            light_y: -1.0,
            light_z: -1.0,
            shadow_near: 1.0,
            shadow_far: 2000.0,
        }
    }
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// The page's `csm`.
    pub csm: CsmShadowNodeRef,
    /// The page's `csmDirectionalLight`, which the GUI's handlers (not
    /// ported) move and switch.
    #[allow(dead_code)]
    pub csm_directional_light: ObjectRef,
    #[allow(dead_code)] // read by the GUI's handlers, which are not ported
    pub params: Params,
}

/// `new THREE.Vector3( lightX, lightY, lightZ ).normalize().multiplyScalar( - 200 )`.
fn light_position(params: &Params) -> Vector3 {
    let mut position = Vector3::new(params.light_x, params.light_y, params.light_z);
    position.normalize().multiply_scalar(-200.0);
    position
}

pub fn init() -> App {
    let params = Params::default();

    let mut scene = Scene::new();
    scene.background = Some(Background::Node(Color::from_hex(0x454e61).into()));
    let mut camera = PerspectiveCamera::new(70.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 5000.0);
    // `orthoCamera = new THREE.OrthographicCamera()` — only the GUI's
    // orthographic mode renders through it.

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    renderer.shadow_map_enabled = params.shadows;

    // `renderer.inspector = new Inspector()` — its `Math.random()` draws.
    let mut random = DeterministicRandom::new();
    random.skip(INSPECTOR_RANDOM_DRAWS);

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.max_polar_angle = PI / 2.0;
    camera.node.borrow_mut().position.set(60.0, 60.0, 0.0);
    controls.target = Vector3::new(-100.0, 10.0, 0.0);
    let _ = controls.update(&mut camera, None);

    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 1.5));

    let additional_directional_light = DirectionalLight::new(Color::from_hex(0x000020), 1.5);
    additional_directional_light.borrow_mut().position = light_position(&params);
    scene.add(&additional_directional_light);

    let csm_directional_light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);

    {
        let mut object = csm_directional_light.borrow_mut();
        object.cast_shadow = true;
        let shadow = object
            .light_mut()
            .expect("a light")
            .shadow
            .as_mut()
            .expect("a DirectionalLightShadow");
        shadow.map_size.x = 2048.0;
        shadow.map_size.y = 2048.0;
        shadow.camera.set_near(params.shadow_near);
        shadow.camera.set_far(params.shadow_far);
        shadow.camera.set_bounds(-1000.0, 1000.0, 1000.0, -1000.0);
    }

    let csm = CsmShadowNode::new(CsmData {
        cascades: 4,
        max_far: params.max_far,
        mode: params.mode,
        ..CsmData::default()
    });

    {
        let mut object = csm_directional_light.borrow_mut();
        object.position = light_position(&params);
        object
            .light_mut()
            .expect("a light")
            .shadow
            .as_mut()
            .expect("a DirectionalLightShadow")
            .csm = Some(csm.clone());
    }

    scene.add(&csm_directional_light);

    // `csmHelper = new CSMHelper( csm ); csmHelper.visible = false;` — not
    // ported; see the module comment.

    let floor_material = MeshPhongNodeMaterial::phong(Color::from_hex(0x252a34));

    let floor = Mesh::new(
        Rc::new(plane_geometry(10000.0, 10000.0, 8, 8)),
        floor_material,
    );
    {
        let mut object = floor.borrow_mut();
        object.set_rotation(-PI / 2.0, 0.0, 0.0);
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&floor);

    let material1 = MeshPhongNodeMaterial::phong(Color::from_hex(0x08d9d6));

    let material2 = MeshPhongNodeMaterial::phong(Color::from_hex(0xff2e63));

    let geometry = Rc::new(box_geometry(10.0, 10.0, 10.0, 1, 1, 1));

    for i in 0..40 {
        let (first, second) = if i % 2 == 0 {
            (&material1, &material2)
        } else {
            (&material2, &material1)
        };

        let cube1 = Mesh::new(geometry.clone(), first.clone());
        {
            let mut object = cube1.borrow_mut();
            object.cast_shadow = true;
            object.receive_shadow = true;
        }
        scene.add(&cube1);
        {
            let mut object = cube1.borrow_mut();
            object.position.set(-f64::from(i) * 25.0, 20.0, 30.0);
            object.scale.y = random.next() * 2.0 + 6.0;
        }

        let cube2 = Mesh::new(geometry.clone(), second.clone());
        {
            let mut object = cube2.borrow_mut();
            object.cast_shadow = true;
            object.receive_shadow = true;
        }
        scene.add(&cube2);
        {
            let mut object = cube2.borrow_mut();
            object.position.set(-f64::from(i) * 25.0, 20.0, -30.0);
            object.scale.y = random.next() * 2.0 + 6.0;
        }
    }

    App {
        renderer,
        scene,
        camera,
        controls,
        csm,
        csm_directional_light,
        params,
    }
}

/// The page's `animate()`: `camera.updateMatrixWorld()`,
/// `controls.update()`, then (not orthographic) `renderer.render( scene,
/// camera )`; the helper's `update()` changes nothing drawn.
pub fn animate(app: &mut App) {
    app.camera.update_matrix_world();
    let _ = app.controls.update(&mut app.camera, None);
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's resize handler: the camera's aspect, `csm.updateFrustums()`
/// against the new projection, the renderer's size.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.csm.borrow_mut().set_camera(&app.camera);

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once (see `webgpu_shadowmap`'s).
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
        .unwrap_or_else(|| "target/webgpu_shadowmap_csm.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
