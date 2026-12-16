//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_tsl_vfx_tornado.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is 800 x 500 at a device pixel ratio of
//! 1 and `performance.now()` is pinned to 0, so the `time` uniform is 0 on the
//! graded frame and every `scaledTime` with it.
//!
//! # What this page is
//!
//! A tornado of two open cylinders twisted into a parabola by a
//! `positionNode` (`twistedCylinder`: the radius grows with the square of the
//! height, ripples with `sin( ( elevation - time ) * 20 + angle * 2 )`), one
//! emissive orange and one dark, each cut away by the product of two scrolled,
//! skewed taps of a Perlin noise texture, over a floor disc of the same noise
//! read in polar coordinates (`toRadialUv`). All three are transparent
//! `MeshBasicNodeMaterial`s with an `outputNode`; the frame goes through a
//! `bloom( scenePassColor, 1, 0.1, 1 )` added to the scene pass, under
//! `ACESFilmicToneMapping`, over the clear colour `0x201919`.
//!
//! `new Inspector()` draws from `Math.random`, but nothing on the page reads
//! the sequence afterwards; the Inspector and its GUI draw nothing into the
//! frame and are left out.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::cylinder_geometry_full;
use three_rs::materials::{MeshBasicNodeMaterial, Side, ToneMapping};
use three_rs::nodes::display::{bloom, BloomNode};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    block, float, luminance, pi, position_local, texture_level, time, to_var, two_pi,
    uniform_settable, uv, vec2, vec2_join, vec3, vec3_join, vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::Wrapping;
use three_rs::{
    pass, plane_geometry, Color, Mesh, PassNode, PerspectiveCamera, RenderPipeline, Renderer,
    RendererParameters, Scene, Texture,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub scene_pass: PassNode,
    pub bloom_pass: BloomNode,
    pub render_pipeline: RenderPipeline,
    /// The page's GUI rows: `emissiveColor`, `timeScale`, `parabolStrength`,
    /// `parabolOffset`, `parabolAmplitude`.
    pub uniforms: TornadoUniforms,
}

/// The page's `uniform()`s, as cells a host may write.
pub struct TornadoUniforms {
    pub emissive_color: SettableValue,
    pub time_scale: SettableValue,
    pub parabol_strength: SettableValue,
    pub parabol_offset: SettableValue,
    pub parabol_amplitude: SettableValue,
}

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// `toRadialUv( uv, multiplier, rotation, offset )`: its statements go into
/// `s`, and the node is the `radialUv` var it returns.
fn to_radial_uv(
    s: &mut Vec<NodeRef>,
    uv: NodeRef,
    multiplier: NodeRef,
    rotation: NodeRef,
    offset: NodeRef,
) -> NodeRef {
    //   const centeredUv = uv.sub( 0.5 ).toVar();
    let centered_uv = to_var(None, uv.sub(0.5));
    s.push(centered_uv.clone());
    //   const distanceToCenter = centeredUv.length();
    //   const angle = atan( centeredUv.y, centeredUv.x );
    let distance_to_center = centered_uv.length();
    let angle = centered_uv.y().atan2(centered_uv.x());
    //   const radialUv = vec2( angle.add( PI ).div( TWO_PI ), distanceToCenter ).toVar();
    let radial_uv = to_var(
        None,
        vec2_join(vec![angle.add(pi()).div(two_pi()), distance_to_center]),
    );
    s.push(radial_uv.clone());
    //   radialUv.mulAssign( multiplier );
    //   radialUv.x.addAssign( rotation );
    //   radialUv.y.addAssign( offset );
    s.push(radial_uv.mul_assign(multiplier));
    s.push(radial_uv.x().add_assign(rotation));
    s.push(radial_uv.y().add_assign(offset));
    radial_uv
}

/// `toSkewedUv( uv, skew )`.
fn to_skewed_uv(uv: &NodeRef, skew: &NodeRef) -> NodeRef {
    vec2_join(vec![
        uv.x().add(uv.y().mul(skew.x())),
        uv.y().add(uv.x().mul(skew.y())),
    ])
}

/// `twistedCylinder( position, parabolStrength, parabolOffset,
/// parabolAmplitude, time )`.
fn twisted_cylinder(
    position: NodeRef,
    parabol_strength: NodeRef,
    parabol_offset: NodeRef,
    parabol_amplitude: NodeRef,
    time: NodeRef,
) -> NodeRef {
    let mut s = Vec::new();
    //   const angle = atan( position.z, position.x ).toVar();
    let angle = to_var(None, position.z().atan2(position.x()));
    s.push(angle.clone());
    //   const elevation = position.y;
    let elevation = position.y();

    // parabol
    //   const radius = parabolStrength.mul( position.y.sub( parabolOffset ) ).pow( 2 ).add( parabolAmplitude ).toVar();
    let radius = to_var(
        None,
        parabol_strength
            .mul(position.y().sub(parabol_offset))
            .pow(2.0)
            .add(parabol_amplitude),
    );
    s.push(radius.clone());

    // turbulences
    //   radius.addAssign( sin( elevation.sub( time ).mul( 20 ).add( angle.mul( 2 ) ) ).mul( 0.05 ) );
    s.push(
        radius.add_assign(
            elevation
                .sub(time)
                .mul(20.0)
                .add(angle.mul(2.0))
                .sin()
                .mul(0.05),
        ),
    );

    //   return vec3( cos( angle ).mul( radius ), elevation, sin( angle ).mul( radius ) );
    block(
        s,
        vec3_join(vec![
            angle.cos().mul(radius.clone()),
            elevation,
            angle.sin().mul(radius),
        ]),
    )
}

/// `texture( perlinTexture, uv, 1 )` — a tap at mip level 1.
fn perlin(texture: &Texture, uv: NodeRef) -> NodeRef {
    texture_level(texture, uv, float(1.0))
}

/// The floor's `outputNode`.
fn floor_output(perlin_texture: &Texture, u: &Uniforms) -> NodeRef {
    let mut s = Vec::new();
    //   const scaledTime = time.mul( timeScale );
    let scaled_time = time().mul(u.time_scale.clone());

    // noise 1
    let noise1_uv = to_radial_uv(
        &mut s,
        uv(),
        vec2(0.5, 0.5),
        scaled_time.clone(),
        scaled_time.clone(),
    );
    s.push(noise1_uv.assign(to_skewed_uv(&noise1_uv, &vec2(-1.0, 0.0))));
    s.push(noise1_uv.mul_assign(vec2(4.0, 1.0)));
    let noise1 = perlin(perlin_texture, noise1_uv)
        .x()
        .remap(0.45, 0.7, 0.0, 1.0);

    // noise 2
    let noise2_uv = to_radial_uv(
        &mut s,
        uv(),
        vec2(2.0, 8.0),
        scaled_time.mul(2.0),
        scaled_time.mul(8.0),
    );
    s.push(noise2_uv.assign(to_skewed_uv(&noise2_uv, &vec2(-0.25, 0.0))));
    s.push(noise2_uv.mul_assign(vec2(2.0, 0.25)));
    let noise2 = perlin(perlin_texture, noise2_uv)
        .z()
        .remap(0.45, 0.7, 0.0, 1.0);

    // outer fade
    //   const distanceToCenter = uv().sub( 0.5 ).toVar();
    let distance_to_center = to_var(None, uv().sub(0.5));
    s.push(distance_to_center.clone());
    let outer_fade = distance_to_center
        .length()
        .one_minus()
        .smoothstep(0.5, 0.9)
        .min(distance_to_center.length().smoothstep(0.0, 0.2));

    // effect
    //   const effect = noise1.mul( noise2 ).mul( outerFade ).toVar();
    let effect = to_var(None, noise1.mul(noise2).mul(outer_fade));
    s.push(effect.clone());

    // output
    block(
        s,
        vec4_join(vec![
            u.emissive_color.mul(effect.step(0.2)).mul(3.0), // Emissive
            effect.smoothstep(0.0, 0.01),                    // Alpha
        ]),
    )
}

/// The two cylinders' `outputNode`s, which differ in their time offset,
/// channels, fade and colour.
fn cylinder_output(perlin_texture: &Texture, u: &Uniforms, emissive: bool) -> NodeRef {
    let mut s = Vec::new();
    //   const scaledTime = time.mul( timeScale )[ .add( 123.4 ) ];
    let scaled_time = if emissive {
        time().mul(u.time_scale.clone())
    } else {
        time().mul(u.time_scale.clone()).add(123.4)
    };

    // noise 1
    //   const noise1Uv = uv().add( vec2( scaledTime, scaledTime.negate() ) ).toVar();
    let noise1_uv = to_var(
        None,
        uv().add(vec2_join(vec![scaled_time.clone(), scaled_time.negate()])),
    );
    s.push(noise1_uv.clone());
    s.push(noise1_uv.assign(to_skewed_uv(&noise1_uv, &vec2(-1.0, 0.0))));
    s.push(noise1_uv.mul_assign(vec2(2.0, 0.25)));
    let tap1 = perlin(perlin_texture, noise1_uv);
    let noise1 = if emissive { tap1.x() } else { tap1.y() }.remap(0.45, 0.7, 0.0, 1.0);

    // noise 2
    //   const noise2Uv = uv().add( vec2( scaledTime.mul( 0.5 ), scaledTime.negate() ) ).toVar();
    let noise2_uv = to_var(
        None,
        uv().add(vec2_join(vec![scaled_time.mul(0.5), scaled_time.negate()])),
    );
    s.push(noise2_uv.clone());
    s.push(noise2_uv.assign(to_skewed_uv(&noise2_uv, &vec2(-1.0, 0.0))));
    s.push(noise2_uv.mul_assign(vec2(5.0, 1.0)));
    let tap2 = perlin(perlin_texture, noise2_uv);
    let noise2 = if emissive { tap2.y() } else { tap2.z() }.remap(0.45, 0.7, 0.0, 1.0);

    // outer fade
    let outer_fade = uv()
        .y()
        .smoothstep(0.0, if emissive { 0.1 } else { 0.2 })
        .min(uv().y().one_minus().smoothstep(0.0, 0.4));

    // effect
    let effect = noise1.mul(noise2).mul(outer_fade);

    let result = if emissive {
        //   const emissiveColorLuminance = luminance( emissiveColor );
        //   return vec4( emissiveColor.mul( 1.2 ).div( emissiveColorLuminance ), effect.smoothstep( 0, 0.1 ) );
        let emissive_color_luminance = luminance(u.emissive_color.clone());
        vec4_join(vec![
            u.emissive_color.mul(1.2).div(emissive_color_luminance),
            effect.smoothstep(0.0, 0.1),
        ])
    } else {
        //   return vec4( vec3( 0 ), effect.smoothstep( 0, 0.01 ) );
        vec4_join(vec![vec3(0.0, 0.0, 0.0), effect.smoothstep(0.0, 0.01)])
    };
    block(s, result)
}

/// The uniform nodes the graphs read.
struct Uniforms {
    emissive_color: NodeRef,
    time_scale: NodeRef,
    parabol_strength: NodeRef,
    parabol_offset: NodeRef,
    parabol_amplitude: NodeRef,
}

pub fn init() -> App {
    //   camera = new THREE.PerspectiveCamera( 25, window.innerWidth / window.innerHeight, 0.1, 50 );
    //   camera.position.set( 1, 1, 3 );
    let mut camera = PerspectiveCamera::new(25.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 50.0);
    camera.node.borrow_mut().position.set(1.0, 1.0, 3.0);

    let mut scene = Scene::new();

    // textures

    let perlin_texture = three_rs::TextureLoader::new()
        .load(examples_dir().join("textures/noises/perlin/rgb-256x256.png"))
        .unwrap();
    //   perlinTexture.wrapS = THREE.RepeatWrapping;
    //   perlinTexture.wrapT = THREE.RepeatWrapping;
    perlin_texture.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);

    // uniforms

    //   const emissiveColor = uniform( color( '#ff8b4d' ) );
    let orange = Color::from_hex(0xff8b4d);
    let (emissive_color, emissive_color_cell) =
        uniform_settable(Type::Vec3, vec![orange.r, orange.g, orange.b]);
    let (time_scale, time_scale_cell) = uniform_settable(Type::F32, vec![0.2]);
    let (parabol_strength, parabol_strength_cell) = uniform_settable(Type::F32, vec![1.0]);
    let (parabol_offset, parabol_offset_cell) = uniform_settable(Type::F32, vec![0.3]);
    let (parabol_amplitude, parabol_amplitude_cell) = uniform_settable(Type::F32, vec![0.2]);
    let u = Uniforms {
        emissive_color,
        time_scale,
        parabol_strength,
        parabol_offset,
        parabol_amplitude,
    };

    // tornado floor

    //   const floorMaterial = new THREE.MeshBasicNodeMaterial( { transparent: true, wireframe: false } );
    let mut floor_material = MeshBasicNodeMaterial::new();
    floor_material.transparent = true;
    floor_material.output_node = Some(floor_output(&perlin_texture, &u));

    //   const floor = new THREE.Mesh( new THREE.PlaneGeometry( 2, 2 ), floorMaterial );
    //   floor.rotation.x = - Math.PI * 0.5;
    let floor = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), floor_material);
    floor
        .borrow_mut()
        .set_rotation(-std::f64::consts::PI * 0.5, 0.0, 0.0);
    scene.add(&floor);

    // tornado cylinder geometry

    //   const cylinderGeometry = new THREE.CylinderGeometry( 1, 1, 1, 20, 20, true );
    //   cylinderGeometry.translate( 0, 0.5, 0 );
    let mut cylinder_geometry =
        cylinder_geometry_full(1.0, 1.0, 1.0, 20, 20, true, 0.0, std::f64::consts::PI * 2.0);
    cylinder_geometry.translate(0.0, 0.5, 0.0);
    let cylinder_geometry = Rc::new(cylinder_geometry);

    // tornado emissive cylinder

    let mut emissive_material = MeshBasicNodeMaterial::new();
    emissive_material.transparent = true;
    emissive_material.side = Side::Double;
    emissive_material.position_node = Some(twisted_cylinder(
        position_local(),
        u.parabol_strength.clone(),
        u.parabol_offset.clone(),
        u.parabol_amplitude.sub(0.05),
        time().mul(u.time_scale.clone()),
    ));
    emissive_material.output_node = Some(cylinder_output(&perlin_texture, &u, true));

    let emissive = Mesh::new(cylinder_geometry.clone(), emissive_material);
    emissive.borrow_mut().scale.set(1.0, 1.0, 1.0);
    scene.add(&emissive);

    // tornado dark cylinder

    let mut dark_material = MeshBasicNodeMaterial::new();
    dark_material.transparent = true;
    dark_material.side = Side::Double;
    dark_material.position_node = Some(twisted_cylinder(
        position_local(),
        u.parabol_strength.clone(),
        u.parabol_offset.clone(),
        u.parabol_amplitude.clone(),
        time().mul(u.time_scale.clone()),
    ));
    dark_material.output_node = Some(cylinder_output(&perlin_texture, &u, false));

    let dark = Mesh::new(cylinder_geometry, dark_material);
    dark.borrow_mut().scale.set(1.0, 1.0, 1.0);
    scene.add(&dark);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_clear_color(Color::from_hex(0x201919), 1.0);
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    // Set before the `RenderPipeline` is built, so the tone mapper is in the
    // output quad's shader (`docs/postprocessing.md`).
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    // post processing

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    //   const scenePass = pass( scene, camera );
    //   const scenePassColor = scenePass.getTextureNode( 'output' );
    let scene_pass = pass(scene.clone(), camera.clone());
    let scene_pass_color = scene_pass.texture_node("output");
    //   const bloomPass = bloom( scenePassColor, 1, 0.1, 1 );
    let bloom_pass = bloom(scene_pass_color.clone());
    bloom_pass.strength.set(vec![1.0]);
    bloom_pass.radius.set(vec![0.1]);
    bloom_pass.threshold.set(vec![1.0]);
    //   renderPipeline.outputNode = scenePassColor.add( bloomPass );
    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(scene_pass_color.add(bloom_pass.node()));

    // controls

    let mut controls = OrbitControls::new(&mut camera.borrow_mut());
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.y = 0.4;
    controls.enable_damping = true;
    controls.min_distance = 0.1;
    controls.max_distance = 50.0;

    App {
        renderer,
        scene,
        camera,
        controls,
        scene_pass,
        bloom_pass,
        render_pipeline,
        uniforms: TornadoUniforms {
            emissive_color: emissive_color_cell,
            time_scale: time_scale_cell,
            parabol_strength: parabol_strength_cell,
            parabol_offset: parabol_offset_cell,
            parabol_amplitude: parabol_amplitude_cell,
        },
    }
}

/// The page's `animate()`: `controls.update()` then `renderPipeline.render()`.
pub fn animate(app: &mut App) {
    let _ = app.controls.update(&mut app.camera.borrow_mut(), None);

    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`. The rung harness never calls this.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();
    drop(camera);
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_tsl_vfx_tornado.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
