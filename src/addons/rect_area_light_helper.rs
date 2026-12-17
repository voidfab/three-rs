//! Port of `three.js/examples/jsm/helpers/RectAreaLightHelper.js`.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.

use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::materials::{MeshBasicNodeMaterial, Side};
use crate::math::{Color, Matrix4, Vector3};
use crate::objects::{Line, Mesh};

/// `class RectAreaLightHelper extends Line` — the outline of a
/// [`RectAreaLight`](crate::lights::RectAreaLight)'s rectangle, with a
/// back-faced quad filling it, both in the light's colour times its
/// intensity (scaled down to a largest channel of 1, "to prevent hue
/// shift") unless given a colour.
///
/// Three overrides `updateMatrixWorld()`: the helper's world matrix is the
/// light's rotation and position, scaled by half the light's width and
/// height, whatever the helper's own transform or parent, and the quad
/// shares it. The port's scene update has no per-object override, so the
/// helper keeps its world matrix to itself (`matrixWorldAutoUpdate = false`)
/// and [`update`](Self::update) writes it, and the colours: call it after
/// moving or turning the light and before rendering, as three's renderer
/// calls the override at every render.
pub struct RectAreaLightHelper {
    /// The `Line` itself.
    pub node: ObjectRef,
    /// The back-faced quad, `children[ 0 ]`.
    pub quad: ObjectRef,
    /// `this.light`.
    pub light: ObjectRef,
    /// `this.color`: `None` follows the light's colour and intensity.
    pub color: Option<Color>,
}

/// A `BufferGeometry` with a `position` attribute of `positions`, and its
/// bounding sphere computed.
fn geometry(positions: &[f32]) -> Rc<BufferGeometry> {
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(positions.to_vec(), 3));
    let _ = geometry.compute_bounding_sphere();
    Rc::new(geometry)
}

impl RectAreaLightHelper {
    /// `new RectAreaLightHelper( light, color )`, placed once
    /// ([`update`](Self::update)).
    ///
    /// # Panics
    ///
    /// When `light` is not a light, here and on every `update()`.
    pub fn new(light: &ObjectRef, color: Option<Color>) -> Self {
        let positions = [
            1.0, 1.0, 0.0, -1.0, 1.0, 0.0, -1.0, -1.0, 0.0, 1.0, -1.0, 0.0, 1.0, 1.0, 0.0,
        ];
        // `new LineBasicMaterial( { fog: false } )`.
        let material = MeshBasicNodeMaterial {
            fog: false,
            ..MeshBasicNodeMaterial::line(Color::new(1.0, 1.0, 1.0))
        };
        let node = Line::new(geometry(&positions), material);

        let positions2 = [
            1.0, 1.0, 0.0, -1.0, 1.0, 0.0, -1.0, -1.0, 0.0, 1.0, 1.0, 0.0, -1.0, -1.0, 0.0, 1.0,
            -1.0, 0.0,
        ];
        // `new MeshBasicMaterial( { side: BackSide, fog: false } )`.
        let quad_material = MeshBasicNodeMaterial {
            side: Side::Back,
            fog: false,
            ..MeshBasicNodeMaterial::new()
        };
        let quad = Mesh::new(geometry(&positions2), quad_material);
        {
            let mut object = node.borrow_mut();
            object.object_type = "RectAreaLightHelper";
            object.matrix_auto_update = false;
            object.matrix_world_auto_update = false;
        }
        node.add(&quad);

        let helper = Self {
            node,
            quad,
            light: light.clone(),
            color,
        };
        helper.update();
        helper
    }

    /// The override of `updateMatrixWorld()`: the colours, then
    /// `matrixWorld.extractRotation( light.matrixWorld ).scale( ( 0.5 *
    /// width, 0.5 * height, 1 ) ).copyPosition( light.matrixWorld )` ("ignore
    /// world scale on light"), the light's world matrix brought up to date
    /// first. The quad's world matrix follows from the helper's (its own is
    /// the identity), as three copies it.
    pub fn update(&self) {
        self.light.update_world_matrix(true, false);
        let (light_world, width, height, light_color, intensity) = {
            let object = self.light.borrow();
            let light = object
                .light()
                .expect("three-rs: RectAreaLightHelper wants a light");
            (
                object.matrix_world,
                light.width,
                light.height,
                light.light.color,
                light.light.intensity,
            )
        };

        let color = match self.color {
            Some(color) => color,
            None => {
                let mut c = Color::new(
                    light_color.r * intensity,
                    light_color.g * intensity,
                    light_color.b * intensity,
                );
                // prevent hue shift
                let max = c.r.max(c.g).max(c.b);
                if max > 1.0 {
                    c = Color::new(c.r / max, c.g / max, c.b / max);
                }
                c
            }
        };

        let scale = Vector3::new(0.5 * width, 0.5 * height, 1.0);
        // ignore world scale on light
        let mut matrix_world = Matrix4::identity();
        matrix_world.extract_rotation(&light_world);
        matrix_world.scale(&scale);
        matrix_world.copy_position(&light_world);

        {
            let mut object = self.node.borrow_mut();
            object.scale = scale;
            object.matrix_world = matrix_world;
            object.matrix_world_needs_update = true;
            if let Some(line) = object.line_mut() {
                if let Some(material) = line.material.as_mut() {
                    material.color = color;
                }
            }
        }
        let mut quad = self.quad.borrow_mut();
        quad.matrix_world = matrix_world;
        if let Some(mesh) = quad.mesh_mut() {
            if let Some(material) = mesh.material.as_mut() {
                material.color = color;
            }
        }
    }
}
