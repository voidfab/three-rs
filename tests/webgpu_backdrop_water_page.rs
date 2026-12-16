//! The CPU half of `webgpu_backdrop_water`'s graded frame, against what three's
//! own page logged under the e2e harness on the M2 Max (TRS20: three's page
//! with console lines added, served by `tools/dump-webgpu.mjs --html`):
//!
//! ```text
//! TRS20-IDS {"camera":8,"scene":9,"sun":10,"target":11,"shadowCamera":12,"water":13,"sky":14,"group":15,
//!            "ids":[16,…,115],"rot":[[0.06781186547505058,0.6126389947567077,0.10126532103868158],
//!            [0.5650699025736685,0.6398675687487412,0.17597648546689015],
//!            [0.6632723922693913,0.49075500716935494,0.978646412827402]],"next":116}
//! TRS20-INITCAM [2.9930141172762696,2.0000000000000004,4.005229892750846]
//! TRS20-ANIM {"delta":0,"elapsed":0,"cam":[2.986019117312476,2.0000000000000004,4.010447584876832],…}
//! ```
//!
//! The balls' heights are `sin( elapsed + object.id ) * .3`, their rotations
//! three draws of the seeded `Math.random`, and the camera auto-rotates on
//! each `controls.update()`, once in `init()` and once in `animate()`.

#[path = "../examples/webgpu_backdrop_water.rs"]
#[allow(dead_code)]
mod webgpu_backdrop_water;

use three_rs::addons::controls::OrbitControls;
use three_rs::testing::DeterministicRandom;
use three_rs::{PerspectiveCamera, Vector3};

/// The ids three gave the hundred balls: 16 to 115.
#[test]
fn the_balls_carry_three_s_object_ids() {
    let three: Vec<f64> = (16..=115).map(f64::from).collect();
    let ours: Vec<f64> = (0..100)
        .map(|i| webgpu_backdrop_water::BALL_FIRST_ID + i as f64)
        .collect();
    assert_eq!(ours, three);
}

/// The first three balls' rotations, three seeded draws each, are three's.
#[test]
fn the_first_rotations_are_three_s_draws() {
    let three = [
        [0.06781186547505058, 0.6126389947567077, 0.10126532103868158],
        [0.5650699025736685, 0.6398675687487412, 0.17597648546689015],
        [0.6632723922693913, 0.49075500716935494, 0.978646412827402],
    ];
    let mut random = DeterministicRandom::new();
    for rotation in three {
        let ours = [random.next(), random.next(), random.next()];
        assert_eq!(ours, rotation);
    }
}

fn close(ours: &Vector3, three: [f64; 3]) {
    let ours = [ours.x, ours.y, ours.z];
    for (a, b) in ours.iter().zip(three) {
        assert!((a - b).abs() < 1e-12, "camera {ours:?}, three {three:?}");
    }
}

/// The page's camera and controls: one auto-rotation step in `init()`, one
/// more in the graded frame's `animate()`.
#[test]
fn the_camera_auto_rotates_twice_before_the_graded_frame() {
    let mut camera = PerspectiveCamera::new(50.0, 800.0 / 500.0, 0.25, 30.0);
    camera.node.borrow_mut().position.set(3.0, 2.0, 4.0);
    camera.look_at(&Vector3::new(0.0, 1.0, 0.0));

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(800.0, 500.0);
    controls.min_distance = 1.0;
    controls.max_distance = 10.0;
    controls.max_polar_angle = std::f64::consts::PI * 0.9;
    controls.auto_rotate = true;
    controls.auto_rotate_speed = 1.0;
    controls.target.set(0.0, 0.2, 0.0);
    controls.update(&mut camera, None);
    close(
        &camera.node.borrow().position,
        [2.9930141172762696, 2.0000000000000004, 4.005229892750846],
    );

    controls.update(&mut camera, None);
    close(
        &camera.node.borrow().position,
        [2.986019117312476, 2.0000000000000004, 4.010447584876832],
    );
}
