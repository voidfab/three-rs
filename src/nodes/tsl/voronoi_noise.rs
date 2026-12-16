//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `examples/jsm/tsl/math/voronoiNoise.js`: animated 2D and 3D
//! Voronoi noise (after <https://www.shadertoy.com/view/MslGD8>), whose
//! feature points orbit inside their cells so the pattern morphs over time.
//! `webgpu_backdrop_water` draws its water and its caustics with them.
//!
//! Each of the module's four `Fn()`s is declared with a layout object (`{ p:
//! 'vec2', time: 'float', return: 'float' }`), so three writes each as a WGSL
//! `fn` of its own, `hash2d` / `hash3d` called from inside `voronoi2d` /
//! `voronoi3d`. They are module-level constants in three, one function per
//! shader however many call sites; the port keeps one [`FnDef`] per thread for
//! the same reason (the builder emits a function once per `FnDef`). A layout
//! object carries no name, so three names each `fn<N>` from its global
//! counter, and the port leaves them unnamed for its builder's `fn<N>` too.
//! Gated against three's dump of `webgpu_backdrop_water` (`m10`, `m12`) in
//! `tests/nodes_display_wgsl.rs`.

use std::rc::Rc;

use super::{
    block, call, dot, float, int, loop_options, shader_fn, to_const, to_var, two_pi, vec2_join,
    vec3_join,
};
use crate::nodes::node::{FnDef, Lazy, NodeRef, Type};

/// `hash2d( p )`: a pseudo-random `vec2` in `[0, 1]` from a coordinate,
/// `fract( sin( vec2( dot( p, vec2( 127.1, 311.7 ) ), dot( p, vec2( 269.5,
/// 183.3 ) ) ) ).mul( 18.5453 ) )`.
pub fn voronoi_hash2d(p: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(None, vec![("p", Type::Vec2)], Type::Vec2, |args| {
                let p = &args[0];
                vec2_join(vec![
                    dot(p.clone(), super::vec2(127.1, 311.7)),
                    dot(p.clone(), super::vec2(269.5, 183.3)),
                ])
                .sin()
                .mul(18.5453)
                .fract()
            })
        })
    });
    call(&def, vec![p.into()])
}

/// `hash3d( p )`: a pseudo-random `vec3` in `[0, 1]` from a coordinate.
pub fn voronoi_hash3d(p: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(None, vec![("p", Type::Vec3)], Type::Vec3, |args| {
                let p = &args[0];
                vec3_join(vec![
                    dot(p.clone(), super::vec3(127.1, 311.7, 74.7)),
                    dot(p.clone(), super::vec3(269.5, 183.3, 246.1)),
                    dot(p.clone(), super::vec3(113.5, 271.9, 124.6)),
                ])
                .sin()
                .mul(18.5453)
                .fract()
            })
        })
    });
    call(&def, vec![p.into()])
}

/// One cell's contribution, shared by both noises: `const r = g.sub( f ).add(
/// sin( time.add( o.mul( TWO_PI ) ) ).mul( 0.5 ).add( 0.5 ) ); minDist.assign(
/// min( minDist, dot( r, r ) ) )`.
fn cell(g: NodeRef, f: &NodeRef, o: NodeRef, time: &NodeRef, min_dist: &NodeRef) -> NodeRef {
    let r = g
        .sub(f.clone())
        .add(time.add(o.mul(two_pi())).sin().mul(0.5).add(0.5));
    min_dist.assign(min_dist.min(dot(r.clone(), r)))
}

/// `voronoi2d( p, time )`: the squared distance from `p` to the closest
/// feature point of the nine cells round it, roughly in `[0, 1]`.
pub fn voronoi2d(p: impl Into<NodeRef>, time: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(
                None,
                vec![("p", Type::Vec2), ("time", Type::F32)],
                Type::F32,
                |args| {
                    let (p, time) = (&args[0], &args[1]);
                    let n = to_const(None, p.floor());
                    let f = to_const(None, p.fract());
                    let min_dist = to_var(None, float(8.0));

                    // `Loop( { start: int( - 1 ), end: int( 1 ), name: 'x',
                    // condition: '<=' } )`, and the same for `y` inside it.
                    let outer = loop_options("x", Type::I32, int(-1), int(1), "<=", |x| {
                        vec![loop_options("y", Type::I32, int(-1), int(1), "<=", |y| {
                            let g =
                                to_const(None, vec2_join(vec![x.to(Type::F32), y.to(Type::F32)]));
                            let o = to_const(None, voronoi_hash2d(n.add(g.clone())));
                            vec![g.clone(), o.clone(), cell(g, &f, o, time, &min_dist)]
                        })]
                    });

                    block(vec![n, f.clone(), min_dist.clone(), outer], min_dist)
                },
            )
        })
    });
    call(&def, vec![p.into(), time.into()])
}

/// `voronoi3d( p, time )`: [`voronoi2d`] over a volume, the 27 cells round
/// `p`, so the pattern needs no projection onto a surface.
pub fn voronoi3d(p: impl Into<NodeRef>, time: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(
                None,
                vec![("p", Type::Vec3), ("time", Type::F32)],
                Type::F32,
                |args| {
                    let (p, time) = (&args[0], &args[1]);
                    let n = to_const(None, p.floor());
                    let f = to_const(None, p.fract());
                    let min_dist = to_var(None, float(8.0));

                    let outer = loop_options("x", Type::I32, int(-1), int(1), "<=", |x| {
                        vec![loop_options("y", Type::I32, int(-1), int(1), "<=", |y| {
                            vec![loop_options("z", Type::I32, int(-1), int(1), "<=", |z| {
                                let g = to_const(
                                    None,
                                    vec3_join(vec![
                                        x.to(Type::F32),
                                        y.to(Type::F32),
                                        z.to(Type::F32),
                                    ]),
                                );
                                let o = to_const(None, voronoi_hash3d(n.add(g.clone())));
                                vec![g.clone(), o.clone(), cell(g, &f, o, time, &min_dist)]
                            })]
                        })]
                    });

                    block(vec![n, f.clone(), min_dist.clone(), outer], min_dist)
                },
            )
        })
    });
    call(&def, vec![p.into(), time.into()])
}
