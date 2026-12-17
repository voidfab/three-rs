//! `MeshPhysicalMaterial.retroreflectivity` (three r187) against three's own
//! output for `webgpu_materials_retroreflection`'s cone bands
//! (`MeshPhysicalNodeMaterial( { color: 0xf7f0d6, roughness: 0.22,
//! retroreflectivity: 1 } )`, lit by a point light and the scene's PMREM).
//!
//! Three's dump of that page (three.js at 5f610f5 through
//! `tools/dump-webgpu.mjs` on Metal) holds the band material's fragment
//! module; the lines below are copied from it. The whole module is not
//! diffed: the page's lights, fog and PMREM give it a hundred lines this test
//! does not build, and the `nodeConst` numbering of the rest is a standing
//! divergence (`docs/nodes.md` §8). What is checked is what retroreflection
//! adds: the property assigned from its uniform, the view direction reflected
//! in the normal, the Fresnel and the GGX lobe about it mixed in by the
//! clamped property, and the second environment read mixed in the same way.

use three_rs::lights::LightKind;
use three_rs::materials::environment::Environment;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::Color;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::NodeBuilder;

fn fragment(retroreflectivity: f64) -> String {
    let mut material = MeshBasicNodeMaterial::physical(Color::from_hex(0xf7f0d6), 0.22, 0.0);
    material.retroreflectivity = retroreflectivity;
    let environment =
        PmremEnvironment::from_equirectangular(&three_rs::Texture::new(2, 1, Some(vec![0; 8])));
    let ctx = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Point,
            shadow_map: None,
            map: None,
            ies_map: None,
            color_node: None,
            projected_color: None,
            projector: false,
        }],
        environment: Some(Environment::Pmrem(environment.handle())),
        ..SetupContext::default()
    };
    let flow = setup(&material, &ctx, None);
    NodeBuilder::new()
        .with_output_components(4)
        .build(&flow)
        .fragment_wgsl
}

/// `retroreflectivity: 0` is three's default and builds the material it
/// built before r187: no property, no second lobe, no second read.
#[test]
fn no_retroreflectivity_builds_no_retro_lobe() {
    let wgsl = fragment(0.0);
    assert!(!wgsl.contains("Retroreflectivity"), "{wgsl}");
    assert!(
        !wgsl.contains("reflect( ( - positionViewDirection ), normalView );"),
        "{wgsl}"
    );
}

#[test]
fn the_retro_lobe_is_threes() {
    let wgsl = fragment(1.0);
    // `var<private> Retroreflectivity : f32;` and `retroreflectivity.assign(
    // materialRetroreflectivity )` in `setupVariants()`.
    assert!(
        wgsl.contains("var<private> Retroreflectivity : f32;"),
        "{wgsl}"
    );
    assert!(
        wgsl.lines().any(|l| l
            .trim_start()
            .starts_with("Retroreflectivity = object.nodeUniform")),
        "{wgsl}"
    );
    // `positionViewDirection.negate().reflect( normalView )`, one per light.
    assert_eq!(
        wgsl.matches("reflect( ( - positionViewDirection ), normalView );")
            .count(),
        1,
        "{wgsl}"
    );
    // `F = mix( F, retroF, retroreflectivity.clamp() )` into the diffuse
    // term, `specularBRDF = mix( … )` into the specular one, and
    // `retroreflectivity.clamp().mix( radiance, retroRadiance )`: three
    // clamped mixes in all.
    assert_eq!(
        wgsl.matches(", clamp( Retroreflectivity, 0.0, 1.0 ) )")
            .count(),
        3,
        "{wgsl}"
    );
    // Both GGX lobes are in the light's one `directSpecular` sum (the line
    // after the reset to zero), mixed by
    // the clamped property, as three's dump has them: two calls of
    // `V_GGX_SmithCorrelated` (the definition is `fn V_GGX_SmithCorrelated (`,
    // with a space) for the one light.
    let specular = wgsl
        .lines()
        .find(|l| {
            l.trim_start().starts_with("directSpecular = ") && l.contains("V_GGX_SmithCorrelated(")
        })
        .unwrap_or_else(|| panic!("no directSpecular line with a GGX lobe:\n{wgsl}"));
    assert_eq!(
        specular.matches("V_GGX_SmithCorrelated(").count(),
        2,
        "{specular}"
    );
    assert_eq!(wgsl.matches("V_GGX_SmithCorrelated(").count(), 2, "{wgsl}");
    assert!(
        specular.contains(", clamp( Retroreflectivity, 0.0, 1.0 ) )"),
        "{specular}"
    );
    // `createRetroRadianceContext`'s direction: the view direction mixed
    // towards the normal by `pow4( roughness )`.
    assert!(
        wgsl.contains(
            "normalize( mix( positionViewDirection, normalView, ( ( ( Roughness * Roughness ) * Roughness ) * Roughness ) ) )"
        ),
        "{wgsl}"
    );
}
