//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! The two ground-projected skyboxes three.js ships:
//!
//! * [`grounded_skybox`] / [`grounded_skybox_geometry`] — `GroundedSkybox`,
//!   `examples/jsm/objects/GroundedSkybox.js`: a sphere whose lower half is
//!   squashed onto a flat floor, drawn with a `MeshBasicMaterial` reading the
//!   environment map.
//! * [`get_ground_projected_normal`] — `getGroundProjectedNormal`,
//!   `examples/jsm/tsl/utils/GroundedSkybox.js`: the same projection done per
//!   fragment, a direction to sample an environment cube along.
//!   `webgpu_materials_envmaps_groundprojected` uses this one.

use std::rc::Rc;

use crate::core::{BufferGeometry, ObjectRef};
use crate::geometries::sphere_geometry;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::Vector3;
use crate::nodes::tsl::{
    block, camera_position, float, if_then, position_world, to_const, to_var, vec3, vec3_join,
};
use crate::nodes::NodeRef;
use crate::objects::Mesh;
use crate::textures::Texture;

/// `THREE.GroundedSkybox: height, radius, and resolution must be positive.`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotPositive;

impl std::fmt::Display for NotPositive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("THREE.GroundedSkybox: height, radius, and resolution must be positive.")
    }
}

impl std::error::Error for NotPositive {}

/// The geometry `new GroundedSkybox( map, height, radius, resolution )` builds:
/// `new SphereGeometry( radius, 2 * resolution, resolution )` mirrored in z,
/// with every vertex below the centre pulled onto the floor at `- height`
/// (smoothly, from `y1 = - 3 / 2 height` up).
///
/// `resolution` is three's default 128 when the caller has no reason to
/// change it.
pub fn grounded_skybox_geometry(
    height: f64,
    radius: f64,
    resolution: usize,
) -> Result<BufferGeometry, NotPositive> {
    if height <= 0.0 || radius <= 0.0 || resolution == 0 {
        return Err(NotPositive);
    }

    let mut geometry = sphere_geometry(radius, 2 * resolution, resolution);
    geometry.scale(1.0, 1.0, -1.0);

    {
        let pos = geometry
            .get_attribute_mut("position")
            .expect("SphereGeometry has a position attribute");

        for i in 0..pos.count() {
            let mut tmp: Vector3 = pos.get_vector3(i);
            if tmp.y < 0.0 {
                // "Smooth out the transition from flat floor to sphere:"
                let y1 = -height * 3.0 / 2.0;
                let f = if tmp.y < y1 {
                    -height / tmp.y
                } else {
                    1.0 - tmp.y * tmp.y / (3.0 * y1 * y1)
                };
                tmp.multiply_scalar(f);
                pos.set_xyz(i, tmp.x, tmp.y, tmp.z);
            }
        }

        // `pos.needsUpdate = true;`
        pos.set_needs_update();
    }

    Ok(geometry)
}

/// `new GroundedSkybox( map, height, radius, resolution )`: the mesh, with
/// `new MeshBasicMaterial( { map, depthWrite: false } )`.
///
/// As three's doc comment says, the object is centred where the photo was
/// taken, so a caller usually sets `position.y = height` to put the ground at
/// the origin.
pub fn grounded_skybox(
    map: &Texture,
    height: f64,
    radius: f64,
    resolution: usize,
) -> Result<ObjectRef, NotPositive> {
    let geometry = grounded_skybox_geometry(height, radius, resolution)?;

    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(map.clone());
    material.depth_write = false;

    Ok(Mesh::new(Rc::new(geometry), material))
}

/// `getGroundProjectedNormal( radiusNode, heightNode )`: the world position,
/// seen from the camera, projected onto a sphere of `radius` whose bottom is
/// cut by a ground disk `height` below the camera that took the photo, divided
/// by `radius` — a direction to read an environment cube along.
///
/// An inlined `Fn()` in three (no layout), so its statements land in the
/// caller's flow; here that is a [`block`] whose value is `projected`.
pub fn get_ground_projected_normal(radius_node: NodeRef, height_node: NodeRef) -> NodeRef {
    let mut statements = Vec::new();

    // `positionWorld.sub( cameraPosition ).normalize().toConst()`
    let p = to_const(None, position_world().sub(camera_position()).normalize());
    // `const camPos = cameraPosition.toVar(); camPos.y.subAssign( heightNode );`
    let cam_pos = to_var(None, camera_position());
    statements.push(cam_pos.clone());
    statements.push(cam_pos.y().sub_assign(height_node.clone()));

    // `sphereIntersect( camPos, p, vec3( 0 ), radius )`
    let b = to_const(None, cam_pos.dot(&p));
    let c = to_const(
        None,
        cam_pos
            .dot(&cam_pos)
            .sub(radius_node.mul(radius_node.clone())),
    );
    let h = to_const(None, b.mul(&b).sub(&c));

    let intersection = h.greater_than_equal(0.0).select(h.sqrt().sub(&b), -1.0);

    let projected = to_var(None, vec3(0.0, 1.0, 0.0));
    statements.push(projected.clone());

    // `diskIntersectWithBackFaceCulling( camPos, p, diskCenter, n, radius )`
    let disk_center = to_const(
        None,
        vec3_join(vec![float(0.0), height_node.negate(), float(0.0)]),
    );
    let n = to_const(None, vec3(0.0, 1.0, 0.0));
    let d = to_const(None, p.dot(&n));

    let intersection2 = to_var(None, float(1e6));

    let o = to_const(None, cam_pos.sub(&disk_center));
    let t = to_const(None, n.dot(&o).negate().div(&d));
    let q = to_const(None, o.add(p.mul(&t)));

    let disk = if_then(
        d.less_than_equal(0.0),
        vec![if_then(
            q.dot(&q).less_than(radius_node.mul(radius_node.clone())),
            vec![intersection2.assign(&t)],
        )],
    );

    statements.push(if_then(
        intersection.greater_than(0.0),
        vec![
            intersection2.clone(),
            disk,
            projected.assign(
                cam_pos
                    .add(p.mul(intersection.min(&intersection2)))
                    .div(radius_node),
            ),
        ],
    ));

    block(statements, projected)
}
