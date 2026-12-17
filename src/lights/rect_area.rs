//! `RectAreaLightNode`'s static half: `RectAreaLightNode.setLTC( ltc )` and
//! the `_ltcLib` it sets. Ported from three.js r187 (5f610f5), MIT; see
//! LICENSE-three.js.
//!
//! Three keeps the LTC tables out of the core build (they are 256 KB of
//! floats) and has a page install them once before it lights anything with
//! a [`RectAreaLight`](crate::lights::RectAreaLight):
//!
//! ```js
//! THREE.RectAreaLightNode.setLTC( RectAreaLightTexturesLib.init() );
//! ```
//!
//! The port keeps the same split: the tables are
//! [`RectAreaLightTexturesLib`](crate::addons::lights::RectAreaLightTexturesLib)
//! in the addons, and this module holds whichever pair was installed last.
//! A rect area light with nothing installed lights nothing, where three
//! would throw reading `_ltcLib.LTC_FLOAT_1` off `null`.

use std::cell::RefCell;

use crate::textures::Texture;

/// The two LTC textures `RectAreaLightNode.setupDirectRectArea()` samples:
/// `ltc_1` holds the inverse transform's four free entries, `ltc_2` the
/// Fresnel approximation's scale and bias (and the sphere's form factor).
///
/// Three picks `LTC_FLOAT_1` / `LTC_FLOAT_2` when the device has
/// `float32-filterable` and the `HalfFloat` pair otherwise; the port's
/// renderer requests `FLOAT32_FILTERABLE` wherever the adapter has it (every
/// Apple GPU does), so [`set_ltc`] takes the float pair.
#[derive(Clone, Debug)]
pub struct RectAreaLtc {
    /// `LTC_FLOAT_1`.
    pub ltc_1: Texture,
    /// `LTC_FLOAT_2`.
    pub ltc_2: Texture,
}

thread_local! {
    /// `let _ltcLib = null;` — module state in three, per thread here because
    /// the port's textures are.
    static LTC: RefCell<Option<RectAreaLtc>> = const { RefCell::new(None) };
}

/// `RectAreaLightNode.setLTC( ltc )`.
pub fn set_ltc(ltc: RectAreaLtc) {
    LTC.with(|cell| *cell.borrow_mut() = Some(ltc));
}

/// The pair [`set_ltc`] installed, if any.
pub fn ltc() -> Option<RectAreaLtc> {
    LTC.with(|cell| cell.borrow().clone())
}
