//! Ports of `three.js/src/lights`: `Light`, the six light types this port
//! uses, the `LightShadow` family and `PointShadowNode`, the cascades of
//! `three.js/examples/jsm/lights/SunLightShadow.js` / `SunShadowNode.js`
//! of `three.js/examples/jsm/csm/CSMShadowNode.js` / `CSMFrustum.js` and of
//! `three.js/examples/jsm/tsl/shadows/TileShadowNode.js`, which the renderer
//! draws.

mod csm_shadow;
mod light;
mod light_object;
mod light_shadow;
pub(crate) mod point_shadow;
mod rect_area;
mod shadow_filter;
mod sun_shadow;
mod tile_shadow;

pub(crate) use csm_shadow::csm_shadow_factor;
pub use csm_shadow::{
    CsmCamera, CsmData, CsmFrustum, CsmFrustumData, CsmFrustumVertices, CsmLight, CsmMode,
    CsmShadowNode, CsmShadowNodeRef, CsmSplitsCallback, MAX_CASCADES as CSM_MAX_CASCADES,
};
pub use light::Light;
pub(crate) use light_object::probe_grid_node;
pub(crate) use light_object::sun_light_node;
pub use light_object::{
    AmbientLight, DirectionalLight, HemisphereLight, IesSpotLight, LightKind, LightObject,
    LightProbe, PointLight, ProjectedColor, ProjectorLight, RectAreaLight, SpotLight,
};
pub use light_shadow::{LightShadow, ShadowCamera};
pub use point_shadow::{basic_point_shadow_filter, point_shadow_filter};
pub(crate) use point_shadow::{point_shadow, point_shadow_filtered, CUBE_DIRECTIONS, CUBE_UPS};
pub use rect_area::{ltc, set_ltc, RectAreaLtc};
pub use shadow_filter::{
    basic_shadow_filter, pcf_shadow_filter, vsm_pass_horizontal, vsm_pass_vertical,
    vsm_shadow_filter, ShadowFilter, ShadowFilterFn, ShadowFilterInputs, ShadowFilterMap,
    ShadowMapType,
};
pub(crate) use sun_shadow::sun_shadow_factor;
pub use sun_shadow::{
    SunCascades, SunViewCamera, CASCADE_COUNT as SUN_CASCADE_COUNT,
    CASCADE_FADE as SUN_CASCADE_FADE, FRAME_EXTENTS as SUN_FRAME_EXTENTS,
};
pub(crate) use tile_shadow::tile_shadow_factor;
pub use tile_shadow::{
    generate_tiles as tile_shadow_generate_tiles, ShadowSize as TileShadowSize, Tile, TileLight,
    TileShadowConfig, TileShadowNode, TileShadowNodeRef, TileShadowOptions,
    MAX_TILES as TILE_SHADOW_MAX_TILES,
};
