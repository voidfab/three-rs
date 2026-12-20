//! Port of `three.js/examples/jsm/` — the addons, the tier above the core
//! library that three.js ships from a separate directory and that applications
//! import as `three/addons/…`.
//!
//! The crate keeps them in a module rather than a workspace crate (which is
//! what `scouts/webgpu_lines_fat/PLAN.md` §9 proposed) for one reason: the e2e
//! harness pulls each example into `tests/e2e/main.rs` with `#[path =
//! "../../examples/…"]`, so an example that lived in another crate would need
//! its own test binary and the ladder would stop being one command. Where an
//! addon needs no core change — `controls` — it is a workspace crate, and that
//! stays the preferred shape. See `README.md`, "Addons".
//!
//! [`controls::OrbitControls`] is the exception, and for the harness reason
//! above: most of the graded examples create one in their `init()`, and an
//! example included by path cannot reach a crate that depends on this one. The
//! `three-rs-controls` workspace crate is a different addon — a map camera
//! over a ground, not a port of anything in three.js — and stays where it is.
//!
//! [`hud_chrome`] is not a port either: the fork's own builder for heads-up
//! chrome in one-pixel lines (rings, ticks, brackets, crop marks, a floor
//! grid) over `LineDashedNodeMaterial` (TRS66). It lives here for the same
//! harness reason: the fork's `hud_chrome` scene, included by path into the
//! pages crate, builds its frame with it.

pub mod bitonic_sort;
pub mod buffer_geometry_utils;
pub mod camera_utils;
pub mod clustered_lighting;
pub mod controls;
pub mod counting_sort;
pub mod csm;
pub mod curve_modifier_gpu;
pub mod dynamic_lighting;
pub mod gaussian_splat_utils;
pub mod generators;
pub mod geometry_utils;
pub mod grounded_skybox;
pub mod helpers;
pub mod hud_chrome;
pub mod improved_noise;
pub mod lighting;
pub mod lights;
pub mod lines;
pub mod loft_geometry;
pub mod materialx_hextile;
pub mod materialx_loader;
pub mod mikktspace;
pub mod objects;
pub mod raymarching;
pub mod rect_area_light_helper;
pub mod simplex_noise;
pub mod skeleton_utils;
pub mod soft_particles;
pub mod text_geometry;
pub mod texture_helper;
pub mod textures;
pub mod tile_shadow;
pub mod wood_node_material;
