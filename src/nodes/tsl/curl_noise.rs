//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `examples/jsm/tsl/math/curlNoise.js`: Ashima's 3D simplex noise
//! (`snoise`), three independent samples of it (`snoiseVec3`) and their curl
//! (`curlNoise`), a divergence-free vector field. `webgpu_volume_fire` moves
//! its fire's density along it.
//!
//! Each of the module's four `Fn()`s carries a layout object, so three writes
//! each as a WGSL `fn` of its own, unnamed (`fn<N>` from its global counter),
//! and the port keeps one [`FnDef`] per thread so the builder emits each once,
//! as [`super::voronoi2d`] does. `snoise` reassigns two kinds of node that are
//! not variables in the JS (`i.assign( mod( i, 289. ) )` and `p0.mulAssign(
//! norm.x )`); TSL turns an assigned node into a variable, so the port takes
//! them as [`to_var`]. Gated against three's dump of
//! `tools/dump-pages/curl_noise.html` in `tests/nodes_curl_noise_wgsl.rs`.

use std::rc::Rc;

use super::{
    abs, block, call, dot, float, floor, inverse_sqrt, max, mod_, shader_fn, step, to_var, vec2,
    vec3_join, vec4, vec4_join,
};
use crate::nodes::node::{FnDef, Lazy, NodeRef, Type};

/// `permute( x )`: `mod( x.mul( x ).mul( 34. ).add( x ), 289. )`, the
/// permutation polynomial behind the simplex lattice's hash.
pub fn permute(x: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(None, vec![("x", Type::Vec4)], Type::Vec4, |args| {
                let x = &args[0];
                mod_(x.mul(x.clone()).mul(34.0).add(x.clone()), 289.0)
            })
        })
    });
    call(&def, vec![x.into()])
}

/// `snoise( v )`: 3D simplex noise at `v`, in about `[0, 1]` (three's
/// version returns `0.5 + 12 * …`, not Ashima's `[-1, 1]`).
pub fn snoise(v: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| c.get(|| shader_fn(None, vec![("v", Type::Vec3)], Type::F32, snoise_body)));
    call(&def, vec![v.into()])
}

fn snoise_body(args: &[NodeRef]) -> NodeRef {
    let v = &args[0];
    let c = float(1.0).div(vec2(6.0, 3.0));
    let d = vec4(0.0, 0.5, 1.0, 2.0);
    let i = to_var(None, floor(v.add(dot(v.clone(), c.swizzle("yyy")))));
    let x0 = v.sub(i.clone()).add(dot(i.clone(), c.swizzle("xxx")));
    let g = step(x0.swizzle("yzx"), x0.swizzle("xyz"));
    // `const l = sub( 1., g )`, read twice, but three's dump writes it out
    // inline at each read rather than as a value of its own, so it is built
    // once per read here.
    let l = || float(1.0).sub(g.clone());
    let i1 = g.swizzle("xyz").min(l().swizzle("zxy"));
    let i2 = max(g.swizzle("xyz"), l().swizzle("zxy"));
    let x1 = x0.sub(i1.clone()).add(c.x());
    let x2 = x0.sub(i2.clone()).add(c.y());
    let x3 = x0.sub(d.swizzle("yyy"));
    let wrap = i.assign(mod_(i.clone(), 289.0));
    let corner = |axis: fn(&NodeRef) -> NodeRef| {
        vec4_join(vec![float(0.0), axis(&i1), axis(&i2), float(1.0)])
    };
    let p = permute(
        permute(
            permute(i.z().add(corner(|n| n.z())))
                .add(i.y())
                .add(corner(|n| n.y())),
        )
        .add(i.x())
        .add(corner(|n| n.x())),
    );
    let ns = float(0.142857142857)
        .mul(d.swizzle("wyz"))
        .sub(d.swizzle("xzx"));
    let j = p.sub(float(49.0).mul(floor(p.mul(ns.z()).mul(ns.z()))));
    let x_ = floor(j.mul(ns.z()));
    let x = x_.mul(ns.x()).add(ns.swizzle("yyyy"));
    let y = floor(j.sub(float(7.0).mul(x_.clone())))
        .mul(ns.x())
        .add(ns.swizzle("yyyy"));
    let h = float(1.0).sub(abs(x.clone())).sub(abs(y.clone()));
    let b0 = vec4_join(vec![x.swizzle("xy"), y.swizzle("xy")]);
    let b1 = vec4_join(vec![x.swizzle("zw"), y.swizzle("zw")]);
    let sh = step(h.clone(), vec4(0.0, 0.0, 0.0, 0.0)).negate();
    let a0 = b0.swizzle("xzyw").add(
        floor(b0.clone())
            .mul(2.0)
            .add(1.0)
            .swizzle("xzyw")
            .mul(sh.swizzle("xxyy")),
    );
    let a1 = b1.swizzle("xzyw").add(
        floor(b1.clone())
            .mul(2.0)
            .add(1.0)
            .swizzle("xzyw")
            .mul(sh.swizzle("zzww")),
    );
    let p0 = to_var(None, vec3_join(vec![a0.swizzle("xy"), h.x()]));
    let p1 = to_var(None, vec3_join(vec![a0.swizzle("zw"), h.y()]));
    let p2 = to_var(None, vec3_join(vec![a1.swizzle("xy"), h.z()]));
    let p3 = to_var(None, vec3_join(vec![a1.swizzle("zw"), h.w()]));
    let norm = inverse_sqrt(vec4_join(vec![
        dot(p0.clone(), p0.clone()),
        dot(p1.clone(), p1.clone()),
        dot(p2.clone(), p2.clone()),
        dot(p3.clone(), p3.clone()),
    ]));
    let scale = vec![
        p0.mul_assign(norm.x()),
        p1.mul_assign(norm.y()),
        p2.mul_assign(norm.z()),
        p3.mul_assign(norm.w()),
    ];
    let m = max(
        float(0.6).sub(vec4_join(vec![
            dot(x0.clone(), x0.clone()),
            dot(x1.clone(), x1.clone()),
            dot(x2.clone(), x2.clone()),
            dot(x3.clone(), x3.clone()),
        ])),
        0.0,
    );
    let result = float(0.5).add(float(12.0).mul(dot(
        m.mul(m.clone()).mul(m.clone()),
        vec4_join(vec![dot(p0, x0), dot(p1, x1), dot(p2, x2), dot(p3, x3)]),
    )));
    let mut statements = vec![i.clone(), wrap];
    statements.extend(scale);
    block(statements, result)
}

/// `snoiseVec3( x )`: three simplex samples at offset coordinates, each
/// mapped to about `[-1, 1]`. Three's own grouping is kept: the first and
/// third samples scale their coordinate (`snoise( vec3( x ).mul( 2. ).sub( 1.
/// ) )`), the second scales its result.
pub fn snoise_vec3(x: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(None, vec![("x", Type::Vec3)], Type::Vec3, |args| {
                let x = &args[0];
                vec3_join(vec![
                    snoise(x.mul(2.0).sub(1.0)),
                    snoise(vec3_join(vec![
                        x.y().sub(19.1),
                        x.z().add(33.4),
                        x.x().add(47.2),
                    ]))
                    .mul(2.0)
                    .sub(1.0),
                    snoise(
                        vec3_join(vec![
                            x.z().add(74.2),
                            x.x().sub(124.5),
                            x.y().add(99.4),
                        ])
                        .mul(2.0)
                        .sub(1.0),
                    ),
                ])
            })
        })
    });
    call(&def, vec![x.into()])
}

/// `curlNoise( p )`: the curl of [`snoise_vec3`] by central differences
/// with a step of 0.1, a divergence-free field.
pub fn curl_noise(p: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(None, vec![("p", Type::Vec3)], Type::Vec3, |args| {
                let p = &args[0];
                let e = float(0.1);
                let dx = vec3_join(vec![e.clone(), float(0.0), float(0.0)]);
                let dy = vec3_join(vec![float(0.0), e.clone(), float(0.0)]);
                let dz = vec3_join(vec![float(0.0), float(0.0), e.clone()]);
                let p_x0 = snoise_vec3(p.sub(dx.clone()));
                let p_x1 = snoise_vec3(p.add(dx));
                let p_y0 = snoise_vec3(p.sub(dy.clone()));
                let p_y1 = snoise_vec3(p.add(dy));
                let p_z0 = snoise_vec3(p.sub(dz.clone()));
                let p_z1 = snoise_vec3(p.add(dz));
                let x = p_y1.z().sub(p_y0.z()).sub(p_z1.y()).add(p_z0.y());
                let y = p_z1.x().sub(p_z0.x()).sub(p_x1.z()).add(p_x0.z());
                let z = p_x1.y().sub(p_x0.y()).sub(p_y1.x()).add(p_y0.x());
                let divisor = float(1.0).div(float(2.0).mul(e));
                vec3_join(vec![x, y, z]).mul(divisor)
            })
        })
    });
    call(&def, vec![p.into()])
}
