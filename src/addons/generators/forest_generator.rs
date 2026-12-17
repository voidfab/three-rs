//! Port of `three.js/examples/jsm/generators/ForestGenerator.js` — a
//! [`TerrainGenerator`] carpeted with trees in one instanced draw: each tree a
//! distorted icosphere with a baked crown gradient, placed by altitude, slope
//! and a density mask, culled stochastically by its distance to the camera,
//! and shaded by `createForestMaterial()`.
//!
//! Ported from three.js r187 (5f610f5), MIT; see `LICENSE-three.js`.
//!
//! The placement is the JS one in the same order: the same two mulberry32
//! streams drawn at the same points, the terrain sampled from its `f32` grid,
//! the matrices composed on `f64` and stored as `f32`, as the JS stores them.
//! `tests/addons_terrain_generator.rs` holds the port to three's class run
//! under node, for `webgpu_custom_fog`'s forest.

use std::rc::Rc;

use crate::addons::buffer_geometry_utils::merge_vertices;
use crate::addons::improved_noise::ImprovedNoise;
use crate::core::{BufferAttribute, BufferGeometry, Object3D, ObjectRef};
use crate::geometries::icosahedron_geometry;
use crate::materials::MeshStandardNodeMaterial;
use crate::math::{Color, Vector3};
use crate::nodes::materialx::mx_noise_float;
use crate::nodes::node::SettableValue;
use crate::nodes::tsl::{
    attribute, block, color, cross, distance, dot, dpdx, dpdy, float, if_then, mix, normal_view,
    position_local, position_view, position_world, sign, smoothstep, step, to_var,
    uniform_settable,
};
use crate::nodes::{NodeRef, Type};
use crate::objects::{Group, InstancedMesh};

use super::skyscraper_generator::js_hypot;
use super::terrain_generator::TerrainGenerator;
use super::tree_generator::Mulberry32;

/// `ForestGenerator.defaults`, and every value the page changed.
#[derive(Clone, Debug, PartialEq)]
pub struct ForestParameters {
    /// `seed`, the mulberry32 seed; `0` acts as `1`.
    pub seed: u32,
    /// `count`, the number of trees to plant.
    pub count: usize,
    /// `detail`, the icosphere's subdivision.
    pub detail: usize,
    /// `radius`, a tree blob's base half-width.
    pub radius: f64,
    /// `height`, a tree blob's base height.
    pub height: f64,
    /// `distortion`, the lumpiness of the blob's hull.
    pub distortion: f64,
    /// `sink`, how far the base is pushed under the surface.
    pub sink: f64,
    /// `altitudeMin`, the bottom of the normalised altitude band.
    pub altitude_min: f64,
    /// `altitudeMax`, its top.
    pub altitude_max: f64,
    /// `minSlope`, the least surface flatness a tree stands on.
    pub min_slope: f64,
    /// `densityFrequency`, the patch and clearing scale.
    pub density_frequency: f64,
    /// `minScale`.
    pub min_scale: f64,
    /// `maxScale`.
    pub max_scale: f64,
    /// `from`, the distance within which every tree is drawn.
    pub from: f64,
    /// `to`, the distance past which none is.
    pub to: f64,
    /// `castShadow`, whether the canopy casts and receives shadows.
    pub cast_shadow: bool,
}

impl Default for ForestParameters {
    /// `ForestGenerator.defaults`.
    fn default() -> Self {
        Self {
            seed: 1,
            count: 500_000,
            detail: 0,
            radius: 1.3,
            height: 4.0,
            distortion: 0.5,
            sink: 0.4,
            altitude_min: 0.12,
            altitude_max: 0.46,
            min_slope: 0.55,
            density_frequency: 0.012,
            min_scale: 0.7,
            max_scale: 1.8,
            from: 300.0,
            to: 620.0,
            cast_shadow: false,
        }
    }
}

/// `new ForestGenerator( parameters )`.
pub struct ForestGenerator {
    /// `this.parameters`.
    pub parameters: ForestParameters,
    /// `this.from`, `uniform( from )`.
    pub from: NodeRef,
    /// The value behind [`from`](Self::from).
    pub from_value: SettableValue,
    /// `this.to`, `uniform( to )`.
    pub to: NodeRef,
    /// The value behind [`to`](Self::to).
    pub to_value: SettableValue,
    /// `this._cameraPosition`: the main camera's position, set each frame by
    /// [`set_camera_position`](Self::set_camera_position) (not the TSL
    /// `cameraPosition`, which in the shadow pass is the light's).
    camera_position: SettableValue,
    /// `this.material`, `createForestMaterial( from, to, cameraPosition )`.
    pub material: MeshStandardNodeMaterial,
    /// `this.mesh`.
    pub mesh: Option<ObjectRef>,
    /// `this.group`.
    pub group: Option<ObjectRef>,
}

/// What [`ForestGenerator::place`] plants: the instance matrices and the two
/// per-instance arrays, `placed` trees of them.
#[derive(Clone, Debug, Default)]
pub struct Planting {
    /// `mesh.count`.
    pub placed: usize,
    /// The instance matrices, sixteen `f32`s each, `count` of them (the
    /// unplanted ones the constructor's identity).
    pub matrices: Vec<f32>,
    /// `cullData`, four per instance.
    pub cull: Vec<f32>,
    /// `regionData`, one per instance.
    pub region: Vec<f32>,
}

impl ForestGenerator {
    /// `new ForestGenerator( parameters )`.
    pub fn new(parameters: ForestParameters) -> Self {
        let (from, from_value) = uniform_settable(Type::F32, vec![parameters.from]);
        let (to, to_value) = uniform_settable(Type::F32, vec![parameters.to]);
        let (camera, camera_position) = uniform_settable(Type::Vec3, vec![0.0, 0.0, 0.0]);
        let material = create_forest_material(&from, &to, &camera);
        Self {
            parameters,
            from,
            from_value,
            to,
            to_value,
            camera_position,
            material,
            mesh: None,
            group: None,
        }
    }

    /// `build( terrain )` up to `new InstancedMesh()`: the placement loop,
    /// with the matrices it writes and the two per-instance arrays.
    pub fn place(&self, terrain: &TerrainGenerator) -> Planting {
        let p = &self.parameters;

        let size = terrain.parameters.size;
        let min_y = terrain.min_y;
        let span = terrain.max_y - terrain.min_y;

        let mut random = Mulberry32::new(p.seed);

        // a low-frequency field that breaks the forest into patches and clearings
        let perlin = ImprovedNoise::new();
        let d_off_x = random.next() * 256.0;
        let d_off_z = random.next() * 256.0;
        let d_slice = random.next() * 256.0;
        let density_at = |x: f64, z: f64| {
            smooth_blend(
                -0.12,
                0.22,
                perlin.noise(
                    x * p.density_frequency + d_off_x,
                    z * p.density_frequency + d_off_z,
                    d_slice,
                ),
            )
        };

        // the constructor's `setMatrixAt( i, identity )` for every instance
        let mut matrices = Vec::with_capacity(p.count * 16);
        for _ in 0..p.count {
            matrices.extend(crate::math::Matrix4::identity().to_f32_array());
        }
        let mut cull = vec![0f32; p.count * 4];
        // `( p.seed ^ 0x9e3779b9 ) >>> 0`
        let mut cull_random = Mulberry32::new(p.seed ^ 0x9e37_79b9);

        let mut region = vec![0f32; p.count];
        let r_off_x = cull_random.next() * 256.0;
        let r_off_z = cull_random.next() * 256.0;
        let r_slice = cull_random.next() * 256.0;

        let mut dummy = Object3D::default();
        let mut placed = 0;
        let mut attempts = 0;
        let max_attempts = p.count * 14;

        while placed < p.count && attempts < max_attempts {
            attempts += 1;

            let x = (random.next() - 0.5) * size;
            let z = (random.next() - 0.5) * size;

            let y = terrain.sample_height(x, z);
            let altitude = (y - min_y) / span;
            if altitude < p.altitude_min || altitude > p.altitude_max {
                continue;
            }

            if terrain.sample_slope(x, z) < p.min_slope {
                continue;
            }

            // density mask, feathered out at the top so the treeline scatters
            let mut density = density_at(x, z);
            density *= smooth_blend(p.altitude_max, p.altitude_max - 0.14, altitude);
            if random.next() >= density {
                continue;
            }

            dummy.position.set(x, y - p.sink, z);
            let rx = (random.next() - 0.5) * 0.12;
            let ry = random.next() * std::f64::consts::PI * 2.0;
            let rz = (random.next() - 0.5) * 0.12;
            dummy.set_rotation(rx, ry, rz);

            let s = p.min_scale + random.next() * random.next() * (p.max_scale - p.min_scale);
            let sx = s * (0.85 + random.next() * 0.3);
            let sz = s * (0.85 + random.next() * 0.3);
            dummy.scale.set(sx, s, sz);

            dummy.update_matrix();
            matrices[placed * 16..placed * 16 + 16].copy_from_slice(&dummy.matrix.to_f32_array());

            let c = placed * 4;
            cull[c] = x as f32;
            cull[c + 1] = dummy.position.y as f32;
            cull[c + 2] = z as f32;
            cull[c + 3] = cull_random.next() as f32;

            region[placed] = 1f64
                .min(0f64.max(
                    perlin.noise(x * 0.02 + r_off_x, z * 0.02 + r_off_z, r_slice) * 0.6 + 0.5,
                )) as f32;

            placed += 1;
        }

        Planting {
            placed,
            matrices,
            cull,
            region,
        }
    }

    /// `build( terrain )`: the forest as one `InstancedMesh` of `count`
    /// instances drawing the `placed` ones, in a group named `Forest`.
    pub fn build(&mut self, terrain: &TerrainGenerator) -> ObjectRef {
        let p = self.parameters.clone();
        let mut geometry = blob_geometry(&p);
        let planting = self.place(terrain);

        geometry.set_attribute("cull", BufferAttribute::new_instanced(planting.cull, 4));
        geometry.set_attribute(
            "region",
            BufferAttribute::new_instanced(planting.region, 1),
        );

        let mesh = InstancedMesh::new(Rc::new(geometry), self.material.clone(), p.count);
        {
            let mut node = mesh.borrow_mut();
            node.cast_shadow = p.cast_shadow;
            node.receive_shadow = p.cast_shadow;
            let instanced = node
                .payload
                .instanced_mesh_mut()
                .expect("an InstancedMesh");
            for i in 0..planting.placed {
                let mut m = crate::math::Matrix4::identity();
                for (e, v) in m
                    .elements
                    .iter_mut()
                    .zip(&planting.matrices[i * 16..i * 16 + 16])
                {
                    *e = f64::from(*v);
                }
                instanced.set_matrix_at(i, &m);
            }
            // `mesh.count = placed`
            instanced.count = planting.placed;
        }

        let group = Group::new();
        group.borrow_mut().name = "Forest".to_string();
        group.add(&mesh);

        self.mesh = Some(mesh);
        self.group = Some(group.clone());
        group
    }

    /// `setCameraPosition( position )`: call each frame so the distance cull
    /// tracks the camera.
    pub fn set_camera_position(&self, position: &Vector3) {
        self.camera_position
            .set(vec![position.x, position.y, position.z]);
    }
}

/// `smoothBlend( edge0, edge1, x )`.
fn smooth_blend(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = 0f64.max(1f64.min((x - edge0) / (edge1 - edge0)));
    t * t * (3.0 - 2.0 * t)
}

/// `blobNoise( x, y, z )`: a smooth low-frequency lump over the unit sphere.
fn blob_noise(x: f64, y: f64, z: f64) -> f64 {
    (x * 3.1).sin() * (y * 2.7 + 1.3).sin() * (z * 3.5 + 2.1).sin()
}

/// `blobGeometry( p )`: an icosphere welded to its corners, squashed into a
/// lumpy, tapered teardrop with its base at `y = 0`, its normals pointed up
/// and out, and a baked `ao` from 0 at the base to 1 at the crown.
pub fn blob_geometry(p: &ForestParameters) -> BufferGeometry {
    let mut geometry = icosahedron_geometry(1.0, p.detail);
    geometry.delete_attribute("uv");
    geometry.delete_attribute("normal");
    let mut geometry =
        merge_vertices(&geometry, 1e-4).expect("an icosahedron has no morph attributes");

    let count = geometry
        .get_attribute("position")
        .expect("a position")
        .count();
    let mut normals = vec![0f32; count * 3];
    let mut ao = vec![0f32; count];

    let position = geometry
        .get_attribute_mut("position")
        .expect("a position");
    for i in 0..count {
        let ux = position.get_x(i);
        let uy = position.get_y(i);
        let uz = position.get_z(i);

        let h = (uy + 1.0) / 2.0;
        let taper = 1.0 - 0.62 * h;
        let lump = 1.0 + p.distortion * blob_noise(ux, uy, uz);
        let r = taper * lump;

        position.set_xyz(i, ux * r * p.radius, h * p.height, uz * r * p.radius);

        let inv = 1.0 / js_hypot(&[ux, 0.55, uz]);
        normals[i * 3] = (ux * inv) as f32;
        normals[i * 3 + 1] = (0.55 * inv) as f32;
        normals[i * 3 + 2] = (uz * inv) as f32;

        ao[i] = h as f32;
    }

    geometry.set_attribute("normal", BufferAttribute::new(normals, 3));
    geometry.set_attribute("ao", BufferAttribute::new(ao, 1));
    geometry
}

/// `bumpNormal( height )`: the surface-gradient bump, unscaled.
fn bump_normal(height: &NodeRef) -> NodeRef {
    let dpdx_p = dpdx(position_view());
    let dpdy_p = dpdy(position_view());
    let r1 = cross(&dpdy_p, normal_view());
    let r2 = cross(normal_view(), &dpdx_p);
    let det = dot(&dpdx_p, &r1);
    let grad = sign(&det).mul(dpdx(height).mul(&r1).add(dpdy(height).mul(&r2)));

    det.abs().mul(normal_view()).sub(grad).normalize()
}

/// `createForestMaterial( from, to, camPos )`: the one material every tree
/// of a forest shares.
pub fn create_forest_material(
    from: &NodeRef,
    to: &NodeRef,
    cam_pos: &NodeRef,
) -> MeshStandardNodeMaterial {
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.88, 0.0);

    let cull = attribute("cull", Type::Vec4);
    let d = distance(cull.xyz(), cam_pos);

    // stochastic distance cull: past its jittered threshold a tree collapses
    // to a point ( `positionLocal` is already world space here )
    let t = d.sub(from).div(to.sub(from));
    material.position_node = Some(position_local().mul(step(t, cull.w())));

    let ao = attribute("ao", Type::F32);

    let region = attribute("region", Type::F32);
    let deep = mix(color(0x1d3318), color(0x2e4420), &region);
    let bright = mix(color(0x4c6a2e), color(0x6e8a40), &region);

    let detail_fade = smoothstep(280.0, 25.0, distance(position_world(), cam_pos));

    let clump = {
        let c = to_var(None, float(0.0));
        block(
            vec![
                c.clone(),
                if_then(
                    detail_fade.greater_than(0.01),
                    vec![c.assign(
                        mx_noise_float(position_world().mul(0.9), 1.0, 0.0)
                            .add(mx_noise_float(position_world().mul(3.1), 1.0, 0.0).mul(0.5))
                            .mul(&detail_fade),
                    )],
                ),
            ],
            c,
        )
    };

    // deep recesses → bright clumps / crown
    let lit = ao.mul(0.5).add(0.32).add(clump.mul(0.18)).clamp(0.0, 1.0);
    material.color_node = Some(mix(deep, bright, lit));

    material.normal_node = Some(bump_normal(&clump.mul(0.22)));

    material
}
