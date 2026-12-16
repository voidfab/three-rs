//! `webgpu_tsl_procedural_terrain`'s drag: the page moves its terrain by the
//! `offset` uniform, which its `positionNode` adds before the noise, so a drag
//! slides the landscape under a fixed plane and a fixed camera. This holds
//! the port's three listeners (`pointermove`, `pointerdown`, `pointerup`) and
//! `drag.update()` to the page's arithmetic, and checks that the moved
//! uniform reaches the frame: the uniform is a value the program reads, so
//! the drag rebuilds nothing.

#[path = "../examples/webgpu_tsl_procedural_terrain.rs"]
#[allow(dead_code)]
mod page;

use three_rs::{Raycaster, Vector2, Vector3};

/// Where the page's own raycast puts the invisible plane under the pointer,
/// at the camera the page has now.
fn hit(app: &page::App, x: f64, y: f64) -> Vector3 {
    let mut raycaster = Raycaster::default();
    raycaster.set_from_camera(
        &Vector2::new(
            (x / page::INNER_WIDTH - 0.5) * 2.0,
            -(y / page::INNER_HEIGHT - 0.5) * 2.0,
        ),
        &app.camera,
    );
    raycaster
        .intersect_object(&app.drag.object, false)
        .first()
        .expect("the pointer is over the plane")
        .point
}

#[test]
fn a_drag_moves_the_offset_by_the_hit_and_the_terrain_with_it() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = page::init();

    // The first frames: the pointer rests at the canvas' centre, over the
    // terrain, so `drag.update()` finds it hovering.
    // A second frame settles whatever the first one built.
    page::pointer_move(
        &mut app,
        400.0,
        250.0,
        page::INNER_WIDTH,
        page::INNER_HEIGHT,
    );
    page::animate(&mut app);
    page::animate(&mut app);
    assert!(
        app.drag.hover,
        "the centre of the canvas is over the terrain"
    );
    let before = app.renderer.read_canvas_pixels().unwrap().2;
    let camera = app.camera.node.borrow().position;

    // `pointerdown`: the drag starts and takes the pointer from the controls;
    // the plane grows tenfold so the drag can leave the terrain's edge.
    assert!(
        page::pointer_down(&mut app),
        "a press over the terrain drags"
    );
    assert!(!app.controls.enabled);
    assert_eq!(
        app.drag.object.borrow().scale,
        Vector3::new(10.0, 10.0, 10.0)
    );
    let start = hit(&app, 400.0, 250.0);

    // `pointermove` then a frame: `offset += prevWorldCoords - worldCoords`.
    page::pointer_move(
        &mut app,
        470.0,
        290.0,
        page::INNER_WIDTH,
        page::INNER_HEIGHT,
    );
    let end = hit(&app, 470.0, 290.0);
    page::animate(&mut app);
    let offset = app.offset.get();
    assert!(
        (offset[0] - (start.x - end.x)).abs() < 1e-9
            && (offset[1] - (start.z - end.z)).abs() < 1e-9,
        "offset {offset:?}, the hit moved from {start:?} to {end:?}"
    );
    assert!(offset[0].abs() + offset[1].abs() > 0.1, "offset {offset:?}");

    // The camera stayed where it was: the controls were off.
    assert!(app.camera.node.borrow().position.distance_to(&camera) < 1e-9);

    // The landscape moved under it, and no program was built for that.
    let after = app.renderer.read_canvas_pixels().unwrap().2;
    let changed = before
        .chunks(4)
        .zip(after.chunks(4))
        .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 16))
        .count();
    assert!(
        changed > 4000,
        "the terrain did not move: {changed} pixels changed"
    );
    assert_eq!(
        app.renderer.info().build.programs_compiled,
        0,
        "the drag is a uniform write: its frame compiles nothing"
    );

    // `pointerup`: the controls come back and the plane shrinks; a later move
    // and frame leave the offset where the drag put it.
    page::pointer_up(&mut app);
    assert!(app.controls.enabled);
    assert_eq!(app.drag.object.borrow().scale, Vector3::new(1.0, 1.0, 1.0));
    page::pointer_move(
        &mut app,
        300.0,
        200.0,
        page::INNER_WIDTH,
        page::INNER_HEIGHT,
    );
    page::animate(&mut app);
    assert_eq!(app.offset.get(), offset);

    three_rs::testing::pin_time(None);
}
