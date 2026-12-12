//! `softParticles()` (TRS6), three's `examples/jsm/tsl/utils/SoftParticles.js`:
//!
//! ```js
//! const sceneViewZ = perspectiveDepthToViewZ( viewportDepth, cameraNear, cameraFar ).toConst();
//! const depthDelta = positionView.z.sub( sceneViewZ ).div( distance ).saturate();
//! return opacity.mul( contrastCurve( depthDelta, contrast ) );
//! ```
//!
//! Structural checks on the generated fragment (no GPU): `contrastCurve` is
//! a WGSL `fn` with three's layout (it carries `setLayout()`), and the
//! opacity reads the depth buffer so far, through the sprite's own
//! `positionView`. The page that grades the picture is
//! `webgpu_particles_soft` in `tests/e2e/main.rs`.

use three_rs::addons::soft_particles::{contrast_curve, soft_particles, SoftParticles};
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::tsl::float;
use three_rs::nodes::NodeBuilder;

fn program(material: &MeshBasicNodeMaterial) -> (String, String) {
    let flow = setup(material, &SetupContext::default(), None);
    let program = NodeBuilder::new().with_output_components(4).build(&flow);
    (program.vertex_wgsl, program.fragment_wgsl)
}

fn fragment(material: &MeshBasicNodeMaterial) -> String {
    program(material).1
}

fn soft_sprite() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::sprite();
    material.depth_write = false;
    material.opacity_node = Some(soft_particles(SoftParticles {
        opacity: float(0.5),
        ..SoftParticles::default()
    }));
    material
}

#[test]
fn soft_particles_fade_against_the_depth_buffer_through_contrast_curve() {
    let wgsl = fragment(&soft_sprite());

    assert!(
        wgsl.contains("fn contrastCurve ("),
        "contrastCurve is a WGSL fn:\n{wgsl}"
    );
    assert_eq!(
        wgsl.matches("contrastCurve").count(),
        2,
        "declared once and called once:\n{wgsl}"
    );
    assert!(
        wgsl.contains("texture_depth_2d"),
        "the opacity reads the depth buffer so far:\n{wgsl}"
    );
}

#[test]
fn contrast_curve_is_one_function_for_every_call() {
    let mut material = MeshBasicNodeMaterial::sprite();
    material.opacity_node =
        Some(contrast_curve(float(0.25), float(2.0)).add(contrast_curve(float(0.75), float(3.0))));
    let wgsl = fragment(&material);
    assert_eq!(wgsl.matches("fn contrastCurve").count(), 1, "{wgsl}");
    assert_eq!(wgsl.matches("contrastCurve").count(), 3, "{wgsl}");
}

/// The fade reads the sprite's own `positionView` — its billboarded `vec4`,
/// the one `v_positionView` varying three declares — not a second varying of
/// the base class' `vec3` under the same name (a WGSL redefinition).
#[test]
fn soft_particles_read_the_sprites_own_position_view() {
    let (vertex, fragment) = program(&soft_sprite());
    let declared = |wgsl: &str| wgsl.matches("v_positionView :").count();
    assert_eq!(
        declared(&vertex),
        1,
        "one v_positionView out of the vertex stage:\n{vertex}"
    );
    assert!(
        vertex.contains("v_positionView : vec4<f32>"),
        "the sprite's vec4:\n{vertex}"
    );
    assert_eq!(
        declared(&fragment),
        1,
        "and one into the fragment stage:\n{fragment}"
    );
}
