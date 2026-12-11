//! `testing::set_three_js_dir`: a host running the examples outside this
//! repository names the three.js checkout their assets come from, over the
//! environment, and can take it back.

use std::path::PathBuf;

#[test]
fn a_named_checkout_wins_over_the_environment_until_it_is_cleared() {
    let before = three_rs::testing::three_js_dir();

    let named = PathBuf::from("/opt/three.js-checkout");
    three_rs::testing::set_three_js_dir(Some(named.clone()));
    assert_eq!(three_rs::testing::three_js_dir(), named);
    // The examples build their asset paths under it.
    assert_eq!(
        three_rs::testing::three_js_dir().join("examples/textures/uv_grid_opengl.jpg"),
        named.join("examples/textures/uv_grid_opengl.jpg")
    );

    three_rs::testing::set_three_js_dir(None);
    assert_eq!(three_rs::testing::three_js_dir(), before);
}
