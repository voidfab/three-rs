//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! `three/addons/tsl/shadows/`: `TileShadowNode`, tiled shadow mapping for
//! `WebGPURenderer` — a directional light's shadow camera split into tiles,
//! each a layer of one array depth texture.
//! The node lives in [`crate::lights`], beside the other shadows the
//! renderer draws; this module is where a page imports it from, as three's
//! pages import `three/addons/tsl/shadows/TileShadowNode.js`.
//!
//! `TileShadowNodeHelper.js` (the tiles' debug quads and camera helpers) is
//! not ported.

pub use crate::lights::{
    tile_shadow_generate_tiles as generate_tiles, Tile, TileLight, TileShadowConfig,
    TileShadowNode, TileShadowNodeRef, TileShadowOptions, TileShadowSize,
    TILE_SHADOW_MAX_TILES,
};
