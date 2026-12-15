//! Port of `three.js/examples/jsm/generators/TreeGenerator.js` — a procedural
//! tree skeleton (trunk, branches and twigs, each swept as a tapered tube)
//! baked into one indexed [`BufferGeometry`], and `createTreeMaterial()`, its
//! bark material.
//!
//! Ported from three.js r187 (5f610f5), MIT; see `LICENSE-three.js`.
//!
//! The walk is the JS one in the same order: the same mulberry32 stream drawn
//! at the same points, the same parallel-transport frame, the same
//! golden-angle roll and pipe-model radius, on `f64` (JavaScript's only number
//! type) with the vertices stored as `f32`, as the JS stores them in a
//! `Float32Array`. `tests/addons_tree_generator.rs` holds the port to three's
//! class run under node, for three's defaults and for the ten trees
//! `webgpu_custom_fog_scattering` grows.
//!
//! # The builder
//!
//! The JS keeps the overrides in `this.parameters` and fills the rest from
//! `TreeGenerator.defaults` at `build()`; a `set<Param>()` is generated for
//! every default. The port keeps every value in one [`TreeParameters`], which
//! starts as the defaults, and writes the setters out: the same effect, since
//! a JS override always wins over its default.

use std::f64::consts::PI;
use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, Index, ObjectRef};
use crate::materials::{MeshBasicNodeMaterial, MeshStandardNodeMaterial};
use crate::math::{Color, Vector3};
use crate::nodes::materialx::mx_fractal_noise_float;
use crate::nodes::tsl::{color, float, position_local, vec3};
use crate::nodes::NodeRef;
use crate::objects::Mesh;

/// `GOLDEN_ANGLE`, `Math.PI * ( 3 - Math.sqrt( 5 ) )` ( 137.5° ): rolling
/// each sibling branch by this much around the parent axis spreads them like
/// a real stem, so they never line up.
const GOLDEN_ANGLE: f64 = PI * (3.0 - 2.236_067_977_499_79);
/// `DEG2RAD`, `Math.PI / 180`.
const DEG2RAD: f64 = PI / 180.0;
/// `TAU`, `Math.PI * 2`.
const TAU: f64 = PI * 2.0;
/// `UP`.
const UP: Vector3 = Vector3 {
    x: 0.0,
    y: 1.0,
    z: 0.0,
};

/// `TreeGenerator.defaults`, and every value a builder has changed.
///
/// The per-level lists are indexed by recursion level and clamp to their last
/// entry, as the JS's `p.children[ Math.min( level, p.children.length - 1 ) ]`.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeParameters {
    /// `seed`, the mulberry32 seed; `0` acts as `1`.
    pub seed: u32,
    /// `levels`, the recursion depth: trunk, branch, twig, sub-twig.
    pub levels: u32,
    /// `children`, sub-branches per level.
    pub children: Vec<u32>,
    /// `branchAngle`, degrees a child tilts off its parent axis, per level.
    pub branch_angle: Vec<f64>,
    /// `angleVariance`, degrees of random jitter on the branch angle.
    pub angle_variance: f64,
    /// `lengthRatio`, child length / parent length.
    pub length_ratio: f64,
    /// `lengthVariance`, fractional variation in child length.
    pub length_variance: f64,
    /// `branchLengthFalloff`, shortens children toward the tip of their parent.
    pub branch_length_falloff: f64,
    /// `trunkLength`, in world units; sets the tree's height.
    pub trunk_length: f64,
    /// `trunkRadius`, the base radius of the trunk.
    pub trunk_radius: f64,
    /// `taper`: a branch thins to `1 - taper` of its base radius along itself.
    pub taper: f64,
    /// `taperCurve`: below 1 keeps the bole full then tapers; 1 is a cone.
    pub taper_curve: f64,
    /// `rootFlare`, how much the trunk swells at the very base.
    pub root_flare: f64,
    /// `flareFrac`, the fraction of the trunk the flare acts over.
    pub flare_frac: f64,
    /// `radiusExponent`, the pipe model's exponent.
    pub radius_exponent: f64,
    /// `minRadius`, the floor so twigs don't taper to a sliver.
    pub min_radius: f64,
    /// `minLength`: branches shorter than this stop recursing.
    pub min_length: f64,
    /// `droop`, gravity sag per branch; the trunk stays upright.
    pub droop: f64,
    /// `upPull`, phototropism: 0 a bare spread cone, 1 straight up.
    pub up_pull: f64,
    /// `gnarl`, per-level random wobble on each tube segment.
    pub gnarl: Vec<f64>,
    /// `radialSegments`, ring vertices around a tube (one fewer per level).
    pub radial_segments: u32,
    /// `sectionLength`, world units per tube segment.
    pub section_length: f64,
    /// `childStart`, the fraction up a sub-branch before children appear.
    pub child_start: f64,
    /// `trunkClear`, the fraction of the trunk kept bare below the crown.
    pub trunk_clear: f64,
}

impl Default for TreeParameters {
    /// `TreeGenerator.defaults`.
    fn default() -> Self {
        Self {
            seed: 1,
            levels: 4,
            children: vec![3, 12, 8],
            branch_angle: vec![38.0, 50.0, 58.0],
            angle_variance: 14.0,
            length_ratio: 0.62,
            length_variance: 0.0,
            branch_length_falloff: 0.0,
            trunk_length: 9.0,
            trunk_radius: 0.42,
            taper: 0.55,
            taper_curve: 0.7,
            root_flare: 0.6,
            flare_frac: 0.18,
            radius_exponent: 2.3,
            min_radius: 0.05,
            min_length: 0.6,
            droop: 0.05,
            up_pull: 0.3,
            gnarl: vec![0.05, 0.16, 0.26, 0.32],
            radial_segments: 6,
            section_length: 1.3,
            child_start: 0.12,
            trunk_clear: 0.25,
        }
    }
}

/// `TreeGenerator`: grows a procedural tree skeleton and bakes it into one
/// indexed [`BufferGeometry`] (position and normal only), ready to instance
/// into a forest. Branches only; foliage is a separate layer.
///
/// Deterministic for a given `seed`. Each [`build`](Self::build) returns a
/// fresh mesh the caller owns, so one generator can be re-parametrised and
/// built again to grow a varied stand.
#[derive(Clone)]
pub struct TreeGenerator {
    /// `generator.material`; `None` builds with [`create_tree_material`].
    pub material: Option<MeshBasicNodeMaterial>,
    /// The parameters `build()` reads.
    pub parameters: TreeParameters,
}

macro_rules! setters {
    ($($(#[$doc:meta])* $setter:ident => $field:ident: $ty:ty;)*) => {
        $(
            $(#[$doc])*
            pub fn $setter(&mut self, value: $ty) -> &mut Self {
                self.parameters.$field = value;
                self
            }
        )*
    };
}

impl TreeGenerator {
    /// `new TreeGenerator( material = null )`.
    pub fn new(material: Option<MeshBasicNodeMaterial>) -> Self {
        Self {
            material,
            parameters: TreeParameters::default(),
        }
    }

    setters! {
        /// `setSeed()`.
        set_seed => seed: u32;
        /// `setLevels()`.
        set_levels => levels: u32;
        /// `setChildren()`.
        set_children => children: Vec<u32>;
        /// `setBranchAngle()`, degrees per level.
        set_branch_angle => branch_angle: Vec<f64>;
        /// `setAngleVariance()`, degrees.
        set_angle_variance => angle_variance: f64;
        /// `setLengthRatio()`.
        set_length_ratio => length_ratio: f64;
        /// `setLengthVariance()`.
        set_length_variance => length_variance: f64;
        /// `setBranchLengthFalloff()`.
        set_branch_length_falloff => branch_length_falloff: f64;
        /// `setTrunkLength()`.
        set_trunk_length => trunk_length: f64;
        /// `setTrunkRadius()`.
        set_trunk_radius => trunk_radius: f64;
        /// `setTaper()`.
        set_taper => taper: f64;
        /// `setTaperCurve()`.
        set_taper_curve => taper_curve: f64;
        /// `setRootFlare()`.
        set_root_flare => root_flare: f64;
        /// `setFlareFrac()`.
        set_flare_frac => flare_frac: f64;
        /// `setRadiusExponent()`.
        set_radius_exponent => radius_exponent: f64;
        /// `setMinRadius()`.
        set_min_radius => min_radius: f64;
        /// `setMinLength()`.
        set_min_length => min_length: f64;
        /// `setDroop()`.
        set_droop => droop: f64;
        /// `setUpPull()`.
        set_up_pull => up_pull: f64;
        /// `setGnarl()`, per level.
        set_gnarl => gnarl: Vec<f64>;
        /// `setRadialSegments()`.
        set_radial_segments => radial_segments: u32;
        /// `setSectionLength()`.
        set_section_length => section_length: f64;
        /// `setChildStart()`.
        set_child_start => child_start: f64;
        /// `setTrunkClear()`.
        set_trunk_clear => trunk_clear: f64;
    }

    /// The geometry [`build`](Self::build) puts in its mesh:
    /// `growBranch()` from the origin straight up, then `createGeometry()`.
    pub fn build_geometry(&self) -> BufferGeometry {
        let p = &self.parameters;
        let mut random = Mulberry32::new(p.seed);
        let mut tubes = Vec::new();
        grow_branch(
            &mut tubes,
            Vector3::ZERO,
            UP,
            p.trunk_length,
            p.trunk_radius,
            0,
            p,
            &mut random,
        );
        create_geometry(&tubes)
    }

    /// `build()`: a new [`Mesh`] named `Tree` over a fresh geometry, with the
    /// generator's material or, without one, [`create_tree_material`]'s.
    pub fn build(&self) -> ObjectRef {
        let geometry = Rc::new(self.build_geometry());
        let material = self
            .material
            .clone()
            .unwrap_or_else(|| create_tree_material(TreeMaterialParameters::default()));
        let mesh = Mesh::new(geometry, material);
        mesh.borrow_mut().name = "Tree".to_string();
        mesh
    }
}

/// One ring of a tube: `{ pos, tangent, normal, radius }`.
#[derive(Clone, Copy)]
struct Ring {
    pos: Vector3,
    tangent: Vector3,
    normal: Vector3,
    radius: f64,
}

/// `{ rings, radial }`.
struct Tube {
    rings: Vec<Ring>,
    radial: usize,
}

/// The JS's `p.list[ Math.min( level, p.list.length - 1 ) ]`.
fn at_level<T: Copy>(list: &[T], level: usize) -> T {
    list[level.min(list.len() - 1)]
}

/// `growBranch( tubes, base, dir, length, baseRadius, level, p, random )`:
/// one branch as a gently curved, tapered tube, then its children.
///
/// The tube is swept with a parallel-transport frame (rotated by the same
/// rotation that bends the tangent each step) so it never twists. Children
/// fork off the upper part of the branch by the pipe model.
#[allow(clippy::too_many_arguments)] // the JS signature, argument for argument
fn grow_branch(
    tubes: &mut Vec<Tube>,
    base: Vector3,
    dir: Vector3,
    length: f64,
    base_radius: f64,
    level: usize,
    p: &TreeParameters,
    random: &mut Mulberry32,
) {
    // ring count tracks length
    let sections = js_round(length / p.section_length).clamp(3.0, 24.0) as usize;
    let radial = (p.radial_segments as usize).saturating_sub(level).max(3);
    let step = length / sections as f64;
    let gnarl = at_level(&p.gnarl, level);
    // the trunk carries a clean bole below its crown
    let start = if level == 0 {
        p.trunk_clear
    } else {
        p.child_start
    };

    let mut tangent = dir;
    tangent.normalize();
    let mut normal = perpendicular(&tangent);

    let mut rings = Vec::with_capacity(sections + 1);
    let mut pos = base;

    for s in 0..=sections {
        let t = s as f64 / sections as f64;

        // non-linear taper down to ( 1 - taper ) of the base, with a flared
        // root on the trunk
        let mut radius = base_radius * ((1.0 - p.taper) + p.taper * (1.0 - t).powf(p.taper_curve));
        if level == 0 && p.root_flare > 0.0 {
            let flare = js_max(0.0, (p.flare_frac - t) / p.flare_frac);
            // sharp knee, confined to the base
            radius *= 1.0 + p.root_flare * flare * flare * flare;
        }

        rings.push(Ring {
            pos,
            tangent,
            normal,
            radius,
        });

        if s < sections {
            let mut next = tangent;
            next.x += (random.next() * 2.0 - 1.0) * gnarl;
            next.y += (random.next() * 2.0 - 1.0) * gnarl;
            next.z += (random.next() * 2.0 - 1.0) * gnarl;
            if level > 0 {
                // branches sag; the trunk stays vertical
                next.y -= p.droop * step;
            }
            next.normalize();

            // keep the frame torsion-free
            transport(&tangent, &next, &mut normal);
            pos.add_scaled_vector(&next, step);
            tangent = next;
        }
    }

    tubes.push(Tube {
        rings: rings.clone(),
        radial,
    });

    if level as i64 >= i64::from(p.levels) - 1 || length < p.min_length {
        return;
    }

    // fork: children spread along the upper branch, each tilted off the local
    // tangent, rolled by the golden angle, and much thinner than the parent
    // ( pipe model )

    let n = at_level(&p.children, level);
    let angle = at_level(&p.branch_angle, level);
    let n_f = f64::from(n);
    let pipe_drop = (1.0 / n_f).powf(1.0 / p.radius_exponent);

    for i in 0..n {
        let i_f = f64::from(i);
        let t = start + (i_f + 0.5 + (random.next() - 0.5) * 0.6) / n_f * (1.0 - start);
        let ring = ring_at(&rings, t);

        let tilt = (angle + (random.next() * 2.0 - 1.0) * p.angle_variance) * DEG2RAD;
        let roll = i_f * GOLDEN_ANGLE + (random.next() * 2.0 - 1.0) * 0.4;

        // tilt off a perpendicular axis FIRST, then roll about the parent
        // axis, then pull back toward the light ( else the roll sends half
        // the children downward )
        let mut child_dir = ring.tangent;
        child_dir
            .apply_axis_angle(&ring.normal, tilt)
            .apply_axis_angle(&ring.tangent, roll);
        if p.up_pull > 0.0 {
            child_dir.lerp(&UP, p.up_pull).normalize();
        }

        // the pipe-model drop, but never fatter than the wood it leaves nor
        // below the floor
        let child_base = js_max(p.min_radius, js_min(base_radius * pipe_drop, ring.radius));

        let mut child_length = length * p.length_ratio * (1.0 - p.branch_length_falloff * t);
        if p.length_variance > 0.0 {
            child_length *= 1.0 + (random.next() * 2.0 - 1.0) * p.length_variance;
        }

        grow_branch(
            tubes,
            ring.pos,
            child_dir,
            child_length,
            child_base,
            level + 1,
            p,
            random,
        );
    }
}

/// `perpendicular( v )`: a unit vector perpendicular to `v`, crossed with the
/// least-aligned axis.
fn perpendicular(v: &Vector3) -> Vector3 {
    let a = if v.x.abs() < 0.9 {
        Vector3::new(1.0, 0.0, 0.0)
    } else {
        Vector3::new(0.0, 1.0, 0.0)
    };
    let mut out = Vector3::ZERO;
    out.cross_vectors(v, &a).normalize();
    out
}

/// `transport( t0, t1, n )`: rotates the frame vector `n` by the rotation
/// that maps tangent `t0` onto `t1`.
fn transport(t0: &Vector3, t1: &Vector3, n: &mut Vector3) {
    let mut axis = Vector3::ZERO;
    axis.cross_vectors(t0, t1);
    let sin = axis.length();
    if sin < 1e-6 {
        // already parallel
        return;
    }
    axis.divide_scalar(sin);
    n.apply_axis_angle(&axis, sin.atan2(t0.dot(t1)));
}

/// `ringAt( rings, t )`: the branch frame at fraction `t` (0..1), for
/// spawning a child.
fn ring_at(rings: &[Ring], t: f64) -> Ring {
    let f = js_max(0.0, js_min(0.999, t)) * (rings.len() - 1) as f64;
    let i = f.floor();
    let frac = f - i;
    let a = rings[i as usize];
    let b = rings[i as usize + 1];

    let mut pos = a.pos;
    pos.lerp(&b.pos, frac);
    let mut tangent = a.tangent;
    tangent.lerp(&b.tangent, frac).normalize();
    let mut normal = a.normal;
    normal.lerp(&b.normal, frac).normalize();
    Ring {
        pos,
        tangent,
        normal,
        radius: a.radius + (b.radius - a.radius) * frac,
    }
}

/// `createGeometry( tubes )`: each ring vertex written once, adjacent rings
/// joined with indexed triangles. The index is `Uint32` above 65535
/// vertices, else `Uint16`, as the JS picks its typed array.
fn create_geometry(tubes: &[Tube]) -> BufferGeometry {
    let mut vertex_count = 0;
    let mut index_count = 0;
    for tube in tubes {
        vertex_count += tube.rings.len() * tube.radial;
        index_count += (tube.rings.len() - 1) * tube.radial * 6;
    }

    let mut positions = Vec::with_capacity(vertex_count * 3);
    let mut normals = Vec::with_capacity(vertex_count * 3);
    let mut indices: Vec<u32> = Vec::with_capacity(index_count);
    let mut binormal = Vector3::ZERO;

    let mut vertex_offset = 0;

    for Tube { rings, radial } in tubes {
        let radial = *radial;
        for ring in rings {
            binormal.cross_vectors(&ring.tangent, &ring.normal);

            for j in 0..radial {
                let angle = j as f64 / radial as f64 * TAU;
                let c = angle.cos();
                let s = angle.sin();
                let nx = c * ring.normal.x + s * binormal.x;
                let ny = c * ring.normal.y + s * binormal.y;
                let nz = c * ring.normal.z + s * binormal.z;

                positions.push((ring.pos.x + nx * ring.radius) as f32);
                positions.push((ring.pos.y + ny * ring.radius) as f32);
                positions.push((ring.pos.z + nz * ring.radius) as f32);
                normals.push(nx as f32);
                normals.push(ny as f32);
                normals.push(nz as f32);
            }
        }

        for r in 0..rings.len() - 1 {
            let a = (vertex_offset + r * radial) as u32;
            let b = a + radial as u32;

            for j in 0..radial as u32 {
                // wrap the seam back to the first vertex
                let next = (j + 1) % radial as u32;

                indices.extend_from_slice(&[a + j, b + next, b + j, a + j, a + next, b + next]);
            }
        }

        vertex_offset += rings.len() * radial;
    }

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(positions, 3));
    geometry.set_attribute("normal", BufferAttribute::new(normals, 3));
    geometry.set_index_attribute(if vertex_count > 65535 {
        Index::U32(indices)
    } else {
        Index::U16(indices.into_iter().map(|i| i as u16).collect())
    });
    // `geometry.computeBoundingSphere()`: the port computes bounds on demand
    // from the position attribute and caches them, so there is nothing to
    // store here.
    geometry
}

/// `createRandom( seed )`, mulberry32: `( seed >>> 0 ) || 1`, then the JS
/// body in 32-bit wrapping arithmetic, which is what `| 0`, `Math.imul` and
/// `>>> 0` compute.
pub(super) struct Mulberry32 {
    s: u32,
}

impl Mulberry32 {
    pub(super) fn new(seed: u32) -> Self {
        Self {
            s: if seed == 0 { 1 } else { seed },
        }
    }

    pub(super) fn next(&mut self) -> f64 {
        self.s = self.s.wrapping_add(0x6D2B_79F5);
        let s = self.s;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// `Math.round()`: halves round toward +∞, unlike `f64::round`.
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `Math.max()` of two numbers (neither is NaN here).
fn js_max(a: f64, b: f64) -> f64 {
    if a > b {
        a
    } else {
        b
    }
}

/// `Math.min()` of two numbers (neither is NaN here).
fn js_min(a: f64, b: f64) -> f64 {
    if a < b {
        a
    } else {
        b
    }
}

/// `createTreeMaterial( parameters )`'s parameters.
#[derive(Clone, Default)]
pub struct TreeMaterialParameters {
    /// `barkColor`: a colour node (`color( 0x302c28 )`, or any TSL node);
    /// `None` is `color( 0x4b3a2b )`.
    pub bark_color: Option<NodeRef>,
    /// `barkScale`; `None` is `vec3( 2.5, 0.4, 2.5 )`.
    pub bark_scale: Option<Vector3>,
}

/// `createTreeMaterial( parameters )`: a simple bark material for a
/// [`TreeGenerator`] mesh — a low-saturation brown with a faint,
/// vertically-stretched grain, so trunks read near-black against bright fog.
///
/// ```js
/// const grain = mx_fractal_noise_float( positionLocal.mul( barkScale ), 3 ).mul( 0.18 );
/// material.colorNode = barkColor.mul( grain.add( 0.9 ) );
/// material.roughnessNode = float( 0.95 );
/// material.metalnessNode = float( 0 );
/// ```
pub fn create_tree_material(parameters: TreeMaterialParameters) -> MeshStandardNodeMaterial {
    let bark_color = parameters.bark_color.unwrap_or_else(|| color(0x4b3a2b));

    // `new MeshStandardNodeMaterial()`: white, roughness 1, metalness 0.
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    let bark_scale = match parameters.bark_scale {
        Some(v) => NodeRef::from(v),
        None => vec3(2.5, 0.4, 2.5),
    };
    // `mx_fractal_noise_float( position, 3 )`: lacunarity 2, diminish 0.5,
    // amplitude 1 are its defaults.
    let grain =
        mx_fractal_noise_float(position_local().mul(bark_scale), 3, 2.0, 0.5, 1.0).mul(0.18);
    material.color_node = Some(bark_color.mul(grain.add(0.9)));
    material.roughness_node = Some(float(0.95));
    material.metalness_node = Some(float(0.0));
    material
}
