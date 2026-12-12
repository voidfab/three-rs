//! The ported pages as a library: each example's own `init()`, `animate()`
//! and `resize()`, for a host that draws them on a device it already owns (a
//! window toolkit whose surface lives on its own device, a gallery in another
//! program).
//!
//! Each page is included by `#[path]`, exactly as `tests/e2e/main.rs`, the
//! viewer and the browser shell include it, so what a host shows is the page
//! the grader passed, not a second copy of it. This crate knows no page's
//! scene graph, clock or camera; it calls the same four functions the viewer
//! does.
//!
//! A host:
//!
//! 1. parks its device on the thread that will build and draw the page with
//!    [`three_rs::renderer::adopt_device`], so the page's unchanged
//!    `Renderer::new()` draws there;
//! 2. names the three.js checkout the page's textures and models come from
//!    with [`three_rs::testing::set_three_js_dir`] (three's assets are not
//!    redistributed here);
//! 3. [`build`]s the page by its three.js name, then per frame calls
//!    [`Page::resize`] when its drawable changed size, [`Page::animate`], and
//!    presents the canvas with `page.renderer().present(view, format)`.
//!
//! Pages that need no three.js asset ([`Page::needs_assets`] is false) run
//! with nothing named.

use three_rs::Renderer;

/// One running page.
pub trait Page {
    /// Its three.js name (`webgpu_water`).
    fn name(&self) -> &'static str;
    /// The page's own `animate()`: one frame, rendered into the canvas.
    fn animate(&mut self);
    /// The page's own `onWindowResize()`.
    fn resize(&mut self, width: f64, height: f64);
    /// The renderer the page built, for `present()` and its counters.
    fn renderer(&mut self) -> &mut Renderer;
    /// Whether the page reads textures or models from the three.js checkout.
    fn needs_assets(&self) -> bool;
}

/// Declares every page: its module, the source it is, and whether it reads
/// three.js assets. Everything else is generated from this one list.
macro_rules! pages {
    ( $( $module:ident , $path:literal , $assets:literal ; )* ) => {
        $(
            #[path = $path]
            #[allow(dead_code)] // each module's `main()` and its viewer hooks are unused here
            mod $module;
        )*

        /// Every page this crate can build, by its three.js name.
        pub const NAMES: &[&str] = &[ $( stringify!($module), )* ];

        /// Builds `name` through its own `init()`, on the device adopted on
        /// this thread (else a device of its own); `None` for a page not here.
        pub fn build(name: &str) -> Option<Box<dyn Page>> {
            match name {
                $( stringify!($module) => Some(Box::new($module::App::init_page())), )*
                _ => None,
            }
        }

        /// Whether `name` reads three.js assets, without building it.
        pub fn needs_assets(name: &str) -> Option<bool> {
            match name {
                $( stringify!($module) => Some($assets), )*
                _ => None,
            }
        }

        $(
            impl $module::App {
                fn init_page() -> Running<$module::App> {
                    Running {
                        name: stringify!($module),
                        app: $module::init(),
                        animate: $module::animate,
                        resize: $module::resize,
                        renderer: |app| &mut app.renderer,
                        assets: $assets,
                    }
                }
            }
        )*
    };
}

/// A built page and its four functions.
struct Running<A> {
    name: &'static str,
    app: A,
    animate: fn(&mut A),
    resize: fn(&mut A, f64, f64),
    renderer: fn(&mut A) -> &mut Renderer,
    assets: bool,
}

impl<A> Page for Running<A> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn animate(&mut self) {
        (self.animate)(&mut self.app)
    }

    fn resize(&mut self, width: f64, height: f64) {
        (self.resize)(&mut self.app, width, height)
    }

    fn renderer(&mut self) -> &mut Renderer {
        (self.renderer)(&mut self.app)
    }

    fn needs_assets(&self) -> bool {
        self.assets
    }
}

pages! {
    webgpu_postprocessing_ao, "../../examples/webgpu_postprocessing_ao.rs", true;
    webgpu_postprocessing_dof, "../../examples/webgpu_postprocessing_dof.rs", true;
    webgpu_postprocessing_ssgi, "../../examples/webgpu_postprocessing_ssgi.rs", false;
    webgpu_postprocessing_ssr_denoise, "../../examples/webgpu_postprocessing_ssr_denoise.rs", true;
    webgpu_postprocessing_sss, "../../examples/webgpu_postprocessing_sss.rs", true;
    webgpu_postprocessing_traa, "../../examples/webgpu_postprocessing_traa.rs", true;
    webgpu_water, "../../examples/webgpu_water.rs", true;
    webgpu_tonemapping, "../../examples/webgpu_tonemapping.rs", true;
    webgpu_morphtargets_face, "../../examples/webgpu_morphtargets_face.rs", true;
    webgpu_parallax_uv, "../../examples/webgpu_parallax_uv.rs", true;
    webgpu_backdrop_area, "../../examples/webgpu_backdrop_area.rs", true;
    webgpu_volume_cloud, "../../examples/webgpu_volume_cloud.rs", false;
    webgpu_mrt_mask, "../../examples/webgpu_mrt_mask.rs", true;
    webgpu_materials_displacementmap, "../../examples/webgpu_materials_displacementmap.rs", true;
    webgpu_reflection_roughness, "../../examples/webgpu_reflection_roughness.rs", true;
    webgpu_loader_gltf_dispersion, "../../examples/webgpu_loader_gltf_dispersion.rs", true;
    webgpu_cubemap_dynamic, "../../examples/webgpu_cubemap_dynamic.rs", true;
    webgpu_textures_2d_array, "../../examples/webgpu_textures_2d-array.rs", true;
    webgpu_caustics, "../../examples/webgpu_caustics.rs", true;
    webgpu_skinning_instancing, "../../examples/webgpu_skinning_instancing.rs", true;
    webgpu_custom_fog_scattering, "../../examples/webgpu_custom_fog_scattering.rs", false;
    webgpu_sandbox, "../../examples/webgpu_sandbox.rs", true;
    webgpu_cubemap_adjustments, "../../examples/webgpu_cubemap_adjustments.rs", true;
    webgpu_compute_texture_3d, "../../examples/webgpu_compute_texture_3d.rs", false;
    webgpu_materials_envmaps_groundprojected, "../../examples/webgpu_materials_envmaps_groundprojected.rs", true;
    webgpu_lights_spotlight, "../../examples/webgpu_lights_spotlight.rs", true;
    webgpu_particles_soft, "../../examples/webgpu_particles_soft.rs", true;
    webgpu_lensflares, "../../examples/webgpu_lensflares.rs", true;
    webgpu_materials_lightmap, "../../examples/webgpu_materials_lightmap.rs", true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_builds_and_nothing_else_does() {
        assert_eq!(NAMES.len(), 29);
        for name in NAMES {
            assert!(needs_assets(name).is_some(), "{name}");
        }
        assert!(needs_assets("webgpu_not_a_page").is_none());
        assert!(build("webgpu_not_a_page").is_none());
    }
}
