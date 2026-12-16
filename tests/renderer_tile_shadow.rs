//! What a `TileShadowNode` draws: its tiles, each a layer of one array depth
//! texture, shade a frame the way one map as many texels across would.
//!
//! The graded page is a weak gate for the tiles: its shadows are pale on a
//! near-white meadow, under pixelmatch's threshold. This holds the tiles to a
//! plain shadow map instead. A directional light's 24 x 24-unit shadow
//! camera is either one 1024² map or a `TileShadowNode` of 2 x 2 tiles of
//! 512² each, under `BasicShadowMap`: the tiles' texels then sit where the
//! single map's do, every caster's depth is written into the layer of the
//! tile that covers it, and a receiver reads the one tile whose span holds
//! it. The two frames must agree but for a few pixels on texel edges (the
//! two paths round the shadow coordinate differently), while a frame with no
//! shadows must not.
//!
//! The scene keeps the casters and the receiver apart (the casters cast
//! only, the ground receives only), so the tiles' `LessCompare` and the
//! plain map's `LessEqualCompare` never meet an equal depth.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::tile_shadow::{TileShadowNode, TileShadowOptions};
use three_rs::geometries::{box_geometry, plane_geometry, torus_knot_geometry};
use three_rs::lights::ShadowMapType;
use three_rs::{
    AmbientLight, Color, DirectionalLight, Mesh, MeshPhongNodeMaterial, PerspectiveCamera,
    Renderer, RendererParameters, Scene, Vector2, Vector3,
};

const SIZE: f64 = 256.0;

/// How the light's shadow is drawn.
#[derive(Clone, Copy, PartialEq)]
enum Shadow {
    /// No shadow at all (`castShadow = false`).
    None,
    /// One `size`² map over the whole camera.
    Map(f64),
    /// A `TileShadowNode` of `tiles` x `tiles` tiles, each `size`².
    Tiles(usize, f64),
}

/// The frame of the scene under `shadow`, as RGBA bytes.
fn frame(shadow: Shadow) -> Vec<u8> {
    three_rs::testing::pin_time(Some(0.0));

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(SIZE, SIZE);
    renderer.shadow_map_enabled = true;
    renderer.shadow_map_type = ShadowMapType::Basic;

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x101020));
    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 0.5));

    let light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    {
        let position = Vector3::new(6.0, 20.0, 9.0);
        let mut object = light.borrow_mut();
        object.position = position;
        object.cast_shadow = shadow != Shadow::None;
        let light_shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        light_shadow.camera.set_near(1.0);
        light_shadow.camera.set_far(60.0);
        light_shadow.camera.set_bounds(-12.0, 12.0, 12.0, -12.0);
        match shadow {
            Shadow::None => {}
            Shadow::Map(size) => light_shadow.map_size = Vector2::new(size, size),
            Shadow::Tiles(tiles, size) => {
                light_shadow.map_size = Vector2::new(size, size);
                let node = TileShadowNode::new(
                    light_shadow,
                    &position,
                    &Vector3::ZERO,
                    TileShadowOptions {
                        tiles_x: tiles,
                        tiles_y: tiles,
                        ..TileShadowOptions::default()
                    },
                );
                light_shadow.tile = Some(node);
            }
        }
    }
    scene.add(&light);

    let ground = Mesh::new(
        Rc::new(plane_geometry(40.0, 40.0, 1, 1)),
        MeshPhongNodeMaterial::phong(Color::from_hex(0xbbbbbb)),
    );
    {
        let mut object = ground.borrow_mut();
        object.set_rotation(-PI / 2.0, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&ground);

    // Casters in every tile and across the tile seams.
    let cube = Rc::new(box_geometry(2.0, 4.0, 2.0, 1, 1, 1));
    for (x, z) in [
        (-6.0, -5.0),
        (5.0, -6.0),
        (-5.0, 6.0),
        (6.0, 5.0),
        (0.5, -0.5),
        (-0.2, 7.0),
    ] {
        let mesh = Mesh::new(
            cube.clone(),
            MeshPhongNodeMaterial::phong(Color::from_hex(0x4477cc)),
        );
        {
            let mut object = mesh.borrow_mut();
            object.position.set(x, 3.0, z);
            object.cast_shadow = true;
        }
        scene.add(&mesh);
    }
    let knot = Mesh::new(
        Rc::new(torus_knot_geometry(2.0, 0.5, 64, 12, 2.0, 3.0)),
        MeshPhongNodeMaterial::phong(Color::from_hex(0xcc5533)),
    );
    {
        let mut object = knot.borrow_mut();
        object.position.set(-2.0, 6.0, 2.0);
        object.cast_shadow = true;
    }
    scene.add(&knot);

    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.5, 200.0);
    camera.node.borrow_mut().position.set(0.0, 30.0, 26.0);
    camera.look_at(&Vector3::ZERO);

    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    three_rs::testing::pin_time(None);
    pixels
}

/// How many pixels differ by more than `tolerance` in any channel.
fn differing(a: &[u8], b: &[u8], tolerance: u8) -> usize {
    assert_eq!(a.len(), b.len());
    a.chunks_exact(4)
        .zip(b.chunks_exact(4))
        .filter(|(p, q)| {
            p.iter()
                .zip(q.iter())
                .any(|(x, y)| x.abs_diff(*y) > tolerance)
        })
        .count()
}

#[test]
fn four_tiles_shade_like_one_map_twice_as_wide() {
    let map = frame(Shadow::Map(1024.0));
    let tiles = frame(Shadow::Tiles(2, 512.0));
    let none = frame(Shadow::None);

    let pixels = (SIZE * SIZE) as usize;
    let shadowed = differing(&map, &none, 8);
    let off = differing(&map, &tiles, 8);
    println!(
        "tile shadow: {off} of {pixels} pixels off the one-map frame; \
         {shadowed} pixels are shadowed in it"
    );

    assert!(
        shadowed > pixels / 100,
        "the scene casts visible shadows ({shadowed} of {pixels} pixels)"
    );
    assert!(
        off <= pixels / 1000,
        "the tiles shade like one map twice as wide: {off} of {pixels} pixels differ"
    );
}

#[test]
fn one_tile_is_the_light_s_own_map() {
    let map = frame(Shadow::Map(512.0));
    let tile = frame(Shadow::Tiles(1, 512.0));
    let pixels = (SIZE * SIZE) as usize;
    let off = differing(&map, &tile, 8);
    println!("one tile: {off} of {pixels} pixels off the light's own map");
    assert!(
        off <= pixels / 1000,
        "a 1 x 1 tiling is the light's own map: {off} of {pixels} pixels differ"
    );
}
