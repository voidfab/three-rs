//! Port of `createSkyscraperMaterial()` and its shaders from
//! `three.js/examples/jsm/generators/city/SkyscraperGenerator.js`, and of
//! `bumpNormal()` from `examples/jsm/generators/city/CityGeneratorUtils.js`.
//!
//! Ported from three.js r187 (5f610f5), MIT; see `LICENSE-three.js`.
//!
//! The material is one `MeshStandardNodeMaterial` that reads the baked
//! per-vertex `partId` ([`PartId`](super::PartId)) and branches to every zone
//! of a [`SkyscraperGenerator`](super::SkyscraperGenerator) tower: procedural
//! terracotta brickwork on the walls and piers, dressed stone on the frames
//! and ornament, interior-mapped rooms and shops behind the glass, AC units,
//! storefronts and awnings, all weathered from world position. The node graph
//! is the JS's, built in the same order; the JS's `Fn()` shaders without a
//! layout (`interior`, `shopInterior`) are Rust functions that build their
//! graph inline at the call site, which is what such an `Fn()` call does, and
//! `valueNoise`, which has a layout, is a real WGSL `fn`.
//!
//! JavaScript arithmetic on plain numbers inside the shaders (`hw + 0.006`,
//! `Math.round( ( kx + ky * 7 + kz * 13 ) * 100 )`, the octave amplitudes) is
//! done here in `f64` before the constant enters the graph, as it is there.

use std::rc::Rc;

use super::skyscraper_generator::{PartId, BRICK_HEIGHT, BRICK_LENGTH};
use crate::materials::{MeshBasicNodeMaterial, MeshStandardNodeMaterial};
use crate::math::Color;
use crate::nodes::materialx::mx_fractal_noise_float;
use crate::nodes::node::FnDef;
use crate::nodes::tsl::{
    attribute, call, camera_position, color, cross, dot, dpdx, dpdy, float, floor, fract, fwidth,
    hash, length, mix, mod_float, model_world_matrix_inverse, normal_local, normal_view,
    normal_world_geometry, position_local, position_view, position_world, shader_fn, sign,
    smoothstep, step, to_var, to_varying, to_varying_flat, uint, uv, vec2_join, vec3, vec3_join,
    vec4_join,
};
use crate::nodes::{NodeRef, Type};

/// `varying( node ).setInterpolation( InterpolationSamplingType.FLAT,
/// InterpolationSamplingMode.EITHER )`: a varying the rasterizer does not
/// interpolate, so a per-face id or room never blends across a triangle.
fn flat_varying(value: NodeRef) -> NodeRef {
    to_varying_flat(value)
}

/// `bumpNormal( height )`: a derivative-based bump for a procedural,
/// world-space height field. The built-in `bumpMap` offsets the UV to read
/// its height, so it returns a zero gradient for a height keyed off world
/// position; this feeds the hardware screen-space derivatives of the height
/// into Mikkelsen's surface-gradient method so the relief perturbs the
/// normal.
pub fn bump_normal(height: impl Into<NodeRef>) -> NodeRef {
    let height = height.into();
    let dpdx_p = dpdx(position_view());
    let dpdy_p = dpdy(position_view());
    let r1 = cross(&dpdy_p, normal_view());
    let r2 = cross(normal_view(), &dpdx_p);
    let det = dot(&dpdx_p, &r1);
    let grad = sign(&det).mul(dpdx(&height).mul(&r1).add(dpdy(&height).mul(&r2)));

    det.abs().mul(normal_view()).sub(grad).normalize()
}

/// The room key both interiors hash from: `floor( roomCenter * 2 )` packed
/// into a `u32`, `.toVar()`.
fn room_key(room_center: &NodeRef) -> NodeRef {
    let cell = floor(room_center.mul(2.0));
    let offset = f64::from(1u32 << 21);
    let key = cell
        .x()
        .add(offset)
        .to_uint()
        .mul(uint(73_856_093))
        .bit_xor(cell.y().add(offset).to_uint().mul(uint(19_349_663)))
        .bit_xor(cell.z().add(offset).to_uint().mul(uint(83_492_791)));
    to_var(None, key)
}

/// `hash( kx, ky, kz )` of the interiors: `ihash( ckey + uint( round( ( kx +
/// ky * 7 + kz * 13 ) * 100 ) ) )`, the salt folded in JavaScript.
fn salted(ckey: &NodeRef, kx: f64, ky: f64, kz: f64) -> NodeRef {
    let salt = js_round((kx + ky * 7.0 + kz * 13.0) * 100.0);
    hash(ckey.add(uint(salt as u32)))
}

/// `rect( ax, ay, cx, cy, hw, hh )`: a panel mask on a face given its two
/// 0..1 coordinates.
fn rect(
    ax: &NodeRef,
    ay: &NodeRef,
    cx: impl Into<NodeRef>,
    cy: impl Into<NodeRef>,
    hw: f64,
    hh: f64,
) -> NodeRef {
    smoothstep(hw + 0.006, hw - 0.006, ax.sub(cx).abs()).mul(smoothstep(
        hh + 0.006,
        hh - 0.006,
        ay.sub(cy).abs(),
    ))
}

/// The view ray in a room's ( across, up, depth ) frame, shared by both
/// interiors: `( origin, dir )`.
fn room_ray(room_center: &NodeRef) -> (NodeRef, NodeRef) {
    // a per-face frame from the geometry normal ( holds on every facade,
    // including the 45° chamfer ): u runs across the face, v is up, n points
    // outward
    let n = normal_local();
    let up = vec3(0.0, 1.0, 0.0);
    let u_axis = cross(up, &n).normalize();

    // this pixel and the view ray, in the room's ( across, up, depth ) frame;
    // depth runs into the wall, so the ray's depth component is positive
    let d = position_local().sub(room_center);
    let cam_local = model_world_matrix_inverse()
        .mul(vec4_join(vec![camera_position(), float(1.0)]))
        .xyz();
    let ray_local = position_local().sub(cam_local).normalize();
    let origin = vec3_join(vec![dot(&d, &u_axis), d.y(), float(0.0)]);
    let dir = vec3_join(vec![
        dot(&ray_local, &u_axis),
        ray_local.y(),
        dot(&ray_local, &n).negate(),
    ]);
    (origin, dir)
}

/// `boxHit( bMin, bMax )`'s result.
struct BoxHit {
    t_n: NodeRef,
    p: NodeRef,
    hit: NodeRef,
    qb: NodeRef,
}

/// The nearest-surface state of an interior: `bestT`, `bestCol`,
/// `bestEmit`, and the ray `boxHit()` / `consider()` read.
struct Nearest {
    origin: NodeRef,
    dir: NodeRef,
    best_t: NodeRef,
    best_col: NodeRef,
    best_emit: NodeRef,
}

impl Nearest {
    /// `boxHit( bMin, bMax )`: a solid axis-aligned box in room space, and
    /// its near face.
    fn box_hit(&self, b_min: NodeRef, b_max: NodeRef) -> BoxHit {
        let ta = b_min.sub(&self.origin).div(&self.dir);
        let tb = b_max.sub(&self.origin).div(&self.dir);
        let lo = ta.min(&tb);
        let hi = ta.max(&tb);
        let t_n = lo.x().max(lo.y()).max(lo.z());
        let p = self.origin.add(self.dir.mul(&t_n));
        let hit = hi
            .x()
            .min(hi.y())
            .min(hi.z())
            .greater_than(&t_n)
            .and(t_n.greater_than(0.0));
        let qb = p.sub(&b_min).div(b_max.sub(&b_min));
        BoxHit { t_n, p, hit, qb }
    }

    /// `consider( h, tN, c, emit )`: keeps whichever surface the ray meets
    /// first.
    fn consider(&mut self, h: NodeRef, t_n: &NodeRef, c: NodeRef, emit: f64) {
        let near = h.and(t_n.less_than(&self.best_t));
        self.best_col = near.select(c, &self.best_col);
        self.best_emit = near.select(float(emit), &self.best_emit);
        self.best_t = near.select(t_n, &self.best_t);
    }
}

/// The far side of the room box the ray exits ( slab method ), its hit
/// point, its 0..1 position inside the room, and which face it is on.
struct Shell {
    t: NodeRef,
    hit: NodeRef,
    q: NodeRef,
    on_back: NodeRef,
    on_ceil: NodeRef,
    on_floor: NodeRef,
}

fn shell(origin: &NodeRef, dir: &NodeRef, box_min: &NodeRef, box_max: &NodeRef) -> Shell {
    let t_far = box_min
        .sub(origin)
        .div(dir)
        .max(box_max.sub(origin).div(dir));
    let t = t_far.x().min(t_far.y()).min(t_far.z());
    let hit = origin.add(dir.mul(&t));
    let q = hit.sub(box_min).div(box_max.sub(box_min)); // 0..1 inside the room
    Shell {
        on_back: q.z().greater_than(0.998),
        on_ceil: q.y().greater_than(0.998),
        on_floor: q.y().less_than(0.002),
        t,
        hit,
        q,
    }
}

/// The soft corner shading of both interiors: darken the hit toward the
/// room's edges, the two in-plane axes picked by the face the ray exits.
fn shell_ao(s: &Shell) -> NodeRef {
    let ao_band = 0.15;
    let ao_edge =
        |a: NodeRef| smoothstep(0.0, ao_band, &a).mul(smoothstep(0.0, ao_band, a.one_minus()));
    let q = &s.q;
    let edge_ao = s.on_back.select(
        ao_edge(q.x()).mul(ao_edge(q.y())),
        s.on_floor.or(&s.on_ceil).select(
            ao_edge(q.x()).mul(ao_edge(q.z())),
            ao_edge(q.y()).mul(ao_edge(q.z())),
        ),
    );
    mix(float(0.72), float(1.0), edge_ao)
}

/// `interior()`: fakes a furnished room behind each glass pane — the view ray
/// cast into the pane's room box, the walls, floor, ceiling and a few
/// furniture pieces it meets shaded procedurally, keyed off a per-room hash.
/// Returns `vec4( colour, lit )`.
fn interior() -> NodeRef {
    // flat so floor() below can't split one pane across two cell ids
    let room_center = flat_varying(attribute("roomCenter", Type::Vec3));
    let room_size = attribute("roomSize", Type::Vec2);

    let (origin, dir) = room_ray(&room_center);

    // the room box: the pane-wide × ceiling-height front rectangle, set back
    // behind the glass and run a little deeper than it is tall
    let setback = float(0.1); // the room starts just behind the glass
    let box_max = vec3_join(vec![
        room_size.x().mul(0.5),
        room_size.y().mul(0.5),
        setback.add(room_size.y().mul(1.55)),
    ]);
    let box_min = vec3_join(vec![
        box_max.x().negate(),
        box_max.y().negate(),
        setback.clone(),
    ]);
    let s = shell(&origin, &dir, &box_min, &box_max);
    let q = s.q.clone();

    // per-room key for a portable integer hash
    let ckey = room_key(&room_center);
    let hash3 = |kx: f64, ky: f64, kz: f64| salted(&ckey, kx, ky, kz);
    let seed = hash3(12.9898, 78.233, 37.719);
    let seed2 = hash3(39.346, 11.135, 83.155);
    let lit = step(0.8, hash3(63.21, 9.17, 51.43)); // ~20% of rooms have the lights on

    // each room's bulb colour: mostly warm, a minority cool
    let warm_light = mix(color(0xffb845), color(0xffe49c), hash3(27.1, 4.9, 61.7));
    let cool_light = mix(color(0xdfe8ff), color(0x9fb6ff), hash3(8.3, 51.2, 17.6));
    let light_col = hash3(44.7, 19.3, 6.1)
        .greater_than(0.88)
        .select(cool_light, warm_light); // ~12% of lit rooms run cool

    // depth falloff ( darker toward the back )
    let depth = room_size.y().mul(1.55);
    let falloff_at = |z: NodeRef| {
        mix(
            float(1.0),
            float(0.42),
            z.sub(&setback).div(&depth).clamp(0.0, 1.0),
        )
    };

    // --- the room shell: walls, floor, ceiling, back wall, with flat fittings ----

    // muted plaster, picked per room, with a darker skirting board along the wall foot
    let wall = mix(color(0x9a8b73), color(0x6f7a82), &seed);
    let wall = mix(&wall, color(0xb9ad97), seed2.mul(0.6));
    let wall_col = mix(&wall, wall.mul(0.5), smoothstep(0.05, 0.04, q.y()));

    // floorboards with a thin seam every few, and a centred rug
    let seam = step(0.94, fract(q.x().mul(6.0)));
    let boards = mix(color(0x4a3320), color(0x6a4c30), &seed).mul(seam.mul(0.3).one_minus());
    let rug = mix(color(0x7a3b32), color(0x3a5760), &seed2);
    let floor_col = mix(
        boards,
        rug,
        rect(&q.x(), &q.z(), 0.5, 0.62, 0.3, 0.26).mul(0.9),
    );

    // ceiling, lighter than the walls, with a round overhead light in the middle
    let lamp = smoothstep(
        0.16,
        0.13,
        length(vec2_join(vec![q.x().sub(0.5), q.z().sub(0.5)])),
    );
    let ceil_col = mix(
        mix(&wall, color(0xffffff), 0.5),
        light_col.mul(mix(float(1.0), float(4.5), &lit)),
        lamp,
    );

    // back wall: a panelled door to one side, and a framed picture on the
    // opposite half
    let door_x = mix(float(0.22), float(0.78), &seed);
    let door = mix(color(0x5a4631), color(0x39383c), step(0.5, &seed2));
    let pic_x = door_x.less_than(0.5).select(
        mix(float(0.68), float(0.82), &seed2),
        mix(float(0.18), float(0.32), &seed2),
    );
    let pic_col = mix(color(0x2c3a4a), color(0x7a5a3a), hash3(5.1, 9.2, 3.3));
    let back_col = mix(
        &wall_col,
        door,
        rect(&q.x(), &q.y(), &door_x, 0.33, 0.085, 0.35),
    );
    let back_col = mix(
        back_col,
        color(0x141210),
        rect(&q.x(), &q.y(), &pic_x, 0.56, 0.075, 0.085),
    ); // dark frame
    let back_col = mix(
        back_col,
        pic_col,
        rect(&q.x(), &q.y(), &pic_x, 0.56, 0.055, 0.065),
    ); // the picture

    let shell_col = s.on_back.select(
        back_col,
        s.on_ceil
            .select(ceil_col, s.on_floor.select(floor_col, &wall_col)),
    );

    let shell_ao = shell_ao(&s);

    // --- nearest surface: the shell, then any furniture block that lies closer ----
    let mut near = Nearest {
        origin: origin.clone(),
        dir: dir.clone(),
        best_t: s.t.clone(),
        best_col: shell_col.mul(shell_ao).mul(falloff_at(s.hit.z())),
        best_emit: float(1.0), // shell and fittings emit fully, curtains far less
    };

    let half_u = box_max.x();
    let floor_y = box_min.y();
    let ceil_y = box_max.y();
    let back_z = box_max.z();
    let mid_z = setback.add(depth.mul(0.5)); // room centre, in depth

    // a low table near the middle of the room
    let t_cx = mix(float(-0.6), float(0.6), &seed);
    let t_cz = mid_z.add(mix(float(-0.4), float(0.5), &seed2));
    let tbl = near.box_hit(
        vec3_join(vec![t_cx.sub(0.6), floor_y.clone(), t_cz.sub(0.35)]),
        vec3_join(vec![t_cx.add(0.6), floor_y.add(0.42), t_cz.add(0.35)]),
    );
    let tbl_col = mix(color(0x4a3526), color(0x6b4a30), &seed2).mul(
        tbl.qb
            .y()
            .greater_than(0.94)
            .select(float(1.25), float(0.8)),
    );
    near.consider(tbl.hit, &tbl.t_n, tbl_col.mul(falloff_at(tbl.p.z())), 1.0);

    // a wide low sofa against the back wall, facing the window
    let sofa_cx = mix(half_u.mul(-0.3), half_u.mul(0.3), &seed2);
    let sofa = near.box_hit(
        vec3_join(vec![sofa_cx.sub(1.1), floor_y.clone(), back_z.sub(0.95)]),
        vec3_join(vec![
            sofa_cx.add(1.1),
            floor_y.add(mix(float(0.8), float(0.9), &seed)),
            back_z.sub(0.1),
        ]),
    );
    let sofa_col = mix(color(0x5a4a3a), color(0x42566a), &seed).mul(
        sofa.qb
            .y()
            .greater_than(0.9)
            .select(float(1.12), float(0.85)),
    );
    near.consider(
        sofa.hit,
        &sofa.t_n,
        sofa_col.mul(falloff_at(sofa.p.z())),
        1.0,
    );

    // tall wardrobes in the back corners — each side stands in some rooms
    let wardrobe = |near: &mut Nearest, cx: NodeRef, gate: NodeRef, h: NodeRef| {
        let w = near.box_hit(
            vec3_join(vec![cx.sub(0.5), floor_y.clone(), back_z.sub(0.7)]),
            vec3_join(vec![cx.add(0.5), floor_y.add(h), back_z.sub(0.1)]),
        );
        let c = mix(color(0x3a2c22), color(0x55473a), &seed)
            .mul(w.qb.y().greater_than(0.94).select(float(1.2), float(0.82)));
        near.consider(w.hit.and(gate), &w.t_n, c.mul(falloff_at(w.p.z())), 1.0);
    };

    wardrobe(
        &mut near,
        half_u.mul(-0.82),
        hash3(7.3, 2.1, 9.9).greater_than(0.4),
        mix(float(1.7), float(2.3), &seed),
    );
    wardrobe(
        &mut near,
        half_u.mul(0.82),
        hash3(3.7, 8.4, 1.5).greater_than(0.4),
        mix(float(1.7), float(2.3), &seed2),
    );

    // curtains hung just inside the glass: drapes drawn part-way in from each
    // side, the fabric picked per room from a muted domestic palette
    let swatch = |a: u32, b: u32| mix(color(a), color(b), &seed2);
    let pick = hash3(22.4, 6.7, 91.2).mul(6.0); // 0..6, one bucket per family
    let fabric = swatch(0xcabfa6, 0xd8cdb8); // cream
    let fabric = pick
        .greater_than(1.0)
        .select(swatch(0x8a7a64, 0x9b8c72), fabric); // beige / taupe
    let fabric = pick
        .greater_than(2.0)
        .select(swatch(0x706a64, 0x837d76), fabric); // warm grey
    let fabric = pick
        .greater_than(3.0)
        .select(swatch(0x5f7079, 0x6f818b), fabric); // dusty blue
    let fabric = pick
        .greater_than(4.0)
        .select(swatch(0x6c7558, 0x79835f), fabric); // sage green
    let fabric = pick
        .greater_than(5.0)
        .select(swatch(0x8c5a44, 0x9a6a52), fabric); // faded terracotta
    let drape = |near: &mut Nearest, b_min: NodeRef, b_max: NodeRef, gate: NodeRef| {
        let h = near.box_hit(b_min, b_max);
        let pleat = fabric.mul(mix(float(0.78), float(1.12), fract(h.p.x().mul(2.5)))); // soft vertical pleats
                                                                                        // a drape only transmits a little of the room's glow
        near.consider(h.hit.and(gate), &h.t_n, pleat.mul(falloff_at(h.p.z())), 0.2);
    };

    let cz0 = setback.clone();
    let cz1 = setback.add(0.12);
    // drape widths, biased narrow ( squared ) and each capped at half the room width
    let s_l = smoothstep(0.3, 1.0, &seed);
    let s_r = smoothstep(0.3, 1.0, &seed2);
    let lw = half_u.mul(s_l.mul(&s_l)); // left drape width ( 0 below seed 0.3 )
    let rw = half_u.mul(s_r.mul(&s_r)); // right drape width
    drape(
        &mut near,
        vec3_join(vec![half_u.negate(), floor_y.clone(), cz0.clone()]),
        vec3_join(vec![half_u.negate().add(&lw), ceil_y.clone(), cz1.clone()]),
        lw.greater_than(0.05),
    );
    drape(
        &mut near,
        vec3_join(vec![half_u.sub(&rw), floor_y.clone(), cz0]),
        vec3_join(vec![half_u.clone(), ceil_y, cz1]),
        rw.greater_than(0.05),
    );

    // lit rooms read brighter and take on their bulb's colour
    let warmth = mix(vec3(1.0, 1.0, 1.0), &light_col, lit.mul(0.85));
    vec4_join(vec![
        near.best_col
            .mul(warmth)
            .mul(mix(float(1.0), float(1.3), &lit)),
        lit.mul(&near.best_emit),
    ])
}

/// `shopInterior()`: the ground-floor shops' interior mapping — the same box
/// raymarch as [`interior`], dressed as retail space ( tile floor,
/// troffer-lit ceiling, stocked shelving, a sales counter and a window
/// display ). Returns `vec4( colour, lit )`.
fn shop_interior() -> NodeRef {
    let room_center = flat_varying(attribute("roomCenter", Type::Vec3));
    let room_size = attribute("roomSize", Type::Vec2);

    let (origin, dir) = room_ray(&room_center);

    // the shop box: retail runs deeper than the flats above
    let setback = float(0.1);
    let depth = room_size.y().mul(2.4);
    let box_max = vec3_join(vec![
        room_size.x().mul(0.5),
        room_size.y().mul(0.5),
        setback.add(&depth),
    ]);
    let box_min = vec3_join(vec![
        box_max.x().negate(),
        box_max.y().negate(),
        setback.clone(),
    ]);
    let s = shell(&origin, &dir, &box_min, &box_max);
    let q = s.q.clone();

    // per-shop key + hash, the same scheme as interior()
    let ckey = room_key(&room_center);
    let hash3 = |kx: f64, ky: f64, kz: f64| salted(&ckey, kx, ky, kz);
    let seed = hash3(12.9898, 78.233, 37.719);
    let seed2 = hash3(39.346, 11.135, 83.155);

    let lit = step(0.18, hash3(63.21, 9.17, 51.43)); // most shops trade with the lights on
    let market = step(0.45, hash3(71.7, 23.9, 8.3)); // shelf-stocked store, else a sparser showroom

    // retail lighting: mostly cool fluorescent / LED whites, a warm halogen minority
    let cool_light = mix(color(0xeef2f6), color(0xdfe8ff), hash3(8.3, 51.2, 17.6));
    let warm_light = mix(color(0xffd9a0), color(0xffeacb), hash3(27.1, 4.9, 61.7));
    let light_col = hash3(44.7, 19.3, 6.1)
        .greater_than(0.65)
        .select(warm_light, cool_light);

    // depth falloff: a lit shop carries its lighting deep into the room
    let falloff_at = |z: NodeRef| {
        mix(
            float(1.0),
            mix(float(0.25), float(0.6), &lit),
            z.sub(&setback).div(&depth).clamp(0.0, 1.0),
        )
    };

    // merchandise: a goods colour per shelf cell, from a compact retail palette
    let goods = |k: NodeRef| {
        let pick = k.mul(6.0);
        let c = color(0x9e3d33); // red
        let c = pick.greater_than(1.0).select(color(0xb2802f), c); // amber
        let c = pick.greater_than(2.0).select(color(0x3d6b4f), c); // green
        let c = pick.greater_than(3.0).select(color(0x35578a), c); // blue
        let c = pick.greater_than(4.0).select(color(0xd6d0c4), c); // white
        pick.greater_than(5.0).select(color(0x2b2830), c) // black
    };

    // a stocked shelf unit over ( ax, ay ) in 0..1
    let shelf_board = mix(color(0x6b5a43), color(0xcfccc4), step(0.5, &seed2)); // wood or white metal, per shop
    let shelves = |ax: NodeRef, ay: NodeRef, cols: NodeRef, salt: u32| {
        let bands = 4.0;
        let cell_key = ckey
            .add(uint(salt))
            .add(floor(ax.mul(&cols)).to_uint().mul(uint(197)))
            .add(floor(ay.mul(bands)).to_uint().mul(uint(4099)));
        let ch = hash(&cell_key);
        let ch2 = hash(cell_key.add(uint(1)));
        let gx = fract(ax.mul(&cols));
        let gy = fract(ay.mul(bands));
        let item = step(0.08, &gy)
            .mul(step(&gy, mix(float(0.4), float(0.85), fract(ch2.mul(5.0)))))
            .mul(step(
                gx.sub(0.5).abs(),
                mix(float(0.26), float(0.46), fract(ch2.mul(13.0))),
            ))
            .mul(step(0.15, &ch2)); // the odd cell sits empty
        let stocked = mix(color(0x211e1b), goods(ch), item); // dark backing behind the goods
        mix(stocked, &shelf_board, step(&gy, 0.08))
    };

    // --- the shop shell -----------------------------------------------------

    // light retail paint
    let wall_col = mix(color(0xd8d2c6), color(0xbfb9ae), &seed);

    // floor: pale terrazzo tile with dark seams, or a checker for the odd deli / diner
    let tile_seam = step(0.93, fract(q.x().mul(8.0))).max(step(0.93, fract(q.z().mul(10.0))));
    let terrazzo =
        mix(color(0xb5afa2), color(0x958f83), &seed2).mul(tile_seam.mul(0.35).one_minus());
    let checker = mix(
        color(0x24262a),
        color(0xcfccc2),
        mod_float(floor(q.x().mul(8.0)).add(floor(q.z().mul(10.0))), 2.0),
    );
    let floor_col = hash3(5.7, 33.1, 2.9)
        .greater_than(0.75)
        .select(checker, terrazzo);

    // ceiling: a suspended white grid whose recessed troffer panels carry the light
    let tx = fract(q.x().mul(3.0)).sub(0.5).abs();
    let tz = fract(q.z().mul(4.0)).sub(0.5).abs();
    let troffer = step(tx, 0.3).mul(step(tz, 0.15));
    let ceil_col = mix(
        color(0xe9e6df),
        light_col.mul(mix(float(0.5), float(6.0), &lit)),
        troffer,
    );

    // back wall: a market is shelved wall to wall; a boutique hangs a framed
    // poster on its brand-painted wall
    let poster_x = mix(float(0.3), float(0.7), &seed);
    let showroom = mix(goods(seed2.clone()), &wall_col, 0.45);
    let showroom = mix(
        showroom,
        color(0xe8e4da),
        rect(&q.x(), &q.y(), &poster_x, 0.62, 0.1, 0.14),
    ); // the mat
    let showroom = mix(
        showroom,
        goods(hash3(3.1, 44.2, 7.7)),
        rect(&q.x(), &q.y(), &poster_x, 0.62, 0.075, 0.1).mul(0.85),
    ); // the artwork
    let back_col = market.select(shelves(q.x(), q.y(), room_size.x().mul(2.5), 31), showroom);

    // side walls: markets shelve those too
    let side_col = market.select(shelves(q.z(), q.y(), depth.mul(2.5), 57), &wall_col);

    let shell_col = s.on_back.select(
        back_col,
        s.on_ceil
            .select(ceil_col, s.on_floor.select(floor_col, side_col)),
    );

    let shell_ao = shell_ao(&s);

    // --- nearest surface: the shell, then any fitting that lies closer ------

    let mut near = Nearest {
        origin: origin.clone(),
        dir: dir.clone(),
        best_t: s.t.clone(),
        best_col: shell_col.mul(shell_ao).mul(falloff_at(s.hit.z())),
        best_emit: float(1.0),
    };

    let half_u = box_max.x();
    let floor_y = box_min.y();
    let ceil_y = box_max.y();
    let back_z = box_max.z();

    // the window display: a low platform just inside the glass, dressed with
    // a few pedestals, each topped by an item of merchandise
    let plat = near.box_hit(
        vec3_join(vec![
            half_u.negate().add(0.15),
            floor_y.clone(),
            setback.add(0.06),
        ]),
        vec3_join(vec![half_u.sub(0.15), floor_y.add(0.4), setback.add(0.95)]),
    );
    let plat_col = plat
        .qb
        .y()
        .greater_than(0.93)
        .select(color(0xd9d4c8), color(0x35302a)); // a light top on a dark plinth
    near.consider(
        plat.hit,
        &plat.t_n,
        plat_col.mul(falloff_at(plat.p.z())),
        1.0,
    );

    for i in 0..3 {
        let i_f = f64::from(i);
        let g = hash3(9.1 + i_f, 17.3, 40.7);
        let g2 = hash3(4.7, 29.1 + i_f, 13.9);
        let cx = half_u.mul((i_f - 1.0) * 0.62);
        let h = mix(float(0.5), float(1.2), &g);
        let w = mix(float(0.16), float(0.3), &g2);
        let ped = near.box_hit(
            vec3_join(vec![cx.sub(&w), floor_y.add(0.4), setback.add(0.25)]),
            vec3_join(vec![
                cx.add(&w),
                floor_y.add(0.4).add(h),
                setback.add(0.25).add(w.mul(2.0)),
            ]),
        );
        let ped_col = ped
            .qb
            .y()
            .greater_than(0.6)
            .select(goods(g), color(0xdad5cb)); // the item rides a light pedestal
        near.consider(
            ped.hit.and(g2.greater_than(0.15)),
            &ped.t_n,
            ped_col.mul(falloff_at(ped.p.z())),
            1.0,
        );
    }

    // the sales counter, standing mid-shop toward one side
    let mid_z = setback.add(depth.mul(0.5));
    let c_cx = mix(half_u.negate().add(0.7), half_u.sub(0.7), step(0.5, &seed));
    let counter = near.box_hit(
        vec3_join(vec![c_cx.sub(0.75), floor_y.clone(), mid_z.clone()]),
        vec3_join(vec![c_cx.add(0.75), floor_y.add(1.0), mid_z.add(0.65)]),
    );
    let counter_col = mix(color(0x4a4036), color(0x2c333a), &seed2).mul(
        counter
            .qb
            .y()
            .greater_than(0.92)
            .select(float(1.3), float(0.85)),
    );
    near.consider(
        counter.hit,
        &counter.t_n,
        counter_col.mul(falloff_at(counter.p.z())),
        1.0,
    );

    // markets run a central gondola shelf down the aisle, stocked like the walls
    let gz0 = setback.add(1.2);
    let gz1 = back_z.sub(1.2);
    let gond = near.box_hit(
        vec3_join(vec![float(-0.45), floor_y.clone(), gz0.clone()]),
        vec3_join(vec![float(0.45), floor_y.add(1.5), gz1.clone()]),
    );
    let gond_col = shelves(
        gond.p.z().sub(&gz0).div(gz1.sub(&gz0)),
        gond.qb.y(),
        float(8.0),
        91,
    );
    near.consider(
        gond.hit.and(market.greater_than(0.5)),
        &gond.t_n,
        gond_col.mul(falloff_at(gond.p.z())),
        1.0,
    );

    // some dark shops pull a steel roller grille down just inside the glass
    let grille = near.box_hit(
        vec3_join(vec![half_u.negate(), floor_y.clone(), setback.clone()]),
        vec3_join(vec![half_u.clone(), ceil_y, setback.add(0.05)]),
    );
    let grille_col = mix(
        color(0x4c5158),
        color(0x191b1e),
        step(0.62, fract(grille.p.y().mul(7.0))),
    ); // slats over shadowed gaps
    let closed = lit.one_minus().mul(step(0.45, hash3(15.9, 3.3, 27.5)));
    near.consider(
        grille.hit.and(closed.greater_than(0.5)),
        &grille.t_n,
        grille_col.mul(0.8),
        0.0,
    );

    // a trading shop glows with its retail lighting; a closed one sits dim
    let warmth = mix(vec3(1.0, 1.0, 1.0), &light_col, lit.mul(0.6));
    vec4_join(vec![
        near.best_col
            .mul(warmth)
            .mul(mix(float(0.45), float(1.5), &lit)),
        lit.mul(&near.best_emit),
    ])
}

thread_local! {
    /// `valueNoise`'s `Fn()` with its layout: one WGSL `fn` shared by every
    /// call.
    static VALUE_NOISE: Rc<FnDef> = value_noise_def();
}

/// `valueNoise( p )`: cheap value noise ( ~[ -1, 1 ] ), integer-hashed to
/// stay stable across drivers.
fn value_noise_def() -> Rc<FnDef> {
    shader_fn(
        Some("valueNoise"),
        vec![("p", Type::Vec3)],
        Type::F32,
        |args| {
            let p = &args[0];
            let i = floor(p);
            let f = fract(p);
            let u = f.mul(&f).mul(f.mul(-2.0).add(3.0)); // 3f2 - 2f3 smooth interpolation
            let offset = f64::from(1u32 << 20);
            let corner = |ox: f64, oy: f64, oz: f64| {
                let c = i.add(vec3(ox, oy, oz));
                hash(
                    c.x()
                        .add(offset)
                        .to_uint()
                        .mul(uint(73_856_093))
                        .bit_xor(c.y().add(offset).to_uint().mul(uint(19_349_663)))
                        .bit_xor(c.z().add(offset).to_uint().mul(uint(83_492_791))),
                )
            };

            let x00 = mix(corner(0.0, 0.0, 0.0), corner(1.0, 0.0, 0.0), u.x());
            let x10 = mix(corner(0.0, 1.0, 0.0), corner(1.0, 1.0, 0.0), u.x());
            let x01 = mix(corner(0.0, 0.0, 1.0), corner(1.0, 0.0, 1.0), u.x());
            let x11 = mix(corner(0.0, 1.0, 1.0), corner(1.0, 1.0, 1.0), u.x());
            mix(mix(x00, x10, u.y()), mix(x01, x11, u.y()), u.z())
                .mul(2.0)
                .sub(1.0)
        },
    )
}

fn value_noise(p: NodeRef) -> NodeRef {
    VALUE_NOISE.with(|def| call(def, vec![p]))
}

/// `valueFractal( p, octaves )`: fBm of [`value_noise`], amplitude halving
/// and frequency doubling, unrolled.
fn value_fractal(p: NodeRef, octaves: u32) -> NodeRef {
    let mut sum = value_noise(p.clone());
    let (mut amp, mut freq) = (0.5, 2.0);
    for _ in 1..octaves {
        sum = sum.add(value_noise(p.mul(freq)).mul(amp));
        amp *= 0.5;
        freq *= 2.0;
    }
    sum
}

/// `mx_fractal_noise_float( position, octaves )` with its defaults
/// (lacunarity 2, diminish 0.5, amplitude 1).
fn fractal_noise(position: NodeRef, octaves: i32) -> NodeRef {
    mx_fractal_noise_float(position, octaves, 2.0, 0.5, 1.0)
}

/// `createSkyscraperMaterial( buildingBase )`: the facade material — a
/// single `MeshStandardNodeMaterial` that reads the baked per-vertex
/// `partId` and reproduces every zone, all dressed with world-space
/// weathering. `building_base` is the tower's flat masonry colour as a node:
/// a `uniform( Color )` for a single tower, or a per-fragment palette pick
/// for a city; `None` is `color( 0xc6c0b2 )`.
pub fn create_skyscraper_material(building_base: Option<NodeRef>) -> MeshBasicNodeMaterial {
    let building_base = building_base.unwrap_or_else(|| color(0xc6c0b2));
    let soot = color(0x4a4236);

    // broad weathering, all driven from world position: a slow tonal drift, a
    // fine clay mottle, and sooty vertical streaks that pool low down

    let tone = to_varying(None, fractal_noise(position_world().mul(0.03), 2)).mul(0.18); // very low frequency: evaluated per vertex
    let mottle = value_noise(position_world().mul(0.7)).mul(0.06);
    let pw = position_world();
    let streak = fractal_noise(
        vec3_join(vec![pw.x().mul(1.5), pw.y().mul(0.04), pw.z().mul(1.5)]),
        2,
    );
    let dirt = smoothstep(-0.1, 0.45, streak)
        .mul(smoothstep(210.0, 0.0, pw.y()))
        .mul(0.6);

    // procedural terracotta brickwork in running bond, keyed off the
    // building-local position so the coursing anchors to each tower

    let brick_h = BRICK_HEIGHT;
    let brick_l = BRICK_LENGTH;
    let mortar = 0.010; // joint width, in metres

    let nrm = normal_world_geometry().abs();
    let ngeo = normal_world_geometry();
    let pl = position_local();
    let across = pl.x().mul(ngeo.z()).sub(pl.z().mul(ngeo.x()));
    let row_coord = pl.y().div(brick_h);
    let course_row = floor(&row_coord);
    let col_coord = across
        .div(brick_l)
        .add(mod_float(&course_row, 2.0).mul(0.5)); // half-brick stagger per row

    // anti-aliased mortar ( the "pristine grid" trick )
    let m_u = mortar / (2.0 * brick_l);
    let m_v = mortar / (2.0 * brick_h);
    let dd_u = nrm
        .z()
        .mul(fwidth(pw.x()))
        .add(nrm.x().mul(fwidth(pw.z())))
        .div(brick_l)
        .clamp(1e-6, 0.5);
    let dd_v = fwidth(&row_coord).clamp(1e-6, 0.5);
    let dist_u = float(0.5).sub(fract(&col_coord).sub(0.5).abs());
    let dist_v = float(0.5).sub(fract(&row_coord).sub(0.5).abs());
    let draw_u = dd_u.max(m_u);
    let draw_v = dd_v.max(m_v);
    let line_u = smoothstep(draw_u.add(&dd_u), draw_u.sub(&dd_u), &dist_u)
        .mul(float(m_u).div(&draw_u).min(1.0));
    let line_v = smoothstep(draw_v.add(&dd_v), draw_v.sub(&dd_v), &dist_v)
        .mul(float(m_v).div(&draw_v).min(1.0));
    let wall_facing = smoothstep(0.7, 0.45, nrm.y()); // brick only on vertical walls
    let joint = line_u.max(line_v).mul(&wall_facing);

    let offset16 = f64::from(1u32 << 16);
    let brick_key = course_row
        .add(offset16)
        .to_uint()
        .mul(uint(73_856_093))
        .bit_xor(
            floor(&col_coord)
                .add(offset16)
                .to_uint()
                .mul(uint(19_349_663)),
        );
    let brick_key = to_var(None, brick_key);
    let brick_rnd = hash(&brick_key);
    let brick_rnd2 = hash(brick_key.add(uint(1))); // independent per-brick hash for hue

    // soft brick relief for the bump: each brick a gently domed mound falling
    // to the recessed mortar over a bevel widened to at least a screen pixel
    let bevel = 0.008;
    let texel = length(fwidth(position_world())); // on-screen size of a surface pixel
    let lod_bevel = texel.mul(1.5).max(bevel);
    let brick_face = smoothstep(0.0, &lod_bevel, dist_u.mul(brick_l))
        .mul(smoothstep(0.0, &lod_bevel, dist_v.mul(brick_h)))
        .mul(&wall_facing);
    let relief_height = brick_face.mul(0.003);
    let rough = value_noise(position_world().mul(0.5))
        .mul(0.08)
        .add(0.82)
        .add(joint.mul(0.12));

    // the merged geometry carries a per-vertex partId; this material reads it
    // and branches to reproduce each zone

    let part_id = flat_varying(attribute("partId", Type::F32)); // flat: a per-face id must not interpolate
    let is = |id: PartId| part_id.equal(f64::from(id.value()));
    let is_glass = is(PartId::Glass);
    let is_frame = is(PartId::Frame);
    let is_ornament = is(PartId::Ornament);
    let is_ac = is(PartId::Ac);
    let is_shop_glass = is(PartId::ShopGlass);
    let is_store = is(PartId::Store);
    let is_awning = is(PartId::Awning);

    // stone zones: brick + weathering on the building's colour, lightened for
    // piers / ornament and darkened for window frames
    let lighten = is(PartId::Pier).select(float(0.12), is_ornament.select(float(0.2), float(0.0)));
    let per_brick = float(1.0)
        .add(&tone)
        .add(&mottle)
        .add(brick_rnd.sub(0.5).mul(0.14));
    // per-brick warm/cool shift
    let warm_cool = brick_rnd2.sub(0.5).mul(0.14);
    let brick_shift = vec3_join(vec![
        float(1.0).add(&warm_cool),
        float(1.0),
        float(1.0).sub(&warm_cool),
    ]);
    let tint = mix(&building_base, color(0xffffff), lighten)
        .mul(per_brick)
        .mul(brick_shift);
    let masonry = mix(&tint, tint.mul(0.6), &joint); // recessed joints read darker
                                                     // roofs / ledges get a gentler, larger-scale grime, confined to those
                                                     // surfaces by a branch
    let roof_mask = wall_facing.one_minus();
    let roof_grime = roof_mask.greater_than(0.0).select(
        smoothstep(0.0, 0.55, value_fractal(position_world().mul(0.025), 3)).mul(0.22),
        float(0.0),
    );
    let stone_color = mix(masonry, &soot, mix(&dirt, roof_grime, &roof_mask));

    // glass: the interior-mapped room is the base colour; shopfronts march
    // their own retail interior ( select compiles to a branch, so only one
    // raymarch runs per fragment ). toVar so the result is shared by colour and
    // emissive
    let room = to_var(None, is_shop_glass.select(shop_interior(), interior()));

    // grimy glazing: the room shows through, muted by a dusty film and dirt
    // pooled along the bottom of each pane, plus a baseline haze
    let film_noise = fractal_noise(
        vec3_join(vec![pw.x().mul(1.3), pw.y().mul(0.06), pw.z().mul(1.3)]),
        2,
    );
    let dust_streak = smoothstep(-0.15, 0.5, film_noise).mul(0.45);
    let pooled = smoothstep(0.32, 0.0, uv().y()).mul(0.4);
    let grime = float(0.64).add(&dust_streak).add(&pooled).clamp(0.0, 0.95);
    let glass_mottle = value_fractal(position_world().mul(0.3), 2)
        .mul(0.5)
        .add(0.5);
    let dirty_glass = mix(color(0x13161a), color(0x232b31), glass_mottle);

    // dirt scatters the reflection too: rougher where grime pools at the sills
    let glass_rough = float(0.16).add(pooled.mul(0.45)).add(dust_streak.mul(0.2));

    // window frames are smooth dressed stone, not brick
    let frame_color = building_base.mul(0.55);

    // finials / ornament: smooth dressed stone ( lightened ), not brick
    let ornament_color = mix(&building_base, color(0xffffff), 0.22).mul(float(1.0).add(&tone));
    // window AC units: a louvered white-plastic box, grimier toward the base
    let ac_uv = uv();
    let ac_vent = smoothstep(0.65, 0.4, normal_world_geometry().y().abs()); // 1 on the vented sides
    let ac_detail = smoothstep(0.08, 0.015, &texel); // louvers fade out before a slat nears a pixel
    let ac_louver = ac_vent.mul(ac_detail);

    // plastic shell: off-white, some units dingier / yellowed than others
    let ac_dinge = value_noise(position_world().mul(0.4)).mul(0.5).add(0.5); // ~per-unit
    let ac_paint = mix(color(0xf2f1ec), color(0xcfccc2), &ac_dinge)
        .add(value_noise(position_world().mul(5.0)).mul(0.04));

    // a darker recessed grille panel inset into the lighter cabinet
    let ac_grille = smoothstep(0.06, 0.14, ac_uv.x())
        .mul(smoothstep(0.94, 0.86, ac_uv.x()))
        .mul(smoothstep(0.12, 0.2, ac_uv.y()))
        .mul(smoothstep(0.96, 0.88, ac_uv.y()))
        .mul(ac_louver);
    let ac_slats = fract(ac_uv.y().mul(6.0)); // bold louvers
    let ac_fin = mix(float(0.82), float(1.04), &ac_slats);
    let ac_body = ac_paint.mul(mix(float(1.0), ac_fin.mul(0.42), &ac_grille)); // cabinet light; grille dark grey

    // grey-brown condensate grime streaking the lower edge
    let ac_streak = value_fractal(
        vec3_join(vec![pw.x().mul(6.0), pw.y().mul(0.5), pw.z().mul(6.0)]),
        3,
    )
    .mul(0.5)
    .add(0.5);
    let ac_grime = smoothstep(0.4, 0.0, ac_uv.y())
        .mul(ac_streak)
        .mul(ac_dinge.add(0.3));
    let ac_color = mix(ac_body, color(0x6f685a), ac_grime.mul(0.5));

    // recessed grille ( louver fins ) relief and a slightly rougher base
    let ac_relief = ac_grille.mul(ac_slats.mul(0.012).sub(0.01));
    let ac_rough = float(0.52).add(ac_grille.mul(0.08));

    // --- storefronts --------------------------------------------------------

    // display glazing: upper-floor and shop panes both show the raymarched
    // room; the room-free tint / backing / film are selected here and the room
    // composited a single time below
    let shop_film = float(0.14).add(dust_streak.mul(0.22));
    let glass_tint = is_shop_glass.select(color(0xccd4cf), color(0xb6c6bf)); // shop daylight vs the upper soda-lime green
    let glass_back = is_shop_glass.select(color(0x161a1e), dirty_glass);
    let glass_film = is_shop_glass.select(shop_film, &grime);
    let glazing_color = mix(room.xyz().mul(glass_tint), glass_back, glass_film);
    let glazing_emit = is_shop_glass.select(float(2.0), float(2.2).mul(grime.mul(0.6).one_minus())); // lit-room glow weight

    // bulkhead and signboard: a dark painted storefront frame
    let store_color = mix(building_base.mul(0.3), color(0x24201c), 0.5);

    // awning fabric, one canvas colour per shop, from a coarse street-cell hash
    let awn_cell = floor(vec2_join(vec![pw.x(), pw.z()]).mul(0.2));
    let awn_pick = hash(
        awn_cell
            .x()
            .add(offset16)
            .to_uint()
            .mul(uint(73_856_093))
            .bit_xor(awn_cell.y().add(offset16).to_uint().mul(uint(19_349_663))),
    )
    .mul(5.0);
    let awning_color = color(0x6a2f2f); // maroon
    let awning_color = awn_pick
        .greater_than(1.0)
        .select(color(0x244a32), awning_color); // green
    let awning_color = awn_pick
        .greater_than(2.0)
        .select(color(0x22384f), awning_color); // navy
    let awning_color = awn_pick
        .greater_than(3.0)
        .select(color(0x5a5e58), awning_color); // grey
    let awning_color = awn_pick
        .greater_than(4.0)
        .select(color(0x201f22), awning_color); // black

    let is_glazing = is_glass.or(&is_shop_glass); // upper panes and shopfronts share the room compositing

    // `new MeshStandardNodeMaterial()`: white, roughness 1, metalness 0.
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    material.color_node = Some(is_glazing.select(
        glazing_color,
        is_store.select(
            store_color,
            is_awning.select(
                awning_color,
                is_frame.select(
                    frame_color,
                    is_ornament.select(ornament_color, is_ac.select(ac_color, stone_color)),
                ),
            ),
        ),
    ));
    // glass roughness rides on its grime, so dirty panes scatter the reflection
    material.roughness_node = Some(is_shop_glass.select(
        float(0.14),
        is_awning.select(
            float(0.85),
            is_store.select(
                float(0.6),
                is_glass.select(
                    glass_rough,
                    is_ornament.select(float(0.8), is_ac.select(ac_rough, rough)),
                ),
            ),
        ),
    ));
    material.metalness_node = Some(float(0.0)); // all dielectric
                                                // lit rooms / shops glow through the panes
    material.emissive_node =
        Some(is_glazing.select(room.xyz().mul(room.w()).mul(glazing_emit), color(0x000000)));
    // glass / frames / ornament / storefronts stay flat; AC has its own louvers
    material.normal_node = Some(bump_normal(
        is_glass
            .or(&is_frame)
            .or(&is_ornament)
            .or(&is_shop_glass)
            .or(&is_store)
            .or(&is_awning)
            .select(float(0.0), is_ac.select(ac_relief, relief_height)),
    ));

    material
}

/// `Math.round()`: halves toward +∞.
fn js_round(x: f64) -> f64 {
    let r = x.floor();
    if x - r >= 0.5 {
        r + 1.0
    } else {
        r
    }
}
