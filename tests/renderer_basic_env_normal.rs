//! A Basic material's env-map reflection, drawn: it reflects about the
//! geometry normal, adjusted for the material's side, and never about the
//! normal map's normal (upstream oneilltomhq/three-rs #328, PR #388).
//!
//! three's `MeshBasicNodeMaterial.setupNormal()` returns
//! `negateOnBackSide( normalViewGeometry )`, "not affected by normal and bump
//! maps", and `BasicEnvironmentNode` samples `cubeTexture( envMap )` along the
//! reflect vector built from it. So a Basic mirror with a normal map shows the
//! same environment texels as one without, front or back. The scene: a plane
//! facing the camera, a cube with one colour per face, a 1x1 normal map that
//! tips the normal a quarter turn along the tangent. Through the map's normal
//! the centre would see the face behind the plane; through the geometry
//! normal it sees the face behind the camera.

use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::materials::Side;
use three_rs::textures::{Image, Texture};
use three_rs::{
    Color, CubeTexture, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene,
};

const SIZE: u32 = 32;

/// px, nx, py, ny, pz, nz: one saturated colour each, so the centre texel
/// names the face it was read from.
const FACES: [[u8; 4]; 6] = [
    [255, 0, 0, 255],
    [0, 255, 255, 255],
    [0, 255, 0, 255],
    [255, 0, 255, 255],
    [0, 0, 255, 255],
    [255, 255, 0, 255],
];

fn cube() -> CubeTexture {
    CubeTexture::new(
        FACES
            .iter()
            .map(|rgba| Image::rgba8(4, 4, rgba.repeat(16)))
            .collect(),
    )
}

/// The plane's frame, RGBA8. `back` turns the plane half a turn so the
/// camera sees its back face (the material is then double-sided).
fn frame(normal_map: bool, back: bool) -> Vec<u8> {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xffffff);
    material.env_map = Some(cube());
    if back {
        material.side = Side::Double;
    }
    if normal_map {
        // Tangent-space +X: the normal tips a quarter turn along the tangent.
        material.normal_map = Some(Texture::data_rgba8(1, 1, vec![255, 128, 128, 255]));
    }

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    let mesh = Mesh::new(Rc::new(plane_geometry(4.0, 4.0, 1, 1)), material);
    if back {
        mesh.borrow_mut()
            .set_rotation(0.0, std::f64::consts::PI, 0.0);
    }
    scene.add(&mesh);
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 3.0);

    let mut renderer = Renderer::new(RendererParameters::default()).expect("a wgpu adapter");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(SIZE), f64::from(SIZE));
    renderer.render(&scene, &mut camera);
    let (width, height, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
    assert_eq!((width, height), (SIZE, SIZE));
    pixels
}

fn centre(pixels: &[u8]) -> [u8; 3] {
    let i = ((SIZE as usize / 2) * SIZE as usize + SIZE as usize / 2) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

/// The face colour `rgb` is, if it is one.
fn face_of(rgb: [u8; 3]) -> Option<usize> {
    FACES.iter().position(|face| {
        face[..3]
            .iter()
            .zip(rgb)
            .all(|(&want, got)| want.abs_diff(got) <= 2)
    })
}

/// Front face: the mirror reflects one face of the cube, and a normal map
/// changes nothing in the frame.
#[test]
fn basic_env_map_ignores_the_normal_map_on_the_front_face() {
    let plain = frame(false, false);
    let face = face_of(centre(&plain));
    assert!(
        face.is_some(),
        "the centre reflects one cube face, got {:?}",
        centre(&plain)
    );

    let mapped = frame(true, false);
    assert_eq!(
        face_of(centre(&mapped)),
        face,
        "with a normal map the centre still reflects face {face:?} (the geometry normal), got {:?}",
        centre(&mapped)
    );
    let differing = plain
        .chunks(4)
        .zip(mapped.chunks(4))
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(differing, 0, "pixels the normal map moved");
}

/// Back face of a double-sided plane: the geometry normal is negated toward
/// the camera, so the centre reflects the same face as the front case, and
/// the normal map changes nothing there either.
#[test]
fn basic_env_map_reflects_about_the_side_adjusted_geometry_normal() {
    let front = face_of(centre(&frame(false, false)));
    let plain = frame(false, true);
    assert_eq!(
        face_of(centre(&plain)),
        front,
        "the back face reflects as the front does, got {:?}",
        centre(&plain)
    );

    let mapped = frame(true, true);
    assert_eq!(
        face_of(centre(&mapped)),
        front,
        "with a normal map the back face still reflects face {front:?}, got {:?}",
        centre(&mapped)
    );
    let differing = plain
        .chunks(4)
        .zip(mapped.chunks(4))
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(differing, 0, "pixels the normal map moved on the back face");
}
