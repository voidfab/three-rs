//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/jsm/tsl/shadows/TileShadowNode.js` — tiled
//! shadow mapping for a `DirectionalLight` on `WebGPURenderer`.
//!
//! A [`TileShadowNode`] given to a light's shadow
//! ([`LightShadow::tile`](super::LightShadow::tile), three's
//! `light.shadow.shadowNode = tsm`) splits the light's orthographic shadow
//! camera into `tilesX` x `tilesY` tiles. Each tile gets a placeholder light
//! ([`TileLight`], three's `LwLight`) carrying a copy of the light's shadow
//! whose camera covers that tile alone, and every tile renders into its own
//! layer of one array depth texture (three's `ShadowDepthArrayTexture`, a
//! `DepthTexture` with `depth = tileCount` and `LessCompare`), at the full
//! map size: four tiles of a 4096² map shade like one 8192² map. A receiver
//! reads every tile's `ShadowNode` — each one `1` outside its own tile — and
//! takes the smallest.
//!
//! Three renders the tiles with one `renderer.render( scene, cameraArray )`
//! of an `ArrayCamera` into the layered target; the port draws one pass per
//! layer with that tile's camera, the same depth in the same layer.
//!
//! **Note** (three's own): `VSMShadowMap` is not supported. Three warns and
//! draws the depth only; the port reads the tiles through `PCFShadowFilter`
//! under it.

use std::cell::RefCell;
use std::rc::Rc;

use crate::math::{CoordinateSystem, Vector2, Vector3};
use crate::nodes::tsl::{
    float, mix, normal_world, shadow_intensity, shadow_normal_bias, shadow_position_world, to_var,
    uniform, vec4_join,
};
use crate::nodes::{NodeRef, Type, UniformGroup, UniformSource};
use crate::textures::DepthTexture;

use super::light_shadow::{LightShadow, ShadowCamera};
use super::shadow_filter::{ShadowFilter, ShadowFilterMap};

/// The most tiles one [`TileShadowNode`] can have in the port: the renderer
/// keeps each light's per-tile shadow matrices in a fixed array.
pub const MAX_TILES: usize = 16;

/// `TileShadowNode`'s `options` — `tilesX` and `tilesY` (default 2 each),
/// `resolution` (the light's `shadow.mapSize` when `None`) and `debug`.
#[derive(Clone, Copy, Debug)]
pub struct TileShadowOptions {
    /// `options.tilesX` — the number of tiles along X.
    pub tiles_x: usize,
    /// `options.tilesY` — the number of tiles along Y.
    pub tiles_y: usize,
    /// `options.resolution` — every tile's map size.
    pub resolution: Option<Vector2>,
    /// `options.debug`.
    pub debug: bool,
}

impl Default for TileShadowOptions {
    fn default() -> Self {
        Self {
            tiles_x: 2,
            tiles_y: 2,
            resolution: None,
            debug: false,
        }
    }
}

/// `this.config` — the options with their defaults filled in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileShadowConfig {
    /// `config.tilesX`.
    pub tiles_x: usize,
    /// `config.tilesY`.
    pub tiles_y: usize,
    /// `config.resolution` — `{ width, height }`.
    pub resolution: Vector2,
    /// `config.debug`.
    pub debug: bool,
}

/// One entry of `this.tiles`: the tile's span of the shadow camera, each
/// axis as a `[ start, end )` fraction, and its index (its layer).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    /// `tile.x`.
    pub x: [f64; 2],
    /// `tile.y` — row 0 is the top row.
    pub y: [f64; 2],
    /// `tile.index` — `y * tilesX + x`.
    pub index: usize,
}

/// `this.shadowSize` — the light's shadow camera bounds at construction,
/// which `init()` tiles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowSize {
    /// `shadowSize.top`.
    pub top: f64,
    /// `shadowSize.bottom`.
    pub bottom: f64,
    /// `shadowSize.left`.
    pub left: f64,
    /// `shadowSize.right`.
    pub right: f64,
}

/// `class LwLight extends Object3D` — one tile's shadow caster: no light of
/// its own, an `Object3D` with a `target` (both added to the light's parent)
/// and a copy of the light's shadow whose camera covers the tile.
#[derive(Clone)]
pub struct TileLight {
    /// `lwLight.position` — the source light's world position, set as the
    /// placeholder's position under the light's parent.
    pub position: Vector3,
    /// `lwLight.target.position`, in the same space.
    pub target: Vector3,
    /// `lwLight.castShadow` (true).
    pub cast_shadow: bool,
    /// `lwLight.shadow` — `light.shadow.clone()` with the tile's bounds and
    /// `shadow.camera.userData.tileIndex`.
    pub shadow: LightShadow,
    /// `lShadow.camera.userData.tileIndex`.
    pub tile_index: usize,
}

/// `class TileShadowNode extends ShadowBaseNode`. See the module
/// documentation.
///
/// Shared ([`TileShadowNodeRef`]) between the page, which may read it, and
/// the light's shadow, which the renderer reads it through.
pub struct TileShadowNode {
    /// `this.config`.
    pub config: TileShadowConfig,
    /// `this.debug`.
    pub debug: bool,
    /// `this.initialLightDirection` — the light's normalized
    /// light-to-target direction at construction.
    pub initial_light_direction: Vector3,
    /// `this.shadowSize`.
    pub shadow_size: ShadowSize,
    /// `this.tiles`.
    pub tiles: Vec<Tile>,
    /// `this.lights` — one placeholder per tile, empty until the node's first
    /// setup (`init()`).
    pub lights: Vec<TileLight>,
    /// `this.shadowMap.depthTexture` — the `ShadowDepthArrayTexture`, one
    /// layer per tile. `None` until `init()`.
    pub depth_texture: Option<DepthTexture>,
}

/// A [`TileShadowNode`] as a page and a light's shadow both hold it.
pub type TileShadowNodeRef = Rc<RefCell<TileShadowNode>>;

impl TileShadowNode {
    /// `new TileShadowNode( light, options )` for a directional light whose
    /// shadow is `shadow`, at `light_position` aiming at `target_position`
    /// (both world positions, which `updateLightDirection()` reads). The
    /// node is then given to that light's shadow
    /// ([`LightShadow::tile`](super::LightShadow::tile)).
    #[allow(clippy::new_ret_no_self)] // a shared handle, as three's object is
    pub fn new(
        shadow: &LightShadow,
        light_position: &Vector3,
        target_position: &Vector3,
        options: TileShadowOptions,
    ) -> TileShadowNodeRef {
        // `options.tilesX || 2` — a 0 falls back to the default as well.
        let tiles_x = if options.tiles_x == 0 {
            2
        } else {
            options.tiles_x
        };
        let tiles_y = if options.tiles_y == 0 {
            2
        } else {
            options.tiles_y
        };
        let config = TileShadowConfig {
            tiles_x,
            tiles_y,
            resolution: options.resolution.unwrap_or(shadow.map_size),
            debug: options.debug,
        };
        assert!(
            tiles_x * tiles_y <= MAX_TILES,
            "three-rs: TileShadowNode supports at most {MAX_TILES} tiles, got {}",
            tiles_x * tiles_y
        );

        let ShadowCamera::Orthographic(camera) = &shadow.camera else {
            panic!(
                "three-rs: TileShadowNode tiles a directional light's orthographic shadow camera"
            );
        };
        let shadow_size = ShadowSize {
            top: camera.top,
            bottom: camera.bottom,
            left: camera.left,
            right: camera.right,
        };

        let mut node = Self {
            config,
            debug: config.debug,
            initial_light_direction: Vector3::ZERO,
            shadow_size,
            tiles: generate_tiles(tiles_x, tiles_y),
            lights: Vec::new(),
            depth_texture: None,
        };
        node.update_light_direction(light_position, target_position);
        Rc::new(RefCell::new(node))
    }

    /// `updateLightDirection()` — `target - position`, normalized.
    pub fn update_light_direction(&mut self, light_position: &Vector3, target_position: &Vector3) {
        let mut direction = Vector3::ZERO;
        direction.sub_vectors(target_position, light_position);
        direction.normalize();
        self.initial_light_direction = direction;
    }

    /// `init( builder )`: the array depth texture (`resolution`, one layer
    /// per tile, `LessCompare`) and one placeholder light per tile with a
    /// copy of `light_shadow` (its `filterNode` kept) whose camera spans the
    /// tile of [`shadow_size`](Self::shadow_size), then
    /// `syncLightTransformation()` from the light at `light_position` aiming
    /// at `target_position`.
    pub fn init(
        &mut self,
        light_shadow: &LightShadow,
        light_position: &Vector3,
        target_position: &Vector3,
    ) {
        let width = self.shadow_size.right - self.shadow_size.left;
        let height = self.shadow_size.top - self.shadow_size.bottom;

        let tile_count = self.tiles.len();
        let shadow_width = self.config.resolution.x as u32;
        let shadow_height = self.config.resolution.y as u32;

        // Clear existing lights/nodes if re-initializing.
        self.lights.clear();

        let depth_texture = DepthTexture::new_array(shadow_width, shadow_height, tile_count as u32);
        depth_texture.set_compare_function(wgpu::CompareFunction::Less);
        self.depth_texture = Some(depth_texture);

        for tile in &self.tiles {
            let mut shadow = light_shadow.copied();
            shadow.filter_node = light_shadow.filter_node.clone();
            {
                let ShadowCamera::Orthographic(camera) = &mut shadow.camera else {
                    unreachable!("three-rs: checked by TileShadowNode::new");
                };
                camera.left = self.shadow_size.left + width * tile.x[0];
                camera.right = self.shadow_size.left + width * tile.x[1];
                camera.top = self.shadow_size.bottom + height * tile.y[1];
                camera.bottom = self.shadow_size.bottom + height * tile.y[0];
                camera.near = light_shadow.camera.near();
                camera.far = light_shadow.camera.far();
                // `ShadowNode.setupShadow()`'s `shadow.camera.coordinateSystem
                // = camera.coordinateSystem`.
                camera.coordinate_system = CoordinateSystem::WebGpu;
            }
            shadow.bias = light_shadow.bias;

            let mut light = TileLight {
                position: Vector3::ZERO,
                target: Vector3::ZERO,
                cast_shadow: true,
                shadow,
                tile_index: tile.index,
            };
            sync_light_transformation(&mut light, light_position, target_position);
            self.lights.push(light);
        }
    }

    /// `update()`: each placeholder re-synced to the light, and its camera
    /// re-spanned over its tile of the light's shadow camera as it is now
    /// (`light_shadow.camera`'s bounds, near and far).
    pub fn update(
        &mut self,
        light_shadow: &LightShadow,
        light_position: &Vector3,
        target_position: &Vector3,
    ) {
        let ShadowCamera::Orthographic(shadow_cam) = &light_shadow.camera else {
            panic!(
                "three-rs: TileShadowNode tiles a directional light's orthographic shadow camera"
            );
        };
        let ls_min = Vector2::new(shadow_cam.left, shadow_cam.bottom);
        let ls_max = Vector2::new(shadow_cam.right, shadow_cam.top);
        let full_width = ls_max.x - ls_min.x;
        let full_height = ls_max.y - ls_min.y;

        for (light, tile) in self.lights.iter_mut().zip(&self.tiles) {
            sync_light_transformation(light, light_position, target_position);
            let ShadowCamera::Orthographic(camera) = &mut light.shadow.camera else {
                unreachable!("three-rs: a tile light's shadow camera is orthographic");
            };
            camera.left = ls_min.x + tile.x[0] * full_width;
            camera.right = ls_min.x + tile.x[1] * full_width;
            camera.bottom = ls_min.y + tile.y[0] * full_height;
            camera.top = ls_min.y + tile.y[1] * full_height;
            camera.near = shadow_cam.near;
            camera.far = shadow_cam.far;
            camera.update_projection_matrix();
        }
    }
}

/// `generateTiles( tilesX, tilesY )` — row-major from the top row: tile
/// `index = y * tilesX + x` spans `[ x / tilesX, ( x + 1 ) / tilesX )`
/// across and, for row `y`, `[ ( tilesY - 1 - y ) / tilesY, ( tilesY - y )
/// / tilesY )` up.
pub fn generate_tiles(tiles_x: usize, tiles_y: usize) -> Vec<Tile> {
    let tile_width = 1.0 / tiles_x as f64;
    let tile_height = 1.0 / tiles_y as f64;

    let mut tiles = Vec::with_capacity(tiles_x * tiles_y);
    for y in 0..tiles_y {
        for x in 0..tiles_x {
            tiles.push(Tile {
                x: [x as f64 * tile_width, (x + 1) as f64 * tile_width],
                // Start from top row.
                y: [
                    (tiles_y - 1 - y) as f64 * tile_height,
                    (tiles_y - y) as f64 * tile_height,
                ],
                index: y * tiles_x + x,
            });
        }
    }

    tiles
}

/// `syncLightTransformation( lwLight, sourceLight )`: the placeholder at the
/// source light's world position, its target `targetDistance` along the
/// source's light-to-target direction — the source's target's world
/// position, up to rounding.
fn sync_light_transformation(
    light: &mut TileLight,
    source_position: &Vector3,
    source_target: &Vector3,
) {
    let mut forward = Vector3::ZERO;
    forward.sub_vectors(source_target, source_position);
    let target_distance = forward.length();
    forward.normalize();
    light.position = *source_position;
    light.target = *source_position;
    forward.multiply_scalar(target_distance);
    light.target.add(&forward);
}

/// `uniform( 'mat4' )` of tile `tile`'s `ShadowNode`: its `shadow.matrix`
/// (`lightShadowMatrix( lwLight )`).
pub(crate) fn tile_shadow_matrix(index: usize, tile: usize) -> NodeRef {
    uniform(
        UniformSource::TileShadowMatrix(index, tile),
        Type::Mat4,
        UniformGroup::Render,
        None,
    )
}

/// `TileShadowNode.setup()` for the light at `index`, whose tiles are the
/// layers of `map`: `setupShadowPosition()` (pushed by the caller), then
/// `min( ...this._shadowNodes ).toVar( 'shadowValue' )`, each tile's node a
/// `ShadowNode.setupShadow()` — `lightShadowMatrix( lwLight ) * (
/// shadowPositionWorld + normalWorld * normalBias )`, its shadow coordinate,
/// the filter on layer `tile` behind the frustum test, then `mix( 1, shadow,
/// shadowIntensity ).toVar()`.
///
/// A tile's `bias`, `normalBias` and `intensity` are its copy's, which equal
/// the light's (`light.shadow.clone()`, then `lShadow.bias =
/// light.shadow.bias`), so the port reads the light's own.
pub(crate) fn tile_shadow_factor(
    index: usize,
    map: &ShadowFilterMap,
    filter: &ShadowFilter,
    tiles: usize,
    out: &mut Vec<NodeRef>,
) -> NodeRef {
    let biased = vec4_join(vec![
        shadow_position_world().add(normal_world().mul(shadow_normal_bias(index))),
        float(1.0),
    ]);

    let mut value: Option<NodeRef> = None;
    for tile in 0..tiles {
        let position = tile_shadow_matrix(index, tile).mul(biased.clone());
        let coord = crate::materials::phong::shadow_coord(index, position);
        let shadow = crate::materials::phong::shadow_filter_test_layer(
            index,
            map,
            filter,
            coord,
            tile as u32,
        );
        let output = to_var(None, mix(float(1.0), shadow, shadow_intensity(index)));
        out.push(output.clone());
        value = Some(match value {
            Some(acc) => acc.min(output),
            None => output,
        });
    }

    let ret = to_var(
        Some("shadowValue"),
        value.expect("three-rs: a TileShadowNode has at least one tile"),
    );
    out.push(ret.clone());
    ret
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `generateTiles( 2, 2 )`: tile 0 is the top-left quarter, tile 3 the
    /// bottom-right, as three numbers them.
    #[test]
    fn generate_tiles_starts_from_the_top_row() {
        let tiles = generate_tiles(2, 2);
        assert_eq!(
            tiles,
            vec![
                Tile {
                    x: [0.0, 0.5],
                    y: [0.5, 1.0],
                    index: 0
                },
                Tile {
                    x: [0.5, 1.0],
                    y: [0.5, 1.0],
                    index: 1
                },
                Tile {
                    x: [0.0, 0.5],
                    y: [0.0, 0.5],
                    index: 2
                },
                Tile {
                    x: [0.5, 1.0],
                    y: [0.0, 0.5],
                    index: 3
                },
            ]
        );
        assert_eq!(generate_tiles(3, 1).len(), 3);
        assert_eq!(generate_tiles(3, 1)[2].x, [2.0 / 3.0, 1.0]);
    }

    /// The tiles of `init()` cover the light's shadow camera exactly, and
    /// `update()` re-spans them over the light's camera as it is now.
    #[test]
    fn the_tiles_cover_the_shadow_camera() {
        let mut shadow = LightShadow::directional();
        shadow.camera.set_bounds(-180.0, 180.0, 180.0, -160.0);
        shadow.camera.set_near(1.0);
        shadow.camera.set_far(200.0);
        shadow.map_size = Vector2::new(4096.0, 4096.0);
        let position = Vector3::new(0.0, 80.0, 30.0);
        let target = Vector3::ZERO;
        let node = TileShadowNode::new(&shadow, &position, &target, TileShadowOptions::default());
        let mut node = node.borrow_mut();
        node.init(&shadow, &position, &target);
        assert_eq!(node.lights.len(), 4);
        let depth = node.depth_texture.clone().unwrap();
        assert_eq!(depth.depth(), 4);
        assert!(depth.is_array());
        assert_eq!(depth.compare_function(), wgpu::CompareFunction::Less);

        let bounds = |light: &TileLight| match &light.shadow.camera {
            ShadowCamera::Orthographic(c) => (c.left, c.right, c.top, c.bottom),
            ShadowCamera::Perspective(_) => unreachable!(),
        };
        assert_eq!(bounds(&node.lights[0]), (-180.0, 0.0, 180.0, 10.0));
        assert_eq!(bounds(&node.lights[3]), (0.0, 180.0, 10.0, -160.0));
        assert_eq!(node.lights[2].position, position);
        assert!((node.lights[2].target.length()) < 1e-12);

        shadow.camera.set_bounds(-100.0, 100.0, 50.0, -50.0);
        node.update(&shadow, &position, &target);
        assert_eq!(bounds(&node.lights[1]), (0.0, 100.0, 50.0, 0.0));
        assert_eq!(bounds(&node.lights[2]), (-100.0, 0.0, 0.0, -50.0));
    }
}
