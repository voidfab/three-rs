//! Render targets with layers: `new RenderTarget( w, h, { depth } )` and
//! `new RenderTarget3D( w, h, depth )`, drawn a layer (a slice) at a time with
//! `renderer.setRenderTarget( target, layer )` and sampled back, as
//! `webgpu_rendertarget_2d-array_3d` does.
//!
//! Each layer gets a colour of its own from a `QuadMesh`; then each layer is
//! read through a second `QuadMesh` that samples the target (`texture( t
//! ).depth( layer )` for the array, `texture3D( t ).sample( uvw )` at the
//! slice's centre for the volume) into a plain target, which is read back.
//! Drawn always into layer 0 instead, every other layer reads back empty.

use three_rs::nodes::tsl::{
    float, texture_3d_sampled, texture_array, uniform_settable, uv, vec3_join, vec4,
};
use three_rs::nodes::Type;
use three_rs::renderer::RenderTargetOptions;
use three_rs::{MeshBasicNodeMaterial, QuadMesh, RenderTarget, Renderer, RendererParameters};

const SIZE: u32 = 4;
const LAYERS: u32 = 3;

/// Layer `j`'s colour, in bytes: exact in `rgba8unorm`.
fn colour(j: u32) -> [u8; 4] {
    [64 * j as u8, 255 - 64 * j as u8, 32, 255]
}

fn options() -> RenderTargetOptions {
    let mut options = RenderTargetOptions::default();
    options.depth_buffer = false;
    options
}

/// Draws layer `j`'s colour into every layer of `target`, one at a time.
fn fill(renderer: &mut Renderer, target: &RenderTarget) {
    for j in 0..LAYERS {
        let [r, g, b, a] = colour(j).map(|c| f64::from(c) / 255.0);
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node = Some(vec4(r, g, b, a));
        renderer.set_render_target_face(Some(target.clone()), j, 0);
        renderer.render_quad(&QuadMesh::new(material));
    }
    renderer.set_render_target(None);
}

/// Reads each layer back through `sample( layer )`, a quad's colour.
fn read_layers(
    renderer: &mut Renderer,
    sample: impl Fn(three_rs::nodes::NodeRef) -> three_rs::nodes::NodeRef,
) -> Vec<Vec<u8>> {
    let out = RenderTarget::new_with_options(SIZE, SIZE, options()).unwrap();
    let (layer, cell) = uniform_settable(Type::F32, vec![0.0]);
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(sample(layer));
    let quad = QuadMesh::new(material);
    (0..LAYERS)
        .map(|j| {
            cell.set(vec![f64::from(j)]);
            renderer.set_render_target(Some(out.clone()));
            renderer.render_quad(&quad);
            renderer.set_render_target(None);
            renderer
                .read_render_target_pixels(&out, 0, 0, SIZE, SIZE, 0)
                .expect("the read target reads back")
        })
        .collect()
}

fn assert_layers(what: &str, layers: &[Vec<u8>]) {
    for (j, pixels) in layers.iter().enumerate() {
        let want = colour(j as u32);
        for (i, texel) in pixels.chunks(4).enumerate() {
            assert_eq!(texel, want, "{what}: layer {j}, texel {i}");
        }
    }
}

#[test]
fn an_array_target_is_drawn_and_sampled_a_layer_at_a_time() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    let target = RenderTarget::new_with_depth(SIZE, SIZE, LAYERS, options()).unwrap();
    assert_eq!(target.depth(), LAYERS);
    assert!(
        target.texture().is_array(),
        "a layered target's texture is an array"
    );
    fill(&mut renderer, &target);
    let texture = target.texture();
    let layers = read_layers(&mut renderer, |layer| texture_array(&texture, uv(), layer));
    assert_layers("RenderTarget( { depth } )", &layers);
}

#[test]
fn a_3d_target_is_drawn_and_sampled_a_slice_at_a_time() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    let target = RenderTarget::new_3d(SIZE, SIZE, LAYERS, options()).unwrap();
    assert_eq!(target.depth(), LAYERS);
    let volume = target
        .texture_3d()
        .expect("a RenderTarget3D's texture is 3D");
    assert_eq!(volume.size(), (SIZE, SIZE, LAYERS));
    fill(&mut renderer, &target);
    let layers = read_layers(&mut renderer, |layer| {
        // The slice's centre, `( layer + 0.5 ) / depth`.
        let w = layer.add(float(0.5)).div(float(f64::from(LAYERS)));
        texture_3d_sampled(&volume).sample(vec3_join(vec![uv(), w]))
    });
    assert_layers("RenderTarget3D", &layers);
}
