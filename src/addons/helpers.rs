//! Port of `three.js/examples/jsm/helpers/LightProbeHelperGPU.js`; the
//! `RectAreaLightHelper` lives in [`crate::addons::rect_area_light_helper`].

pub use crate::addons::rect_area_light_helper::RectAreaLightHelper;

use crate::core::ObjectRef;
use crate::geometries::sphere_geometry;
use crate::materials::MeshBasicNodeMaterial;
use crate::nodes::tsl::{
    float, get_sh_irradiance_at, normal_world, uniform, uniform_array_live, vec4_join,
};
use crate::nodes::{Type, UniformGroup, UniformSource};
use crate::objects::Mesh;

/// `class LightProbeHelper extends Mesh` — a sphere shaded by nothing but a
/// [`LightProbe`](crate::lights::LightProbe)'s irradiance, divided by π:
/// what a white Lambertian ball lit by the probe alone would look like.
///
/// `sh` and `intensity` are live, as three's `onBeforeRender()` makes them —
/// the uniforms read the probe each draw — so changing the probe changes the
/// helper. The position and scale half of `onBeforeRender()` is the
/// [`on_before_render`](crate::core::Object3D::on_before_render) the
/// constructor installs on [`node`](Self::node), so the helper follows the
/// probe by itself; the constructor also runs it once, as three's does.
pub struct LightProbeHelper {
    /// The `Mesh` itself.
    pub node: ObjectRef,
    /// `this.lightProbe`.
    pub light_probe: ObjectRef,
    /// `this.size` — the sphere's radius. The installed hook reads its own
    /// copy, which [`update`](Self::update) refreshes: after changing this,
    /// call `update()` once.
    pub size: f64,
    /// The installed hook's copy of `size`.
    hook_size: std::rc::Rc<std::cell::Cell<f64>>,
}

impl LightProbeHelper {
    /// `new LightProbeHelper( lightProbe, size = 1 )`.
    ///
    /// # Panics
    ///
    /// When the helper draws after `light_probe` was dropped, or if
    /// `light_probe` is not a light.
    pub fn new(light_probe: &ObjectRef, size: f64) -> Self {
        let probe = light_probe.downgrade();
        let sh = uniform_array_live(9, move || {
            let probe = probe
                .upgrade()
                .expect("three-rs: a LightProbeHelper outlived its probe");
            let object = probe.borrow();
            let light = object
                .light()
                .expect("three-rs: LightProbeHelper wants a light");
            light
                .sh
                .coefficients
                .iter()
                .flat_map(|c| [c.x, c.y, c.z, 0.0])
                .collect()
        });
        let probe = light_probe.downgrade();
        let intensity = uniform(
            UniformSource::Live(crate::nodes::node::LiveValue::new(move || {
                let probe = probe
                    .upgrade()
                    .expect("three-rs: a LightProbeHelper outlived its probe");
                let object = probe.borrow();
                let light = object
                    .light()
                    .expect("three-rs: LightProbeHelper wants a light");
                vec![light.light.intensity]
            })),
            Type::F32,
            UniformGroup::Object,
            None,
        );

        let reciprocal_pi = float(std::f64::consts::FRAC_1_PI);

        let irradiance = get_sh_irradiance_at(normal_world(), &sh);
        let outgoing_light = reciprocal_pi.mul(irradiance).mul(intensity);

        let mut material = MeshBasicNodeMaterial::new();
        material.fragment_node = Some(vec4_join(vec![outgoing_light, float(1.0)]));

        let geometry = std::rc::Rc::new(sphere_geometry(1.0, 32, 16));
        let node = Mesh::new(geometry, material);
        node.borrow_mut().object_type = "LightProbeHelper";

        let probe = light_probe.downgrade();
        let hook_size = std::rc::Rc::new(std::cell::Cell::new(size));
        let shared_size = hook_size.clone();
        node.borrow_mut()
            .set_on_before_render(move |node, _renderer, _scene, _camera, _group| {
                if let Some(probe) = probe.upgrade() {
                    let position = probe.borrow().position;
                    let size = shared_size.get();
                    let mut object = node.borrow_mut();
                    object.position = position;
                    object.scale.set(size, size, size);
                }
            });

        let helper = Self {
            node,
            light_probe: light_probe.clone(),
            size,
            hook_size,
        };
        helper.update();
        helper
    }

    /// `onBeforeRender()`'s transform half, run by hand: the helper sits where
    /// the probe is, scaled to [`size`](Self::size). The renderer runs the
    /// same thing before every draw of the helper, so this is only needed to
    /// place it outside a render, or to apply a changed `size`.
    pub fn update(&self) {
        self.hook_size.set(self.size);
        let position = self.light_probe.borrow().position;
        let mut object = self.node.borrow_mut();
        object.position = position;
        object.scale.set(self.size, self.size, self.size);
    }
}

/// Port of `three.js/examples/jsm/helpers/LightProbeGridHelper.js` (three.js
/// r187, MIT): a sphere at every probe of a
/// [`LightProbeGrid`](crate::addons::lighting::LightProbeGrid), shaded with
/// that probe's L2 spherical harmonics, all in one `InstancedMesh` draw.
///
/// Each instance carries its probe's texel-centre coordinate (three's
/// `instanceUVW` attribute) and the fragment reads the grid's atlas there,
/// exactly as `LightProbeGridNode` reads it at a surface. The coordinate
/// array travels with the node in the port, so [`update`](Self::update)
/// rebuilds the material's fragment node with the matrices.
pub struct LightProbeGridHelper {
    /// The `InstancedMesh` itself.
    pub node: ObjectRef,
    /// `this.probes` — the grid shown. After changing it or re-baking, call
    /// [`update`](Self::update).
    pub probes: crate::addons::lighting::LightProbeGrid,
}

impl LightProbeGridHelper {
    /// `new LightProbeGridHelper( probes, sphereSize = 0.12 )`.
    pub fn new(probes: &crate::addons::lighting::LightProbeGrid, sphere_size: f64) -> Self {
        let [nx, ny, nz] = probes.resolution();
        let count = (nx * ny * nz) as usize;
        let geometry = std::rc::Rc::new(sphere_geometry(sphere_size, 16, 16));
        let node =
            crate::objects::InstancedMesh::new(geometry, MeshBasicNodeMaterial::new(), count);
        node.borrow_mut().object_type = "LightProbeGridHelper";
        let helper = Self {
            node,
            probes: probes.clone(),
        };
        helper.update();
        helper
    }

    /// `update()` — the instance matrices and texel coordinates from the
    /// current grid, and the shading node rebound to its atlas.
    pub fn update(&self) {
        let probes = &self.probes;
        let [nx, ny, nz] = probes.resolution();
        let count = (nx * ny * nz) as usize;

        let mut uvw = Vec::with_capacity(count * 3);
        let mut matrices = Vec::with_capacity(count);
        for iz in 0..nz {
            for iy in 0..ny {
                for ix in 0..nx {
                    // Remap to texel centers (must match LightProbeGridNode).
                    uvw.push(((f64::from(ix) + 0.5) / f64::from(nx)) as f32);
                    uvw.push(((f64::from(iy) + 0.5) / f64::from(ny)) as f32);
                    uvw.push(((f64::from(iz) + 0.5) / f64::from(nz)) as f32);
                    let p = probes.probe_position(ix, iy, iz);
                    let mut matrix = crate::math::Matrix4::identity();
                    matrix.make_translation(p.x, p.y, p.z);
                    matrices.push(matrix);
                }
            }
        }

        let fragment = probes.texture().map(|atlas| {
            let uvw = crate::nodes::tsl::instanced_data_attribute(
                &std::rc::Rc::new(uvw),
                3,
                0,
                Type::Vec3,
            );
            let res = crate::nodes::tsl::vec3(f64::from(nx), f64::from(ny), f64::from(nz));
            let irradiance =
                crate::addons::lighting::evaluate_grid_irradiance(&atlas, uvw, res, normal_world());
            vec4_join(vec![irradiance, float(1.0)])
        });

        let mut object = self.node.borrow_mut();
        let instanced = object
            .payload
            .instanced_mesh_mut()
            .expect("three-rs: LightProbeGridHelper is an InstancedMesh");
        if instanced.instance_matrix.count() != count {
            instanced.instance_matrix =
                crate::objects::InstancedBufferAttribute::new(vec![0.0; count * 16], 16);
        }
        instanced.count = count;
        for (i, matrix) in matrices.iter().enumerate() {
            instanced.set_matrix_at(i, matrix);
        }
        instanced.instance_matrix.set_needs_update();
        instanced.compute_bounding_sphere();
        if let Some(material) = instanced.mesh.material.as_mut() {
            material.fragment_node = Some(fragment.unwrap_or_else(|| {
                vec4_join(vec![crate::nodes::tsl::vec3(0.0, 0.0, 0.0), float(1.0)])
            }));
            material.set_needs_update();
        }
    }

    /// `dispose()` — nothing to free by hand: the geometry and material go
    /// with the last handle on [`node`](Self::node).
    pub fn dispose(self) {}
}
