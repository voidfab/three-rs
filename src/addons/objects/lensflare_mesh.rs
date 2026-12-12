//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/jsm/objects/LensflareMesh.js` — `LensflareMesh`
//! and `LensflareElement`, the node-material lens flare: a light's flare
//! elements drawn as screen-space quads, faded by how much of a 16 × 16
//! patch around the light's screen position the scene covers.
//!
//! Upstream's `LensflareMesh extends Mesh` and does its work in
//! `onBeforeRender()`, in the middle of the pass, just before its own draw:
//! it copies the patch of the frame under the light into `tempMap`, draws a
//! magenta quad there with the depth test on, copies the patch again into
//! `occlusionMap` (magenta where nothing nearer covers the light), draws
//! `tempMap` back over the patch, and then draws each element, whose vertex
//! stage reads nine texels of `occlusionMap` into a visibility. The port's
//! [`Mesh`] is a constructor returning a scene-graph [`ObjectRef`], so
//! [`LensflareMesh`] holds that node, and its `onBeforeRender()` is
//! [`LensflareState::before_render`], which the renderer calls when the
//! mesh comes up in the render list and whose plan — the two copies and the
//! draws — it records right there, ahead of the mesh's own draw, as
//! `renderer.copyFramebufferToTexture()` and `renderer.renderObject()` do
//! mid-pass in three.
//!
//! Each element gets its own material, a copy of three's `material2` whose
//! `screenPosition`, `scale`, `color` and `map` are that element's: three
//! shares one material and rewrites `material2.screenPosition` and
//! `.scale` before each `renderObject()`, and reads `color` and `map` from
//! the element's mesh through `reference()`. The programs are the same text,
//! so they are one program either way.

use std::cell::RefCell;
use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, InterleavedBuffer, ObjectRef};
use crate::materials::{Blending, MeshBasicNodeMaterial};
use crate::math::{Box2, Color, Matrix4, Vector2, Vector3, Vector4};
use crate::nodes::node::SettableValue;
use crate::nodes::tsl::{
    block, float, ivec2, position_geometry, texture_load, texture_uv, to_var, uniform_settable,
    uniform_value, uv, varying_property, vec4, vec4_join,
};
use crate::nodes::Type;
use crate::objects::{Mesh, Payload};
use crate::textures::{MinFilter, Texture, TextureFilter};

/// `new LensflareElement( texture, size, distance, color )` — one flare
/// sprite: its texture, its size in pixels and its position along the line
/// from the light through the centre of the screen (`0` at the light, `1` at
/// its mirror image).
#[derive(Clone)]
pub struct LensflareElement {
    /// `element.texture`.
    pub texture: Texture,
    /// `element.size` — default `1`.
    pub size: f64,
    /// `element.distance` — default `0`.
    pub distance: f64,
    /// `element.color` — default white. The first frame that draws the
    /// element converts it from sRGB to linear in place
    /// (`mesh2.color = element.color.convertSRGBToLinear()`).
    pub color: Color,
}

impl LensflareElement {
    /// `new LensflareElement( texture, size, distance, color )`.
    pub fn new(texture: &Texture, size: f64, distance: f64, color: Color) -> Self {
        Self {
            texture: texture.clone(),
            size,
            distance,
            color,
        }
    }
}

thread_local! {
    /// `LensflareMesh.Geometry`, one per thread as upstream's is one per
    /// module.
    static GEOMETRY: Rc<BufferGeometry> = Rc::new(lensflare_geometry());
}

/// `LensflareMesh.Geometry` — a quad from `( -1, -1 )` to `( 1, 1 )`, its
/// position and uv interleaved in one buffer of stride five.
fn lensflare_geometry() -> BufferGeometry {
    let mut geometry = BufferGeometry::new();

    let float32_array: Vec<f32> = vec![
        -1.0, -1.0, 0.0, 0.0, 0.0, //
        1.0, -1.0, 0.0, 1.0, 0.0, //
        1.0, 1.0, 0.0, 1.0, 1.0, //
        -1.0, 1.0, 0.0, 0.0, 1.0,
    ];

    let interleaved_buffer = Rc::new(InterleavedBuffer::new(float32_array, 5));

    geometry.set_index(&[0, 1, 2, 0, 2, 3]);
    geometry.set_attribute(
        "position",
        BufferAttribute::interleaved(interleaved_buffer.clone(), 3, 0, false),
    );
    geometry.set_attribute(
        "uv",
        BufferAttribute::interleaved(interleaved_buffer, 2, 3, false),
    );

    geometry
}

/// `new FramebufferTexture( 16, 16 )`: `NearestFilter` both ways, no
/// mipmaps; the renderer allocates it in the pass's colour format.
fn framebuffer_texture(width: u32, height: u32) -> Texture {
    let texture = Texture::render_target(width, height, wgpu::TextureFormat::Rgba8Unorm);
    texture.set_min_filter(MinFilter::Nearest);
    texture.set_mag_filter(TextureFilter::Nearest);
    texture
}

/// An element's mesh: three's `mesh2`, created the first frame the element is
/// drawn.
struct ElementMesh {
    material: MeshBasicNodeMaterial,
    /// `material2.screenPosition` as it is set for this element.
    screen_position: SettableValue,
    /// `material2.scale` as it is set for this element.
    scale: SettableValue,
}

/// What [`LensflareState::before_render`] asks the renderer to do, in order,
/// ahead of the lens flare mesh's own draw.
pub(crate) struct LensflarePlan {
    /// `screenPositionPixels.xy`, floored as `copyFramebufferToTexture()`
    /// floors its rectangle: the top-left texel of the 16 × 16 patch.
    pub(crate) origin: (u32, u32),
    /// `tempMap`, copied before `draws[ 0 ]`.
    pub(crate) temp_map: Texture,
    /// `occlusionMap`, copied before `draws[ 1 ]`.
    pub(crate) occlusion_map: Texture,
    /// `material1a`, `material1b`, then one material per element.
    pub(crate) draws: Vec<MeshBasicNodeMaterial>,
    /// `material.id` and `material.version` of each of [`draws`](Self::draws)'
    /// sources: a clone mints a fresh id, and the program cache is keyed on
    /// the source's.
    pub(crate) keys: Vec<(usize, u32)>,
}

/// The state behind a [`LensflareMesh`]: what upstream's constructor keeps
/// in its closure.
pub struct LensflareState {
    temp_map: Texture,
    occlusion_map: Texture,
    /// `sharedValues.scale`.
    scale: SettableValue,
    /// `sharedValues.positionScreen`.
    position_screen: SettableValue,
    material1a: MeshBasicNodeMaterial,
    material1b: MeshBasicNodeMaterial,
    elements: RefCell<Vec<LensflareElement>>,
    element_meshes: RefCell<Vec<ElementMesh>>,
}

impl LensflareState {
    fn new() -> Self {
        // textures

        let temp_map = framebuffer_texture(16, 16);
        let occlusion_map = framebuffer_texture(16, 16);

        // values for shared material uniforms

        let (scale, scale_value) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);
        let (screen_position, position_screen) = uniform_settable(Type::Vec3, vec![0.0, 0.0, 0.0]);

        // materials

        let vertex_node = vec4_join(vec![
            position_geometry()
                .xy()
                .mul(scale)
                .add(screen_position.xy()),
            screen_position.z(),
            float(1.0),
        ]);

        let mut material1a = MeshBasicNodeMaterial::new();
        material1a.depth_test = true;
        material1a.depth_write = false;
        material1a.transparent = false;
        material1a.fog = false;
        material1a.name = "Lensflare-1a";
        material1a.vertex_node = Some(vertex_node.clone());
        material1a.color_node = Some(vec4(1.0, 0.0, 1.0, 1.0));

        let mut material1b = MeshBasicNodeMaterial::new();
        material1b.depth_test = false;
        material1b.depth_write = false;
        material1b.transparent = false;
        material1b.fog = false;
        material1b.name = "Lensflare-1b";
        material1b.vertex_node = Some(vertex_node);
        material1b.color_node = Some(texture_uv(&temp_map, uv().flip_y()));

        Self {
            temp_map,
            occlusion_map,
            scale: scale_value,
            position_screen,
            material1a,
            material1b,
            elements: RefCell::new(Vec::new()),
            element_meshes: RefCell::new(Vec::new()),
        }
    }

    /// `material2` for one element: the occlusion-faded flare quad, additive.
    fn element_mesh(&self, color: Color, map: &Texture) -> ElementMesh {
        let (scale, scale_value) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);
        let (screen_position, screen_value) = uniform_settable(Type::Vec3, vec![0.0, 0.0, 0.0]);

        let mut material2 = MeshBasicNodeMaterial::new();
        material2.transparent = true;
        material2.blending = Blending::Additive;
        material2.depth_write = false;
        material2.depth_test = false;
        material2.fog = false;
        material2.name = "Lensflare-2";

        let occlusion_map = &self.occlusion_map;
        let pos = to_var(None, position_geometry().xy());

        let visibility = to_var(None, texture_load(occlusion_map, ivec2(2, 2)));
        let mut statements = vec![pos.clone(), visibility.clone()];
        for (x, y) in [
            (8, 2),
            (14, 2),
            (14, 8),
            (14, 14),
            (8, 14),
            (2, 14),
            (2, 8),
            (8, 8),
        ] {
            statements.push(visibility.add_assign(texture_load(occlusion_map, ivec2(x, y))));
        }

        let v_visibility = varying_property("vVisibility", Type::F32, false);

        statements.push(v_visibility.assign(visibility.x().div(9.0)));
        statements.push(v_visibility.mul_assign(visibility.y().div(9.0).one_minus()));
        statements.push(v_visibility.mul_assign(visibility.z().div(9.0)));

        material2.vertex_node = Some(block(
            statements,
            vec4_join(vec![
                pos.mul(scale).add(screen_position.xy()).xy(),
                screen_position.z(),
                float(1.0),
            ]),
        ));

        let color_uniform = uniform_value(Type::Vec3, vec![color.r, color.g, color.b]);
        let map_node = texture_uv(map, uv());
        let v_visibility = varying_property("vVisibility", Type::F32, false);

        let output = to_var(None, map_node);
        material2.color_node = Some(block(
            vec![
                output.clone(),
                output.w().mul_assign(v_visibility),
                output.xyz().mul_assign(color_uniform),
            ],
            output,
        ));

        ElementMesh {
            material: material2,
            screen_position: screen_value,
            scale: scale_value,
        }
    }

    /// `this.addElement( element )`.
    pub fn add_element(&self, element: LensflareElement) {
        self.elements.borrow_mut().push(element);
    }

    /// The colour element `index` has now: as given, until the first frame
    /// that draws it, which converts it from sRGB to linear in place. A page
    /// that handed three the light's own `Color` sees the light's colour
    /// change with it; the port's [`Color`] is a value, so such a page copies
    /// it back.
    pub fn element_color(&self, index: usize) -> Option<Color> {
        self.elements
            .borrow()
            .get(index)
            .map(|element| element.color)
    }

    /// `this.onBeforeRender( renderer, scene, camera )`: the renderer's
    /// viewport in physical pixels (`renderer.getViewport()` times the pixel
    /// ratio, floored), the mesh's world matrix and the camera's. `None` when
    /// the light is behind the camera or its patch falls off the screen.
    pub(crate) fn before_render(
        &self,
        viewport: Vector4,
        matrix_world: &Matrix4,
        camera_matrix_world_inverse: &Matrix4,
        camera_projection_matrix: &Matrix4,
    ) -> Option<LensflarePlan> {
        let inv_aspect = viewport.w / viewport.z;
        let half_viewport_width = viewport.z / 2.0;
        let half_viewport_height = viewport.w / 2.0;

        let size = 16.0 / viewport.w;

        self.scale.set(vec![size * inv_aspect, size]);

        let valid_area = Box2::new(
            Vector2::new(viewport.x, viewport.y),
            Vector2::new(
                viewport.x + (viewport.z - 16.0),
                viewport.y + (viewport.w - 16.0),
            ),
        );

        // calculate position in screen space

        let mut position_view = Vector3::default();
        position_view.set_from_matrix_position(matrix_world);
        position_view.apply_matrix4(camera_matrix_world_inverse);

        if position_view.z > 0.0 {
            return None; // lensflare is behind the camera
        }

        let mut position_screen = position_view;
        position_screen.apply_matrix4(camera_projection_matrix);
        self.position_screen.set(vec![
            position_screen.x,
            position_screen.y,
            position_screen.z,
        ]);

        // horizontal and vertical coordinate of the lower left corner of the pixels to copy

        let screen_position_pixels = Vector2::new(
            viewport.x + (position_screen.x * half_viewport_width) + half_viewport_width - 8.0,
            viewport.y - (position_screen.y * half_viewport_height) + half_viewport_height - 8.0,
        );

        // screen cull

        if !valid_area.contains_point(&screen_position_pixels) {
            return None;
        }

        let key = |material: &MeshBasicNodeMaterial| (material.id.get(), material.version);
        let mut draws = vec![self.material1a.clone(), self.material1b.clone()];
        let mut keys = vec![key(&self.material1a), key(&self.material1b)];

        // render elements

        let vec_x = -position_screen.x * 2.0;
        let vec_y = -position_screen.y * 2.0;

        let mut elements = self.elements.borrow_mut();
        let mut element_meshes = self.element_meshes.borrow_mut();
        for (i, element) in elements.iter_mut().enumerate() {
            if element_meshes.len() <= i {
                // `mesh2.color = element.color.convertSRGBToLinear();`
                element.color.convert_srgb_to_linear();
                let mesh2 = self.element_mesh(element.color, &element.texture);
                element_meshes.push(mesh2);
            }
            let mesh2 = &element_meshes[i];

            mesh2.screen_position.set(vec![
                position_screen.x + vec_x * element.distance,
                position_screen.y - vec_y * element.distance,
                position_screen.z,
            ]);

            let size = element.size / viewport.w;

            mesh2.scale.set(vec![size * inv_aspect, size]);

            draws.push(mesh2.material.clone());
            keys.push(key(&mesh2.material));
        }

        Some(LensflarePlan {
            // `copyFramebufferToTexture( texture, rectangle )` floors the
            // rectangle; the valid area keeps it on the screen.
            origin: (
                screen_position_pixels.x.floor() as u32,
                screen_position_pixels.y.floor() as u32,
            ),
            temp_map: self.temp_map.clone(),
            occlusion_map: self.occlusion_map.clone(),
            draws,
            keys,
        })
    }
}

/// `new LensflareMesh()` — a mesh that draws a light's lens flare. Add it as
/// a child of the light (`light.add( lensflare.mesh )`) and give it its
/// elements with [`add_element`](Self::add_element).
pub struct LensflareMesh {
    /// The `Mesh` itself: `LensflareMesh.Geometry` with an invisible
    /// `MeshBasicNodeMaterial( { opacity: 0, transparent: true } )`, drawn
    /// last (`renderOrder = Infinity`) and never frustum culled.
    pub mesh: ObjectRef,
    state: Rc<LensflareState>,
}

impl Default for LensflareMesh {
    fn default() -> Self {
        Self::new()
    }
}

impl LensflareMesh {
    /// `new LensflareMesh()`.
    pub fn new() -> Self {
        let mut material = MeshBasicNodeMaterial::new();
        material.opacity = 0.0;
        material.transparent = true;

        let mesh = Mesh::new(Self::geometry(), material);
        let state = Rc::new(LensflareState::new());
        {
            let mut object = mesh.borrow_mut();
            object.object_type = "LensflareMesh";
            object.frustum_culled = false;
            object.render_order = f64::INFINITY;
            if let Payload::Mesh(payload) = &mut object.payload {
                payload.lensflare = Some(state.clone());
            }
        }
        Self { mesh, state }
    }

    /// `LensflareMesh.Geometry`.
    pub fn geometry() -> Rc<BufferGeometry> {
        GEOMETRY.with(Rc::clone)
    }

    /// `lensflare.addElement( element )`.
    pub fn add_element(&self, element: LensflareElement) {
        self.state.add_element(element);
    }

    /// See [`LensflareState::element_color`].
    pub fn element_color(&self, index: usize) -> Option<Color> {
        self.state.element_color(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cameras::{PerspectiveCamera, RenderCamera};

    /// The page's camera: fov 40 at `z = 250`, 800 x 500.
    fn camera() -> PerspectiveCamera {
        let mut camera = PerspectiveCamera::new(40.0, 800.0 / 500.0, 1.0, 15000.0);
        camera.node.borrow_mut().position.z = 250.0;
        camera.update_matrix_world();
        camera
    }

    fn at(x: f64, y: f64, z: f64) -> Matrix4 {
        let mut m = Matrix4::identity();
        m.make_translation(x, y, z);
        m
    }

    const VIEWPORT: Vector4 = Vector4::new(0.0, 0.0, 800.0, 500.0);

    fn state_with_elements() -> LensflareState {
        let state = LensflareState::new();
        let texture = framebuffer_texture(1, 1);
        state.add_element(LensflareElement::new(
            &texture,
            700.0,
            0.0,
            Color::new(0.5, 0.25, 1.0),
        ));
        state.add_element(LensflareElement::new(
            &texture,
            60.0,
            0.6,
            Color::new(1.0, 1.0, 1.0),
        ));
        state
    }

    fn plan(state: &LensflareState, x: f64, y: f64, z: f64) -> Option<LensflarePlan> {
        let camera = camera();
        state.before_render(
            VIEWPORT,
            &at(x, y, z),
            &camera.matrix_world_inverse(),
            &camera.projection_matrix(),
        )
    }

    /// `screenPositionPixels` of a light straight ahead is the screen's
    /// centre less 8: the patch's top-left texel, in WebGPU's top-down rows.
    #[test]
    fn a_light_straight_ahead_copies_the_patch_at_the_centre() {
        let state = state_with_elements();
        let plan = plan(&state, 0.0, 0.0, -1000.0).expect("on screen");
        assert_eq!(plan.origin, (392, 242));
        assert_eq!(plan.draws.len(), 4, "1a, 1b and one draw per element");
        assert_eq!(plan.keys.len(), 4);
        // `sharedValues.scale = ( 16 / h * h / w, 16 / h )`: a 16-pixel quad.
        let scale = state.scale.get();
        assert!((scale[0] - 16.0 / 800.0).abs() < 1e-12, "{scale:?}");
        assert!((scale[1] - 16.0 / 500.0).abs() < 1e-12, "{scale:?}");
    }

    /// A light above and to the right lands up and right on the screen: the
    /// patch's row counts down from the top.
    #[test]
    fn the_patch_row_counts_down_from_the_top() {
        let state = state_with_elements();
        let plan = plan(&state, 100.0, 100.0, -1000.0).expect("on screen");
        assert!(plan.origin.0 > 392, "{:?}", plan.origin);
        assert!(plan.origin.1 < 242, "{:?}", plan.origin);
    }

    /// Behind the camera, or off the screen's valid area: nothing is drawn.
    #[test]
    fn a_light_behind_the_camera_or_off_screen_draws_nothing() {
        let state = state_with_elements();
        assert!(plan(&state, 0.0, 0.0, 1000.0).is_none());
        assert!(plan(&state, 5000.0, 0.0, -1000.0).is_none());
    }

    /// `mesh2.color = element.color.convertSRGBToLinear()` happens once, the
    /// first frame that draws the element.
    #[test]
    fn the_first_draw_converts_the_element_colours_once() {
        let state = state_with_elements();
        let mut expected = Color::new(0.5, 0.25, 1.0);
        expected.convert_srgb_to_linear();
        for _ in 0..2 {
            plan(&state, 0.0, 0.0, -1000.0).expect("on screen");
            assert_eq!(state.element_color(0), Some(expected));
        }
    }

    /// The elements sit along the line from the light through the centre:
    /// `screenPosition = positionScreen + ( -2 positionScreen ) * distance`
    /// in x, with three's sign in y.
    #[test]
    fn elements_sit_on_the_line_through_the_centre() {
        let state = state_with_elements();
        plan(&state, 100.0, 50.0, -1000.0).expect("on screen");
        let screen = state.position_screen.get();
        let meshes = state.element_meshes.borrow();
        let ring = meshes[1].screen_position.get();
        assert!((ring[0] - (screen[0] - 2.0 * screen[0] * 0.6)).abs() < 1e-12);
        assert!((ring[1] - (screen[1] + 2.0 * screen[1] * 0.6)).abs() < 1e-12);
        assert_eq!(ring[2], screen[2]);
    }
}
