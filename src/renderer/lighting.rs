//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! `renderer.lighting` — the part of three.js' `Lighting`
//! (`src/renderers/common/Lighting.js`) a custom lighting system overrides:
//! `createNode( lights )`, the `LightsNode` every lit material of a scene is
//! built with.
//!
//! Three's default `Lighting` makes a plain `LightsNode`, which the port has
//! always built inline (each light's term unrolled into the material, see
//! `materials::phong`); so [`Renderer::lighting`] is `None` by default and
//! nothing changes for a renderer that does not set one. A custom system —
//! `ClusteredLighting` (`examples/jsm/lighting/ClusteredLighting.js`, ported in
//! [`crate::addons::clustered_lighting`]) — overrides the node: it takes some
//! of the lights out of the material's list (`getBuiltinLights()`), runs its
//! own `updateBefore()` once per render, and appends its own loop to every lit
//! material's `setupLights()`, each light of which ends in the lighting
//! model's `direct()`.
//!
//! [`Renderer::lighting`]: super::Renderer::lighting

use std::fmt::Debug;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::cameras::RenderCamera;
use crate::core::ObjectRef;
use crate::nodes::NodeRef;
use crate::objects::Scene;

use super::Renderer;

/// `class Lighting`, for a system whose `createNode()` returns a custom
/// `LightsNode`.
pub trait Lighting: Debug {
    /// `lighting.getNode( scene )`, then `RenderList.finish()`'s `setLights(
    /// lightsArray )` and the node's `updateBefore( frame )`
    /// (`NodeUpdateType.RENDER`): once per `renderer.render( scene, camera )`,
    /// after the scene is projected and before any material of the render is
    /// built. `lights` is `LightsNode`'s list (the render list's lights, in
    /// creation order).
    ///
    /// Returns the node's half of every lit material's lighting, or `None` to
    /// leave the materials to the built-in lights alone.
    fn update_before(
        &self,
        renderer: &mut Renderer,
        scene: &Scene,
        camera: &dyn RenderCamera,
        lights: &[ObjectRef],
    ) -> Option<CustomLights>;
}

/// What a custom `LightsNode` hands the render: which lights it draws itself
/// (so the built-in list leaves them out) and the node that draws them.
#[derive(Clone, Debug)]
pub struct CustomLights {
    /// Indices into `lights` (see [`Lighting::update_before`]) the node
    /// shades itself: everything not in `getBuiltinLights()`.
    pub taken: Vec<usize>,
    /// The node's material half.
    pub node: CustomLightsContext,
}

impl CustomLights {
    /// Whether the light at `index` is the custom node's, not the built-in
    /// list's.
    pub fn takes(&self, index: usize) -> bool {
        self.taken.binary_search(&index).is_ok()
    }
}

/// The half of a custom `LightsNode` a material build sees.
pub trait CustomLightsNode: Debug {
    /// The node's share of the program cache key (`customCacheKey()`): it
    /// changes whenever what [`setup_lights`](Self::setup_lights) emits does
    /// (a new cluster grid, say), so every program built with the old one is
    /// rebuilt.
    fn cache_key(&self) -> u64;

    /// The node's own part of `setupLights( builder, lightNodes )`, after the
    /// built-in lights: statements appended to `out`, each light it shades
    /// ending in `direct( lightDirection, lightColor, body )` — the
    /// material's lighting model's `direct()` (`LightsNode.setupDirectLight()`),
    /// which appends its own statements to the `body` it is handed.
    fn setup_lights(
        &self,
        direct: &mut dyn FnMut(NodeRef, NodeRef, &mut Vec<NodeRef>),
        out: &mut Vec<NodeRef>,
    );
}

/// A [`CustomLightsNode`] as it rides in a material's setup context: the
/// node by identity and its cache key, so the program cache tells two
/// grids apart.
#[derive(Clone, Debug)]
pub struct CustomLightsContext(pub Rc<dyn CustomLightsNode>);

impl Hash for CustomLightsContext {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (Rc::as_ptr(&self.0).cast::<u8>() as usize).hash(state);
        self.0.cache_key().hash(state);
    }
}
