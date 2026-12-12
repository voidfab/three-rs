//! `Renderer._getShadowNodes( material )`'s position rule (`webgpu_caustics`,
//! TRS4): the shadow pass draws a caster at `material.castShadowPositionNode`
//! when it has one, else at `material.positionNode`, else where its geometry
//! puts it. No GPU is needed: the rule is the override material's
//! `positionNode`.

use three_rs::lights::ShadowMapType;
use three_rs::materials::{shadow_material_for, MeshBasicNodeMaterial};
use three_rs::math::Color;
use three_rs::nodes::tsl::{position_local, vec3};

#[track_caller]
fn assert_same(
    got: Option<&three_rs::nodes::NodeRef>,
    want: &three_rs::nodes::NodeRef,
    what: &str,
) {
    let got = got.unwrap_or_else(|| panic!("{what}: the shadow material has no positionNode"));
    assert!(
        got.key() == want.key(),
        "{what}: the shadow material's positionNode is another node"
    );
}

#[test]
fn cast_shadow_position_node_then_position_node_then_none() {
    let lifted = position_local().add(vec3(0.0, 1.0, 0.0));
    let pushed = position_local().add(vec3(5.0, 0.0, 0.0));

    // Neither: the shadow pass keeps the geometry's position.
    let plain = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    assert!(shadow_material_for(&plain, ShadowMapType::Pcf)
        .position_node
        .is_none());

    // `positionNode` alone: the caster's shadow follows the moved geometry.
    let mut moved = plain.clone();
    moved.position_node = Some(lifted.clone());
    assert_same(
        shadow_material_for(&moved, ShadowMapType::Pcf)
            .position_node
            .as_ref(),
        &lifted,
        "positionNode",
    );

    // `castShadowPositionNode` wins over `positionNode`, on every map type.
    let mut cast = moved.clone();
    cast.cast_shadow_position_node = Some(pushed.clone());
    for ty in [ShadowMapType::Basic, ShadowMapType::Pcf, ShadowMapType::Vsm] {
        assert_same(
            shadow_material_for(&cast, ty).position_node.as_ref(),
            &pushed,
            "castShadowPositionNode",
        );
    }
}
