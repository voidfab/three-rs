//! `Renderer::set_webgl_raster`: a `webgl_*` page drawn the way ANGLE draws
//! a WebGL canvas on Metal, upside down, so that an edge through a row of
//! pixel centres covers the row WebGL covers.
//!
//! An 8 x 8 canvas and an orthographic camera two units high: canvas row `r`
//! has its centre at clip `y = 1 - ( r + 0.5 ) / 4`. A white quad spanning the
//! whole width from `y = -0.375` to `0.375` has both its edges on pixel
//! centres, row 2's (top) and row 5's (bottom). WebGPU's top-left rule
//! covers the top one, so the band is rows 2, 3 and 4; WebGL's frame (drawn
//! flipped) covers the bottom one, rows 3, 4 and 5. That is
//! `webgl_loader_texture_hdr`'s 145 pixels in small: its plane's top row
//! (62) in the port, its bottom row (437) in three's frame.
//!
//! A second quad, in the top-left corner with no edge on a pixel centre,
//! shows the canvas still reads the right way up with the flag set, and
//! that a front-side mesh is not culled by the flipped winding.
//!
//! One `#[test]`: each render builds its own device, and cargo runs test
//! functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::cameras::OrthographicCamera;
use three_rs::geometries::plane_geometry;
use three_rs::{Color, Mesh, MeshBasicNodeMaterial, Renderer, RendererParameters, Scene};

const SIZE: f64 = 8.0;

/// Which rows of column 4 and which pixels of the corner are lit.
fn render(webgl_raster: bool) -> (Vec<usize>, Vec<(usize, usize)>) {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.0, 1.0);
    camera.update_matrix_world();

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));

    let mut white = MeshBasicNodeMaterial::new();
    white.color = Color::new(1.0, 1.0, 1.0);

    // The band: full width, 0.75 high, both horizontal edges on pixel
    // centres. It sits at z = -0.5, inside the camera's [0, 1] depth range.
    let band = Mesh::new(Rc::new(plane_geometry(2.0, 0.75, 1, 1)), white.clone());
    band.borrow_mut().position.set(0.0, 0.0, -0.5);
    scene.add(&band);

    // The corner: x in [-1, -0.5], y in [0.5, 1], edges on pixel borders.
    let corner = Mesh::new(Rc::new(plane_geometry(0.5, 0.5, 1, 1)), white);
    corner.borrow_mut().position.set(-0.75, 0.75, -0.5);
    scene.add(&corner);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE, SIZE);
    renderer.set_webgl_raster(webgl_raster);
    assert_eq!(renderer.webgl_raster(), webgl_raster);
    renderer.render(&scene, &mut camera);

    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (SIZE as u32, SIZE as u32));
    let lit = |x: usize, y: usize| pixels[(y * width as usize + x) * 4] > 127;
    let band_rows = (0..height as usize).filter(|&y| lit(4, y)).collect();
    let corner_lit = (0..2)
        .flat_map(|y| (0..width as usize).map(move |x| (x, y)))
        .filter(|&(x, y)| lit(x, y))
        .collect();
    (band_rows, corner_lit)
}

#[test]
fn webgl_raster_moves_the_tie_and_keeps_the_canvas_upright() {
    let (webgpu_rows, webgpu_corner) = render(false);
    println!("WebGPU's convention: band rows {webgpu_rows:?}, corner {webgpu_corner:?}");
    assert_eq!(
        webgpu_rows,
        vec![2, 3, 4],
        "WebGPU covers the top edge's row"
    );

    let (webgl_rows, webgl_corner) = render(true);
    println!("WebGL's convention: band rows {webgl_rows:?}, corner {webgl_corner:?}");
    assert_eq!(
        webgl_rows,
        vec![3, 4, 5],
        "WebGL covers the bottom edge's row"
    );

    // The corner has no tie: the same four pixels, top left, both ways.
    let corner = vec![(0, 0), (1, 0), (0, 1), (1, 1)];
    assert_eq!(webgpu_corner, corner);
    assert_eq!(webgl_corner, corner, "the flipped canvas reads upright");
}
