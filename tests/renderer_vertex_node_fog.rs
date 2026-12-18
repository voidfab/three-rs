//! The fog over a material with a `vertexNode`: `Position.js` rebuilds
//! `positionView` in the fragment stage from the interpolated clip-space
//! position (`cameraProjectionMatrixInverse.mul( clipSpace )` over its `w`)
//! when `builder.material.vertexNode` is set, so the fog reads the distance
//! the vertex node put the surface at, not the one `positionLocal` through
//! `modelViewMatrix` would. `webgpu_compute_birds` places every bird in its
//! vertex node; three's birds are fogged by where they fly (TRS38).

use std::rc::Rc;

use three_rs::nodes::tsl::{
    camera_projection_matrix, camera_view_matrix, float, position_local, vec3, vec4_join,
};
use three_rs::{
    plane_geometry, Color, Fog, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene,
};

const SIZE: f64 = 32.0;

/// A black plane in a white fog that starts at 5 and is whole at 6, with the
/// camera 3 in front of the mesh. With `moved` the vertex node draws the
/// plane 5 further away, scaled up to fill the view, past the fog's far end.
fn centre(moved: bool) -> [u8; 3] {
    let mut material = MeshBasicNodeMaterial {
        color: Color::from_hex(0x000000),
        ..MeshBasicNodeMaterial::default()
    };
    if moved {
        material.vertex_node = Some(camera_projection_matrix().mul(camera_view_matrix()).mul(
            vec4_join(vec![
                position_local().mul(4.0).add(vec3(0.0, 0.0, -5.0)),
                float(1.0),
            ]),
        ));
    }

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.fog = Some(Fog::new(Color::from_hex(0xffffff), 5.0, 6.0).into());
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(4.0, 4.0, 1, 1)),
        material,
    ));
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 3.0);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(SIZE, SIZE);
    renderer.render(&scene, &mut camera);
    let pixels = renderer.read_canvas_pixels().unwrap().2;
    let i = ((SIZE as usize / 2) * SIZE as usize + SIZE as usize / 2) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

/// Without a vertex node the plane sits 3 away, inside the clear air.
#[test]
fn a_plane_inside_the_fogs_near_end_stays_black() {
    let [r, g, b] = centre(false);
    assert!(r < 10 && g < 10 && b < 10, "black, got {r} {g} {b}");
}

/// The vertex node draws the plane 8 away, past the fog's far end: the fog
/// reads that distance and the plane is the fog's white.
#[test]
fn the_fog_reads_where_the_vertex_node_put_the_surface() {
    let [r, g, b] = centre(true);
    assert!(
        r > 245 && g > 245 && b > 245,
        "the fog's white, got {r} {g} {b}"
    );
}
