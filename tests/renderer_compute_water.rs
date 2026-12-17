//! `webgpu_compute_water`'s kernels, checked by reading back what the GPU did.
//!
//! The page's graded frame is drawn before any kernel runs (see the
//! example's module comment), so the image cannot see the simulation. This
//! file runs one step of each kernel the way the page's `render()` does and
//! holds the buffers against the same arithmetic on the CPU in `f32`:
//!
//! - the height step, dispatched `[ 8, 8, 1 ]` workgroups of 16 × 16
//!   (`renderer.compute( computeHeightAtoB, [ 8, 8, 1 ] )`), with a pointer
//!   stroke on: the stroke's indent lands on the cells `globalId.xy` names
//!   only when the dispatch is the page's 8 × 8 grid, not the count's
//!   `[ 64, 1, 1 ]`;
//! - the duck step, over an array of `{ position: vec3, velocity: vec2 }`
//!   structs (eight floats each): every duck read and written at the struct's
//!   WGSL layout, floated onto the heights the step just wrote.

use three_rs::testing::DeterministicRandom;

#[path = "../examples/webgpu_compute_water.rs"]
#[allow(dead_code)]
mod example;

use example::{BOUNDS, DUCK_STRIDE, NUM_DUCKS, WIDTH};

/// The stroke the test pushes: `mousePos` in world `x` / `z`, and the
/// pointer's movement since the last frame.
const MOUSE_POS: [f32; 2] = [0.5, -0.3];
const MOUSE_SPEED: [f32; 2] = [0.08, 0.05];

/// `getNeighborIndicesTSL( index )` on the CPU: north, south, east, west.
fn neighbors(index: usize) -> [usize; 4] {
    let (x, y) = (index % WIDTH, index / WIDTH);
    let left_x = x.saturating_sub(1);
    let right_x = (x + 1).min(WIDTH - 1);
    let bottom_y = y.saturating_sub(1);
    let top_y = (y + 1).min(WIDTH - 1);
    [
        top_y * WIDTH + x,
        bottom_y * WIDTH + x,
        y * WIDTH + right_x,
        y * WIDTH + left_x,
    ]
}

/// One `createComputeHeight( read, … )` step for every cell, in `f32`.
fn height_step(read: &[f32], prev: &[f32], viscosity: f32, deep: f32, size: f32) -> Vec<f32> {
    let speed = (MOUSE_SPEED[0] * MOUSE_SPEED[0] + MOUSE_SPEED[1] * MOUSE_SPEED[1]).sqrt();
    let pi = std::f32::consts::PI;
    (0..WIDTH * WIDTH)
        .map(|i| {
            let [n, s, e, w] = neighbors(i);
            let neighbor = (read[n] + read[s] + read[e] + read[w]) * 0.5 - prev[i];
            let mut new_height = neighbor * viscosity;
            // `globalId.xy` is the cell under the page's dispatch.
            let x = (i % WIDTH) as f32 * (1.0 / WIDTH as f32);
            let y = (i / WIDTH) as f32 * (1.0 / WIDTH as f32);
            let dx = (x - 0.5) * BOUNDS as f32 - MOUSE_POS[0];
            let dy = (y - 0.5) * BOUNDS as f32 - MOUSE_POS[1];
            let phase = ((dx * dx + dy * dy).sqrt() * pi / size).clamp(0.0, pi);
            new_height += (phase.cos() + 1.0) * deep * speed;
            new_height
        })
        .collect()
}

/// One `computeDucks` step for every duck, in `f32`, reading `heights`.
fn duck_step(ducks: &[f32], heights: &[f32]) -> Vec<f32> {
    let width = WIDTH as f32;
    let bounds = BOUNDS as f32;
    let limit = (BOUNDS * 0.5 - 0.2) as f32;
    let mut out = ducks.to_vec();
    for d in out.chunks_exact_mut(DUCK_STRIDE) {
        let (mut px, mut py, mut pz) = (d[0], d[1], d[2]);
        let (mut vx, mut vy) = (d[4], d[5]);

        let grid_x = (px / bounds + 0.5) * width;
        let grid_z = (pz / bounds + 0.5) * width;
        let x = grid_x.floor().clamp(0.0, width - 1.0) as usize;
        let z = grid_z.floor().clamp(0.0, width - 1.0) as usize;
        let index = z * WIDTH + x;

        let water_height = heights[index];
        let [n, s, e, w] = neighbors(index);
        let normal_x = (heights[w] - heights[e]) * (width / bounds);
        let normal_y = (heights[s] - heights[n]) * (width / bounds);

        let target_y = water_height + -0.04;
        py += (target_y - py) * 0.98;

        vx *= 0.92;
        vy *= 0.92;
        vx += normal_x * 0.015;
        vy += normal_y * 0.015;

        px += vx;
        pz += vy;

        if px < -limit {
            px = -limit;
            vx *= -0.4;
        } else if px > limit {
            px = limit;
            vx *= -0.4;
        }
        if pz < -limit {
            pz = -limit;
            vy *= -0.4;
        } else if pz > limit {
            pz = limit;
            vy *= -0.4;
        }

        d[0] = px;
        d[1] = py;
        d[2] = pz;
        d[4] = vx;
        d[5] = vy;
    }
    out
}

fn max_difference(a: &[f32], b: &[f32]) -> (f32, usize) {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .enumerate()
        .map(|(i, (x, y))| ((x - y).abs(), i))
        .fold((0.0, 0), |m, d| if d.0 > m.0 { d } else { m })
}

/// The page's `render()` as far as its first step: A→B dispatched as the
/// page's `[ 8, 8, 1 ]` with a stroke on, then the ducks over B.
#[test]
fn one_step_of_the_heights_and_the_ducks_matches_the_cpu() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = example::init();

    let fx = &app.effect_controller;
    fx.mouse_pos
        .set(vec![f64::from(MOUSE_POS[0]), f64::from(MOUSE_POS[1])]);
    fx.mouse_speed
        .set(vec![f64::from(MOUSE_SPEED[0]), f64::from(MOUSE_SPEED[1])]);

    app.renderer
        .compute_with_dispatch_size(&app.compute_height_a_to_b, [8, 8, 1])
        .unwrap();

    let a = app
        .renderer
        .read_storage_buffer(&app.storage.height_a)
        .unwrap();
    let b = app
        .renderer
        .read_storage_buffer(&app.storage.height_b)
        .unwrap();
    let prev = app
        .renderer
        .read_storage_buffer(&app.storage.prev_height)
        .unwrap();
    assert_eq!(a.len(), WIDTH * WIDTH);

    // `prevHeightArray` starts as the same noise as `heightArray`, and the
    // step keeps A's heights as the new previous ones.
    assert_eq!(prev, a, "the step's previous heights are not A's");

    let expected = height_step(&a, &a, 0.96, 0.5, 0.12);
    let (diff, at) = max_difference(&b, &expected);
    assert!(
        diff < 1e-5,
        "HeightB differs from the CPU step by {diff} at cell {at} (x {}, y {}): {} vs {}",
        at % WIDTH,
        at / WIDTH,
        b[at],
        expected[at]
    );
    // The stroke indents a disc of cells around ( 0.5, -0.3 ): the test
    // would pass without it if the indent were lost everywhere.
    let indented = b
        .iter()
        .zip(height_step(&a, &a, 0.96, 0.5, 0.0001).iter())
        .filter(|(x, y)| (*x - *y).abs() > 1e-3)
        .count();
    assert!(indented > 4, "the stroke indented {indented} cells");

    // `readFromA.value = 0`: the ducks read B, just written.
    app.read_from_a.set(vec![0.0]);
    app.renderer.compute(&app.compute_ducks).unwrap();

    let ducks = app
        .renderer
        .read_storage_buffer(&app.storage.ducks)
        .unwrap();
    assert_eq!(ducks.len(), NUM_DUCKS * DUCK_STRIDE);

    // The page's draws: 256 for `new SimplexNoise()`, then two per duck.
    let mut random = DeterministicRandom::new();
    random.skip(256);
    let initial = example::initial_ducks(&mut random);

    let expected = duck_step(&initial, &b);
    let (diff, at) = max_difference(&ducks, &expected);
    assert!(
        diff < 1e-5,
        "duck {} word {} differs from the CPU step by {diff}: {} vs {}",
        at / DUCK_STRIDE,
        at % DUCK_STRIDE,
        ducks[at],
        expected[at]
    );
    // Every duck moved onto the water: y went from 0 to near the height.
    assert!(
        ducks.chunks_exact(DUCK_STRIDE).all(|d| d[1] != 0.0),
        "a duck kept y = 0"
    );
}

/// `StructTypeNode.getLength()`: each member at its WGSL alignment, the
/// whole rounded up to the widest. The ducks' `{ position: vec3, velocity:
/// vec2 }` is the page's `duckStride` of 8.
#[test]
fn a_struct_s_length_is_three_s_get_length() {
    use three_rs::nodes::tsl::{struct_type, StructMember};
    use three_rs::nodes::Type;
    let length = |members: Vec<StructMember>| struct_type("S", members).length();
    assert_eq!(
        length(vec![
            StructMember::new("position", Type::Vec3),
            StructMember::new("velocity", Type::Vec2),
        ]),
        DUCK_STRIDE
    );
    assert_eq!(
        length(vec![
            StructMember::new("a", Type::F32),
            StructMember::new("b", Type::Vec3),
        ]),
        8
    );
    assert_eq!(
        length(vec![
            StructMember::new("a", Type::Vec2),
            StructMember::new("b", Type::F32),
        ]),
        4
    );
    assert_eq!(
        length(vec![
            StructMember::new("a", Type::Vec4),
            StructMember::new("b", Type::F32),
        ]),
        8
    );
    // `webgpu_struct_drawindirect`'s `DrawBuffer`: five `uint`s.
    assert_eq!(
        length((0..5).map(|_| StructMember::new("u", Type::U32)).collect()),
        5
    );
}
