//! Port of `three.js/src/materials/nodes/LineDashedNodeMaterial.js` — the
//! one-pixel line cut into dashes (TRS65).
//!
//! The whole subclass is its `setupVariants()`: a bare `NodeMaterial` with
//! `LineDashedMaterial`'s defaults (`scale` 1, `dashSize` 3, `gapSize` 1)
//! whose fragment stage discards every point past `dashSize` in each
//! `dashSize + gapSize` period of the `lineDistance` attribute that
//! `Line.computeLineDistances()` (or `LineSegments`') writes, scaled and
//! offset:
//!
//! ```ignore
//! dashSize.assign( dashSizeNode );
//! gapSize.assign( gapSizeNode );
//! const vLineDistance = varying( attribute( 'lineDistance' ).mul( dashScaleNode ) );
//! const vLineDistanceOffset = offsetNode ? vLineDistance.add( offsetNode ) : vLineDistance;
//! vLineDistanceOffset.mod( dashSize.add( gapSize ) ).greaterThan( dashSize ).discard();
//! ```
//!
//! `offsetNode` there is the material's `offsetNode` or
//! `materialLineDashOffset`, never null, so the offset is always added — the
//! literal `0.0` for a material built at `dashOffset = 0`, as `MaterialNode`
//! makes it. The four values are [`Dash`]'s, the same reads
//! `Line2NodeMaterial`'s `_useDash` makes. The rest of the flow is the unlit
//! one ([`MaterialKind::LineDashed`](crate::materials::MaterialKind::LineDashed)).

use crate::materials::line2::Dash;
use crate::materials::MeshBasicNodeMaterial;
use crate::nodes::node::Type;
use crate::nodes::tsl::*;
use crate::nodes::NodeRef;

/// `LineDashedNodeMaterial.setupVariants()`: the fragment statements, after
/// `setupDiffuseColor()` as `NodeMaterial.setup()` orders them.
pub(crate) fn setup_variants(material: &MeshBasicNodeMaterial) -> Vec<NodeRef> {
    let dash = Dash::values(material);
    let line_distance = to_varying(
        None,
        attribute("lineDistance", Type::F32).mul(dash.scale.clone()),
    );
    let offset_distance = line_distance.add(dash.offset.clone());
    vec![
        dash_size().assign(dash.size.clone()),
        gap_size().assign(dash.gap.clone()),
        if_then(
            mod_float(offset_distance, dash_size().add(gap_size())).greater_than(dash_size()),
            vec![discard()],
        ),
    ]
}
