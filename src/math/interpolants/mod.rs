//! Ports of `three.js/src/math/interpolants`.

mod bezier;
mod cubic;
mod discrete;
mod gltf_cubic_spline;
mod linear;
mod quaternion_linear;

pub use bezier::{bezier_interpolant, BezierHandles, BezierInterpolant, BezierInterpolation};
pub use cubic::{cubic_interpolant, CubicInterpolant, CubicInterpolation};
pub use discrete::{discrete_interpolant, DiscreteInterpolant, DiscreteInterpolation};
pub use gltf_cubic_spline::{
    gltf_cubic_spline_interpolant, GltfCubicSplineInterpolant, GltfCubicSplineInterpolation,
};
pub use linear::{linear_interpolant, LinearInterpolant, LinearInterpolation};
pub use quaternion_linear::{
    quaternion_linear_interpolant, QuaternionLinearInterpolant, QuaternionLinearInterpolation,
};
