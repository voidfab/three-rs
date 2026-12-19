//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! `TileShadowNode.updateBefore()` / `updateShadow()`
//! (three.js/examples/jsm/tsl/shadows/TileShadowNode.js): the tiles of a
//! light's tiled shadow, each drawn into its own layer of the node's array
//! depth texture. A nested `renderer.render()`, so it lives with the
//! renderer.

use crate::cameras::RenderCamera;
use crate::core::ObjectRef;
use crate::lights::{LightObject, ShadowFilter, ShadowFilterMap, ShadowMapType};
use crate::materials::phong::ShadowMap;
use crate::math::Matrix4;
use crate::objects::Scene;
use crate::textures::TextureFilter;

use super::{ClearOps, PassTarget, Rect, Renderer, UniformContext};

impl Renderer {
    /// A `DirectionalLight` whose `shadow.shadowNode` is a `TileShadowNode`,
    /// at `index`.
    ///
    /// The node's first setup (`init()`) makes the array depth texture and
    /// the placeholder lights; `updateBefore()` then re-syncs each
    /// placeholder to the light and its camera to its tile (`update()`),
    /// and `updateShadow()` renders the scene once per tile —
    /// `shadow.updateMatrices( lwLight )` and the tile's camera — into the
    /// tile's layer, depth cleared to 1. `renderer.render( scene,
    /// cameraArray )` draws every layer in one call in three; the port
    /// draws one pass per layer, each culled against its own tile's camera
    /// (three culls against the union of the tiles; what a tile's camera
    /// does not see draws nothing into its layer either way).
    ///
    /// `shadow.autoUpdate` is on for every page the port grades, so the
    /// tiles render every frame, as three's do.
    pub(super) fn render_tile_shadow(
        &mut self,
        index: usize,
        node: &ObjectRef,
        scene: &Scene,
        camera: &dyn RenderCamera,
    ) {
        let shadow_type = self.shadow_map_type.resolved();

        // The light's world position and its target's (what
        // `syncLightTransformation()` reads through `getWorldPosition()`),
        // and the parent's world matrix the placeholders are added under.
        let (tile, light_shadow, light_position, light_target, parent_world, filter_node) = {
            let object = node.borrow();
            let light_position = LightObject::world_position(&object.matrix_world);
            let light = object
                .light()
                .expect("three-rs: the light list only holds lights");
            let shadow = light
                .shadow
                .as_ref()
                .expect("three-rs: a tiled light has a shadow");
            let parent_world = object
                .parent
                .as_ref()
                .and_then(|p| p.upgrade())
                .map_or_else(Matrix4::identity, |p| p.borrow().matrix_world);
            (
                shadow
                    .tile
                    .clone()
                    .expect("three-rs: checked by the caller"),
                shadow.copied(),
                light_position,
                light.target_world_position(),
                parent_world,
                shadow.filter_node.clone(),
            )
        };

        let (tiles, depth_texture) = {
            let mut tile = tile.borrow_mut();
            // `setup( builder )`: `if ( this.lights.length === 0 )
            // this.init( builder )`.
            if tile.lights.is_empty() {
                tile.init(&light_shadow, &light_position, &light_target);
            }
            tile.update(&light_shadow, &light_position, &light_target);

            for light in tile.lights.iter_mut() {
                // `lwLight.updateMatrixWorld( true )` under the light's
                // parent, then `shadow.updateMatrices( light )`.
                let mut position = light.position;
                position.apply_matrix4(&parent_world);
                let mut target = light.target;
                target.apply_matrix4(&parent_world);
                light.shadow.update_matrices(position, target);
            }
            let shadows: Vec<_> = tile.lights.iter().map(|l| l.shadow.clone()).collect();
            (
                shadows,
                tile.depth_texture
                    .clone()
                    .expect("three-rs: init() made the array depth texture"),
            )
        };

        // `ShadowNode.setupShadow()` on the shared texture: `LinearFilter`
        // for `PCFShadowMap`, `NearestFilter` otherwise.
        let depth_filter = if shadow_type == ShadowMapType::Pcf {
            TextureFilter::Linear
        } else {
            TextureFilter::Nearest
        };
        depth_texture.set_filters(depth_filter, depth_filter);

        // `builder.createRenderTarget( w, h, { format: RedFormat, depth:
        // tileCount, useArrayDepthTexture: true } )` with the array as its
        // depth texture. The colour layers are drawn and never read.
        let (width, height, layers) = {
            let inner = depth_texture.inner().borrow();
            (inner.width, inner.height, inner.depth)
        };
        let cached = self
            .tile_shadow_colors
            .get(&index)
            .filter(|(id, _)| *id == depth_texture.id())
            .map(|(_, color)| color.clone());
        let color = match cached {
            Some(color) if depth_texture.inner().borrow().gpu.is_some() => color,
            _ => {
                let gpu = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("three-rs tile shadow depth array"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: layers,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: depth_texture.gpu_format(),
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                depth_texture.inner().borrow_mut().gpu = Some(gpu);
                let color = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("three-rs tile shadow map"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: layers,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                });
                self.tile_shadow_colors
                    .insert(index, (depth_texture.id(), color.clone()));
                color
            }
        };

        for (layer, shadow) in tiles.iter().enumerate() {
            let projection = shadow.camera.projection_matrix();
            let view = shadow.camera.matrix_world_inverse();
            let items =
                self.shadow_pass_items(scene, camera, &projection, &view, shadow_type, true);

            let uniforms = UniformContext {
                camera_projection: projection,
                camera_projection_inverse: {
                    let mut inverse = projection;
                    inverse.invert();
                    inverse
                },
                camera_view: view,
                camera_world: shadow.camera.matrix_world(),
                time: self.node_frame.time,
                delta_time: self.node_frame.delta_time,
                frame_id: self.node_frame.frame_id as u32,
                ..Default::default()
            };

            let layer_view = |texture: &wgpu::Texture| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer as u32,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            };
            let depth_view = {
                let inner = depth_texture.inner().borrow();
                layer_view(
                    inner
                        .gpu
                        .as_ref()
                        .expect("three-rs: the tile shadow's array is created above"),
                )
            };
            let pass_target = PassTarget {
                color: layer_view(&color),
                extra_colors: Vec::new(),
                extra_color_targets: Vec::new(),
                color_blend: None,
                clear_colors: Vec::new(),
                resolve: None,
                color_texture: None,
                depth: Some(depth_view),
                depth_texture: None,
                color_format: wgpu::TextureFormat::Rgba8Unorm,
                depth_format: Some(depth_texture.gpu_format()),
                sample_count: 1,
                width,
                height,
                // Each tile's camera draws its whole layer.
                viewport: Rect::full(width, height),
                scissor: None,
                depth_slice: None,
                y_flip: false,
                volume: None,
            };

            self.draw(
                &items,
                uniforms,
                &pass_target,
                ClearOps::all([0.0, 0.0, 0.0, 0.0]),
            );
        }

        // `shadow.filterNode || getShadowFilterFn( type )`; VSM, which three
        // does not support here, reads through PCF.
        let filter = match (filter_node, shadow_type) {
            (Some(filter), _) => ShadowFilter::Custom(filter),
            (None, ShadowMapType::Basic) => ShadowFilter::Basic,
            (None, _) => ShadowFilter::Pcf,
        };
        self.shadow_maps.insert(
            index,
            ShadowMap::Tile {
                map: ShadowFilterMap::Depth(depth_texture),
                filter,
                tiles: tiles.len(),
            },
        );
    }
}
