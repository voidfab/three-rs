//! Port of `three.js/examples/webgpu_instancing_morph.html`, calling the
//! three-rs API in the same order the page's `init()` and `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! A herd of 1024 horses on a green plain under a [`SunLight`] with
//! cascaded shadows, a sky-blue [`HemisphereLight`] and a fog that fades
//! the far plain into the sky colour. The horses are one [`InstancedMesh`]
//! of `Horse.glb`'s geometry (fifteen position morph targets, a galloping
//! clip of 1.5 s) in a flat-shaded `MeshStandardNodeMaterial`, each with
//! its own HSL colour and its own place in the gallop: every frame the page
//! sets the mixer to `time + timeOffsets[ i ]` and copies the horse's
//! `morphTargetInfluences` into row `i` of the mesh's morph texture
//! (`setMorphAt()`), which `morphReference()` reads per instance in the
//! vertex stage, for the shadow as for the colour. The camera circles the
//! herd (`sin( time / 10 )`) and bobs (`cos( time / 5 )`).
//!
//! # The graded frame
//!
//! The clock is pinned, so `timer.getElapsed()` is 0: the camera is at
//! `( 0, 2500, 3000 )` looking at the origin and each horse is at its own
//! `timeOffsets[ i ]` into the gallop.
//!
//! # `Math.random`
//!
//! The 1024 `timeOffsets` are the first 1024 `DeterministicRandom` draws:
//! the page draws them at module load, before `init()`. `new Inspector()`
//! draws five next ([`INSPECTOR_DRAWS`], as in
//! `webgpu_tsl_compute_attractors_particles`), in `init()`, ahead of the
//! glTF's callback; the callback then draws two per horse, x outer and y
//! inner: the jitter of its x, then its hue (`` `hsl(${ Math.random() *
//! 360 }, 50%, 66%)` ``, which `Color.setStyle()` parses back to the same
//! number and divides by 360). The inspector and its panel draw nothing
//! into the frame and are left out.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::lights::SunLight;
use three_rs::animation::AnimationMixer;
use three_rs::loaders::GltfLoader;
use three_rs::math::ColorSpace;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    plane_geometry, Background, Color, Fog, HemisphereLight, InstancedMesh, Mesh,
    MeshStandardNodeMaterial, ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene,
    Timer, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const offset = 5000`.
const OFFSET: f64 = 5000.0;
/// The herd: 32 × 32.
const COUNT: usize = 1024;

/// `Math.random()` draws `new Inspector()` makes before the glTF's callback
/// does its own.
pub const INSPECTOR_DRAWS: usize = 5;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's module-level `timer`.
    pub timer: Timer,
    /// The page's `mixer`, on the glTF's scene.
    pub mixer: AnimationMixer,
    /// The page's `mesh`: the instanced herd.
    pub mesh: ObjectRef,
    /// The page's `dummy`: the glTF's horse, never added to the scene. The
    /// mixer poses it; `setMorphAt()` copies its influences.
    pub dummy: ObjectRef,
    /// `timeOffsets`.
    pub time_offsets: Vec<f64>,
}

pub fn init() -> App {
    let three = three_rs::testing::three_js_dir();
    let mut random = DeterministicRandom::new();

    // `for ( let i = 0; i < 1024; i ++ ) timeOffsets[ i ] = Math.random() * 3;`
    // — a `Float32Array`, so each offset is rounded to f32.
    let time_offsets: Vec<f64> = (0..COUNT)
        .map(|_| f64::from((random.next() * 3.0) as f32))
        .collect();

    // `const timer = new THREE.Timer(); timer.connect( document );`
    let timer = Timer::new();

    let camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 100.0, 10000.0);

    let mut scene = Scene::new();

    scene.background = Some(Background::Color(Color::from_hex(0x99DDFF)));

    scene.fog = Some(Fog::new(Color::from_hex(0x99DDFF), 5000.0, 10000.0).into());

    //

    let light = SunLight::new(Color::from_hex(0xffffff), 1.0);
    {
        let mut object = light.borrow_mut();
        object.position.set(200.0, 1000.0, 50.0);
        object.cast_shadow = true;
        let light = object.light_mut().expect("the sun is a light");
        let shadow = light.shadow.as_mut().expect("a SunLightShadow");
        shadow.map_size.x = 2048.0;
        shadow.map_size.y = 2048.0;
        shadow.camera.set_far(10000.0);
    }
    scene.add(&light);

    let hemi = HemisphereLight::new(
        Color::from_hex(0x99DDFF),
        Color::from_hex(0x669933),
        1.0 / 3.0,
    );

    scene.add(&hemi);

    let ground = Mesh::new(
        Rc::new(plane_geometry(1000000.0, 1000000.0, 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0x669933), 1.0, 0.0),
    );
    {
        let mut object = ground.borrow_mut();
        object.set_rotation(-PI / 2.0, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&ground);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    SunLight::register_node();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    // `renderer.inspector = new Inspector()`: its draws, nothing else.
    random.skip(INSPECTOR_DRAWS);

    // `loader.load( 'models/gltf/Horse.glb', function ( glb ) { … } )` — the
    // callback runs before the harness's frame.
    let glb = GltfLoader::load(three.join("examples/models/gltf/Horse.glb"))
        .expect("three-rs: Horse.glb loads");

    let dummy = glb.scene.children()[0].clone();
    let geometry = dummy
        .borrow()
        .geometry()
        .expect("the horse is a mesh")
        .clone();

    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    material.flat_shading = true;
    let mesh = InstancedMesh::new(geometry, material, COUNT);

    mesh.borrow_mut().cast_shadow = true;

    let mut i = 0;
    for x in 0..32 {
        for y in 0..32 {
            let jitter = 200.0 * random.next();
            {
                let mut horse = dummy.borrow_mut();
                horse.position.set(
                    OFFSET - 300.0 * f64::from(x) + jitter,
                    0.0,
                    OFFSET - 300.0 * f64::from(y),
                );

                horse.update_matrix();
            }

            let matrix = dummy.borrow().matrix;
            mesh.borrow_mut().set_matrix_at(i, &matrix);

            // `new THREE.Color( `hsl(${ Math.random() * 360 }, 50%, 66%)` )`:
            // `setStyle()` parses the hue back and divides it by 360.
            let hue = random.next() * 360.0;
            let mut color = Color::new(1.0, 1.0, 1.0);
            color.set_hsl(hue / 360.0, 50.0 / 100.0, 66.0 / 100.0, ColorSpace::Srgb);
            mesh.borrow_mut().set_color_at(i, &color);

            i += 1;
        }
    }

    scene.add(&mesh);

    let mut mixer = AnimationMixer::new(Box::new(glb.scene_resolver()));

    let action = mixer.clip_action(&glb.animations[0], None, None);

    mixer.play(action);

    App {
        renderer,
        scene,
        camera,
        timer,
        mixer,
        mesh,
        dummy,
        time_offsets,
    }
}

/// The page's `animate()`: the camera's circle, each horse's gallop copied
/// into its row of the morph texture, then `renderer.render()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    let time = app.timer.get_elapsed();

    let r = 3000.0;
    app.camera.node.borrow_mut().position.set(
        (time / 10.0).sin() * r,
        1500.0 + 1000.0 * (time / 5.0).cos(),
        (time / 10.0).cos() * r,
    );
    app.camera.look_at(&Vector3::new(0.0, 0.0, 0.0));

    for (i, offset) in app.time_offsets.iter().enumerate() {
        app.mixer.set_time(time + offset);

        let dummy = app.dummy.borrow();
        app.mesh.borrow_mut().set_morph_at(i, &dummy);
    }

    if let Some(texture) = app.mesh.borrow().morph_texture() {
        texture.set_needs_update();
    }

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's orbit controls, for a host that has a pointer. `None`: the
/// page has no controls; its camera circles on its own.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The orbit controls and the camera at once. `None`, as [`controls`].
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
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
        .unwrap_or_else(|| "target/webgpu_instancing_morph.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
