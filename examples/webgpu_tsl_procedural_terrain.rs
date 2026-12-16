//! Port of `three.js/examples/webgpu_tsl_procedural_terrain.html`, calling
//! the three-rs API in the same order the page's `init()` and `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! A 10 x 10 plane of 500 x 500 segments whose `positionNode` lifts each
//! vertex by a warped, three-octave MaterialX Perlin elevation
//! (`mx_noise_float`, the octaves a `Loop` of `type: 'float'` from 1 to the
//! `noiseIterations` uniform inclusive), and builds the normal from two more
//! elevations a `normalLookUpShift` away — written into a `varying` the
//! fragment reads for `normalNode` and for the colour: sand below the water
//! line, grass above, rock where the slope is steep and noisy snow on top.
//! The plane has neither `uv` nor `normal` (`deleteAttribute`). Under it a
//! transmissive `MeshPhysicalMaterial` water plane (`transmission` 1,
//! `roughness` 0.5, `ior` 1.333) at `y = -0.1`, one shadow-casting
//! `DirectionalLight` (a 16 x 16-unit shadow camera, 1024², `normalBias`
//! 0.05) whose depth pass draws the terrain through the same `positionNode`,
//! and `pedestrian_overpass_1k.hdr` as both the environment and the
//! background, blurred by 0.5, under ACES.
//!
//! The HDR is `hdrLoader.load( url, callback )`, not awaited; three's
//! reference was taken once it had loaded (its background is the blurred
//! HDR, not `0x201919`), so the port loads it before the first frame and
//! keeps the page's order otherwise.
//!
//! `new Inspector()` draws from `Math.random`, but nothing in this page reads
//! the sequence afterwards, so there is no `skip_random_draws` here. The
//! Inspector's parameter panel is not wired.
//!
//! # The drag
//!
//! The page drags the terrain by moving the `offset` uniform: an invisible
//! plane is raycast under the pointer, and while the pointer is down the
//! hit's movement is subtracted from `offset`. [`pointer_move`],
//! [`pointer_down`] and [`pointer_up`] are its three listeners, for a host
//! with a pointer; `animate()` runs `drag.update()` as the page does. The
//! graded frame never presses the pointer, so `offset` stays `( 0, 0 )`.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::Raycaster;
use three_rs::loaders::HdrLoader;
use three_rs::materials::ToneMapping;
use three_rs::math::{Vector2, Vector3};
use three_rs::nodes::materialx::mx_noise_float;
use three_rs::nodes::node::FnDef;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    block, call, cross, dot, float, inline_fn, loop_options, position_local, sign, step, to_var,
    transform_normal_to_view, uniform_settable, uniform_value, varying_property, vec3, vec3_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::objects::Background;
use three_rs::{
    plane_geometry, Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, MeshPhysicalNodeMaterial,
    ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// The page's `drag` object.
pub struct Drag {
    /// `drag.screenCoords`, in normalised device coordinates.
    pub screen_coords: Vector2,
    /// `drag.prevWorldCoords`.
    pub prev_world_coords: Vector3,
    /// `drag.worldCoords`.
    pub world_coords: Vector3,
    /// `drag.raycaster`.
    pub raycaster: Raycaster,
    /// `drag.down`.
    pub down: bool,
    /// `drag.hover`: the pointer is over the terrain's plane (the page sets
    /// the cursor to `grab` then).
    pub hover: bool,
    /// `drag.object`: the invisible plane the pointer is raycast against.
    pub object: ObjectRef,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub environment: PmremEnvironment,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// The page's `drag`.
    pub drag: Drag,
    /// The `offset` uniform's value, `( x, y )`: what the drag moves.
    pub offset: SettableValue,
}

/// `uniform( color( hex ) )` — `color()` converts the sRGB literal to the
/// working (linear) colour space, as `Color::from_hex` does.
fn uniform_color(hex: u32) -> NodeRef {
    let c = Color::from_hex(hex);
    uniform_value(Type::Vec3, vec![c.r, c.g, c.b])
}

fn uniform_f32(v: f64) -> NodeRef {
    uniform_value(Type::F32, vec![v])
}

/// The page's terrain uniforms, in declaration order.
struct Terrain {
    noise_iterations: NodeRef,
    position_frequency: NodeRef,
    warp_frequency: NodeRef,
    warp_strength: NodeRef,
    strength: NodeRef,
    offset: NodeRef,
}

/// `const terrainElevation = Fn( ( [ position ] ) => { … } )` — no layout,
/// so it is inlined at each of its three call sites.
fn terrain_elevation(t: Rc<Terrain>) -> Rc<FnDef> {
    inline_fn(1, Type::F32, move |a| {
        let position = a[0].clone();

        //   const warpedPosition = position.add( offset ).toVar();
        //   warpedPosition.addAssign( mx_noise_float( warpedPosition.mul( positionFrequency )
        //       .mul( warpFrequency ), 1, 0 ).mul( warpStrength ) );
        let warped_position = to_var(None, position.add(t.offset.clone()));
        let warp = warped_position.add_assign(
            mx_noise_float(
                warped_position
                    .mul(t.position_frequency.clone())
                    .mul(t.warp_frequency.clone()),
                float(1.0),
                float(0.0),
            )
            .mul(t.warp_strength.clone()),
        );

        //   const elevation = float( 0 ).toVar();
        //   Loop( { type: 'float', start: float( 1 ), end: noiseIterations.toFloat(),
        //       condition: '<=' }, ( { i } ) => {
        //       const noiseInput = warpedPosition.mul( positionFrequency ).mul( i.mul( 2 ) )
        //           .add( i.mul( 987 ) );
        //       const noise = mx_noise_float( noiseInput, 1, 0 ).div( i.add( 1 ).mul( 2 ) );
        //       elevation.addAssign( noise );
        //   } );
        let elevation = to_var(None, float(0.0));
        let octaves = loop_options(
            "i",
            Type::F32,
            float(1.0),
            t.noise_iterations.to(Type::F32),
            "<=",
            |i| {
                let noise_input = warped_position
                    .mul(t.position_frequency.clone())
                    .mul(i.mul(float(2.0)))
                    .add(i.mul(float(987.0)));
                let noise = mx_noise_float(noise_input, float(1.0), float(0.0))
                    .div(i.add(float(1.0)).mul(float(2.0)));
                vec![elevation.add_assign(noise)]
            },
        );

        //   const elevationSign = sign( elevation );
        //   elevation.assign( elevation.abs().pow( 2 ).mul( elevationSign ).mul( strength ) );
        //   return elevation;
        let elevation_sign = sign(elevation.clone());
        let shaped = elevation.assign(
            elevation
                .abs()
                .pow(float(2.0))
                .mul(elevation_sign)
                .mul(t.strength.clone()),
        );

        block(
            vec![
                warped_position.clone(),
                warp,
                elevation.clone(),
                octaves,
                shaped,
            ],
            elevation,
        )
    })
}

/// The terrain's material, from `const material = new
/// THREE.MeshStandardNodeMaterial( … )` down to `material.colorNode`. The
/// second value is the `offset` uniform's handle.
pub fn terrain_material() -> (MeshBasicNodeMaterial, SettableValue) {
    //   const material = new THREE.MeshStandardNodeMaterial( {
    //       metalness: 0,
    //       roughness: 0.5,
    //       color: '#85d534'
    //   } );
    let mut material = MeshBasicNodeMaterial::standard(Color::from_hex(0x85d534), 0.5, 0.0);

    //   const noiseIterations = uniform( 3 );
    //   … const offset = uniform( vec2( 0, 0 ) );
    //   const normalLookUpShift = uniform( 0.01 );
    let (offset, offset_value) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);
    let terrain = Rc::new(Terrain {
        noise_iterations: uniform_f32(3.0),
        position_frequency: uniform_f32(0.175),
        warp_frequency: uniform_f32(6.0),
        warp_strength: uniform_f32(1.0),
        strength: uniform_f32(10.0),
        offset: offset.clone(),
    });
    let normal_look_up_shift = uniform_f32(0.01);
    let color_sand = uniform_color(0xffe894);
    let color_grass = uniform_color(0x85d534);
    let color_snow = uniform_color(0xffffff);
    let color_rock = uniform_color(0xbfbd8d);

    //   const vNormal = varying( vec3() );
    //   const vPosition = varying( vec3() );
    let v_normal = varying_property("vNormal", Type::Vec3, false);
    let v_position = varying_property("vPosition", Type::Vec3, false);

    let terrain_elevation = terrain_elevation(terrain);

    //   material.positionNode = Fn( () => { … return position; } )();
    material.position_node = Some({
        // neighbours positions
        //   const neighbourA = positionLocal.xyz.add( vec3( normalLookUpShift, 0.0, 0.0 ) ).toVar();
        //   const neighbourB = positionLocal.xyz.add( vec3( 0.0, 0.0, normalLookUpShift.negate() ) ).toVar();
        let neighbour_a = to_var(
            None,
            position_local().xyz().add(vec3_join(vec![
                normal_look_up_shift.clone(),
                float(0.0),
                float(0.0),
            ])),
        );
        let neighbour_b = to_var(
            None,
            position_local().xyz().add(vec3_join(vec![
                float(0.0),
                float(0.0),
                normal_look_up_shift.negate(),
            ])),
        );

        // elevations
        //   const position = positionLocal.xyz.toVar();
        //   const elevation = terrainElevation( positionLocal.xz );
        //   position.y.addAssign( elevation );
        let position = to_var(None, position_local().xyz());
        let elevation = call(&terrain_elevation, vec![position_local().xz()]);
        let lift = position.y().add_assign(elevation);

        //   neighbourA.y.addAssign( terrainElevation( neighbourA.xz ) );
        //   neighbourB.y.addAssign( terrainElevation( neighbourB.xz ) );
        let lift_a = neighbour_a
            .y()
            .add_assign(call(&terrain_elevation, vec![neighbour_a.xz()]));
        let lift_b = neighbour_b
            .y()
            .add_assign(call(&terrain_elevation, vec![neighbour_b.xz()]));

        // compute normal
        //   const toA = neighbourA.sub( position ).normalize();
        //   const toB = neighbourB.sub( position ).normalize();
        //   vNormal.assign( cross( toA, toB ) );
        let to_a = neighbour_a.sub(position.clone()).normalize();
        let to_b = neighbour_b.sub(position.clone()).normalize();
        let normal = v_normal.assign(cross(to_a, to_b));

        // varyings
        //   vPosition.assign( position.add( vec3( offset.x, 0, offset.y ) ) );
        let varying_position =
            v_position.assign(position.add(vec3_join(vec![offset.x(), float(0.0), offset.y()])));

        //   return position;
        block(
            vec![
                neighbour_a.clone(),
                neighbour_b.clone(),
                position.clone(),
                lift,
                lift_a,
                lift_b,
                normal,
                varying_position,
            ],
            position,
        )
    });

    //   material.normalNode = transformNormalToView( vNormal );
    material.normal_node = Some(transform_normal_to_view(v_normal.clone()));

    //   material.colorNode = Fn( () => { … return finalColor; } )();
    material.color_node = Some({
        //   const finalColor = colorSand.toVar();
        let final_color = to_var(None, color_sand);

        // grass
        //   const grassMix = step( - 0.06, vPosition.y );
        //   finalColor.assign( grassMix.mix( finalColor, colorGrass ) );
        let grass_mix = step(float(-0.06), v_position.y());
        let grass = final_color.assign(grass_mix.mix(final_color.clone(), color_grass));

        // rock
        //   const rockMix = step( 0.5, dot( vNormal, vec3( 0, 1, 0 ) ) ).oneMinus()
        //       .mul( step( - 0.06, vPosition.y ) );
        //   finalColor.assign( rockMix.mix( finalColor, colorRock ) );
        let rock_mix = step(float(0.5), dot(v_normal, vec3(0.0, 1.0, 0.0)))
            .one_minus()
            .mul(step(float(-0.06), v_position.y()));
        let rock = final_color.assign(rock_mix.mix(final_color.clone(), color_rock));

        // snow
        //   const snowThreshold = mx_noise_float( vPosition.xz.mul( 25 ), 1, 0 ).mul( 0.1 ).add( 0.45 );
        //   const snowMix = step( snowThreshold, vPosition.y );
        //   finalColor.assign( snowMix.mix( finalColor, colorSnow ) );
        let snow_threshold =
            mx_noise_float(v_position.xz().mul(float(25.0)), float(1.0), float(0.0))
                .mul(float(0.1))
                .add(float(0.45));
        let snow_mix = step(snow_threshold, v_position.y());
        let snow = final_color.assign(snow_mix.mix(final_color.clone(), color_snow));

        //   return finalColor;
        block(vec![final_color.clone(), grass, rock, snow], final_color)
    });

    (material, offset_value)
}

pub fn init() -> App {
    //   camera = new THREE.PerspectiveCamera( 35, window.innerWidth / window.innerHeight, 0.1, 100 );
    //   camera.position.set( - 10, 8, - 2.2 );
    let mut camera = PerspectiveCamera::new(35.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(-10.0, 8.0, -2.2);

    //   scene = new THREE.Scene();
    //   scene.background = new THREE.Color( 0x201919 );
    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x201919)));

    // lights

    //   const directionalLight = new THREE.DirectionalLight( '#ffffff', 2 );
    //   directionalLight.position.set( 6.25, 3, 4 );
    //   directionalLight.castShadow = true;
    //   directionalLight.shadow.mapSize.set( 1024, 1024 );
    //   directionalLight.shadow.camera.near = 0.1;
    //   directionalLight.shadow.camera.far = 30;
    //   directionalLight.shadow.camera.top = 8;
    //   directionalLight.shadow.camera.right = 8;
    //   directionalLight.shadow.camera.bottom = - 8;
    //   directionalLight.shadow.camera.left = - 8;
    //   directionalLight.shadow.normalBias = 0.05;
    let directional_light = DirectionalLight::new(Color::from_hex(0xffffff), 2.0);
    {
        let mut object = directional_light.borrow_mut();
        object.position.set(6.25, 3.0, 4.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.x = 1024.0;
        shadow.map_size.y = 1024.0;
        shadow.camera.set_near(0.1);
        shadow.camera.set_far(30.0);
        shadow.camera.set_bounds(-8.0, 8.0, 8.0, -8.0);
        shadow.normal_bias = 0.05;
    }
    scene.add(&directional_light);

    // terrain

    let (material, offset) = terrain_material();

    //   const geometry = new THREE.PlaneGeometry( 10, 10, 500, 500 );
    //   geometry.deleteAttribute( 'uv' );
    //   geometry.deleteAttribute( 'normal' );
    //   geometry.rotateX( - Math.PI * 0.5 );
    let mut geometry = plane_geometry(10.0, 10.0, 500, 500);
    geometry.delete_attribute("uv");
    geometry.delete_attribute("normal");
    geometry.rotate_x(-PI * 0.5);

    //   const terrain = new THREE.Mesh( geometry, material );
    //   terrain.receiveShadow = true;
    //   terrain.castShadow = true;
    let terrain = Mesh::new(Rc::new(geometry), material);
    {
        let mut object = terrain.borrow_mut();
        object.receive_shadow = true;
        object.cast_shadow = true;
    }
    scene.add(&terrain);

    // water

    //   const water = new THREE.Mesh(
    //       new THREE.PlaneGeometry( 10, 10, 1, 1 ),
    //       new THREE.MeshPhysicalMaterial( {
    //           transmission: 1,
    //           roughness: 0.5,
    //           ior: 1.333,
    //           color: '#4db2ff'
    //       } )
    //   );
    //   water.rotation.x = - Math.PI * 0.5;
    //   water.position.y = - 0.1;
    let mut water_material =
        MeshPhysicalNodeMaterial::physical(Color::from_hex(0x4db2ff), 0.5, 0.0);
    water_material.transmission = 1.0;
    water_material.ior = 1.333;
    let water = Mesh::new(Rc::new(plane_geometry(10.0, 10.0, 1, 1)), water_material);
    {
        let mut object = water.borrow_mut();
        object.set_rotation(-PI * 0.5, 0.0, 0.0);
        object.position.y = -0.1;
    }
    scene.add(&water);

    // drag

    //   drag.object = new THREE.Mesh( new THREE.PlaneGeometry( 10, 10, 1, 1 ), new THREE.MeshBasicMaterial() );
    //   drag.object.rotation.x = - Math.PI * 0.5;
    //   drag.object.visible = false;
    let drag_object = Mesh::new(
        Rc::new(plane_geometry(10.0, 10.0, 1, 1)),
        MeshBasicNodeMaterial::default(),
    );
    {
        let mut object = drag_object.borrow_mut();
        object.set_rotation(-PI * 0.5, 0.0, 0.0);
        object.visible = false;
    }
    scene.add(&drag_object);
    let drag = Drag {
        screen_coords: Vector2::new(0.0, 0.0),
        prev_world_coords: Vector3::new(0.0, 0.0, 0.0),
        world_coords: Vector3::new(0.0, 0.0, 0.0),
        raycaster: Raycaster::default(),
        down: false,
        hover: false,
        object: drag_object,
    };

    // renderer

    //   renderer = new THREE.WebGPURenderer( { antialias: true } );
    //   renderer.toneMapping = THREE.ACESFilmicToneMapping;
    //   renderer.shadowMap.enabled = true;
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.shadow_map_enabled = true;
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // environment

    //   hdrLoader.load( './textures/equirectangular/pedestrian_overpass_1k.hdr', ( environmentMap ) => {
    //       environmentMap.mapping = THREE.EquirectangularReflectionMapping;
    //       scene.background = environmentMap;
    //       scene.backgroundBlurriness = 0.5;
    //       scene.environment = environmentMap;
    //   } );
    //
    // Loaded before the first frame (see the module docs). A blurred
    // equirectangular background is a cubeUV read of the environment's PMREM.
    let hdr_texture = HdrLoader::new()
        .load(examples_dir().join("textures/equirectangular/pedestrian_overpass_1k.hdr"))
        .expect("pedestrian_overpass_1k.hdr");
    let mut environment = PmremEnvironment::from_equirectangular(&hdr_texture);
    environment.update(&mut renderer).unwrap();
    scene.background = Some(Background::Pmrem(environment.handle()));
    scene.background_blurriness = 0.5;
    scene.environment = Some(environment.handle());

    // controls

    //   controls = new OrbitControls( camera, renderer.domElement );
    //   controls.maxPolarAngle = Math.PI * 0.45;
    //   controls.target.y = - 0.5;
    //   controls.enableDamping = true;
    //   controls.minDistance = 0.1;
    //   controls.maxDistance = 50;
    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.max_polar_angle = PI * 0.45;
    controls.target.y = -0.5;
    controls.enable_damping = true;
    controls.min_distance = 0.1;
    controls.max_distance = 50.0;

    App {
        renderer,
        scene,
        camera,
        environment,
        controls,
        drag,
        offset,
    }
}

/// `drag.getIntersect()`: the invisible plane under the pointer, if any.
fn drag_intersect(app: &mut App) -> Option<Vector3> {
    app.drag
        .raycaster
        .set_from_camera(&app.drag.screen_coords, &app.camera);
    app.drag
        .raycaster
        .intersect_object(&app.drag.object, false)
        .first()
        .map(|intersect| intersect.point)
}

/// `drag.update()`: hover under the pointer and, while it is down, the hit's
/// movement subtracted from `offset`.
fn drag_update(app: &mut App) {
    let intersect = drag_intersect(app);

    app.drag.hover = intersect.is_some();

    if let Some(point) = intersect {
        if app.drag.down {
            //   drag.worldCoords.copy( intersect.point );
            //   const delta = drag.prevWorldCoords.sub( drag.worldCoords );
            //   offset.value.x += delta.x;
            //   offset.value.y += delta.z;
            app.drag.world_coords = point;
            let mut delta = app.drag.prev_world_coords;
            delta.sub(&app.drag.world_coords);
            let mut value = app.offset.get();
            value[0] += delta.x;
            value[1] += delta.z;
            app.offset.set(value);
        }
    }

    //   drag.prevWorldCoords.copy( drag.worldCoords );
    app.drag.prev_world_coords = app.drag.world_coords;
}

/// The page's `pointermove` listener, `client_x` / `client_y` in the canvas'
/// own `width` x `height`.
pub fn pointer_move(app: &mut App, client_x: f64, client_y: f64, width: f64, height: f64) {
    app.drag.screen_coords.x = (client_x / width - 0.5) * 2.0;
    app.drag.screen_coords.y = -(client_y / height - 0.5) * 2.0;
}

/// The page's `pointerdown` listener: a press over the terrain starts a drag
/// and takes the pointer from the controls. True when it did.
pub fn pointer_down(app: &mut App) -> bool {
    if !app.drag.hover {
        return false;
    }
    app.controls.enabled = false;
    app.drag.down = true;
    app.drag.object.borrow_mut().scale.set_scalar(10.0);

    if let Some(point) = drag_intersect(app) {
        app.drag.prev_world_coords = point;
        app.drag.world_coords = point;
    }
    true
}

/// The page's `pointerup` listener.
pub fn pointer_up(app: &mut App) {
    app.drag.down = false;
    app.controls.enabled = true;
    app.drag.object.borrow_mut().scale.set_scalar(1.0);
}

/// The page's `animate()`: `controls.update()`, `drag.update()`, then
/// `renderer.render()`.
pub fn animate(app: &mut App) {
    let _ = app.controls.update(&mut app.camera, None);

    drag_update(app);

    app.environment.update(&mut app.renderer).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`. The rung harness never calls this.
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
        .unwrap_or_else(|| "target/webgpu_tsl_procedural_terrain.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
