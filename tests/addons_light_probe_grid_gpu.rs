//! `LightProbeGrid.bake()` on the GPU, as three.js r187's is
//! (`examples/jsm/lighting/LightProbeGrid.js`, TRS47): the atlas is the
//! texture of a `RenderTarget3D` the repack quads draw into, and no copy of it
//! is kept on the CPU. Until TRS47 the port read each probe's cube back and
//! projected it on the CPU into a `Data3DTexture` it uploaded; these hold the
//! shape that retired. What the atlas holds is held by
//! `tests/addons_light_probe_grid.rs`.

use std::rc::Rc;

use three_rs::addons::lighting::{BakeOptions, LightProbeGrid};
use three_rs::materials::Side;
use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, ObjectRef, Renderer, RendererParameters,
    Scene,
};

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

/// Three r187's `_ensureTextures()`: the atlas is a `RenderTarget3D`'s
/// texture, `nx x ny x 7 ( nz + 2 )`, which `_repackProbes()` draws a slice
/// at a time, so there is no CPU copy of it to upload.
#[test]
fn the_atlas_is_the_render_target_3d_the_bake_draws_into() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(64.0, 64.0);
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&wall(0xff0000, -1.0));
    scene.add(&wall(0x00ff00, 1.0));

    let grid = LightProbeGrid::new(1.6, 1.0, 1.0, Some(3), Some(2), Some(2));
    let options = BakeOptions {
        cubemap_size: 32,
        near: 0.05,
        far: 20.0,
        ..BakeOptions::default()
    };
    grid.bake(&mut renderer, &mut scene, &options).unwrap();
    let atlas = grid.texture().expect("baked");
    let inner = atlas.borrow();
    assert_eq!(
        (inner.width, inner.height, inner.depth),
        (3, 2, 7 * (2 + 2))
    );
    assert!(
        inner.is_render_target,
        "three's atlas is a RenderTarget3D's texture"
    );
    assert!(
        inner.data.is_none(),
        "the bake keeps no CPU copy of the atlas"
    );
}
