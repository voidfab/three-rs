//! Port of `three.js/examples/jsm/generators/` — procedural geometry
//! generators.

mod skyscraper_generator;
mod skyscraper_material;
mod tree_generator;

pub use skyscraper_generator::{
    pick_building_color, BaseStyle, Footprint, PartId, SkyscraperGenerator, SkyscraperParameters,
    TierFractions, BUILDING_PALETTE,
};
pub use skyscraper_material::{bump_normal, create_skyscraper_material};
pub use tree_generator::{
    create_tree_material, TreeGenerator, TreeMaterialParameters, TreeParameters,
};
