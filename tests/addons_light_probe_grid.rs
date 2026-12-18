//! `LightProbeGrid`, its bake, `LightProbeGridNode` and `LightProbeGridHelper`
//! (TRS12; three.js r187 `examples/jsm/lighting/LightProbeGrid.js`). The
//! graded page is `webgpu_lightprobes` in `tests/e2e/main.rs`; these hold what
//! its one frame cannot show.
//!
//! The scene is two unlit, double-sided walls a unit either side of the
//! origin, red at `-x` and green at `+x`, on black. A probe's capture sees
//! them and nothing else.

use std::rc::Rc;

use three_rs::addons::helpers::LightProbeGridHelper;
use three_rs::addons::lighting::{BakeOptions, LightProbeGrid};
use three_rs::addons::lights::{LightProbeGenerator, SunLight};
use three_rs::lights::ShadowCamera;
use three_rs::materials::Side;
use three_rs::textures::TextureType;
use three_rs::{
    box_geometry, plane_geometry, AmbientLight, Color, CubeCamera, CubeRenderTarget,
    DirectionalLight, Error, Mesh, MeshBasicNodeMaterial, MeshStandardNodeMaterial, ObjectRef,
    PerspectiveCamera, Renderer, RendererParameters, Scene, Vector2, Vector3,
};

const SIZE: f64 = 64.0;

fn wall(color: u32, x: f64) -> ObjectRef {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(color);
    material.side = Side::Double;
    let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), material);
    {
        let mut object = mesh.borrow_mut();
        object.set_rotation(0.0, std::f64::consts::FRAC_PI_2, 0.0);
        object.position.x = x;
    }
    mesh
}

fn walls() -> Scene {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&wall(0xff0000, -1.0));
    scene.add(&wall(0x00ff00, 1.0));
    scene
}

fn renderer() -> Renderer {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(SIZE, SIZE);
    renderer
}

/// A floor lit by the grid alone: a black ambient light keeps the floor's
/// lighting model on whatever else is hidden. A lit material in a scene with no
/// light at all is drawn unlit, its own colour, in three as in the port
/// (`setupOutgoingLight()`), which is not what these tests measure.
fn lit_floor(scene: &Scene, y: f64) {
    let floor = Mesh::new(
        Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0),
    );
    {
        let mut object = floor.borrow_mut();
        object.set_rotation(-std::f64::consts::FRAC_PI_2, 0.0, 0.0);
        object.position.y = y;
    }
    scene.add(&floor);
    scene.add(&AmbientLight::new(Color::from_hex(0x000000), 0.0));
}

fn options() -> BakeOptions {
    BakeOptions {
        cubemap_size: 32,
        near: 0.05,
        far: 20.0,
        ..BakeOptions::default()
    }
}

/// The probe's coefficients against `LightProbeGenerator.fromCubeRenderTarget()`
/// over a half-float capture at the same point: the bake's own quadrature (a
/// Fibonacci sphere of bilinear taps) and the generator's (every texel by its
/// solid angle) integrate the same cube to the same nine coefficients, so the
/// bake's face table, its `x` negation and its basis signs are three's.
#[test]
fn a_probe_holds_the_coefficients_light_probe_generator_reads_off_the_same_cube() {
    let mut renderer = renderer();
    let mut scene = walls();

    // Zero size: every probe of the 2 x 2 x 2 grid sits at the origin.
    let grid = LightProbeGrid::new(0.0, 0.0, 0.0, Some(2), Some(2), Some(2));
    assert!(
        grid.probe_coefficients(&mut renderer, 0, 0, 0)
            .unwrap()
            .is_none(),
        "not baked yet"
    );
    let bake = BakeOptions {
        sample_count: 4096,
        ..options()
    };
    grid.bake(&mut renderer, &mut scene, &bake).unwrap();
    let probe = grid
        .probe_coefficients(&mut renderer, 1, 1, 1)
        .unwrap()
        .unwrap();

    let target = CubeRenderTarget::new(32, TextureType::HalfFloat).unwrap();
    let mut cube_camera = CubeCamera::new(0.05, 20.0, target);
    cube_camera.update(&mut renderer, &mut scene);
    let generated = LightProbeGenerator::from_cube_render_target(
        &mut renderer,
        &cube_camera.render_target.texture,
    )
    .unwrap();
    let generated = generated.borrow().light().unwrap().sh.coefficients;

    let scale = generated[0].x.abs().max(generated[0].y.abs());
    assert!(scale > 0.1, "the walls are in the capture: {generated:?}");
    for (k, (a, b)) in probe.iter().zip(generated.iter()).enumerate() {
        for (x, y) in [(a.x, b.x), (a.y, b.y), (a.z, b.z)] {
            assert!(
                (x - y).abs() < 0.03 * scale,
                "coefficient {k}: the bake's {a:?}, the generator's {b:?}"
            );
        }
    }
    // Red is at -x, green at +x: the x coefficient (index 3) says so.
    assert!(probe[3].x < -0.05 && probe[3].y > 0.05, "{probe:?}");
}

/// Every probe at the right place: the probe nearer the red wall holds more
/// red than green, and the one nearer the green wall the other way.
#[test]
fn each_probe_holds_the_light_around_it() {
    let mut renderer = renderer();
    let mut scene = walls();
    let grid = LightProbeGrid::new(1.6, 1.0, 1.0, Some(2), Some(2), Some(2));
    grid.bake(&mut renderer, &mut scene, &options()).unwrap();

    let p = grid.probe_position(0, 0, 0);
    assert!((p.x + 0.8).abs() < 1e-12 && (p.y + 0.5).abs() < 1e-12 && (p.z + 0.5).abs() < 1e-12);
    for iy in 0..2 {
        for iz in 0..2 {
            let left = grid
                .probe_coefficients(&mut renderer, 0, iy, iz)
                .unwrap()
                .unwrap()[0];
            let right = grid
                .probe_coefficients(&mut renderer, 1, iy, iz)
                .unwrap()
                .unwrap()[0];
            assert!(left.x > 2.0 * left.y, "the -x probe is red: {left:?}");
            assert!(right.y > 2.0 * right.x, "the +x probe is green: {right:?}");
        }
    }
}

/// A grid baked in two ranges (`start`, `count`, as a progressive bake would)
/// holds exactly the atlas the whole bake does, padding slices included.
#[test]
fn a_ranged_bake_is_the_whole_bake() {
    let mut renderer = renderer();
    let mut scene = walls();
    let whole = LightProbeGrid::new(1.6, 1.0, 1.0, Some(3), Some(2), Some(2));
    whole.bake(&mut renderer, &mut scene, &options()).unwrap();

    let ranged = LightProbeGrid::new(1.6, 1.0, 1.0, Some(3), Some(2), Some(2));
    let first = BakeOptions {
        count: Some(5),
        ..options()
    };
    ranged.bake(&mut renderer, &mut scene, &first).unwrap();
    let rest = BakeOptions {
        start: 5,
        ..options()
    };
    ranged.bake(&mut renderer, &mut scene, &rest).unwrap();

    for ix in 0..3 {
        for iy in 0..2 {
            for iz in 0..2 {
                assert_eq!(
                    whole.probe_coefficients(&mut renderer, ix, iy, iz).unwrap(),
                    ranged
                        .probe_coefficients(&mut renderer, ix, iy, iz)
                        .unwrap(),
                    "probe ( {ix}, {iy}, {iz} )"
                );
            }
        }
    }
}

/// Three's refusals, as `Error::LightProbeGrid` with three's messages.
#[test]
fn bake_refuses_what_three_refuses() {
    let mut renderer = renderer();
    let mut scene = walls();
    let grid = LightProbeGrid::new(1.0, 1.0, 1.0, Some(2), Some(2), Some(2));
    let reason = |result: Result<(), Error>| match result {
        Err(Error::LightProbeGrid { reason }) => reason,
        other => panic!("expected a refusal, got {other:?}"),
    };
    let past_the_end = BakeOptions {
        start: 6,
        count: Some(3),
        ..options()
    };
    assert_eq!(
        reason(grid.bake(&mut renderer, &mut scene, &past_the_end)),
        "Invalid probe range."
    );
    let ranged_bounces = BakeOptions {
        count: Some(4),
        bounces: 1,
        ..options()
    };
    assert_eq!(
        reason(grid.bake(&mut renderer, &mut scene, &ranged_bounces)),
        "For ranged baking, use pass instead of bounces."
    );
    let mid_pass = BakeOptions {
        start: 2,
        pass: 1,
        ..options()
    };
    assert_eq!(
        reason(grid.bake(&mut renderer, &mut scene, &mid_pass)),
        "Start each indirect pass at probe 0."
    );
    assert_eq!(
        Error::LightProbeGrid {
            reason: "Invalid probe range."
        }
        .to_string(),
        "THREE.LightProbeGrid: Invalid probe range."
    );
}

/// A white floor lit by nothing but the grid: black before the bake (no
/// atlas, the node adds nothing), and after it red on the side of the red
/// wall and green on the side of the green one — the read is by position.
/// Hidden, the grid adds nothing again; at intensity 2 it adds twice as much.
#[test]
fn the_grid_lights_a_material_by_where_it_is() {
    let mut renderer = renderer();
    let mut scene = walls();
    lit_floor(&scene, -0.4);

    let grid = LightProbeGrid::new(1.6, 1.0, 1.6, Some(3), Some(2), Some(3));
    scene.add(&grid.node);

    // Looking straight down at the floor.
    // Up is -z, so screen right is world +x.
    let mut camera = PerspectiveCamera::new(60.0, 1.0, 0.1, 10.0);
    {
        let mut node = camera.node.borrow_mut();
        node.position.set(0.0, 1.2, 0.0);
        node.up = three_rs::Vector3::new(0.0, 0.0, -1.0);
    }
    camera.look_at(&three_rs::Vector3::new(0.0, -0.4, 0.0));

    let mut frame = |renderer: &mut Renderer, scene: &Scene| {
        renderer.render(scene, &mut camera);
        let pixels = renderer.read_canvas_pixels().unwrap().2;
        let at = |x: f64, y: f64| {
            let i = ((y as usize) * SIZE as usize + x as usize) * 4;
            [pixels[i], pixels[i + 1], pixels[i + 2]]
        };
        let row = SIZE / 2.0;
        (at(SIZE * 0.3, row), at(SIZE * 0.7, row))
    };

    let (left, right) = frame(&mut renderer, &scene);
    assert_eq!((left, right), ([0, 0, 0], [0, 0, 0]), "no atlas, no light");

    grid.bake(&mut renderer, &mut scene, &options()).unwrap();
    let (left, right) = frame(&mut renderer, &scene);
    // World -x, the red wall's side, is on the left.
    assert!(left[0] > left[1] + 20, "the red side is red: {left:?}");
    assert!(
        right[1] > right[0] + 20,
        "the green side is green: {right:?}"
    );

    grid.node.borrow_mut().visible = false;
    let (left, right) = frame(&mut renderer, &scene);
    assert_eq!(
        (left, right),
        ([0, 0, 0], [0, 0, 0]),
        "a hidden grid adds nothing"
    );
    grid.node.borrow_mut().visible = true;

    let (single, _) = frame(&mut renderer, &scene);
    grid.node.borrow_mut().light_mut().unwrap().light.intensity = 2.0;
    let (double, _) = frame(&mut renderer, &scene);
    assert!(
        double[0] > single[0],
        "intensity scales the read: {single:?} {double:?}"
    );
}

/// The helper: one sphere a probe in one instanced draw, each shaded by its
/// own probe — the sphere by the red wall is red, the one by the green wall
/// green. Before any bake it draws black spheres.
#[test]
fn the_helper_shades_each_sphere_by_its_probe() {
    let mut renderer = renderer();
    let mut scene = walls();
    let grid = LightProbeGrid::new(1.2, 0.0, 0.0, Some(2), Some(1), Some(1));
    grid.bake(&mut renderer, &mut scene, &options()).unwrap();

    let helper = LightProbeGridHelper::new(&grid, 0.3);
    scene.add(&helper.node);

    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 2.2);
    renderer.render(&scene, &mut camera);
    renderer.render(&scene, &mut camera);
    let pixels = renderer.read_canvas_pixels().unwrap().2;
    let probe_pixel = |x: f64| {
        let world_to_px = SIZE / 2.0 / (2.2 * (25f64).to_radians().tan());
        let px = (SIZE / 2.0 + x * world_to_px) as usize;
        let i = (SIZE as usize / 2 * SIZE as usize + px) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    };
    let left = probe_pixel(-0.6);
    let right = probe_pixel(0.6);
    assert!(left[0] > left[1] + 20, "the -x sphere is red: {left:?}");
    assert!(
        right[1] > right[0] + 20,
        "the +x sphere is green: {right:?}"
    );
    let info = renderer.info();
    // The two walls and the helper's one instanced draw.
    assert!(info.render.calls >= 3, "{info:?}");
}

/// One indirect bounce (`bounces: 1`) lights the capture with the first pass:
/// a white floor between the walls, lit only by the grid, sends some of that
/// light back, so every probe's band 0 grows.
#[test]
fn a_bounce_adds_the_grid_s_own_light() {
    let mut renderer = renderer();
    let mut scene = walls();
    lit_floor(&scene, -0.6);

    let direct = LightProbeGrid::new(1.6, 0.8, 1.0, Some(2), Some(2), Some(2));
    direct.bake(&mut renderer, &mut scene, &options()).unwrap();
    let bounced = LightProbeGrid::new(1.6, 0.8, 1.0, Some(2), Some(2), Some(2));
    let one_bounce = BakeOptions {
        bounces: 1,
        ..options()
    };
    bounced
        .bake(&mut renderer, &mut scene, &one_bounce)
        .unwrap();

    let d = direct
        .probe_coefficients(&mut renderer, 0, 0, 0)
        .unwrap()
        .unwrap()[0];
    let b = bounced
        .probe_coefficients(&mut renderer, 0, 0, 0)
        .unwrap()
        .unwrap()[0];
    assert!(
        b.x > d.x + 1e-3,
        "the bounce adds red: direct {d:?}, bounced {b:?}"
    );
    // The bounce grid is a bake-time light only.
    assert_eq!(
        scene
            .children()
            .iter()
            .filter(|c| c.borrow().object_type == "LightProbeGrid")
            .count(),
        0
    );
}

/// A lit floor under a shadow-casting box, lit by `light` alone.
fn sunlit_box(light: &ObjectRef) -> Scene {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    let floor = Mesh::new(
        Rc::new(plane_geometry(6.0, 6.0, 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0),
    );
    {
        let mut object = floor.borrow_mut();
        object.set_rotation(-std::f64::consts::FRAC_PI_2, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&floor);
    let caster = Mesh::new(
        Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0),
    );
    {
        let mut object = caster.borrow_mut();
        object.position.set(0.0, 1.5, 0.0);
        object.cast_shadow = true;
    }
    scene.add(&caster);
    scene.add(light);
    scene
}

/// `replaceSunLights()` / `restoreSunLights()` (`LightProbeGridUtils.js`): a
/// shadow-casting `SunLight` is baked as the `DirectionalLight` three fits to
/// the casters — their bounding sphere (here the box's, centred at
/// ( 0, 1.5, 0 ), radius √3 / 2, so `max( r, 1 )` makes it 1), `2 r` out along
/// the sun's direction, a `± r` square `0.5 r` to `3.5 r` deep, the sun's map
/// size — and is back, visible, with nothing left in the scene afterwards.
#[test]
fn a_sun_is_baked_as_the_directional_light_three_fits_to_the_casters() {
    let mut renderer = renderer();
    renderer.shadow_map_enabled = true;
    let bake = options();
    let sun_position = Vector3::new(1.0, 2.0, 0.5);

    let sun = SunLight::new(Color::from_hex(0xffffff), 2.0);
    {
        let mut object = sun.borrow_mut();
        object.position = sun_position;
        object.cast_shadow = true;
    }
    let mut scene = sunlit_box(&sun);
    let children = scene.children().len();
    let grid = LightProbeGrid::new(4.0, 0.5, 4.0, Some(3), Some(2), Some(3));
    grid.node.borrow_mut().position.y = 0.3;
    grid.bake(&mut renderer, &mut scene, &bake).unwrap();
    assert!(
        sun.borrow().visible,
        "restoreSunLights() shows the sun again"
    );
    assert_eq!(scene.children().len(), children, "the bake light is gone");

    // The same bake under the light three swaps in, placed by hand.
    let radius = ((3.0f64).sqrt() / 2.0).max(1.0);
    let center = Vector3::new(0.0, 1.5, 0.0);
    let mut direction = sun_position;
    direction.normalize();
    let fitted = DirectionalLight::new(Color::from_hex(0xffffff), 2.0);
    {
        let mut object = fitted.borrow_mut();
        let mut position = center;
        position.add_scaled_vector(&direction, radius * 2.0);
        object.position = position;
        object.cast_shadow = true;
        let light = object.light_mut().unwrap();
        let target = light.target.clone().unwrap();
        target.borrow_mut().position = center;
        target.update_matrix_world(false);
        let shadow = light.shadow.as_mut().unwrap();
        // `bakeLight.shadow.mapSize.copy( sunLight.shadow.mapSize )`: the
        // sun's 1024², not a DirectionalLight's 512².
        shadow.map_size = Vector2::new(1024.0, 1024.0);
        if let ShadowCamera::Orthographic(camera) = &mut shadow.camera {
            (camera.left, camera.right) = (-radius, radius);
            (camera.top, camera.bottom) = (radius, -radius);
            (camera.near, camera.far) = (radius * 0.5, radius * 3.5);
            camera.update_projection_matrix();
        }
    }
    let mut reference_scene = sunlit_box(&fitted);
    let reference = LightProbeGrid::new(4.0, 0.5, 4.0, Some(3), Some(2), Some(3));
    reference.node.borrow_mut().position.y = 0.3;
    reference
        .bake(&mut renderer, &mut reference_scene, &bake)
        .unwrap();

    let mut lit = 0.0f64;
    for ix in 0..3 {
        for iy in 0..2 {
            for iz in 0..3 {
                let a = grid
                    .probe_coefficients(&mut renderer, ix, iy, iz)
                    .unwrap()
                    .unwrap();
                let b = reference
                    .probe_coefficients(&mut renderer, ix, iy, iz)
                    .unwrap()
                    .unwrap();
                lit = lit.max(b[0].x);
                for (k, (a, b)) in a.iter().zip(b.iter()).enumerate() {
                    for (x, y) in [(a.x, b.x), (a.y, b.y), (a.z, b.z)] {
                        assert!(
                            (x - y).abs() <= 1e-3 * y.abs().max(1.0),
                            "probe ( {ix}, {iy}, {iz} ) coefficient {k}: \
                             the sun's {a:?}, the fitted light's {b:?}"
                        );
                    }
                }
            }
        }
    }
    assert!(lit > 0.1, "the sun lights the floor the probes see: {lit}");
}
