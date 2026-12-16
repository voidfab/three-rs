//! Port of `three.js/examples/webgpu_geometry_loft.html`, calling the
//! three-rs API in the same order the page's `init()`, its `create…()`
//! builders and `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! An exhibition of [`LoftGeometry`] surfaces on marble pedestals, on a
//! mottled floor inside a pleated theatre curtain, behind a rope barrier:
//! a coffee cup and saucer revolved from a profile (`SplineCurve` smoothed),
//! a handle swept along a spline, a vase, a logarithmic seashell, a twisted
//! star, an open gold ribbon (`closed: false`), a toothpaste tube whose rings
//! flatten into a crimped seam, a lobed pumpkin and its stem, a mushroom whose
//! cap folds under its rim, a copper goblet, and brass stanchions with sagging
//! ropes. Every surface is textured procedurally in TSL from the loft's uvs
//! (`u` along the loft, `v` around the sections), MaterialX noise and Worley
//! cells; the scene stands on a group that turns `0.001` a frame, under one
//! shadow-casting sun (a 120 x 120-unit, 4096² PCF map), a `RoomEnvironment`
//! PMREM at intensity 0.4, a vignette `backgroundNode` and
//! `NeutralToneMapping`.
//!
//! # The graded frame
//!
//! `renderer.setAnimationLoop( animate )` comes before `await
//! renderer.init()`. Three's `init()` starts the animation loop and runs
//! `animate()` once before the group exists (it throws, and the loop goes
//! on), so the harness' one `requestAnimationFrame` is the frame it grades:
//! the group turned once, by 0.001. [`init`] builds the scene and
//! [`animate`] is that call.
//!
//! The Inspector's two toggles (the sections skeleton and wireframe) are not
//! wired; the skeleton is built, invisible, as the page builds it.
//! `bumpMap()` over a procedural height (no texture inside) takes three equal
//! taps in three, so its slope is zero; the port builds the same node.
//! The vase's, the shell's and the ribbon's are built here, before their
//! `DoubleSide` materials are in scope, as three's page builds them: the
//! `normalView` inside reads the material's side when the material builds
//! (the deferred `negateOnBackSide()`, TRS26), so the back faces flip as
//! three's do. TRS21 built them inside `tsl::with_material_side()`.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::loft_geometry::{loft_geometry, LoftGeometry, LoftOptions};
use three_rs::core::BufferAttribute;
use three_rs::geometries::circle_geometry;
use three_rs::materials::Side;
use three_rs::math::math_utils;
use three_rs::nodes::materialx::{mx_fractal_noise_float, mx_noise_float, mx_worley_noise_float};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    bump_map_with, distance, float, mix, position_local, screen_uv, smoothstep, uv, vec3_join,
};
use three_rs::nodes::NodeRef;
use three_rs::{
    Background, BufferGeometry, Color, Curve, DirectionalLight, Group, LineBasicNodeMaterial,
    LineSegments, Mesh, MeshStandardNodeMaterial, ObjectRef, PerspectiveCamera, Renderer,
    RendererParameters, RoomEnvironment, Scene, SplineCurve, ToneMapping, Vector2, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub environment: PmremEnvironment,
    /// The page's `controls` (a local in its `init()`; kept so a host with a
    /// pointer can turn the camera).
    pub controls: OrbitControls,
    /// The page's `group`: everything but the light stands on it.
    pub group: ObjectRef,
    /// The invisible group of section rings, one `LineSegments` per loft.
    pub skeleton: ObjectRef,
}

/// `color( hex )`: a constant in the working (linear) colour space.
fn color(hex: u32) -> NodeRef {
    NodeRef::from(Color::from_hex(hex))
}

/// `mx_noise_float( texcoord )`, three's default amplitude 1 and pivot 0.
fn noise(texcoord: NodeRef) -> NodeRef {
    mx_noise_float(texcoord, float(1.0), float(0.0))
}

/// `mx_fractal_noise_float( position, octaves )`, three's default lacunarity
/// 2, diminish 0.5 and amplitude 1.
fn fractal(position: NodeRef, octaves: i32) -> NodeRef {
    mx_fractal_noise_float(position, octaves, 2.0, 0.5, 1.0)
}

/// `mx_worley_noise_float( texcoord )`, three's default jitter 1 and style 0.
fn worley(texcoord: NodeRef) -> NodeRef {
    mx_worley_noise_float(texcoord, 1.0, 0)
}

/// `bumpMap( height )` over a procedural height: no texture inside, so
/// every tap is `height` itself.
fn bump(height: NodeRef) -> NodeRef {
    bump_map_with(move |_| height.clone(), float(1.0))
}

/// `new THREE.MeshStandardNodeMaterial()`: white, roughness 1, metalness 0.
fn standard() -> MeshStandardNodeMaterial {
    MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0)
}

/// The lofts the page made, with the parameters three keeps in
/// `geometry.parameters`, so the skeleton can find them from the meshes.
#[derive(Default)]
struct Lofts(Vec<(Rc<BufferGeometry>, Vec<Vec<Vector3>>, bool)>);

impl Lofts {
    /// `new THREE.Mesh( <a LoftGeometry>, material )`.
    fn mesh(&mut self, loft: LoftGeometry, material: MeshStandardNodeMaterial) -> ObjectRef {
        let geometry = Rc::new(loft.geometry);
        self.0
            .push((geometry.clone(), loft.sections, loft.options.closed));
        Mesh::new(geometry, material)
    }

    /// `child.isMesh && child.geometry.type === 'LoftGeometry'`, with its
    /// `parameters.sections` and `.closed`.
    fn of(&self, child: &ObjectRef) -> Option<(Vec<Vec<Vector3>>, bool)> {
        let object = child.borrow();
        let mesh = object.mesh()?;
        self.0
            .iter()
            .find(|(geometry, _, _)| Rc::ptr_eq(geometry, &mesh.geometry))
            .map(|(_, sections, closed)| (sections.clone(), *closed))
    }
}

pub fn init() -> App {
    //   renderer = new THREE.WebGPURenderer( { antialias: true } );
    //   renderer.toneMapping = THREE.NeutralToneMapping;
    //   renderer.shadowMap.enabled = true;
    //   renderer.shadowMap.type = THREE.PCFShadowMap;
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.shadow_map_enabled = true;
    renderer.shadow_map_type = three_rs::lights::ShadowMapType::Pcf;

    //   const pmremGenerator = new THREE.PMREMGenerator( renderer );
    //   scene = new THREE.Scene();
    //   scene.environment = pmremGenerator.fromScene( new RoomEnvironment(), 0.04 ).texture;
    //   scene.environmentIntensity = 0.4;
    let mut scene = Scene::new();
    let mut room = RoomEnvironment::new();
    let environment = PmremEnvironment::from_scene(&mut renderer, &mut room, 0.04).unwrap();
    scene.environment = Some(environment.handle());
    scene.environment_intensity = 0.4;

    // a vignette in the background
    //   const background = screenUV.distance( .5 ).mix( color( 0x5d5d84 ), color( 0x2e2e44 ) );
    //   scene.backgroundNode = background;
    scene.background = Some(Background::Node(
        distance(screen_uv(), float(0.5)).mix(color(0x5d5d84), color(0x2e2e44)),
    ));

    // camera
    //   camera = new THREE.PerspectiveCamera( 45, window.innerWidth / window.innerHeight, 1, 1000 );
    //   camera.position.set( 0, 15, 40 );
    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.set(0.0, 15.0, 40.0);

    // controls
    //   const controls = new OrbitControls( camera, renderer.domElement );
    //   controls.minDistance = 15;
    //   controls.maxDistance = 50; // stay inside the curtain
    //   controls.target.set( 0, - 3, 0 );
    //   controls.update();
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 15.0;
    controls.max_distance = 50.0;
    controls.target.set(0.0, -3.0, 0.0);
    let _ = controls.update(&mut camera, None);

    let mut lofts = Lofts::default();

    //   group = new THREE.Group();
    //   scene.add( group );
    let group = Group::new();
    scene.add(&group);

    // floor: large, softly mottled, running under the curtain so its edge is
    // never seen
    //   const floorMaterial = new THREE.MeshStandardNodeMaterial( { roughness: 1 } );
    //   floorMaterial.colorNode = color( 0x555577 ).mul( mx_noise_float( positionLocal.mul( 0.4 ) )
    //       .mul( 0.1 ).add( 0.95 ) );
    let mut floor_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    floor_material.color_node =
        Some(color(0x555577).mul(noise(position_local().mul(0.4)).mul(0.1).add(0.95)));

    //   const floor = new THREE.Mesh( new THREE.CircleGeometry( 58, 64 ).rotateX( - Math.PI / 2 ),
    //       floorMaterial );
    //   floor.position.y = - 5.01;
    //   floor.receiveShadow = true;
    let mut floor_geometry = circle_geometry(58.0, 64);
    floor_geometry.rotate_x(-PI / 2.0);
    let floor = Mesh::new(Rc::new(floor_geometry), floor_material);
    floor.borrow_mut().position.y = -5.01;
    floor.borrow_mut().receive_shadow = true;
    group.add(&floor);

    // a theater curtain encircles the exhibition
    //   const curtainMaterial = new THREE.MeshStandardNodeMaterial( { roughness: 0.9, side: THREE.DoubleSide } );
    //   curtainMaterial.colorNode = color( 0x86222e ).mul( mx_noise_float( vec3( uv().y.mul( 300 ),
    //       uv().x.mul( 6 ), 0 ) ).mul( 0.08 ).add( 0.96 ) );
    let mut curtain_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.9, 0.0);
    curtain_material.side = Side::Double;
    curtain_material.color_node = Some(
        color(0x86222e).mul(
            noise(vec3_join(vec![
                uv().y().mul(300.0),
                uv().x().mul(6.0),
                float(0.0),
            ]))
            .mul(0.08)
            .add(0.96),
        ),
    );

    let curtain = lofts.mesh(create_curtain_geometry(), curtain_material);
    group.add(&curtain);

    // light
    //   const light = new THREE.DirectionalLight( 0xffffff, 3 );
    //   light.position.set( 18, 30, 12 );
    //   light.castShadow = true;
    //   light.shadow.camera.left = - 60; … .bottom = - 60;
    //   light.shadow.camera.far = 110;
    //   light.shadow.mapSize.set( 4096, 4096 );
    //   light.shadow.bias = - 0.0005;
    let light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    {
        let mut object = light.borrow_mut();
        object.position.set(18.0, 30.0, 12.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.camera.set_bounds(-60.0, 60.0, 60.0, -60.0);
        shadow.camera.set_far(110.0);
        shadow.map_size.x = 4096.0;
        shadow.map_size.y = 4096.0;
        shadow.bias = -0.0005;
    }
    scene.add(&light);

    // pedestals: polished marble. the veins meander and branch along the zero
    // crossings of a domain warped fractal noise — a sharp dark core inside a
    // soft halo — over a gently clouded white base
    //   const p = positionLocal.mul( 0.9 );
    //   const vein = mx_fractal_noise_float( p.add( mx_fractal_noise_float( p.mul( 0.4 ), 3 ).mul( 2 ) ), 4 )
    //       .abs().oneMinus();
    //   const fine = mx_fractal_noise_float( p.mul( 3 ).add( 11 ), 3 ).abs().oneMinus();
    //   const veining = vein.pow( 4 ).mul( 0.3 ).add( vein.pow( 12 ).mul( 0.7 ) ).add( fine.pow( 14 ).mul( 0.2 ) );
    //   const clouds = mx_noise_float( p.mul( 0.5 ) ).mul( 0.5 ).add( 0.5 );
    let p = position_local().mul(0.9);
    let vein = fractal(p.add(fractal(p.mul(0.4), 3).mul(2.0)), 4)
        .abs()
        .one_minus();
    let fine = fractal(p.mul(3.0).add(11.0), 3).abs().one_minus();
    let veining = vein
        .pow(4.0)
        .mul(0.3)
        .add(vein.pow(12.0).mul(0.7))
        .add(fine.pow(14.0).mul(0.2));
    let clouds = noise(p.mul(0.5)).mul(0.5).add(0.5);

    //   const pedestalMaterial = new THREE.MeshStandardNodeMaterial();
    //   pedestalMaterial.colorNode = mix( mix( color( 0xf4f4f7 ), color( 0xeeeef2 ), clouds ),
    //       color( 0xd0d0d5 ), veining );
    //   pedestalMaterial.roughnessNode = veining.mul( 0.14 ).add( 0.07 );
    //   pedestalMaterial.envMapIntensity = 1.5;
    let mut pedestal_material = standard();
    pedestal_material.color_node = Some(mix(
        mix(color(0xf4f4f7), color(0xeeeef2), clouds),
        color(0xd0d0d5),
        veining.clone(),
    ));
    pedestal_material.roughness_node = Some(veining.mul(0.14).add(0.07));
    pedestal_material.env_map_intensity = 1.5;

    //   function addPedestal( x, z, radius, height ) { … return - 5 + height; }
    let add_pedestal = |lofts: &mut Lofts, x: f64, z: f64, radius: f64, height: f64| {
        let pedestal = lofts.mesh(
            create_pedestal_geometry(radius, height),
            pedestal_material.clone(),
        );
        {
            let mut object = pedestal.borrow_mut();
            object.position.set(x, -5.0, z);
            object.set_rotation(0.0, x * 0.7 + z * 1.3, 0.0); // so the marbling differs per pedestal
        }
        group.add(&pedestal);

        -5.0 + height // the top of the pedestal
    };

    // a coffee set: a cup and a saucer lofted from the bottom center, up one
    // side of the wall and back down the inside, and a handle swept along a
    // spline. the porcelain glaze has a faint waviness
    //   const porcelain = new THREE.MeshStandardNodeMaterial();
    //   porcelain.roughnessNode = mx_noise_float( positionLocal.mul( 6 ) ).mul( 0.08 ).add( 0.2 );
    //   porcelain.normalNode = bumpMap( mx_noise_float( positionLocal.mul( 2 ) ).mul( 0.05 ) );
    let mut porcelain = standard();
    porcelain.roughness_node = Some(noise(position_local().mul(6.0)).mul(0.08).add(0.2));
    porcelain.normal_node = Some(bump(noise(position_local().mul(2.0)).mul(0.05)));

    //   const coffee = new THREE.Group();
    //   coffee.position.y = addPedestal( 0, 0, 3.6, 2.2 );
    //   coffee.scale.setScalar( 0.75 );
    //   group.add( coffee );
    let coffee = Group::new();
    let coffee_y = add_pedestal(&mut lofts, 0.0, 0.0, 3.6, 2.2);
    coffee.borrow_mut().position.y = coffee_y;
    coffee.borrow_mut().scale.set_scalar(0.75);
    group.add(&coffee);

    let saucer = lofts.mesh(create_saucer_geometry(), porcelain.clone());
    coffee.add(&saucer);

    let cup = lofts.mesh(create_cup_geometry(), porcelain.clone());
    cup.borrow_mut().position.y = 0.3;
    coffee.add(&cup);

    let handle = lofts.mesh(create_handle_geometry(), porcelain);
    handle.borrow_mut().position.y = 0.3;
    handle.borrow_mut().set_rotation(0.0, 0.15, 0.0);
    coffee.add(&handle);

    // the coffee has a lazy swirl on its surface
    //   const liquidMaterial = new THREE.MeshStandardNodeMaterial( { roughness: 0.08 } );
    //   liquidMaterial.colorNode = mix( color( 0x2b1a12 ), color( 0x4a2c1a ),
    //       mx_noise_float( positionLocal.mul( 1.5 ) ).mul( 0.5 ).add( 0.5 ) );
    let mut liquid_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.08, 0.0);
    liquid_material.color_node = Some(mix(
        color(0x2b1a12),
        color(0x4a2c1a),
        noise(position_local().mul(1.5)).mul(0.5).add(0.5),
    ));

    let mut liquid_geometry = circle_geometry(2.0, 48);
    liquid_geometry.rotate_x(-PI / 2.0);
    let liquid = Mesh::new(Rc::new(liquid_geometry), liquid_material);
    liquid.borrow_mut().position.y = 3.6;
    coffee.add(&liquid);

    // a vase: circular sections with a varying radius. the glaze pools in
    // throwing rings along the profile
    //   const vaseRings = sin( uv().x.mul( 160 ) );
    let vase_rings = uv().x().mul(160.0).sin();

    let mut vase_material = standard();
    vase_material.side = Side::Double;
    vase_material.color_node = Some(mix(
        color(0x2e6f9e),
        color(0x82b8d8),
        noise(position_local().mul(1.2)).mul(0.5).add(0.5),
    ));
    vase_material.roughness_node = Some(vase_rings.mul(0.08).add(0.3));
    vase_material.normal_node = Some(bump(vase_rings.mul(0.012)));

    let vase = lofts.mesh(create_vase_geometry(), vase_material);
    let vase_y = add_pedestal(&mut lofts, -10.5, -10.5, 3.6, 1.1);
    vase.borrow_mut().position.set(-10.5, vase_y, -10.5);
    group.add(&vase);

    // a seashell: circular sections that grow while sweeping along a
    // logarithmic spiral, with growth bands and fine ridges along it
    let mut shell_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.5, 0.0);
    shell_material.side = Side::Double;
    shell_material.color_node = Some(mix(
        color(0xc9a87f),
        color(0xf2e6d8),
        noise(vec3_join(vec![uv().x().mul(24.0), float(0.0), float(0.0)]))
            .mul(0.5)
            .add(0.5),
    ));
    shell_material.normal_node = Some(bump(uv().x().mul(480.0).sin().mul(0.02)));

    let shell = lofts.mesh(create_shell_geometry(), shell_material);
    let shell_y = add_pedestal(&mut lofts, 10.5, -10.5, 3.6, 1.1) + 1.92;
    {
        let mut object = shell.borrow_mut();
        object.position.set(10.5, shell_y, -10.5);
        object.set_rotation(0.0, -PI / 2.0, 0.0);
        object.scale.set_scalar(0.8);
    }
    group.add(&shell);

    // a twisted star: non-circular sections that rotate and scale along the
    // loft, in sandy terracotta
    let mut star_material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.6, 0.0);
    star_material.color_node =
        Some(color(0xcc5544).mul(noise(position_local().mul(3.0)).mul(0.12).add(0.94)));
    star_material.normal_node = Some(bump(noise(position_local().mul(50.0)).mul(0.008)));

    let star = lofts.mesh(create_star_geometry(), star_material);
    let star_y = add_pedestal(&mut lofts, -10.5, 10.5, 3.6, 1.1);
    star.borrow_mut().position.set(-10.5, star_y, 10.5);
    star.borrow_mut().scale.set_scalar(0.8);
    group.add(&star);

    // a ribbon: open two-point sections ( closed: false ), in gold brushed
    // along its length
    //   const brush = mx_noise_float( vec3( uv().x.mul( 6 ), uv().y.mul( 160 ), 0 ) );
    let brush = noise(vec3_join(vec![
        uv().x().mul(6.0),
        uv().y().mul(160.0),
        float(0.0),
    ]));

    //   new THREE.MeshStandardNodeMaterial( { color: 0xffcc44, metalness: 1, side: THREE.DoubleSide } );
    let mut ribbon_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffcc44), 1.0, 1.0);
    ribbon_material.side = Side::Double;
    ribbon_material.roughness_node = Some(brush.mul(0.08).add(0.1));
    ribbon_material.normal_node = Some(bump(brush.mul(0.004)));
    ribbon_material.env_map_intensity = 2.5;

    let ribbon = lofts.mesh(create_ribbon_geometry(), ribbon_material);
    let ribbon_y = add_pedestal(&mut lofts, 10.5, 10.5, 3.6, 1.1);
    ribbon.borrow_mut().position.set(10.5, ribbon_y, 10.5);
    group.add(&ribbon);

    // a toothpaste tube: circular sections that morph into a flat crimped
    // seam, with stripes printed around the body
    let tube_u = uv().x();
    let teal_stripe =
        smoothstep(0.48, 0.5, tube_u.clone()).sub(smoothstep(0.6, 0.62, tube_u.clone()));
    let red_stripe = smoothstep(0.66, 0.68, tube_u.clone()).sub(smoothstep(0.72, 0.74, tube_u));

    let mut tube_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.25, 0.0);
    tube_material.color_node = Some(mix(
        mix(color(0xf2f2f2), color(0x2aa6b8), teal_stripe),
        color(0xd0543a),
        red_stripe,
    ));

    let tube = lofts.mesh(create_toothpaste_geometry(), tube_material);
    let tube_y = add_pedestal(&mut lofts, 7.8, 0.0, 2.0, 1.6);
    tube.borrow_mut().position.set(7.8, tube_y, 0.0);
    tube.borrow_mut().set_rotation(0.0, 0.5, 0.0);
    group.add(&tube);

    // a pumpkin: lobed sections around a squashed profile. the shading
    // follows the same crease function as the geometry, so the narrow creases
    // are darker and rougher than the broad lobes
    //   const lobe = cos( uv().y.mul( Math.PI * 7 ) ).abs().pow( 0.35 );
    let lobe = uv().y().mul(PI * 7.0).cos().abs().pow(0.35);

    let mut pumpkin_material = standard();
    pumpkin_material.color_node = Some(mix(
        mix(color(0x9c4f16), color(0xe6913d), lobe.clone()),
        color(0x8a7a2e), // greener around the stem
        smoothstep(0.88, 1.0, uv().x()).mul(0.6),
    ));
    pumpkin_material.roughness_node = Some(float(0.7).sub(lobe.mul(0.2)));
    pumpkin_material.normal_node = Some(bump(
        noise(vec3_join(vec![
            uv().y().mul(120.0),
            uv().x().mul(5.0),
            float(0.0),
        ]))
        .mul(0.01),
    ));

    let pumpkin_y = add_pedestal(&mut lofts, 0.0, 7.8, 2.0, 1.6);

    let pumpkin = lofts.mesh(create_pumpkin_geometry(), pumpkin_material);
    pumpkin.borrow_mut().position.set(0.0, pumpkin_y, 7.8);
    group.add(&pumpkin);

    //   const pumpkinStemMaterial = new THREE.MeshStandardNodeMaterial( { color: 0x667744 } );
    //   pumpkinStemMaterial.roughnessNode = mx_noise_float( positionLocal.mul( 20 ) ).mul( 0.2 ).add( 0.7 );
    let mut pumpkin_stem_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0x667744), 1.0, 0.0);
    pumpkin_stem_material.roughness_node =
        Some(noise(position_local().mul(20.0)).mul(0.2).add(0.7));

    let pumpkin_stem = lofts.mesh(create_pumpkin_stem_geometry(), pumpkin_stem_material);
    pumpkin_stem.borrow_mut().position.set(0.0, pumpkin_y, 7.8);
    group.add(&pumpkin_stem);

    // a mushroom: a cap that folds under its own rim. the cap uvs run from
    // under the rim ( u 0 ) over the edge to the top center ( u 1 ), so the
    // red dome with its raised warts and the pale underside with its radial
    // gills can share one material
    let cap_u = uv().x();
    let dome = smoothstep(0.42, 0.58, cap_u);
    let warts = smoothstep(0.18, 0.38, worley(position_local().mul(2.4)))
        .one_minus()
        .mul(dome.clone());
    let gills = uv()
        .y()
        .mul(PI * 120.0)
        .sin()
        .mul(0.5)
        .add(0.5)
        .mul(dome.one_minus());

    let mut cap_material = standard();
    cap_material.color_node = Some(mix(
        mix(color(0xe8dcc4), color(0xbfae8e), gills.clone()),
        mix(color(0xa32d20), color(0xf2e9d8), warts.clone()),
        dome.clone(),
    ));
    cap_material.roughness_node = Some(float(0.55).sub(dome.mul(0.2)).add(warts.mul(0.25)));
    cap_material.normal_node = Some(bump(warts.mul(0.08).sub(gills.mul(0.015))));

    let mushroom_y = add_pedestal(&mut lofts, -7.8, 0.0, 2.0, 1.6);

    let mushroom_cap = lofts.mesh(create_mushroom_cap_geometry(), cap_material);
    mushroom_cap
        .borrow_mut()
        .position
        .set(-7.8, mushroom_y, 0.0);
    group.add(&mushroom_cap);

    let mut mushroom_stem_material = standard();
    mushroom_stem_material.color_node = Some(
        color(0xe5d5b5).mul(
            noise(vec3_join(vec![
                uv().y().mul(24.0),
                uv().x().mul(2.0),
                float(0.0),
            ]))
            .mul(0.1)
            .add(0.94),
        ),
    );
    mushroom_stem_material.roughness_node =
        Some(noise(position_local().mul(12.0)).mul(0.15).add(0.55));

    let mushroom_stem = lofts.mesh(create_mushroom_stem_geometry(), mushroom_stem_material);
    mushroom_stem
        .borrow_mut()
        .position
        .set(-7.8, mushroom_y, 0.0);
    group.add(&mushroom_stem);

    // a goblet: a foot, a thin stem and a bowl with folded back walls, in
    // hammered copper
    //   const dents = mx_worley_noise_float( positionLocal.mul( 5 ) );
    let dents = worley(position_local().mul(5.0));

    //   new THREE.MeshStandardNodeMaterial( { color: 0xb87333, metalness: 1 } );
    let mut goblet_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xb87333), 1.0, 1.0);
    goblet_material.roughness_node = Some(dents.mul(0.18).add(0.12));
    goblet_material.normal_node = Some(bump(dents.mul(0.1)));
    goblet_material.env_map_intensity = 2.0;

    let goblet = lofts.mesh(create_goblet_geometry(), goblet_material);
    let goblet_y = add_pedestal(&mut lofts, 0.0, -7.8, 2.0, 1.6);
    goblet.borrow_mut().position.set(0.0, goblet_y, -7.8);
    group.add(&goblet);

    // a rope barrier around the exhibition: brass stanchions, and a twisted
    // cord sagging between them
    let mut brass_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xc9a86a), 1.0, 1.0);
    brass_material.roughness_node = Some(noise(position_local().mul(10.0)).mul(0.06).add(0.16));
    brass_material.env_map_intensity = 2.0;

    //   new THREE.MeshStandardNodeMaterial( { color: 0x8a2433, roughness: 0.65 } );
    //   ropeMaterial.normalNode = bumpMap( sin( uv().x.mul( 200 ).add( uv().y.mul( Math.PI * 2 ) ) )
    //       .mul( 0.015 ) ); // the twist of the cord
    let mut rope_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0x8a2433), 0.65, 0.0);
    rope_material.normal_node = Some(bump(
        uv().x()
            .mul(200.0)
            .add(uv().y().mul(PI * 2.0))
            .sin()
            .mul(0.015),
    ));

    let posts = 14;
    let barrier_radius = 20.0;

    let stanchion = create_stanchion_geometry();
    let stanchion_sections = (stanchion.sections.clone(), stanchion.options.closed);
    let stanchion_geometry = Rc::new(stanchion.geometry);
    let rope = create_rope_geometry(2.0 * barrier_radius * (PI / f64::from(posts)).sin());
    let rope_sections = (rope.sections.clone(), rope.options.closed);
    let rope_geometry = Rc::new(rope.geometry);
    lofts.0.push((
        stanchion_geometry.clone(),
        stanchion_sections.0,
        stanchion_sections.1,
    ));
    lofts
        .0
        .push((rope_geometry.clone(), rope_sections.0, rope_sections.1));

    for i in 0..posts {
        let angle = (f64::from(i) + 0.5) / f64::from(posts) * PI * 2.0;

        let post = Mesh::new(stanchion_geometry.clone(), brass_material.clone());
        post.borrow_mut().position.set(
            angle.sin() * barrier_radius,
            -5.0,
            angle.cos() * barrier_radius,
        );
        group.add(&post);

        let mid = angle + PI / f64::from(posts);
        let mid_radius = barrier_radius * (PI / f64::from(posts)).cos();

        let rope = Mesh::new(rope_geometry.clone(), rope_material.clone());
        {
            let mut object = rope.borrow_mut();
            object
                .position
                .set(mid.sin() * mid_radius, -5.0 + 2.05, mid.cos() * mid_radius);
            object.set_rotation(0.0, mid, 0.0);
        }
        group.add(&rope);
    }

    // shadows
    //   group.traverse( ( child ) => { if ( child.isMesh ) child.castShadow = child.receiveShadow = true; } );
    //   floor.castShadow = false;
    //   liquid.castShadow = false;
    group.traverse(&mut |child| {
        let mut object = child.borrow_mut();
        if object.is_mesh() {
            object.cast_shadow = true;
            object.receive_shadow = true;
        }
    });

    floor.borrow_mut().cast_shadow = false;
    liquid.borrow_mut().cast_shadow = false;

    // every loft remembers the sections it was skinned through in
    // geometry.parameters, so a skeleton of rings can be rebuilt from the
    // meshes themselves
    //   const skeleton = new THREE.Group();
    //   skeleton.visible = false;
    //   group.add( skeleton );
    let skeleton = Group::new();
    skeleton.borrow_mut().visible = false;
    group.add(&skeleton);

    let mut found: Vec<(ObjectRef, Vec<Vec<Vector3>>, bool)> = Vec::new();
    group.traverse(&mut |child| {
        if let Some((sections, closed)) = lofts.of(child) {
            found.push((child.clone(), sections, closed));
        }
    });

    //   const lineMaterial = new THREE.LineBasicMaterial( { color: 0xaaccee } );
    //   group.updateMatrixWorld( true );
    let line_material = LineBasicNodeMaterial::line(Color::from_hex(0xaaccee));
    group.update_matrix_world(true);

    for (mesh, sections, closed) in &found {
        let step = ((sections.len() as f64 / 20.0).round() as usize).max(1);

        let mut positions: Vec<f32> = Vec::new();

        let mut add_ring = |ring: &[Vector3]| {
            let segments = if *closed { ring.len() } else { ring.len() - 1 };

            for j in 0..segments {
                let (a, b) = (ring[j], ring[(j + 1) % ring.len()]);
                positions.extend_from_slice(&[
                    a.x as f32, a.y as f32, a.z as f32, b.x as f32, b.y as f32, b.z as f32,
                ]);
            }
        };

        for ring in sections.iter().step_by(step) {
            add_ring(ring);
        }
        if (sections.len() - 1) % step != 0 {
            add_ring(&sections[sections.len() - 1]);
        }

        let mut geometry = BufferGeometry::new();
        geometry.set_attribute("position", BufferAttribute::new(positions, 3));

        let lines = LineSegments::new(Rc::new(geometry), line_material.clone());
        let matrix_world = mesh.borrow().matrix_world;
        lines.borrow_mut().apply_matrix4(&matrix_world);
        skeleton.add(&lines);
    }

    App {
        renderer,
        scene,
        camera,
        environment,
        controls,
        group,
        skeleton,
    }
}

// revolves a smoothed 2d profile ( x = radius, y = height ) into circular
// sections, like a lathe

/// `createRevolvedSections( profile, divisions, segments )`.
fn create_revolved_sections(
    profile: &[(f64, f64)],
    divisions: usize,
    segments: usize,
) -> Vec<Vec<Vector3>> {
    let curve = SplineCurve::new(profile.iter().map(|&(x, y)| Vector2::new(x, y)).collect());
    let points = curve.get_points(divisions);

    (0..=divisions)
        .map(|i| {
            let point = points[i];
            (0..segments)
                .map(|j| {
                    let angle = j as f64 / segments as f64 * PI * 2.0;
                    Vector3::new(angle.sin() * point.x, point.y, angle.cos() * point.x)
                })
                .collect()
        })
        .collect()
}

fn capped(cap_start: bool, cap_end: bool) -> LoftOptions {
    LoftOptions {
        cap_start,
        cap_end,
        ..LoftOptions::default()
    }
}

/// `createPedestalGeometry( radius, height )`: a stepped plinth, a tapered
/// shaft and a cornice, revolved without smoothing, one ring per profile
/// point. Doubled points split the vertex normals, keeping those turnings
/// crisp.
fn create_pedestal_geometry(radius: f64, height: f64) -> LoftGeometry {
    let profile = [
        (0.2, 0.0),
        (radius * 1.06, 0.0),
        (radius * 1.06, height * 0.1),
        (radius * 1.06, height * 0.1),
        (radius * 0.98, height * 0.16),
        (radius * 0.94, height * 0.55),
        (radius * 0.97, height * 0.84),
        (radius * 1.04, height * 0.88),
        (radius * 1.04, height * 0.97),
        (radius * 1.04, height * 0.97),
        (radius * 0.98, height),
        (radius * 0.98, height),
        (radius * 0.5, height - 0.004),
        (0.2, height),
    ];

    let sections: Vec<Vec<Vector3>> = profile
        .iter()
        .map(|&(x, y)| {
            (0..48)
                .map(|j| {
                    let angle = f64::from(j) / 48.0 * PI * 2.0;
                    Vector3::new(angle.sin() * x, y, angle.cos() * x)
                })
                .collect()
        })
        .collect();

    loft_geometry(&sections, capped(true, true))
}

/// `createCupGeometry()`: from the bottom center, up the egg shaped outer
/// wall, over the lip and back down the inner wall.
fn create_cup_geometry() -> LoftGeometry {
    let profile = [
        (0.2, 0.0),
        (0.7, 0.04),
        (1.05, 0.1),
        (1.75, 0.55),
        (2.25, 1.45),
        (2.36, 2.2),
        (2.3, 3.1),
        (2.22, 3.82),
        (2.18, 3.95),
        (2.06, 3.8),
        (2.18, 2.2),
        (1.5, 0.75),
        (0.9, 0.55),
        (0.2, 0.62),
    ];

    loft_geometry(
        &create_revolved_sections(&profile, 120, 64),
        capped(true, true),
    )
}

/// `createSaucerGeometry()`: from the bottom center, out along the
/// underside, around the thin rim and back across the gently dished top.
fn create_saucer_geometry() -> LoftGeometry {
    let profile = [
        (0.2, 0.0),
        (1.3, 0.08),
        (2.6, 0.35),
        (3.7, 0.8),
        (4.2, 1.0),
        (3.4, 0.68),
        (2.0, 0.3),
        (1.0, 0.18),
        (0.2, 0.26),
    ];

    loft_geometry(
        &create_revolved_sections(&profile, 120, 64),
        capped(true, true),
    )
}

/// `createHandleGeometry()`: an ear shaped loop swept along a spline,
/// slightly tapering; the ends slim down so they stay buried inside the thin
/// cup wall.
fn create_handle_geometry() -> LoftGeometry {
    let path = SplineCurve::new(vec![
        Vector2::new(2.2, 3.3),
        Vector2::new(2.9, 3.45),
        Vector2::new(3.6, 2.85),
        Vector2::new(3.65, 1.95),
        Vector2::new(3.0, 1.2),
        Vector2::new(1.78, 1.05),
    ]);

    let divisions = 60;
    let points = path.get_points(divisions);

    let mut sections = Vec::new();

    // `getPoints( divisions )` gives divisions + 1 points, one per section
    for (i, point) in points.iter().enumerate().take(divisions + 1) {
        let t = i as f64 / divisions as f64;

        let tangent = path.get_tangent(t);

        let scale = (1.0 - 0.25 * t)
            * (0.28 + 0.72 * math_utils::smoothstep(t, 0.0, 0.12))
            * (0.28 + 0.72 * (1.0 - math_utils::smoothstep(t, 0.88, 1.0)));

        let a = 0.22 * scale; // in the plane of the loop
        let b = 0.27 * scale; // across the loop

        let ring = (0..16)
            .map(|j| {
                let phi = f64::from(j) / 16.0 * PI * 2.0;
                let radial = a * phi.cos();

                Vector3::new(
                    point.x - radial * tangent.y,
                    point.y + radial * tangent.x,
                    b * phi.sin(),
                )
            })
            .collect();

        sections.push(ring);
    }

    loft_geometry(&sections, LoftOptions::default())
}

/// `createVaseGeometry()`: a full belly, a slender waist and a flared lip.
fn create_vase_geometry() -> LoftGeometry {
    let profile = [
        (0.2, 0.0),
        (1.05, 0.05),
        (1.5, 0.3),
        (2.1, 1.4),
        (2.2, 2.3),
        (1.8, 3.6),
        (1.2, 4.8),
        (0.85, 5.8),
        (0.72, 6.6),
        (0.8, 7.3),
        (1.1, 7.9),
        (1.3, 8.2),
    ];

    loft_geometry(
        &create_revolved_sections(&profile, 100, 48),
        capped(true, false),
    )
}

/// `createShellGeometry()`.
fn create_shell_geometry() -> LoftGeometry {
    let turns = 3.0;
    let growth = 0.18;
    let scale = (growth * turns * PI * 2.0).exp();

    let mut sections = Vec::new();

    for i in 0..=150 {
        let t = f64::from(i) / 150.0;

        let angle = turns * PI * 2.0 * t;
        let e = (growth * angle).exp() / scale;

        let path_radius = 3.0 * e;
        let section_radius = 2.4 * e;
        let sin = angle.sin();
        let cos = angle.cos();

        let points = (0..32)
            .map(|j| {
                let phi = f64::from(j) / 32.0 * PI * 2.0;
                let r = path_radius + section_radius * phi.cos();

                Vector3::new(
                    r * sin,
                    4.5 * (1.0 - e) + section_radius * phi.sin(),
                    r * cos,
                )
            })
            .collect();

        sections.push(points);
    }

    loft_geometry(&sections, LoftOptions::default())
}

/// `createStarGeometry()`.
fn create_star_geometry() -> LoftGeometry {
    let mut sections = Vec::new();

    for i in 0..=60 {
        let t = f64::from(i) / 60.0;

        let twist = t * PI / 3.0;
        let scale = 1.0 - 0.35 * (t * PI).sin();

        let points = (0..96)
            .map(|j| {
                let angle = f64::from(j) / 96.0 * PI * 2.0;
                let radius = (2.4 + 0.7 * (5.0 * angle).cos()) * scale;
                Vector3::new(
                    (angle + twist).sin() * radius,
                    t * 10.0,
                    (angle + twist).cos() * radius,
                )
            })
            .collect();

        sections.push(points);
    }

    loft_geometry(&sections, capped(true, true))
}

/// `createRibbonGeometry()`.
fn create_ribbon_geometry() -> LoftGeometry {
    let mut sections = Vec::new();

    for i in 0..=120 {
        let t = f64::from(i) / 120.0;

        let angle = t * PI * 2.0 * 2.5;
        let sin = angle.sin();
        let cos = angle.cos();

        sections.push(vec![
            Vector3::new(3.0 * sin, t * 7.5, 3.0 * cos),
            Vector3::new(3.0 * sin, t * 7.5 + 2.0, 3.0 * cos),
        ]);
    }

    loft_geometry(
        &sections,
        LoftOptions {
            closed: false,
            ..LoftOptions::default()
        },
    )
}

/// `createToothpasteGeometry()`: a cap, a shoulder, and a body whose
/// circular sections flatten into a wide crimped seam at the top.
fn create_toothpaste_geometry() -> LoftGeometry {
    let mut sections = Vec::new();

    for i in 0..=80 {
        let t = f64::from(i) / 80.0;

        let radius = 0.5 + 0.28 * math_utils::smoothstep(t, 0.08, 0.2);
        let crimp = math_utils::smoothstep(t, 0.3, 0.95);

        let width = radius * (1.0 - crimp) + 1.15 * crimp;
        let depth = radius * (1.0 - crimp) + 0.05 * crimp;

        let points = (0..48)
            .map(|j| {
                let angle = f64::from(j) / 48.0 * PI * 2.0;
                Vector3::new(angle.sin() * width, t * 4.2, angle.cos() * depth)
            })
            .collect();

        sections.push(points);
    }

    loft_geometry(&sections, capped(true, true))
}

/// `createPumpkinGeometry()`: a squashed sphere with broad lobes split by
/// narrow creases, and a sunken hollow around the stem.
fn create_pumpkin_geometry() -> LoftGeometry {
    let mut sections = Vec::new();

    for i in 0..=60 {
        let t = f64::from(i) / 60.0;

        let angle = PI * (0.03 + 0.94 * t);
        let radius = 1.85 * angle.sin().powf(0.62);
        let creases = 0.15 * (PI * t).sin();

        let y = 2.05 * t - 0.75 * math_utils::smoothstep(t, 0.8, 1.0);

        let points = (0..96)
            .map(|j| {
                let theta = f64::from(j) / 96.0 * PI * 2.0;
                let lobe = (3.5 * theta).cos().abs().powf(0.35);
                let r = radius * (1.0 - creases + creases * lobe);

                Vector3::new(theta.sin() * r, y, theta.cos() * r)
            })
            .collect();

        sections.push(points);
    }

    loft_geometry(&sections, capped(true, true))
}

/// `createPumpkinStemGeometry()`: a ribbed stalk, flared at its base, that
/// rises out of the hollow and leans over.
fn create_pumpkin_stem_geometry() -> LoftGeometry {
    let mut sections = Vec::new();

    for i in 0..=30 {
        let t = f64::from(i) / 30.0;

        let radius = 0.2 - 0.09 * t + 0.14 * (1.0 - t).powi(4);
        let lean = 0.45 * t * t;

        let points = (0..32)
            .map(|j| {
                let angle = f64::from(j) / 32.0 * PI * 2.0;
                let r = radius * (0.92 + 0.13 * (2.5 * angle).cos().abs().powf(0.5));

                Vector3::new(lean + angle.sin() * r, 1.3 + 1.15 * t, angle.cos() * r)
            })
            .collect();

        sections.push(points);
    }

    loft_geometry(&sections, capped(false, true))
}

/// `createMushroomCapGeometry()`: from under the rim, around the edge and
/// over the dome.
fn create_mushroom_cap_geometry() -> LoftGeometry {
    let profile = [
        (0.35, 2.02),
        (1.1, 2.0),
        (1.65, 2.15),
        (1.78, 2.4),
        (1.5, 2.85),
        (0.95, 3.18),
        (0.2, 3.32),
    ];

    loft_geometry(
        &create_revolved_sections(&profile, 80, 48),
        capped(false, true),
    )
}

/// `createMushroomStemGeometry()`.
fn create_mushroom_stem_geometry() -> LoftGeometry {
    let profile = [
        (0.2, 0.0),
        (0.55, 0.05),
        (0.45, 0.9),
        (0.4, 1.7),
        (0.42, 2.3),
    ];

    loft_geometry(
        &create_revolved_sections(&profile, 60, 32),
        capped(true, true),
    )
}

/// `createGobletGeometry()`: a foot, a thin stem, and a bowl that folds back
/// down inside.
fn create_goblet_geometry() -> LoftGeometry {
    let profile = [
        (0.2, 0.0),
        (1.25, 0.05),
        (1.35, 0.2),
        (0.6, 0.5),
        (0.28, 0.9),
        (0.24, 1.7),
        (0.7, 2.15),
        (1.15, 2.8),
        (1.28, 3.5),
        (1.27, 3.62),
        (1.16, 3.5),
        (0.95, 2.85),
        (0.45, 2.25),
        (0.2, 2.32),
    ];

    loft_geometry(
        &create_revolved_sections(&profile, 140, 48),
        capped(true, true),
    )
}

/// `createStanchionGeometry()`: a flat disc base, a slender pole and a small
/// ball finial.
fn create_stanchion_geometry() -> LoftGeometry {
    let profile = [
        (0.16, 0.0),
        (0.42, 0.04),
        (0.46, 0.12),
        (0.28, 0.22),
        (0.08, 0.38),
        (0.06, 1.0),
        (0.06, 1.85),
        (0.11, 1.95),
        (0.19, 2.08),
        (0.2, 2.2),
        (0.11, 2.3),
        (0.04, 2.34),
    ];

    loft_geometry(
        &create_revolved_sections(&profile, 80, 24),
        capped(true, true),
    )
}

/// `createRopeGeometry( length )`: a cord sagging between two stanchions,
/// with both ends buried in their poles.
fn create_rope_geometry(length: f64) -> LoftGeometry {
    let sag = 0.9;

    let mut sections = Vec::new();

    for i in 0..=40 {
        let t = f64::from(i) / 40.0;

        let x = (t - 0.5) * length;
        let y = -sag * 4.0 * t * (1.0 - t);

        // the in plane tangent orients the rings along the curve

        let tx = length;
        let ty = -sag * 4.0 * (1.0 - 2.0 * t);
        let tl = (tx * tx + ty * ty).sqrt();

        let points = (0..16)
            .map(|j| {
                let phi = f64::from(j) / 16.0 * PI * 2.0;
                let radial = 0.08 * phi.cos();

                Vector3::new(x - radial * ty / tl, y + radial * tx / tl, 0.08 * phi.sin())
            })
            .collect();

        sections.push(points);
    }

    loft_geometry(&sections, LoftOptions::default())
}

/// `createCurtainGeometry()`: rows of pleated rings hanging from above; the
/// folds deepen and drift sideways as they fall.
fn create_curtain_geometry() -> LoftGeometry {
    let mut sections = Vec::new();

    for i in 0..=30 {
        let t = f64::from(i) / 30.0;
        let y = -5.0 + 25.0 * t;

        let points = (0..480)
            .map(|j| {
                let s = f64::from(j) / 480.0;

                let folds = (1.2 - 0.5 * t) * (s * PI * 2.0 * 48.0 + t * 2.0).sin();
                let sway = 0.5 * (s * PI * 2.0 * 5.0 + t * 3.0).sin();

                let theta = s * PI * 2.0;
                let r = 55.0 + folds + sway;

                Vector3::new(theta.sin() * r, y, theta.cos() * r)
            })
            .collect();

        sections.push(points);
    }

    loft_geometry(&sections, LoftOptions::default())
}

/// The page's `animate()`: the group turns by 0.001, then one render.
pub fn animate(app: &mut App) {
    {
        // `rotation.y += 0.001`, through the setter so the quaternion follows.
        let mut group = app.group.borrow_mut();
        let r = group.rotation;
        group.set_rotation(r.x, r.y + 0.001, r.z);
    }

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
        .unwrap_or_else(|| "target/webgpu_geometry_loft.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
