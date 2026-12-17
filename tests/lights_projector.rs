//! `ProjectorLight` (TRS35): a `SpotLight` whose `ProjectorLightNode`
//! attenuates by the box of the shadow camera's frustum, not by the cone,
//! and a spot light's `colorNode` called with the projected coordinate:
//!
//! ```js
//! // ProjectorLightNode.getSpotAttenuation( builder )
//! const spotLightCoord = lightShadowMatrix( this.light ).mul( builder.context.positionWorld || positionWorld );
//! If( spotLightCoord.w.greaterThan( 0 ), () => {
//!     const projectionUV = spotLightCoord.xyz.div( spotLightCoord.w );
//!     const boxDist = sdBox( projectionUV.xy.sub( vec2( 0.5 ) ), vec2( 0.5 ) );
//!     const angleFactor = div( - 1.0, sub( 1.0, acos( penumbraCos ) ).sub( 1.0 ) );
//!     attenuation.assign( saturate( boxDist.mul( - 2.0 ).mul( angleFactor ) ) );
//! } );
//!
//! // SpotLightNode.setupDirect( builder )
//! if ( light.colorNode ) { lightCoord = this.getLightCoord( builder ); projected = light.colorNode( lightCoord ); }
//! ```
//!
//! Structural checks on the generated fragment (no GPU). The page that grades
//! the picture is `webgpu_lights_projector` in `tests/e2e/main.rs`.

use three_rs::lights::{LightKind, ProjectedColor};
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::Color;
use three_rs::nodes::NodeBuilder;
use three_rs::ProjectorLight;

fn fragment(projected_color: Option<ProjectedColor>, projector: bool) -> String {
    let material = MeshBasicNodeMaterial::lambert(Color::from_hex(0xbcbcbc));
    let ctx = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Spot,
            shadow_map: None,
            map: None,
            ies_map: None,
            color_node: None,
            projected_color,
            projector,
        }],
        ..SetupContext::default()
    };
    let flow = setup(&material, &ctx, None);
    NodeBuilder::new()
        .with_output_components(4)
        .build(&flow)
        .fragment_wgsl
}

#[test]
fn a_spot_lights_color_node_is_called_with_the_projected_coordinate() {
    let plain = fragment(None, false);
    let projected = fragment(
        Some(ProjectedColor::new(|coord| coord.mul(0.123456))),
        false,
    );

    assert!(
        projected.contains("0.123456"),
        "the function's colour is in the fragment:\n{projected}"
    );
    assert!(
        projected.contains("if ( all("),
        "multiplied in only inside the frustum:\n{projected}"
    );
    let mat4s = |wgsl: &str| wgsl.matches("mat4x4<f32>").count();
    assert!(
        mat4s(&projected) > mat4s(&plain),
        "the coordinate is the light's shadow matrix projection:\n{projected}"
    );
    assert!(!plain.contains("0.123456"), "{plain}");
}

#[test]
fn a_projector_attenuates_by_the_frustums_box_not_the_cone() {
    let spot = fragment(None, false);
    let projector = fragment(None, true);

    assert!(spot.contains("smoothstep("), "the spot's cone:\n{spot}");
    assert!(
        !projector.contains("smoothstep("),
        "no cone on a projector:\n{projector}"
    );
    assert!(
        projector.contains("acos("),
        "the penumbra's angle factor:\n{projector}"
    );
    assert!(
        projector.contains("length( max("),
        "the frustum's box distance (`sdBox`):\n{projector}"
    );
    let mat4s = |wgsl: &str| wgsl.matches("mat4x4<f32>").count();
    assert!(
        mat4s(&projector) > mat4s(&spot),
        "the box is the shadow matrix's frustum:\n{projector}"
    );
}

#[test]
fn a_projector_light_is_a_spot_light_marked_projector() {
    let node = ProjectorLight::new(Color::from_hex(0xffffff), 100.0);
    let object = node.borrow();
    assert_eq!(object.object_type, "ProjectorLight");
    let light = object.light().unwrap();
    assert_eq!(light.kind, LightKind::Spot);
    assert!(light.projector);
    assert!(light.aspect.is_none());
    assert!(light.target.is_some() && light.shadow.is_some());
}
