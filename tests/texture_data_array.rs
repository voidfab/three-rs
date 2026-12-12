//! A `RedFormat` `DataArrayTexture` reaches the GPU whole: every layer, not
//! just the first (`webgpu_textures_2d-array`, TRS4).
//!
//! `WebGPUTextureUtils.updateTexture()` copies a `DataArrayTexture` with one
//! `_copyBufferToTexture` per layer (`for ( let i = 0; i < image.depth; i ++
//! )`, each into array layer `i`). The oracle is a 2x2x3 array whose layers
//! light a different quadrant each: sampling layer `L` with
//! `texture( map, uv() ).depth( L )` must light quadrant `L` and nothing else.
//!
//! The camera is `renderer_material_map.rs`' pixel camera, so each quadrant of
//! the quad is one texel; `flipY = false` makes the first row of bytes `v = 0`.
//! The texture is `r8unorm`, so the sample is `( r, 0, 0, 1 )` and only the
//! red channel carries the texel; 0 and 255 are fixed points of the sRGB
//! transfer.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::nodes::tsl::{float, texture_array, uv};
use three_rs::{Color, Mesh, OrthographicCamera, Renderer, RendererParameters, Scene, Texture};

const W: usize = 64;
const H: usize = 64;
/// The quad's half-extent, in pixels.
const HALF: usize = 16;

/// Layer `L` holds 255 in texel `L` (row-major from `( u, v ) = ( 0, 0 )`) and
/// 0 elsewhere.
fn layered() -> Texture {
    let mut data = vec![0u8; 2 * 2 * 3];
    for layer in 0..3 {
        data[layer * 4 + layer] = 255;
    }
    Texture::data_array_r8(2, 2, 3, &data)
}

fn render(renderer: &mut Renderer, map: &Texture, layer: u32) -> Vec<u8> {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));

    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(texture_array(map, uv(), float(f64::from(layer))));

    let geometry = Rc::new(plane_geometry((HALF * 2) as f64, (HALF * 2) as f64, 1, 1));
    let mesh = Mesh::new(geometry, material);
    mesh.borrow_mut()
        .position
        .set((W / 2) as f64, (H / 2) as f64, 0.0);
    scene.add(&mesh);

    let mut camera = OrthographicCamera::new(0.0, W as f64, H as f64, 0.0, -1.0, 1.0);
    renderer.render(&scene, &mut camera);

    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width as usize, height as usize), (W, H));
    pixels
}

/// The red channel at the centre of the quadrant of texel `( u, v )`. `v`
/// grows up and the camera flips y, so `v = 1` is the upper half.
fn red(pixels: &[u8], u: usize, v: usize) -> u8 {
    let column = W / 2 - HALF / 2 + u * HALF;
    let row = H / 2 + HALF / 2 - v * HALF;
    pixels[(row * W + column) * 4]
}

#[test]
fn every_layer_of_a_red_data_array_texture_is_uploaded_and_sampled() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);
    let map = layered();

    for layer in 0..3u32 {
        let pixels = render(&mut renderer, &map, layer);
        let reds: Vec<u8> = (0..4)
            .map(|texel| red(&pixels, texel % 2, texel / 2))
            .collect();
        let mut want = vec![0u8; 4];
        want[layer as usize] = 255;
        assert_eq!(
            reds, want,
            "layer {layer}: texel {layer} should be the only lit one (texels in ( u, v ) row order)"
        );
    }
}
