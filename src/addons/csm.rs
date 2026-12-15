//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! `three/addons/csm/`: `CSMShadowNode` and `CSMFrustum`, Cascaded Shadow
//! Maps for `WebGPURenderer`.
//! The node lives in [`crate::lights`], beside the other shadows the
//! renderer draws; this module is where a page imports it from, as three's
//! pages import `three/addons/csm/CSMShadowNode.js`.
//!
//! `CSM.js` and `CSMShader.js` are the `WebGLRenderer` form (GLSL chunks),
//! and `CSMHelper.js` draws the frustums as lines; none of them is ported.

pub use crate::lights::{
    CsmCamera, CsmData, CsmFrustum, CsmFrustumData, CsmFrustumVertices, CsmLight, CsmMode,
    CsmShadowNode, CsmShadowNodeRef, CsmSplitsCallback, CSM_MAX_CASCADES,
};
