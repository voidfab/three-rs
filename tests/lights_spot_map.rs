//! `SpotLight.map` (TRS6): `SpotLightNode.setupDirect()` reads the light's
//! map along `lightProjectionUV( light, positionWorld )` and multiplies the
//! light colour by it inside the light's frustum:
//!
//! ```js
//! lightCoord = lightProjectionUV( light, builder.context.positionWorld );
//! projected = texture( light.map, lightCoord.xy );
//! const inSpotLightMap = lightCoord.mul( 2. ).sub( 1. ).abs().lessThan( 1. ).all();
//! lightColor = inSpotLightMap.select( lightColor.mul( projected ), lightColor );
//! ```
//!
//! Structural checks on the generated fragment (no GPU): with a map, one
//! more texture read, the shadow matrix and a branch on an `all()` frustum
//! test; without one, none of them. The page that grades the picture is
//! `webgpu_lights_spotlight` in `tests/e2e/main.rs`.

use three_rs::lights::LightKind;
use three_rs::materials::phong::{LightDesc, ShadowMap};
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::Color;
use three_rs::nodes::NodeBuilder;
use three_rs::textures::{DepthTexture, Texture};
use three_rs::SpotLight;

fn fragment(map: Option<Texture>) -> String {
    fragment_with(map, None)
}

fn fragment_with(map: Option<Texture>, shadow_map: Option<ShadowMap>) -> String {
    let material = MeshBasicNodeMaterial::lambert(Color::from_hex(0xbcbcbc));
    let ctx = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Spot,
            shadow_map,
            map,
            ies_map: None,
            color_node: None,
            projected_color: None,
            projector: false,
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
fn a_spot_light_map_is_read_through_the_light_projection() {
    let plain = fragment(None);
    let mapped = fragment(Some(Texture::new(4, 4, Some(vec![255; 64]))));

    let samples = |wgsl: &str| wgsl.matches("textureSample(").count();
    assert_eq!(
        samples(&mapped),
        samples(&plain) + 1,
        "the map is one more texture read:\n{mapped}"
    );
    // `inSpotLightMap.select( … )` on a `vec3` is emitted as a branch on the
    // frustum test, `if ( all( … ) )`, around the texture read.
    assert!(mapped.contains("if ( all("), "the frustum test:\n{mapped}");
    // `lightShadowMatrix( light )`, a render-group `mat4` uniform.
    let mat4s = |wgsl: &str| wgsl.matches("mat4x4<f32>").count();
    assert!(
        mat4s(&mapped) > mat4s(&plain),
        "the projection reads the light's shadow matrix:\n{mapped}"
    );

    assert!(!plain.contains("all("), "no map, no frustum test:\n{plain}");
}

#[test]
fn a_spot_light_has_no_map_until_one_is_set() {
    let light = SpotLight::new(Color::from_hex(0xffffff), 1.0);
    assert!(light.borrow().light().unwrap().map.is_none());
}

/// TRS37: three builds a mapped spot light's shadow inside the first arm of
/// `inSpotLightMap.select( … )` and keeps its var for the second, so outside
/// the map's frustum the shadow is whatever the var last held
/// (`webgpu_volume_lighting`'s apex). The port holds it in a private
/// var assigned only inside the frustum test, which both arms read.
#[test]
fn a_mapped_spot_lights_shadow_is_held_from_inside_the_frustum() {
    let wgsl = fragment_with(
        Some(Texture::new(4, 4, Some(vec![255; 64]))),
        Some(ShadowMap::Planar(DepthTexture::new())),
    );
    assert!(
        wgsl.contains("var<private> spotLightShadow0 : f32;"),
        "the held shadow is a private var:\n{wgsl}"
    );
    let assigned = wgsl
        .find("spotLightShadow0 = ")
        .unwrap_or_else(|| panic!("the held shadow is assigned:\n{wgsl}"));
    // The frustum test is hoisted into a var (`nodeVarN = all( … )`) that the
    // `if` reads; the assignment sits directly in that `if`'s arm, one brace
    // deep, past the shadow's own inner `if`/`else`.
    let test_var = wgsl[..assigned]
        .rfind(" = all(")
        .map(|end| {
            let start = wgsl[..end].rfind(char::is_whitespace).map_or(0, |i| i + 1);
            &wgsl[start..end]
        })
        .unwrap_or_else(|| panic!("the frustum test is a var:\n{wgsl}"));
    let arm = wgsl[..assigned]
        .rfind(&format!("if ( {test_var} ) {{"))
        .unwrap_or_else(|| panic!("assigned inside `if ( {test_var} )`:\n{wgsl}"));
    let between = &wgsl[arm..assigned];
    assert_eq!(
        between.matches('{').count() - between.matches('}').count(),
        1,
        "assigned in the frustum test's own arm:\n{wgsl}"
    );
    assert_eq!(
        wgsl.matches("spotLightShadow0 = ").count(),
        1,
        "assigned once, read by both arms:\n{wgsl}"
    );
}
