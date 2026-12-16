//! `scene.overrideMaterial` and `Renderer._renderObjectDirect()`'s
//!
//! ```js
//! overrideMaterial.transparent = material.transparent || material.transmission > 0 ||
//!     ( material.transmissionNode && material.transmissionNode.isNode ) ||
//!     ( material.backdropNode && material.backdropNode.isNode );
//! ```
//!
//! (TRS13). For a source material that is none of those the chain ends on
//! `backdropNode`'s `null` (or `undefined`), not `false`, so the override's
//! `transparent` is neither `true` nor `false`. `NodeBuilder.isOpaque()` asks
//! `transparent === false` and the pipeline's blend gate `transparent !==
//! false`: the override keeps its fragment alpha and is drawn with
//! NormalBlending, whatever the source. `webgpu_shadow_contact` depends on it
//! — its depth material is opaque, with opacity `( 1 - depth ) * darkness`,
//! and the fade reaches the target's alpha only because of this.
//!
//! The frame here: two opaque planes, one inside the other, drawn into a
//! target cleared to transparent black with an override of white at opacity
//! 0.25 and no depth test. Where one plane covers, three writes 0.25 in every
//! channel (`SrcAlpha, OneMinusSrcAlpha` for colour, `One, OneMinusSrcAlpha`
//! for alpha); where both do, 0.25 over 0.25 is 0.4375.

use std::rc::Rc;

use three_rs::nodes::tsl::{float, position_local, vec3};
use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, OrthographicCamera, RenderTarget, Renderer,
    RendererParameters, Scene,
};

const SIZE: u32 = 64;

/// The RGBA8 texel at the target's centre (both planes) and near its left
/// edge (the outer plane alone).
fn render(
    override_material: Option<MeshBasicNodeMaterial>,
    inner: MeshBasicNodeMaterial,
) -> ([u8; 4], [u8; 4]) {
    let mut scene = Scene::new();
    scene.override_material = override_material;

    let outer = Mesh::new(
        Rc::new(plane_geometry(2.5, 2.5, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    scene.add(&outer);
    let inner = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), inner);
    inner.borrow_mut().position.z = 0.5;
    scene.add(&inner);

    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.object.position.z = 5.0;
    camera.update_matrix_world();

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(f64::from(SIZE), f64::from(SIZE));
    let target = RenderTarget::new(SIZE, SIZE);
    renderer.set_clear_color(Color::from_hex(0x000000), 0.0);
    renderer.set_render_target(Some(target.clone()));
    renderer.render(&scene, &mut camera);
    let pixels = renderer
        .read_render_target_pixels(&target, 0, 0, SIZE, SIZE, 0)
        .unwrap();
    let at = |x: u32, y: u32| {
        let i = ((y * SIZE + x) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };
    (at(SIZE / 2, SIZE / 2), at(3, SIZE / 2))
}

/// White at opacity 0.25, no depth test or write: `webgpu_shadow_contact`'s
/// depth material in miniature.
fn quarter_white() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(vec3(1.0, 1.0, 1.0));
    material.opacity_node = Some(float(0.25));
    material.depth_test = false;
    material.depth_write = false;
    material
}

fn near(got: [u8; 4], want: u8, what: &str) {
    for (channel, value) in got.iter().enumerate() {
        assert!(
            value.abs_diff(want) <= 2,
            "{what}: channel {channel} is {value}, three writes {want} ({got:?})"
        );
    }
}

#[test]
fn an_override_on_opaque_objects_keeps_its_alpha_and_blends() {
    let (both, outer) = render(Some(quarter_white()), MeshBasicNodeMaterial::new());
    // 0.25 * 255
    near(outer, 64, "one plane under the override");
    // 0.25 + 0.25 * 0.75 = 0.4375, * 255
    near(both, 112, "two planes under the override");
}

#[test]
fn an_override_on_a_transparent_object_blends_the_same() {
    let mut transparent = MeshBasicNodeMaterial::new();
    transparent.transparent = true;
    let (both, outer) = render(Some(quarter_white()), transparent);
    near(outer, 64, "the opaque plane under the override");
    near(both, 112, "the transparent plane over it");
}

#[test]
fn an_opaque_material_drawn_as_itself_still_writes_alpha_one() {
    // No override: `isOpaque()` holds for the inner plane's own material, so
    // `diffuseColor.a = 1` and no blending: white, opaque.
    let (both, _) = render(None, quarter_white());
    near(both, 255, "an opaque material's own draw");
}

/// `if ( material.positionNode && material.positionNode.isNode )
/// overrideMaterial.positionNode = material.positionNode;` — an override
/// draws each object where the object's own material puts it, and two
/// objects with two position nodes are two programs (TRS25,
/// `webgpu_compute_particles_snow`'s height map over its instanced flakes).
#[test]
fn an_override_takes_the_source_materials_position_node() {
    let mut scene = Scene::new();
    let mut white = MeshBasicNodeMaterial::new();
    white.color_node = Some(vec3(1.0, 1.0, 1.0));
    scene.override_material = Some(white);

    for offset in [0.5, -0.5] {
        let mut material = MeshBasicNodeMaterial::new();
        material.position_node = Some(position_local().add(vec3(offset, 0.0, 0.0)));
        let mesh = Mesh::new(Rc::new(plane_geometry(0.5, 0.5, 1, 1)), material);
        scene.add(&mesh);
    }

    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.object.position.z = 5.0;
    camera.update_matrix_world();

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(f64::from(SIZE), f64::from(SIZE));
    let target = RenderTarget::new(SIZE, SIZE);
    renderer.set_clear_color(Color::from_hex(0x000000), 0.0);
    renderer.set_render_target(Some(target.clone()));
    renderer.render(&scene, &mut camera);
    let pixels = renderer
        .read_render_target_pixels(&target, 0, 0, SIZE, SIZE, 0)
        .unwrap();
    let red = |x: u32| pixels[((SIZE / 2 * SIZE + x) * 4) as usize];

    assert_eq!(
        red(SIZE / 2),
        0,
        "nothing at the centre: both planes are moved off it"
    );
    assert_eq!(red(SIZE * 3 / 4), 255, "the plane moved to x = 0.5");
    assert_eq!(red(SIZE / 4), 255, "the plane moved to x = -0.5");
}
