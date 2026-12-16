//! What the clustered-lights kernel wrote: `_lightIndexes` read back after the
//! page's first frame and checked against the same binning done on the CPU.
//!
//! The graded image is a weak gate for the kernel: a list holding only one of
//! a cluster's lights still lights most of the floor. This catches that (the
//! port once declared the kernel's `index` inside the light loop, so every
//! cluster held at most its last light) and any other wrong list:
//!
//! - **each list is the lights that reach the cluster**, in light order, at
//!   most 64, read from the same lights texture, slice ranges and camera
//!   uniforms the kernel read, with the sphere-AABB test done in `f64`; a
//!   light within a hair of a cluster's box may land on either side, so a
//!   handful of lists may differ by one light and no more;
//! - **a list is a prefix**: one-based light indexes, rising, then zeros only.

use three_rs::addons::clustered_lighting::ClusteredLightsNode;
use three_rs::Matrix4;

#[path = "../examples/webgpu_lights_clustered.rs"]
#[allow(dead_code)]
mod page;

const MAX_PER_CLUSTER: usize = 64;
const Z_SLICES: u32 = 24;

fn mul_point(m: &Matrix4, p: [f64; 3]) -> [f64; 3] {
    let e = &m.elements;
    [
        e[0] * p[0] + e[4] * p[1] + e[8] * p[2] + e[12],
        e[1] * p[0] + e[5] * p[1] + e[9] * p[2] + e[13],
        e[2] * p[0] + e[6] * p[1] + e[10] * p[2] + e[14],
    ]
}

/// The kernel's body for cluster `index`, on the CPU: the light numbers (one
/// based) it lists, and the nearest any tested light came to the box's edge
/// (`|dist² − r²|`, for telling a boundary case from a bug).
#[allow(clippy::too_many_arguments)]
fn bin(
    index: u32,
    (nx, ny): (u32, u32),
    view: &Matrix4,
    projection: &Matrix4,
    (near, far): (f64, f64),
    lights: &[f32],
    z_ranges: &[f32],
    max_lights: usize,
) -> (Vec<i32>, f64) {
    let (cx, cy, cz) = (index % nx, (index / nx) % ny, index / (nx * ny));
    let inv_fx = 1.0 / projection.elements[0];
    let inv_fy = 1.0 / projection.elements[5];
    let ndc_x_min = f64::from(cx) * 2.0 / f64::from(nx) - 1.0;
    let ndc_x_max = f64::from(cx + 1) * 2.0 / f64::from(nx) - 1.0;
    let ndc_y_max = 1.0 - f64::from(cy) * 2.0 / f64::from(ny);
    let ndc_y_min = 1.0 - f64::from(cy + 1) * 2.0 / f64::from(ny);
    let ratio = far / near;
    let z_near = -(near * ratio.powf(f64::from(cz) / f64::from(Z_SLICES)));
    let z_far = -(near * ratio.powf(f64::from(cz + 1) / f64::from(Z_SLICES)));
    let (snx, sfx, sny, sfy) = (
        -z_near * inv_fx,
        -z_far * inv_fx,
        -z_near * inv_fy,
        -z_far * inv_fy,
    );
    let min = [
        (ndc_x_min * snx).min(ndc_x_min * sfx),
        (ndc_y_min * sny).min(ndc_y_min * sfy),
        z_far,
    ];
    let max = [
        (ndc_x_max * snx).max(ndc_x_max * sfx),
        (ndc_y_max * sny).max(ndc_y_max * sfy),
        z_near,
    ];
    let start = z_ranges[cz as usize * 4] as i32;
    let end = z_ranges[cz as usize * 4 + 1] as i32;
    let mut out = Vec::new();
    let mut edge = f64::INFINITY;
    for i in 0..max_lights as i32 {
        let light = start + i;
        if out.len() >= MAX_PER_CLUSTER || light >= end {
            break;
        }
        let a = &lights[light as usize * 4..light as usize * 4 + 4];
        let pos = mul_point(view, [f64::from(a[0]), f64::from(a[1]), f64::from(a[2])]);
        let mut dist_sq = 0.0;
        for k in 0..3 {
            let d = pos[k] - pos[k].min(max[k]).max(min[k]);
            dist_sq += d * d;
        }
        let r = f64::from(a[3]);
        edge = edge.min((dist_sq - r * r).abs());
        if dist_sq <= r * r {
            out.push(light + 1);
        }
    }
    (out, edge)
}

#[test]
fn the_kernel_lists_every_light_that_reaches_each_cluster() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = page::init();
    page::animate(&mut app);
    let node: std::rc::Rc<ClusteredLightsNode> = app.lighting.get_node(&app.scene.borrow());
    let (nx, ny) = node.grid_size().expect("the page sized the grid");
    let camera = app.camera.borrow();
    let (view, projection) = (camera.matrix_world_inverse, camera.projection_matrix);
    let (near, far) = (camera.near, camera.far);
    let lights = node.lights_texture().with_f32(<[f32]>::to_vec);
    let z_ranges = node.z_slice_ranges_texture().with_f32(<[f32]>::to_vec);
    let max_lights = lights.len() / 8;

    let array = node.light_indexes().expect("the grid's storage");
    let raw = app.renderer.read_storage_buffer(&array).expect("readback");
    let got: Vec<i32> = raw.iter().map(|f| f.to_bits() as i32).collect();

    let clusters = nx * ny * Z_SLICES;
    let (mut listed, mut multi, mut off_by_one) = (0usize, 0usize, 0usize);
    for index in 0..clusters {
        let list = &got[index as usize * MAX_PER_CLUSTER..(index as usize + 1) * MAX_PER_CLUSTER];
        let n = list.iter().take_while(|v| **v != 0).count();
        assert!(
            list[n..].iter().all(|v| *v == 0),
            "cluster {index}: a light after the list's end: {list:?}"
        );
        assert!(
            list[..n].windows(2).all(|w| w[0] < w[1]),
            "cluster {index}: lights out of order: {:?}",
            &list[..n]
        );
        let (want_ids, edge) = bin(
            index,
            (nx, ny),
            &view,
            &projection,
            (near, far),
            &lights,
            &z_ranges,
            max_lights,
        );
        if want_ids != list[..n] {
            // Only a light on the box's edge may differ, and only one.
            let diff = want_ids.len().abs_diff(n);
            assert!(
                diff <= 1 && edge < 1e-2,
                "cluster {index}: listed {:?}, the CPU bins {want_ids:?}",
                &list[..n]
            );
            off_by_one += 1;
        }
        listed += n;
        if n > 1 {
            multi += 1;
        }
    }
    println!("{clusters} clusters, {listed} listed lights, {multi} with more than one, {off_by_one} off by an edge light");
    assert!(
        multi > 1000,
        "only {multi} clusters list more than one light"
    );
    assert!(
        off_by_one * 100 <= clusters as usize,
        "{off_by_one} lists differ from the CPU's"
    );
}

/// The heat overlay reads the grid the shading uses, at any pixel ratio: a
/// host drawing the page at twice its pixels (a 2x still) calls `resize()`
/// after `setPixelRatio( 2 )`, and the grid `updatePostProcessing()` builds
/// the overlay over is the one `updateBefore()` then fits to the drawing
/// buffer, not one it replaces on the first frame (which left the overlay
/// reading a stale list; TRS17's NOT DONE).
#[test]
fn the_overlay_and_the_shading_share_one_grid_at_any_pixel_ratio() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = page::init();
    app.renderer.set_pixel_ratio(2.0);
    page::resize(&mut app, 400.0, 250.0);

    let node = app.lighting.get_node(&app.scene.borrow());
    let built = node.grid_size();
    page::animate(&mut app);
    let shaded = node.grid_size();

    // 800 x 500 drawing-buffer pixels in 32-pixel tiles.
    assert_eq!(shaded, Some((25, 16)), "the grid the shading used");
    assert_eq!(
        built, shaded,
        "the overlay was built over a grid the first frame replaced"
    );
}
