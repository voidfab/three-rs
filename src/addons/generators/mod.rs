//! Port of `three.js/examples/jsm/generators/` — procedural geometry
//! generators.

mod tree_generator;

pub use tree_generator::{
    create_tree_material, TreeGenerator, TreeMaterialParameters, TreeParameters,
};
