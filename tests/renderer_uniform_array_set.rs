//! A `uniformArray()` the application writes after the first frame.
//!
//! Three keeps the array's elements in `UniformArrayNode.array` and its
//! `update()` (`NodeUpdateType.RENDER`) copies them into the uniform buffer
//! on every render and compute, so a page that writes an element between
//! frames sees the new value in the next one:
//! `webgpu_tsl_compute_attractors_particles`' gizmo `change` listener copies
//! the dragged attractor's position and axis into `attractorsPositions.array[ i ]`
//! and `attractorsRotationAxes.array[ i ]`. The port uploaded the array once
//! and cached the buffer on the node, so a write after the first frame never
//! reached the GPU (TRS38).

use std::rc::Rc;

use three_rs::nodes::tsl::{
    float, instance_index, instanced_array, uniform_array_f32, uniform_array_vec3, vec4_join,
};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene,
};

const VALUES: [[f64; 3]; 3] = [[-1.0, 0.0, 0.0], [1.0, 0.0, -0.5], [0.0, 0.5, 1.0]];

fn padded(values: &[[f64; 3]]) -> Vec<f32> {
    values
        .iter()
        .flat_map(|v| [v[0] as f32, v[1] as f32, v[2] as f32, 0.0])
        .collect()
}

/// A kernel copies the array out; an element written between two dispatches
/// is the new value in the second, and the others are unchanged.
#[test]
fn a_kernel_reads_an_element_written_after_the_first_dispatch() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");

    let array = uniform_array_vec3(&VALUES);
    let out = instanced_array(VALUES.len(), Type::Vec4);
    let flow = ComputeFlow::new(
        vec![out
            .element(instance_index())
            .assign(array.element_vec4(instance_index()))],
        VALUES.len(),
    );
    renderer.compute(&flow).unwrap();
    assert_eq!(renderer.read_storage_buffer(&out).unwrap(), padded(&VALUES));

    // `attractor.position.copy( attractor.reference.position )`
    array.set(1, &[2.5, -3.0, 0.25]);
    renderer.compute(&flow).unwrap();
    let mut want = VALUES;
    want[1] = [2.5, -3.0, 0.25];
    assert_eq!(renderer.read_storage_buffer(&out).unwrap(), padded(&want));

    // Nothing written: the next dispatch reads the same values again.
    renderer.compute(&flow).unwrap();
    assert_eq!(renderer.read_storage_buffer(&out).unwrap(), padded(&want));
}

/// The element as it reads back on the CPU, padding untouched.
#[test]
fn set_writes_the_components_given_and_keeps_the_padding() {
    let array = uniform_array_vec3(&VALUES);
    array.set(2, &[7.0, 8.0, 9.0]);
    assert_eq!(array.get(2), [7.0, 8.0, 9.0, 0.0]);
    assert_eq!(array.get(0), [-1.0, 0.0, 0.0, 0.0]);
    assert_eq!(array.len(), 3);

    let floats = uniform_array_f32(&[1.0, 2.0]);
    floats.set(0, &[5.0]);
    assert_eq!(floats.get(0), [5.0, 0.0, 0.0, 0.0]);
    assert_eq!(floats.get(1), [2.0, 0.0, 0.0, 0.0]);
}

const SIZE: f64 = 32.0;

/// The centre pixel's red, green and blue.
fn centre(renderer: &mut Renderer) -> [u8; 3] {
    let pixels = renderer.read_canvas_pixels().unwrap().2;
    let i = ((SIZE as usize / 2) * SIZE as usize + SIZE as usize / 2) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

/// A draw reads the array through its material's `colorNode`; an element
/// written between two renders is the colour of the second frame.
#[test]
fn a_draw_reads_an_element_written_after_the_first_frame() {
    let array = uniform_array_vec3(&[[1.0, 0.0, 0.0]]);
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(vec4_join(vec![array.element(0), float(1.0)]));

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(4.0, 4.0, 1, 1)),
        material,
    ));
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 3.0);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(SIZE, SIZE);
    renderer.render(&scene, &mut camera);
    assert_eq!(
        centre(&mut renderer),
        [255, 0, 0],
        "the array's first value"
    );

    array.set(0, &[0.0, 0.0, 1.0]);
    renderer.render(&scene, &mut camera);
    assert_eq!(
        centre(&mut renderer),
        [0, 0, 255],
        "the value written after the first frame"
    );
}
