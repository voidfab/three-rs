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
//!
//! Nine pages are not three.js pages, and carry their own names:
//! `gltf_authored_shot`, the scene that shows `GLTFLoader`'s cameras,
//! `KHR_lights_punctual` and `CUBICSPLINE` (three.js has no page for them),
//! `gltf_pointer_dusk`, which shows `KHR_animation_pointer` (three.js's
//! page for it plays a remote model on WebGL), `video_curved_screen`, the
//! decoder's fixture clip on a curved screen, and `basic_env_glass`, glass
//! reflecting a room through a Basic env map ([`basic_env_glass`] builds it
//! with or without the map, for a host's cost row), and
//! `glass_panes_overlap`, two transmissive panes, the far one's back face
//! seen through the near one ([`glass_panes_overlap`] builds it with or
//! without three's double pass), and `msaa_pass_panels`, thin cards turning
//! in a room through a 4× MSAA scene pass on a renderer without `antialias`,
//! with SSAO contact shadow ([`msaa_pass_panels`] builds it at any scene
//! sample count, for a host's cost row), and `dashed_fat_lines`, a heads-up
//! data frame in dashed fat lines whose dashes march by `dashOffset`
//! ([`dashed_fat_lines`] builds it with or without the dashes, for a host's
//! cost row), and `hairline_dashes`, a heads-up targeting frame in one-pixel
//! `LineDashedNodeMaterial` dashes ([`hairline_dashes`] builds it with or
//! without them, for a host's cost row), and `hud_chrome`, a ring instrument
//! and a framed wireframe built by the fork's heads-up chrome builder
//! ([`hud_chrome`] builds it with or without its dashes, for a host's cost
//! row, and [`hud_chrome_msaa`] with or without multisampled fat strokes).
//!
//! A host filming a page whose only motion is the user's ([`Page::film`]) may
//! drive a camera path between frames: the page's own controls, moved the
//! way a user would move them. It is for a film alone; the graded frame never
//! has it.

use std::ops::DerefMut;

use three_rs::addons::controls::OrbitControls;
use three_rs::{PerspectiveCamera, Renderer};

/// The film's orbit speed: three's `OrbitControls.autoRotateSpeed` default,
/// one turn in 30 s.
pub const FILM_ORBIT_SPEED: f64 = 2.0;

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
    /// One step of `delta` seconds along the film's camera path, before the
    /// next [`Page::animate`]: a page with `OrbitControls` turns by its
    /// controls' own `autoRotate` at [`FILM_ORBIT_SPEED`] (the other way for
    /// a page whose own turn goes that way, [`film_orbit_against`]); a page with other
    /// controls moves them as a held key or an off-centre pointer would. Never
    /// called for a graded frame. False when the page has no camera path.
    fn film(&mut self, delta: f64) -> bool;
}

/// The orbit path: one `autoRotate` step of the page's own `OrbitControls`,
/// the page's settings put back after it.
pub fn film_orbit<C: DerefMut<Target = PerspectiveCamera>>(
    pair: Option<(&mut OrbitControls, C)>,
    delta: f64,
) -> bool {
    film_orbit_at(pair, delta, FILM_ORBIT_SPEED)
}

/// The orbit path turned the other way, `autoRotateSpeed` at minus
/// [`FILM_ORBIT_SPEED`]: for a page that turns its subject the way the plain
/// orbit goes (`webgpu_volume_cloud`'s `mesh.rotation.y = - now / 7500`),
/// whose film the plain orbit would slow by cancelling the turn.
pub fn film_orbit_against<C: DerefMut<Target = PerspectiveCamera>>(
    pair: Option<(&mut OrbitControls, C)>,
    delta: f64,
) -> bool {
    film_orbit_at(pair, delta, -FILM_ORBIT_SPEED)
}

fn film_orbit_at<C: DerefMut<Target = PerspectiveCamera>>(
    pair: Option<(&mut OrbitControls, C)>,
    delta: f64,
    speed_now: f64,
) -> bool {
    let Some((controls, mut camera)) = pair else {
        return false;
    };
    let (auto_rotate, speed) = (controls.auto_rotate, controls.auto_rotate_speed);
    controls.auto_rotate = true;
    controls.auto_rotate_speed = speed_now;
    controls.update(&mut camera, Some(delta));
    controls.auto_rotate = auto_rotate;
    controls.auto_rotate_speed = speed;
    true
}

/// A page's film step: its own `film()` where it declares one, else the orbit
/// path through its `controls_and_camera()`.
macro_rules! film_fn {
    ( $module:ident ) => {
        |app: &mut $module::App, delta: f64| film_orbit($module::controls_and_camera(app), delta)
    };
    ( $module:ident film ) => {
        $module::film
    };
    ( $module:ident against ) => {
        |app: &mut $module::App, delta: f64| {
            film_orbit_against($module::controls_and_camera(app), delta)
        }
    };
}

/// Declares every page: its module, the source it is, and whether it reads
/// three.js assets. Everything else is generated from this one list.
macro_rules! pages {
    ( $( $module:ident , $path:literal , $assets:literal $( , $film:ident )? ; )* ) => {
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
                        film: film_fn!($module $( $film )?),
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
    film: fn(&mut A, f64) -> bool,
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

    fn film(&mut self, delta: f64) -> bool {
        (self.film)(&mut self.app, delta)
    }
}

/// `basic_env_glass` with its panes' environment map (`env_map`, as
/// [`build`] gives it) or without it: the same scene, for a host that times
/// what the reflection costs a frame (TRS61).
pub fn basic_env_glass(env_map: bool) -> Box<dyn Page> {
    Box::new(Running {
        name: "basic_env_glass",
        app: basic_env_glass::init_with(env_map),
        animate: basic_env_glass::animate,
        resize: basic_env_glass::resize,
        renderer: |app| &mut app.renderer,
        film: film_fn!(basic_env_glass),
        assets: false,
    })
}

/// `glass_panes_overlap` with its panes' back faces in three's double pass
/// (`double_pass`, as [`build`] gives it) or each pane drawn once
/// (`force_single_pass`): the same scene, for a host that times what the
/// double pass costs a frame (TRS62).
pub fn glass_panes_overlap(double_pass: bool) -> Box<dyn Page> {
    Box::new(Running {
        name: "glass_panes_overlap",
        app: glass_panes_overlap::init_with(double_pass),
        animate: glass_panes_overlap::animate,
        resize: glass_panes_overlap::resize,
        renderer: |app| &mut app.renderer,
        film: film_fn!(glass_panes_overlap),
        assets: false,
    })
}

/// `msaa_pass_panels` with its scene pass at `options.samples =
/// scene_samples` (4 is the page's, as [`build`] gives it; 0
/// single-sampled): the same graph, for a host that times what the per-pass
/// MSAA costs a frame (TRS63).
pub fn msaa_pass_panels(scene_samples: u32) -> Box<dyn Page> {
    Box::new(Running {
        name: "msaa_pass_panels",
        app: msaa_pass_panels::init_with(scene_samples),
        animate: msaa_pass_panels::animate,
        resize: msaa_pass_panels::resize,
        renderer: |app| &mut app.renderer,
        film: film_fn!(msaa_pass_panels),
        assets: false,
    })
}

/// `dashed_fat_lines` with its dashed lines dashed (`dashed`, as [`build`]
/// gives it) or every line solid: the same frame, for a host that times what
/// the dashes cost (TRS64).
pub fn dashed_fat_lines(dashed: bool) -> Box<dyn Page> {
    Box::new(Running {
        name: "dashed_fat_lines",
        app: dashed_fat_lines::init_with(dashed),
        animate: dashed_fat_lines::animate,
        resize: dashed_fat_lines::resize,
        renderer: |app| &mut app.renderer,
        film: film_fn!(dashed_fat_lines),
        assets: false,
    })
}

/// `hairline_dashes` with its dashed lines dashed (`dashed`, as [`build`]
/// gives it) or every line a solid `LineBasicNodeMaterial`: the same frame,
/// for a host that times what the dashes cost (TRS65).
pub fn hairline_dashes(dashed: bool) -> Box<dyn Page> {
    Box::new(Running {
        name: "hairline_dashes",
        app: hairline_dashes::init_with(dashed),
        animate: hairline_dashes::animate,
        resize: hairline_dashes::resize,
        renderer: |app| &mut app.renderer,
        film: film_fn!(hairline_dashes),
        assets: false,
    })
}

/// `hud_chrome` with its dashed strokes dashed (`dashed`, as [`build`] gives
/// it) or every stroke a solid `LineBasicNodeMaterial`: the same frame, for a
/// host that times what the dashes cost (TRS66).
pub fn hud_chrome(dashed: bool) -> Box<dyn Page> {
    Box::new(Running {
        name: "hud_chrome",
        app: hud_chrome::init_with(dashed),
        animate: hud_chrome::animate,
        resize: hud_chrome::resize,
        renderer: |app| &mut app.renderer,
        film: film_fn!(hud_chrome),
        assets: false,
    })
}

/// `hud_chrome`'s gauge value at `t` seconds as the page draws it (its spring,
/// clamped to `0..=1`), for a host that checks the frame against it (TRS67).
/// The gauge's fat-line twin (TRS68) and the dashed gauge (TRS69) show the
/// same value, exactly.
pub fn hud_chrome_gauge(t: f64) -> f64 {
    hud_chrome::gauge_value(t).clamp(0.0, 1.0)
}

/// `hud_chrome` on a renderer with `antialias` (`msaa`, four samples) and its
/// fat strokes built with `alphaToCoverage` on, so their edges resolve smooth;
/// `false` is the page as [`build`] gives it. For a host that times what
/// smooth fat chrome costs (TRS69).
pub fn hud_chrome_msaa(msaa: bool) -> Box<dyn Page> {
    Box::new(Running {
        name: "hud_chrome",
        app: hud_chrome::init_smooth(msaa),
        animate: hud_chrome::animate,
        resize: hud_chrome::resize,
        renderer: |app| &mut app.renderer,
        film: film_fn!(hud_chrome),
        assets: false,
    })
}

/// `hud_chrome` as [`build`] gives it but with its gauges held still at
/// `value`: the frame for a host that times what a moving value costs against
/// the page itself (TRS68).
pub fn hud_chrome_held(value: f64) -> Box<dyn Page> {
    Box::new(Running {
        name: "hud_chrome",
        app: hud_chrome::init_held(value),
        animate: hud_chrome::animate,
        resize: hud_chrome::resize,
        renderer: |app| &mut app.renderer,
        film: film_fn!(hud_chrome),
        assets: false,
    })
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
    webgpu_volume_cloud, "../../examples/webgpu_volume_cloud.rs", false, against;
    webgpu_mrt_mask, "../../examples/webgpu_mrt_mask.rs", true;
    webgpu_materials_displacementmap, "../../examples/webgpu_materials_displacementmap.rs", true, film;
    webgpu_reflection_roughness, "../../examples/webgpu_reflection_roughness.rs", true;
    webgpu_loader_gltf_dispersion, "../../examples/webgpu_loader_gltf_dispersion.rs", true;
    webgpu_cubemap_dynamic, "../../examples/webgpu_cubemap_dynamic.rs", true;
    webgpu_textures_2d_array, "../../examples/webgpu_textures_2d-array.rs", true;
    webgpu_caustics, "../../examples/webgpu_caustics.rs", true;
    webgpu_skinning_instancing, "../../examples/webgpu_skinning_instancing.rs", true;
    webgpu_custom_fog_scattering, "../../examples/webgpu_custom_fog_scattering.rs", false, film;
    webgpu_sandbox, "../../examples/webgpu_sandbox.rs", true;
    webgpu_cubemap_adjustments, "../../examples/webgpu_cubemap_adjustments.rs", true;
    webgpu_compute_texture_3d, "../../examples/webgpu_compute_texture_3d.rs", false;
    webgpu_materials_envmaps_groundprojected, "../../examples/webgpu_materials_envmaps_groundprojected.rs", true;
    webgpu_lights_spotlight, "../../examples/webgpu_lights_spotlight.rs", true;
    webgpu_particles_soft, "../../examples/webgpu_particles_soft.rs", true;
    webgpu_lensflares, "../../examples/webgpu_lensflares.rs", true, film;
    webgpu_materials_lightmap, "../../examples/webgpu_materials_lightmap.rs", true;
    webgpu_lines_fat_wireframe, "../../examples/webgpu_lines_fat_wireframe.rs", false;
    webgpu_lights_ies_spotlight, "../../examples/webgpu_lights_ies_spotlight.rs", true;
    webgpu_materials_sss, "../../examples/webgpu_materials_sss.rs", true;
    webgpu_animation_retargeting_readyplayer, "../../examples/webgpu_animation_retargeting_readyplayer.rs", true;
    webgpu_compute_geometry, "../../examples/webgpu_compute_geometry.rs", true, film;
    webgpu_reflection_blurred, "../../examples/webgpu_reflection_blurred.rs", true;
    webgpu_lightprobes, "../../examples/webgpu_lightprobes.rs", false;
    webgpu_shadow_contact, "../../examples/webgpu_shadow_contact.rs", false;
    webgpu_lights_sunlight, "../../examples/webgpu_lights_sunlight.rs", false, film;
    webgpu_generator_building, "../../examples/webgpu_generator_building.rs", false;
    webgpu_shadowmap_csm, "../../examples/webgpu_shadowmap_csm.rs", false;
    webgpu_lights_clustered, "../../examples/webgpu_lights_clustered.rs", false;
    webgpu_lights_dynamic, "../../examples/webgpu_lights_dynamic.rs", false;
    webgpu_shadowmap_array, "../../examples/webgpu_shadowmap_array.rs", false;
    webgpu_backdrop_water, "../../examples/webgpu_backdrop_water.rs", true;
    webgpu_animation_retargeting, "../../examples/webgpu_animation_retargeting.rs", true;
    webgpu_tsl_procedural_terrain, "../../examples/webgpu_tsl_procedural_terrain.rs", true;
    webgpu_geometry_loft, "../../examples/webgpu_geometry_loft.rs", false;
    webgpu_tsl_wood, "../../examples/webgpu_tsl_wood.rs", true;
    webgpu_tsl_vfx_tornado, "../../examples/webgpu_tsl_vfx_tornado.rs", true;
    webgpu_volume_caustics, "../../examples/webgpu_volume_caustics.rs", true;
    webgpu_compute_particles_snow, "../../examples/webgpu_compute_particles_snow.rs", false;
    webgpu_gaussian_splat, "../../examples/webgpu_gaussian_splat.rs", true;
    webgpu_postprocessing_fog, "../../examples/webgpu_postprocessing_fog.rs", true;
    webgpu_lightprobes_complex, "../../examples/webgpu_lightprobes_complex.rs", false;
    webgpu_compute_particles_rain, "../../examples/webgpu_compute_particles_rain.rs", true, film;
    webgpu_materials_retroreflection, "../../examples/webgpu_materials_retroreflection.rs", false;
    webgpu_compute_water, "../../examples/webgpu_compute_water.rs", true, film;
    webgpu_reflection, "../../examples/webgpu_reflection.rs", true, film;
    webgpu_hdr, "../../examples/webgpu_hdr.rs", false, film;
    webgpu_shadertoy, "../../examples/webgpu_shadertoy.rs", false;
    webgpu_volume_lighting, "../../examples/webgpu_volume_lighting.rs", true;
    webgpu_volume_lighting_rectarea, "../../examples/webgpu_volume_lighting_rectarea.rs", false;
    webgpu_volume_lighting_traa, "../../examples/webgpu_volume_lighting_traa.rs", true;
    webgpu_lights_rectarealight, "../../examples/webgpu_lights_rectarealight.rs", false;
    webgpu_lights_projector, "../../examples/webgpu_lights_projector.rs", true;
    webgpu_loader_texture_ktx2, "../../examples/webgpu_loader_texture_ktx2.rs", true, film;
    webgpu_materials_matcap, "../../examples/webgpu_materials_matcap.rs", true, film;
    webgpu_compute_particles, "../../examples/webgpu_compute_particles.rs", false, film;
    webgpu_tsl_compute_attractors_particles, "../../examples/webgpu_tsl_compute_attractors_particles.rs", false, film;
    webgpu_instancing_morph, "../../examples/webgpu_instancing_morph.rs", true;
    webgpu_skinning_instancing_individual, "../../examples/webgpu_skinning_instancing_individual.rs", true;
    webgpu_custom_fog, "../../examples/webgpu_custom_fog.rs", false, film;
    webgpu_materials_envmaps_bpcem, "../../examples/webgpu_materials_envmaps_bpcem.rs", true;
    webgpu_compute_birds, "../../examples/webgpu_compute_birds.rs", false, film;
    webgpu_materialx_noise, "../../examples/webgpu_materialx_noise.rs", true;
    webgpu_tsl_vfx_linkedparticles, "../../examples/webgpu_tsl_vfx_linkedparticles.rs", false, film;
    webgpu_lights_pointlights, "../../examples/webgpu_lights_pointlights.rs", true;
    webgpu_compute_texture_pingpong, "../../examples/webgpu_compute_texture_pingpong.rs", false;
    webgpu_compute_sort_bitonic, "../../examples/webgpu_compute_sort_bitonic.rs", false;
    webgpu_rendertarget_2d_array_3d, "../../examples/webgpu_rendertarget_2d-array_3d.rs", true;
    webgpu_storage_buffer, "../../examples/webgpu_storage_buffer.rs", false;
    webgpu_loader_materialx, "../../examples/webgpu_loader_materialx.rs", true;
    webgpu_compute_reduce, "../../examples/webgpu_compute_reduce.rs", false;
    // Video (TRS50): the Mac's own decoder (AVFoundation) behind a
    // VideoTexture; three's trailer and panorama are read from the checkout.
    webgpu_materials_video, "../../examples/webgpu_materials_video.rs", true;
    webgpu_video_panorama, "../../examples/webgpu_video_panorama.rs", true;
    webgpu_video_frame, "../../examples/webgpu_video_frame.rs", true;
    // Not a three.js page: the authored glTF shot (cameras, KHR_lights_punctual and
    // CUBICSPLINE from the file), which three.js has no page for.
    gltf_authored_shot, "../../examples/gltf_authored_shot.rs", false, film;
    // Not a three.js page: a day turning to night and back, every light and
    // colour a KHR_animation_pointer channel in the file.
    gltf_pointer_dusk, "../../examples/gltf_pointer_dusk.rs", false, film;
    // Not a three.js page: the decoder's own fixture clip (ffmpeg's testsrc2,
    // ours) playing on a curved screen, the camera swaying (TRS50).
    video_curved_screen, "../../examples/video_curved_screen.rs", false;
    // Not a three.js page: two panes of glass, flat and curved, reflecting a
    // room of ours through a Basic env map about the geometry normal (TRS61,
    // upstream #328 / PR #388).
    basic_env_glass, "../../examples/basic_env_glass.rs", false;
    // Not a three.js page: two overlapping transmissive panes, the far one
    // turning so its back face shows through the near one (TRS62, upstream
    // #329 / PR #389, RenderList.transparentDoublePass).
    glass_panes_overlap, "../../examples/glass_panes_overlap.rs", false;
    // Not a three.js page: thin panels turning in a room, drawn through a scene
    // pass at its own options.samples = 4 on a renderer without antialias, with
    // SSAO contact shadow (TRS63, upstream #327 / PR #390, per-pass MSAA).
    msaa_pass_panels, "../../examples/msaa_pass_panels.rs", false;
    // Not a three.js page: a heads-up data frame in dashed fat lines, a ring
    // gauge, a tick ring, a dashed wireframe, a marching-ants border and a
    // world-units scan bar (TRS64, Line2NodeMaterial's `_useDash`).
    dashed_fat_lines, "../../examples/dashed_fat_lines.rs", false;
    // Not a three.js page: a heads-up targeting frame in one-pixel dashes, two
    // marching rings, bracket arcs, a dashed wireframe and a dashed grid floor
    // (TRS65, LineDashedNodeMaterial and Line.computeLineDistances()).
    hairline_dashes, "../../examples/hairline_dashes.rs", false;
    // Not a three.js page: a ring instrument and a crop-marked wireframe cube
    // over a floor grid, every line from the fork's heads-up chrome builder
    // (TRS66, addons::hud_chrome over LineDashedNodeMaterial).
    hud_chrome, "../../examples/hud_chrome.rs", false;
    // WebGL pages (the WebGL column, graded against three's WebGL frame on
    // Metal, TRS48), drawn under WebGL's raster convention. The Memorial
    // Church probe from its Radiance file and from a PIZ-compressed OpenEXR,
    // each film sweeping the page's exposure slider; a mirror torus knot
    // under an UltraHDR sky, turning by itself.
    webgl_loader_texture_hdr, "../../examples/webgl_loader_texture_hdr.rs", true, film;
    webgl_loader_texture_exr, "../../examples/webgl_loader_texture_exr.rs", true, film;
    webgl_loader_texture_ultrahdr, "../../examples/webgl_loader_texture_ultrahdr.rs", true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_builds_and_nothing_else_does() {
        assert_eq!(NAMES.len(), 98);
        for name in NAMES {
            assert!(needs_assets(name).is_some(), "{name}");
        }
        assert!(needs_assets("webgpu_not_a_page").is_none());
        assert!(build("webgpu_not_a_page").is_none());
    }

    /// three's page turns the cloud by the clock, `mesh.rotation.y = -
    /// performance.now() / 7500`; the port drew it still (0 on the graded
    /// frame either way, so the grader could not tell).
    #[test]
    fn the_volume_cloud_turns_with_the_clock() {
        three_rs::testing::pin_time(Some(0.0));
        let mut app = webgpu_volume_cloud::init();
        three_rs::testing::pin_time(Some(3750.0));
        webgpu_volume_cloud::animate(&mut app);
        let turned = app.mesh.borrow().rotation.y;
        three_rs::testing::pin_time(None);
        assert!(
            (turned + 0.5).abs() < 1e-12,
            "rotation.y {turned} at 3750 ms"
        );
    }

    /// The camera's azimuth about the y axis, three's `Spherical.theta`
    /// (`atan2( x, z )`), the convention `rotation.y` turns in.
    fn azimuth(app: &webgpu_volume_cloud::App) -> f64 {
        let position = app.camera.node.borrow().position;
        position.x.atan2(position.z)
    }

    /// volume_cloud's film orbit turns against the cloud (TRS9): the cloud
    /// turns by `-1/7.5` rad/s, and an orbit the same way (the plain
    /// `autoRotate`, `-2π/30` rad/s in azimuth) left the two only `0.076`
    /// rad/s apart, so the film moved half as much as with no path at all
    /// (TRS8, 0.0193 against 0.0364). Against it, they are `0.343` rad/s
    /// apart.
    #[test]
    fn the_volume_cloud_film_turns_against_the_cloud() {
        three_rs::testing::pin_time(Some(0.0));
        let mut page = webgpu_volume_cloud::App::init_page();
        let before = azimuth(&page.app);
        for _ in 0..30 {
            assert!(page.film(1.0 / 30.0), "no film path");
        }
        let turned = azimuth(&page.app) - before;
        three_rs::testing::pin_time(None);
        let cloud = -1000.0 / 7500.0; // the cloud's turn in one second, rad
        assert!(
            turned * cloud < 0.0,
            "the film turned the camera {turned} rad in a second, the same way as the cloud's {cloud}"
        );
        let apart = (turned - cloud).abs();
        assert!(
            apart > 0.3,
            "the camera and the cloud drew {apart} rad apart in a second"
        );
    }

    /// compute_birds' film is the pointer's (TRS42): three's page scatters
    /// the birds under a moving pointer (its `pointermove` listener, then a
    /// ray in `computeVelocity`), so each film step puts the pointer on the
    /// canvas through the page's own listener, and the camera stays where
    /// the page put it. Before, the film orbited the camera and the pointer
    /// stayed where `animate()` parks it, off the canvas at `y = 10`.
    #[test]
    fn the_birds_film_moves_the_pointer_not_the_camera() {
        three_rs::testing::pin_time(Some(0.0));
        let mut page = webgpu_compute_birds::App::init_page();
        page.animate();
        let before = page.app.camera.node.borrow().position;
        let mut pointers = Vec::new();
        for _ in 0..30 {
            assert!(page.film(1.0 / 30.0), "no film path");
            pointers.push((page.app.pointer.x, page.app.pointer.y));
            page.animate();
        }
        let after = page.app.camera.node.borrow().position;
        three_rs::testing::pin_time(None);
        for (x, y) in &pointers {
            assert!(
                x.abs() <= 1.0 && y.abs() <= 1.0,
                "the film left the pointer off the canvas at ({x}, {y})"
            );
        }
        assert!(
            pointers.windows(2).all(|w| w[0] != w[1]),
            "the film's pointer stood still: {pointers:?}"
        );
        assert!(
            (before.x, before.y, before.z) == (after.x, after.y, after.z),
            "the film moved the camera from {before:?} to {after:?}"
        );
    }

    /// tsl_vfx_linkedparticles' film moves the pointer (TRS42): the spawn
    /// point follows its ray onto the page's plane, five particles a frame
    /// come alive there, each flung out at 5 units a second along a hashed
    /// direction and then carried by the turbulence, so after two seconds
    /// the live particles are moving and spread off the pointer's path.
    #[test]
    fn the_linked_particles_film_spawns_particles_that_fly_apart() {
        three_rs::testing::pin_time(Some(0.0));
        let mut page = webgpu_tsl_vfx_linkedparticles::App::init_page();
        page.animate();
        for k in 1..=60 {
            three_rs::testing::pin_time(Some(f64::from(k) * 1000.0 / 30.0));
            assert!(page.film(1.0 / 30.0), "no film path");
            page.animate();
        }
        let app = &mut page.app;
        let positions = app
            .renderer
            .read_storage_buffer(&app.particles.positions)
            .expect("the positions");
        let velocities = app
            .renderer
            .read_storage_buffer(&app.particles.velocities)
            .expect("the velocities");
        three_rs::testing::pin_time(None);
        let live: Vec<usize> = (0..positions.len() / 4)
            .filter(|&i| positions[i * 4 + 3] > 0.0)
            .collect();
        let speed = |i: usize| {
            let v = &velocities[i * 4..i * 4 + 3];
            (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
        };
        let fastest = live.iter().map(|&i| speed(i)).fold(0.0f32, f32::max);
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for &i in &live {
            for c in 0..3 {
                lo[c] = lo[c].min(positions[i * 4 + c]);
                hi[c] = hi[c].max(positions[i * 4 + c]);
            }
        }
        eprintln!(
            "linkedparticles: {} live, fastest {fastest}, extent {:?}..{:?}, first live {:?}",
            live.len(),
            lo,
            hi,
            live.first()
                .map(|&i| (&positions[i * 4..i * 4 + 4], &velocities[i * 4..i * 4 + 3]))
        );
        assert_eq!(
            live.len(),
            5 * 61,
            "five particles come alive a frame and none dies in two seconds"
        );
        assert!(
            fastest > 0.5,
            "the live particles stand still: fastest {fastest}"
        );
        // The first five, two seconds old, have aged by `deltaTime`: a life
        // of 1 - 2 s * 0.1 / 0.5 = 0.6 (a kernel read `deltaTime` as 0
        // before TRS42, and they stayed at 1 where they spawned).
        let oldest = positions[3];
        assert!(
            (oldest - 0.6).abs() < 0.05,
            "the first particle's life after two seconds is {oldest}"
        );
    }

    /// gltf_authored_shot draws through the file's camera and the clip moves
    /// it: at 2 s three's own `GLTFLoader` and `AnimationMixer` put `Shot` at
    /// (-3.300, 2.050, 5.875) (the shot's file in `tests/fixtures/gltf_extensions.json`, which
    /// `tests/gltf_extensions.rs` holds the loader to), between the first stop and the
    /// second, on the eased path the `CUBICSPLINE` tangents make.
    #[test]
    fn the_authored_shot_rides_the_files_camera() {
        three_rs::testing::pin_time(Some(0.0));
        let mut app = gltf_authored_shot::init();
        gltf_authored_shot::animate(&mut app);
        let first = app.camera.node.borrow().position;
        three_rs::testing::pin_time(Some(2000.0));
        gltf_authored_shot::animate(&mut app);
        let later = app.camera.node.borrow().position;
        three_rs::testing::pin_time(None);
        assert_eq!(app.camera.node.borrow().name, "Shot");
        assert!((first.x + 5.5).abs() < 1e-6, "first stop {first:?}");
        for (got, want) in [(later.x, -3.300), (later.y, 2.050), (later.z, 5.875)] {
            assert!((got - want).abs() < 1e-3, "at 2 s: {later:?}");
        }
    }

    /// video_curved_screen plays its clip by the page clock (TRS50): at time 0
    /// the clip's first frame, a second later its 25th (24 fps), and past its
    /// 3 s end it loops.
    #[test]
    #[cfg_attr(
        not(target_os = "macos"),
        ignore = "the decoder is AVFoundation, macOS only"
    )]
    fn the_curved_screen_plays_its_clip_by_the_page_clock() {
        let shown = |app: &mut video_curved_screen::App| {
            (app.texture.video().frame().expect("a frame").time * 24.0).round() as i64
        };
        three_rs::testing::pin_time(Some(0.0));
        let mut app = video_curved_screen::init();
        video_curved_screen::animate(&mut app);
        let first = shown(&mut app);
        three_rs::testing::pin_time(Some(1000.0));
        video_curved_screen::animate(&mut app);
        let second = shown(&mut app);
        three_rs::testing::pin_time(Some(4000.0));
        video_curved_screen::animate(&mut app);
        let looped = shown(&mut app);
        three_rs::testing::pin_time(None);
        assert_eq!((first, second, looped), (0, 24, 24));
    }

    /// basic_env_glass's panes sway by the page clock (TRS61), a full swing in
    /// 8 s, and its variant without the env map sets none on either pane.
    #[test]
    fn the_glass_panes_sway_by_the_page_clock() {
        let turn = |app: &basic_env_glass::App| {
            [
                app.panes[0].borrow().rotation.y,
                app.panes[1].borrow().rotation.y,
            ]
        };
        three_rs::testing::pin_time(Some(0.0));
        let mut app = basic_env_glass::init();
        basic_env_glass::animate(&mut app);
        let centre = turn(&app);
        three_rs::testing::pin_time(Some(2000.0));
        basic_env_glass::animate(&mut app);
        let quarter = turn(&app);
        three_rs::testing::pin_time(Some(8000.0));
        basic_env_glass::animate(&mut app);
        let round = turn(&app);
        three_rs::testing::pin_time(None);
        assert!((centre[0] - 0.2).abs() < 1e-12, "flat at 0 s: {centre:?}");
        assert!((quarter[0] - 0.6).abs() < 1e-9, "flat at 2 s: {quarter:?}");
        for (a, b) in centre.iter().zip(round) {
            assert!(
                (a - b).abs() < 1e-9,
                "one swing in 8 s: {centre:?} {round:?}"
            );
        }
        let env = |app: &basic_env_glass::App| {
            app.panes
                .iter()
                .map(|pane| {
                    let object = pane.borrow();
                    object.material().is_some_and(|m| m.env_map.is_some())
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(env(&app), [true, true]);
        assert_eq!(env(&basic_env_glass::init_with(false)), [false, false]);
    }

    /// glass_panes_overlap's far pane turns once in 12 s by the page clock,
    /// its back to the camera at 0 s (TRS62), and its variant without the
    /// double pass sets `force_single_pass` on both panes.
    #[test]
    fn the_overlapping_panes_turn_by_the_page_clock() {
        let turn = |app: &glass_panes_overlap::App| app.panes[0].borrow().rotation.y;
        three_rs::testing::pin_time(Some(0.0));
        let mut app = glass_panes_overlap::init();
        glass_panes_overlap::animate(&mut app);
        let start = turn(&app);
        three_rs::testing::pin_time(Some(3000.0));
        glass_panes_overlap::animate(&mut app);
        let quarter = turn(&app);
        three_rs::testing::pin_time(None);
        // Compare the facing, the z of the pane's normal, which is cos of
        // the turn whatever whole turns it has made.
        let facing = |y: f64| y.cos();
        let start_turn = 2.0 * std::f64::consts::PI * 5.0 / 12.0;
        assert!(
            (facing(start) - start_turn.cos()).abs() < 1e-9,
            "back to the camera at 0 s: {start}"
        );
        let later = start_turn + std::f64::consts::PI / 2.0;
        assert!(
            (facing(quarter) - later.cos()).abs() < 1e-9,
            "a quarter turn in 3 s: {quarter}"
        );
        let single = |app: &glass_panes_overlap::App| {
            app.panes
                .iter()
                .map(|pane| {
                    let object = pane.borrow();
                    object.material().is_some_and(|m| m.force_single_pass)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(single(&app), [false, false]);
        assert_eq!(single(&glass_panes_overlap::init_with(false)), [true, true]);
    }

    /// msaa_pass_panels draws its scene pass at its own sample count on a
    /// renderer without `antialias` (its depth attachment multisampled with
    /// it), while the pre-pass inherits the renderer's 0 (TRS63, per-pass
    /// MSAA from upstream PR #390); [`msaa_pass_panels`]'s variant at 0 is
    /// single-sampled throughout.
    #[test]
    fn the_panels_scene_pass_takes_its_own_sample_count() {
        three_rs::testing::pin_time(Some(0.0));
        for samples in [msaa_pass_panels::SCENE_SAMPLES, 0] {
            let mut app = msaa_pass_panels::init_with(samples);
            msaa_pass_panels::animate(&mut app);
            assert_eq!(app.renderer.samples(), 0);
            // The depth attachment's binding flag is the target's count > 1.
            assert_eq!(
                app.scene_pass.depth_texture().is_multisample(),
                samples == 4
            );
            assert!(!app.pre_pass.depth_texture().is_multisample());
        }
        three_rs::testing::pin_time(None);
    }

    /// dashed_fat_lines marches its dashes by `dashOffset`, a uniform read per
    /// draw: after the first frame, later frames at other times build no
    /// program or pipeline and the caches hold steady (TRS64, three's
    /// `_useDash`), while the gauge's offset has moved.
    #[test]
    fn the_dashed_frame_marches_without_a_rebuild() {
        three_rs::testing::pin_time(Some(0.0));
        let mut app = dashed_fat_lines::init();
        dashed_fat_lines::animate(&mut app);
        let settled = app.renderer.program_cache_lens();
        let offset =
            |app: &dashed_fat_lines::App| app.gauge.borrow().material().map(|m| m.dash_offset);
        let first = offset(&app);
        for t in [500.0, 1250.0, 4000.0] {
            three_rs::testing::pin_time(Some(t));
            dashed_fat_lines::animate(&mut app);
            let build = app.renderer.info().build;
            assert_eq!(build.programs_compiled, 0, "{t} ms");
            assert_eq!(build.pipelines_built, 0, "{t} ms");
            assert_eq!(app.renderer.program_cache_lens(), settled, "{t} ms");
        }
        assert_ne!(offset(&app), first);
        three_rs::testing::pin_time(None);
    }

    /// hairline_dashes marches its dashes by `dashOffset`, a uniform read per
    /// draw: after the first frame, later frames at other times build no
    /// program or pipeline and the caches hold steady (TRS65,
    /// `LineDashedNodeMaterial`), while the ring's offset has moved.
    #[test]
    fn the_hairline_dashes_march_without_a_rebuild() {
        three_rs::testing::pin_time(Some(0.0));
        let mut app = hairline_dashes::init();
        hairline_dashes::animate(&mut app);
        let settled = app.renderer.program_cache_lens();
        let offset =
            |app: &hairline_dashes::App| app.ring.borrow().material().map(|m| m.dash_offset);
        let first = offset(&app);
        for t in [500.0, 1250.0, 4000.0] {
            three_rs::testing::pin_time(Some(t));
            hairline_dashes::animate(&mut app);
            let build = app.renderer.info().build;
            assert_eq!(build.programs_compiled, 0, "{t} ms");
            assert_eq!(build.pipelines_built, 0, "{t} ms");
            assert_eq!(app.renderer.program_cache_lens(), settled, "{t} ms");
        }
        assert_ne!(offset(&app), first);
        three_rs::testing::pin_time(None);
    }

    /// hud_chrome's parts march by `dashOffset`, each built off zero: after
    /// the first frame, later frames at other times build no program or
    /// pipeline and the caches hold steady (TRS66, the heads-up chrome
    /// builder), while the outer ring's and the cube's offsets have moved.
    #[test]
    fn the_hud_chrome_marches_without_a_rebuild() {
        three_rs::testing::pin_time(Some(0.0));
        let mut app = hud_chrome::init();
        hud_chrome::animate(&mut app);
        let settled = app.renderer.program_cache_lens();
        let offsets = |app: &hud_chrome::App| {
            let read = |part: &three_rs::ObjectRef| part.borrow().material().map(|m| m.dash_offset);
            (
                read(&app.instrument.parts[hud_chrome::OUTER_RING]),
                read(&app.frame.parts[hud_chrome::CUBE]),
            )
        };
        let first = offsets(&app);
        for t in [500.0, 1250.0, 4000.0] {
            three_rs::testing::pin_time(Some(t));
            hud_chrome::animate(&mut app);
            let build = app.renderer.info().build;
            assert_eq!(build.programs_compiled, 0, "{t} ms");
            assert_eq!(build.pipelines_built, 0, "{t} ms");
            assert_eq!(app.renderer.program_cache_lens(), settled, "{t} ms");
        }
        let last = offsets(&app);
        assert_ne!(last.0, first.0);
        assert_ne!(last.1, first.1);
        three_rs::testing::pin_time(None);
    }

    /// hud_chrome's gauge fills to its spring's value through drawRange
    /// (TRS67): after the first frame, frames at other times build no
    /// program or pipeline, upload no geometry and write no buffer, while the
    /// gauge's drawn vertices follow the spring (whole chords of its arc) and
    /// the frame's line count moves with them.
    #[test]
    fn the_hud_chrome_gauge_moves_without_a_rebuild() {
        three_rs::testing::pin_time(Some(0.0));
        let mut app = hud_chrome::init();
        hud_chrome::animate(&mut app);
        let gauge = |app: &hud_chrome::App| {
            let node = app.instrument.parts[hud_chrome::GAUGE].borrow();
            let geometry = &node.payload.line().expect("the gauge is a line").geometry;
            let chords = geometry.position().expect("positions").count() - 1;
            (geometry.id.get(), chords, geometry.draw_range().count)
        };
        let (id, chords, _) = gauge(&app);
        let mut lines = Vec::new();
        for t in [700.0, 2600.0, 4500.0, 6600.0, 8300.0] {
            three_rs::testing::pin_time(Some(t));
            hud_chrome::animate(&mut app);
            let info = app.renderer.info();
            let build = info.build;
            assert_eq!(build.programs_compiled, 0, "{t} ms");
            assert_eq!(build.pipelines_built, 0, "{t} ms");
            assert_eq!(build.geometries_uploaded, 0, "{t} ms");
            assert_eq!(build.buffers_written, 0, "{t} ms");
            let value = super::hud_chrome_gauge(t / 1000.0);
            let drawn = (value * chords as f64).round() as usize;
            let (now, _, count) = gauge(&app);
            assert_eq!(now, id, "{t} ms: the same geometry");
            assert_eq!(
                count,
                Some(if drawn == 0 { 0 } else { drawn + 1 }),
                "{t} ms: value {value:.3}"
            );
            lines.push(info.render.lines);
        }
        lines.sort_unstable();
        lines.dedup();
        assert!(
            lines.len() >= 4,
            "the line count follows the gauge: {lines:?}"
        );
        three_rs::testing::pin_time(None);
    }

    /// hud_chrome's fat-line twin of the gauge (TRS68) is drawn to the same
    /// value by its instance count and stops exactly at it through its tail:
    /// after the first frame, frames at other times build no program or
    /// pipeline, upload no geometry and write no buffer, while the twin's
    /// whole chords follow the spring and its tail ends at the value's point
    /// on its arc. A held page holds both gauges.
    #[test]
    fn the_hud_chrome_fat_gauge_moves_without_a_rebuild() {
        three_rs::testing::pin_time(Some(0.0));
        let mut app = hud_chrome::init();
        hud_chrome::animate(&mut app);
        let twin = |app: &hud_chrome::App| {
            let node = app.instrument.parts[hud_chrome::FAT_GAUGE].borrow();
            assert_eq!(node.object_type, "Line2");
            let geometry = &node.payload.mesh().expect("a fat line").geometry;
            let chords = geometry.get_attribute("instanceStart").unwrap().count();
            let tail = node
                .children
                .iter()
                .find(|c| c.borrow().name == three_rs::addons::hud_chrome::TAIL)
                .map(|tail| {
                    let tail = tail.borrow();
                    let (p, angle, length) = (tail.position, tail.rotation.z, tail.scale.x);
                    (
                        tail.visible,
                        (p.x + length * angle.cos(), p.y + length * angle.sin()),
                    )
                });
            (geometry.id.get(), chords, geometry.instance_count(), tail)
        };
        let (id, chords, _, _) = twin(&app);
        assert!(
            (chords as f64 - 0.7 * 720.0).abs() <= 1.0,
            "{chords} chords"
        );
        for t in [700.0, 2600.0, 4500.0, 6600.0, 8300.0] {
            three_rs::testing::pin_time(Some(t));
            hud_chrome::animate(&mut app);
            let build = app.renderer.info().build;
            assert_eq!(build.programs_compiled, 0, "{t} ms");
            assert_eq!(build.pipelines_built, 0, "{t} ms");
            assert_eq!(build.geometries_uploaded, 0, "{t} ms");
            assert_eq!(build.buffers_written, 0, "{t} ms");
            let value = super::hud_chrome_gauge(t / 1000.0);
            let (now, _, count, tail) = twin(&app);
            assert_eq!(now, id, "{t} ms: the same geometry");
            let reach = value * chords as f64;
            assert_eq!(
                count,
                Some((reach + 1e-9).floor() as usize),
                "{t} ms: value {value:.4}"
            );
            if (reach + 1e-9).fract() > 1e-6 {
                let (visible, end) = tail.expect("a tail");
                assert!(visible, "{t} ms");
                // the tail ends on the twin's arc at the value's angle (a chord's sagitta at 720 a turn is
                // under 1e-5 of its radius)
                let angle = hud_chrome::GAUGE_START + hud_chrome::GAUGE_SWEEP * value;
                let r = hud_chrome::FAT_GAUGE_RADIUS;
                let miss = (end.0 - r * angle.cos()).hypot(end.1 - r * angle.sin());
                assert!(
                    miss < 1e-4 * r,
                    "{t} ms: the tail ends {miss} from the value's point"
                );
            }
        }
        // held: frames at other times draw the same value
        let mut held = hud_chrome::init_held(0.6);
        hud_chrome::animate(&mut held);
        let first = twin(&held);
        for t in [1300.0, 5100.0] {
            three_rs::testing::pin_time(Some(t));
            hud_chrome::animate(&mut held);
            assert_eq!(twin(&held), first, "{t} ms: held still");
        }
        assert_eq!(first.2, Some((0.6 * chords as f64 + 1e-9).floor() as usize));
        three_rs::testing::pin_time(None);
    }

    /// hud_chrome's dashed gauge (TRS69) is faceted, sixteen chords over its
    /// sweep, and stops exactly at the spring's value through its tail, which
    /// carries the dashes in the gauge's phase: after the first frame, frames
    /// at other times build no program or pipeline, upload no geometry and
    /// write no buffer (the tail's offset and scale are uniforms, its offset
    /// never the literal zero), while the tail ends at the value's point and
    /// its dash coordinate there is the gauge's.
    #[test]
    fn the_hud_chrome_dashed_gauge_moves_without_a_rebuild() {
        three_rs::testing::pin_time(Some(0.0));
        let mut app = hud_chrome::init();
        hud_chrome::animate(&mut app);
        let chords = hud_chrome::DASHED_GAUGE_SEGMENTS;
        let (dash, gap) = hud_chrome::DASHED_GAUGE_DASH;
        let period = dash + gap;
        // (the tail's visibility, the dash coordinate at its end, its end point; the gauge's distance and
        // coordinate at the value)
        let read = |app: &hud_chrome::App, value: f64| {
            let node = app.instrument.parts[hud_chrome::DASHED_GAUGE].borrow();
            let geometry = &node.payload.mesh().expect("a fat line").geometry;
            let material = node.material().expect("a material");
            assert!(material.dashed, "the dashed gauge is dashed");
            let reach = value * chords as f64;
            let whole = (reach + 1e-9).floor() as usize;
            let start = geometry.get_attribute("instanceDistanceStart").unwrap();
            let end = geometry.get_attribute("instanceDistanceEnd").unwrap();
            let at = if whole < chords {
                start.get_x(whole)
                    + (end.get_x(whole) - start.get_x(whole)) * (reach - whole as f64)
            } else {
                end.get_x(chords - 1)
            };
            let gauge = material.dash_scale * at + material.dash_offset;
            let tail = node
                .children
                .iter()
                .find(|c| c.borrow().name == three_rs::addons::hud_chrome::TAIL)
                .map(|tail| {
                    let tail = tail.borrow();
                    let m = tail.material().expect("the tail's material");
                    assert!(m.dashed, "the tail is dashed");
                    assert_ne!(m.dash_offset, 0.0, "never the literal zero");
                    let (p, angle, length) = (tail.position, tail.rotation.z, tail.scale.x);
                    (
                        tail.visible,
                        m.dash_scale + m.dash_offset,
                        (p.x + length * angle.cos(), p.y + length * angle.sin()),
                    )
                });
            (geometry.id.get(), tail, gauge)
        };
        let (id, _, _) = read(&app, super::hud_chrome_gauge(0.0));
        let mut tails = 0;
        for t in [700.0, 2600.0, 4500.0, 6600.0, 8300.0] {
            three_rs::testing::pin_time(Some(t));
            hud_chrome::animate(&mut app);
            let build = app.renderer.info().build;
            assert_eq!(build.programs_compiled, 0, "{t} ms");
            assert_eq!(build.pipelines_built, 0, "{t} ms");
            assert_eq!(build.geometries_uploaded, 0, "{t} ms");
            assert_eq!(build.buffers_written, 0, "{t} ms");
            let value = super::hud_chrome_gauge(t / 1000.0);
            let (now, tail, gauge) = read(&app, value);
            assert_eq!(now, id, "{t} ms: the same geometry");
            if ((value * chords as f64) + 1e-9).fract() > 1e-6 {
                let (visible, phase, end) = tail.expect("a tail");
                assert!(visible, "{t} ms");
                let angle = hud_chrome::GAUGE_START + hud_chrome::GAUGE_SWEEP * value;
                // the value's point on the faceted gauge lies on its chord, inside the circle: the tail ends
                // on that chord, so within the chord's sagitta of the circle
                let r = hud_chrome::DASHED_GAUGE_RADIUS;
                let sagitta = r * (1.0 - (0.7 * std::f64::consts::PI / chords as f64).cos());
                let miss = (end.0.hypot(end.1) - r).abs();
                assert!(miss <= sagitta + 1e-6, "{t} ms: {miss} off the circle");
                let along = end.1.atan2(end.0) - angle;
                assert!(along.sin().abs() < 0.07, "{t} ms: at the value's angle");
                let off = (phase - gauge).rem_euclid(period);
                assert!(
                    off < 1e-4 || period - off < 1e-4,
                    "{t} ms: the tail ends in the gauge's dash phase ({phase} against {gauge})"
                );
                tails += 1;
            }
        }
        assert!(tails >= 4, "the tail drawn at most times: {tails}");
        three_rs::testing::pin_time(None);
    }

    /// hud_chrome on a renderer with `antialias` builds its fat strokes with
    /// `alphaToCoverage` on (TRS69): after the first frame, later frames
    /// build nothing, as on the plain page.
    #[test]
    fn the_hud_chrome_smooth_page_moves_without_a_rebuild() {
        three_rs::testing::pin_time(Some(0.0));
        let mut app = hud_chrome::init_smooth(true);
        hud_chrome::animate(&mut app);
        for part in [hud_chrome::FAT_GAUGE, hud_chrome::DASHED_GAUGE] {
            let node = app.instrument.parts[part].borrow();
            assert!(node.material().unwrap().alpha_to_coverage, "part {part}");
        }
        let plain = hud_chrome::init_smooth(false);
        let node = plain.instrument.parts[hud_chrome::FAT_GAUGE].borrow();
        assert!(!node.material().unwrap().alpha_to_coverage);
        drop(node);
        for t in [900.0, 3100.0] {
            three_rs::testing::pin_time(Some(t));
            hud_chrome::animate(&mut app);
            let build = app.renderer.info().build;
            assert_eq!(build.programs_compiled, 0, "{t} ms");
            assert_eq!(build.pipelines_built, 0, "{t} ms");
        }
        three_rs::testing::pin_time(None);
    }

    /// gltf_pointer_dusk's night is the file's: at 4 s three's own
    /// `GLTFLoader`, with the pointer plugin its page registers, and
    /// `AnimationMixer` have both lamps at 9 and the sun at 0.06, the sky at
    /// the night colour and the lens at 0.5 rad (the scene's file in
    /// `tests/fixtures/gltf_animation_pointer.json`, which
    /// `tests/gltf_animation_pointer.rs` holds the loader to); the page's
    /// camera follows the lens.
    #[test]
    fn the_dusk_comes_from_the_file() {
        three_rs::testing::pin_time(Some(0.0));
        let mut app = gltf_pointer_dusk::init();
        gltf_pointer_dusk::animate(&mut app);
        let noon_fov = app.camera.fov;
        three_rs::testing::pin_time(Some(4000.0));
        gltf_pointer_dusk::animate(&mut app);
        three_rs::testing::pin_time(None);
        assert!(
            (noon_fov - 0.8_f64.to_degrees()).abs() < 1e-4,
            "noon fov {noon_fov}"
        );
        assert!(
            (app.camera.fov - 0.5_f64.to_degrees()).abs() < 1e-4,
            "night fov {}",
            app.camera.fov
        );
        let intensity = |name: &str| {
            let node = app.gltf.scene.get_object_by_name(name).unwrap();
            let object = node.borrow();
            object.light().unwrap().light.intensity
        };
        assert_eq!(intensity("LampL"), 9.0);
        assert_eq!(intensity("LampR"), 9.0);
        assert!((intensity("Sun") - 0.06).abs() < 1e-6);
        let sky = app.gltf.scene.get_object_by_name("Sky").unwrap();
        let object = sky.borrow();
        let color = object.mesh().unwrap().material.as_ref().unwrap().color;
        for (got, want) in [(color.r, 0.03), (color.g, 0.04), (color.b, 0.12)] {
            assert!((got - want).abs() < 1e-6, "night sky {color:?}");
        }
    }

    fn frame(page: &mut dyn Page) -> Vec<u8> {
        page.animate();
        page.renderer().read_canvas_pixels().expect("the canvas").2
    }

    /// The film path alone moves the picture: each page is built twice and
    /// drawn the same frames under the same pinned clock, one of the two with
    /// a second of film steps before its last frame (the orbit through
    /// volume_cloud's `OrbitControls`; each page's own step for
    /// custom_fog_scattering's `FirstPersonControls`, lensflares'
    /// `FlyControls`, displacementmap's orthographic camera and
    /// compute_geometry's pointer on the jelly head, the last three only where
    /// a three.js checkout is named, lights_sunlight's `FirstPersonControls`
    /// walk down the avenue, and materials_matcap's `OrbitControls` turning
    /// round the head, also with a checkout, and compute_particles' pointer
    /// pushing the particles off the floor).
    #[test]
    fn the_film_path_moves_each_page_it_drives() {
        let assets = three_rs::testing::three_js_dir().join("examples").is_dir();
        let pages = [
            "webgpu_volume_cloud",
            "webgpu_custom_fog_scattering",
            "webgpu_lensflares",
            "webgpu_materials_displacementmap",
            "webgpu_compute_geometry",
            "webgpu_lights_sunlight",
            "webgpu_materials_matcap",
            "webgpu_compute_particles",
        ];
        let run = |name: &str, film: bool| -> Vec<u8> {
            three_rs::testing::pin_time(Some(0.0));
            let mut page = build(name).expect(name);
            frame(page.as_mut());
            frame(page.as_mut());
            if film {
                for _ in 0..30 {
                    assert!(page.film(1.0 / 30.0), "{name}: no film path");
                }
            }
            let last = frame(page.as_mut());
            three_rs::testing::pin_time(None);
            last
        };
        for name in pages {
            if needs_assets(name) == Some(true) && !assets {
                eprintln!("{name}: skipped, no three.js checkout");
                continue;
            }
            let (plain, filmed) = (run(name, false), run(name, true));
            let changed = plain.iter().zip(&filmed).filter(|(x, y)| x != y).count();
            assert!(
                changed > plain.len() / 100,
                "{name}: one second of the film path changed {changed} of {} bytes",
                plain.len()
            );
        }
    }
}
