# three.js → three-rs parity

This matrix judges every exported name in three.js revision 5f610f5 (r187) — `src/`, the TSL exports and `examples/jsm` addons, 1317 rows — against three-rs `main` at 22d8630. A row counts as **Present** only when a QUnit port, a bit-exact oracle (the WGSL gates that diff generated shaders against three's own dumps count) or a graded e2e example verifies it, **Partial** when it exists but has a named gap or its only check is an ungraded example (a TSL function called by material or renderer code that graded examples render counts as verified), **Absent** when there is no definition (a name in a comment or TODO counts as Absent), and **N.A.** when it cannot apply to a native WebGPU port; coverage percentages leave N.A. rows out.

## Summary

| area | rows | Present | Partial | Absent | N.A. | Present of applicable |
|---|---|---|---|---|---|---|
| math | 29 | 27 | 2 | 0 | 0 | 93% |
| core | 29 | 11 | 9 | 6 | 3 | 42% |
| geometries | 21 | 21 | 0 | 0 | 0 | 100% |
| extras | 21 | 17 | 0 | 2 | 2 | 89% |
| animation | 14 | 13 | 1 | 0 | 0 | 93% |
| cameras | 6 | 6 | 0 | 0 | 0 | 100% |
| scenes | 3 | 3 | 0 | 0 | 0 | 100% |
| objects | 14 | 12 | 0 | 1 | 1 | 92% |
| lights | 11 | 11 | 0 | 0 | 0 | 100% |
| helpers | 13 | 10 | 3 | 0 | 0 | 77% |
| audio | 5 | 0 | 0 | 0 | 5 | — |
| materials | 36 | 11 | 20 | 3 | 2 | 32% |
| textures | 18 | 9 | 5 | 1 | 3 | 60% |
| loaders | 20 | 3 | 4 | 9 | 4 | 19% |
| renderers | 39 | 12 | 6 | 3 | 18 | 57% |
| nodes | 141 | 104 | 28 | 4 | 5 | 76% |
| tsl | 683 | 582 | 47 | 29 | 25 | 88% |
| addons/controls | 11 | 1 | 6 | 4 | 0 | 9% |
| addons/loaders | 71 | 14 | 6 | 51 | 0 | 20% |
| addons/postprocessing | 30 | 0 | 0 | 0 | 30 | — |
| addons/other | 156 | 61 | 8 | 61 | 26 | 47% |
| **total** | **1371** | **928** | **145** | **174** | **124** | **74%** |

TSL by family:

| family | rows | Present | Partial | Absent | N.A. |
|---|---|---|---|---|---|
| math | 109 | 108 | 1 | 0 | 0 |
| operators | 68 | 51 | 1 | 2 | 14 |
| conditionals/flow | 13 | 9 | 1 | 3 | 0 |
| textures | 23 | 17 | 1 | 5 | 0 |
| lighting/material | 121 | 108 | 8 | 5 | 0 |
| accessors | 95 | 79 | 8 | 7 | 1 |
| display/postprocessing | 75 | 64 | 5 | 6 | 0 |
| compute/storage | 53 | 47 | 6 | 0 | 0 |
| materialx | 49 | 48 | 0 | 1 | 0 |
| utils | 77 | 48 | 16 | 3 | 10 |

Graded examples: 158 (the rows of the README's graded table, `webgpu_textures_2d-array_compressed` among them; its `rung!` spells the name with an underscore): 100 graded on Vulkan (Intel Iris Xe) and 58 on Metal only. 37 more are ported (18 in TRS33, 28 since TRS37, 30 since TRS39, 34 since TRS38, 37 since TRS42, 38 since TRS44), but three.js fails its own reference on the machine that would grade them: they are locally graded on Metal (TRS33; the column under the page tables), never counted, and a row whose only check is one of those is Partial. Two more, `webgpu_loader_texture_ktx2` (TRS32) and `webgpu_rendertarget_2d-array_3d` (TRS44), are locally graded on their canvas alone (TRS39, TRS44): on Metal three's frame misses its reference and carries the page's DOM, so the port is held to three's WebGPU canvas alone, never counted; a row whose only check is one of those pages is Partial too. `webgpu_video_frame` (TRS50) is locally graded with three's decoder held at 3 s (`video_frame_held`), never counted, and stays N.A. in the page table: unheld, its graded frame is an emptied canvas. On Metal (Apple M2 Max, `rung0/METAL.md`) 155 pages are graded: 97 of the 100; `webgpu_postprocessing_dof` (0 of 100000) and `webgpu_water` (5), which three's e2e exception list skips (TRS1); `webgpu_postprocessing_ao` (29, three's own 29) and `webgpu_postprocessing_sss` (18, three's own 18), on the same list, once the port's first frame became three's (TRS2: frame 2, drawn without TRAA's jitter; `docs/grader.md`); and six pages ported in TRS2 that three passes on Metal, `webgpu_tonemapping` (2; three 3), `webgpu_morphtargets_face` (1; 1), `webgpu_parallax_uv` (5; 3), `webgpu_backdrop_area` (0; 0), `webgpu_volume_cloud` (0; 0) and `webgpu_mrt_mask` (11; 11), not yet run on Vulkan (`metal_rung!`); and four pages ported in TRS3, each landing with the matrix rows it is the evidence for, `webgpu_materials_displacementmap` (0; 0), `webgpu_reflection_roughness` (0; 0), `webgpu_loader_gltf_dispersion` (0; 0) and `webgpu_cubemap_dynamic` (0; 0), not yet run on Vulkan either; and three pages ported in TRS4, the same way, `webgpu_caustics` (0; 0), `webgpu_textures_2d-array` (0; 0) and `webgpu_skinning_instancing` (29; 29); and four pages ported in TRS5, the same way, `webgpu_custom_fog_scattering` (0; 0), `webgpu_sandbox` (51; 51), `webgpu_cubemap_adjustments` (32; 32) and `webgpu_compute_texture_3d` (0; 0); and two pages ported in TRS6, `webgpu_materials_envmaps_groundprojected` (0; 3) and `webgpu_lights_spotlight` (1; 1); and three in TRS7, `webgpu_particles_soft` (0; 0), `webgpu_lensflares` (15; 15) and `webgpu_materials_lightmap` (0; 0, since TRS9's MSAA; 54 at TRS7); and two in TRS8, `webgpu_lines_fat_wireframe` (58; 58) and `webgpu_lights_ies_spotlight` (0; 0); and one in TRS9, `webgpu_materials_sss` (31; 31); and two in TRS10, `webgpu_animation_retargeting_readyplayer` (5; 5) and `webgpu_compute_geometry` (0; 0); and one in TRS11, `webgpu_reflection_blurred` (99, 97 until TRS26's d8c1069; 99); and one in TRS12, `webgpu_lightprobes` (0; 0); and one in TRS13, `webgpu_shadow_contact` (3; three passes); and one in TRS14, `webgpu_lights_sunlight` (0; three passes); and one in TRS15, `webgpu_shadowmap_csm` (0; three passes); and one in TRS16, `webgpu_generator_building` (0; three passes); and one in TRS17, `webgpu_lights_clustered` (76; three passes); and one in TRS18, `webgpu_lights_dynamic` (0; three passes); and one in TRS19, `webgpu_shadowmap_array` (0; three passes); and one in TRS20, `webgpu_backdrop_water` (4; three passes); and two in TRS21, `webgpu_tsl_procedural_terrain` (0; three passes) and `webgpu_geometry_loft` (0; three passes); and one in TRS22, `webgpu_animation_retargeting` (12; three passes); and two in TRS23, `webgpu_tsl_wood` (45; 45) and `webgpu_tsl_vfx_tornado` (38; 38); and one in TRS24, `webgpu_volume_caustics` (64, 54 until TRS26's d8c1069; three passes); and one in TRS25, `webgpu_compute_particles_snow` (6; 6); one in TRS26, `webgpu_gaussian_splat` (0; three passes); two in TRS27, `webgpu_compute_particles_rain` (8; 8) and `webgpu_materials_retroreflection` (0; 0); and two in TRS28, `webgpu_postprocessing_fog` (0; three passes) and `webgpu_lightprobes_complex` (0; three passes); and one in TRS29, `webgpu_compute_water` (0; three passes); and one in TRS30, `webgpu_reflection` (0; 0); and one in TRS49, `webgpu_loader_materialx` (0; 0), ported in TRS47 and ignored until its transmissive balls drew as three's do; and two in TRS50, once the port could decode video (`three_rs::video`, AVFoundation; macOS only), `webgpu_materials_video` (0; 0; on three's e2e exception list) and `webgpu_video_panorama` (40; 0; the port decodes the page's `.mp4`, Chrome plays its `.webm`). Three's own frame fails its reference on Metal for the other three of the 100 (`webgpu_layers`, `webgpu_lines_fat_raycasting`, `webgpu_materials_texture_manualmipmap`) by the same count as the port's.

### Pages

three ships 231 `webgpu_*` pages at 5f610f5. The README headline counts graded pages out of the gradeable ones, and the two tables below are what takes a page out of that denominator or keeps it out of the graded count (#293). A page is **N.A.** when no frame of it can be diffed against three's reference on a headless, session-less, media-less grading machine; the pieces of an N.A. page that are portable are judged as rows above, and the page itself is not a port target. A page is **ignored** when it is ported and its e2e test exists but is `#[ignore]`d because three.js itself fails its own reference screenshot on the grading machine (Intel Iris Xe, Mesa 25.3, Vulkan), so a pass or fail of the port says nothing. Of the 17 pages #293 lists, 16 are N.A. and one (`webgpu_sandbox`) turns out to be an ordinary scene and stays gradeable; two pages of the table below, `webgpu_materials_video` and `webgpu_video_panorama`, N.A. until TRS50 for want of a video decoder, are gradeable since and graded on Metal (15 N.A. remain); 1 page is ignored, `webgpu_storage_buffer` (TRS41: its frame holds a race three's own page runs, in the table below); `webgpu_loader_texture_ktx2`, ported in TRS32, whose three frame fails on Metal and is mostly the page's DOM, was ignored from TRS32 to TRS38 and is locally graded on its canvas alone since TRS39, below, not counted; the 18 that were ignored before it (the 15 three fails on the Iris Xe, and `webgpu_postprocessing_ssgi`, `webgpu_postprocessing_ssr_denoise` and `webgpu_postprocessing_traa`, on three's e2e exception list, which three fails on Metal too) are locally graded on Metal since TRS33, below, and still not counted; 121 of the 215 gradeable pages are graded, 21 of them on Metal only.

Three's own `test/e2e/puppeteer.js` still screenshots 13 of the 17 (it excepts only the three TSL editors and `webgpu_compute_audio`), so most have a reference JPEG; the third column says what that JPEG is a picture of and why diffing the port against it would not verify the page.

| page | verdict | why | what three's reference shows | portable pieces |
|---|---|---|---|---|
| `webgpu_xr_cubes` | N.A. | needs an immersive XR session (`renderer.xr`, `XRButton`); the page's content is the session's stereo layers and the controller input | the desktop fallback frame: the cube field through a mono camera, no XR | none beyond what the graded cube and instancing pages cover |
| `webgpu_xr_native_layers` | N.A. | needs a session with `XRWebGLBinding` layers (`renderer.xr`, `VRButton`); the quad, cylinder and equirect layers only exist inside it | the desktop fallback frame without the layers | none; native layers are an XR-only API |
| `webgpu_xr_rollercoaster` | N.A. | needs a session (`renderer.xr`, `VRButton`); the ride advances on `performance.now()` inside the animation loop | the desktop fallback frame at whatever time the screenshot landed | the `RollerCoaster` geometries are one addon row (Absent) |
| `webgpu_xr_shadows` | N.A. | needs a session (`renderer.xr`, `VRButton`); the controllers cast the shadows | the desktop fallback frame | shadow maps are graded by the `webgpu_shadowmap*` pages |
| `webgpu_tsl_editor` | N.A. | a Monaco editor page: the output is the DOM editor and its compiled-shader text, not a renderer frame; three excepts it from its own e2e | not graded by three | the TSL transpiler addon has no row yet; the WGSL text itself is what the port's dump gates compare |
| `webgpu_tsl_transpiler` | N.A. | a Monaco editor page: GLSL in, TSL out, no renderer frame; three excepts it | not graded by three | the transpiler addon has no row yet |
| `webgpu_tsl_graph` | N.A. | an `Inspector` TSL-graph panel (`three/addons/inspector`) over a glTF scene, with the panel in the viewport; three excepts it | not graded by three | the scene itself is the ordinary glTF + HDR path the graded loader pages cover; the inspector is DOM |
| `webgpu_sandbox` | gradeable | #293 lists it among the tooling UIs, but it is a plain scene: a `MeshBasicNodeMaterial` box with a UV texture mixed with `checker()` on a `time`-scrolled UV, a sphere displaced by a texture, a `DataTexture` plane, a KTX2 plane with `oscSine()` emissive and alpha test, a random point cloud and a vertex-coloured line; three grades it, and every ingredient is ported and graded elsewhere | the scene at the harness's frozen time | — (graded on Metal, TRS5: 51 of 100000, three's own 51; its points start five draws into the harness's seeded `Math.random`, after `new Inspector()`'s) |
| `webgpu_test_memory` | N.A. | a leak test: every frame creates, renders and disposes random spheres and lights, and the point is `renderer.info.memory` after N frames, not any one frame | one frame of random spheres | the `Renderer` row's `info` counters |
| `webgpu_performance` | N.A. | a frame-time benchmark of `compileAsync` over many materials; the frame is a normal scene but what the page measures is wall-clock | the scene after compilation | `compileAsync` belongs to the `Renderer` row; the materials are graded elsewhere |
| `webgpu_performance_renderbundle` | N.A. | a benchmark of `BundleGroup` render bundles against plain draws over thousands of random meshes, measured in ms per frame; the frame is the same either way, so a diff would verify the random scene, not the bundle | the random mesh cloud, in one of the two modes | the `BundleGroup` row (Absent) |
| `webgpu_compile_async` | N.A. | a wall-clock comparison of `compileAsync` against synchronous compilation, written to the DOM on a `setTimeout`; the frame is a plain scene | the scene after compilation | `compileAsync` belongs to the `Renderer` row |
| `webgpu_video_frame` | N.A. | its frame is WebCodecs' output handed to a `VideoFrameTexture` while the page decodes the whole of `sintel.mp4` as fast as the decoder runs, then removes the plane once the decoder has flushed, so under three's harness the graded frame is the emptied canvas | black: the page after its flush | locally graded on Metal since TRS50 with three's decoder held at 3 s (`video_frame_held`, the column under these tables); `VideoFrameTexture` is Partial on that; the decoder is `three_rs::video` (AVFoundation on macOS) |
| `webgpu_materials_video` | gradeable | a `<video>` (the Sintel trailer, `textures/sintel.ogv` / `.mp4`) as a `VideoTexture` on 200 Phong boxes; three's own e2e excepts the page (`puppeteer.js`: "Video hangs the CI?"); the injection holds the element where the page's `play` handler seeks it, `currentTime = 3`, and three's grader waits for that frame (`_videosReady`). N.A. until TRS50 for want of a decoder; the port now decodes `sintel.mp4`, the file Chrome plays too, with the Mac's own (`three_rs::video`, AVFoundation) | the trailer at 3 s on the box wall; three's own frame matches it (0) on the M2 Max | — (graded on Metal, TRS50: 0 of 100000, three's own 0; macOS only, where the decoder is) |
| `webgpu_video_panorama` | gradeable | a playing `<video>` on the inside of a sphere; the injection holds it at its first frame (`playbackRate = 0`, paused once `play()` settles) and three's grader waits for that frame. N.A. until TRS50 for want of a decoder; Chrome plays the page's `pano.webm` (VP8), which AVFoundation cannot read, and the port decodes its `pano.mp4` (H.264), the same footage | the panorama's first frame; three's own frame matches it (0) on the M2 Max | — (graded on Metal, TRS50: 40 of 100000, three's own 0, from the `.mp4`; macOS only) |
| `webgpu_multiple_canvas` | N.A. | one renderer drawing into a scrolled list of `<canvas>` elements through `CanvasTarget` and `renderer.setCanvasTarget()`; the output is DOM layout, and each canvas is a separate swap chain | the list of per-canvas views at their page positions | the `CanvasTarget` row (Partial: private) |
| `webgpu_multiple_elements` | N.A. | one page-sized renderer with `setScissor`/`setViewport` per `<div>` from `getBoundingClientRect`; the output is DOM layout | the scrolled list of per-element views | `setScissor`/`setViewport` are exercised by `webgpu_camera` (ignored, below) |
| `webgpu_compute_audio` | N.A. | needs an `AudioContext` and a decoded sound buffer; the compute shader processes samples and the frame is a waveform of them; three excepts it from its own e2e | not graded by three | compute storage rows; the `webgpu_compute_*` pages grade the compute path |

Ported, `#[ignore]`d for the reference grade and in no column: 1 page is ignored, in the table below. `webgpu_storage_buffer` (since TRS41): its frame holds a race three's page runs, which no grade can hold the port to. `webgpu_loader_materialx`, ignored in TRS47 and TRS48 (99 of 100000 against three's reference, 101 against three's own frame, on two transmissive balls), is graded since TRS49 (0 of 100000), and its row is in git history (605ad781, `docs/parity.md`). The one page here from TRS33 to TRS38, `webgpu_loader_texture_ktx2` (TRS32), whose frame waited for a grade that can carry the page's DOM, is locally graded on its canvas alone since TRS39 (dk's call, 2026-12-17; "Locally graded on Metal", below), and its row is in git history (99e6176, `docs/parity.md`). Until TRS33 this table held the 18 pages three fails on the grading machine, each with three's own score against its reference, the port's score and the port's frame against three's own frame (`tools/dump-webgpu.mjs`' `actual_full.png`, pixels over 2 of 255), and proposed a reference that is three's own frame on the grading GPU ("local frame") for 15 of them, never a looser threshold. TRS31 built that grade and TRS33 moved all 18 into it; `webgpu_postprocessing_retro`, kept ignored there for its JPEG decoder (4243 pixels over 2 of 255, max 49), is 0 of 100000 by three's `compare()` at threshold 0.1. Those 18 rows are in git history (25b1a8d, `docs/parity.md`).

| page | three vs its reference | port vs reference | port vs three's local frame | failure mode | proposed resolution |
|---|---|---|---|---|---|
| `webgpu_storage_buffer` | 709 (Metal) | 864 (Metal) | 155 of 100000 by three's `compare()` (Metal, TRS41; 250 at any RGB difference); the one visible difference is the last bar of the WebGPU half's green band | the invert kernel's `workgroupBarrier()` drops its bounds check, so 32 invocations past the 32-element buffers write out of range; Chrome's Tint clamps those writes onto the last element, where they race invocation 31's: the reference has the bright bar in all four bands, three's frame on the M2 Max in the green band only, and wgpu on Metal drops the writes (the port's bar is always dark) | none that grades the page honestly: the bar is a race in three's page; the bar is the page's only visible difference from three's frame |

**The local frame on Metal (report only; TRS2, dk 2026-12-11).** The 18 pages then ignored again, on the M2 Max, in one run: three's own frame through three's runner (`rung0/grader-flags-metal.patch`, which keeps each page's `-actual.jpg`), then the port's frame through its `#[ignore]`d rung with `THREE_RS_LOCAL_FRAMES` set (`docs/grader.md`, "The local frame"). The last column is the port's frame against three's, by three's own `compare()` at threshold 0.1 and limit 0.1%, the same comparator, threshold and limit as the grade. It is a second column and nothing more: none of these pages counts as graded, and each stays `#[ignore]`d until three's own frame passes its reference on the machine that grades it. Three fails all 18 on Metal too, and the port's count against the reference is within three pixels of three's on every one. TRS33 made this column a grade: the table below.

| page | three vs its reference (Metal) | port vs reference (Metal) | port vs three's frame (Metal, report only) |
|---|---|---|---|
| `webgpu_camera` | 1412 | 1412 | 0 of 100000 (pass) |
| `webgpu_instance_path` | 308 | 308 | 0 of 100000 (pass) |
| `webgpu_lights_custom` | 416 | 416 | 0 of 100000 (pass) |
| `webgpu_materials_alphahash` | 3613 | 3613 | 0 of 100000 (pass) |
| `webgpu_materials_arrays` | 245 | 245 | 0 of 100000 (pass) |
| `webgpu_multisampled_renderbuffers` | 5340 | 5340 | 0 of 100000 (pass) |
| `webgpu_postprocessing` | 1031 | 1031 | 0 of 100000 (pass) |
| `webgpu_postprocessing_afterimage` | 523 | 523 | 0 of 100000 (pass) |
| `webgpu_postprocessing_pixel` | 222 | 222 | 0 of 100000 (pass) |
| `webgpu_postprocessing_retro` | 1481 | 1481 | 0 of 100000 (pass) |
| `webgpu_postprocessing_smaa` | 258 | 258 | 0 of 100000 (pass) |
| `webgpu_postprocessing_ssgi` | 21314 | 21312 | 0 of 100000 (pass) |
| `webgpu_postprocessing_ssr_denoise` | 2622 | 2623 | 0 of 100000 (pass) |
| `webgpu_postprocessing_traa` | 4222 | 4220 | 0 of 100000 (pass) |
| `webgpu_refraction` | 253 | 256 | 12 of 100000 (pass) |
| `webgpu_textures_anisotropy` | 9243 | 9243 | 0 of 100000 (pass) |
| `webgpu_upscaling_fsr1` | 722 | 719 | 0 of 100000 (pass) |
| `webgpu_upscaling_taau` | 563 | 564 | 0 of 100000 (pass) |
| `webgpu_loader_texture_ktx2` (TRS32, not one of TRS2's 18) | 651 | 3676 | 4040 of 100000 (fail), every one of them the page's DOM: three's own canvas against three's own frame is the same 4040, and the port's canvas against three's canvas is 0 (graded on the canvas alone since TRS39, below) |

### Locally graded on Metal

TRS31, dk 2026-12-16. A rung that passes or fails, unlike the report-only column above: for a page whose reference three's own frame misses on the Mac, the port's frame against three's own frame from the same run, by three's `compare()` at threshold 0.1 and limit 0.1% (`node tools/metal-parity.mjs --local <page>`; the rule is `docs/grader.md`, "Locally graded on Metal"). It passes only where three's own frame fails its reference. These pages are not counted: not in the headline, not in the graded count above, and a row whose only check is one of them is Partial. `tests/local_frame_column.rs` holds this table, the README's and the `local_rung!`s in `tests/e2e/main.rs` to one list. A row whose third cell opens with **canvas only** is the canvas-only variant (TRS39, dk 2026-12-17; `docs/grader.md`, "Locally graded on Metal, canvas only"): a page whose full frame differs from three's only by the page's DOM text, held to three's WebGPU canvas alone (the page's other elements hidden by `visibility`) by the same comparator, threshold 0.1 and limit, and only where three misses its reference and the port misses three's full frame; the same test holds the label to the `local_rung!( page, canvas_only )`s. A row whose third cell names `video_frame_held` is the video-frame-held variant (TRS50; `docs/grader.md`, "Locally graded on Metal, video frame held"): three's frame taken with the page's WebCodecs decoder held at a fixed time of the stream (`tools/dump-webgpu.mjs --video-frame-at`), where unheld the page decodes the whole clip and empties its canvas before the grader draws; the same test holds the label to the `local_rung!( page, video_frame_held )`s.

| page | three vs its reference (Metal) | port vs three's frame (Metal) |
|---|---|---|
| `webgpu_hdr` | 1089 of 100000 (all of it the text of the page's DOM warning box for a display without HDR); 11200 with the page's HDR query answered, the box gone | 0 of 100000 (pass) |
| `webgpu_camera` | 1412 of 100000 | 0 of 100000 (pass) |
| `webgpu_instance_path` | 308 of 100000 | 0 of 100000 (pass) |
| `webgpu_lights_custom` | 416 of 100000 | 0 of 100000 (pass) |
| `webgpu_materials_alphahash` | 3613 of 100000 | 0 of 100000 (pass) |
| `webgpu_materials_arrays` | 245 of 100000 | 0 of 100000 (pass) |
| `webgpu_multisampled_renderbuffers` | 5340 of 100000 | 0 of 100000 (pass) |
| `webgpu_postprocessing` | 1031 of 100000 | 0 of 100000 (pass) |
| `webgpu_postprocessing_afterimage` | 523 of 100000 | 0 of 100000 (pass) |
| `webgpu_postprocessing_pixel` | 222 of 100000 | 0 of 100000 (pass) |
| `webgpu_postprocessing_retro` | 1481 of 100000 | 0 of 100000 (pass) |
| `webgpu_postprocessing_smaa` | 258 of 100000 | 0 of 100000 (pass) |
| `webgpu_postprocessing_ssgi` | 21314 of 100000; on three's e2e exception list | 0 of 100000 (pass) |
| `webgpu_postprocessing_ssr_denoise` | 2622 of 100000; on three's e2e exception list | 0 of 100000 (pass) |
| `webgpu_postprocessing_traa` | 4222 of 100000; on three's e2e exception list | 0 of 100000 (pass) |
| `webgpu_refraction` | 253 of 100000 | 12 of 100000 (pass) |
| `webgpu_textures_anisotropy` | 9243 of 100000 | 0 of 100000 (pass) |
| `webgpu_upscaling_fsr1` | 722 of 100000 | 0 of 100000 (pass) |
| `webgpu_upscaling_taau` | 563 of 100000 | 0 of 100000 (pass) |
| `webgpu_shadertoy` | 5833 of 100000 (blots across the water, where its hashed value noise, `fract( sin( x ) * 10000 )`, comes out otherwise than on the reference GPU) | 0 of 100000 (pass) |
| `webgpu_materials_matcap` | 126 of 100000 (the port's frame misses the reference by the same 126) | 0 of 100000 (pass) |
| `webgpu_compute_particles` | 464 of 100000 (the port's frame misses the reference by the same 464) | 0 of 100000 (pass; 0 at any RGB difference) |
| `webgpu_lights_rectarealight` | 129 of 100000 (the port's frame misses the reference by the same 129) | 0 of 100000 (pass; one pixel off by any RGB step) |
| `webgpu_lights_projector` | 106 of 100000 (the port's frame misses the reference by the same 106) | 0 of 100000 (pass) |
| `webgpu_tsl_compute_attractors_particles` | 2093 of 100000 (the port's frame misses the reference by the same 2093) | 0 of 100000 (pass; 3 at any RGB difference) |
| `webgpu_volume_lighting` | 1328 of 100000 with three's frame waiting for its Bayer texture (TRS37; 460 at three's own first-frame timing, which marches from offset 0) | 0 of 100000 (pass) |
| `webgpu_volume_lighting_rectarea` | 910 of 100000 (three's frame waits for its Bayer texture, TRS37; the port's frame misses the reference by the same 910) | 0 of 100000 (pass) |
| `webgpu_volume_lighting_traa` | 1184 of 100000 (three's frame waits for `colors.png`, TRS37; the port's frame misses the reference by 1188) | 0 of 100000 (pass) |
| `webgpu_instancing_morph` | 2350 of 100000 (the port's frame misses the reference by the same 2350) | 0 of 100000 (pass; 0 at any RGB difference) |
| `webgpu_skinning_instancing_individual` | 177 of 100000 (the port's frame misses the reference by the same 177) | 1 of 100000 (pass; 364 at any RGB difference; 0 and 20 at the round's first run) |
| `webgpu_loader_texture_ktx2` | 651 of 100000 (three's frame carries the page's DOM: ten headings, descriptions and sixteen file labels over the canvas) | **canvas only**: 0 of 100000 against three's canvas alone, the page's other elements hidden by `visibility` (pass; 0 at any RGB difference); 4040 of 100000 against three's full frame, every pixel of it the DOM (TRS39) |
| `webgpu_custom_fog` | 202 of 100000 (the port's frame misses the reference by the same 202) | 0 of 100000 (pass) |
| `webgpu_materials_envmaps_bpcem` | 2698 of 100000 | 36 of 100000 (pass) |
| `webgpu_compute_birds` | 508 of 100000 (the port's frame misses the reference by the same 508) | 0 of 100000 (pass; 0 at any RGB difference) |
| `webgpu_materialx_noise` | 154 of 100000 (the port's frame misses the reference by the same 154) | 0 of 100000 (pass; 5 at any RGB difference) |
| `webgpu_tsl_vfx_linkedparticles` | 25246 of 100000 (the port's frame misses the reference by the same 25246) | 0 of 100000 (pass; 0 at any RGB difference; the graded frame is the lit shell alone, TRS42) |
| `webgpu_lights_pointlights` | 208 of 100000 (the port's frame misses the reference by the same 208) | 0 of 100000 (pass; 0 at any RGB difference) |
| `webgpu_compute_texture_pingpong` | 10693 of 100000 (the port's frame misses the reference by the same 10693) | 0 of 100000 (pass; 0 at any RGB difference) |
| `webgpu_compute_sort_bitonic` | 16758 of 100000 with three's timers held (three's reference is a later step; with them running, three's frame is whichever step the browser reached, TRS44) | 0 of 100000 (pass; 0 at any RGB difference; three's frame taken with the page's timers held, `held_timers`) |
| `webgpu_rendertarget_2d-array_3d` | 9387 of 100000 with three's timers held (three's frame carries the page's DOM: its title and four view captions over the canvas; its reference is a later state of the copy loop) | **canvas only**: 0 of 100000 against three's canvas alone, taken with the page's timers held, `held_timers` (pass; 0 at any RGB difference); 1281 of 100000 against three's full frame, every pixel of it the DOM (TRS44) |
| `webgpu_compute_reduce` | 1609 of 100000 (three's frame carries the page's DOM: the subgroup explanation panel over the canvas's lower half, its digits drawn by `Math.random()`) | **canvas only**: 0 of 100000 against three's canvas alone, the page's other elements hidden by `visibility` (pass; 0 at any RGB difference); 34855 of 100000 against three's full frame, the DOM panel (TRS45) |
| `webgpu_video_frame` | 24386 of 100000 with three's decoder held at 3 s (unheld, three's frame is its emptied canvas: every frame decoded, the plane removed, black, as its reference is; held, the plane shows the trailer at 3 s, TRS50) | 0 of 100000 (pass; 21941 at any RGB difference, Chrome's H.264 decode and colour conversion against AVFoundation's; three's frame taken with the page's decoder held, `video_frame_held`) |

### WebGL pages graded on Metal

TRS46, 2026-12-18. A rung that passes or fails, for a `webgl_*` page three.js has no WebGPU version of, whose reference three took from `WebGLRenderer`. The page is graded only where three's own WebGL frame on the M2 Max (Chrome, ANGLE Metal) passes that reference: `rung0/METAL-WEBGL.md` holds one calibration row per page (`node tools/metal-parity.mjs --webgl --calibrate <pages>`; 36 of the 47 `webgl_loader_*` pages pass, 10 fail and 1 reports errors), and the rung refuses a page without a passing row. The port's first frame is then held to three's reference by three's `compare()` at threshold 0.1 and limit 0.1%, the grade every page has (`node tools/metal-parity.mjs --webgl <page>`; `docs/grader.md`, "WebGL pages graded on Metal"). These pages are never counted: not in the headline, not in the graded count above, and a row whose only check is one of them is Partial. `tests/webgl_column.rs` holds this table, the README's and the `webgl_rung!`s in `tests/e2e/main.rs` to one list. All four pages pass (three since TRS48, `webgl_loader_gltf_instancing` since TRS58), drawn under WebGL's raster convention (`Renderer::set_webgl_raster`: the frame buffer target is drawn upside down, as ANGLE draws a WebGL canvas on Metal, so an edge through a row of pixel centres covers the row WebGL covers, and the output pass reads it back at `( x, 1 - y )`; `tests/renderer_webgl_raster.rs`) and with WebGL's output (`Renderer::set_webgl_output`: every sample tone mapped and encoded into an 8-bit multisampled target before the resolve, as `WebGLRenderer` does by default; `tests/renderer_webgl_output.rs`). `webgl_loader_gltf_animation_pointer` (three's frame 0 of 100000) is not ported: its model is fetched from Needle's CDN and carries no licence the port can ship it under; its KHR_animation_pointer and KHR_node_visibility tracks are held by `tests/gltf_animation_pointer.rs` against three's own loader and Needle's MIT plugin instead.

| page | three's WebGL frame vs its reference (Metal) | port vs the reference (Metal) |
|---|---|---|
| `webgl_loader_texture_hdr` | 0 of 100000 (drawn after three's five-second render timeout: the page renders once, from its loader) | 0 of 100000 (passes), 0 off three's WebGL frame by any RGB step, under WebGL's raster convention (`Renderer::set_webgl_raster`, TRS48). TRS46's 145 were the plane's top and bottom rows alone, a pixel-centre tie that WebGL on Metal gives to the bottom row and WebGPU to the top |
| `webgl_loader_texture_exr` | 0 of 100000 (drawn after three's five-second render timeout: the page renders once, from its loader) | 0 of 100000 (passes), 0 off three's WebGL frame by any RGB step (TRS48): the same probe as a PIZ-compressed OpenEXR, read by `ExrLoader` byte for byte as three's loader reads it |
| `webgl_loader_texture_ultrahdr` | 3 of 100000 (in its animation loop, on the settled frame) | 6 of 100000 (passes; 27 until TRS58's WebGL output), 0 off three's WebGL frame at three's threshold (TRS48): a mirror torus knot under the UltraHDR sky, its environment PMREM-filtered and its background drawn through a cube, as `WebGLRenderer` draws an equirectangular background |
| `webgl_loader_gltf_instancing` | 0 of 100000 (drawn after three's five-second render timeout: the page renders on load and then only when the view is dragged) | 3 of 100000 (passes, TRS58; 584 at TRS48, 968 before WebGL's raster), 1 off three's WebGL frame at three's threshold: drawn with WebGL's output (`Renderer::set_webgl_output`: each sample tone mapped before the resolve, as `WebGLRenderer` does; three's own `WebGPURenderer` tone maps after it and is 591 off the reference, 509 off three's WebGL frame), and the instanced helmets keep the `normalScale` three's loader flips twice |

## math

29 rows: 27 Present, 2 Partial, 0 Absent, 0 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `QuaternionLinearInterpolant` | Present | QuaternionLinearInterpolant alias (src/math/interpolants/quaternion_linear.rs:11) | tests/math_interpolants.rs |  |
| `LinearInterpolant` | Present | LinearInterpolant alias (src/math/interpolants/linear.rs:10) | tests/math_interpolants.rs |  |
| `DiscreteInterpolant` | Present | DiscreteInterpolant alias (src/math/interpolants/discrete.rs:11) | tests/math_interpolants.rs |  |
| `CubicInterpolant` | Present | CubicInterpolant alias (src/math/interpolants/cubic.rs:38) | tests/math_interpolants.rs |  |
| `BezierInterpolant` | Present | BezierInterpolant alias, bezier_interpolant (src/math/interpolants/bezier.rs:23) | tests/animation_keyframe_track.rs, tests/animation_animation_mixer.rs | from erkamyaman/three-rs abf96e7 (TRS13): per-component time handles and three's Newton solve; the Bézier settings' tangents as `BezierHandles` |
| `Interpolant` | Present | Interpolant<I> (src/math/interpolant.rs:110) | tests/math_interpolant.rs |  |
| `Triangle` | Present | Triangle (src/math/triangle.rs:10) | tests/math_triangle.rs |  |
| `MathUtils` | Partial | math_utils fns (src/math/math_utils.rs:16), seeded_random (src/math/math_utils.rs:30) | tests/math_math_utils.rs; seededRandom: tests/addons_tree_generator.rs (201 calls against three's), webgpu_custom_fog_scattering (graded on Metal, TRS5) | no generateUUID/randInt/randFloat/randFloatSpread/setQuaternionFromProperEuler/normalize/denormalize |
| `Spherical` | Present | Spherical (src/math/spherical.rs:8) | tests/math_spherical.rs |  |
| `Cylindrical` | Present | Cylindrical (src/math/cylindrical.rs:7) | tests/math_cylindrical.rs |  |
| `Plane` | Present | Plane (src/math/plane.rs:9) | tests/math_plane.rs |  |
| `Frustum` | Present | Frustum (src/math/frustum.rs:9) | tests/math_frustum.rs |  |
| `FrustumArray` | Partial | crate-private ProjectCamera.sub_frustums (src/renderer/render_list.rs:152) | webgpu_camera_array | behaviour inlined in culling; no public type |
| `Sphere` | Present | Sphere (src/math/sphere.rs:9) | tests/math_sphere.rs |  |
| `Ray` | Present | Ray (src/math/ray.rs:8) | tests/math_ray.rs |  |
| `Matrix4` | Present | Matrix4 (src/math/matrix4.rs:24) | tests/math_matrix4.rs |  |
| `Matrix3` | Present | Matrix3 (src/math/matrix3.rs:9) | tests/math_matrix3.rs |  |
| `Matrix2` | Present | Matrix2 (src/math/matrix2.rs:11) | tests/math_matrix2.rs |  |
| `Box3` | Present | Box3 (src/math/box3.rs:11) | tests/math_box3.rs |  |
| `Box2` | Present | Box2 (src/math/box2.rs:8) | tests/math_box2.rs |  |
| `Line3` | Present | Line3 (src/math/line3.rs:9) | tests/math_line3.rs |  |
| `Euler` | Present | Euler (src/math/euler.rs:38) | tests/math_euler.rs |  |
| `Vector4` | Present | Vector4 (src/math/vector4.rs:11) | tests/math_vector4.rs |  |
| `Vector3` | Present | Vector3 (src/math/vector3.rs:13) | tests/math_vector3.rs |  |
| `Vector2` | Present | Vector2 (src/math/vector2.rs:10) | tests/math_vector2.rs |  |
| `Quaternion` | Present | Quaternion (src/math/quaternion.rs:10) | tests/math_quaternion.rs |  |
| `Color` | Present | Color (src/math/color.rs:29) | tests/math_color.rs |  |
| `ColorManagement` | Present | ColorManagement (src/math/color_management.rs:90) | tests/math_color_management.rs |  |
| `SphericalHarmonics3` | Present | SphericalHarmonics3 (src/math/spherical_harmonics3.rs:7) | tests/math_spherical_harmonics3.rs |  |

## core

29 rows: 11 Present, 9 Partial, 6 Absent, 3 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `Float32BufferAttribute` | Present | BufferAttribute::new, f32 storage (src/core/buffer_geometry.rs:136) | tests/core_buffer_attribute.rs | BufferAttribute is the Float32 case |
| `Float16BufferAttribute` | Absent | — | — | f32 storage only; no half-float attribute; comment only: tests/core_buffer_attribute.rs:7 |
| `Uint32BufferAttribute` | Partial | BufferAttribute::new_integer (src/core/buffer_geometry.rs:162) | no test | values held as f32, uploaded as u32; no typed array |
| `Int32BufferAttribute` | Partial | BufferAttribute::new (src/core/buffer_geometry.rs:136) | no test | no signed-int upload; values widened to f32 |
| `Uint16BufferAttribute` | Partial | BufferAttribute::new_integer (src/core/buffer_geometry.rs:162) | gltf skinIndex | values held as f32, uploaded as u32; no typed array/normalized |
| `Int16BufferAttribute` | Partial | BufferAttribute::new (src/core/buffer_geometry.rs:136) | no test | no signed-int/normalized storage; values widened to f32 |
| `Uint8ClampedBufferAttribute` | Absent | — | — | no clamped/normalized u8 attribute; comment only: tests/core_buffer_attribute.rs:7 |
| `Uint8BufferAttribute` | Partial | BufferAttribute::new_integer (src/core/buffer_geometry.rs:162) | no test | values held as f32, uploaded as u32; no normalized |
| `Int8BufferAttribute` | Partial | BufferAttribute::new (src/core/buffer_geometry.rs:136) | no test | no signed-int/normalized storage; values widened to f32 |
| `BufferAttribute` | Present | BufferAttribute (src/core/buffer_geometry.rs:102) | tests/core_buffer_attribute.rs | no usage/normalized/typed arrays |
| `RenderTarget` | Present | RenderTarget (src/renderer/render_target.rs:122) | webgpu_rtt, webgpu_multiple_rendertargets; tests/renderer_layered_targets.rs (`depth` layers, each drawn by `setRenderTarget( target, layer )`, TRS44) | `depth` > 1 is the array target three's `RenderTarget( w, h, { depth } )` makes (`new_with_depth`), colour only |
| `RenderTarget3D` | Partial | RenderTarget::new_3d (src/renderer/render_target.rs), Renderer::set_render_target_face | tests/renderer_layered_targets.rs (every slice of a 3D target filled by its own pass and read back through `texture3D`, TRS44) | colour only, as three's (no depth buffer, one sample); no `RenderTarget3D` type: a `RenderTarget` whose texture is a render-target `Data3DTexture` (`texture_3d()`); `LightProbeGrid`'s atlas is one, drawn by its bake's repack pass a row of slices at a time (TRS47; tests/addons_light_probe_grid_gpu.rs, webgpu_lightprobes); in the browser, where wgpu 30 drops `depthSlice`, a pass into a slice draws through a 2D texture copied in and back out (`src/renderer/slices.rs`, held to the direct bake slice for slice on native; retired with wgpu 31) |
| `Uniform` | N.A. | — | — | WebGL-only; TSL uniform() (src/nodes/tsl.rs:438) is the node counterpart |
| `UniformsGroup` | N.A. | — | — | WebGL-only |
| `InstancedBufferGeometry` | Present | BufferGeometry.instance_count (src/core/buffer_geometry.rs:532) | webgpu_struct_drawindirect, tests/nodes_instanced_attributes.rs | a field on BufferGeometry, not a type |
| `BufferGeometry` | Present | BufferGeometry (src/core/buffer_geometry.rs:504) | tests/core_buffer_geometry.rs (`computeTangents` against three's own under node over a sphere and a torus knot, TRS47) | `computeTangents` (TRS47); `webgpu_loader_materialx` gives `ShaderBall.glb` the page's `computeMikkTSpaceTangents` since TRS49 (`BufferGeometryUtils`) |
| `InterleavedBufferAttribute` | Absent | — | — | geometry has no interleaved attributes; comment only: src/objects/sprite.rs:24, src/nodes/lines.rs:7 |
| `InstancedInterleavedBuffer` | Partial | nodes::node::InstanceBuffer item_size stride (src/nodes/node.rs:854) | tests/nodes_instanced_attributes.rs, webgpu_lines_fat | node-level only (instance matrix, Line2); no geometry-level type |
| `InterleavedBuffer` | Absent | — | — | geometry has no interleaved buffers; comment only: src/objects/sprite.rs:24 |
| `InstancedBufferAttribute` | Present | BufferAttribute::new_instanced (src/core/buffer_geometry.rs:149) + objects::InstancedBufferAttribute (src/objects/instanced_mesh.rs:17) | webgpu_struct_drawindirect, webgpu_instance_mesh |  |
| `GLBufferAttribute` | N.A. | — | — | WebGL-only |
| `Object3D` | Present | Object3D (src/core/object3d.rs:30) + scene-graph ObjectRef (src/core/object_ref.rs:28) | tests/core_object3d.rs; tests/core_object3d_rotation_sync.rs (three's class under node via tools/object3d_rotation_reference.mjs, 10 scripts, 1e-9, TRS56) | toJSON/clone/copy QUnit cases skipped; `rotation` and `quaternion` are plain fields, kept in step by three's `onChange` callbacks run late (`sync_rotation_and_quaternion`, at `updateMatrix()` / `updateMatrixWorld()` and in the methods that read them; the quaternion wins if both were written since, TRS56) |
| `Raycaster` | Present | Raycaster (src/core/raycaster.rs:179) | tests/core_raycaster.rs; webgpu_lines_fat_raycasting | no reversed-depth cases |
| `Layers` | Present | Layers (src/core/layers.rs:12) | tests/core_layers.rs; webgpu_layers |  |
| `EventDispatcher` | Partial | typed per dispatcher: SceneEvent + ObjectRef::add_event_listener (src/core/events.rs) | tests/core_event_dispatcher.rs, tests/core_object3d.rs | no string-keyed dispatcher by design (docs/api.md decision 12); the mixer's `loop`/`finished` are a drained `MixerEvent` queue (#326); the controls' `change` is not dispatched (#153) |
| `Clock` | Absent | — | — | deprecated r183; Timer ported instead |
| `Timer` | Present | Timer (src/core/timer.rs:26) | webgpu_shadowmap, webgpu_deferred, webgpu_loader_gltf | no connect()/page-visibility (DOM) |
| `RendererUtils` | Absent | — | — | state save/restore inlined privately; no public API; comment only: src/nodes/display/bloom.rs:468, src/nodes/display/rtt.rs:221 |
| `TSL` | Present | nodes::tsl module (src/nodes/tsl.rs:1) | webgpu_tsl_* graded examples | coverage per node rows |

## geometries

21 rows: 21 Present, 0 Partial, 0 Absent, 0 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `BoxGeometry` | Present | box_geometry (src/geometries/box_geometry.rs:31) | tests/geometry/batch1.rs (samples from three) |  |
| `CapsuleGeometry` | Present | capsule_geometry (src/geometries/capsule.rs:7) | tests/geometry/batch1.rs |  |
| `CircleGeometry` | Present | circle_geometry (src/geometries/circle.rs:8) | tests/geometry/batch1.rs |  |
| `ConeGeometry` | Present | cone_geometry (src/geometries/cone.rs:8) | tests/geometry/batch1.rs |  |
| `CylinderGeometry` | Present | cylinder_geometry (src/geometries/cylinder.rs:8) | tests/geometry/batch1.rs |  |
| `DodecahedronGeometry` | Present | dodecahedron_geometry (src/geometries/polyhedron.rs:335) | tests/geometry/batch1.rs |  |
| `EdgesGeometry` | Present | edges_geometry (src/geometries/edges.rs:57) | tests/geometries_edges_oracle.rs (three's own `EdgesGeometry` under node over ten sources, indexed and not, a sphere at two thresholds, a degenerate triangle, folds either side of the threshold and a fin of three triangles on one edge, whose third never adds the edge again: every segment in order, bit for bit; `tools/edges_geometry_reference.mjs`); unit tests in src/geometries/edges.rs | a function returning the `BufferGeometry`, as the port's other geometries are; the vertex hash is three's `Math.round( v * 1e4 )`, half up, keyed as integers rather than the strings three builds (TRS29) |
| `ExtrudeGeometry` | Present | extrude_geometry (src/geometries/extrude.rs:176) | tests/geometries_shape_oracle.rs | raw rs_symbol pointed at addons TextGeometry |
| `IcosahedronGeometry` | Present | icosahedron_geometry (src/geometries/polyhedron.rs:288) | tests/geometry/batch1.rs |  |
| `LatheGeometry` | Present | lathe_geometry (src/geometries/lathe.rs:16) | tests/geometry/batch1.rs |  |
| `OctahedronGeometry` | Present | octahedron_geometry (src/geometries/polyhedron.rs:308) | tests/geometry/batch1.rs |  |
| `PlaneGeometry` | Present | plane_geometry (src/geometries/plane.rs:6) | tests/geometry/batch1.rs |  |
| `PolyhedronGeometry` | Present | polyhedron_geometry (src/geometries/polyhedron.rs:9) | tests/geometry/batch2.rs |  |
| `RingGeometry` | Present | ring_geometry (src/geometries/ring.rs:8) | tests/geometry/batch1.rs |  |
| `ShapeGeometry` | Present | shape_geometry (src/geometries/shape.rs:20) | tests/geometries_shape_oracle.rs |  |
| `SphereGeometry` | Present | sphere_geometry (src/geometries/sphere.rs:8) | tests/geometry/batch0.rs |  |
| `TetrahedronGeometry` | Present | tetrahedron_geometry (src/geometries/polyhedron.rs:324) | tests/geometry/batch1.rs |  |
| `TorusGeometry` | Present | torus_geometry (src/geometries/torus.rs:8) | tests/geometry/batch1.rs |  |
| `TorusKnotGeometry` | Present | torus_knot_geometry (src/geometries/torus_knot.rs:7) | tests/geometry/batch0.rs |  |
| `TubeGeometry` | Present | tube_geometry (src/geometries/tube.rs:22) | tests/geometries_shape_oracle.rs |  |
| `WireframeGeometry` | Present | wireframe_geometry (src/geometries/wireframe.rs:21) | unit tests in src/geometries/wireframe.rs (a detail-1 icosahedron's 120 edges, a box's 12 edges and 6 diagonals, the first edge); webgpu_lines_fat_wireframe (graded on Metal, TRS8) | a function returning the `BufferGeometry`, as the port's other geometries are; `isUniqueEdge` keys an edge by its endpoints' bits with -0 as 0, the strings three builds (TRS8) |

## extras

21 rows: 17 Present, 0 Partial, 2 Absent, 2 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `ArcCurve` | Present | EllipseCurve::arc (src/extras/ellipse_curve.rs:78) | tests/extras_curves.rs | constructor on EllipseCurve, not a type |
| `CatmullRomCurve3` | Present | CatmullRomCurve3 (src/extras/catmull_rom_curve3.rs:99) | tests/extras_catmull_rom_curve3.rs |  |
| `CubicBezierCurve` | Present | CubicBezierCurve (src/extras/bezier_curves.rs:82) | tests/extras_curves.rs |  |
| `CubicBezierCurve3` | Present | CubicBezierCurve3 alias (src/extras/bezier_curves.rs:94) | tests/extras_curves.rs |  |
| `EllipseCurve` | Present | EllipseCurve (src/extras/ellipse_curve.rs:12) | tests/extras_curves.rs |  |
| `LineCurve` | Present | LineCurve (src/extras/line_curve.rs:10) | tests/extras_curves.rs |  |
| `LineCurve3` | Present | LineCurve3 alias (src/extras/line_curve.rs:18) | tests/extras_curves.rs |  |
| `QuadraticBezierCurve` | Present | QuadraticBezierCurve (src/extras/bezier_curves.rs:47) | tests/extras_curves.rs |  |
| `QuadraticBezierCurve3` | Present | QuadraticBezierCurve3 alias (src/extras/bezier_curves.rs:57) | tests/extras_curves.rs |  |
| `SplineCurve` | Present | SplineCurve (src/extras/spline_curve.rs:10) | tests/extras_curves.rs |  |
| `Shape` | Present | Shape (src/extras/shape.rs:18) | tests/extras_core.rs, tests/geometries_shape_oracle.rs |  |
| `Path` | Present | Path (src/extras/path.rs:22) | tests/extras_core.rs |  |
| `ShapePath` | Present | ShapePath (src/extras/shape_path.rs:25) | tests/extras_core.rs |  |
| `CurvePath` | Present | CurvePath (src/extras/curve_path.rs:35) | tests/extras_core.rs |  |
| `Curve` | Present | Curve trait (src/extras/curve.rs:126) | tests/extras_curves.rs, tests/extras_core.rs |  |
| `Controls` | Absent | — | — | no shared Controls base (connect/disconnect/update); no base type; OrbitControls, FirstPersonControls, FlyControls and TransformControls (src/addons/controls/) each stand alone |
| `DataUtils` | Present | to_half_float/from_half_float (src/extras/data_utils.rs:71) | tests/hdr_loader.rs (bit-exact vs three) |  |
| `ImageUtils` | N.A. | — | — | DOM canvas |
| `ShapeUtils` | Present | area/is_clock_wise/triangulate_shape (src/extras/shape_utils.rs:8) | tests/extras_core.rs, tests/geometries_shape_oracle.rs |  |
| `TextureUtils` | Absent | — | — | contain/cover/fill/getByteLength not ported |
| `PMREMGenerator` | N.A. | — | — | WebGL-only; WebGPU PmremGenerator (src/renderer/pmrem.rs:174) is Present: tests/pmrem.rs, webgpu_pmrem_* graded |

## animation

14 rows: 13 Present, 1 Partial, 0 Absent, 0 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `VectorKeyframeTrack` | Present | KeyframeTrack::vector / TrackValueType::Vector (src/animation/keyframe_track.rs:276) | tests/animation_keyframe_track.rs |  |
| `StringKeyframeTrack` | Present | KeyframeTrack::string / TrackValueType::String (src/animation/keyframe_track.rs:269) | tests/animation_keyframe_track.rs |  |
| `QuaternionKeyframeTrack` | Present | KeyframeTrack::quaternion / TrackValueType::Quaternion (src/animation/keyframe_track.rs:253) | tests/animation_keyframe_track.rs |  |
| `NumberKeyframeTrack` | Present | KeyframeTrack::number / TrackValueType::Number (src/animation/keyframe_track.rs:243) | tests/animation_keyframe_track.rs |  |
| `ColorKeyframeTrack` | Present | KeyframeTrack::color / TrackValueType::Color (src/animation/keyframe_track.rs:233) | tests/animation_keyframe_track.rs |  |
| `BooleanKeyframeTrack` | Present | KeyframeTrack::boolean / TrackValueType::Bool (src/animation/keyframe_track.rs:227) | tests/animation_keyframe_track.rs |  |
| `PropertyMixer` | Present | PropertyMixer (src/animation/property_mixer.rs:62) | tests/animation_property_mixer.rs |  |
| `PropertyBinding` | Partial | parse_track_name (src/animation/property_binding.rs:278) + SceneResolver (src/animation/object3d_target.rs:113; `.bones[ name ]` by bone_of, :124) | tests/animation_property_binding.rs; tests/skeleton_utils.rs (`.bones[ name ]` tracks played against three's mixer under node); webgpu_skinning; webgpu_animation_retargeting_readyplayer | binds position/quaternion/scale/morphTargetInfluences, on the node or on a skeleton's bone (`.bones[ name ]`, by name or index, TRS10); no material.*, by-name morph |
| `KeyframeTrack` | Present | KeyframeTrack (src/animation/keyframe_track.rs:181) | tests/animation_keyframe_track.rs | Bezier tracks carry their handles through trim, shift, scale and optimize, and play through `BezierInterpolant` (TRS13, erkamyaman/three-rs abf96e7 and 658cc21) |
| `AnimationUtils` | Present | animation_utils module fns (src/animation/animation_utils.rs:29) | tests/animation_animation_utils.rs | no convertArray/isTypedArray (JS-only) |
| `AnimationObjectGroup` | Present | AnimationObjectGroup (src/animation/animation_object_group.rs:303) | tests/animation_animation_object_group.rs |  |
| `AnimationMixer` | Present | AnimationMixer (src/animation/animation_mixer.rs:328) | tests/animation_animation_mixer.rs; webgpu_skinning | `loop`/`finished` are a `MixerEvent` queue, `take_events()`, not listeners (#326) |
| `AnimationClip` | Present | AnimationClip (src/animation/animation_clip.rs:101) | tests/animation_animation_clip.rs |  |
| `AnimationAction` | Present | AnimationAction (src/animation/animation_action.rs:70) | tests/animation_animation_action.rs | no finished/loop events (#153) |

## cameras

6 rows: 6 Present, 0 Partial, 0 Absent, 0 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `StereoCamera` | Present | StereoCamera (src/cameras/stereo_camera.rs:37) | tests/cameras_stereo_camera.rs (eyes and projection cache vs three r187dev, tools/stereo_camera_reference.mjs), tests/stereo_frames.rs, webgpu_display_stereo | eye offset kept per camera (three's is module-scoped); not `Clone` |
| `PerspectiveCamera` | Present | PerspectiveCamera (src/cameras/perspective_camera.rs:32) | tests/cameras_perspective_camera.rs |  |
| `OrthographicCamera` | Present | OrthographicCamera (src/cameras/orthographic_camera.rs:15) | tests/cameras_orthographic_camera.rs; webgpu_compute_points |  |
| `CubeCamera` | Present | CubeCamera (src/cameras/cube_camera.rs:27) | webgpu_sky, webgpu_lightprobe_cubecamera (graded), webgpu_cubemap_dynamic (graded on Metal, TRS3); tests/renderer_cube_camera.rs, tests/pmrem_dynamic_cube.rs | renders the six faces into a CubeRenderTarget, mips via generate_cube_mipmaps; `update()` sets the texture's needsPMREMUpdate |
| `ArrayCamera` | Present | ArrayCamera (src/cameras/array_camera.rs:21) | webgpu_camera_array |  |
| `Camera` | Present | RenderCamera trait (src/cameras/mod.rs:88) | tests/cameras_perspective_camera.rs, tests/core_raycaster.rs | base is a sealed trait; no reversedDepth |

## scenes

3 rows: 3 Present, 0 Partial, 0 Absent, 0 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `FogExp2` | Present | FogExp2 (src/objects/fog.rs:62) | tests/scenes_fog_exp2.rs |  |
| `Fog` | Present | Fog (src/objects/fog.rs:20) | tests/scenes_fog.rs; webgpu_shadowmap |  |
| `Scene` | Present | Scene (src/objects/scene.rs:66) | tests/scenes_scene.rs; `overrideMaterial` takes the source's `positionNode` (TRS25): tests/renderer_override_material.rs, webgpu_compute_particles_snow (graded on Metal, 6 of 100000) |  |

## objects

14 rows: 12 Present, 0 Partial, 1 Absent, 1 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `Sprite` | Present | Sprite (src/objects/sprite.rs:53) | tests/objects_sprite.rs; webgpu_sprites |  |
| `LOD` | Absent | — | — | not ported (docs/scene-graph.md:453); comment only: src/core/raycaster.rs:290 |
| `SkinnedMesh` | Present | SkinnedMesh (src/objects/skinned_mesh.rs:29) | tests/objects_skinned_mesh.rs, tests/skinned_mesh_instancing.rs; webgpu_skinning, webgpu_skinning_instancing (graded on Metal, TRS4) | a page's `isInstancedMesh` + `instanceMatrix` + `count` is `instance_matrix` + `Mesh::count` |
| `Skeleton` | Present | Skeleton (src/objects/skeleton.rs:13) | tests/objects_skinned_mesh.rs; tests/skeleton_utils.rs (pose() under a non-bone parent, against three under node); webgpu_skinning |  |
| `Bone` | Present | Bone (src/objects/bone.rs:10) | tests/objects_skinned_mesh.rs; webgpu_skinning |  |
| `Mesh` | Present | Mesh (src/objects/mesh.rs:15) | tests/objects_mesh.rs |  |
| `InstancedMesh` | Present | InstancedMesh (src/objects/instanced_mesh.rs:39) | tests/objects_instanced_mesh.rs (since TRS39 `setMorphAt()`'s rows); webgpu_instance_mesh; webgpu_instancing_morph (locally graded on Metal, TRS39, 0 of 100000 against three's frame: 1024 horses galloping at their own offsets through `setMorphAt()`) | `setMorphAt()` / `morphTexture` since TRS39: an r32float `DataTexture` (influences + 1 texels by `count`), the base influence first, read per instance by `morphReference()` in the colour and the shadow pass when `count > 1` |
| `BatchedMesh` | Present | BatchedMesh (src/objects/batched_mesh.rs:110) | tests/objects_batched_mesh.rs; tests/renderer_batched_shadow.rs; webgpu_mesh_batch, webgpu_shadowmap_array | `computeBoundingSphere()` is the whole-object frustum test's sphere, and a batched caster draws its instances in the shadow pass (TRS19) |
| `LineSegments` | Present | LineSegments (src/objects/line.rs:266) | tests/objects_line_segments.rs; tests/nodes_line_dashed.rs (`computeLineDistances`) | `computeLineDistances` ported in TRS65 |
| `LineLoop` | N.A. | — | — | WebGPU-unsupported; deliberately absent: docs/scene-graph.md:155, docs/lines-progress.md:21 |
| `Line` | Present | Line (src/objects/line.rs:29) | tests/objects_line.rs; tests/nodes_line_dashed.rs (`computeLineDistances`) | `computeLineDistances` ported in TRS65 (indexed geometry left alone, with three's warning) |
| `Points` | Present | Points (src/objects/points.rs:21) | tests/objects_points.rs; webgpu_particles |  |
| `Group` | Present | Group (src/objects/group.rs:9) | tests/objects_group.rs | raw hit core::Group (geometry groups) is a different thing |
| `ClippingGroup` | Present | ClippingGroup (src/objects/clipping_group.rs:22) | tests/nodes_clipping_wgsl.rs; webgpu_clipping (graded) | `clippingPlanes`, `clipIntersection` and `clipShadows`; the planes reach each draw as a `ClippingContext` (src/nodes/clipping.rs:34) |

## lights

11 rows: 11 Present, 0 Partial, 0 Absent, 0 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `SpotLight` | Present | SpotLight, LightObject::map, LightObject::projected_color (src/lights/light_object.rs) | webgpu_shadowmap; webgpu_lights_spotlight (graded on Metal, 1 of 100000; `map` projected through `lightProjectionUV`); tests/lights_spot_map.rs; webgpu_lights_projector (locally graded on Metal, TRS35: `colorNode` called with the projected coordinate); tests/lights_projector.rs | a spot light's `colorNode`, a function of the projected coordinate, is `projected_color` (`ProjectedColor`, TRS35); `colorNode` on the other lights stays `color_node` |
| `PointLight` | Present | PointLight (src/lights/light_object.rs:182) | webgpu_lights_phong, webgpu_shadowmap_pointlight |  |
| `RectAreaLight` | Present | RectAreaLight, LightKind::RectArea (src/lights/light_object.rs:426) | webgpu_lights_rectarealight (locally graded on Metal, TRS35, 0 of 100000 against three's frame) | `width` and `height` on the light object; no shadow, as three's; lit only once `set_ltc()` has installed the tables (TRS35) |
| `HemisphereLight` | Present | HemisphereLight (src/lights/light_object.rs:204) | webgpu_lights_physical |  |
| `DirectionalLight` | Present | DirectionalLight (src/lights/light_object.rs:240) | webgpu_shadowmap, webgpu_fog_height |  |
| `AmbientLight` | Present | AmbientLight (src/lights/light_object.rs:166) | webgpu_shadowmap_pointlight, webgpu_camera_array |  |
| `Light` | Present | Light (src/lights/light.rs:10) + LightObject/LightKind (src/lights/light_object.rs:18) | webgpu_lights_phong |  |
| `LightShadow` | Present | LightShadow (src/lights/light_shadow.rs:132) | webgpu_shadowmap, webgpu_shadowmap_vsm, webgpu_shadowmap_pointlight, webgpu_caustics (mapType HalfFloat, graded on Metal, TRS4) | no autoUpdate/needsUpdate/biasNode; mapType sets the planar shadow's colour target, not a point light's cube |
| `LightProbe` | Present | LightProbe (src/lights/light_object.rs:288) | webgpu_lightprobe, webgpu_lightprobe_cubecamera (graded) |  |
| `IESSpotLight` | Present | IesSpotLight (src/lights/light_object.rs:281), LightObject::ies_map (src/lights/light_object.rs:76) | webgpu_lights_ies_spotlight (graded on Metal, TRS8) | a `SpotLight` whose `object_type` is `IESSpotLight`; `iesMap` on the light object (TRS8) |
| `ProjectorLight` | Present | ProjectorLight, LightObject::projector, LightObject::aspect (src/lights/light_object.rs:405) | webgpu_lights_projector (locally graded on Metal, TRS35, 0 of 100000 against three's frame); tests/lights_projector.rs; unit tests in src/lights/light_object.rs (the penumbra's cosine held under .99999, the shadow's aspect) | a `SpotLight` whose `object_type` is `ProjectorLight` and whose `projector` flag swaps the cone for `ProjectorLightNode`'s box (TRS35) |

## helpers

13 rows: 10 Present, 3 Partial, 0 Absent, 0 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `SpotLightHelper` | Present | SpotLightHelper (src/helpers/spot_light_helper.rs:27) | tests/helpers_core.rs (three's class under node via tools/helpers_reference.mjs, 2 scenarios, 1e-9, geometry 1e-6 relative; node for node); tests/helpers.rs | `toneMapped: false` dropped (no tone-mapping switch on the port's materials); dispose() not ported (freed on drop) |
| `SkeletonHelper` | Present | SkeletonHelper (src/helpers/skeleton_helper.rs:35) | tests/helpers_core.rs (three's class under node via tools/helpers_reference.mjs, 3 scenarios, 1e-9, geometry 1e-6 relative; node for node; the helper redrawn by the graph's own `updateMatrixWorld`, TRS10); tests/helpers.rs; tests/skeleton_utils.rs (its bones list, duplicates kept) | the updateMatrixWorld override rides `Object3D.on_update_matrix_world` (TRS10), so the scene graph's update redraws it as three's does; `toneMapped: false` dropped (no tone-mapping switch on the port's materials); dispose() not ported (freed on drop) |
| `PointLightHelper` | Present | PointLightHelper (src/helpers/point_light_helper.rs:25) | tests/helpers_core.rs (three's class under node via tools/helpers_reference.mjs, 2 scenarios, 1e-9, geometry 1e-6 relative; node for node); tests/helpers.rs | `toneMapped: false` dropped (no tone-mapping switch on the port's materials); dispose() not ported (freed on drop) |
| `HemisphereLightHelper` | Present | HemisphereLightHelper (src/helpers/hemisphere_light_helper.rs:26) | tests/helpers_core.rs (three's class under node via tools/helpers_reference.mjs, 2 scenarios, 1e-9, geometry 1e-6 relative; node for node); tests/helpers.rs | three's `this.material` is the octahedron's own material, reached here through `mesh`: one object on both sides, so a different access path, not a behaviour gap; `toneMapped: false` dropped (no tone-mapping switch on the port's materials); dispose() not ported (freed on drop) |
| `GridHelper` | Present | GridHelper (src/helpers/grid_helper.rs:22) | tests/scene_webgpu_materials.rs; webgpu_materials, webgpu_particles |  |
| `PolarGridHelper` | Present | PolarGridHelper (src/helpers/polar_grid_helper.rs:22) | tests/helpers_core.rs (three's class under node via tools/helpers_reference.mjs, 3 scenarios, 1e-9, geometry 1e-6 relative; node for node); tests/helpers.rs | `toneMapped: false` dropped (no tone-mapping switch on the port's materials); dispose() not ported (freed on drop) |
| `DirectionalLightHelper` | Present | DirectionalLightHelper (src/helpers/directional_light_helper.rs:25) | tests/helpers_core.rs (three's class under node via tools/helpers_reference.mjs, 2 scenarios, 1e-9, geometry 1e-6 relative; node for node); tests/helpers.rs | three's one material shared by both lines is a clone per line; update() writes both, so it differs only when a caller mutates one line's material directly; `toneMapped: false` dropped (no tone-mapping switch on the port's materials); dispose() not ported (freed on drop) |
| `CameraHelper` | Partial | CameraHelper (src/helpers/camera_helper.rs:27) | webgpu_camera (locally graded on Metal, TRS33) | no check against three's reference: three fails its own reference for webgpu_camera here, so the page is graded against three's own frame (locally graded on Metal, TRS33) |
| `BoxHelper` | Present | BoxHelper (src/helpers/box_helper.rs:31) | tests/helpers_core.rs (three's class under node via tools/helpers_reference.mjs, 2 scenarios, 1e-9, geometry 1e-6 relative; node for node); tests/helpers.rs | copy() not ported (the port has no Object3D.copy to extend); `toneMapped: false` dropped (no tone-mapping switch on the port's materials); dispose() not ported (freed on drop) |
| `Box3Helper` | Partial | Box3Helper (src/helpers/box3_helper.rs:32) | tests/helpers_core.rs (three's class under node via tools/helpers_reference.mjs, 1 scenario, 1e-9, geometry 1e-6 relative; node for node); tests/helpers.rs | updateMatrixWorld override is an explicit `update_matrix_world(force)` the caller runs each frame (after the graph update, before render); three's renderer runs it for you, so a scene that only adds the helper and renders draws it as a unit box at the origin, not around its box; `toneMapped: false` dropped (no tone-mapping switch on the port's materials); dispose() not ported (freed on drop) |
| `PlaneHelper` | Partial | PlaneHelper (src/helpers/plane_helper.rs:29) | tests/helpers_core.rs (three's class under node via tools/helpers_reference.mjs, 1 scenario, 1e-9, geometry 1e-6 relative; node for node); tests/helpers.rs | updateMatrixWorld override is an explicit `update_matrix_world(force)` the caller runs each frame (after the graph update, before render); three's renderer runs it for you, so a scene that only adds the helper and renders draws it without its plane's orientation, offset and size; `toneMapped: false` dropped (no tone-mapping switch on the port's materials); dispose() not ported (freed on drop) |
| `ArrowHelper` | Present | ArrowHelper (src/helpers/arrow_helper.rs:40) | tests/helpers_core.rs (three's class under node via tools/helpers_reference.mjs, 4 scenarios, 1e-9, geometry 1e-6 relative; node for node); tests/helpers.rs | copy() not ported (the port has no Object3D.copy to extend); `toneMapped: false` dropped (no tone-mapping switch on the port's materials); dispose() not ported (freed on drop) |
| `AxesHelper` | Present | AxesHelper (src/helpers/axes_helper.rs:17) | tests/helpers_core.rs (three's class under node via tools/helpers_reference.mjs, 2 scenarios, 1e-9, geometry 1e-6 relative; node for node); tests/helpers.rs | `toneMapped: false` dropped (no tone-mapping switch on the port's materials); dispose() not ported (freed on drop) |

## audio

5 rows: 0 Present, 0 Partial, 0 Absent, 5 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `AudioListener` | N.A. | — | — | audio DOM |
| `PositionalAudio` | N.A. | — | — | audio DOM |
| `AudioContext` | N.A. | — | — | audio DOM |
| `AudioAnalyser` | N.A. | — | — | audio DOM |
| `Audio` | N.A. | — | — | audio DOM |

## materials

36 rows: 9 Present, 20 Partial, 5 Absent, 2 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `ShadowMaterial` | Present | MeshBasicNodeMaterial::shadow (src/materials/mod.rs), ShadowNodeMaterial | webgpu_generator_building (graded on Metal, TRS16, 0 of 100000): the ground that catches the tower's shadow | the WebGPU renderer draws it as `ShadowNodeMaterial`, which is what the port builds (black by default, `transparent`); the shadow-pass override is `shadow_material` (src/materials/node_material.rs), not this |
| `SpriteMaterial` | Present | MaterialKind::Sprite, MeshBasicNodeMaterial::sprite (src/materials/mod.rs:794) | tests/objects_sprite.rs, tests/renderer_sprites.rs; webgpu_sprites | same impl as SpriteNodeMaterial |
| `RawShaderMaterial` | N.A. | — | — | GLSL shaders |
| `ShaderMaterial` | N.A. | — | — | GLSL shaders |
| `PointsMaterial` | Partial | MaterialKind::Points, ::points (src/materials/mod.rs:811) | tests/renderer_points.rs; webgpu_instance_points, webgpu_compute_points | no size scalar (materialPointSize) or attenuated sprite-size branch (node_material.rs:880) |
| `MeshPhysicalMaterial` | Partial | MaterialKind::Physical, ::physical (src/materials/mod.rs:939) | webgpu_clearcoat, webgpu_loader_gltf_sheen, webgpu_furnace_test, webgpu_loader_gltf_iridescence, webgpu_materials_transmission, webgpu_loader_gltf_dispersion (dispersion; graded on Metal, TRS3), webgpu_materials_retroreflection (retroreflectivity; graded on Metal, TRS27), webgpu_loader_materialx (transmissive `DoubleSide` volumes, every back side drawn first as three's `transparentDoublePass` draws them; graded on Metal, TRS49) | no sheen/diffuseRoughness maps, anisotropic direct BRDF |
| `MeshStandardMaterial` | Partial | MaterialKind::Standard, ::standard (src/materials/mod.rs:925) | webgpu_lights_physical, webgpu_loader_gltf, webgpu_materials_displacementmap (displacementMap, envMapIntensity; graded on Metal, TRS3) | no lightMap, per-material envMapRotation; raw envMap ignored (needs pmrem_env) |
| `MeshPhongMaterial` | Partial | MaterialKind::Phong, ::phong (src/materials/mod.rs:884) | webgpu_materials_lightmap (lightMap, specularMap, bumpMap; graded on Metal, TRS7), webgpu_lights_phong, webgpu_shadowmap | envMap and aoMap ignored (docs/api.md §7); displacementMap through the shared setupPosition (src/materials/fields.rs registry test) |
| `MeshToonMaterial` | Partial | MaterialKind::Toon, ::toon (src/materials/mod.rs:914) | webgpu_materials_toon | lightMap through the Phong-model flow (TRS7); aoMap ignored; displacementMap through the shared setupPosition (src/materials/fields.rs registry test) |
| `MeshNormalMaterial` | Partial | MaterialKind::Normal, ::normal (src/materials/mod.rs:874) | webgpu_materials | no normalMapType; displacementMap through the shared setupPosition (src/materials/fields.rs registry test) |
| `MeshLambertMaterial` | Partial | MaterialKind::Lambert, ::lambert (src/materials/mod.rs:898) | tests/room_environment.rs (kind only) | no graded render; no specularMap (Lambert has no lobe for it); lightMap through the Phong-model flow (TRS7); envMap/aoMap ignored; displacementMap through the shared setupPosition (src/materials/fields.rs registry test) |
| `MeshDepthMaterial` | Absent | — | — | not ported |
| `MeshDistanceMaterial` | Absent | — | — | not ported |
| `MeshBasicMaterial` | Partial | MeshBasicNodeMaterial (src/materials/mod.rs:204), MaterialKind::Basic | webgpu_materials_basic, webgpu_materials | no lightMap, specularMap, combine; aoMap ignored (api.md §7) |
| `MeshMatcapMaterial` | Partial | MaterialKind::Matcap, MeshBasicNodeMaterial::matcap (src/materials/mod.rs) | webgpu_materials_matcap (locally graded on Metal, TRS34: 0 of 100000 against three's own frame); the field registry (src/materials/fields.rs: `matcap` read by Matcap alone) | the unlit flow with `diffuseColor.rgb *= matcap(matcapUV)`, as three's `setupVariants`; its only page is locally graded, so no reference grades it (TRS34) |
| `LineDashedMaterial` | Present | ::line_dashed (src/materials/mod.rs:1349), LineDashedNodeMaterial alias (src/materials/mod.rs:1532) | tests/nodes_line_dashed.rs (WGSL against three's: a zero offset, an offset uniform, the `lineDistance` varying); tests/line_dashed_frames.rs (the cuts judged per pixel on the port's frame and three's) | same impl as LineDashedNodeMaterial (TRS65) |
| `LineBasicMaterial` | Present | ::line (src/materials/mod.rs:838), LineBasicNodeMaterial alias (src/materials/mod.rs:981) | tests/renderer_lines.rs, tests/renderer_vertex_colors.rs; webgpu_modifier_curve | same impl as LineBasicNodeMaterial |
| `Material` | Partial | MeshBasicNodeMaterial (src/materials/mod.rs:204) carries Material fields | all graded examples; webgpu_clipping_stencil (stencil*, colorWrite) | no polygonOffset, dithering, shadowSide, toJSON; clippingPlanes is WebGLRenderer-only in three and not ported (docs/nodes.md §6); no QUnit port |
| `NodeMaterialObserver` | Absent | — | — | no change detection; set_needs_update + per-frame uniform upload instead |
| `NodeMaterial` | Partial | MeshBasicNodeMaterial node fields (src/materials/mod.rs:204), setup (src/materials/node_material.rs:413) | tests/nodes_*_wgsl.rs, tests/shadow_material_nodes.rs (castShadowPositionNode, TRS4), webgpu_materials, webgpu_caustics; tests/renderer_compute_geometry.rs and webgpu_compute_geometry (geometryNode, TRS10) | envNode as a node graph over PMREMs (`env_node`, an `EnvironmentNode` built under the radiance and the irradiance context, scaled by the scene's `environmentIntensity`; TRS38, tests/renderer_material_env_node.rs, webgpu_materials_envmaps_bpcem); no aoNode, backdropNode, receivedShadowNode; geometryNode only for a ComputeNode (the one kind three's examples assign); any other is `Error::UnsupportedNode` from `check_supported()` and `NodeBuilder::try_build()`, and its draws are skipped (TRS12, tests/nodes_geometry_node_error.rs) |
| `LineBasicNodeMaterial` | Present | LineBasicNodeMaterial alias (src/materials/mod.rs:981), ::line (src/materials/mod.rs:838) | tests/renderer_lines.rs; webgpu_modifier_curve |  |
| `LineDashedNodeMaterial` | Present | LineDashedNodeMaterial alias (src/materials/mod.rs:1532), src/materials/line_dashed.rs, MaterialKind::LineDashed | tests/nodes_line_dashed.rs (WGSL against three's: a zero offset, an offset uniform, the `lineDistance` varying); tests/line_dashed_frames.rs (the cuts judged per pixel on the port's frame and three's); the field registry (src/materials/fields.rs) | `setupVariants` ported in TRS65: `dash_size`, `gap_size`, `dash_scale` (three's `scale`) and `dash_offset`, or a node for each; needs `Line::compute_line_distances` |
| `Line2NodeMaterial` | Present | Line2NodeMaterial alias (src/materials/mod.rs:1490), src/materials/line2.rs | tests/nodes_line2_layout.rs, tests/nodes_line2_world_units.rs, tests/nodes_line2_dashes.rs (WGSL against three's: screen space, dashOffset, world units); tests/line2_dashes_frames.rs (the cuts judged per pixel on the port's frame and three's); webgpu_lines_fat, webgpu_lines_fat_raycasting | dashes (`_useDash`: `dashed`, `dash_scale`, `dash_size`, `gap_size`, `dash_offset` and their nodes) ported in TRS64 |
| `MeshNormalNodeMaterial` | Partial | MeshNormalNodeMaterial alias (src/materials/mod.rs:973) | webgpu_materials | no normalMapType; displacementMap through the shared setupPosition (src/materials/fields.rs registry test) |
| `MeshBasicNodeMaterial` | Partial | MeshBasicNodeMaterial (src/materials/mod.rs:204) | webgpu_materials_basic, webgpu_materials | no lightMap, specularMap, combine; aoMap ignored (api.md §7) |
| `MeshLambertNodeMaterial` | Partial | MeshLambertNodeMaterial alias (src/materials/mod.rs:954) | tests/room_environment.rs (kind only) | no graded render; no specularMap (Lambert has no lobe for it); lightMap through the Phong-model flow (TRS7); envMap/aoMap ignored; displacementMap through the shared setupPosition (src/materials/fields.rs registry test) |
| `MeshPhongNodeMaterial` | Partial | MeshPhongNodeMaterial alias (src/materials/mod.rs:950), src/materials/phong.rs | webgpu_materials_lightmap (lightMap, specularMap, bumpMap; graded on Metal, TRS7), webgpu_reflection (colorNode, normalMap with normalScale, emissiveNode; graded on Metal, TRS30), webgpu_lights_phong | envMap and aoMap ignored (docs/api.md §7); displacementMap through the shared setupPosition (src/materials/fields.rs registry test) |
| `MeshStandardNodeMaterial` | Partial | MeshStandardNodeMaterial alias (src/materials/mod.rs:966), src/materials/physical.rs | webgpu_lights_physical, webgpu_deferred, webgpu_materials_displacementmap (displacementMap, envMapIntensity; graded on Metal, TRS3) | no lightMap, per-material envMapRotation |
| `MeshPhysicalNodeMaterial` | Partial | MeshPhysicalNodeMaterial alias (src/materials/mod.rs:969), src/materials/physical.rs | webgpu_clearcoat, webgpu_loader_gltf_iridescence, webgpu_materials_transmission, webgpu_loader_gltf_dispersion (dispersion; graded on Metal, TRS3), webgpu_materials_retroreflection (retroreflectivity; graded on Metal, TRS27), webgpu_loader_materialx (transmissive `DoubleSide` volumes, every back side drawn first as three's `transparentDoublePass` draws them; graded on Metal, TRS49) | no sheen/diffuseRoughness maps, anisotropic direct BRDF |
| `MeshSSSNodeMaterial` | Present | MaterialKind::Sss, ::sss (src/materials/mod.rs:236, 1285), physical::Sss (src/materials/physical.rs:482) | webgpu_materials_sss (31); the field registry (src/materials/fields.rs: the six thickness nodes read by Sss alone, each but thicknessColorNode over it) | `SSSLightingModel.direct()`'s translucency term ahead of the physical lobes, gated on `thicknessColorNode` (`useSSS`); the other five nodes default to three's floats (TRS9) |
| `MeshToonNodeMaterial` | Partial | MeshToonNodeMaterial alias (src/materials/mod.rs:958), src/materials/toon.rs | webgpu_materials_toon | lightMap through the Phong-model flow (TRS7); aoMap ignored; displacementMap through the shared setupPosition (src/materials/fields.rs registry test) |
| `MeshMatcapNodeMaterial` | Partial | MeshMatcapNodeMaterial alias (src/materials/mod.rs), `setup_unlit_flow`'s matcap step (src/materials/node_material.rs) | webgpu_materials_matcap (locally graded on Metal, TRS34: 0 of 100000 against three's own frame) | `diffuseColor.rgb *= matcap(matcapUV)`, or three's `mix(0.2, 0.8, matcapUV.y)` without a map; its only page is locally graded (TRS34) |
| `PointsNodeMaterial` | Partial | PointsNodeMaterial alias (src/materials/mod.rs:963) | tests/nodes_compute_indirect_wgsl.rs; webgpu_instance_points, webgpu_compute_points | no materialPointSize scalar; attenuated sprite-size branch not ported |
| `SpriteNodeMaterial` | Present | SpriteNodeMaterial alias (src/materials/mod.rs:961), ::sprite (src/materials/mod.rs:794) | tests/renderer_sprites.rs; webgpu_sprites, webgpu_instance_sprites |  |
| `ShadowNodeMaterial` | Present | type ShadowNodeMaterial, MeshBasicNodeMaterial::shadow (src/materials/mod.rs), lighting_model::ShadowMaskModel (src/materials/lighting_model.rs) | webgpu_generator_building (graded on Metal, TRS16, 0 of 100000) | a lit, transparent Basic-kind material whose `lighting_model` is `ShadowMaskModel`: every light's `shadowNode` (now on `DirectLightData`) multiplied into a `shadowMask` var, `diffuseColor.a *= 1 - shadowMask`, `outgoingLight = diffuseColor.rgb`, as three's; TRS16 |
| `VolumeNodeMaterial` | Present | VolumeNodeMaterial, VolumetricLightingModel (src/materials/volume.rs) | webgpu_volume_caustics (graded on Metal, TRS24, 64 of 100000; 54 until TRS26's d8c1069); unit tests in src/materials/volume.rs (the ray march's loop, a spot light gathered inside it, a directional light skipped, the depth node's occlusion, a spot map projected from the ray); webgpu_volume_lighting (locally graded on Metal, TRS37, 0 of 100000 against three's frame); webgpu_volume_lighting_rectarea (locally graded on Metal, TRS37, 0 of 100000: rect area lights in the march); webgpu_volume_lighting_traa (locally graded on Metal, TRS37, 0 of 100000: the volume drawn additively in the scene pass from a temporal offset and resolved by TRAA) | `material()` makes the port's material: a lit, transparent, back-sided Basic-kind material with depth test and write off whose `lighting_model` is the `VolumetricLightingModel`, which builds the lights inside its `Loop` with the ray's point as `positionView`, `positionWorld` (TRS35) and the shadow's position (TRS24), and gathers a rect area light by `LTC_Evaluate_Volume` raised to 1.5 (`directRectArea()`, TRS37) |

## textures

18 rows: 9 Present, 5 Partial, 1 Absent, 3 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `VideoTexture` | Partial | VideoTexture (src/textures/video_texture.rs:48) over video::Video (src/video/element.rs:21) | tests/video_decoder.rs (the decoder against ffmpeg); webgpu_materials_video, webgpu_video_panorama (locally graded on Metal, TRS50) | the element is the port's `Video`, its frames from the platform's decoder through `video::VideoDecoder` (src/video/mod.rs:200): AVFoundation on macOS, none elsewhere (`video::open` says so); `.mp4` only, so a page offering `.ogv` or `.webm` beside it is ported on its `.mp4`; frames shared with the GPU where they were decoded (an IOSurface; Metal textures over it by `CVMetalTextureCache`, `Texture::set_surface`, TRS53), the CPU copy into `Texture::set_data` (TRS50) the fallback; tests/video_zero_copy.rs holds the two to the byte |
| `VideoFrameTexture` | Partial | VideoFrameTexture (src/textures/video_texture.rs:113) | webgpu_video_frame (locally graded on Metal, video frame held, TRS50) | `setFrame` takes a decoded `video::VideoFrame` (WebCodecs' `VideoFrame`); made at the decoder's size, black until its first frame (TRS50) |
| `FramebufferTexture` | Partial | framebuffer_texture (src/nodes/display/viewport_texture.rs:53) | webgpu_backdrop (graded) | crate-private copy behind viewportSharedTexture; no public class or copyFramebufferToTexture |
| `DataTexture` | Present | DataTexture (src/textures/data_texture.rs:42), Texture::data_* (src/textures/texture.rs:314) | webgpu_materials_toon, webgpu_textures_partialupdate; webgpu_instancing_morph (locally graded on Metal, TRS39: `InstancedMesh.morphTexture`) | `RedFormat` + `FloatType` (`r32float`, `DataTexture::new_red_f32`) since TRS39 |
| `DataArrayTexture` | Present | DataArrayTexture (src/textures/data_array_texture.rs:24), Texture::data_array_r8 | tests/nodes_morph.rs, tests/texture_data_array.rs; webgpu_morphtargets, webgpu_textures_2d-array (graded on Metal, TRS4) | every layer uploaded (one copy per layer); a NearestFilter array is read with textureLoad, as three's isUnfilterable does |
| `Data3DTexture` | Present | Data3DTexture (src/textures/data3d_texture.rs:60) | webgpu_volume_perlin |  |
| `CompressedTexture` | Present | Texture::compressed (src/textures/compressed_texture.rs:33) | tests/ktx2_loader.rs; webgpu_loader_gltf_compressed |  |
| `CompressedArrayTexture` | Present | Texture::compressed_array (src/textures/compressed_texture.rs:58) | tests/ktx2_loader.rs; webgpu_textures_2d-array_compressed |  |
| `CompressedCubeTexture` | Partial | Ktx2Class::CompressedCubeTexture (src/loaders/ktx2_loader.rs:115) | tests/ktx2_loader.rs | parsed only; into_texture errors, no upload path (docs/nodes.md:2990) |
| `CubeTexture` | Present | CubeTexture (src/textures/cube_texture.rs:109) | webgpu_cubemap_mix, webgpu_materials_envmaps |  |
| `CanvasTexture` | N.A. | — | — | DOM canvas; no definition (FlakesTexture builds a Texture) |
| `HTMLTexture` | N.A. | — | — | DOM element |
| `DepthTexture` | Present | DepthTexture (src/textures/depth_texture.rs:89), DepthTexture::new_array, set_compare_function | tests/nodes_shadow_filters.rs; tests/renderer_tile_shadow.rs; webgpu_depth_texture, webgpu_shadowmap_array | `depth` layers make an array texture (`texture_depth_2d_array`, read with `.depth( layer )`) and `compareFunction` sets its comparison sampler (TRS19) |
| `CubeDepthTexture` | Present | CubeDepthTexture (src/textures/cube_depth_texture.rs:33) | webgpu_shadowmap_pointlight | internal point-shadow use |
| `ExternalTexture` | Partial | Texture::external (src/textures/texture.rs:262) | tests/renderer_external_device.rs | constructor on Texture; no graded/oracle check |
| `Texture` | Present | Texture (src/textures/texture.rs:151) | tests/renderer_textures.rs; webgpu_textures_2d, webgpu_materials_texture_manualmipmap | no QUnit port |
| `TextureSource` | Absent | — | — | no shared source; clone_texture re-uploads; comment only: src/textures/texture.rs:466 (nodes::TextureSource is unrelated) |
| `Source` | N.A. | — | — | deprecated alias; no definition (raw error.rs `source` is unrelated) |

## loaders

20 rows: 3 Present, 4 Partial, 9 Absent, 4 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `AnimationLoader` | Absent | — | — | not ported |
| `CompressedTextureLoader` | Absent | — | — | not ported (Ktx2Loader is not one) |
| `CubeTextureLoader` | Present | CubeTextureLoader (src/loaders/cube_texture_loader.rs:16) | webgpu_cubemap_mix, webgpu_materials_envmaps | synchronous, path-based |
| `DataTextureLoader` | Partial | folded into HdrLoader::load (src/loaders/hdr_loader.rs:113) | tests/hdr_loader.rs; webgpu_pmrem_equirectangular | no generic base loader |
| `TextureLoader` | Present | TextureLoader (src/loaders/texture_loader.rs:21) | tests/loaders_webp.rs; webgpu_textures_2d, webgpu_sprites | synchronous; no AVIF |
| `ObjectLoader` | Partial | ObjectLoader (src/loaders/object_loader.rs:51) | unit tests in src/loaders/object_loader.rs (lightmap.json: one mesh, three Phong groups, the textures' channel, repeat and wrapping, an unported key refused); webgpu_materials_lightmap (graded on Metal, 0 of 100000) | the object format's `BufferGeometry`, url images, UV-mapped RGBA textures, Basic/Lambert/Phong/Standard materials and Mesh/Group/Object3D/Scene objects; anything else (other geometries, materials or objects, shapes, skeletons, animations, data-URI images) is refused by name; synchronous |
| `MaterialLoader` | Partial | parse_material (src/loaders/object_loader.rs:351) | unit tests in src/loaders/object_loader.rs | only inside `ObjectLoader`, for the four mesh materials and the keys it lists; no public loader |
| `BufferGeometryLoader` | Partial | BufferGeometryLoader (src/loaders/buffer_geometry_loader.rs:13) | webgpu_instance_mesh; webgpu_compute_particles_rain (graded on Metal, TRS27) | no interleaved attrs, morphAttributes, groups, drawRange, bounds |
| `DefaultLoadingManager` | Absent | — | — | no global manager: a loader is handed its `LoadingManager` (TRS41) |
| `LoadingManager` | Present | LoadingManager (src/loaders/loading_manager.rs:43) | unit tests in src/loaders/loading_manager.rs; tests/gltf_loading_manager.rs; webgpu_loader_gltf (TRS41) | handlers set with `set_on_*`, a cheap shared handle (single-threaded, like the page); `addHandler`/`getHandler` and `abort()` not ported; only `GltfLoader::load_async` reports to it (TRS41) |
| `ImageLoader` | N.A. | — | — | DOM image; comment only: src/loaders/cube_texture_loader.rs |
| `ImageBitmapLoader` | N.A. | — | — | DOM API; comment only: src/loaders/gif.rs |
| `FileLoader` | N.A. | — | — | browser fetch; no definition (src/io.rs is the byte seam) |
| `Loader` | Absent | — | — | no common Loader trait; no definition (per-loader set_path only) |
| `LoaderUtils` | Absent | — | — | not ported |
| `Cache` | Absent | — | — | not ported; no definition (raw builder `cache` is unrelated) |
| `AudioLoader` | N.A. | — | — | audio DOM |
| `NodeLoader` | Absent | — | — | no JSON node loading |
| `NodeObjectLoader` | Absent | — | — | no JSON node loading |
| `NodeMaterialLoader` | Absent | — | — | no JSON node loading |

## renderers

39 rows: 12 Present, 6 Partial, 3 Absent, 18 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `WebGLArrayRenderTarget` | N.A. | — | — | WebGL-only |
| `WebGL3DRenderTarget` | N.A. | — | — | WebGL-only |
| `WebGLRenderTarget` | N.A. | — | — | WebGL-only |
| `WebXRController` | N.A. | — | — | WebXR |
| `WebGLRenderer` | N.A. | — | — | WebGL-only |
| `WebGLCubeRenderTarget` | N.A. | — | — | WebGL-only |
| `ShaderLib` | N.A. | — | — | WebGL-only |
| `UniformsLib` | N.A. | — | — | WebGL-only |
| `UniformsUtils` | N.A. | — | — | WebGL-only |
| `ShaderChunk` | N.A. | — | — | WebGL-only |
| `WebGLUtils` | N.A. | — | — | WebGL-only |
| `WebGPURenderer` | Partial | Renderer (src/renderer/mod.rs:649) | tests/e2e/main.rs (all graded examples); `outputType: HalfFloatType` (an `rgba16float` canvas in extended sRGB): webgpu_hdr (locally graded on Metal, TRS31) | native backend fixed to Vulkan, no backend/powerPreference choice (#48); `outputType` takes three's two, `UnsignedByteType` and `HalfFloatType` (TRS31) |
| `WebGPUBackend` | Present | folded into Renderer over wgpu (src/renderer/mod.rs:649) | tests/e2e/main.rs | no separate backend object; wgpu is the backend |
| `WebGLBackend` | N.A. | — | — | WebGL-only; comment only: src/renderer/mod.rs |
| `Renderer` | Partial | Renderer (src/renderer/mod.rs:649) | tests/e2e/main.rs, tests/renderer_*.rs (tests/renderer_timestamps.rs: `trackTimestamp`, `resolveTimestampsAsync`, TRS41; tests/renderer_transmission_double_pass.rs: `transparentDoublePass`, TRS49; tests/transmission_frames.rs and tests/transmission_panes.rs: overlapping glass, TRS62, upstream PR #389) | no copyFramebufferToTexture, compileAsync; caches never evict (#237); `resolveTimestampsAsync` is `resolve_timestamps`, `None` where the device has no `TIMESTAMP_QUERY` (three: `undefined`), blocking natively (TRS41) |
| `Backend` | N.A. | — | — | single backend |
| `WebGLCapabilities` | N.A. | — | — | WebGL-only |
| `Lighting` | Present | Renderer.lighting (src/renderer/mod.rs), renderer::lighting::Lighting (src/renderer/lighting.rs), Renderer.lighting_enabled | webgpu_lights_clustered (graded on Metal, TRS17, 76 of 100000); webgpu_lights_dynamic (graded on Metal, TRS18, 0 of 100000); webgpu_deferred, webgpu_lights_selective | `renderer.lighting = system`: a system's node takes lights out of the materials' list (`getBuiltinLights()`), runs its `updateBefore()` once per render and appends its loop to every lit material's `setupLights()`; `None` is three's default `Lighting`, whose plain `LightsNode` the port builds inline (TRS17) |
| `BundleGroup` | Absent | — | — | not ported; comment only: docs/scene-graph.md:453 |
| `QuadMesh` | Present | QuadMesh (src/objects/quad_mesh.rs:12), Renderer::render_quad | webgpu_rtt, webgpu_deferred, webgpu_depth_texture |  |
| `PMREMGenerator` | Present | PmremGenerator (src/renderer/pmrem.rs:174) | tests/pmrem.rs, tests/pmrem_scene.rs, tests/pmrem_equirect.rs; webgpu_pmrem_test, webgpu_pmrem_scene; webgpu_materials_retroreflection (`fromScene( …, 0.02 )` over a built night city, graded on Metal, TRS27) |  |
| `RenderPipeline` | Present | RenderPipeline (src/renderer/render_pipeline.rs:31) | tests/renderer_pipeline_hooks.rs; webgpu_postprocessing_bloom |  |
| `DirectRenderPipeline` | Present | DirectRenderPipeline (src/renderer/direct_render_pipeline.rs:36) | webgpu_postprocessing_direct |  |
| `PostProcessing` | N.A. | — | — | deprecated alias; comment only: src/renderer/render_pipeline.rs |
| `ReadbackBuffer` | Partial | Renderer::read_storage_buffer (src/renderer/mod.rs:3863) | tests/renderer_compute_points.rs | synchronous one-shot read; no reusable ReadbackBuffer object |
| `CubeRenderTarget` | Present | CubeRenderTarget (src/renderer/cube_render_target.rs:70) | webgpu_sky, webgpu_lightprobe_cubecamera (graded); tests/renderer_cube_camera.rs | layered cube target for CubeCamera plus from_equirectangular_texture |
| `StorageTexture` | Present | Texture::storage (src/textures/texture.rs:225), tsl::storage_texture (src/nodes/tsl.rs:3169) | webgpu_compute_texture |  |
| `Storage3DTexture` | Present | Data3DTexture::storage (src/textures/data3d_texture.rs:103) | tests/nodes_texture_wgsl.rs (naga only); webgpu_compute_texture_3d (a 200³ `textureStore` read back by `texture3D` at level 0; graded on Metal, TRS5); tests/storage_texture_3d_mips.rs (the chain, TRS49) | one level allocated unless `generateMipmaps` (`Data3DTexture::set_generate_mipmaps`, TRS49), which allocates three's chain for kernels to write a level at a time; nothing generates the levels, as in three |
| `StorageArrayTexture` | Absent | — | — | not ported |
| `StorageBufferAttribute` | Partial | StorageArray via tsl::storage_data (src/nodes/tsl.rs:3708); StorageBufferAttribute (src/core/buffer_attribute.rs), read by `tsl::storage( &attribute, ty, count )` | webgpu_compute_points; webgpu_skinning_instancing_individual (locally graded on Metal, TRS39: bone, instance and belly arrays rewritten on the CPU every frame); webgpu_tsl_vfx_linkedparticles (TRS42: two attributes a kernel writes, drawn as the links' `position` and `color`) | `needsUpdate = true` after a write is `data_mut()` then `Renderer::update_storage_attribute( &attribute )` (TRS39), which writes the array into the buffer the `storage()` node binds; no `addUpdateRange()` |
| `StorageInstancedBufferAttribute` | Partial | StorageArray via tsl::instanced_array / storage_data (src/nodes/tsl.rs:3633) | webgpu_instance_points, webgpu_particles | no attribute class; storage buffer is a node-side StorageArray |
| `IndirectStorageBufferAttribute` | Present | IndirectStorageBufferAttribute (src/core/indirect_storage_buffer_attribute.rs:22) | tests/renderer_compute_indirect.rs; webgpu_struct_drawindirect |  |
| `InspectorBase` | Absent | — | — | not ported |
| `CanvasTarget` | Partial | private CanvasTarget (src/renderer/mod.rs:228) | tests/renderer_viewport.rs | private; one canvas per renderer, no setCanvasTarget |
| `BlendMode` | Present | BlendMode (src/materials/blending.rs:141), MrtNode::set_blend_mode (src/nodes/mrt.rs:138) | tests/renderer_blending.rs, webgpu_oit (CustomBlending One/One and Zero/OneMinusSrcColor per MRT attachment) | copy()/clone() are Rust's Copy |
| `GLSLNodeBuilder` | N.A. | — | — | WebGL-only |
| `BasicNodeLibrary` | N.A. | — | — | static dispatch |
| `StandardNodeLibrary` | N.A. | — | — | static dispatch |
| `WGSLNodeBuilder` | Present | NodeBuilder (src/nodes/builder.rs:650) | tests/nodes_*_wgsl.rs vs three dumps |  |

## nodes

141 rows: 104 Present, 28 Partial, 4 Absent, 5 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `NodeShaderStage` | Partial | Stage (src/nodes/builder.rs:50, pub(crate)) | all *_wgsl gates | crate-private; users cannot name it |
| `NodeUpdateType` | Present | NodeUpdateType (src/nodes/frame.rs:30) | tests/nodes_frame.rs |  |
| `NodeType` | Present | Type (src/nodes/node.rs:22) | all *_wgsl gates |  |
| `NodeAccess` | Present | StorageAccess (src/nodes/node.rs:943) | webgpu_compute_texture |  |
| `ArrayNode` | Partial | const_array / Node::ConstArray (src/nodes/tsl.rs:323) | webgpu_depth_texture; webgpu_postprocessing_godrays (graded, vec2 elements via const_array_of) | float or vector literals only; no array(type,count) or arrays of nodes |
| `AssignNode` | Present | Node::Assign (src/nodes/node.rs:1403) | webgpu_compute_points |  |
| `AttributeNode` | Present | Node::Attribute (src/nodes/node.rs:1346), attribute (src/nodes/tsl.rs:345) | all *_wgsl gates |  |
| `BypassNode` | Present | bypass (src/nodes/tsl/utils.rs:63) | tests/nodes_tsl_batch.rs | a statement-then-value `Node::Block` |
| `ConstNode` | Present | Node::Const (src/nodes/node.rs:1313) | all *_wgsl gates |  |
| `ContextNode` | Present | Node::Context (src/nodes/node.rs:1669), context (src/nodes/tsl.rs:145) | tests/nodes_custom.rs |  |
| `IndexNode` | Present | Builtin::VertexIndex/InstanceIndex/InvocationLocalIndex/SubgroupIndex/InvocationSubgroupIndex (src/nodes/node.rs:1156) | webgpu_compute_points, tests/nodes_tsl_batch.rs | drawIndex is WebGL-only (three's WGSL builder returns `null`); the subgroup indices are compute only (docs/nodes.md §84.2) |
| `InputNode` | Present | Node::Const/Uniform (src/nodes/node.rs:1313,1337) | all *_wgsl gates | role only (no base class) |
| `InspectorNode` | N.A. | — | — | DOM inspector |
| `IsolateNode` | Present | Node::Isolate (src/nodes/node.rs:1679), isolate (src/nodes/tsl.rs:158) | tests/nodes_custom.rs |  |
| `LightingModel` | Partial | trait LightingModel (src/materials/lighting_model.rs:119) | webgpu_lights_custom (locally graded on Metal, TRS33); webgpu_generator_building (graded on Metal, TRS16, 0 of 100000) through ShadowMaskModel; webgpu_volume_caustics (graded on Metal, TRS24, 64 of 100000; 54 until TRS26's d8c1069) through VolumetricLightingModel | no directRectArea/ambientOcclusion on the trait (a rect area light is the physical model's own `direct_rect_area`, TRS35); `direct()` now sees the light's `shadowNode` (`DirectLightData::shadow_node`, TRS16) |
| `MRTNode` | Present | MrtNode (src/nodes/mrt.rs:71) | tests/renderer_mrt.rs, webgpu_mrt, webgpu_oit | setBlendMode takes a full BlendMode; setClearColor/getClearColor per attachment (src/nodes/mrt.rs:171) |
| `Node` | Present | NodeRef / enum Node (src/nodes/node.rs:1687,1311) | all *_wgsl gates | name clashes with core::Node #250 |
| `NodeAttribute` | Present | AttributeSlot (src/nodes/builder.rs:180) | all *_wgsl gates |  |
| `NodeBuilder` | Present | NodeBuilder (src/nodes/builder.rs:650) | all *_wgsl gates |  |
| `NodeCache` | Present | NodeCache (src/nodes/builder.rs:439) | all *_wgsl gates | r187 nodeConstN sharing not followed #156 |
| `NodeCode` | Present | CodeDef / StageState.codes (src/nodes/code.rs:31, src/nodes/builder.rs:617) | webgpu_tsl_interoperability |  |
| `NodeError` | N.A. | — | — | JS diagnostics |
| `NodeFrame` | Present | NodeFrame (src/nodes/node.rs:459), frame.rs | tests/nodes_frame.rs; tests/renderer_compute_delta_time.rs (a kernel before the render reads its own frame, as three's animation loop opens it, TRS44) | some passes not yet on NodeFrame #210; the port opens a frame on a render or on a kernel at a later clock reading, having no animation loop (TRS44): on an unmoved clock a first frame's kernel reads `init()`'s frame id |
| `NodeFunctionInput` | Present | CodeDef.params (src/nodes/code.rs:31) | webgpu_tsl_interoperability |  |
| `NodeUniform` | Present | UniformMember (src/nodes/builder.rs:106) | all *_wgsl gates |  |
| `NodeVar` | Present | VarDef (src/nodes/node.rs:1111) | all *_wgsl gates |  |
| `NodeVarying` | Present | VaryingDef (src/nodes/node.rs:1124) | tests/nodes_wgsl_varying.rs |  |
| `OutputStructNode` | Present | MrtNode output struct (src/nodes/mrt.rs:70) | tests/renderer_mrt.rs |  |
| `OverrideContextNode` | Partial | OverrideNodes / with_override_nodes (src/nodes/tsl.rs:65,89) | webgpu_deferred | fixed to positionView/positionViewDirection/normalView |
| `ParameterNode` | Present | Node::Param (src/nodes/node.rs:1396) | webgpu_tsl_interoperability |  |
| `PropertyNode` | Present | Node::Property (src/nodes/node.rs:1389), property (src/nodes/tsl.rs:500) | all *_wgsl gates |  |
| `StackNode` | Present | Node::Block (src/nodes/node.rs:1523) + builder stacks | all *_wgsl gates |  |
| `StackTrace` | N.A. | — | — | JS diagnostics |
| `StructNode` | Absent | — | — | no struct value constructor; struct_type only declares storage layouts |
| `StructTypeNode` | Present | struct_type (src/nodes/tsl.rs:3837), StructLayout::length (src/nodes/node.rs) | webgpu_struct_drawindirect; webgpu_compute_water (an array of `{ position: vec3, velocity: vec2 }`, graded on Metal, TRS29); tests/renderer_compute_water.rs (`getLength()`'s alignment: 8, 8, 4, 8, 5 words) | `getLength()` is `StructLayout::length()` (TRS29) |
| `SubBuildNode` | Present | in_sub_build (src/nodes/tsl.rs:168) | webgpu_materials |  |
| `TempNode` | Partial | increase_usage (src/nodes/builder.rs:845) | all *_wgsl gates | r187 let nodeConstN temp rule not followed #156 |
| `UniformGroupNode` | Present | UniformGroup (src/nodes/node.rs:130) | all *_wgsl gates |  |
| `UniformNode` | Present | UniformNode (src/nodes/node.rs:673), uniform (src/nodes/tsl.rs:456) | all *_wgsl gates, tests/nodes_tsl_batch.rs | `setName()`/`label()` rename in place through `NodeRef::set_name`/`label` |
| `VarNode` | Present | Node::Var/Let (src/nodes/node.rs:1380,1384), to_var (src/nodes/tsl.rs:454) | all *_wgsl gates |  |
| `VaryingNode` | Present | Node::Varying (src/nodes/node.rs:1386), to_varying (src/nodes/tsl.rs:489); `setInterpolation( type, sampling )` as to_varying_with_interpolation and Node::InterpolatedVarying (upstream #374, UPM1) | tests/nodes_wgsl_varying.rs; src/nodes/builder.rs's interpolation tests (both stages carry the attribute, the cache key differs) |  |
| `BufferAttributeNode` | Partial | instanced_buffer_attribute (src/nodes/tsl.rs:4395), to_attribute (3758) | tests/nodes_instanced_attributes.rs | no plain/dynamic bufferAttribute() |
| `BufferNode` | Present | BufferNode (src/nodes/node.rs:869) | webgpu_skinning |  |
| `BuiltinNode` | Partial | enum Builtin (src/nodes/node.rs:1156) | tests/nodes_compute_wgsl.rs | closed enum; no generic builtin(name) |
| `ClippingNode` | Present | clipping, clipping_alpha, hardware_clipping (src/nodes/clipping.rs:175,216,262) | tests/nodes_clipping_wgsl.rs; webgpu_clipping (graded) | all three modes; the plane buffers' binding numbers differ (docs/nodes.md §8) |
| `CubeTextureNode` | Present | cube_texture (src/nodes/tsl.rs:3581) | webgpu_materials_envmaps |  |
| `MaterialNode` | Partial | material_color etc. (src/nodes/tsl.rs:2143) | webgpu_lights_physical | the line scalars (`LINE_SCALE`, `LINE_DASH_SIZE`, `LINE_GAP_SIZE`, `LINE_DASH_OFFSET`) since TRS64; `material_metalness_value()` / `material_roughness_value()` are the map-resolved values (docs/nodes.md §89.2) |
| `MaterialReferenceNode` | Partial | UniformSource::Material* (src/nodes/node.rs:172) | webgpu_lights_physical | fixed sources; no materialReference(name) |
| `ModelNode` | Partial | model_world_matrix etc. (src/nodes/tsl.rs:2123,2133,2335) | all *_wgsl gates | no modelPosition/Scale/Direction/ViewPosition/Radius |
| `Object3DNode` | Partial | object_world_matrix (src/nodes/tsl.rs:3789) | webgpu_skinning_points | only objectWorldMatrix |
| `PointUVNode` | N.A. | — | — | GLSL-only |
| `ReferenceBaseNode` | Absent | — | — | no reference() |
| `ReferenceElementNode` | Absent | — | — | no referenceBuffer() |
| `ReferenceNode` | Partial | user_data (src/nodes/tsl.rs:419) | webgpu_sprites | no reference()/referenceBuffer() |
| `RendererReferenceNode` | Partial | tone_mapping_exposure (src/nodes/tsl.rs:1409) | tests/nodes_custom.rs | fixed exposure only; no rendererReference(name) |
| `StorageBufferNode` | Present | instanced_array (src/nodes/tsl.rs:3633), instanced_struct_array | webgpu_compute_points, webgpu_particles; webgpu_compute_water (a struct element type, declared `array< StructType0 >` with its struct in every stage that binds it; graded on Metal, TRS29) |  |
| `StorageTexture3DNode` | Present | storage_texture_3d (src/nodes/tsl.rs:4137), StorageTextureNode::set_mip_level | tests/nodes_texture_wgsl.rs, tests/nodes_tsl_batch.rs; tests/storage_texture_3d_mips.rs (`setMipLevel`: one kernel reads level 0 through a `readOnly` node and writes level 1 through a `writeOnly` one, TRS49) | a node given a level is bound and keyed as `webgpu_vxgi`'s `MipStorageTexture3DNode` binds and keys it (texture, access and level); `setMipLevel` is ported for the 3D node only |
| `StorageTextureNode` | Present | StorageTextureNode (src/nodes/tsl.rs:3164) | webgpu_compute_texture |  |
| `Texture3DNode` | Present | Texture3DNode (src/nodes/tsl.rs:3086) | webgpu_volume_perlin, tests/nodes_texture_wgsl.rs (a plain fragment `.r` tap is a `float`, TRS28); webgpu_postprocessing_fog (two `.r` taps without a level, graded on Metal, TRS28) |  |
| `TextureNode` | Present | Node::Texture (src/nodes/node.rs:1469), texture (src/nodes/tsl.rs:3056) | all *_wgsl gates |  |
| `TextureSizeNode` | Present | Node::TextureSize (src/nodes/node.rs:1480), texture_size (src/nodes/tsl.rs:4303) | tests/nodes_display_wgsl.rs, webgpu_mrt |  |
| `UniformArrayNode` | Partial | UniformArray (src/nodes/tsl.rs:6120) | webgpu_postprocessing_bloom, webgpu_postprocessing_fxaa; tests/renderer_compute_uniform_array.rs (read in a kernel); tests/renderer_uniform_array_set.rs (set after the first frame) | f32/vec2/vec3 elements only; bound as a uniform buffer in a draw or a kernel; `set( i, value )` is `array[ i ].copy( value )`, written again on the next render or compute that binds it (TRS38) |
| `UserDataNode` | Present | user_data (src/nodes/tsl.rs:419) | webgpu_sprites |  |
| `VelocityNode` | Present | velocity (src/nodes/velocity.rs:64) | webgpu_postprocessing_motion_blur (graded); tests/velocity_frames.rs | previous model, camera and bone matrices tracked per frame; issue 163 closed |
| `VertexColorNode` | Present | vertex_color (src/nodes/tsl.rs:2020) | webgpu_lines_fat, tests/renderer_vertex_colors.rs | no white fallback (deliberate, docs/nodes.md s8) |
| `CodeNode` | Present | Node::Code (src/nodes/node.rs:1510), wgsl_fn (src/nodes/code.rs:59) | webgpu_tsl_interoperability |  |
| `ExpressionNode` | Present | Node::Expression (src/nodes/node.rs:1850), expression (src/nodes/tsl/utils.rs:113) | tests/nodes_tsl_batch.rs | `discard`/`return`/`break` keep their own variants |
| `FunctionCallNode` | Present | Node::CodeCall (src/nodes/node.rs:1513), call_wgsl (src/nodes/tsl.rs:4443) | webgpu_tsl_interoperability |  |
| `FunctionNode` | Present | emit_code_fn (src/nodes/builder.rs:2766) | webgpu_tsl_interoperability |  |
| `BumpMapNode` | Present | bump_map (src/nodes/tsl.rs:3312) | webgpu_tsl_earth, webgpu_lights_physical |  |
| `ColorSpaceNode` | Partial | srgb_to_working (src/nodes/tsl.rs:4654), render_output | tests/nodes_custom.rs | sRGB/linear only; no convertColorSpace or Display-P3 |
| `FrontFacingNode` | Present | front_facing / Builtin::FrontFacing (src/nodes/tsl.rs:2064) | webgpu_loader_gltf_compressed |  |
| `NormalMapNode` | Partial | normal_map (src/nodes/tsl.rs:1456) | webgpu_lights_phong, webgpu_clearcoat | tangent space only; no object-space normal map |
| `PassNode` | Present | pass / PassNode (src/renderer/pass.rs:117,54) | webgpu_postprocessing_bloom; webgpu_portal (a pass of a second scene with its own `backgroundNode`, read at `screenUV` inside the main render); webgpu_volume_caustics (`{ depthBuffer: false, samples: 0 }`, graded on Metal, TRS24); webgpu_compute_particles_snow (`pass( teapotTree, camera )`, a bare mesh as the root of its own frame, graded on Metal, TRS25); unit tests in src/renderer/pass.rs | `.context( { getUV } )` is the narrow `sample()` (#352); `options.depthBuffer` and `options.samples` are `PassOptions::depth_buffer` and `::samples` (TRS24) |
| `RenderOutputNode` | Present | render_output (src/materials/node_material.rs:1040) | tests/nodes_custom.rs |  |
| `ScreenNode` | Present | screen_uv, viewport_size, viewport_coordinate, viewport_uv (src/nodes/tsl.rs) | webgpu_mrt, webgpu_tsl_halftone; tests/nodes_tsl_batch.rs (viewport_coords_match) |  |
| `ToneMappingNode` | Partial | tone_mapping_node (src/materials/node_material.rs:1078) | tests/nodes_custom.rs, tests/nodes_tsl_batch.rs (cineon_tone_mapping_node_matches), webgpu_custom_fog_background | no Custom tone mapping |
| `ToonOutlinePassNode` | Present | toon_outline_pass (src/nodes/display/toon_outline_pass.rs:40) | webgpu_materials_toon |  |
| `ViewportDepthNode` | Partial | perspective_depth_to_view_z (src/nodes/tsl.rs:845) | webgpu_depth_texture; webgpu_shadow_contact (`depth`, TRS13) | no viewportDepth/linearDepth #169 |
| `ViewportDepthTextureNode` | Partial | viewport_depth_texture (src/nodes/display/viewport_texture.rs:188) | tests/addons_soft_particles.rs | read by `webgpu_particles_soft` (graded on Metal, 0 of 100000; TRS7); the MSAA copy as `viewportDepthTexture` |
| `ViewportSharedTextureNode` | Present | ViewportTextureNode, Framebuffer::Shared (src/nodes/display/viewport_texture.rs:70) | webgpu_backdrop (graded); tests/nodes_display_wgsl.rs refraction_backdrop_matches_three; tests/nodes_water_wgsl.rs (Water2Mesh) | issue 169 closed |
| `ViewportTextureNode` | Present | ViewportTextureNode (src/nodes/display/viewport_texture.rs:70) | webgpu_backdrop (graded) | one node type behind viewportTexture, viewportSharedTexture and viewportDepthTexture; transmission's viewportOpaqueMipTexture stays separate |
| `RangeNode` | Present | instanced_range (src/materials/node_material.rs:1121); the fill order NodeProgram::range_fill, NodeBuilder::range_fill_order (src/nodes/builder.rs:398,1088), Renderer::fill_ranges (src/renderer/mod.rs:6082) | tests/nodes_range_buffers.rs (the galaxy's four buffers against three's dumps, through both orders), a_sprites_ranges_fill_in_setup_order_vertex_flow_first, webgpu_instance_mesh, webgpu_skinning_instancing, webgpu_particles_soft | `setup()` draws the values once per node, the vertex flow before the fragment flow; the renderer fills a program's ranges in that order ahead of its bind groups (TRS7) |
| `AtomicFunctionNode` | Present | Node::Atomic (src/nodes/node.rs:1646), atomic_add (src/nodes/tsl.rs:3942) | webgpu_struct_drawindirect, tests/nodes_compute_wgsl.rs |  |
| `BarrierNode` | Present | Node::Barrier (src/nodes/node.rs:1878), workgroup_barrier, texture_barrier (src/nodes/tsl.rs:5318,5329) | tests/nodes_compute_indirect_wgsl.rs, tests/nodes_tsl_batch.rs | `setup()`'s `allowEarlyReturns`/`allowGlobalVariables = false` ported: no bounds check, vars local to `main` (docs/nodes.md §84.6) |
| `ComputeBuiltinNode` | Present | Builtin::WorkgroupId/LocalId/GlobalId/NumWorkgroups/SubgroupSize (src/nodes/node.rs:1156) | tests/nodes_compute_wgsl.rs, tests/nodes_tsl_batch.rs |  |
| `ComputeNode` | Present | compute_node (src/nodes/tsl.rs:3778) | webgpu_compute_points; tests/nodes_tsl_batch.rs (the dispatch split past `maxComputeWorkgroupsPerDimension`, TRS5), webgpu_compute_texture_3d (125 000 workgroups, graded on Metal); tests/nodes_compute_wgsl.rs and tests/renderer_compute_subgroups.rs (`nodes::compute_dispatch` at the device's own limit, a grid past it or past `u32` refused as `Error::ComputeDispatch`; upstream #376, UPM1) |  |
| `SubgroupFunctionNode` | Partial | Node::Subgroup (src/nodes/node.rs:1886), src/nodes/tsl/gpgpu.rs | tests/nodes_tsl_batch.rs, tests/renderer_compute_subgroups.rs | every method ported and its WGSL gated; naga 30 cannot run `subgroupElect` or a non-`u32` broadcast/shuffle id (docs/nodes.md §84.4) |
| `WorkgroupInfoNode` | Present | Node::Workgroup (src/nodes/node.rs:1656), workgroup_array (src/nodes/tsl.rs:3967) | tests/nodes_compute_indirect_wgsl.rs |  |
| `AmbientLightNode` | Present | ambient_lights (src/materials/phong.rs:386,223) | webgpu_materials_toon; tests/lights_color_node.rs (colorNode) |  |
| `AnalyticLightNode` | Present | setup_light (src/materials/phong.rs:214); `light.colorNode` in place of the colour uniform (TRS11) | webgpu_lights_phong; webgpu_reflection_blurred (a point light's colorNode, graded on Metal); tests/lights_color_node.rs |  |
| `AONode` | Partial | aoMap path (src/materials/physical.rs:870) | webgpu_loader_gltf | PBR only; ao_map loud on Basic/Phong |
| `BasicEnvironmentNode` | Partial | env_map on MeshBasic (src/materials/environment.rs) | webgpu_materials_envmaps; tests/renderer_basic_env_normal.rs and materials::fields `basic_env_map_uses_the_geometry_normal` (TRS61) | MeshBasic only; env_map loud on Phong/Lambert; reflects about the side-adjusted geometry normal, never a normal or bump map, as three does (#328, TRS61) |
| `BasicLightMapNode` | Absent | — | — | no lightMap |
| `DirectionalLightNode` | Present | setup_light Directional arm (src/materials/phong.rs:280) | webgpu_shadowmap |  |
| `EnvironmentNode` | Present | EnvironmentNode (src/materials/environment.rs:94) | webgpu_pmrem_scene; a material's own `envNode` (`MeshBasicNodeMaterial::env_node`, TRS38): tests/renderer_material_env_node.rs, webgpu_materials_envmaps_bpcem |  |
| `HemisphereLightNode` | Present | setup_light Hemisphere arm (src/materials/phong.rs:229) | webgpu_lights_physical |  |
| `IESSpotLightNode` | Present | ies_spot_attenuation (src/materials/phong.rs:360) | webgpu_lights_ies_spotlight (graded on Metal, TRS8) | `getSpotAttenuation()` inside the spot light's direct flow, the map keyed into the program by its id (`LightDesc::ies_map`); no node class of its own (TRS8) |
| `IrradianceNode` | Partial | the Phong-model flow's light map (src/materials/node_material.rs:1438) | webgpu_materials_lightmap (graded on Metal, 0 of 100000) | `setupLightMap()`'s node on Phong, Lambert and Toon; not on Standard or Physical, and no `getGI` context |
| `LightingContextNode` | Present | lighting context (src/materials/node_material.rs:1509) | webgpu_lights_physical | role only |
| `LightingNode` | Present | setup_light / lights_node (src/materials/phong.rs:214) | webgpu_lights_phong | base role only |
| `LightProbeNode` | Present | BufferSource::LightProbe (src/nodes/node.rs:739), LightKind::Probe in lights_node (src/materials/node_material.rs:1156) | webgpu_lightprobe (graded); tests/nodes_light_probe.rs |  |
| `LightsNode` | Present | lights_node (src/materials/lighting_model.rs:140) | webgpu_lights_physical |  |
| `PointLightNode` | Present | setup_light Point arm (src/materials/phong.rs:255) | webgpu_lights_physical |  |
| `PointShadowNode` | Present | point_shadow (src/lights/point_shadow.rs:157) | webgpu_shadowmap_pointlight |  |
| `ProjectorLightNode` | Present | projector_spot_attenuation, sd_box (src/materials/phong.rs:500); LightObject::penumbra_cos, sync_projector_aspect (src/lights/light_object.rs) | webgpu_lights_projector (locally graded on Metal, TRS35); tests/lights_projector.rs | `getSpotAttenuation()`'s `If( w > 0 )` assignment is a `select`, the same value (TRS35) |
| `RectAreaLightNode` | Present | set_ltc / ltc (src/lights/rect_area.rs:46); light_half_width / light_half_height (src/nodes/tsl.rs); Physical::direct_rect_area (src/materials/physical.rs:769); VolumetricLightingModel::direct_rect_area (src/materials/volume.rs) | webgpu_lights_rectarealight (locally graded on Metal, TRS35); webgpu_volume_lighting_rectarea (locally graded on Metal, TRS37) | the half extents are computed on the CPU in the renderer's light gather, as `RectAreaLightNode.update()` does; the LTC tables are held as the float pair (TRS35) |
| `ShadowBaseNode` | Present | shadow_node (src/materials/phong.rs:171) | webgpu_shadowmap | role merged into ShadowNode |
| `ShadowNode` | Present | shadow_node (src/materials/phong.rs:171), shadow_filter.rs | webgpu_shadowmap, tests/nodes_shadow_filters.rs |  |
| `SpotLightNode` | Present | setup_light Spot arm (src/materials/phong.rs) | webgpu_shadowmap, webgpu_shadowmap_vsm; webgpu_lights_projector (`light.colorNode( lightCoord )`, TRS35); webgpu_volume_lighting (locally graded on Metal, TRS37: the held shadow); tests/lights_spot_map.rs | the `colorNode` branch of `setupDirect()` is ported (TRS35); a mapped spot light's shadow is held in a private var assigned inside the `inSpotLightMap` arm, which both arms read, as three's builder keeps the var it built in the first arm (TRS37) |
| `BitcastNode` | Present | bitcast / float_bits_to_int (src/nodes/tsl/wrappers.rs:454,475) | tests/nodes_tsl_batch.rs |  |
| `BitcountNode` | Present | count_one_bits (src/nodes/tsl/wrappers.rs:1114) | tests/nodes_tsl_batch.rs |  |
| `ConditionalNode` | Present | Node::Select/IfVar (src/nodes/node.rs:1624,1590), select (src/nodes/tsl.rs:1835) | webgpu_compute_points |  |
| `MathNode` | Present | Node::Math (src/nodes/node.rs:1421) | all *_wgsl gates |  |
| `OperatorNode` | Present | Node::Op (src/nodes/node.rs:1410) | all *_wgsl gates |  |
| `PackFloatNode` | Present | pack_snorm_2x16 … unpack_unorm_4x8 (src/nodes/tsl/wrappers.rs:589), generate_packing (src/nodes/builder.rs) | tests/nodes_tsl_batch.rs |  |
| `Packed4x8IntegerNode` | Present | pack_4x_i8 … dot_4i8_packed (src/nodes/tsl/wrappers.rs:614), generate_packing (src/nodes/builder.rs) | tests/nodes_tsl_batch.rs | native builtins only; the no-feature emulation is not ported |
| `UnpackFloatNode` | Present | unpack_snorm_2x16 … unpack_unorm_4x8 (src/nodes/tsl/wrappers.rs:589), generate_packing (src/nodes/builder.rs) | tests/nodes_tsl_batch.rs |  |
| `GLSLNodeParser` | N.A. | — | — | GLSL-only |
| `PMREMNode` | Present | pmrem_texture (src/nodes/pmrem_node.rs:157) | tests/pmrem*.rs, webgpu_pmrem_scene, webgpu_cubemap_dynamic (graded on Metal, TRS3) | rebuilt when the source cube's pmremVersion moves (tests/pmrem_dynamic_cube.rs) |
| `ArrayElementNode` | Present | Node::Element (src/nodes/node.rs:1460), element (src/nodes/tsl.rs:1796) | webgpu_compute_points |  |
| `ConvertNode` | Present | Node::Cast (src/nodes/node.rs:1439), convert_type (src/nodes/tsl/wrappers.rs:77) | all *_wgsl gates |  |
| `CubeMapNode` | Present | from_equirectangular_texture (src/renderer/cube_render_target.rs:61) | webgpu_materials_envmaps |  |
| `DebugNode` | Present | Node::Debug (src/nodes/node.rs:1858), debug (src/nodes/tsl/utils.rs:125) | tests/nodes_tsl_batch.rs |  |
| `EventNode` | Partial | EventNode / on_*_update (src/nodes/tsl/utils.rs:263), on_before_render (src/renderer/render_pipeline.rs:89) | tests/nodes_frame.rs, tests/renderer_pipeline_hooks.rs | callbacks get the Renderer, not the NodeFrame; the render-pipeline events are pipeline methods |
| `FlipNode` | Present | flip_y (src/nodes/tsl.rs:1859) | webgpu_materials |  |
| `FunctionOverloadingNode` | Partial | by_position (src/nodes/mx_noise.rs:833) | tests/nodes_mx_noise.rs | internal MaterialX use only; no overloadingFn() |
| `JoinNode` | Present | Node::Join (src/nodes/node.rs:1453), vec4 (src/nodes/tsl.rs:298) | all *_wgsl gates |  |
| `LoopNode` | Present | Node::Loop (src/nodes/node.rs:1530), loop_index (src/nodes/tsl.rs:4266), loop_update (a string `update`, TRS44); Node::While, loop_while (TRS45) | webgpu_volume_perlin, webgpu_tsl_raging_sea; tests/renderer_bitonic_sort.rs (`'<<= 1'` and `'>>= 1'` counted, TRS44); webgpu_compute_reduce (locally graded on Metal, canvas only, TRS45: `isWhile` and `j <<= subgroupSizeLog`, tests/nodes_compute_reduce_wgsl.rs) | `Loop( boolNode, … )` is `while ( cond )` (docs/nodes.md §97) |
| `MaxMipLevelNode` | Present | max_mip_level (src/nodes/tsl.rs:4432) | tests/nodes_tsl_batch.rs | a live object uniform, read when the buffer is written |
| `MemberNode` | Present | Node::StructMember (src/nodes/node.rs:1636), .get (src/nodes/tsl.rs:3904) | webgpu_struct_drawindirect |  |
| `ReflectorNode` | Present | ReflectorNode (src/nodes/reflector_node.rs:186) | webgpu_mirror, webgpu_ocean; tests/nodes_water_wgsl.rs (Water2Mesh); webgpu_reflection_roughness (generateMipmaps, graded on Metal, TRS3); webgpu_reflection_blurred (`depth`, `getDepthNode()`, `sample( uv )`, graded on Metal, TRS11); tests/nodes_reflector_depth.rs |  |
| `RotateNode` | Present | rotate (src/nodes/tsl.rs:733) | tests/nodes_tsl_batch.rs, webgpu_layers |  |
| `RTTNode` | Present | rtt (src/nodes/display/rtt.rs:73), rtt_with_options | webgpu_procedural_texture; webgpu_postprocessing_fog (an `UnsignedByteType` `RedFormat` target at `resolutionScale` 0.4, graded on Metal, TRS28); src/nodes/display/rtt.rs tests (the options' type, format and floored size) | `rtt( node, width, height, options )`'s options are `RttOptions` (type, red format, resolution scale); a fixed width and height are not ported |
| `SampleNode` | Partial | SampleNode, sample (src/nodes/tsl/utils.rs:146,202) | tests/nodes_tsl_batch.rs | `convert_to_texture` draws it into an RTT where three returns it unchanged (docs/nodes.md §70.4) |
| `SetNode` | Partial | set_z (src/nodes/tsl.rs:1779) | webgpu_depth_texture | only .set_z; no general set() |
| `SplitNode` | Present | Node::Swizzle (src/nodes/node.rs:1430) | all *_wgsl gates | a whole-vector swizzle collapses into its node at construction, except `saturation()`'s shared `.rgb`, whose suffix the builder drops as `SplitNode.generate()` does (docs/nodes.md §89.2) |
| `StorageArrayElementNode` | Present | StorageArray.element (src/nodes/tsl.rs:3644), StorageArray::element_member | webgpu_compute_points; webgpu_compute_water (`ducks.element( i ).get( 'position' )` in a kernel and a vertex stage; tests/renderer_compute_water.rs reads the kernel's ducks back against the CPU) |  |
| `PhongLightingModel` | Present | brdf_blinn_phong (src/materials/phong.rs:90) | webgpu_lights_phong |  |
| `PhysicalLightingModel` | Partial | direct_light (src/materials/physical.rs:915) | webgpu_lights_physical, webgpu_loader_gltf, tests/nodes_display_wgsl.rs (ssr_denoise_page_floor); webgpu_lights_rectarealight (`directRectArea`, src/materials/physical.rs:769, locally graded on Metal, TRS35); tests/materials_retroreflection.rs and webgpu_materials_retroreflection (the retroreflective lobe, src/materials/physical.rs:844, graded on Metal, TRS27) | dispersion's three-IOR refraction on webgpu_loader_gltf_dispersion (graded on Metal, TRS3); no direct anisotropic GGX; iridescence on webgpu_loader_gltf_iridescence (graded, docs/nodes.md §95); `webgpu_postprocessing_ssr_denoise`'s `indirectSpecular` patch is `MeshBasicNodeMaterial::environment_specular`, set per material (docs/nodes.md §89.2) |
| `NodeUtils` | Present | align_of/size_of (src/nodes/wgsl.rs:453,463), CacheKey (src/nodes/builder.rs:409) | all *_wgsl gates | role only |

## addons/controls

11 rows: 1 Present, 6 Partial, 4 Absent, 0 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `ArcballControls` | Absent | — | — |  |
| `DragControls` | Absent | — | — |  |
| `FirstPersonControls` | Present | addons::controls::FirstPersonControls (src/addons/controls/first_person_controls.rs:53) | tests/addons_first_person_controls.rs (three's class under node, 7 scenarios, 1e-9) | DOM listener bookkeeping (connect/disconnect/dispose, contextmenu) replaced by input methods; see docs/controls.md |
| `FlyControls` | Partial | addons::controls::FlyControls (src/addons/controls/fly_controls.rs:88) | tests/addons_fly_controls.rs (three's class under node, 5 scenarios, 1e-9) | no change event (update() returns its condition); DOM listener bookkeeping replaced by input methods; the `domElement === document` branch of _getContainerDimensions (window.innerWidth/innerHeight, zero offset) dropped, the host passes the size via set_element_size |
| `MapControls` | Partial | three_rs_controls::MapControls (addons/controls/src/map_controls.rs:216) | addons/controls unit tests | own ground-grab design, not a port; JS preset (OrbitControls screenSpacePanning=false, LEFT=PAN) not provided |
| `OrbitControls` | Partial | addons::controls::OrbitControls (src/addons/controls/orbit_controls.rs:209) | tests/addons_orbit_controls.rs; webgpu_loader_gltf et al. | no touch gestures, no OrthographicCamera branch, no change/start/end events |
| `PointerLockControls` | Absent | — | — |  |
| `TrackballControls` | Absent | — | — |  |
| `TransformControls` | Partial | addons::controls::TransformControls (src/addons/controls/transform_controls.rs:1151) | tests/addons_transform_controls.rs (three's class under node, 18 scenarios, 1e-9; gizmo graph compared node for node) | drag math and gizmo/picker/helper graph match three; `toneMapped: false` dropped (no tone-mapping switch on the port's materials); `enabled`, `show*`, `min*`/`max*` are plain fields that dispatch no `-changed`/`change`; events returned as values, DOM listeners replaced by input methods, the host calls update(camera) where three's renderer runs the helper's updateMatrixWorld; see docs/controls.md |
| `TransformControlsGizmo` | Partial | built by addons::controls::TransformControls, the first child of get_helper() (private `Gizmo`, src/addons/controls/transform_controls.rs:502) | tests/addons_transform_controls.rs (the_gizmo_graph_is_three_js_graph: groups and handles node for node; per-frame placement, visibility and highlight in the 18 scenarios) | not a public type; its updateMatrixWorld override is part of TransformControls::update(camera); `toneMapped: false` dropped (no tone-mapping switch on the port's materials) |
| `TransformControlsPlane` | Partial | built by addons::controls::TransformControls, the second child of get_helper() (src/addons/controls/transform_controls.rs:1273) | tests/addons_transform_controls.rs (the_gizmo_graph_is_three_js_graph for its material and geometry; its orientation after every scenario step, its world matrix on marked steps) | not a public type; its updateMatrixWorld override is part of TransformControls::update(camera); `toneMapped: false` dropped |

## addons/loaders

71 rows: 14 Present, 6 Partial, 51 Absent, 0 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `3DMLoader` | Absent | — | — |  |
| `3MFLoader` | Absent | — | — |  |
| `AMFLoader` | Absent | — | — |  |
| `BVHLoader` | Absent | — | — |  |
| `ColladaLoader` | Absent | — | — |  |
| `DDSLoader` | Absent | — | — |  |
| `DRACOLoader` | Partial | loaders::draco (src/loaders/draco.rs:1, doc(hidden)) | tests/gltf_draco.rs | glTF-driven half only; no standalone .drc load/parse to BufferGeometry |
| `EXRLoader` | Partial | ExrLoader (src/loaders/exr_loader.rs, src/loaders/exr_piz.rs) | tests/exr_loader.rs (byte oracle against three's own EXRLoader under node, every `.exr` in three's examples as half and as float, all three matched to the byte: `040full.exr`, ZIP of FLOAT; `memorial.exr` and `piz_compressed.exr`, PIZ of HALF, TRS48); webgpu_materials_matcap (locally graded on Metal, TRS34); webgl_loader_texture_exr (the WebGL column, TRS48) | ZIP and PIZ compression (TRS48: the range bitmap, the Huffman stream and the Haar wavelet of `uncompressPIZ`), FLOAT and HALF channels, HALF/FLOAT output, scanline single-part RGBA files; NO_COMPRESSION, RLE, ZIPS, PXR24, B44, B44A, DWAA, DWAB, UINT channels, luminance images, tiled and multi-part files refused with `Error::UnsupportedFormat` (TRS34) |
| `FBXLoader` | Partial | loaders::FbxLoader, Fbx, parse_fbx_tree (src/loaders/fbx_loader.rs:1354) | tests/loaders_fbx.rs (three's loader under node via tools/fbx_reference.mjs over every FBX file the checkout ships, binary and ASCII, skinned, morphing and animated, and one synthetic ASCII file: the tree with every transform and world matrix, geometry, materials and their maps, skeletons, lights, cameras and clips; 14 files graded, `nurbs.fbx` refused by name); webgpu_materials_sss (stanford-bunny.fbx, graded) | NURBS curves refused (`NURBSCurve` is not ported); a `ReflectionColor` map is not carried (the port's `envMap` is a cube texture); a texture that cannot be read is a 1 x 1 white placeholder; a camera with no aspect gets 1 (three: the window's); `load()` is synchronous; no `LoadingManager` (TRS9) |
| `FontLoader` | Present | FontLoader, Font (src/loaders/font_loader.rs:14) | tests/geometries_shape_oracle.rs; webgpu_materials_toon |  |
| `GCodeLoader` | Absent | — | — |  |
| `GLTFGaussianSplatLoaderExtension` | Absent | — | — |  |
| `GLTFLoader` | Partial | GltfLoader (src/loaders/gltf_loader.rs:616) | tests/gltf_loader.rs, gltf_draco.rs, gltf_meshopt.rs, gltf_extensions.rs, gltf_animation_pointer.rs; webgpu_loader_gltf; gltf_authored_shot (the fork's own scene, TRS40) | no AVIF, primitive modes/dedup; a node's own KHR_node_visibility is not read, as three r187's loader does not read it. KHR_node_visibility through KHR_animation_pointer (TRS46): `/nodes/<i>/extensions/KHR_node_visibility/visible` with an `UNSIGNED_BYTE` output is a boolean track on `visible` (looks_like_bool, src/loaders/gltf_animation_pointer.rs; `NodeProperty::Visible` in src/animation/object3d_target.rs, which a plain `<node>.visible` boolean track binds too), held to the plugin's tracks by tests/gltf_animation_pointer.rs; the port hides the node, where three's mixer sets `visible` to the numbers 1 and 0 and its renderers, testing `=== false`, never hide it. KHR_animation_pointer (TRS43): pointer channels become material, light, camera and node tracks as three's `webgl_loader_gltf_animation_pointer` page gets them from the `@needle-tools/three-animation-pointer` 1.0.7 plugin (map_pointer, pointer_tracks, GltfPointerTargets in src/loaders/gltf_animation_pointer.rs; the binding through `SceneResolver`'s `PointerResolver`), `Gltf::animated_camera` for a camera's animated values; a CUBICSPLINE pointer plays as a cubic spline where the plugin plays its tangents linearly; tests/gltf_animation_pointer.rs holds every track and a mixer's results to three's loader with the plugin under node (tools/gltf_animation_pointer_reference.mjs; our animation_pointer.gltf and Khronos `PotOfCoalsAnimationPointer`, cut) within 1e-6. EXT_mesh_gpu_instancing (TRS40): an instanced node's meshes become `InstancedMesh`es from the instance TRS and `_COLOR_0` (instanced_payload, :1462), and (TRS43) every other instance attribute an instanced attribute on a copy of the geometry, held to three by tests/gltf_extensions.rs over our extensions.gltf and Khronos `SimpleInstancing`; (TRS58) the instanced mesh's material goes through `assignFinalMaterial`'s derivative-tangent flip a second time, as three's `createNodeMesh` does, so a mesh with no tangents keeps `normalScale ( 1, 1 )` instanced and `( 1, -1 )` plain (tests/gltf_normal_scale.rs, against three's loader under node; webgl_loader_gltf_instancing, the WebGL column). Cameras, `KHR_lights_punctual` and `CUBICSPLINE` (TRS40): `loadCamera` (perspective and orthographic, three's `\|\|` fallbacks) as `GltfCamera` (src/loaders/gltf_camera.rs:32) in `gltf.cameras` / `scene_cameras`, `GLTFLightsExtension` (load_light, src/loaders/gltf_camera.rs:194: spot cones as angle and penumbra, range as distance, the target child at (0, 0, -1)), a node with a mesh and a camera or light becoming a `Group` of them, `_instance_<n>` clones of a shared camera or light (a clone's target a copy outside the tree), and `GLTFCubicSplineInterpolant` (src/math/interpolants/gltf_cubic_spline.rs:19, its quaternion variant normalised) on a track three builds the same way; tests/gltf_extensions.rs holds node, camera, light and track values and a mixer's poses to three's loader under node (tools/gltf_extensions_reference.mjs; our extensions.gltf, Khronos `Cameras`, `LightsPunctualLamp` (lights only) and `InterpolationTest`, and the shot's file) within 1e-6. Names (TRS25, after upstream #375): `createUniqueName()`'s counter from `_1`, reserved in three's order (scenes and their trees, animation targets, then meshes, cameras and lights as loaded; reserve_names, :1746), an unnamed node named by its single primitive (`mesh_<i>` fallback), one unique name per primitive of a multi-primitive mesh and `_instance_<n>` per use of a shared mesh; tests/gltf_loader.rs names_match_three against three's loader under node over five documents; `scene_resolver_for` (:541) for a mixer on a sub-tree. KHR_materials_dispersion: webgpu_loader_gltf_dispersion (graded on Metal, TRS3); KHR_materials_iridescence: tests/gltf_loader.rs iridescence_lamp_materials, webgpu_loader_gltf_iridescence; KHR_materials_unlit is a basic material (build_unlit_material, src/loaders/gltf_loader.rs:2957; tests/gltf_loader.rs coffee_mug_unlit_material) |
| `GaussianSplatPLYLoader` | Absent | — | — |  |
| `HDRCubeTextureLoader` | Present | HdrCubeTextureLoader (src/loaders/hdr_cube_texture_loader.rs:38) | tests/hdr_loader.rs; webgpu_pmrem_cubemap |  |
| `HDRLoader` | Present | HdrLoader (src/loaders/hdr_loader.rs:75) | tests/hdr_loader.rs (bit-exact oracle); webgpu_pmrem_test |  |
| `IESLoader` | Present | loaders::IesLoader, IesLamp (src/loaders/ies_loader.rs:88, 96) | tests/loaders_ies.rs (three's loader under node via tools/ies_reference.mjs: the checkout's 4 profiles and 10 synthetic ones, each in the 3 types, exact); webgpu_lights_ies_spotlight | `load()` is synchronous; three's module-private `IESLamp` is exported as `IesLamp` (TRS8) |
| `KMZLoader` | Absent | — | — |  |
| `KSPLATLoader` | Absent | — | — |  |
| `KTX2Loader` | Present | Ktx2Loader (src/loaders/ktx2_loader.rs:103) | tests/ktx2_loader.rs (byte oracle over five device profiles: none, BC, ASTC, ETC2, and since TRS32 the three at once as Apple silicon presents them, where the worker's priorities pick ETC1 for ETC1S and ASTC 4x4 for UASTC); webgpu_loader_gltf_compressed; webgpu_loader_texture_ktx2 (locally graded on its canvas alone since TRS39: three's canvas to the bit on Metal, TRS32) | cube/3D results parse but into_texture refuses them (no renderer path) |
| `KTXLoader` | Absent | — | — |  |
| `LDrawLoader` | Absent | — | — |  |
| `LUT3dlLoader` | Present | Lut3dlLoader (src/loaders/lut_3dl_loader.rs:49) | tests/loaders_lut.rs (byte oracle against three's parse under node); webgpu_postprocessing_3dlut | synchronous load(); setType() refuses types other than UnsignedByte/Float |
| `LUTCubeLoader` | Present | LutCubeLoader (src/loaders/lut_cube_loader.rs:58) | tests/loaders_lut.rs (byte oracle against three's parse under node); webgpu_postprocessing_3dlut (graded) | synchronous load(); setType() refuses types other than UnsignedByte/Float |
| `LUTImageLoader` | Present | LutImageLoader (src/loaders/lut_image_loader.rs:52) | tests/loaders_lut.rs (byte oracle against three's loader in Chrome, flip off and on); webgpu_postprocessing_3dlut | an image with fewer than size slices of size² texels is refused in load() rather than left to fail at the upload; a longer one is cut to the size³ texels three's upload reads |
| `LWOLoader` | Absent | — | — |  |
| `MD2Loader` | Absent | — | — |  |
| `MDDLoader` | Absent | — | — |  |
| `MTLLoader` | Absent | — | — |  |
| `MaterialXLoader` | Partial | MaterialXLoader (src/addons/materialx_loader/mod.rs), its XML reader (src/addons/materialx_loader/xml.rs) | tests/materialx_loader.rs (every document of three's `examples/materialx/` translated as three's loader translates it under node: the log, the materials, `transparent`, `side` and every surface slot; tools/materialx_reference.mjs); webgpu_loader_materialx (graded on Metal since TRS49: 0 of 100000, and 0 against three's own frame; `#[ignore]`d at 99 and 101 in TRS47 and TRS48) | node slots for colour, opacity, roughness, metalness, normal, emissive and position only: the other physical slots take a document's constants, and a node graph into one is logged `port-unwired`; no matrix inputs or matrix nodes, hex-tiled or glTF texture nodes, `switch`, `range`, `remap`, `artistic_ior`, `.mtlx.zip` archives or `interfaceValidator`; vector displacement along the normal only |
| `NRRDLoader` | Absent | — | — |  |
| `OBJLoader` | Partial | ObjLoader (src/loaders/obj_loader.rs:67) | tests/loaders_obj.rs (byte oracle against three's parse under node); webgpu_postprocessing_outline (graded) | faces only: `l`/`p` elements and the points fallback are refused; no setMaterials (no MTLLoader); usemtl names not carried onto materials |
| `PCDLoader` | Absent | — | — |  |
| `PDBLoader` | Absent | — | — |  |
| `PLYLoader` | Present | PlyLoader (src/loaders/ply_loader.rs:33) | tests/loaders_ply.rs (three's loader under node via tools/ply_reference.mjs over every PLY file the checkout ships, ASCII and binary both endians, and five synthetic files; arrays, sums and samples exact, floats to f32); webgpu_lights_spotlight (Lucy100k.ply, graded) | `double` properties land in an F32 array, as every other float; `load()` is synchronous and returns the geometry; no `LoadingManager` |
| `PVRLoader` | Absent | — | — |  |
| `RGBELoader` | Present | HdrLoader (src/loaders/hdr_loader.rs:75) | tests/hdr_loader.rs | deprecated alias of HDRLoader (r180); no RgbeLoader alias, use HdrLoader |
| `SPLATLoader` | Present | SplatLoader (src/loaders/splat_loader.rs) | tests/loaders_splat.rs (three's loader under node via tools/splat_reference.mjs: `millipede.splat` and a synthetic three-row file, every attribute's sum and samples; the length refusal); webgpu_gaussian_splat's other source | `load()` is synchronous; added in TRS26 |
| `SPZLoader` | Present | SpzLoader (src/loaders/spz_loader.rs) | tests/loaders_splat.rs (three's loader under node via tools/splat_reference.mjs: `lion.v3.spz`, `tomatoes.v4.spz` and five synthetic files, versions 1 to 4, harmonics of degree 0 to 4 stored, LOD flag; the version and length refusals); webgpu_gaussian_splat (graded on Metal, TRS26, 0 of 100000) | gzip by miniz_oxide, v4's zstd streams by ruzstd (the KTX2 loader's decoder); the gzip trailer is not checked, as fflate's `gunzipSync` does not; `load()` is synchronous; added in TRS26 |
| `STLLoader` | Absent | — | — |  |
| `SVGLoader` | Absent | — | — |  |
| `TDSLoader` | Absent | — | — |  |
| `TGALoader` | Absent | — | — |  |
| `TIFFLoader` | Absent | — | — |  |
| `TTFLoader` | Absent | — | — | sdf-text reads TTF via ttf-parser but is not a TTFLoader |
| `USDLoader` | Absent | — | — |  |
| `USDZLoader` | Absent | — | — |  |
| `UltraHDRLoader` | Present | UltraHdrLoader (src/loaders/ultra_hdr_loader.rs:190) | webgpu_loader_gltf, webgpu_custom_fog_background; webgl_loader_texture_ultrahdr (WebGL column, TRS48, 27 of 100000; 6 since TRS58) | ICC profile ignored (as upstream) |
| `VOXLoader` | Absent | — | — |  |
| `VRMLLoader` | Absent | — | — |  |
| `VTKLoader` | Absent | — | — |  |
| `XYZLoader` | Absent | — | — |  |
| `ColladaComposer` | Absent | — | — |  |
| `ColladaParser` | Absent | — | — |  |
| `IFFParser` | Absent | — | — |  |
| `LWO2Parser` | Absent | — | — |  |
| `LWO3Parser` | Absent | — | — |  |
| `MaterialXArchive` | Absent | — | — |  |
| `MaterialXDocument` | Absent | — | — |  |
| `MaterialXHextile` | Present | addons::materialx_hextile::{mx_hextile_coord, mx_hextile_compute_blend_weights} (src/addons/materialx_hextile.rs) | webgpu_materialx_noise (the hex-tiled checkerboard, TRS38) | node for node; the derivatives (`ddx` / `ddy`) are built but no ported page reads them |
| `MaterialXInterfaceValidation` | Absent | — | — |  |
| `MaterialXLog` | Absent | — | — |  |
| `MaterialXNodeInterfaceRegistry` | Absent | — | — |  |
| `MaterialXNodeLibrary` | Absent | — | — |  |
| `MaterialXSurfaceMappings` | Absent | — | — |  |
| `MaterialXUtils` | Absent | — | — |  |
| `MaterialXCompileRegistry` | Absent | — | — |  |
| `MaterialXParser` | Absent | — | — |  |
| `USDAParser` | Absent | — | — |  |
| `USDCParser` | Absent | — | — |  |
| `USDComposer` | Absent | — | — |  |

## addons/postprocessing

30 rows: 0 Present, 0 Partial, 0 Absent, 30 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `AfterimagePass` | N.A. | — | — | WebGL composer; AfterimagePass -> AfterImageNode afterImage(): Present; after_image (src/nodes/display/after_image.rs:37); tests/nodes_display_wgsl.rs; webgpu_postprocessing_afterimage (locally graded on Metal, TRS33) |
| `BloomPass` | N.A. | — | — | WebGL composer; BloomPass -> nearest BloomNode bloom(): Present; bloom (src/nodes/display/bloom.rs:219); webgpu_postprocessing_bloom |
| `BokehPass` | N.A. | — | — | WebGL composer; BokehPass -> DepthOfFieldNode dof(): Present |
| `ClearPass` | N.A. | — | — | WebGL composer; ClearPass -> no TSL node (renderer clear / autoClear): Present; Renderer clear (src/renderer); webgpu_postprocessing_masking |
| `CubeTexturePass` | N.A. | — | — | WebGL composer; CubeTexturePass -> no TSL node (scene.background cube): Present; CubeTexture background; webgpu_materials_envmaps |
| `DotScreenPass` | N.A. | — | — | WebGL composer; DotScreenPass -> DotScreenNode dotScreen(): Present; dot_screen (src/nodes/display/dot_screen.rs:15); tests/nodes_display_wgsl.rs; webgpu_postprocessing (locally graded on Metal, TRS33) |
| `EffectComposer` | N.A. | — | — | WebGL composer; EffectComposer -> RenderPipeline (core): Present; RenderPipeline (src/renderer/render_pipeline.rs:31); webgpu_postprocessing_masking |
| `FXAAPass` | N.A. | — | — | WebGL composer; FXAAPass -> FXAANode fxaa(): Present; fxaa (src/nodes/display/fxaa.rs:26); webgpu_postprocessing_fxaa |
| `FilmPass` | N.A. | — | — | WebGL composer; FilmPass -> FilmNode film(): Present (supplementary tsl/display table) |
| `GTAOPass` | N.A. | — | — | WebGL composer; GTAOPass -> GTAONode ao(): Present; GtaoNode (src/nodes/display/gtao.rs:70); webgpu_postprocessing_ao (graded on Metal) |
| `GlitchPass` | N.A. | — | — | WebGL composer; GlitchPass -> no TSL counterpart: Absent |
| `HalftonePass` | N.A. | — | — | WebGL composer; HalftonePass -> no TSL node (inline TSL in webgpu_tsl_halftone, graded); webgpu_tsl_halftone |
| `LUTPass` | N.A. | — | — | WebGL composer; LUTPass -> Lut3DNode lut3D(): Present; lut_3d (src/nodes/display/lut_3d.rs:17); webgpu_postprocessing_3dlut |
| `MaskPass` | N.A. | — | — | WebGL composer; MaskPass -> pass().a mix pattern: Present; PassNode (src/renderer/pass.rs:54); webgpu_postprocessing_masking |
| `OutlinePass` | N.A. | — | — | WebGL composer; OutlinePass -> OutlineNode outline(): Present; outline (src/nodes/display/outline.rs:100); webgpu_postprocessing_outline |
| `OutputPass` | N.A. | — | — | WebGL composer; OutputPass -> renderOutput() (core): Present; render_output (src/materials/node_material.rs:1040); webgpu_postprocessing_bloom_emissive |
| `Pass` | N.A. | — | — | WebGL composer; Pass -> PassNode/TempNode (core): Present; PassNode (src/renderer/pass.rs:54); webgpu_postprocessing_masking |
| `RenderPass` | N.A. | — | — | WebGL composer; RenderPass -> pass(scene,camera) (core): Present; pass (src/renderer/pass.rs:117); webgpu_postprocessing_masking |
| `RenderPixelatedPass` | N.A. | — | — | WebGL composer; RenderPixelatedPass -> PixelationPassNode pixelationPass(): Present; pixelation_pass (src/nodes/display/pixelation_pass.rs:35); tests/nodes_display_wgsl.rs; webgpu_postprocessing_pixel (locally graded on Metal, TRS33) |
| `RenderTransitionPass` | N.A. | — | — | WebGL composer; RenderTransitionPass -> TransitionNode transition(): Present; transition (src/nodes/display/transition.rs:17); webgpu_postprocessing_transition |
| `SAOPass` | N.A. | — | — | WebGL composer; SAOPass -> SSAONode ssao(): Present; ssao (src/nodes/display/ssao.rs:55); GTAONode ao(): Present |
| `SMAAPass` | N.A. | — | — | WebGL composer; SMAAPass -> SMAANode smaa(): Present; smaa (src/nodes/display/smaa.rs:72); webgpu_postprocessing_ssr; webgpu_postprocessing_smaa (locally graded on Metal, TRS33) |
| `SSAARenderPass` | N.A. | — | — | WebGL composer; SSAARenderPass -> SSAAPassNode ssaaPass(): Present; SsaaPassNode (src/renderer/ssaa_pass.rs:130); webgpu_postprocessing_ssaa |
| `SSAOPass` | N.A. | — | — | WebGL composer; SSAOPass -> SSAONode ssao(): Present; ssao (src/nodes/display/ssao.rs:55); webgpu_postprocessing_ao's SSAO mode (ungraded) |
| `SSRPass` | N.A. | — | — | WebGL composer; SSRPass -> SSRNode ssr(): Present; ssr (src/nodes/display/ssr.rs:175); webgpu_postprocessing_ssr |
| `SavePass` | N.A. | — | — | WebGL composer; SavePass -> no TSL node (rtt()/convertToTexture()): Present; rtt (src/nodes/display/rtt.rs:73); webgpu_postprocessing_anamorphic |
| `ShaderPass` | N.A. | — | — | WebGL composer; ShaderPass -> no TSL node (Fn on RenderPipeline.outputNode): Present; RenderPipeline (src/renderer/render_pipeline.rs:31); webgpu_postprocessing_radial_blur |
| `TAARenderPass` | N.A. | — | — | WebGL composer; TRAANode traa() is the WebGPU counterpart (Present) |
| `TexturePass` | N.A. | — | — | WebGL composer; TexturePass -> no TSL node (texture() in outputNode): Present; RenderPipeline (src/renderer/render_pipeline.rs:31); webgpu_postprocessing_masking |
| `UnrealBloomPass` | N.A. | — | — | WebGL composer; UnrealBloomPass -> BloomNode bloom(): Present; bloom (src/nodes/display/bloom.rs:219); webgpu_postprocessing_bloom |

## addons/other

156 rows: 61 Present, 8 Partial, 61 Absent, 26 N.A.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `BoxLineGeometry` | Absent | — | — |  |
| `ConvexGeometry` | Absent | — | — |  |
| `DecalGeometry` | Absent | — | — |  |
| `LoftGeometry` | Present | addons::loft_geometry::loft_geometry (src/addons/loft_geometry.rs), LoftOptions | tests/addons_loft_geometry.rs (three's own class run under node over eight inputs, `tools/loft_geometry_reference.mjs`, every array within 1e-6; the closed seam's shared normal); webgpu_geometry_loft (graded on Metal, TRS21, 0 of 100000) | returns the `BufferGeometry` beside its `parameters`; a cap triangulates a copy of its contour, where three hands `triangulateShape()` the contour itself (which drops a last point equal to the first, and three's loop then reads past it) (TRS21) |
| `ParametricFunctions` | Absent | — | — |  |
| `ParametricGeometry` | Absent | — | — |  |
| `RoundedBoxGeometry` | Present | rounded_box_geometry (src/geometries/rounded_box.rs:98) | tests/geometry/rounded_box.rs (bit-exact) |  |
| `TeapotGeometry` | Present | teapot_geometry (src/geometries/teapot.rs:105) | tests/geometry/teapot.rs; webgpu_materials |  |
| `TextGeometry` | Present | text_geometry, TextGeometryOptions (src/addons/text_geometry.rs:51) | tests/geometries_shape_oracle.rs; webgpu_materials_toon |  |
| `Line2` | N.A. | — | — | WebGL-only; LineMaterial GLSL pairing, webgpu/Line2 is the port; counterpart addons::lines::Line2 (src/addons/lines.rs:250) |
| `LineGeometry` | Partial | addons::lines::LineGeometry (src/addons/lines.rs:173) | tests/nodes_line2_layout.rs; webgpu_lines_fat | no setFromPoints, fromLine |
| `LineMaterial` | N.A. | — | — | GLSL-only; Line2NodeMaterial is the WebGPU counterpart (dashes ported in TRS64); counterpart Line2NodeMaterial (src/materials/mod.rs:1490) |
| `LineSegments2` | N.A. | — | — | WebGL-only; webgpu/LineSegments2 is the port; counterpart addons::lines::LineSegments2 (src/addons/lines.rs:288) |
| `LineSegmentsGeometry` | Partial | addons::lines::LineSegmentsGeometry (src/addons/lines.rs:37), from_wireframe_geometry (127) | tests/addons_lines_raycast.rs; webgpu_lines_fat_raycasting, webgpu_lines_fat_wireframe | no fromEdgesGeometry/fromMesh/fromLineSegments, applyMatrix4, toJSON |
| `Wireframe` | N.A. | — | — | WebGL-only; no WebGPU Wireframe either |
| `WireframeGeometry2` | Present | addons::lines::WireframeGeometry2 (src/addons/lines.rs:250) | webgpu_lines_fat_wireframe (graded on Metal, TRS8) | (TRS8) |
| `Line2` | Present | addons::lines::Line2 (src/addons/lines.rs:250) | webgpu_lines_fat, webgpu_lines_fat_raycasting |  |
| `LineSegments2` | Present | addons::lines::LineSegments2 (src/addons/lines.rs:288), LineSegments2::compute_line_distances (307) | tests/addons_lines_raycast.rs, tests/nodes_line2_dashes.rs (line_distances_run_on_across_the_joins), tests/line2_dashes_frames.rs; webgpu_lines_fat_raycasting | `computeLineDistances()` (cumulative `instanceDistanceStart` / `End`) ported in TRS64; #5 |
| `Wireframe` | Present | addons::lines::Wireframe (src/addons/lines.rs:271), Wireframe::compute_line_distances (280) | webgpu_lines_fat_wireframe (graded on Metal, TRS8); tests/line2_dashes_frames.rs (dashed) | the WebGPU `Wireframe`; its `computeLineDistances()` fills `instanceDistanceStart` / `End` (TRS8; since TRS64 through `LineSegments2::compute_line_distances`, which it extends) |
| `GaussianSplat` | Present | addons::objects::GaussianSplat (src/addons/objects/gaussian_splat.rs) | webgpu_gaussian_splat (graded on Metal, TRS26, 0 of 100000: 195099 splats, harmonics of degree 2) | the WebGPU path (harmonics precomputed by a compute pass); no `onBeforeRender` hook, so the page calls `update_sort()` / `before_render()`; not frustum-culled (the port culls by the geometry's sphere, three by the splats'); `raycast()` not ported; added in TRS26 |
| `GroundedSkybox` | Present | grounded_skybox, grounded_skybox_geometry (src/addons/grounded_skybox.rs:91,46) | tests/addons_grounded_skybox.rs (three's class under node via tools/grounded_skybox_reference.mjs: a small sphere whole and the page's numbers sampled, and the three refusals) | a function returning the mesh, not a class; the refusal is an `Err(NotPositive)` with three's message |
| `getGroundProjectedNormal` | Present | get_ground_projected_normal (src/addons/grounded_skybox.rs:113) | webgpu_materials_envmaps_groundprojected (graded on Metal, 0 of 100000) | `examples/jsm/tsl/utils/GroundedSkybox.js` (r187); added to the matrix in TRS6 |
| `softParticles` | Present | soft_particles, SoftParticles, contrast_curve (src/addons/soft_particles.rs:69,44,21) | tests/addons_soft_particles.rs (contrastCurve a WGSL fn, the depth read, the sprite's one `v_positionView`); webgpu_particles_soft (graded on Metal, 0 of 100000; TRS7) | `examples/jsm/tsl/utils/SoftParticles.js` (r187); added to the matrix in TRS6, its page graded in TRS7 once the `range()` buffers were filled in setup order. The `positionView` read is a deferred inline `Fn()` the builder expands in the material's position-view context |
| `Lensflare` | N.A. | — | — | WebGL-only; its WebGPU counterpart `LensflareMesh` is Present |
| `LensflareMesh` | Present | LensflareMesh, LensflareElement, LensflareState::before_render (src/addons/objects/lensflare_mesh.rs:396,50,290) | webgpu_lensflares (graded on Metal, 15 of 100000); unit tests in src/addons/objects/lensflare_mesh.rs (the patch origin, the valid-area cull, the one-time sRGB conversion, the elements' line) | `onBeforeRender()`'s mid-pass work is a plan the renderer records ahead of the mesh's draw: two framebuffer-rectangle copies and the extra draws; each element has its own `material2` copy; `element.color` is converted in place the first frame, and a page that shares the light's `Color` copies it back (`Color` is a value) |
| `MarchingCubes` | Absent | — | — |  |
| `Reflector` | N.A. | — | — | WebGL-only; TSL reflector() Present; counterpart reflector() / ReflectorNode (src/nodes/reflector_node.rs:186); webgpu_mirror |
| `ReflectorForSSRPass` | N.A. | — | — | WebGL-only (SSRPass helper) |
| `Refractor` | N.A. | — | — | WebGL-only |
| `ShadowMesh` | Absent | — | — |  |
| `Sky` | N.A. | — | — | WebGL-only; SkyMesh is the WebGPU counterpart (Present) |
| `SkyMesh` | Present | SkyMesh (src/addons/objects/sky_mesh.rs:44) | webgpu_sky (graded); tests/nodes_sky_wgsl.rs |  |
| `Water` | N.A. | — | — | WebGL-only; WaterMesh is the WebGPU counterpart (Present) |
| `Water2` | N.A. | — | — | WebGL-only; Water2Mesh is the WebGPU counterpart (Present) |
| `Water2Mesh` | Present | Water2Mesh, Water2MeshOptions (src/addons/objects/water2_mesh.rs:127) | tests/nodes_water_wgsl.rs (both flow branches against three's dumps); tests/water2_frames.rs; webgpu_water (graded on Metal, 5 of 100000; three's e2e skips the page) | the graph and mirror are made at construction, the target still added at first build (docs/nodes.md §83); normal maps required; maps not swappable; no isWater |
| `WaterMesh` | Present | WaterMesh (src/addons/objects/water_mesh.rs:119) | webgpu_ocean (graded); tests/nodes_water_wgsl.rs | the mirror is created at construction rather than at first build; its target is still added at first build, as upstream (docs/nodes.md §76) |
| `CSM` | N.A. | — | — | WebGL-only; `CSMShadowNode` is the `WebGPURenderer` form (Present); row added in TRS15 after the first extraction missed `examples/jsm/csm/` |
| `CSMFrustum` | Present | CsmFrustum::new, set_from_projection_matrix, split, to_space (src/lights/csm_shadow.rs:91,116,158,201) | tests/addons_csm.rs (every cascade's frustum and the main one, against three's own class under node to 1e-9) | the vertices are three's eight `Vector3`s, near then far; row added in TRS15 |
| `CSMHelper` | Absent | — | — | draws the frustums and the shadow bounds as lines; invisible on three's page; row added in TRS15 |
| `CSMShader` | N.A. | — | — | GLSL chunks for `CSM`; row added in TRS15 |
| `CSMShadowNode` | Present | CsmShadowNode (src/lights/csm_shadow.rs:312), LightShadow::csm, Renderer::render_csm_shadow (src/renderer/mod.rs), csm_shadow_factor (src/lights/csm_shadow.rs:716), ShadowMap::Csm | tests/addons_csm.rs (four fits — the page's practical split under its OrbitControls, a uniform split with fade and a light margin, a logarithmic split under an orthographic camera with a non-square map, a custom split callback with the light overhead — against three's own class under node to 1e-9); webgpu_shadowmap_csm (graded on Metal, TRS15, 0 of 100000) | each cascade is a copy of the light's shadow (`bias * ( i + 1 )`) with a map of its own, as three's `LwLight`s are; the receiver reads the cascade whose range holds its linear view depth, and the fade path is built; under `VSMShadowMap` each cascade blurs its own moments; a cascade's radius, map size, intensity and normal bias are read from the light's own, which three's copies equal unless a page changes a copy after the first frame; `shadowMap.transmitted` is not ported for the cascades; row added in TRS15 |
| `TileShadowNode` | Present | addons::tile_shadow::TileShadowNode (src/lights/tile_shadow.rs), LightShadow::tile, Renderer::render_tile_shadow (src/renderer/tile_shadow.rs), tile_shadow_factor (src/lights/tile_shadow.rs), ShadowMap::Tile | tests/renderer_tile_shadow.rs (2 x 2 tiles of 512² shade a frame like one 1024² map over the same shadow camera, to a few edge pixels, and a 1 x 1 tiling like the light's own map; with every tile reading layer 0 the first fails); the module's tests (`generateTiles()`'s order and the tiles' spans before and after `update()`); webgpu_shadowmap_array (graded on Metal, TRS19, 0 of 100000) | the tiles are the layers of one array `DepthTexture` (`texture_depth_2d_array`, `LessCompare`), each a copy of the light's shadow whose orthographic camera spans its tile; each layer is drawn in a pass of its own, culled against its own tile's camera, where three draws every layer in one `renderer.render( scene, cameraArray )`; the receiver is the minimum over the tiles' `mix( 1, filter, intensity )`, each 1 outside its tile; under `VSMShadowMap` the tiles read through PCF; the tiles' map size, radius and intensity are read from the light's own; row added in TRS19 after the first extraction missed `examples/jsm/tsl/shadows/` |
| `TileShadowNodeHelper` | Absent | — | — | shows each tile's shadow camera as a `CameraHelper`, made after the first frame, so three's graded frame draws none; row added in TRS19 |
| `BufferGeometryUtils` | Partial | addons::buffer_geometry_utils::{merge_geometries, merge_attributes, compute_mikk_tspace_tangents} (src/addons/buffer_geometry_utils.rs) | its unit tests (concatenation, index offsets and groups, the refusals); tests/addons_skyscraper_generator.rs (every tower is a merge); webgpu_compute_particles_rain (the ripple's three planes, graded on Metal, TRS27); tests/addons_mikktspace.rs (`computeMikkTSpaceTangents` bit for bit against three's own under node over a sphere, a torus knot, a box and a hand-made mesh, tools/mikktspace_reference.mjs, TRS49) and webgpu_loader_materialx (graded on Metal, TRS49) | `mergeGeometries` / `mergeAttributes` (TRS16) and `mergeVertices` (TRS38: `ForestGenerator`'s welded icosphere, held by tests/addons_terrain_generator.rs's blob geometry against three's), morph and interleaved attributes refused with `None`; `computeMikkTSpaceTangents` (TRS49) takes the port of three's `libs/mikktspace.module.js` (src/addons/mikktspace.rs, zlib) where three's takes the module as an argument, and refuses a geometry without position, normal or uv as three's throws; `toTrianglesDrawMode`, `interleaveAttributes` and the rest not ported |
| `CameraUtils` | Present | frame_corners (src/addons/camera_utils.rs:23) | tests/cameras_stereo_camera.rs (vs three r187dev, tools/stereo_camera_reference.mjs) |  |
| `ColorUtils` | Absent | — | — |  |
| `GaussianSplatUtils` | Present | addons::gaussian_splat_utils (src/addons/gaussian_splat_utils.rs) | its unit tests (covariance, colour bytes, the band refusals); tests/loaders_splat.rs through both loaders | every export; the refusals are `SplatGeometryError` with three's messages; added in TRS26 |
| `CountingSort` | Present | addons::counting_sort::CountingSort (src/addons/counting_sort.rs) | tests/renderer_counting_sort.rs (5000 elements in 4096 bins on the GPU against `computeCPU()`, twice); webgpu_gaussian_splat (graded on Metal, TRS26) | `examples/jsm/gpgpu/CountingSort.js` (r187), absent from raw.csv; `computeCPU()` returns the order (no WebGL backend to upload it for); `enableWebGLBuffers()` N.A.; row added in TRS26 |
| `BitonicSort` | Present | addons::bitonic_sort::BitonicSort (src/addons/bitonic_sort.rs) | tests/renderer_bitonic_sort.rs (16384 shuffled `u32`s on the GPU: every block of 128 sorted after the local swap and the info buffer at a global flip over 256, as `_getSetAlgoFn()` writes it; then the whole sort, and the info reset); webgpu_compute_sort_bitonic (locally graded on Metal, timers held, TRS44) | `examples/jsm/gpgpu/BitonicSort.js` (r187), absent from raw.csv; row added in TRS44 |
| `GeometryCompressionUtils` | Absent | — | — |  |
| `GeometryUtils` | Partial | hilbert_3d (src/addons/geometry_utils.rs:20) | tests/extras_spline_oracle.rs; webgpu_lines_fat | no hilbert2D, gosper |
| `LDrawUtils` | Absent | — | — |  |
| `SceneOptimizer` | Absent | — | — |  |
| `SceneUtils` | Absent | — | — |  |
| `ShadowMapViewer` | N.A. | — | — | WebGL-only |
| `ShadowMapViewerGPU` | Absent | — | — |  |
| `SkeletonUtils` | Present | retarget (src/addons/skeleton_utils.rs:198), retarget_clip (:381), clone (:560) | tests/skeleton_utils.rs (three's module under node via tools/skeleton_utils_reference.mjs: the readyplayer page's clip, an options case, two `retarget` cases, the glTF-to-glTF page's clip with its `names` map and `localOffsets` (TRS22) and a `clone` case (TRS25: the Soldier cloned, moved, turned and posed by a mixer of its own), compared value by value); webgpu_animation_retargeting_readyplayer; webgpu_animation_retargeting (graded on Metal, TRS22, 12 of 100000) | `retarget` and `retargetClip` with every option; `clone` (TRS25: each `SkinnedMesh` bound to a new `Skeleton` over the copy's bones, the source's `boneInverses` and `bindMatrix`; a bone outside the cloned tree stays the source's, where three's lookup leaves `undefined`); the source given as an object or a skeleton (`SkeletonSource`), and a missing skeleton is an error |
| `SortUtils` | Present | radix_sort (src/utils/sort_utils.rs:153) | webgpu_mesh_batch |  |
| `UVsDebug` | N.A. | — | — | DOM canvas |
| `WebGLTextureUtils` | N.A. | — | — | WebGL-only |
| `WebGPUTextureUtils` | Absent | — | — | addon decompress() absent; comment only (core WebGPUTextureUtils refs): src/renderer/bindings.rs |
| `WorkerPool` | N.A. | — | — | Web Workers |
| `CurveModifier` | N.A. | — | — | WebGL-only (onBeforeCompile GLSL); counterpart Flow (src/addons/curve_modifier_gpu.rs:259) |
| `CurveModifierGPU` | Present | addons::curve_modifier_gpu::Flow (src/addons/curve_modifier_gpu.rs:259) | tests/geometries_shape_oracle.rs; webgpu_modifier_curve | Flow takes one mesh, not an Object3D clone |
| `EdgeSplitModifier` | Absent | — | — |  |
| `SimplifyModifier` | Absent | — | — |  |
| `TessellateModifier` | Absent | — | — |  |
| `Capsule` | Absent | — | — | raw hit is core CapsuleGeometry, not the math Capsule |
| `ColorConverter` | Absent | — | — |  |
| `ColorSpaces` | Partial | EXTENDED_SRGB (src/math/color_management.rs) | webgpu_hdr (locally graded on Metal, TRS31: 0 of 100000 against three's own frame); tests/e2e/main.rs `webgpu_hdr_keeps_values_past_white` | `ExtendedSRGBColorSpace` only, as three's WebGPU path uses it: the sRGB space whose canvas is `rgba16float` with extended tone mapping, an alias of `Srgb` here because three's WebGPU renderer reads only its transfer and primaries; Display P3 and Rec. 2020 absent (TRS31) |
| `ConvexHull` | Absent | — | — |  |
| `ImprovedNoise` | Present | addons::improved_noise::ImprovedNoise (src/addons/improved_noise.rs:55) | webgpu_volume_perlin; tests/addons_terrain_generator.rs (the terrain's heights and the forest's density and regions against three's classes, TRS38) |  |
| `Lut` | Absent | — | — |  |
| `MeshSurfaceSampler` | Absent | — | — |  |
| `OBB` | Absent | — | — |  |
| `Octree` | Absent | — | — |  |
| `SimplexNoise` | Present | addons::simplex_noise::SimplexNoise (src/addons/simplex_noise.rs:79) | unit test against three's JS (2D/3D/4D, seeded); DenoiseNode's noise texture | takes its random source as an argument (three reads `Math.random`) |
| `ConvexObjectBreaker` | Absent | — | — |  |
| `GPUComputationRenderer` | N.A. | — | — | WebGL-only |
| `Gyroscope` | Absent | — | — |  |
| `MD2Character` | Absent | — | — |  |
| `MD2CharacterComplex` | Absent | — | — |  |
| `MorphAnimMesh` | Absent | — | — |  |
| `MorphBlendMesh` | Absent | — | — |  |
| `ProgressiveLightMap` | N.A. | — | — | WebGL-only |
| `ProgressiveLightMapGPU` | Absent | — | — |  |
| `RollerCoaster` | Absent | — | — |  |
| `Sculptor` | Absent | — | — |  |
| `SculptorMesh` | Absent | — | — |  |
| `SculptorTools` | Absent | — | — |  |
| `SculptorUtils` | Absent | — | — |  |
| `TileCreasedNormalsPlugin` | N.A. | — | — | JS-library plugin (3d-tiles-renderer) |
| `TubePainter` | Absent | — | — |  |
| `Volume` | Absent | — | — | raw hit webgpu_volume_perlin does not use Volume |
| `VolumeSlice` | Absent | — | — |  |
| `AnimationPathHelper` | Absent | — | — |  |
| `LightProbeGridHelper` | Partial | LightProbeGridHelper (src/addons/helpers.rs:135) | tests/addons_light_probe_grid.rs (each sphere takes its probe's colour) | the graded frame of webgpu_lightprobes hides it (showProbes off), so nothing graded draws it |
| `LightProbeGridHelperWebGL` | N.A. | — | — | WebGL-only |
| `LightProbeHelper` | N.A. | — | — | WebGL-only |
| `LightProbeHelperGPU` | Present | LightProbeHelper (src/addons/helpers.rs:21) | webgpu_lightprobe, webgpu_lightprobe_cubecamera (graded) |  |
| `LightProbeGenerator` | Present | LightProbeGenerator (src/addons/lights.rs:14) | webgpu_lightprobe, webgpu_lightprobe_cubecamera (graded); tests/addons_light_probe_generator.rs | fromCubeTexture and fromCubeRenderTarget; row added after the first extraction missed it |
| `SunLight` | Present | addons::lights::SunLight (src/addons/lights.rs:28), sun_light_node (src/lights/light_object.rs:358) | webgpu_lights_sunlight (graded on Metal, TRS14, 0 of 100000); tests/addons_sun_light.rs (a new sun is three's) | a `DirectionalLight`-kind light with no target, its `object_type` `SunLight`; `registerNode()` does nothing (the renderer knows the node); row added after the first extraction missed `examples/jsm/lights/` |
| `SunLightShadow` | Present | SunCascades::update_matrices (src/lights/sun_shadow.rs:102), LightShadow::sun, LightShadow::cascades | tests/addons_sun_light.rs (four fits — the page's frame, a walked camera, a sun overhead with a wide filter and a non-square map, an orthographic view — against three's own class under node to 1e-9); webgpu_lights_sunlight (graded on Metal, TRS14) | two cascades, the practical split, the fade band, the texel snap and the atlas inset as three's; the frustums three keeps per cascade are not (nothing in the port culls by them); row added in TRS14 |
| `SunShadowNode` | Present | Renderer::render_sun_shadow (src/renderer/mod.rs), sun_shadow_factor (src/lights/sun_shadow.rs:378), ShadowMap::Cascaded | webgpu_lights_sunlight (graded on Metal, TRS14) | one depth atlas, cleared once and drawn once per cascade into its tile; the receiver walks the cascades back to front and blends by view depth; `VSMShadowMap` falls back to PCF with a warning, as three's does; row added in TRS14 |
| `SunLightNode` | Present | the Directional arm of the lights node with a target-less light (src/materials/phong.rs) | webgpu_lights_sunlight (graded on Metal, TRS14) | `cameraViewMatrix.transformDirection( lightPosition )` is a directional light aimed at the origin, which is what a target-less directional light is in the port; row added in TRS14 |
| `LightProbeGrid` | Present | LightProbeGrid (src/addons/lighting.rs:147) | webgpu_lightprobes (graded on Metal, TRS12); webgpu_lightprobes_complex (two grids, each with `falloff` 1, baked one after the other with neither in the scene; graded on Metal, TRS28: without the falloff it grades 19550); tests/addons_light_probe_grid.rs (a probe against LightProbeGenerator over the same cube, ranged bakes, bounces, three's refusals) | the bake runs on the GPU, as three's (TRS47): each probe's cube is projected to its nine coefficients by a fragment pass (the bake shader's Fibonacci quadrature, one texel per coefficient) into a 9 x n batch target and repacked by a second pass into the atlas, a RenderTarget3D (`LightProbeGrid::render_target`); the batch target is `HalfFloat` where three's is `FloatType`, as the port has no `rgba32float` colour attachment, and the atlas rounds to half either way; tests/addons_light_probe_grid_gpu.rs (the atlas is the render target's 3D texture and holds no CPU copy; RED on the CPU bake) and `probe_coefficients`, which now reads the atlas back from the GPU; a shadow-casting SunLight is baked as the DirectionalLight three's `replaceSunLights()` fits to the casters and restored after (TRS14; tests/addons_light_probe_grid.rs bakes a sun against that light placed by hand); row added after the first extraction missed `examples/jsm/lighting/` |
| `LightProbeGridNode` | Present | light_probe_grid_node (src/addons/lighting.rs:719), LightKind::ProbeGrid in setup_light (src/materials/phong.rs:299) | webgpu_lightprobes (graded on Metal, TRS12); tests/addons_light_probe_grid.rs (lights a floor by where it is) | the grid is a light whose node is added to the irradiance; row added after the first extraction missed `examples/jsm/tsl/lighting/` |
| `ClusteredLighting` | Present | addons::clustered_lighting::ClusteredLighting (src/addons/clustered_lighting.rs) | webgpu_lights_clustered (graded on Metal, TRS17, 76 of 100000) | one node per scene, keyed by the scene root's id; row added after the first extraction missed `examples/jsm/lighting/` (TRS17) |
| `ClusteredLightsNode` | Present | addons::clustered_lighting::{ClusteredLightsNode, update_lights_data} (src/addons/clustered_lighting.rs) | tests/addons_clustered_lighting.rs (`setLights()`'s split and `updateLightsTexture()`'s two textures, bit for bit, against three's node under node over the page's 876 lights at two times and cameras and a mixed list); tests/renderer_clustered_lights.rs (the kernel's `_lightIndexes` read back after the page's first frame, every cluster's list against the binning done on the CPU); webgpu_lights_clustered (graded on Metal, TRS17, 76 of 100000) | the kernel's light loop ends in `Break()` where three's `Return()`s (the loop is its last statement); `getClusterLightCount()`'s index starts at 0, not at a copy of the shading index (three overwrites it for every slice ≥ 0); `updateBefore()` runs once per render, not only when a lit material draws; row added after the first extraction missed `examples/jsm/tsl/lighting/` (TRS17) |
| `DynamicLighting` | Present | addons::dynamic_lighting::DynamicLighting (src/addons/dynamic_lighting.rs) | webgpu_lights_dynamic (graded on Metal, TRS18, 0 of 100000); tests/renderer_dynamic_lights.rs (a point light added and removed builds no program or pipeline; the built-in path rebuilds) | one node per scene, keyed by the scene root's id; `DynamicLightingOptions` carries three's four maxima (8 directional, 16 point, 16 spot, 4 hemisphere); row added after the first extraction missed `examples/jsm/lighting/` (TRS18) |
| `DynamicLightsNode` | Present | addons::dynamic_lighting::DynamicLightsNode, can_batch_light (src/addons/dynamic_lighting.rs) | webgpu_lights_dynamic (graded on Metal, TRS18, 0 of 100000); tests/addons_dynamic_lighting.rs (every array against three's data node under node, the page's lights and a mixed list); tests/renderer_dynamic_lights.rs (every batched type through its loop draws the built-in lights' pixels, within 2 of 255, on standard and Phong) | the cache key is the set of batched types (the other lights are already in every material's program key); the data nodes are made at `setLights()` rather than at the first material build; each type's loop adds straight into `directDiffuse` / `directSpecular` where three sums into a `dyn*` var first (the same sums); all five types bind thirteen uniform arrays, one past WebGPU's default twelve, as in three (TRS18) |
| `AmbientLightDataNode` | Present | addons::dynamic_lighting::LightDataNode (BatchedType::Ambient) | webgpu_lights_dynamic (graded on Metal, TRS18, 0 of 100000); tests/addons_dynamic_lighting.rs (every array against three's data node under node, the page's lights and a mixed list) | the summed colour times intensity, added to the irradiance (TRS18) |
| `DirectionalLightDataNode` | Present | addons::dynamic_lighting::LightDataNode (BatchedType::Directional) | tests/addons_dynamic_lighting.rs (every array against three's data node under node, the page's lights and a mixed list); tests/renderer_dynamic_lights.rs | colours and view-space directions, a `Loop` over the count into `direct()` (TRS18) |
| `PointLightDataNode` | Present | addons::dynamic_lighting::LightDataNode (BatchedType::Point) | webgpu_lights_dynamic (graded on Metal, TRS18, 0 of 100000); tests/addons_dynamic_lighting.rs (every array against three's data node under node, the page's lights and a mixed list); tests/renderer_dynamic_lights.rs | colours, view-space positions with the cutoff distance, decays; `directPointLight()` per light (TRS18) |
| `SpotLightDataNode` | Present | addons::dynamic_lighting::LightDataNode (BatchedType::Spot) | tests/addons_dynamic_lighting.rs (every array against three's data node under node, the page's lights and a mixed list); tests/renderer_dynamic_lights.rs | colours, positions with cutoff, directions with decay, the cones' cosines; spot lights with a `map` or `colorNode` and IES spot lights stay on the built-in path, as in three (TRS18) |
| `HemisphereLightDataNode` | Present | addons::dynamic_lighting::LightDataNode (BatchedType::Hemisphere) | tests/addons_dynamic_lighting.rs (every array against three's data node under node, the page's lights and a mixed list); tests/renderer_dynamic_lights.rs | sky and ground colours and world-space directions, mixed by the world normal into the irradiance (TRS18) |
| `hash2d` | Present | voronoi_hash2d (src/nodes/tsl/voronoi_noise.rs) | tests/nodes_display_wgsl.rs voronoi_hash2d_matches_three (three's dump of webgpu_backdrop_water, m12); webgpu_backdrop_water (graded on Metal, TRS20, 4 of 100000) | `examples/jsm/tsl/math/voronoiNoise.js`; an unnamed layout fn, as three's `fn<N>`; row added after the first extraction missed `examples/jsm/tsl/math/` (TRS20) |
| `voronoi2d` | Present | voronoi2d (src/nodes/tsl/voronoi_noise.rs) | tests/nodes_display_wgsl.rs voronoi2d_matches_three (m12); webgpu_backdrop_water (graded on Metal, TRS20, 4 of 100000) | the water's two layers; row added after the first extraction missed `examples/jsm/tsl/math/` (TRS20) |
| `hash3d` | Present | voronoi_hash3d (src/nodes/tsl/voronoi_noise.rs) | tests/nodes_display_wgsl.rs voronoi_hash3d_matches_three (m10); webgpu_backdrop_water (graded on Metal, TRS20, 4 of 100000) | row added after the first extraction missed `examples/jsm/tsl/math/` (TRS20) |
| `voronoi3d` | Present | voronoi3d (src/nodes/tsl/voronoi_noise.rs) | tests/nodes_display_wgsl.rs voronoi3d_matches_three (m10); webgpu_backdrop_water (graded on Metal, TRS20, 4 of 100000) | the pillar's caustics; row added after the first extraction missed `examples/jsm/tsl/math/` (TRS20) |
| `permute` | Present | permute (src/nodes/tsl/curl_noise.rs) | tests/nodes_curl_noise_wgsl.rs permute_matches_three (three's dump of tools/dump-pages/curl_noise.html, m01) | `examples/jsm/tsl/math/curlNoise.js`; an unnamed layout fn; row added TRS48 |
| `snoise` | Present | snoise (src/nodes/tsl/curl_noise.rs) | tests/nodes_curl_noise_wgsl.rs snoise_wraps_its_cell_first_as_three_does (m01, statement by statement, in order) | Ashima's 3D simplex noise as three writes it, `0.5 + 12 * …`; `i.assign( mod( i, 289. ) )` is the first statement, so `x0` is taken from the wrapped cell, as in three's WGSL; row added TRS48 |
| `snoiseVec3` | Present | snoise_vec3 (src/nodes/tsl/curl_noise.rs) | tests/nodes_curl_noise_wgsl.rs snoise_vec3_matches_three (m02) | three's grouping kept: the second sample scales its result, the other two their coordinate; row added TRS48 |
| `curlNoise` | Present | curl_noise (src/nodes/tsl/curl_noise.rs) | tests/nodes_curl_noise_wgsl.rs curl_noise_matches_three (m03) | central differences of `snoiseVec3` at a step of 0.1; `webgpu_volume_fire` reads it (not ported yet); row added TRS48 |
| `OctreeHelper` | Absent | — | — |  |
| `PositionalAudioHelper` | N.A. | — | — | audio DOM |
| `RapierHelper` | Absent | — | — |  |
| `RectAreaLightHelper` | Present | RectAreaLightHelper (src/addons/rect_area_light_helper.rs:25) | webgpu_lights_rectarealight (locally graded on Metal, TRS35) | `onBeforeRender` is not a hook in the port: the page calls `update()` each frame (TRS35) |
| `TextureHelper` | N.A. | — | — | WebGL-only |
| `TextureHelperGPU` | Partial | addons::texture_helper::TextureHelper (src/addons/texture_helper.rs) | tests/addons_texture_helper.rs (three's geometry and colour node per texture kind under node, tests/fixtures/texture_helper.json, 6 scenarios; the node re-run live) | 2D, array, 3D and cube textures as three's; three's 2D quirk kept (no `uv` passed: every texel reads `uv( 0, 0 )`); a struct holding the mesh's `ObjectRef`, not a `Mesh` subclass; row moved from Absent in TRS44 |
| `VertexNormalsHelper` | Absent | — | — |  |
| `VertexTangentsHelper` | Absent | — | — |  |
| `ViewHelper` | Absent | — | — |  |
| `ColorEnvironment` | Absent | — | — |  |
| `DebugEnvironment` | Absent | — | — |  |
| `RoomEnvironment` | Present | RoomEnvironment (src/environments/room_environment.rs:38) | tests/room_environment.rs; webgpu_postprocessing_sobel |  |
| `TreeGenerator` | Present | addons::generators::TreeGenerator (src/addons/generators/tree_generator.rs:146) | tests/addons_tree_generator.rs (defaults and the page's ten trees against three's class under node: counts, index type, sums, samples); webgpu_custom_fog_scattering (graded on Metal, TRS5) | fluent setters stand in for the chained property object |
| `createTreeMaterial` | Present | addons::generators::create_tree_material (src/addons/generators/tree_generator.rs:595) | webgpu_custom_fog_scattering (graded on Metal, TRS5) | `MeshStandardNodeMaterial` is the port's basic node material with `standard()` lighting |
| `ForestGenerator` | Present | addons::generators::{ForestGenerator, create_forest_material} (src/addons/generators/forest_generator.rs:99) | tests/addons_terrain_generator.rs (a small forest and webgpu_custom_fog's 500 000 trees against three's class under node: planted count, instance matrices, `cull` and `region` arrays, the blob geometry); webgpu_custom_fog (TRS38) | a `ForestParameters` struct stands in for the parameter object; `dispose()` is the drop |
| `TerrainGenerator` | Present | addons::generators::{TerrainGenerator, terrain_material} (src/addons/generators/terrain_generator.rs:90) | tests/addons_terrain_generator.rs (three's defaults, a small terrain and webgpu_custom_fog's 512² range against three's class under node: heights, positions, normals, index, `minY` / `maxY`, 64 `sampleHeight` / `sampleSlope` probes); webgpu_custom_fog (TRS38) | the bake stores `f32` where the JS stores a `Float32Array` and rounds each erosion write the same way; a `TerrainParameters` struct stands in for the parameter object |
| `CityGenerator` | Absent | — | — | `examples/jsm/generators/` (r187); added to the matrix in TRS5 |
| `city/BenchGenerator` | Absent | — | — | `examples/jsm/generators/` (r187); added to the matrix in TRS5 |
| `city/CarGenerator` | Absent | — | — | `examples/jsm/generators/` (r187); added to the matrix in TRS5 |
| `city/CityGeneratorUtils` | Partial | addons::generators::bump_normal (src/addons/generators/skyscraper_material.rs) | webgpu_generator_building (graded on Metal, TRS16, 0 of 100000) | `bumpNormal()` (TRS16); `part()` not ported: only the city's other generators call it (its `mergeVertices` is ported since TRS38) |
| `city/HydrantGenerator` | Absent | — | — | `examples/jsm/generators/` (r187); added to the matrix in TRS5 |
| `city/InstancedMeshGenerator` | Absent | — | — | `examples/jsm/generators/` (r187); added to the matrix in TRS5 |
| `city/PersonGenerator` | Absent | — | — | `examples/jsm/generators/` (r187); added to the matrix in TRS5 |
| `city/SidewalkGenerator` | Absent | — | — | `examples/jsm/generators/` (r187); added to the matrix in TRS5 |
| `city/SkyscraperGenerator` | Present | addons::generators::{SkyscraperGenerator, create_skyscraper_material, pick_building_color, BUILDING_PALETTE} (src/addons/generators/skyscraper_generator.rs, skyscraper_material.rs) | tests/addons_skyscraper_generator.rs (the page's tower, the defaults, two arcade towers and two plain seeds against three's class under node: vertex counts, each attribute's sum and samples, vertices per partId, the bounding sphere; the palette and pickBuildingColor over 0..100); webgpu_generator_building (graded on Metal, TRS16, 0 of 100000) | the facade material's node graph is three's, its layout-less `Fn()`s built inline and `valueNoise` a real WGSL `fn`; flat varyings through `to_varying_flat`; TRS16 |
| `city/StreetlightGenerator` | Absent | — | — | `examples/jsm/generators/` (r187); added to the matrix in TRS5 |
| `city/StreetTreeGenerator` | Absent | — | — | `examples/jsm/generators/` (r187); added to the matrix in TRS5 |
| `city/TrafficlightGenerator` | Absent | — | — | `examples/jsm/generators/` (r187); added to the matrix in TRS5 |
| `city/TrashcanGenerator` | Absent | — | — | `examples/jsm/generators/` (r187); added to the matrix in TRS5 |
| `LDrawConditionalLineMaterial` | N.A. | — | — | a WebGL `ShaderMaterial`; row added with `examples/jsm/materials/`, which the first extraction missed (TRS23) |
| `LDrawConditionalLineNodeMaterial` | Absent | — | — | row added with `examples/jsm/materials/` (TRS23) |
| `WoodNodeMaterial` | Present | addons::wood_node_material::WoodNodeMaterial (src/addons/wood_node_material.rs:260), get_wood_preset (:216), WOOD_GENUSES (:42), FINISHES (:56) | src/addons/wood_node_material.rs tests (the teak preset's linear colours as three logs them, the finishes' clearcoat, the `wgslFn` Voronoi's declaration); webgpu_tsl_wood (graded on Metal, TRS23, 45 of 100000; three 45) | `GetWoodPreset`, `WoodGenuses` and `Finishes` with it. Three's material shares one `colorNode` whose uniforms each object's `onObjectUpdate` rewrites; the port gives each material its own uniform cells over the same graph (one compiled program per graph all the same); row added with `examples/jsm/materials/` (TRS23) |

### Supplementary: `examples/jsm/tsl/display/*.js`

These 48 files are absent from raw.csv (the extraction skipped `tsl/display`) and are not counted above. 44 Present, 4 Partial, 0 Absent.

| file | status | three-rs port and check |
|---|---|---|
| `AfterImageNode.js` | Present | after_image; tests/nodes_display_wgsl.rs; webgpu_postprocessing_afterimage (locally graded on Metal, TRS33); webgpu_hdr (on a half-float canvas, locally graded on Metal, TRS31) |
| `AnaglyphPassNode.js` | Present | anaglyph_pass/AnaglyphPassNode, all 21 algorithm × colour-mode matrices; tests/cameras_stereo_camera.rs (matrices and eyes vs three), tests/nodes_display_wgsl.rs (quad gate), tests/stereo_frames.rs; webgpu_display_stereo's anaglyph effect (not the graded default) |
| `BilateralBlurNode.js` | Present | bilateral_blur/BilateralBlurNode (src/nodes/display/bilateral_blur.rs:50); tests/nodes_display_wgsl.rs (horizontal and vertical gates); webgpu_postprocessing_godrays (graded); two materials instead of one with a swapped texture; no dispose() |
| `BleachBypass.js` | Present | bleach (src/nodes/display/bleach_bypass.rs:16); tests/nodes_display_wgsl.rs (three's dump of tools/dump-pages/film_sepia_bleach.html, m03; no webgpu page uses it) |
| `BloomNode.js` | Present | bloom/BloomNode; webgpu_postprocessing_bloom, _bloom_emissive, _bloom_selective, _anamorphic |
| `boxBlur.js` | Present | box_blur; tests/nodes_display_wgsl.rs; webgpu_postprocessing_dof_basic (graded) |
| `ChromaticAberrationNode.js` | Present | chromatic_aberration; webgpu_postprocessing_ca |
| `CRT.js` | Partial | barrel_uv, barrel_mask, color_bleeding, scanlines, vignette (src/nodes/display/crt.rs); tests/nodes_display_wgsl.rs (webgpu_postprocessing_retro m08, m10) gates all but barrelMask, which no page uses; webgpu_postprocessing_retro (locally graded on Metal, TRS33: three fails its own reference here) |
| `DenoiseNode.js` | Present | denoise/DenoiseNode (src/nodes/display/denoise.rs:49,59); tests/nodes_display_wgsl.rs (denoise and denoise_from_depth gates, tools/dump-pages/denoise.html m03 and m05), tests/denoise_frames.rs; no r187 page uses it (ungraded); the noise texture is seeded from the harness's deterministic sequence, not `Math.random`; log depth and dispose() are not ported |
| `depthAwareBlend.js` | Present | depth_aware_blend (src/nodes/display/depth_aware_blend.rs:96); tests/nodes_display_wgsl.rs; webgpu_postprocessing_godrays (graded); perspective camera only, as in three; a baseNode with its own uvNode is not ported |
| `depthAwareBlur.js` | Present | depth_aware_blur (src/nodes/tsl/depth_aware_blur.rs:53); tests/nodes_display_wgsl.rs (ssao_blur gate, tools/dump-pages/ssao.html m04), tests/ssao_frames.rs; webgpu_postprocessing_ao's SSAO mode (ungraded); the logarithmic-depth branch is not ported |
| `DepthOfFieldNode.js` | Present | dof/DepthOfFieldNode; tests/nodes_display_wgsl.rs (`dof_*`: all seven distinct quad shaders); webgpu_postprocessing_dof (graded on Metal, 0 of 100000; on three's own e2e exception list) |
| `DotScreenNode.js` | Present | dot_screen; tests/nodes_display_wgsl.rs; webgpu_postprocessing (locally graded on Metal, TRS33) |
| `FilmNode.js` | Present | film (src/nodes/display/film.rs:15); tests/nodes_display_wgsl.rs (film_sepia_bleach dump, m07 without an intensity, m09 with one; no webgpu page uses it) |
| `FSR1Node.js` | Present | fsr1/Fsr1Node (src/nodes/display/fsr1.rs); tests/nodes_display_wgsl.rs (fsr1_easu and fsr1_rcas gates, webgpu_upscaling_fsr1 m36 and m38), tests/fsr1_frames.rs; webgpu_upscaling_fsr1 (locally graded on Metal, TRS33: three fails its own reference here); contextNode and dispose() are not ported |
| `FXAANode.js` | Present | fxaa; webgpu_postprocessing_fxaa |
| `GaussianBlurNode.js` | Present | gaussian_blur; tests/nodes_display_wgsl.rs; webgpu_procedural_texture; webgpu_reflection (a `directionNode` from the pass's linear depth, graded on Metal, TRS30) |
| `GodraysNode.js` | Partial | godrays/GodraysNode (src/nodes/display/godrays.rs:74); tests/nodes_display_wgsl.rs; webgpu_postprocessing_godrays (graded); point lights only: the DirectionalLight branch, log depth and dispose() are not ported |
| `GTAONode.js` | Present | gtao/GtaoNode, ao() (src/nodes/display/gtao.rs:61,70); tests/nodes_display_wgsl.rs (body and getScreenPositionFromClip gates), tests/gtao_frames.rs; webgpu_postprocessing_ao (graded on Metal, 29 of 100000: on three's e2e exception list, which Vulkan does not run) |
| `hashBlur.js` | Present | hash_blur, hash_blur_node (over a `sample()` node, TRS11); tests/nodes_display_wgsl.rs (loop gated against three's webgpu_backdrop_area dump, taps through viewportSharedTexture); webgpu_reflection_blurred (graded on Metal) |
| `ImportanceSampledEnvironment.js` | Present | ImportanceSampledEnvironment/EnvMapCdfGenerator (src/nodes/display/importance_sampled_environment.rs:324,227); tests/nodes_display_wgsl.rs (`env_sample_reflect`, `env_sample_brdf`, `env_sample_mis` and its `equirectDirPdf`/`misPowerHeuristic` function gates, against three's dump of tools/dump-pages/specular_helpers.html m05, m06, m08); the CDF tables by the module's 4×2 unit test; webgpu_postprocessing_ssr_denoise (locally graded on Metal, TRS33: three's own e2e exception list; the page leaves importance sampling off); a same-size `updateFrom()` rewrites the textures in place, a resized one allocates new textures only later graphs read (docs/nodes.md §85.2) |
| `LensflareNode.js` | Present | lensflare/LensflareNode (src/nodes/display/lensflare.rs:84); tests/nodes_display_wgsl.rs; webgpu_postprocessing_lensflare (graded); takes a texture: the caller writes convertToTexture()'s rtt(); no dispose() |
| `Lut3DNode.js` | Present | lut_3d; tests/nodes_display_wgsl.rs; webgpu_postprocessing_3dlut (graded); the table is fixed when the node is built (no `lutNode.value` swap) |
| `MotionBlur.js` | Present | motion_blur; tests/nodes_display_wgsl.rs; webgpu_postprocessing_motion_blur (graded) |
| `OITPassNode.js` | Present | oit_pass (src/nodes/display/oit_pass.rs:124); tests/nodes_display_wgsl.rs (composite and both accumulation materials gated against three's webgpu_oit dump); tests/oit_frames.rs (draw-order independence on the GPU); webgpu_oit (graded); WebGL samples=0 branch, transmissionNode clause, autoClearColor/Stencil copies, setMRT and dispose not ported (docs/nodes.md §82.5) |
| `OutlineNode.js` | Present | outline; tests/nodes_display_wgsl.rs (the depth and mask materials and the five quad shaders, dumped by three with an object selected, and the page's output); tests/outline_frames.rs; webgpu_postprocessing_outline (graded, empty selection) |
| `ParallaxBarrierPassNode.js` | Present | parallax_barrier_pass/ParallaxBarrierPassNode; tests/nodes_display_wgsl.rs (quad gate), tests/stereo_frames.rs; webgpu_display_stereo's parallax-barrier effect (not the graded default) |
| `PixelationPassNode.js` | Present | pixelation_pass/PixelationPassNode (src/nodes/display/pixelation_pass.rs:35,24); tests/nodes_display_wgsl.rs; webgpu_postprocessing_pixel (locally graded on Metal, TRS33: three.js fails its own reference on this machine) |
| `radialBlur.js` | Present | radial_blur; webgpu_postprocessing_radial_blur |
| `RecurrentDenoiseNode.js` | Present | recurrent_denoise/RecurrentDenoiseNode (src/nodes/display/recurrent_denoise.rs:177,188); tests/nodes_display_wgsl.rs (recurrent_denoise_diffuse and recurrent_denoise_specular gates, tools/dump-pages/recurrent_denoise.html m09 and m05, and function gates for getNeighborhoodStats, karisTemporalBlend, lobeNormalFalloff and four more), tests/recurrent_denoise_frames.rs; webgpu_postprocessing_ssr_denoise (locally graded on Metal, TRS33: three's own e2e exception list; ssr_denoise_page_denoise gate, tests/ssr_denoise_frames.rs); `raw = null` reads the input (three throws), contextNode is not ported, dispose() drops the node (docs/nodes.md §88.2); a restart allocates the target before the input's pass, which reads it as history (docs/nodes.md §89.2) |
| `RetroPassNode.js` | Partial | retro_pass/RetroPassNode (src/nodes/display/retro_pass.rs:104); tests/retro_frames.rs; webgpu_postprocessing_retro (locally graded on Metal, TRS33: three fails its own reference here). No MeshStandardMaterial + envMap reflection branch, no per-material cache; docs/nodes.md §79.3 |
| `RGBShiftNode.js` | Present | rgb_shift; tests/nodes_display_wgsl.rs; webgpu_postprocessing (locally graded on Metal, TRS33) |
| `Sepia.js` | Present | sepia (src/nodes/display/sepia.rs:13); tests/nodes_display_wgsl.rs (film_sepia_bleach dump, m05; no webgpu page uses it) |
| `Shape.js` | Present | circle (src/nodes/display/shape.rs:18; not core shapeCircle); tests/nodes_display_wgsl.rs (webgpu_postprocessing_retro m08 and m10, inside vignette and the bleed amount) |
| `SharpenNode.js` | Present | sharpen/SharpenNode (src/nodes/display/sharpen.rs:54,62); tests/nodes_display_wgsl.rs (sharpen_rcas and sharpen_rcas_denoise gates, tools/dump-pages/sharpen.html m03 and m06), tests/sharpen_frames.rs; webgpu_upscaling_taau (locally graded on Metal, TRS33: three.js fails its own reference on this machine; three's m40 there is byte-identical to the sharpen_rcas fixture); webgpu_postprocessing_ssr_denoise (locally graded on Metal, TRS33: three's own e2e exception list; ssr_denoise_page_sharpen gate); contextNode and dispose() are not ported |
| `SMAANode.js` | Present | smaa/SmaaNode (src/nodes/display/smaa.rs:72,77); tests/nodes_display_wgsl.rs (smaa_edges, smaa_weights and smaa_blend gates); webgpu_postprocessing_ssr (graded); webgpu_postprocessing_smaa (locally graded on Metal, TRS33: three.js fails its own reference on this machine) |
| `SobelOperatorNode.js` | Present | sobel; webgpu_postprocessing_sobel |
| `SSAAPassNode.js` | Present | SsaaPassNode (src/renderer/ssaa_pass.rs:130); webgpu_postprocessing_ssaa |
| `SSAONode.js` | Present | ssao/SsaoNode (src/nodes/display/ssao.rs:55,66); tests/nodes_display_wgsl.rs (ssao and ssao_blur gates, tools/dump-pages/ssao.html m03 and m04), tests/ssao_frames.rs; webgpu_postprocessing_ao's SSAO mode (ungraded; `--ssao`, the scene pass at `options.samples = 4`, TRS63 from upstream #390); RGBA8 targets in place of RedFormat, log depth and dispose() are not ported |
| `SSGINode.js` | Present | ssgi/SsgiNode (src/nodes/display/ssgi.rs:87,97); tests/nodes_display_wgsl.rs (SSGI body, spatialOffsets, GTAOFastAcos, the page's composite and TRAA resolve gates), tests/ssgi_frames.rs; webgpu_postprocessing_ssgi (locally graded on Metal, TRS33: three's own e2e exception list). An arbitrary `normalNode`, `normalNode = null` (getNormalFromDepth), log depth, the `SSGI.AO` name, `contextNode` and `dispose()` are not ported |
| `SSRNode.js` | Present | ssr/SsrNode (src/nodes/display/ssr.rs:175,186); both paths: stochastic = false (tests/nodes_display_wgsl.rs ssr, ssr_copy, ssr_blur and ssr_resolve gates; webgpu_postprocessing_ssr, graded) and stochastic = true with binaryRefine, reflectNonMetals, the environment fallback and setHistory() (ssr_stochastic, ssr_screen_border_factor, ssr_stochastic_refine and ssr_reflect_non_metals gates, tools/dump-pages/ssr_stochastic.html m10, m14 and m16; tests/ssr_stochastic_frames.rs; webgpu_postprocessing_ssr_denoise (locally graded on Metal, TRS33: three's own e2e exception list, ssr_denoise_page_ssr gate, tests/ssr_denoise_frames.rs); resolutionScale ≠ 1, orthographic cameras and log depth are not ported |
| `SSSNode.js` | Partial | sss/SssNode (src/nodes/display/sss.rs:102,111); tests/nodes_display_wgsl.rs (SSS quad and ground shadow-context gates), tests/sss_frames.rs; webgpu_postprocessing_sss (graded on Metal, 18 of 100000: on three's e2e exception list). No orthographic camera, no logarithmic depth, no `RedFormat` target |
| `StereoCompositePassNode.js` | Present | CompositeState (crate-private base of the two composite passes); tests/stereo_frames.rs; no `contextNode`, partial renderer-state save |
| `StereoPassNode.js` | Present | stereo_pass/StereoPassNode; tests/stereo_frames.rs; webgpu_display_stereo (graded) |
| `TAAUNode.js` | Present | taau/TaauNode (src/nodes/display/taau.rs:106,116), with the `TAAUtils.js` helpers it shares with TRAANode in src/nodes/display/taa_utils.rs; tests/nodes_display_wgsl.rs (taau_seed, taau_resolve, taau_clip_aabb and taau_flicker_reduction gates, webgpu_upscaling_taau m36 and m38), tests/taau_frames.rs; webgpu_upscaling_taau (locally graded on Metal, TRS33: three.js fails its own reference on this machine). Orthographic cameras, log and reversed depth, an RTT beauty input and a non-global velocity are not ported |
| `TemporalReprojectNode.js` | Present | temporal_reproject/TemporalReprojectNode (src/nodes/display/temporal_reproject.rs:131,143); tests/nodes_display_wgsl.rs (temporal_reproject seed, resolve, resolve_specular and layout-fn gates), tests/temporal_reproject_frames.rs; webgpu_postprocessing_ssr_denoise (pending); orthographic cameras and log depth are not ported |
| `TRAANode.js` | Present | traa/TraaNode; tests/nodes_display_wgsl.rs (resolve, subpixel correction, clip AABB, flicker reduction gates), tests/traa_frames.rs; webgpu_postprocessing_ao and webgpu_postprocessing_sss (graded on Metal, both resolved by TRAA); webgpu_postprocessing_traa (locally graded on Metal, TRS33: three fails its own reference on Metal too); webgpu_volume_lighting_traa (locally graded on Metal, TRS37: a transparent volume in the scene pass, its depth from an opaque-only `depthPass`) |
| `TransitionNode.js` | Present | transition; webgpu_postprocessing_transition |

## TSL

683 names exported through `three/tsl`, grouped into families by the file that defines each name. Many Present rows are verified indirectly: the function is called by material or renderer code that graded examples render (shown as "indirect: used by …"). Methods count: `mixElement` is `NodeRef::mix`.

### math

108 of 109 applicable present (1 Partial, 0 Absent, 0 N.A.).

Partial: `bitcast`.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `bitcast` | Partial | bitcast (src/nodes/tsl/wrappers.rs:454, private) | tests/nodes_tsl_batch.rs | private; reachable only via floatBitsToInt/intBitsToFloat family |
| `floatBitsToInt` | Present | float_bits_to_int (src/nodes/tsl/wrappers.rs:475) | tests/nodes_tsl_batch.rs |  |
| `floatBitsToUint` | Present | float_bits_to_uint (src/nodes/tsl/wrappers.rs:480) | tests/nodes_tsl_batch.rs |  |
| `intBitsToFloat` | Present | int_bits_to_float (src/nodes/tsl/wrappers.rs:485) | tests/nodes_tsl_batch.rs |  |
| `uintBitsToFloat` | Present | uint_bits_to_float (src/nodes/tsl/wrappers.rs:490) | tests/nodes_tsl_batch.rs |  |
| `countTrailingZeros` | Present | count_trailing_zeros (src/nodes/tsl/wrappers.rs:314) | tests/nodes_tsl_batch.rs |  |
| `countLeadingZeros` | Present | count_leading_zeros (src/nodes/tsl/wrappers.rs:318) | tests/nodes_tsl_batch.rs |  |
| `countOneBits` | Present | count_one_bits (src/nodes/tsl/wrappers.rs:309) | tests/nodes_tsl_batch.rs |  |
| `hash` | Present | hash (src/nodes/tsl/wrappers.rs:550) | tests/nodes_tsl_batch.rs |  |
| `parabola` | Present | parabola (src/nodes/tsl/wrappers.rs:400) | tests/nodes_tsl_batch.rs |  |
| `gain` | Present | gain (src/nodes/tsl/wrappers.rs:408) | tests/nodes_tsl_batch.rs |  |
| `pcurve` | Present | pcurve (src/nodes/tsl/wrappers.rs:418) | tests/nodes_tsl_batch.rs |  |
| `sinc` | Present | sinc (src/nodes/tsl/wrappers.rs:428) | tests/nodes_tsl_batch.rs |  |
| `packSnorm2x16` | Present | pack_snorm_2x16 (src/nodes/tsl/wrappers.rs:536) | tests/nodes_tsl_batch.rs |  |
| `packUnorm2x16` | Present | pack_unorm_2x16 (src/nodes/tsl/wrappers.rs:541) | tests/nodes_tsl_batch.rs |  |
| `packHalf2x16` | Present | pack_half_2x16 (src/nodes/tsl/wrappers.rs:547) | tests/nodes_tsl_batch.rs |  |
| `packSnorm4x8` | Present | pack_snorm_4x8 (src/nodes/tsl/wrappers.rs:553) | tests/nodes_tsl_batch.rs |  |
| `packUnorm4x8` | Present | pack_unorm_4x8 (src/nodes/tsl/wrappers.rs:559) | tests/nodes_tsl_batch.rs |  |
| `dot4U8Packed` | Present | dot_4u8_packed (src/nodes/tsl/wrappers.rs:608) | tests/nodes_tsl_batch.rs | native builtin only; the no-feature emulation is not ported |
| `dot4I8Packed` | Present | dot_4i8_packed (src/nodes/tsl/wrappers.rs:614) | tests/nodes_tsl_batch.rs | native builtin only; the no-feature emulation is not ported |
| `pack4xI8` | Present | pack_4x_i8 (src/nodes/tsl/wrappers.rs:619) | tests/nodes_tsl_batch.rs | native builtin only |
| `pack4xU8` | Present | pack_4x_u8 (src/nodes/tsl/wrappers.rs:624) | tests/nodes_tsl_batch.rs | native builtin only |
| `pack4xI8Clamp` | Present | pack_4x_i8_clamp (src/nodes/tsl/wrappers.rs:630) | tests/nodes_tsl_batch.rs | native builtin only |
| `pack4xU8Clamp` | Present | pack_4x_u8_clamp (src/nodes/tsl/wrappers.rs:636) | tests/nodes_tsl_batch.rs | native builtin only |
| `unpack4xI8` | Present | unpack_4x_i8 (src/nodes/tsl/wrappers.rs:641) | tests/nodes_tsl_batch.rs | native builtin only |
| `unpack4xU8` | Present | unpack_4x_u8 (src/nodes/tsl/wrappers.rs:646) | tests/nodes_tsl_batch.rs | native builtin only |
| `unpackSnorm2x16` | Present | unpack_snorm_2x16 (src/nodes/tsl/wrappers.rs:565) | tests/nodes_tsl_batch.rs |  |
| `unpackUnorm2x16` | Present | unpack_unorm_2x16 (src/nodes/tsl/wrappers.rs:571) | tests/nodes_tsl_batch.rs |  |
| `unpackHalf2x16` | Present | unpack_half_2x16 (src/nodes/tsl/wrappers.rs:577) | tests/nodes_tsl_batch.rs |  |
| `unpackSnorm4x8` | Present | unpack_snorm_4x8 (src/nodes/tsl/wrappers.rs:583) | tests/nodes_tsl_batch.rs |  |
| `unpackUnorm4x8` | Present | unpack_unorm_4x8 (src/nodes/tsl/wrappers.rs:589) | tests/nodes_tsl_batch.rs |  |
| `triNoise3D` | Present | tri_noise_3d (src/nodes/tsl/wrappers.rs:881) | tests/nodes_tsl_batch.rs; webgpu_custom_fog (the valley cloud's `fogNode`, TRS38) |  |
| `EPSILON` | Present | epsilon (src/nodes/tsl/wrappers.rs:225) | tests/nodes_tsl_batch.rs |  |
| `INFINITY` | Present | infinity (src/nodes/tsl/wrappers.rs:231) | tests/nodes_tsl_batch.rs |  |
| `PI` | Present | pi (src/nodes/tsl/wrappers.rs:209) | tests/nodes_tsl_batch.rs |  |
| `PI2` | Present | pi2 (src/nodes/tsl/wrappers.rs:215) | tests/nodes_tsl_batch.rs |  |
| `TWO_PI` | Present | two_pi (src/nodes/tsl.rs:713) | webgpu_compute_points (graded) |  |
| `HALF_PI` | Present | half_pi (src/nodes/tsl/wrappers.rs:220) | tests/nodes_tsl_batch.rs |  |
| `all` | Present | all (src/nodes/tsl.rs:619) | tests/nodes_tsl_batch.rs |  |
| `any` | Present | any (src/nodes/tsl/wrappers.rs:455) | tests/nodes_tsl_batch.rs |  |
| `radians` | Present | radians (src/nodes/tsl/wrappers.rs:301) | tests/nodes_tsl_batch.rs |  |
| `degrees` | Present | degrees (src/nodes/tsl/wrappers.rs:297) | tests/nodes_tsl_batch.rs |  |
| `exp` | Present | exp (src/nodes/tsl.rs:684) | tests/nodes_fog.rs, webgpu_skinning_points (graded) |  |
| `exp2` | Present | exp2 (src/nodes/tsl.rs:663) | examples/dump_wgsl.rs (manual WGSL diff) |  |
| `log` | Present | log (src/nodes/tsl.rs:677) | tests/nodes_frame.rs |  |
| `log2` | Present | log2 (src/nodes/tsl.rs:670) | tests/pmrem.rs |  |
| `sqrt` | Present | sqrt (src/nodes/tsl.rs:1484) | webgpu_compute_texture (graded) |  |
| `inverseSqrt` | Present | inverse_sqrt (src/nodes/tsl.rs) | indirect: used by src/nodes/pmrem_utils.rs; tests/nodes_curl_noise_wgsl.rs (a `vec4` input, curlNoise.js's `norm`) | typed as its input since TRS48 (it was always `f32`) |
| `floor` | Present | floor (src/nodes/tsl.rs:642) | tests/nodes_compute_indirect_wgsl.rs, webgpu_instance_uniform (graded) |  |
| `ceil` | Present | ceil (src/nodes/tsl.rs:628) | indirect: used by src/nodes/alpha_hash.rs |  |
| `normalize` | Present | .normalize() (src/nodes/tsl.rs:1621) | webgpu_deferred (graded) |  |
| `fract` | Present | fract (src/nodes/tsl.rs:649) | tests/nodes_tsl_batch.rs, webgpu_tsl_interoperability (graded) |  |
| `sin` | Present | .sin() (src/nodes/tsl.rs:1629) | tests/nodes_compute_indirect_wgsl.rs, webgpu_clearcoat (graded) |  |
| `sinh` | Present | sinh (src/nodes/tsl/wrappers.rs:265) | tests/nodes_tsl_batch.rs |  |
| `cos` | Present | .cos() (src/nodes/tsl.rs:1625) | tests/nodes_custom.rs, webgpu_clearcoat (graded) |  |
| `cosh` | Present | cosh (src/nodes/tsl/wrappers.rs:269) | tests/nodes_tsl_batch.rs |  |
| `tan` | Present | tan (src/nodes/tsl/wrappers.rs:261) | tests/nodes_tsl_batch.rs, webgpu_loader_gltf (graded) |  |
| `tanh` | Present | tanh (src/nodes/tsl/wrappers.rs:273) | tests/nodes_tsl_batch.rs |  |
| `asin` | Present | asin (src/nodes/tsl/wrappers.rs:257) | tests/nodes_tsl_batch.rs |  |
| `asinh` | Present | asinh (src/nodes/tsl/wrappers.rs:277) | tests/nodes_tsl_batch.rs |  |
| `acos` | Present | acos (src/nodes/tsl/wrappers.rs:253) | tests/nodes_tsl_batch.rs |  |
| `acosh` | Present | acosh (src/nodes/tsl/wrappers.rs:281) | tests/nodes_tsl_batch.rs |  |
| `atan` | Present | atan (src/nodes/tsl/wrappers.rs:248) | tests/nodes_tsl_batch.rs, webgpu_pmrem_test (graded) |  |
| `atanh` | Present | atanh (src/nodes/tsl/wrappers.rs:285) | tests/nodes_tsl_batch.rs |  |
| `abs` | Present | abs (src/nodes/tsl.rs:784) | tests/nodes_range_buffers.rs, webgpu_compute_points (graded) |  |
| `sign` | Present | sign (src/nodes/tsl.rs:656) | webgpu_tsl_vfx_flames (graded) |  |
| `length` | Present | length (src/nodes/tsl.rs:698) | tests/scene_webgpu_materials.rs, webgpu_compute_points (graded) |  |
| `negate` | Present | .negate() (src/nodes/tsl.rs:1612) | tests/scene_webgpu_materials.rs, webgpu_compute_points (graded) |  |
| `oneMinus` | Present | .one_minus() (src/nodes/tsl.rs:1607) | webgpu_deferred (graded) |  |
| `dFdx` | Present | dpdx (src/nodes/tsl.rs:818) | indirect: used by src/nodes/alpha_hash.rs |  |
| `dFdy` | Present | dpdy (src/nodes/tsl.rs:827) | indirect: used by src/nodes/alpha_hash.rs |  |
| `round` | Present | round (src/nodes/tsl/wrappers.rs:289) | tests/nodes_tsl_batch.rs, webgpu_instance_points (graded) |  |
| `reciprocal` | Present | .reciprocal() (src/nodes/tsl.rs:1684) | indirect: used by src/materials/physical.rs |  |
| `trunc` | Present | trunc (src/nodes/tsl/wrappers.rs:293) | tests/nodes_tsl_batch.rs, webgpu_volume_perlin (graded) |  |
| `fwidth` | Present | fwidth (src/nodes/tsl.rs:792) | indirect: used by sdf-text/src/batched_text.rs; webgpu_tsl_wood (graded on Metal, TRS23; the grid's lines); webgpu_materials_retroreflection (the floor's noise faded by its footprint, graded on Metal, TRS27) |  |
| `transpose` | Present | transpose (src/nodes/tsl/wrappers.rs:305) | tests/nodes_tsl_batch.rs |  |
| `determinant` | Present | determinant (src/nodes/tsl/wrappers.rs:324) | tests/nodes_tsl_batch.rs |  |
| `inverse` | Present | inverse (src/nodes/tsl/wrappers.rs:331) | tests/nodes_tsl_batch.rs |  |
| `min` | Present | min_of (src/nodes/tsl.rs:691) | indirect: used by src/nodes/pmrem_utils.rs |  |
| `max` | Present | max (src/nodes/tsl.rs:1491) | tests/nodes_instanced_attributes.rs, webgpu_compute_points (graded) |  |
| `step` | Present | step (src/nodes/tsl.rs:4893) | tests/nodes_display_wgsl.rs, webgpu_mrt (graded) |  |
| `reflect` | Present | reflect (src/nodes/tsl.rs:635) | indirect: used by src/materials/environment.rs |  |
| `distance` | Present | distance (src/nodes/tsl.rs:707) | webgpu_layers (graded) |  |
| `difference` | Present | difference (src/nodes/tsl/wrappers.rs:370) | tests/nodes_tsl_batch.rs |  |
| `dot` | Present | dot (src/nodes/tsl.rs:609) | tests/nodes_dot_widening.rs, webgpu_materials (graded) |  |
| `cross` | Present | cross (src/nodes/tsl.rs:614) | webgpu_struct_drawindirect (graded) |  |
| `pow` | Present | .pow() (src/nodes/tsl.rs:1674) | webgpu_instance_mesh (graded) |  |
| `pow2` | Present | pow2 (src/nodes/tsl/wrappers.rs:353) | tests/nodes_tsl_batch.rs |  |
| `pow3` | Present | .pow3() (src/nodes/tsl.rs:1679) | tests/nodes_tsl_batch.rs, webgpu_tsl_galaxy (graded) |  |
| `pow4` | Present | pow4 (src/nodes/tsl/wrappers.rs:364) | tests/nodes_tsl_batch.rs |  |
| `transformDirection` | Present | transform_direction (src/nodes/tsl.rs:4918) | webgpu_tsl_raging_sea (graded) |  |
| `transformNormalByViewMatrix` | Present | transform_normal_by_view_matrix (src/nodes/tsl/wrappers.rs:463) | tests/nodes_tsl_batch.rs |  |
| `transformNormalByInverseViewMatrix` | Present | transform_normal_by_inverse_view_matrix (src/nodes/tsl/wrappers.rs:513) | tests/nodes_tsl_batch.rs |  |
| `cbrt` | Present | cbrt (src/nodes/tsl/wrappers.rs:376) | tests/nodes_tsl_batch.rs |  |
| `lengthSq` | Present | length_sq (src/nodes/tsl/wrappers.rs:382) | tests/nodes_tsl_batch.rs |  |
| `mix` | Present | mix (src/nodes/tsl.rs:598) | tests/nodes_custom.rs, webgpu_cubemap_mix (graded) |  |
| `clamp` | Present | .clamp() (src/nodes/tsl.rs:1701) | webgpu_particles (graded) |  |
| `saturate` | Present | .saturate() (src/nodes/tsl.rs:1659) | tests/renderer_sprites.rs, webgpu_shadowmap (graded) |  |
| `refract` | Present | refract (src/nodes/tsl.rs:621) | indirect: used by src/materials/transmission.rs |  |
| `smoothstep` | Present | smoothstep (src/nodes/tsl.rs:807) | tests/nodes_custom.rs, webgpu_tsl_earth (graded) |  |
| `faceForward` | Present | face_forward (src/nodes/tsl/wrappers.rs:388) | tests/nodes_tsl_batch.rs |  |
| `rand` | Present | rand (src/nodes/tsl/wrappers.rs:564) | tests/nodes_tsl_batch.rs |  |
| `mixElement` | Present | NodeRef::mix (src/nodes/tsl.rs:1713) | webgpu_cubemap_mix (graded) | method form |
| `smoothstepElement` | Present | NodeRef::smoothstep (src/nodes/tsl/wrappers.rs:1154) | tests/nodes_tsl_batch.rs | method form |
| `stepElement` | Present | NodeRef::step (src/nodes/tsl/wrappers.rs:1160) | tests/nodes_tsl_batch.rs | method form |
| `faceforward` | Present | faceforward (src/nodes/tsl/wrappers.rs:438) | tests/nodes_tsl_batch.rs | deprecated alias of faceForward |
| `inversesqrt` | Present | inversesqrt (src/nodes/tsl/wrappers.rs:449) | tests/nodes_tsl_batch.rs | deprecated alias of inverseSqrt |
| `checker` | Present | checker (src/nodes/tsl.rs:835) | webgpu_lights_phong (graded) |  |
| `shapeCircle` | Present | shape_circle (src/nodes/tsl.rs:3813) | webgpu_instance_points (graded) |  |

### operators

51 of 54 applicable present (1 Partial, 2 Absent, 14 N.A.).

Missing (Absent): `Switch`, `Stack`.

Partial: `mat4`.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `assign` | Present | .assign() (src/nodes/tsl.rs:1933) | tests/nodes_compute_indirect_wgsl.rs, webgpu_compute_points (graded) |  |
| `addMethodChaining` | N.A. | — | — | JS metaprogramming; TSLCore.js |
| `defined` | N.A. | — | — | JS metaprogramming; TSLCore.js |
| `getConstNodeType` | N.A. | — | — | JS metaprogramming; TSLCore.js |
| `ShaderNode` | N.A. | — | — | JS metaprogramming; TSLCore.js |
| `nodeObject` | N.A. | — | — | JS metaprogramming; TSLCore.js |
| `nodeObjectIntent` | N.A. | — | — | JS metaprogramming; TSLCore.js |
| `nodeObjects` | N.A. | — | — | JS metaprogramming; TSLCore.js |
| `nodeArray` | N.A. | — | — | JS metaprogramming; TSLCore.js |
| `nodeProxy` | N.A. | — | — | JS metaprogramming; TSLCore.js |
| `nodeImmutable` | N.A. | — | — | JS metaprogramming; TSLCore.js |
| `nodeProxyIntent` | N.A. | — | — | JS metaprogramming; TSLCore.js |
| `nodeProxyConstructor` | N.A. | — | — | JS metaprogramming; TSLCore.js |
| `Fn` | Present | shader_fn (src/nodes/tsl.rs:4473) | tests/nodes_mx_library.rs |  |
| `setCurrentStack` | N.A. | — | — | JS metaprogramming; TSLCore.js |
| `getCurrentStack` | N.A. | — | — | JS metaprogramming; TSLCore.js |
| `If` | Present | if_else (src/nodes/tsl.rs:4845) | webgpu_texturegather (graded) |  |
| `Switch` | Absent | — | — | comment only: src/animation/animation_action.rs (false positive) |
| `Stack` | Absent | — | — | bodies are Vec<NodeRef>; block() at src/nodes/tsl.rs:4725 |
| `color` | Present | color (src/nodes/tsl/wrappers.rs:112) | tests/nodes_tsl_batch.rs | takes hex only |
| `float` | Present | float (src/nodes/tsl.rs:267) | tests/nodes_custom.rs, webgpu_compute_texture (graded) |  |
| `int` | Present | int (src/nodes/tsl.rs:272) | tests/nodes_mx_library.rs, webgpu_shadowmap (graded) |  |
| `uint` | Present | uint (src/nodes/tsl.rs:4900) | tests/nodes_compute_indirect_wgsl.rs, webgpu_compute_texture (graded) |  |
| `bool` | Present | boolean (src/nodes/tsl.rs:277) | webgpu_volume_perlin (graded) |  |
| `vec2` | Present | vec2 (src/nodes/tsl.rs:282), vec2_join (:308) | tests/nodes_custom.rs |  |
| `ivec2` | Present | ivec2 (src/nodes/tsl.rs:4297) | webgpu_texturegather (graded) |  |
| `uvec2` | Present | uvec2 (src/nodes/tsl/wrappers.rs:136) | tests/nodes_tsl_batch.rs |  |
| `bvec2` | Present | bvec2 (src/nodes/tsl/wrappers.rs:156) | tests/nodes_tsl_batch.rs |  |
| `vec3` | Present | vec3 (src/nodes/tsl.rs:287), vec3_join (:313) | tests/nodes_custom.rs |  |
| `ivec3` | Present | ivec3 (src/nodes/tsl/wrappers.rs:148) | tests/nodes_tsl_batch.rs |  |
| `uvec3` | Present | uvec3 (src/nodes/tsl/wrappers.rs:140) | tests/nodes_tsl_batch.rs |  |
| `bvec3` | Present | bvec3 (src/nodes/tsl/wrappers.rs:160) | tests/nodes_tsl_batch.rs |  |
| `vec4` | Present | vec4 (src/nodes/tsl.rs:298), vec4_join (:318) | tests/nodes_custom.rs |  |
| `ivec4` | Present | ivec4 (src/nodes/tsl/wrappers.rs:152) | tests/nodes_tsl_batch.rs |  |
| `uvec4` | Present | uvec4 (src/nodes/tsl/wrappers.rs:144) | tests/nodes_tsl_batch.rs |  |
| `bvec4` | Present | bvec4 (src/nodes/tsl/wrappers.rs:164) | tests/nodes_tsl_batch.rs |  |
| `mat2` | Present | mat2 (src/nodes/tsl/wrappers.rs:174) | tests/nodes_tsl_batch.rs |  |
| `mat3` | Present | mat3 (src/nodes/tsl/wrappers.rs:179) | indirect: used by src/nodes/display/sobel.rs |  |
| `mat4` | Partial | mat4 (src/nodes/tsl/wrappers.rs:184) | webgpu_multisampled_renderbuffers (locally graded on Metal, TRS33) | no graded or test check |
| `element` | Present | StorageArray::element (src/nodes/tsl.rs:3644) | tests/nodes_compute_indirect_wgsl.rs, webgpu_compute_points (graded) |  |
| `convert` | Present | NodeRef::to(Type) (src/nodes/tsl.rs) | tests/nodes_custom.rs | method form |
| `split` | Present | NodeRef::swizzle (src/nodes/tsl.rs) | tests/nodes_custom.rs | method form |
| `array` | Present | const_array (src/nodes/tsl.rs:323) | indirect: used by src/nodes/display/bloom.rs |  |
| `add` | Present | .add() (src/nodes/tsl.rs:1528) | tests/nodes_compute_indirect_wgsl.rs, webgpu_clearcoat (graded) |  |
| `sub` | Present | .sub() (src/nodes/tsl.rs:1532) | tests/nodes_custom.rs, webgpu_compute_points (graded) |  |
| `mul` | Present | .mul() (src/nodes/tsl.rs:1536) | tests/nodes_custom.rs, webgpu_compute_points (graded) |  |
| `div` | Present | .div() (src/nodes/tsl.rs:1540) | tests/nodes_texture_wgsl.rs, webgpu_compute_texture (graded) |  |
| `mod` | Present | mod_ (src/nodes/tsl/wrappers.rs:523) | tests/nodes_tsl_batch.rs, webgpu_tsl_halftone (graded) |  |
| `equal` | Present | .equal() (src/nodes/tsl.rs:1549) | webgpu_tsl_interoperability (graded) |  |
| `notEqual` | Present | .not_equal() (src/nodes/tsl.rs:1553) | indirect: used by src/nodes/morph.rs |  |
| `lessThan` | Present | .less_than() (src/nodes/tsl.rs:1569) | tests/nodes_tsl_batch.rs, webgpu_texturegrad (graded) |  |
| `greaterThan` | Present | .greater_than() (src/nodes/tsl.rs:1561) | tests/nodes_mx_noise.rs, webgpu_shadowmap (graded) |  |
| `lessThanEqual` | Present | .less_than_equal() (src/nodes/tsl.rs:1557) | webgpu_compute_points (graded) |  |
| `greaterThanEqual` | Present | .greater_than_equal() (src/nodes/tsl.rs:1565) | webgpu_compute_points (graded) |  |
| `and` | Present | .and() (src/nodes/tsl.rs:1573) | tests/nodes_frame.rs, webgpu_texturegrad (graded) |  |
| `or` | Present | .or() (src/nodes/tsl.rs:1577) | tests/e2e/main.rs |  |
| `not` | Present | .not() (src/nodes/tsl.rs:1581) | tests/nodes_compute_wgsl.rs, webgpu_tsl_angular_slicing (graded) |  |
| `xor` | Present | xor (src/nodes/tsl/wrappers.rs:441) | tests/nodes_tsl_batch.rs |  |
| `bitAnd` | Present | .bit_and() (src/nodes/tsl.rs:1594) | indirect: used by src/nodes/materialx/mx_noise.rs |  |
| `bitNot` | Present | bit_not (src/nodes/tsl/wrappers.rs:446) | tests/nodes_tsl_batch.rs |  |
| `bitOr` | Present | .bit_or() (src/nodes/tsl.rs:1598) | indirect: used by src/nodes/materialx/mx_noise.rs |  |
| `bitXor` | Present | .bit_xor() (src/nodes/tsl.rs:1602) | indirect: used by src/nodes/materialx/mx_noise.rs |  |
| `shiftLeft` | Present | .shift_left() (src/nodes/tsl.rs:1586) | indirect: used by src/nodes/materialx/mx_noise.rs |  |
| `shiftRight` | Present | .shift_right() (src/nodes/tsl.rs:1590) | indirect: used by src/nodes/materialx/mx_noise.rs |  |
| `incrementBefore` | Present | increment_before (src/nodes/tsl/wrappers.rs:509) | tests/nodes_tsl_batch.rs |  |
| `decrementBefore` | Present | decrement_before (src/nodes/tsl/wrappers.rs:514) | tests/nodes_tsl_batch.rs |  |
| `increment` | Present | increment (src/nodes/tsl/wrappers.rs:496) | tests/nodes_tsl_batch.rs |  |
| `decrement` | Present | decrement (src/nodes/tsl/wrappers.rs:503) | tests/nodes_tsl_batch.rs |  |

### conditionals/flow

9 of 13 applicable present (1 Partial, 3 Absent, 0 N.A.).

Missing (Absent): `parameter`, `stack`, `Continue`, `VarIntent`.

Partial: `overloadingFn`.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `parameter` | Absent | — | — | Fn parameters are Rust closures |
| `stack` | Absent | — | — | bodies are Vec<NodeRef>; block() at src/nodes/tsl.rs:4725 |
| `overloadingFn` | Partial | by_position (src/nodes/materialx/mx_noise.rs:834, internal) | — | internal dispatch in MaterialX only |
| `Loop` | Present | loop_n (src/nodes/tsl.rs:4730), loop_update (TRS44), loop_while (TRS45) | webgpu_volume_perlin (graded); tests/renderer_bitonic_sort.rs (`update: '<<= 1'`, TRS44); webgpu_compute_reduce (TRS45: the `while` form and a string `update` naming a var) | docs/nodes.md §97 |
| `Continue` | Present | continue_loop (src/nodes/tsl.rs:6639) | webgpu_postprocessing_ssr (graded); tests/nodes_display_wgsl.rs (ssr_matches_three) |  |
| `Break` | Present | break_loop (src/nodes/tsl.rs:4831) | webgpu_volume_perlin (graded) |  |
| `call` | Present | call (src/nodes/tsl.rs:4511) | tests/nodes_custom.rs |  |
| `select` | Present | wgsl_select (src/nodes/tsl.rs:4887) | webgpu_volume_perlin (graded) |  |
| `Var` | Present | NodeRef::to_var (src/nodes/tsl.rs:454) | tests/nodes_custom.rs | method form |
| `Const` | Present | NodeRef::to_const (src/nodes/tsl.rs:466) | tests/nodes_custom.rs | method form |
| `VarIntent` | Absent | — | — |  |
| `Discard` | Present | discard (src/nodes/tsl.rs:4875) | webgpu_deferred (graded) |  |
| `Return` | Present | return_statement (src/nodes/tsl.rs:4870) | tests/nodes_custom.rs |  |

### textures

17 of 23 applicable present (1 Partial, 5 Absent, 0 N.A.).

Missing (Absent): `cubeTextureBase`, `uniformCubeTexture`, `uniformTexture`, `sampler`, `samplerComparison`.

Partial: `textureLoad`.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `equirectUV` | Present | equirect_uv (src/nodes/tsl.rs:3464) | webgpu_equirectangular (graded) |  |
| `equirectDirection` | Present | equirect_direction (src/nodes/tsl.rs:4394) | tests/nodes_tsl_batch.rs |  |
| `matcapUV` | Present | matcap_uv (src/nodes/tsl.rs:4413) | tests/nodes_tsl_batch.rs |  |
| `maxMipLevel` | Present | max_mip_level (src/nodes/tsl.rs:4432) | tests/nodes_tsl_batch.rs, webgpu_reflection_roughness (graded on Metal, TRS3) | takes the Texture, not a texture node |
| `spritesheetUV` | Present | spritesheet_uv (src/nodes/tsl.rs:4449) | tests/nodes_tsl_batch.rs |  |
| `triplanarTextures` | Present | triplanar_textures (src/nodes/tsl.rs:4471) | tests/nodes_tsl_batch.rs | takes Textures, not texture nodes |
| `triplanarTexture` | Present | triplanar_texture (src/nodes/tsl.rs:3279) | webgpu_materials (graded) |  |
| `cubeTextureBase` | Absent | — | — |  |
| `cubeTexture` | Present | cube_texture (src/nodes/tsl.rs:3581) | tests/renderer_textures.rs, webgpu_instance_uniform (graded) |  |
| `uniformCubeTexture` | Absent | — | — |  |
| `textureBicubicLevel` | Present | texture_bicubic_level (src/nodes/tsl.rs:4511) | tests/nodes_tsl_batch.rs | takes the Texture and uv, not a texture node |
| `textureBicubic` | Present | texture_bicubic (src/nodes/tsl.rs:4502) | tests/nodes_tsl_batch.rs, webgpu_reflection_roughness (over a reflector; graded on Metal, TRS3) | takes the Texture and uv, not a texture node |
| `texture` | Present | texture (src/nodes/tsl.rs:3056) | tests/nodes_texture_wgsl.rs, webgpu_materials (graded) |  |
| `uniformTexture` | Absent | — | — |  |
| `textureLoad` | Partial | texture_load_texel (src/nodes/tsl.rs:4315), texture_load_array (:4331) | webgpu_mesh_batch (graded) | DataTexture/DataArrayTexture only; no general texture(map).load() |
| `textureLevel` | Present | texture_level (src/nodes/tsl.rs:3422) | webgpu_equirectangular (graded) |  |
| `sampler` | Absent | — | — | comment only: src/error.rs |
| `samplerComparison` | Absent | — | — | comment only: src/nodes/builder.rs |
| `textureSize` | Present | texture_size (src/nodes/tsl.rs:4303) | indirect: used by src/nodes/display/box_blur.rs |  |
| `texture3D` | Present | texture_3d (src/nodes/tsl.rs:3092) | tests/nodes_texture_wgsl.rs, webgpu_volume_perlin (graded) |  |
| `texture3DLoad` | Present | texture_3d_load (src/nodes/tsl.rs:4601) | tests/nodes_tsl_batch.rs | filterable volumes only, as texture3D; mip 0 only, no level argument |
| `texture3DLevel` | Present | texture_3d_level (src/nodes/tsl.rs:4613) | tests/nodes_tsl_batch.rs |  |
| `pmremTexture` | Present | PmremEnvironment::new (src/nodes/pmrem_node.rs:64) | tests/nodes_compute_indirect_wgsl.rs, webgpu_clearcoat (graded) |  |

### lighting/material

110 of 121 applicable present (8 Partial, 3 Absent, 0 N.A.).

Missing (Absent): `materialReference`, `lightingContext`, `shadow`.

Partial: `attenuationDistance`, `lights`, `pointShadow`, `BRDF_GGX`, `D_GGX`, `DFGLUT`, `EnvironmentBRDF`, `V_GGX_SmithCorrelated`.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `property` | Present | property (src/nodes/tsl.rs:500) | indirect: used by src/nodes/materialx/mx_noise.rs |  |
| `varyingProperty` | Present | varying_property (src/nodes/tsl.rs:4325) | tests/nodes_wgsl_varying.rs, webgpu_struct_drawindirect (graded) |  |
| `diffuseColor` | Present | diffuse_color (src/nodes/tsl.rs:2749) | webgpu_deferred (graded) |  |
| `diffuseContribution` | Present | diffuse_contribution (src/nodes/tsl.rs:2857) | indirect: used by src/materials/physical.rs |  |
| `diffuseRoughness` | Present | diffuse_roughness (src/nodes/tsl.rs:2874) | webgpu_loader_gltf_diffuse_roughness (graded) |  |
| `emissive` | Present | emissive_color (src/nodes/tsl.rs:2783) | webgpu_mrt (graded) |  |
| `roughness` | Present | roughness (src/nodes/tsl.rs:2844) | tests/e2e/main.rs, webgpu_clearcoat (graded) |  |
| `metalness` | Present | metalness (src/nodes/tsl.rs:2839) | tests/e2e/main.rs, webgpu_clearcoat (graded) |  |
| `clearcoat` | Present | clearcoat (src/nodes/tsl.rs:2912) | webgpu_clearcoat (graded) |  |
| `clearcoatRoughness` | Present | clearcoat_roughness (src/nodes/tsl.rs:2915) | webgpu_clearcoat (graded) |  |
| `sheen` | Present | sheen (src/nodes/tsl.rs:2865) | webgpu_loader_gltf_sheen (graded) |  |
| `sheenRoughness` | Present | sheen_roughness (src/nodes/tsl.rs:2868) | webgpu_loader_gltf_sheen (graded) |  |
| `iridescence` | Present | iridescence (src/nodes/tsl.rs:4026) | webgpu_loader_gltf_iridescence (graded) |  |
| `iridescenceIOR` | Present | iridescence_ior (src/nodes/tsl.rs:4029) | webgpu_loader_gltf_iridescence (graded) |  |
| `iridescenceThickness` | Present | iridescence_thickness (src/nodes/tsl.rs:4033) | webgpu_loader_gltf_iridescence (graded) |  |
| `alphaT` | Present | alpha_t (src/nodes/tsl.rs:2903) | indirect: used by src/materials/node_material.rs |  |
| `anisotropy` | Present | anisotropy (src/nodes/tsl.rs:2900) | webgpu_loader_gltf_anisotropy (graded) | IBL only; direct anisotropic BRDF not ported |
| `anisotropyT` | Present | anisotropy_t (src/nodes/tsl.rs:2906) | indirect: used by src/materials/node_material.rs |  |
| `anisotropyB` | Present | anisotropy_b (src/nodes/tsl.rs:2909) | indirect: used by src/materials/node_material.rs |  |
| `specularColor` | Present | specular_color (src/nodes/tsl.rs:2780) | indirect: used by src/materials/physical.rs |  |
| `specularColorBlended` | Present | specular_color_blended (src/nodes/tsl.rs:2847) | indirect: used by src/materials/physical.rs |  |
| `specularF90` | Present | specular_f90 (src/nodes/tsl.rs:2850) | indirect: used by src/materials/physical.rs |  |
| `shininess` | Present | shininess (src/nodes/tsl.rs:2777) | webgpu_lights_phong (graded) |  |
| `output` | Present | output_property (src/nodes/tsl.rs:2771) | tests/renderer_mrt.rs, webgpu_mrt (graded) |  |
| `dashSize` | Present | dash_size (src/nodes/tsl.rs:4253) | tests/nodes_line2_dashes.rs (WGSL against three's: screen space, dashOffset, world units); tests/line2_dashes_frames.rs (the cuts judged per pixel on the port's frame and three's) | Line2's `_useDash` (TRS64) and `LineDashedNodeMaterial` (TRS65) |
| `gapSize` | Present | gap_size (src/nodes/tsl.rs:4259) | tests/nodes_line2_dashes.rs (WGSL against three's: screen space, dashOffset, world units); tests/line2_dashes_frames.rs (the cuts judged per pixel on the port's frame and three's) | Line2's `_useDash` (TRS64) and `LineDashedNodeMaterial` (TRS65) |
| `pointWidth` | Present | point_width (src/nodes/tsl.rs:3699) | tests/nodes_tsl_batch.rs (point_width_matches) |  |
| `ior` | Present | ior (src/nodes/tsl.rs:2854) | webgpu_furnace_test (graded) |  |
| `transmission` | Present | transmission (src/nodes/tsl.rs:2920) | webgpu_materials_transmission (graded), webgpu_loader_gltf_transmission (graded), webgpu_loader_gltf_anisotropy (graded); tests/nodes_transmission_wgsl.rs | back-side and front-side viewport copies as in three (docs/nodes.md §96.3); dispersion is its own row |
| `thickness` | Present | thickness (src/nodes/tsl.rs:2923) | webgpu_loader_gltf_transmission (graded, thicknessTexture); webgpu_materials_transmission (graded, at the default 0) |  |
| `attenuationDistance` | Partial | attenuation_distance (src/nodes/tsl.rs:2926) | webgpu_materials_transmission (graded, at the default) | no graded page sets a finite attenuation distance |
| `attenuationColor` | Present | attenuation_color (src/nodes/tsl.rs:2929) | webgpu_shadowmap_opacity (graded) |  |
| `dispersion` | Present | dispersion (src/nodes/tsl.rs), ibl_volume_refraction (src/materials/transmission.rs) | webgpu_loader_gltf_dispersion (graded on Metal, TRS3) | getIBLVolumeRefraction's Loop over three IORs, unrolled |
| `retroreflectivity` | Present | retroreflectivity (src/nodes/tsl.rs:4129), assigned in setupVariants (src/materials/node_material.rs) | tests/materials_retroreflection.rs (against three's band fragment); webgpu_materials_retroreflection (graded on Metal, TRS27, 0 of 100000) | `retroreflectivityNode` is not ported (the uniform only) |
| `ambientOcclusion` | Present | ambient_occlusion (src/nodes/tsl.rs:2826) | indirect: used by src/materials/physical.rs |  |
| `materialAlphaTest` | Present | material_alpha_test (src/nodes/tsl.rs:2161) | tests/nodes_display_wgsl.rs (gltf_transmission_gold_leaf_alpha_test_matches_three); webgpu_loader_gltf_transmission (graded) |  |
| `materialColor` | Present | material_color (src/nodes/tsl.rs:2141) | indirect: used by src/renderer/mod.rs |  |
| `materialShininess` | Present | material_shininess (src/nodes/tsl.rs:2183) | indirect: used by src/renderer/mod.rs |  |
| `materialEmissive` | Present | material_emissive (src/nodes/tsl.rs:2203) | indirect: used by src/renderer/mod.rs |  |
| `materialOpacity` | Present | material_opacity (src/nodes/tsl.rs:2151) | indirect: used by src/renderer/mod.rs |  |
| `materialSpecular` | Present | material_specular (src/nodes/tsl.rs:2193) | indirect: used by src/renderer/mod.rs |  |
| `materialSpecularIntensity` | Present | material_specular_intensity (src/nodes/tsl.rs:1233) | indirect: used by src/renderer/mod.rs |  |
| `materialSpecularColor` | Present | material_specular_color (src/nodes/tsl.rs:1243) | indirect: used by src/renderer/mod.rs |  |
| `materialSpecularStrength` | Present | material_specular_strength (src/nodes/tsl.rs:2674) | tests/nodes_tsl_batch.rs (material_defaults_match, material_maps_match) | takes the material; Phong's direct lobe is scaled by it (TRS7) |
| `materialReflectivity` | Present | material_reflectivity (src/nodes/tsl.rs:2244) | indirect: used by src/renderer/mod.rs |  |
| `materialRoughness` | Present | material_roughness (src/nodes/tsl.rs:1389); with its map, material_roughness_value | indirect: used by src/renderer/mod.rs; tests/nodes_display_wgsl.rs (ssr_denoise_page_floor) | the uniform alone is material_roughness; the map-resolved node three's name stands for is material_roughness_value (docs/nodes.md §89.2) |
| `materialDiffuseRoughness` | Present | material_diffuse_roughness (src/nodes/tsl.rs:1287) | indirect: used by src/renderer/mod.rs |  |
| `materialMetalness` | Present | material_metalness (src/nodes/tsl.rs:1212); with its map, material_metalness_value | indirect: used by src/renderer/mod.rs; tests/nodes_display_wgsl.rs (ssr_denoise_page_floor) | the uniform alone is material_metalness; the map-resolved node three's name stands for is material_metalness_value (docs/nodes.md §89.2) |
| `materialNormal` | Present | material_normal (src/nodes/tsl.rs:2650) | tests/nodes_tsl_batch.rs (material_defaults_match, material_normal_maps_match, material_normal_map_matches, material_normal_bump_matches, material_normal_flat_matches) | takes the material and reads its side and flatShading, not a tangent attribute; built outside the NORMAL sub-build, as in a fragmentNode (docs/nodes.md §68.4) |
| `materialClearcoat` | Present | material_clearcoat (src/nodes/tsl.rs:1310) | indirect: used by src/renderer/mod.rs |  |
| `materialClearcoatRoughness` | Present | material_clearcoat_roughness (src/nodes/tsl.rs:1320) | indirect: used by src/renderer/mod.rs |  |
| `materialClearcoatNormal` | Present | material_clearcoat_normal (src/nodes/tsl.rs:2665) | tests/nodes_tsl_batch.rs (material_defaults_match, material_normal_maps_match, material_normal_flat_matches) | takes the material and reads its side and flatShading (docs/nodes.md §68.4) |
| `materialRotation` | Present | material_rotation (src/nodes/tsl.rs:2171) | indirect: used by src/renderer/mod.rs |  |
| `materialSheen` | Present | material_sheen (src/nodes/tsl.rs:1256) | indirect: used by src/renderer/mod.rs |  |
| `materialSheenRoughness` | Present | material_sheen_roughness (src/nodes/tsl.rs:1276) | indirect: used by src/renderer/mod.rs |  |
| `materialAnisotropy` | Present | material_anisotropy (src/nodes/tsl/lighting.rs:39) | tests/nodes_tsl_batch.rs (material_anisotropy_matches, material_anisotropy_map_matches); webgpu_loader_gltf_anisotropy (graded) | takes the material; the physical setup reads its vector from it |
| `materialIridescence` | Present | material_iridescence (src/nodes/tsl.rs:1720) | webgpu_loader_gltf_iridescence (graded) | no map branch, as in three |
| `materialIridescenceIOR` | Present | material_iridescence_ior (src/nodes/tsl.rs:1730) | webgpu_loader_gltf_iridescence (graded) |  |
| `materialIridescenceThickness` | Present | material_iridescence_thickness_max / _min (src/nodes/tsl.rs:1742), mapped in src/materials/node_material.rs | webgpu_loader_gltf_iridescence (graded); tests/nodes_display_wgsl.rs (gltf_iridescence_lamp_matches_three) | the range is two f32 uniforms, as three's two `reference`s |
| `materialTransmission` | Present | material_transmission (src/nodes/tsl.rs:1330) | indirect: used by src/renderer/mod.rs |  |
| `materialThickness` | Present | material_thickness (src/nodes/tsl.rs:1340) | indirect: used by src/renderer/mod.rs |  |
| `materialIOR` | Present | material_ior (src/nodes/tsl.rs:1223) | indirect: used by src/renderer/mod.rs |  |
| `materialAttenuationDistance` | Present | material_attenuation_distance (src/nodes/tsl.rs:1350) | indirect: used by src/renderer/mod.rs |  |
| `materialAttenuationColor` | Present | material_attenuation_color (src/nodes/tsl.rs:1360) | indirect: used by src/renderer/mod.rs |  |
| `materialLineScale` | Present | material_line_scale (src/nodes/tsl.rs:3353) | tests/nodes_line2_dashes.rs (WGSL against three's: screen space, dashOffset, world units); tests/line2_dashes_frames.rs (the cuts judged per pixel on the port's frame and three's) | Line2's `_useDash` (TRS64) and `LineDashedNodeMaterial` (TRS65) |
| `materialLineDashSize` | Present | material_line_dash_size (src/nodes/tsl.rs:3363) | tests/nodes_line2_dashes.rs (WGSL against three's: screen space, dashOffset, world units); tests/line2_dashes_frames.rs (the cuts judged per pixel on the port's frame and three's) | Line2's `_useDash` (TRS64) and `LineDashedNodeMaterial` (TRS65) |
| `materialLineGapSize` | Present | material_line_gap_size (src/nodes/tsl.rs:3373) | tests/nodes_line2_dashes.rs (WGSL against three's: screen space, dashOffset, world units); tests/line2_dashes_frames.rs (the cuts judged per pixel on the port's frame and three's) | Line2's `_useDash` (TRS64) and `LineDashedNodeMaterial` (TRS65) |
| `materialLineWidth` | Present | material_line_width (src/nodes/tsl.rs:2343) | examples/dump_wgsl.rs (manual WGSL diff) |  |
| `materialLineDashOffset` | Present | material_line_dash_offset (src/nodes/tsl.rs:3387) | tests/nodes_line2_dashes.rs (WGSL against three's: screen space, dashOffset, world units); tests/line2_dashes_frames.rs (the cuts judged per pixel on the port's frame and three's) | Line2's `_useDash` (TRS64) and `LineDashedNodeMaterial` (TRS65); the literal `0.0` when built at `dashOffset = 0`, as `MaterialNode` makes it |
| `materialPointSize` | Present | material_point_size (src/nodes/tsl.rs:2613) | tests/nodes_tsl_batch.rs (material_point_size_matches) | the points flow sizes by sizeNode, not this uniform |
| `materialDispersion` | Present | material_dispersion (src/nodes/tsl.rs), MeshBasicNodeMaterial::dispersion | webgpu_loader_gltf_dispersion (graded on Metal, TRS3); src/materials/fields.rs registry test |  |
| `materialRetroreflectivity` | Present | material_retroreflectivity (src/nodes/tsl.rs:2926), MeshBasicNodeMaterial::retroreflectivity (src/materials/mod.rs:611) | tests/materials_retroreflection.rs; webgpu_materials_retroreflection (graded on Metal, TRS27) |  |
| `materialLightMap` | Present | material_light_map (src/nodes/tsl.rs:2683) | tests/nodes_tsl_batch.rs (material_defaults_match, material_maps_match) | takes the material; the Phong-model flow adds it to the irradiance (TRS7); Basic and Standard leave it to this accessor |
| `materialAO` | Present | material_ao (src/nodes/tsl.rs:2692) | tests/nodes_tsl_batch.rs (material_defaults_match, material_maps_match) | takes the material |
| `materialAnisotropyVector` | Present | material_anisotropy_vector (src/nodes/tsl.rs:1300) | indirect: used by src/materials/node_material.rs |  |
| `materialRefractionRatio` | Present | material_refraction_ratio (src/nodes/tsl.rs:2728) | tests/nodes_tsl_batch.rs (reflect_refract_match), tests/nodes_accessor_uniforms.rs | `MeshBasicNodeMaterial::refraction_ratio`: 0.98 for Basic, Lambert and Phong, 0 for the other constructors (docs/nodes.md §67.3) |
| `materialEnvIntensity` | Present | material_env_intensity (src/nodes/tsl.rs:2234) | src/materials/environment.rs env_intensity test; webgpu_materials_displacementmap (envMapIntensity, graded on Metal, TRS3) | the material's envMapIntensity when it has its own environment, else the scene's environmentIntensity |
| `materialEnvRotation` | Present | material_env_rotation (src/nodes/tsl.rs:2254) | webgpu_instance_uniform (graded) |  |
| `materialReference` | Absent | — | — | comment only: src/materials/toon.rs |
| `rangeFogFactor` | Present | range_fog_factor_with_view_z (src/nodes/tsl.rs:924) | tests/nodes_custom.rs |  |
| `densityFogFactor` | Present | density_fog_factor (src/nodes/tsl.rs:943) | used by src/objects/fog.rs; webgpu_custom_fog_scattering (over a pass's `getViewZ`, mixing a `gaussianBlur`; graded on Metal, TRS5) |  |
| `exponentialHeightFogFactor` | Present | exponential_height_fog_factor (src/nodes/tsl.rs:974) | webgpu_fog_height (graded) |  |
| `fog` | Present | fog (src/nodes/tsl.rs:1001) | tests/nodes_custom.rs, webgpu_fog_height (graded) |  |
| `lightShadowMatrix` | Present | shadow_matrix (src/nodes/tsl.rs:1419) | tests/nodes_tsl_batch.rs (light_projection_uv_matches); src/renderer/mod.rs unit tests (shadow_matrix_follows_a_light_that_casts_no_shadow, shadow_matrix_refresh_depends_on_the_shadow_being_rendered) | one node per light; refreshed for a light whose shadow is not rendered (docs/nodes.md §68.1–68.2) |
| `lightProjectionUV` | Present | light_projection_uv (src/nodes/tsl.rs:1444) | tests/nodes_tsl_batch.rs (light_projection_uv_matches) | the light by index; position explicit |
| `lightPosition` | Present | light_world_position (src/nodes/tsl.rs:1081) | webgpu_lights_phong (graded) |  |
| `lightTargetPosition` | Present | light_target_position (src/nodes/tsl.rs:1091) | indirect: used by src/nodes/tsl.rs |  |
| `lightViewPosition` | Present | light_view_position (src/nodes/tsl.rs:1059) | indirect: used by src/materials/phong.rs |  |
| `lightTargetDirection` | Present | light_target_direction (src/nodes/tsl.rs:4926) | indirect: used by src/materials/phong.rs |  |
| `lights` | Partial | lights (src/nodes/tsl/lighting.rs:503) | webgpu_lights_selective (graded) | light indices for MeshBasicNodeMaterial::lights_node (src/materials/mod.rs:310), not a LightsNode a graph can use |
| `lightingContext` | Absent | — | — | Not ported: no context node to wrap with. The port drives a LightingModel from the material flow (MeshBasicNodeMaterial::lighting_model, lighting_model::lights_node) |
| `shadowPositionWorld` | Present | shadow_position_world (src/nodes/tsl.rs:4908) | indirect: used by src/lights/point_shadow.rs |  |
| `BasicPointShadowFilter` | Present | basic_point_shadow_filter (src/lights/point_shadow.rs:88) | indirect: used by src/lights/shadow_filter.rs |  |
| `PointShadowFilter` | Present | point_shadow_filter (src/lights/point_shadow.rs:107) | indirect: used by src/lights/shadow_filter.rs |  |
| `pointShadow` | Partial | point_shadow (src/lights/point_shadow.rs:157, pub(crate)) | webgpu_shadowmap_pointlight graded via renderer | internal only |
| `directPointLight` | Present | direct_point_light (src/nodes/tsl.rs:1458) | tests/nodes_tsl_batch.rs (direct_point_light_matches) | returns the (lightDirection, lightColor) pair |
| `getDistanceAttenuation` | Present | distance_attenuation (src/materials/phong.rs:29) | indirect: used by src/materials/phong.rs |  |
| `shadow` | Absent | — | — | Not ported: needs node-owned shadow maps. Three's ShadowNode renders its own map in updateBefore; the port's are owned by the renderer per light (ShadowMap, src/materials/phong.rs:107) |
| `BasicShadowFilter` | Present | basic_shadow_filter (src/lights/shadow_filter.rs:186) | indirect: used by src/lights/mod.rs |  |
| `PCFShadowFilter` | Present | pcf_shadow_filter (src/lights/shadow_filter.rs:194) | indirect: used by src/lights/mod.rs |  |
| `VSMShadowFilter` | Present | vsm_shadow_filter (src/lights/shadow_filter.rs:227) | indirect: used by src/lights/mod.rs |  |
| `BRDF_EON` | Present | brdf_eon (src/materials/physical.rs:364) | indirect: used by src/materials/physical.rs |  |
| `EON_DirectionalAlbedo` | Present | eon_directional_albedo (src/materials/physical.rs:339) | indirect: used by src/materials/physical.rs |  |
| `BRDF_GGX` | Partial | brdf_ggx (src/materials/physical.rs:126) | webgpu_clearcoat (graded) | anisotropic branch missing; the iridescence branch is ported but no graded page reaches it (docs/nodes.md §95.2) |
| `BRDF_Lambert` | Present | brdf_lambert (src/materials/phong.rs:66) | indirect: used by src/materials/toon.rs |  |
| `BRDF_Sheen` | Present | brdf_sheen (src/materials/physical.rs:228) | indirect: used by src/materials/physical.rs |  |
| `D_GGX` | Partial | d_ggx (src/materials/physical.rs:102) | — | internal only (not public) |
| `D_GGX_Anisotropic` | Present | d_ggx_anisotropic (src/nodes/tsl/lighting.rs:69) | tests/nodes_tsl_batch.rs (anisotropic_ggx_matches) | standalone: BRDF_GGX's anisotropic branch is not wired (docs/nodes.md §26.5) |
| `DFGLUT` | Partial | dfg_lut (src/materials/dfg_lut.rs:47) | — | internal only (not public) |
| `EnvironmentBRDF` | Partial | Physical::environment_brdf (src/materials/physical.rs:569) | — | internal only (not public) |
| `F_Schlick` | Present | f_schlick (src/materials/phong.rs:72) | indirect: used by src/materials/physical.rs |  |
| `Schlick_to_F0` | Present | schlick_to_f0 (src/nodes/tsl/lighting.rs:188) | tests/nodes_tsl_batch.rs (schlick_to_f0_matches) | PhysicalLightingModel.start()'s iridescence block calls it; webgpu_loader_gltf_iridescence (graded) |
| `V_GGX_SmithCorrelated` | Partial | v_ggx_smith_correlated (src/materials/physical.rs:63) | — | internal only (not public) |
| `V_GGX_SmithCorrelated_Anisotropic` | Present | v_ggx_smith_correlated_anisotropic (src/nodes/tsl/lighting.rs:123) | tests/nodes_tsl_batch.rs (anisotropic_ggx_matches) | standalone: BRDF_GGX's anisotropic branch is not wired (docs/nodes.md §26.5) |
| `LTC_Evaluate` | Present | ltc_evaluate (src/nodes/tsl/lighting.rs:379) | tests/nodes_tsl_batch.rs (ltc_matches) | read by RectAreaLight's `directRectArea` (webgpu_lights_rectarealight, TRS35) |
| `LTC_Evaluate_Volume` | Present | ltc_evaluate_volume (src/nodes/tsl/lighting.rs:442) | tests/nodes_tsl_batch.rs (ltc_matches) | read by RectAreaLight's `directRectArea` (webgpu_lights_rectarealight, TRS35) |
| `LTC_Uv` | Present | ltc_uv (src/nodes/tsl/lighting.rs:221) | tests/nodes_tsl_batch.rs (ltc_matches) | read by RectAreaLight's `directRectArea` (webgpu_lights_rectarealight, TRS35) |
| `getGeometryRoughness` | Present | geometry_roughness (src/materials/physical.rs:35) | indirect: used by src/materials/physical.rs |  |
| `getParallaxCorrectNormal` | Present | get_parallax_correct_normal (src/nodes/tsl.rs:1217) | tests/nodes_tsl_batch.rs (parallax_correct_normal_matches); webgpu_materials_envmaps_bpcem (the floor's box-projected `envNode`, TRS38) |  |
| `getRoughness` | Present | get_roughness (src/materials/physical.rs:51) | indirect: used by src/materials/node_material.rs |  |
| `getShIrradianceAt` | Present | get_sh_irradiance_at (src/nodes/tsl.rs:4280) | webgpu_lightprobe (graded); tests/nodes_light_probe.rs |  |

### accessors

79 of 94 applicable present (8 Partial, 7 Absent, 1 N.A.).

Missing (Absent): `bufferAttribute`, `dynamicBufferAttribute`, `instancedDynamicBufferAttribute`, `buffer`, `cameraIndex`, `rendererReference`, `reference`.

Partial: `tangentViewFrame`, `bitangentViewFrame`, `builtin`, `cameraViewport`, `instance`, `instancedMesh`, `batchIndirectIndex`, `referenceBuffer`.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `bufferAttribute` | Absent | — | — | comment only: src/core/buffer_geometry.rs |
| `dynamicBufferAttribute` | Absent | — | — |  |
| `instancedBufferAttribute` | Present | instanced_buffer_attribute (src/nodes/tsl.rs:4395) | webgpu_reflection (four per-instance attributes through instanced_data_attribute on a plain Mesh with a `count`; graded on Metal, TRS30); indirect: used by src/nodes/lines.rs |  |
| `instancedDynamicBufferAttribute` | Absent | — | — |  |
| `TBNViewMatrix` | Present | tbn_view_matrix (src/nodes/tsl.rs:1427) | indirect: used by src/materials/node_material.rs |  |
| `parallaxDirection` | Present | parallax_direction (src/nodes/tsl.rs:3555) | tests/nodes_tsl_batch.rs (parallax_matches) |  |
| `parallaxUV` | Present | parallax_uv (src/nodes/tsl.rs:3565) | tests/nodes_tsl_batch.rs (parallax_matches) | returns a vec3, as three's does |
| `bentNormalView` | Present | bent_normal_view (src/nodes/tsl.rs:2990) | indirect: used by src/materials/environment.rs |  |
| `uniformArray` | Present | uniform_array_f32 (src/nodes/tsl.rs:4036) | indirect: used by src/nodes/display/fxaa.rs |  |
| `bitangentGeometry` | Present | bitangent_geometry (src/nodes/tsl.rs:3500) | tests/nodes_tsl_batch.rs (bitangent_geometry_matches) | three `.once( [ 'NORMAL' ] )`s `getBitangent`, so every bitangent in one shader shares the first one built; the port builds each from its own normal and tangent |
| `bitangentLocal` | Present | bitangent_local (src/nodes/tsl.rs:3518) | tests/nodes_tsl_batch.rs (bitangent_local_matches) | see bitangentGeometry |
| `bitangentView` | Present | bitangent_view (src/nodes/tsl.rs:3424) | indirect: used by src/nodes/tsl.rs |  |
| `bitangentWorld` | Present | bitangent_world (src/nodes/tsl.rs:3536) | tests/nodes_tsl_batch.rs (bitangent_world_matches) | see bitangentGeometry |
| `clipping` | Present | clipping (src/nodes/clipping.rs:175, pub(crate)) | tests/nodes_clipping_wgsl.rs; webgpu_clipping (graded) | built by NodeMaterial.setupClipping() from a `ClippingGroup`, as in three; not public |
| `clippingAlpha` | Present | clipping_alpha (src/nodes/clipping.rs:216, pub(crate)) | tests/nodes_clipping_wgsl.rs; webgpu_clipping (graded) | built by NodeMaterial.setupClipping() from a `ClippingGroup`, as in three; not public |
| `hardwareClipping` | Present | hardware_clipping (src/nodes/clipping.rs:262, pub(crate)) | tests/nodes_clipping_wgsl.rs; webgpu_clipping (graded) | built by NodeMaterial.setupHardwareClipping() from a `ClippingGroup`, as in three; not public |
| `tangentViewFrame` | Partial | inline in tangent_attribute_frame (src/nodes/tsl.rs:2983, internal) | — | internal only |
| `bitangentViewFrame` | Partial | inline in tangent_attribute_frame (src/nodes/tsl.rs:2983, internal) | — | internal only |
| `buffer` | Absent | — | — |  |
| `builtin` | Partial | Builtin enum (src/nodes/node.rs) | — | closed enum; no arbitrary builtin(name) |
| `cameraIndex` | Absent | — | — | UniformGroup::CameraIndex only (internal) |
| `cameraNear` | Present | camera_near (src/nodes/tsl.rs:2453) | tests/nodes_tsl_batch.rs (camera_near_far_and_normal_matrix_match) |  |
| `cameraFar` | Present | camera_far (src/nodes/tsl.rs:2463) | tests/nodes_tsl_batch.rs (camera_near_far_and_normal_matrix_match) |  |
| `cameraProjectionMatrix` | Present | camera_projection_matrix (src/nodes/tsl.rs:2079) | webgpu_materials (graded) |  |
| `cameraProjectionMatrixInverse` | Present | camera_projection_matrix_inverse (src/nodes/tsl.rs:2320) | examples/dump_wgsl.rs (manual WGSL diff) |  |
| `cameraViewMatrix` | Present | camera_view_matrix (src/nodes/tsl.rs:2089) | webgpu_tsl_raging_sea (graded) |  |
| `cameraWorldMatrix` | Present | camera_world_matrix (src/nodes/tsl.rs:2099) | examples/dump_wgsl.rs (manual WGSL diff) |  |
| `cameraNormalMatrix` | Present | camera_normal_matrix (src/nodes/tsl.rs:2480) | tests/nodes_tsl_batch.rs (camera_near_far_and_normal_matrix_match) | identity, as WebGPURenderer writes it; no ArrayCamera element |
| `cameraPosition` | Present | camera_position (src/nodes/tsl.rs:2109) | webgpu_tsl_earth (graded) |  |
| `cameraViewport` | Partial | camera_viewport (src/materials/transmission.rs:164, internal) | — | internal only |
| `vertexColor` | Present | vertex_color (src/nodes/tsl.rs:2020) | webgpu_loader_gltf_transmission (graded, COLOR_0 vec4) |  |
| `instanceColor` | Present | instance_color (src/nodes/tsl.rs:4133) | examples/dump_wgsl.rs (manual WGSL diff) |  |
| `instance` | Partial | renderer builds instancing (src/renderer/mod.rs) | — | internal only; no public instance() node |
| `instancedMesh` | Partial | renderer builds instancing (src/renderer/mod.rs) | — | internal only; graded via webgpu_instance_uniform |
| `batchColor` | Present | batch_color (src/nodes/batch.rs:36) | indirect: used by src/materials/node_material.rs |  |
| `batchIndirectIndex` | Partial | batch_indirect_index (src/nodes/batch.rs:42, internal) | — | internal only |
| `batch` | Present | batch (src/nodes/batch.rs:63) | examples/dump_wgsl.rs (manual WGSL diff) |  |
| `rendererReference` | Absent | — | — |  |
| `morphReference` | Present | morph_reference (src/nodes/morph.rs:162) | indirect: used by src/materials/node_material.rs; webgpu_instancing_morph (locally graded on Metal, TRS39) | the instanced branch (`mesh.count > 1 && morphTexture`: `textureLoad( morphTexture, ivec2( i + 1, instanceIndex ) ).r`) since TRS39 |
| `modelDirection` | Present | model_direction (src/nodes/tsl.rs:2630) | tests/nodes_tsl_batch.rs (model_scopes_match) |  |
| `modelWorldMatrix` | Present | model_world_matrix (src/nodes/tsl.rs:2121) | tests/nodes_tsl_batch.rs |  |
| `modelPosition` | Present | model_position (src/nodes/tsl.rs:2636) | tests/nodes_tsl_batch.rs (model_scopes_match) |  |
| `modelScale` | Present | model_scale (src/nodes/tsl.rs:2642) | tests/nodes_tsl_batch.rs (model_scopes_match) |  |
| `modelViewPosition` | Present | model_view_position (src/nodes/tsl.rs:2648) | tests/nodes_tsl_batch.rs (model_scopes_match) |  |
| `modelRadius` | Present | model_radius (src/nodes/tsl.rs:2654) | tests/nodes_tsl_batch.rs (model_scopes_match) |  |
| `modelNormalMatrix` | Present | model_normal_matrix (src/nodes/tsl.rs:2131) | webgpu_tsl_raging_sea (graded) |  |
| `modelWorldMatrixInverse` | Present | model_world_matrix_inverse (src/nodes/tsl.rs:2332) | examples/dump_wgsl.rs (manual WGSL diff) |  |
| `modelViewMatrix` | Present | model_view_matrix (src/nodes/tsl.rs:2380) | examples/dump_wgsl.rs (manual WGSL diff) |  |
| `mediumpModelViewMatrix` | Present | mediump_model_view_matrix (src/nodes/tsl.rs:2573) | tests/nodes_tsl_batch.rs (model_view_precision_matches) | a fresh product per call (the port counts uses across both stages) |
| `highpModelViewMatrix` | Present | highp_model_view_matrix (src/nodes/tsl.rs:2585) | tests/nodes_tsl_batch.rs (model_view_precision_matches) | no ArrayCamera element |
| `highpModelNormalViewMatrix` | Present | highp_model_normal_view_matrix (src/nodes/tsl.rs:2601) | tests/nodes_tsl_batch.rs (model_view_precision_matches) | no ArrayCamera element |
| `modelViewProjection` | Present | model_view_projection (src/nodes/tsl.rs:2729) | indirect: used by src/materials/node_material.rs |  |
| `normalGeometry` | Present | normal_geometry (src/nodes/tsl.rs:1971) | indirect: used by src/nodes/tsl.rs |  |
| `normalLocal` | Present | normal_local (src/nodes/tsl.rs:2375) | webgpu_materials (graded) |  |
| `normalFlat` | Present | normal_flat (src/nodes/tsl.rs:3177) | indirect: used by src/nodes/tsl.rs |  |
| `normalViewGeometry` | Present | normal_view_geometry (src/nodes/tsl.rs:2465) | indirect: used by src/materials/physical.rs |  |
| `normalWorldGeometry` | Present | normal_world_geometry (src/nodes/tsl.rs:2713) | webgpu_pmrem_cubemap (graded) |  |
| `normalView` | Present | normal_view (src/nodes/tsl.rs:2532) | webgpu_deferred (graded) |  |
| `normalWorld` | Present | normal_world (src/nodes/tsl.rs:2698) | tests/renderer_textures.rs, webgpu_instance_mesh (graded) |  |
| `clearcoatNormalView` | Present | clearcoat_normal_view (src/nodes/tsl.rs:2968) | indirect: used by src/materials/environment.rs |  |
| `transformNormal` | Present | transform_normal (src/nodes/tsl/wrappers.rs:478) | tests/nodes_tsl_batch.rs (transform_normal_matches) | also `NodeRef::transform_normal` |
| `transformNormalToView` | Present | transform_normal_to_view (src/nodes/tsl/wrappers.rs:496) | tests/nodes_tsl_batch.rs (transform_normal_to_view_matches; webgpu_tsl_raging_sea (graded)) | reads `modelNormalViewMatrix` from the context at construction |
| `objectDirection` | Present | object_direction (src/nodes/tsl.rs:4950) | tests/nodes_tsl_batch.rs (object_scopes_match) | takes `&ObjectRef`; refreshes the world matrix and negates for a camera, as getWorldDirection() |
| `objectWorldMatrix` | Present | object_world_matrix (src/nodes/tsl.rs:3789) | webgpu_skinning_points (graded) |  |
| `objectPosition` | Present | object_position (src/nodes/tsl.rs:4967) | tests/nodes_tsl_batch.rs (object_scopes_match) | takes `&ObjectRef` |
| `objectScale` | Present | object_scale (src/nodes/tsl.rs:4976) | tests/nodes_tsl_batch.rs (object_scopes_match) | takes `&ObjectRef` |
| `objectViewPosition` | Present | object_view_position (src/nodes/tsl.rs:4985) | tests/nodes_tsl_batch.rs (object_scopes_match) | takes `&ObjectRef` |
| `objectRadius` | Present | object_radius (src/nodes/tsl.rs:4996) | tests/nodes_tsl_batch.rs (object_scopes_match) | takes `&ObjectRef`; the drawn object's geometry, the target's matrixWorld, as three |
| `pointUV` | N.A. | — | — | GLSL-only; PointUVNode.js |
| `clipSpace` | Present | clip_space (src/nodes/tsl.rs:3056) | tests/nodes_tsl_batch.rs (clip_space_matches) | fragment stage only; reads the `clipSpace` build-context key (docs/nodes.md §67) |
| `positionGeometry` | Present | position_geometry (src/nodes/tsl.rs:1966) | webgpu_deferred (graded) |  |
| `positionLocal` | Present | position_local (src/nodes/tsl.rs:2366) | tests/nodes_mx_library.rs, webgpu_layers (graded) |  |
| `positionPrevious` | Present | position_previous (src/nodes/tsl.rs:2933) | webgpu_postprocessing_motion_blur (graded); tests/velocity_frames.rs | skinning reassigns it under last frame's bones when the MRT has a velocity output |
| `positionWorld` | Present | position_world (src/nodes/tsl.rs:2396) | webgpu_materials (graded) |  |
| `positionWorldDirection` | Present | position_world_direction (src/nodes/tsl.rs:2407) | webgpu_equirectangular (graded) |  |
| `positionView` | Present | position_view (src/nodes/tsl.rs:3550) | webgpu_deferred (graded); tests/renderer_vertex_node_fog.rs, webgpu_compute_birds (TRS38) | a material with a `vertexNode` rebuilds it in the fragment stage from `clipSpace` (TRS38) |
| `positionViewDirection` | Present | position_view_direction (src/nodes/tsl.rs:3255) | webgpu_deferred (graded); webgpu_postprocessing_pixel (orthographic, locally graded on Metal, TRS33) |  |
| `reference` | Absent | — | — | uniform_object / uniform_settable / user_data cover the use; shadow_normal_bias hit is a false positive |
| `referenceBuffer` | Partial | bone_matrices (src/nodes/skinning.rs:33, internal) | — | internal only; skinning |
| `reflectView` | Present | reflect_view (src/nodes/tsl.rs:3606) | tests/nodes_tsl_batch.rs (reflect_refract_match) |  |
| `refractView` | Present | refract_view (src/nodes/tsl.rs:3617) | tests/nodes_tsl_batch.rs (reflect_refract_match) |  |
| `reflectVector` | Present | reflect_vector (src/nodes/tsl.rs:3632) | webgpu_instance_uniform (graded) |  |
| `refractVector` | Present | refract_vector (src/nodes/tsl.rs:3645) | tests/nodes_tsl_batch.rs (reflect_refract_match) |  |
| `skinning` | Present | skinning (src/nodes/skinning.rs:50) | webgpu_skinning_points (graded) |  |
| `computeSkinning` | Present | compute_skinning (src/nodes/skinning.rs:156) | webgpu_skinning_points (graded) |  |
| `backgroundBlurriness` | Present | background_blurriness (src/nodes/tsl.rs:2274) | webgpu_loader_gltf_anisotropy (graded) |  |
| `backgroundIntensity` | Present | background_intensity (src/nodes/tsl.rs:2284) | indirect: used by src/renderer/programs.rs |  |
| `backgroundRotation` | Present | background_rotation (src/nodes/tsl.rs:2264) | indirect: used by src/renderer/programs.rs |  |
| `tangentGeometry` | Present | tangent_geometry (src/nodes/tsl.rs:3431) | tests/nodes_tsl_batch.rs (bitangent_geometry_matches) |  |
| `tangentLocal` | Present | tangent_local (src/nodes/tsl.rs:3436) | tests/nodes_tsl_batch.rs (bitangent_local_matches) |  |
| `tangentView` | Present | tangent_view (src/nodes/tsl.rs:3419) | indirect: used by src/nodes/tsl.rs |  |
| `tangentWorld` | Present | tangent_world (src/nodes/tsl.rs:3464) | tests/nodes_tsl_batch.rs (tangent_world_matches, bitangent_world_matches) |  |
| `uv` | Present | uv (src/nodes/tsl.rs) | tests/nodes_custom.rs, webgpu_tsl_earth (graded) |  |
| `userData` | Present | user_data (src/nodes/tsl.rs:419) | webgpu_sprites (graded) |  |
| `velocity` | Present | velocity (src/nodes/velocity.rs:64) | webgpu_postprocessing_motion_blur (graded); tests/velocity_frames.rs | issue 163 closed |

### display/postprocessing

65 of 75 applicable present (5 Partial, 5 Absent, 0 N.A.).

Missing (Absent): `getScreenPositionFromClip`, `workingToColorSpace`, `convertColorSpace`, `viewportMipTexture`, `viewportOpaqueMipTexture`.

Partial: `colorSpaceToWorking`, `negateOnBackSide`, `viewportTexture`, `viewportDepthTexture`, `passTexture`.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `outputStruct` | Present | output_struct (src/nodes/tsl.rs:558) | tests/nodes_display_wgsl.rs (`dof_coc_matches_three`) |  |
| `getTextureIndex` | Present | get_texture_index (src/nodes/mrt.rs:209) | tests/nodes_tsl_batch.rs (get_texture_index_finds_attachments) | CPU helper over attachment names; Option for -1 |
| `mrt` | Present | mrt (src/nodes/mrt.rs:79) | tests/renderer_mrt.rs, webgpu_deferred (graded) |  |
| `viewportSafeUV` | Present | viewport_safe_uv (src/nodes/display/viewport_texture.rs:200) | webgpu_backdrop (graded); tests/nodes_water_wgsl.rs (Water2Mesh) |  |
| `reflector` | Present | reflector (src/nodes/reflector_node.rs:233) | webgpu_mirror, webgpu_ocean (graded), webgpu_reflection_roughness (resolutionScale 0.5, generateMipmaps; graded on Metal, TRS3), webgpu_reflection_blurred (depth, bounces false; graded on Metal, TRS11), webgpu_materials_retroreflection (its `uvNode` bumped, hash-blurred into an emissive; graded on Metal, TRS27), webgpu_reflection (resolutionScale 0.2, its `uvNode` bumped by a normal map, into a Phong emissive; graded on Metal, TRS30); tests/nodes_water_wgsl.rs (Water2Mesh) |  |
| `rtt` | Present | rtt (src/nodes/display/rtt.rs:73), rtt_with_options | webgpu_postprocessing_anamorphic (graded); webgpu_postprocessing_fog (graded on Metal, TRS28) | the options argument is `rtt_with_options( node, RttOptions )` |
| `convertToTexture` | Present | convert_to_texture (src/nodes/display/rtt.rs:91) | webgpu_postprocessing_ca (graded) | a SampleNode is not passed through; see the `SampleNode` row |
| `getViewPosition` | Present | get_view_position (src/nodes/tsl.rs:900) | indirect: used by src/nodes/display/traa.rs (tests/nodes_display_wgsl.rs traa gates) |  |
| `getScreenPosition` | Present | get_screen_position (src/nodes/tsl.rs:933) | tests/nodes_tsl_batch.rs (screen_position_matches) |  |
| `getScreenPositionFromClip` | Absent | — | — |  |
| `getNormalFromDepth` | Present | get_normal_from_depth (src/nodes/tsl.rs:951) | tests/nodes_tsl_batch.rs (normal_from_depth_matches) | takes the DepthTexture |
| `interleavedGradientNoise` | Present | interleaved_gradient_noise (src/nodes/tsl.rs:4945) | indirect: used by src/nodes/display/radial_blur.rs |  |
| `vogelDiskSample` | Present | vogel_disk_sample (src/nodes/tsl.rs:4966) | indirect: used by src/lights/point_shadow.rs |  |
| `workingToColorSpace` | Absent | — | — | CPU-side ColorManagement only; comment only: src/math/color_management.rs |
| `colorSpaceToWorking` | Partial | srgb_to_working (src/nodes/tsl.rs:4654) | — | sRGB source only; no test calls it |
| `convertColorSpace` | Absent | — | — | CPU-side ColorManagement only |
| `toneMapping` | Present | tone_mapping_node (src/materials/node_material.rs:1058) | tests/nodes_custom.rs, webgpu_custom_fog_background (graded) |  |
| `toneMappingExposure` | Present | tone_mapping_exposure (src/nodes/tsl.rs:1409) | webgpu_clearcoat (graded) |  |
| `renderOutput` | Present | render_output (src/materials/node_material.rs:1040) | tests/nodes_custom.rs, webgpu_mrt (graded) |  |
| `blendBurn` | Present | blend_burn (src/nodes/tsl.rs:5963) | tests/nodes_tsl_batch.rs (blend_modes_match) |  |
| `blendDodge` | Present | blend_dodge (src/nodes/tsl.rs:5988) | tests/nodes_tsl_batch.rs (blend_modes_match) |  |
| `blendScreen` | Present | blend_screen (src/nodes/tsl.rs:6008) | tests/nodes_tsl_batch.rs (blend_modes_match) |  |
| `blendOverlay` | Present | blend_overlay (src/nodes/tsl.rs:4866) | webgpu_backdrop (graded), webgpu_reflection (a vignette over the blurred pass; graded on Metal, TRS30) |  |
| `blendColor` | Present | blend_color (src/nodes/tsl.rs:6029) | tests/nodes_tsl_batch.rs (blend_modes_match) |  |
| `bumpMap` | Present | bump_map_with (src/nodes/tsl.rs:3329) | webgpu_tsl_earth (graded) |  |
| `grayscale` | Present | grayscale (src/nodes/tsl.rs:4851) | webgpu_backdrop, webgpu_tsl_vfx_flames (graded) |  |
| `saturation` | Present | saturation (src/nodes/tsl.rs:4529) | webgpu_postprocessing_difference (graded); tests/nodes_display_wgsl.rs (ssr_denoise_page_grading) | its two `color.rgb` reads share one swizzle, as three's swizzle cache does (docs/nodes.md §89.2) |
| `vibrance` | Present | vibrance (src/nodes/tsl.rs:6058) | tests/nodes_tsl_batch.rs (vibrance_matches) |  |
| `hue` | Present | hue (src/nodes/tsl.rs:4545) | webgpu_postprocessing_bloom_selective (graded) |  |
| `luminance` | Present | luminance (src/nodes/tsl.rs:4523) | tests/nodes_dot_widening.rs, webgpu_postprocessing_difference (graded) |  |
| `cdl` | Present | cdl (src/nodes/tsl.rs:6074) | tests/nodes_tsl_batch.rs (cdl_matches) | every argument explicit; three's defaults are slope/power 1, offset 0, saturation 1, Rec. 709 luminance |
| `posterize` | Present | posterize (src/nodes/tsl.rs:4858) | webgpu_backdrop (graded) |  |
| `frontFacing` | Present | front_facing (src/nodes/tsl.rs:2062) | webgpu_tsl_angular_slicing (graded) |  |
| `faceDirection` | Present | face_direction (src/nodes/tsl.rs:2067) | indirect: used by src/nodes/tsl.rs |  |
| `negateOnBackSide` | Partial | negate_on_back_side (src/nodes/tsl.rs:215, internal) | — | internal only |
| `directionToFaceDirection` | Present | direction_to_face_direction (src/nodes/tsl.rs:231) | tests/nodes_tsl_batch.rs (direction_to_face_direction_matches, direction_to_face_direction_single_sided_matches) | takes the material side, which three reads from the builder (docs/nodes.md §68.3) |
| `normalMap` | Present | normal_map_scaled (src/nodes/tsl.rs:1470) | indirect: used by src/materials/node_material.rs |  |
| `premultiplyAlpha` | Present | premultiply_alpha (src/nodes/tsl.rs:4689) | indirect: used by src/nodes/display/gaussian_blur.rs |  |
| `unpremultiplyAlpha` | Present | unpremultiply_alpha (src/nodes/tsl.rs:4703) | examples/dump_wgsl.rs (manual WGSL diff) |  |
| `screenDPR` | Present | screen_dpr (src/nodes/tsl.rs:2315) | examples/dump_wgsl.rs (manual WGSL diff) |  |
| `screenUV` | Present | screen_uv (src/nodes/tsl.rs:2354) | webgpu_layers (graded) |  |
| `screenSize` | Present | screen_size (src/nodes/tsl.rs:2919), the viewport_size uniform | tests/nodes_tsl_batch.rs (viewport_coords_match); tests/nodes_display_wgsl.rs (webgpu_postprocessing_retro m10: bayerDither, scanlines) | the same node as viewportSize; they differ only under a viewport smaller than the target |
| `screenCoordinate` | Present | frag_coord (src/nodes/tsl.rs:2073) | webgpu_tsl_halftone (graded) |  |
| `viewport` | Present | viewport (src/nodes/tsl.rs:2309) | tests/renderer_half_float_target.rs, webgpu_postprocessing_anamorphic (graded) |  |
| `viewportSize` | Present | viewport_size (src/nodes/tsl.rs:2299) | webgpu_tsl_halftone (graded) |  |
| `viewportCoordinate` | Present | viewport_coordinate (src/nodes/tsl.rs:2821) | tests/nodes_tsl_batch.rs (viewport_coords_match) |  |
| `viewportUV` | Present | viewport_uv (src/nodes/tsl.rs:2829) | tests/nodes_tsl_batch.rs (viewport_coords_match) |  |
| `viewportTexture` | Partial | viewport_texture (src/nodes/display/viewport_texture.rs:153) | — | defined; no gate or graded example reads the per-draw copy yet |
| `viewportMipTexture` | Absent | — | — | issue 169 |
| `viewportOpaqueMipTexture` | Absent | — | — | issue 169; transmission uses two internal renderer textures, the opaque frame and a back-side copy, each copied at its first read (docs/nodes.md §96.3); comment only: src/materials/node_material.rs |
| `viewportSharedTexture` | Present | viewport_shared_texture (src/nodes/display/viewport_texture.rs:132) | webgpu_backdrop (graded); tests/nodes_display_wgsl.rs refraction_backdrop_matches_three; tests/nodes_water_wgsl.rs (Water2Mesh) | issue 169 closed |
| `viewportDepthTexture` | Partial | viewport_depth_texture (src/nodes/display/viewport_texture.rs:188) | tests/addons_soft_particles.rs | read by `webgpu_particles_soft` (graded on Metal, 0 of 100000; TRS7); under MSAA the copy keeps the pass's sample count and the read is `texture_depth_multisampled_2d`, as three's (TRS6) |
| `viewZToOrthographicDepth` | Present | view_z_to_orthographic_depth (src/nodes/tsl.rs:1057) | tests/nodes_tsl_batch.rs (depth_pass_matches) | through PassNode::linear_depth_node |
| `viewZToReversedOrthographicDepth` | Present | view_z_to_reversed_orthographic_depth (src/nodes/tsl.rs:1069) | tests/nodes_tsl_batch.rs (depth_conversions_match) |  |
| `orthographicDepthToViewZ` | Present | orthographic_depth_to_view_z (src/nodes/tsl.rs:1080) | tests/nodes_tsl_batch.rs (depth_conversions_match) |  |
| `viewZToPerspectiveDepth` | Present | view_z_to_perspective_depth (src/nodes/tsl.rs:885) | indirect: used by src/nodes/display/traa.rs (tests/nodes_display_wgsl.rs traa gates) |  |
| `viewZToReversedPerspectiveDepth` | Present | view_z_to_reversed_perspective_depth (src/nodes/tsl.rs:1092) | tests/nodes_tsl_batch.rs (depth_conversions_match) |  |
| `perspectiveDepthToViewZ` | Present | perspective_depth_to_view_z (src/nodes/tsl.rs:845) | indirect: used by src/renderer/pass.rs |  |
| `viewZToLogarithmicDepth` | Present | view_z_to_logarithmic_depth (src/nodes/tsl.rs:1106) | tests/nodes_tsl_batch.rs (logarithmic_depth_matches) |  |
| `logarithmicDepthToViewZ` | Present | logarithmic_depth_to_view_z (src/nodes/tsl.rs:1120) | tests/nodes_tsl_batch.rs (logarithmic_depth_matches) |  |
| `depth` | Present | depth (src/nodes/tsl.rs:1238) | webgpu_shadow_contact (graded on Metal, 3 of 100000; TRS13) | the perspective/orthographic pick is made in the shader from the projection matrix |
| `linearDepth` | Present | linear_depth, linear_depth_of (src/nodes/tsl.rs:928,941) | webgpu_backdrop_water (graded on Metal, TRS20, 4 of 100000: the water's own depth and, through `linearDepth( viewportDepthTexture( uv ) )`, the scene's behind it) | `linearDepth( value )` is the perspective formula always (the builder does not see the camera) |
| `viewportLinearDepth` | Present | viewport_linear_depth (src/nodes/display/viewport_texture.rs:193) | webgpu_backdrop_water (graded on Metal, TRS20, 4 of 100000: the depth under the water that fades its backdrop in) |  |
| `toonOutlinePass` | Present | toon_outline_pass (src/nodes/display/toon_outline_pass.rs:40) | webgpu_materials_toon (graded) |  |
| `pass` | Present | pass (src/renderer/pass.rs:117) | tests/nodes_custom.rs, webgpu_custom_fog_background (graded) |  |
| `passTexture` | Partial | PassNode::texture_node (src/renderer/pass.rs:355) | webgpu_mrt (graded) | method form; no free passTexture(pass, texture) |
| `depthPass` | Present | depth_pass (src/renderer/pass.rs:133), PassNode::linear_depth_node | tests/nodes_tsl_batch.rs (depth_pass_matches) | no options argument (docs/nodes.md §68.5) |
| `sRGBTransferEOTF` | Present | srgb_transfer_eotf (src/nodes/tsl.rs:4627) | indirect: used by src/nodes/tsl.rs |  |
| `sRGBTransferOETF` | Present | srgb_transfer_oetf (src/nodes/tsl.rs:4578) | indirect: used by src/materials/node_material.rs |  |
| `linearToneMapping` | Present | linear_tone_mapping (src/nodes/tsl.rs:4605) | indirect: used by src/materials/node_material.rs |  |
| `reinhardToneMapping` | Present | reinhard_tone_mapping (src/nodes/tsl.rs:4665) | indirect: used by src/materials/node_material.rs |  |
| `cineonToneMapping` | Present | cineon_tone_mapping (src/nodes/tsl.rs:6165) | tests/nodes_tsl_batch.rs (cineon_tone_mapping_matches) |  |
| `acesFilmicToneMapping` | Present | aces_filmic_tone_mapping (src/nodes/tsl.rs:5001) | indirect: used by src/materials/node_material.rs |  |
| `agxToneMapping` | Present | agx_tone_mapping (src/nodes/tsl.rs:5053) | indirect: used by src/materials/node_material.rs |  |
| `neutralToneMapping` | Present | neutral_tone_mapping (src/nodes/tsl.rs:5160) | indirect: used by src/materials/node_material.rs |  |

### compute/storage

46 of 53 applicable present (7 Partial, 0 Absent, 0 N.A.).

Partial: `globalId`, `localId`, `storageBarrier`, `subgroupElect`, `subgroupBroadcast`, `subgroupShuffle`, `quadBroadcast`.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `storageElement` | Present | storage_element (src/nodes/tsl.rs:4851) | tests/nodes_tsl_batch.rs | `StorageArray::element` |
| `computeKernel` | Present | ComputeFlow::workgroup_size (src/nodes/builder.rs:239) | tests/nodes_compute_indirect_wgsl.rs | field on ComputeFlow |
| `compute` | Present | ComputeFlow (src/nodes/builder.rs:239), Renderer::compute (src/renderer/mod.rs:3670), Renderer::compute_with_dispatch_size | webgpu_compute_texture (graded); tests/renderer_compute_water.rs (`renderer.compute( node, [ 8, 8, 1 ] )`: with the count's dispatch in its place the kernel misses cells, RED, TRS29) | struct, not .compute(count); `renderer.compute( node, dispatchSize )` is `compute_with_dispatch_size` (TRS29) |
| `attributeArray` | Present | attribute_array (src/nodes/tsl.rs:4840) | tests/nodes_tsl_batch.rs | `toAttribute()` steps per vertex; its `@location` is first-use order (docs/nodes.md §8, §84.7) |
| `instancedArray` | Present | instanced_array (src/nodes/tsl.rs:3633), instanced_struct_array | tests/nodes_compute_indirect_wgsl.rs, webgpu_compute_points (graded), webgpu_compute_particles_snow (graded on Metal, TRS25), webgpu_compute_particles_rain (tests/nodes_compute_rain_wgsl.rs; graded on Metal, TRS27); webgpu_compute_water (`instancedArray( array, struct )`, graded on Metal, TRS29; tests/renderer_compute_water.rs) | `instancedArray( array, struct )` is `instanced_struct_array( &array, layout )`: the element count is the array's length over `getLength()` (TRS29) |
| `storage` | Present | storage_struct (src/nodes/tsl.rs:3874) | webgpu_struct_drawindirect (graded) |  |
| `storageTexture3D` | Present | storage_texture_3d (src/nodes/tsl.rs:4137) | tests/nodes_tsl_batch.rs | one-argument form, as `storageTexture`; coordinate and value go to `textureStore` |
| `storageTexture` | Present | storage_texture (src/nodes/tsl.rs:3169) | webgpu_compute_texture (graded) |  |
| `textureStore` | Present | texture_store (src/nodes/tsl.rs:3224) | tests/nodes_texture_wgsl.rs, webgpu_compute_texture (graded); webgpu_compute_texture_pingpong (TRS42: a signed `ivec2` coordinate, converted whole) |  |
| `numWorkgroups` | Present | num_workgroups (src/nodes/tsl.rs:2057) | indirect: used by src/nodes/builder.rs |  |
| `workgroupId` | Present | workgroup_id (src/nodes/tsl.rs:2042) | tests/nodes_compute_indirect_wgsl.rs |  |
| `globalId` | Present | global_id (src/nodes/tsl.rs:2052) | webgpu_compute_water's height kernel (the cell under the mouse); tests/renderer_compute_water.rs reads that kernel back against the CPU over a 128² grid dispatched as `[ 8, 8, 1 ]` (TRS29) |  |
| `localId` | Partial | local_id (src/nodes/tsl.rs:2047) | — | no test or example calls it |
| `subgroupSize` | Present | subgroup_size (src/nodes/tsl.rs:2439) | tests/nodes_tsl_batch.rs, tests/renderer_compute_subgroups.rs | declared only in a kernel that uses subgroups (docs/nodes.md §8, §84.2) |
| `workgroupBarrier` | Present | workgroup_barrier (src/nodes/tsl.rs:3997) | tests/nodes_compute_indirect_wgsl.rs |  |
| `storageBarrier` | Partial | storage_barrier (src/nodes/tsl.rs:4002) | — | no test or example calls it |
| `textureBarrier` | Present | texture_barrier (src/nodes/tsl.rs:5335) | tests/nodes_tsl_batch.rs |  |
| `workgroupArray` | Present | workgroup_array (src/nodes/tsl.rs:3967) | tests/nodes_compute_indirect_wgsl.rs; webgpu_compute_reduce (TRS45: the tree reductions' workgroup sums and the subgroup spine, tests/nodes_compute_reduce_wgsl.rs, tests/renderer_compute_reduce.rs) |  |
| `atomicFunc` | Present | atomic_func (src/nodes/tsl.rs:5242) | tests/nodes_tsl_batch.rs |  |
| `atomicLoad` | Present | atomic_load (src/nodes/tsl.rs:3958) | tests/nodes_compute_indirect_wgsl.rs |  |
| `atomicStore` | Present | atomic_store (src/nodes/tsl.rs:3938) | webgpu_struct_drawindirect (graded) |  |
| `atomicAdd` | Present | atomic_add (src/nodes/tsl.rs:3938) | tests/nodes_compute_indirect_wgsl.rs |  |
| `atomicSub` | Present | atomic_sub (src/nodes/tsl.rs:3938) | indirect: used by src/nodes/tsl.rs |  |
| `atomicMax` | Present | atomic_max (src/nodes/tsl.rs:3938) | tests/renderer_compute_indirect.rs |  |
| `atomicMin` | Present | atomic_min (src/nodes/tsl.rs:3938) | indirect: used by src/nodes/tsl.rs |  |
| `atomicAnd` | Present | atomic_and (src/nodes/tsl.rs:3938) | indirect: used by src/nodes/tsl.rs |  |
| `atomicOr` | Present | atomic_or (src/nodes/tsl.rs:3938) | tests/compute_atomic_or.rs (bits or-ed into atomic storage words from 64 invocations, read back, TRS49) |  |
| `atomicXor` | Present | atomic_xor (src/nodes/tsl.rs:3938) | indirect: used by src/nodes/tsl.rs |  |
| `subgroupElect` | Partial | subgroup_elect (src/nodes/tsl/gpgpu.rs:34) | tests/nodes_tsl_batch.rs | WGSL matches three's, but naga 30 has no lowering for it (only a keyword, naga-30.0.1/src/keywords/wgsl.rs:430), so it cannot run natively |
| `subgroupBallot` | Present | subgroup_ballot (src/nodes/tsl/gpgpu.rs:40) | tests/nodes_tsl_batch.rs | needs wgpu `SUBGROUP` (requested when the adapter has it; without it the kernel is skipped with three's message, and the web build never has it); docs/nodes.md §84 |
| `subgroupAdd` | Present | subgroup_add (src/nodes/tsl/gpgpu.rs:58) | tests/nodes_tsl_batch.rs, tests/renderer_compute_subgroups.rs; webgpu_compute_reduce (TRS45: Reduce 3 and Reduce 4 sum 262144 on the GPU, tests/renderer_compute_reduce.rs) | needs wgpu `SUBGROUP` (requested when the adapter has it; without it the kernel is skipped with three's message, and the web build never has it); docs/nodes.md §84 |
| `subgroupInclusiveAdd` | Present | subgroup_inclusive_add (src/nodes/tsl/gpgpu.rs:61) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupExclusiveAdd` | Present | subgroup_exclusive_add (src/nodes/tsl/gpgpu.rs:64) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupMul` | Present | subgroup_mul (src/nodes/tsl/gpgpu.rs:66) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupInclusiveMul` | Present | subgroup_inclusive_mul (src/nodes/tsl/gpgpu.rs:68) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupExclusiveMul` | Present | subgroup_exclusive_mul (src/nodes/tsl/gpgpu.rs:70) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupAnd` | Present | subgroup_and (src/nodes/tsl/gpgpu.rs:72) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupOr` | Present | subgroup_or (src/nodes/tsl/gpgpu.rs:74) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupXor` | Present | subgroup_xor (src/nodes/tsl/gpgpu.rs:76) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupMin` | Present | subgroup_min (src/nodes/tsl/gpgpu.rs:78) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupMax` | Present | subgroup_max (src/nodes/tsl/gpgpu.rs:80) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupAll` | Present | subgroup_all (src/nodes/tsl/gpgpu.rs:82) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupAny` | Present | subgroup_any (src/nodes/tsl/gpgpu.rs:84) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupBroadcastFirst` | Present | subgroup_broadcast_first (src/nodes/tsl/gpgpu.rs:86) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `quadSwapX` | Present | quad_swap_x (src/nodes/tsl/gpgpu.rs:89) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `quadSwapY` | Present | quad_swap_y (src/nodes/tsl/gpgpu.rs:91) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `quadSwapDiagonal` | Present | quad_swap_diagonal (src/nodes/tsl/gpgpu.rs:94) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupBroadcast` | Partial | subgroup_broadcast (src/nodes/tsl/gpgpu.rs:119) | tests/nodes_tsl_batch.rs | WGSL matches three's; naga 30 takes only a `u32` id (naga-30.0.1/src/valid/function.rs:718), so natively any scalar value with a `u32` id runs, at the cost of converting the value to `u32` (the id's type wins `getInputType()`'s tie); a vector value fails, and three's `int` ids do not run |
| `subgroupShuffle` | Partial | subgroup_shuffle (src/nodes/tsl/gpgpu.rs:124) | tests/nodes_tsl_batch.rs | as `subgroupBroadcast`: three's `int` ids fail naga 30's `u32`-only gather index |
| `subgroupShuffleXor` | Present | subgroup_shuffle_xor (src/nodes/tsl/gpgpu.rs:127) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupShuffleUp` | Present | subgroup_shuffle_up (src/nodes/tsl/gpgpu.rs:130) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `subgroupShuffleDown` | Present | subgroup_shuffle_down (src/nodes/tsl/gpgpu.rs:133) | tests/nodes_tsl_batch.rs | as `subgroupAdd` |
| `quadBroadcast` | Partial | quad_broadcast (src/nodes/tsl/gpgpu.rs:143) | tests/nodes_tsl_batch.rs (naga only) | three cannot build it (`setParameterLength( 1 )`, SubgroupFunctionNode.js:591, then `generate()` throws on the missing id), so no fixture; the port takes the id WGSL needs, with `subgroupBroadcast`'s `u32`-only gap |

### materialx

48 of 49 applicable present (0 Partial, 1 Absent, 0 N.A.).

Missing (Absent): `mx_frame`.

Partial: none.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `mx_aastep` | Present | mx_aastep (src/nodes/materialx/mx_nodes.rs:428) | tests/nodes_mx_library.rs |  |
| `mx_ramplr` | Present | mx_ramplr (src/nodes/materialx/mx_nodes.rs:437) | tests/nodes_mx_library.rs |  |
| `mx_ramptb` | Present | mx_ramptb (src/nodes/materialx/mx_nodes.rs:446) | tests/nodes_mx_library.rs |  |
| `mx_ramp4` | Present | mx_ramp4 (src/nodes/materialx/mx_nodes.rs:456) | tests/nodes_mx_library.rs |  |
| `mx_splitlr` | Present | mx_splitlr (src/nodes/materialx/mx_nodes.rs:472) | tests/nodes_mx_library.rs |  |
| `mx_splittb` | Present | mx_splittb (src/nodes/materialx/mx_nodes.rs:482) | tests/nodes_mx_library.rs |  |
| `mx_transform_uv` | Present | mx_transform_uv (src/nodes/materialx/mx_nodes.rs:492) | tests/nodes_mx_library.rs |  |
| `mx_safepower` | Present | mx_safepower (src/nodes/materialx/mx_nodes.rs:579) | tests/nodes_mx_library.rs |  |
| `mx_contrast` | Present | mx_contrast (src/nodes/materialx/mx_nodes.rs:585) | tests/nodes_mx_library.rs |  |
| `mx_noise_float` | Present | mx_noise_float (src/nodes/materialx/mx_nodes.rs:41) | tests/nodes_mx_library.rs, webgpu_tsl_raging_sea (graded), webgpu_materials_retroreflection (graded on Metal, TRS27) |  |
| `mx_noise_vec3` | Present | mx_noise_vec3 (src/nodes/materialx/mx_nodes.rs:52) | tests/nodes_mx_library.rs; webgpu_tsl_wood (graded on Metal, TRS23; the wood's space warps) |  |
| `mx_noise_vec4` | Present | mx_noise_vec4 (src/nodes/materialx/mx_nodes.rs:64) | tests/nodes_mx_library.rs |  |
| `mx_smoothstep` | Present | mx_smoothstep (src/nodes/materialx/mx_nodes.rs:601) | tests/nodes_mx_library.rs |  |
| `mx_cell_noise_vec3` | Present | mx_cell_noise_vec3 (src/nodes/materialx/mx_nodes.rs:84) | tests/nodes_mx_library.rs |  |
| `mx_worley_noise_float_2d` | Present | mx_worley_noise_float_2d (src/nodes/materialx/mx_nodes.rs:227) | tests/nodes_mx_library.rs |  |
| `mx_worley_noise_float_3d` | Present | mx_worley_noise_float_3d (src/nodes/materialx/mx_nodes.rs:236) | tests/nodes_mx_library.rs |  |
| `mx_unifiednoise2d` | Present | UnifiedNoise::new_2d (src/nodes/materialx/mx_nodes.rs:341) | tests/nodes_mx_library.rs |  |
| `mx_unifiednoise3d` | Present | UnifiedNoise::new_3d (src/nodes/materialx/mx_nodes.rs:346) | tests/nodes_mx_library.rs |  |
| `mx_worley_noise_float` | Present | mx_worley_noise_float (src/nodes/materialx/mx_nodes.rs:218) | tests/nodes_mx_library.rs, webgpu_geometry_loft (graded) |  |
| `mx_worley_noise_vec2` | Present | mx_worley_noise_vec2 (src/nodes/materialx/mx_nodes.rs:246) | tests/nodes_mx_library.rs |  |
| `mx_worley_noise_vec3` | Present | mx_worley_noise_vec3 (src/nodes/materialx/mx_nodes.rs:252) | tests/nodes_mx_library.rs |  |
| `mx_worley_noise_vec3_style` | Present | mx_worley_noise_vec3_style (src/nodes/materialx/mx_nodes.rs:262) | tests/nodes_mx_library.rs |  |
| `mx_cell_noise_float` | Present | mx_cell_noise_float (src/nodes/materialx/mx_nodes.rs:79) | tests/nodes_mx_library.rs |  |
| `mx_fractal_noise_float_2d` | Present | mx_fractal_noise_float_2d (src/nodes/materialx/mx_nodes.rs:115) | tests/nodes_mx_library.rs |  |
| `mx_fractal_noise_float` | Present | mx_fractal_noise_float (src/nodes/materialx/mx_nodes.rs:134) | tests/nodes_mx_library.rs, webgpu_shadowmap (graded) |  |
| `mx_fractal_noise_vec2` | Present | mx_fractal_noise_vec2 (src/nodes/materialx/mx_nodes.rs:153) | tests/nodes_mx_library.rs |  |
| `mx_fractal_noise_vec3` | Present | mx_fractal_noise_vec3 (src/nodes/materialx/mx_nodes.rs:172) | tests/nodes_mx_library.rs, webgpu_shadowmap (graded) |  |
| `mx_fractal_noise_vec4` | Present | mx_fractal_noise_vec4 (src/nodes/materialx/mx_nodes.rs:191) | tests/nodes_mx_library.rs |  |
| `mx_add` | Present | mx_add (src/nodes/materialx/mx_nodes.rs:620) | tests/nodes_mx_library.rs |  |
| `mx_subtract` | Present | mx_subtract (src/nodes/materialx/mx_nodes.rs:625) | tests/nodes_mx_library.rs |  |
| `mx_multiply` | Present | mx_multiply (src/nodes/materialx/mx_nodes.rs:630) | tests/nodes_mx_library.rs |  |
| `mx_divide` | Present | mx_divide (src/nodes/materialx/mx_nodes.rs:635) | tests/nodes_mx_library.rs |  |
| `mx_modulo` | Present | mx_modulo (src/nodes/materialx/mx_nodes.rs:641) | tests/nodes_mx_library.rs |  |
| `mx_power` | Present | mx_power (src/nodes/materialx/mx_nodes.rs:647) | tests/nodes_mx_library.rs |  |
| `mx_atan2` | Present | mx_atan2 (src/nodes/materialx/mx_nodes.rs:652) | tests/nodes_mx_library.rs |  |
| `mx_timer` | Present | mx_timer (src/nodes/materialx/mx_nodes.rs:657) | tests/nodes_mx_library.rs |  |
| `mx_frame` | Absent | — | — |  |
| `mx_invert` | Present | mx_invert (src/nodes/materialx/mx_nodes.rs:662) | tests/nodes_mx_library.rs |  |
| `mx_ifgreater` | Present | mx_ifgreater (src/nodes/materialx/mx_nodes.rs:667) | tests/nodes_mx_library.rs |  |
| `mx_ifgreatereq` | Present | mx_ifgreatereq (src/nodes/materialx/mx_nodes.rs:677) | tests/nodes_mx_library.rs |  |
| `mx_ifequal` | Present | mx_ifequal (src/nodes/materialx/mx_nodes.rs:687) | tests/nodes_mx_library.rs |  |
| `mx_separate` | Present | mx_separate (src/nodes/materialx/mx_nodes.rs:709) | tests/nodes_mx_library.rs |  |
| `mx_place2d` | Present | mx_place2d (src/nodes/materialx/mx_nodes.rs:502) | tests/nodes_mx_library.rs |  |
| `mx_heighttonormal` | Present | mx_heighttonormal (src/nodes/materialx/mx_nodes.rs:551) | tests/nodes_mx_library.rs |  |
| `mx_rotate2d` | Present | mx_rotate2d (src/nodes/materialx/mx_core.rs:12) | tests/nodes_mx_library.rs |  |
| `mx_rotate3d` | Present | mx_rotate3d (src/nodes/materialx/mx_core.rs:24) | tests/nodes_mx_library.rs |  |
| `mx_hsvtorgb` | Present | mx_hsvtorgb (src/nodes/materialx/mx_nodes.rs:389) | tests/nodes_mx_library.rs |  |
| `mx_rgbtohsv` | Present | mx_rgbtohsv (src/nodes/materialx/mx_nodes.rs:394) | tests/nodes_mx_library.rs |  |
| `mx_srgb_texture_to_lin_rec709` | Present | mx_srgb_texture_to_lin_rec709 (src/nodes/materialx/mx_nodes.rs:399) | tests/nodes_mx_library.rs |  |

### utils

48 of 67 applicable present (16 Partial, 3 Absent, 10 N.A.).

Missing (Absent): `uniformGroup`, `sharedUniformGroup`, `frameGroup`.

Partial: `NodeShaderStage`, `cache`, `overrideNode`, `overrideNodes`, `sample`, `OnObjectUpdate`, `OnMaterialUpdate`, `OnFrameUpdate`, `OnAfterObjectUpdate`, `OnBeforeObjectUpdate`, `OnBeforeMaterialUpdate`, `OnBeforeFrameUpdate`, `OnBeforeRenderPipeline`, `OnAfterRenderPipeline`, `replaceDefaultUV`, `subBuild`.

| three.js name | verdict | three-rs symbol | verified by | note |
|---|---|---|---|---|
| `NodeShaderStage` | Partial | Stage (src/nodes/builder.rs:50, pub(crate)) | — | internal only |
| `NodeUpdateType` | Present | NodeUpdateType (src/nodes/frame.rs:30) | tests/nodes_frame.rs |  |
| `NodeType` | Present | Type enum (src/nodes/node.rs:22) | tests/nodes_custom.rs | closed enum, not strings |
| `NodeAccess` | Present | StorageAccess (src/nodes/node.rs:943) | tests/nodes_compute_indirect_wgsl.rs | renamed |
| `defaultShaderStages` | N.A. | — | — | JS metadata constant (`[ 'fragment', 'vertex' ]`); the port's stages are the closed `Stage` enum |
| `defaultBuildStages` | N.A. | — | — | JS metadata constant; the port's stages are the closed `Stage` enum |
| `shaderStages` | N.A. | — | — | JS metadata constant; the port's stages are the closed `Stage` enum |
| `vectorComponents` | N.A. | — | — | JS metadata constant (`[ 'x', 'y', 'z', 'w' ]`); swizzles are typed methods |
| `attribute` | Present | attribute (src/nodes/tsl.rs:345) | tests/nodes_wgsl_varying.rs, webgpu_struct_drawindirect (graded) |  |
| `bypass` | Present | bypass, NodeRef::bypass (src/nodes/tsl/utils.rs:63,381) | tests/nodes_tsl_batch.rs |  |
| `isolate` | Present | isolate (src/nodes/tsl.rs:158) | tests/nodes_custom.rs |  |
| `cache` | Partial | NodeBuilder::cache (src/nodes/builder.rs:1121) | — | internal only (not public) |
| `context` | Present | context (src/nodes/tsl.rs:145) | tests/nodes_custom.rs, webgpu_custom_fog_background (graded) |  |
| `uniformFlow` | Present | uniform_flow, NodeRef::uniform_flow (src/nodes/tsl/utils.rs:29,386) | tests/nodes_tsl_batch.rs, tests/nodes_mx_library.rs | context key read by `select()`; MaterialX's `mx_select`/`mx_negate_if` use it |
| `setName` | Present | set_name, NodeRef::set_name (src/nodes/tsl/utils.rs:44,395) | tests/nodes_tsl_batch.rs | the free function is the context key read by `uniform()`; the method renames a uniform in place, as `UniformNode.setName()` does; the key is not read by instanced attributes (docs/nodes.md §70.1) |
| `builtinShadowContext` | Present | PassNode::set_context_shadow (src/renderer/pass.rs:342), ShadowMap::Context | tests/nodes_display_wgsl.rs (sss_shadow_context_matches_three), tests/sss_frames.rs; webgpu_postprocessing_sss (graded on Metal) | the pass multiplies the shadow node into one light's colour, after its shadow-map factor, wherever that light's shadow map applies; a pass's context, not a general context node |
| `builtinAOContext` | Present | PassNode::set_context_ao (src/renderer/pass.rs), SetupContext::ambient_occlusion | tests/gtao_frames.rs; webgpu_postprocessing_ao (graded on Metal) | the pass multiplies the occlusion into every non-transparent material it draws; Basic, Lambert, Phong, Toon, Standard and Physical read it |
| `builtinGIContext` | Present | PassNode::set_context_gi (src/renderer/pass.rs), AoContext::gi | tests/gi_context.rs (TRS49: the GI lights an opaque Standard and a Lambert quad under no light, by the same amount at an AO of 0.5 and of 1, and never a transparent one; without it all three are black, as three draws them, TRS54) | three's `getAO` (`ao.max(1e-3)`) and `getGI` (`gi / ao`, added to the irradiance as an `IrradianceNode` for every non-transparent lit material); no page reads it yet (`webgpu_vxgi` is not ported) |
| `label` | Present | label, NodeRef::label (src/nodes/tsl/utils.rs:51,402) | tests/nodes_tsl_batch.rs | deprecated (r179) alias of setName, with its two forms; `#[deprecated]` here too |
| `overrideNode` | Partial | override_node (src/nodes/tsl.rs:99) | — | internal only (not public) |
| `overrideNodes` | Partial | OverrideNodes (src/nodes/tsl.rs:67), Material::context_overrides | webgpu_deferred | a struct of the three accessors the ladder overrides, not an arbitrary node map |
| `vertexIndex` | Present | vertex_index (src/nodes/tsl.rs:2026) | indirect: used by src/nodes/morph.rs; webgpu_skinning_instancing_individual (locally graded on Metal, TRS39: the `positionNode` and `normalNode` read the kernel's output at `( instanceIndex * vertexCount + vertexIndex ) * 2`) |  |
| `instanceIndex` | Present | instance_index (src/nodes/tsl.rs:2031) | tests/nodes_compute_indirect_wgsl.rs, webgpu_compute_points (graded) |  |
| `subgroupIndex` | Present | subgroup_index (src/nodes/tsl.rs:2448) | tests/nodes_tsl_batch.rs | compute only (docs/nodes.md §84.2); enables subgroups |
| `invocationSubgroupIndex` | Present | invocation_subgroup_index (src/nodes/tsl.rs:2456) | tests/nodes_tsl_batch.rs | as `subgroupIndex` |
| `invocationLocalIndex` | Present | invocation_local_index (src/nodes/tsl.rs:2036) | tests/nodes_compute_indirect_wgsl.rs |  |
| `drawIndex` | N.A. | — | — | WebGL-only: three's `WGSLNodeBuilder.getDrawIndex()` returns `null` |
| `struct` | Present | struct_type (src/nodes/tsl.rs:3837) | webgpu_struct_drawindirect (graded); webgpu_compute_water (the element type of a storage array, graded on Metal, TRS29) |  |
| `uniformGroup` | Absent | — | — | UniformGroup is a closed enum mapped onto fixed bind groups; named user groups need renderer bind-group work |
| `sharedUniformGroup` | Absent | — | — | as `uniformGroup`; only the internal `cameraIndex` shared group exists (UniformGroup::CameraIndex) |
| `frameGroup` | Absent | — | — | as `uniformGroup`: no per-frame bind group; frame values live in the render group |
| `renderGroup` | Present | UniformGroup::Render (src/nodes/node.rs:132) | tests/nodes_tsl_batch.rs, tests/nodes_fog.rs | an enum variant passed to `uniform()`, not a node |
| `objectGroup` | Present | UniformGroup::Object (src/nodes/node.rs:137) | tests/nodes_tsl_batch.rs | an enum variant passed to `uniform()`, not a node |
| `uniform` | Present | uniform_value (src/nodes/tsl.rs:350) | tests/nodes_custom.rs, webgpu_compute_points (graded) |  |
| `varying` | Present | NodeRef::to_varying (src/nodes/tsl.rs) | tests/nodes_wgsl_varying.rs | method form |
| `vertexStage` | Present | vertex_stage, NodeRef::to_vertex_stage (src/nodes/tsl/utils.rs:69,407) | tests/nodes_tsl_batch.rs |  |
| `oscSine` | Present | osc_sine (src/nodes/tsl.rs:4569) | tests/nodes_tsl_batch.rs, webgpu_cubemap_mix (graded) |  |
| `oscSquare` | Present | osc_square (src/nodes/tsl/wrappers.rs:684) | tests/nodes_tsl_batch.rs |  |
| `oscTriangle` | Present | osc_triangle (src/nodes/tsl/wrappers.rs:679) | tests/nodes_tsl_batch.rs |  |
| `oscSawtooth` | Present | osc_sawtooth (src/nodes/tsl/wrappers.rs:689) | tests/nodes_tsl_batch.rs |  |
| `packNormalToRGB` | Present | pack_normal_to_rgb (src/nodes/tsl.rs:4660) | webgpu_mesh_batch (graded) |  |
| `unpackRGBToNormal` | Present | unpack_rgb_to_normal (src/nodes/tsl/utils.rs:94) | tests/nodes_tsl_batch.rs | gated against the `colorToDirection` dump, which calls it |
| `unpackNormal` | Present | unpack_normal (src/nodes/tsl/utils.rs:79) | tests/nodes_tsl_batch.rs |  |
| `directionToColor` | Present | direction_to_color (src/nodes/tsl/utils.rs:88) | tests/nodes_tsl_batch.rs | deprecated r185 alias of packNormalToRGB; `#[deprecated]` here too |
| `colorToDirection` | Present | color_to_direction (src/nodes/tsl/utils.rs:101) | tests/nodes_tsl_batch.rs | deprecated r185 alias of unpackRGBToNormal; `#[deprecated]` here too |
| `remap` | Present | remap (src/nodes/tsl/wrappers.rs:734) | tests/nodes_tsl_batch.rs, webgpu_tsl_earth (graded) |  |
| `remapClamp` | Present | remap_clamp (src/nodes/tsl/wrappers.rs:753) | tests/nodes_tsl_batch.rs, webgpu_tsl_halftone (graded) |  |
| `replaceDefaultUV` | Partial | replace_default_uv (src/nodes/tsl.rs:171) | tests/nodes_display_wgsl.rs (webgpu_postprocessing_retro m08) | takes the uv, not a callback of the texture node; only taps built inside it read it (texture(), RetroPassNode's texture), not a pass( … ) tap already made |
| `rotateUV` | Present | rotate_uv (src/nodes/tsl/wrappers.rs:695) | tests/nodes_tsl_batch.rs |  |
| `spherizeUV` | Present | spherize_uv (src/nodes/tsl/wrappers.rs:712) | tests/nodes_tsl_batch.rs, webgpu_tsl_vfx_flames (graded) |  |
| `billboarding` | Present | billboarding (src/nodes/tsl/wrappers.rs:860) | webgpu_tsl_vfx_flames (graded); webgpu_compute_particles_rain (`horizontalRotation: true` on streaks, graded on Metal, TRS27) |  |
| `rotate` | Present | rotate (src/nodes/tsl.rs:733) | webgpu_layers (graded) |  |
| `time` | Present | time (src/nodes/tsl.rs:2294) | tests/nodes_custom.rs, webgpu_cubemap_mix (graded) |  |
| `deltaTime` | Present | delta_time (src/nodes/tsl/wrappers.rs:791) | tests/nodes_tsl_batch.rs; tests/nodes_compute_rain_wgsl.rs (the ripples age by `deltaTime.mul( 4 )`); tests/renderer_compute_delta_time.rs (a kernel reads the frame's `deltaTime` and `frameId`, TRS42); webgpu_tsl_vfx_linkedparticles (locally graded, TRS42) | a kernel read 0 for `deltaTime` and `frameId` until TRS42 |
| `frameId` | Present | frame_id (src/nodes/tsl/wrappers.rs:807) | tests/nodes_frame.rs |  |
| `sample` | Partial | sample, sample_at, SampleNode (src/nodes/tsl/utils.rs) | tests/nodes_tsl_batch.rs; webgpu_reflection_blurred (`sample( callback, reflection.uvNode )` under `hashBlur`, graded on Metal, TRS11) | `convert_to_texture` does not pass a SampleNode through: it takes a NodeRef and always draws an RTT (docs/nodes.md §70.4) |
| `OnObjectUpdate` | Partial | on_object_update (src/nodes/tsl/utils.rs:328) | tests/nodes_frame.rs | callback gets the Renderer, not three's NodeFrame with object and material; attach with `.bypass()` |
| `OnMaterialUpdate` | Partial | on_material_update (src/nodes/tsl/utils.rs:334) | tests/nodes_frame.rs | callback gets the Renderer, not three's NodeFrame with object and material; attach with `.bypass()` |
| `OnFrameUpdate` | Partial | on_frame_update (src/nodes/tsl/utils.rs:339) | tests/nodes_frame.rs | callback gets the Renderer, not three's NodeFrame with object and material; attach with `.bypass()` |
| `OnAfterObjectUpdate` | Partial | on_after_object_update (src/nodes/tsl/utils.rs:345) | tests/nodes_frame.rs | callback gets the Renderer, not three's NodeFrame with object and material; attach with `.bypass()` |
| `OnBeforeObjectUpdate` | Partial | on_before_object_update (src/nodes/tsl/utils.rs:351) | tests/nodes_frame.rs | callback gets the Renderer, not three's NodeFrame with object and material; attach with `.bypass()` |
| `OnBeforeMaterialUpdate` | Partial | on_before_material_update (src/nodes/tsl/utils.rs:356) | tests/nodes_frame.rs | callback gets the Renderer, not three's NodeFrame with object and material; attach with `.bypass()` |
| `OnBeforeFrameUpdate` | Partial | on_before_frame_update (src/nodes/tsl/utils.rs:361) | tests/nodes_frame.rs | callback gets the Renderer, not three's NodeFrame with object and material; attach with `.bypass()` |
| `OnBeforeRenderPipeline` | Partial | RenderPipeline::on_before_render (src/renderer/render_pipeline.rs:89) | tests/renderer_pipeline_hooks.rs | a method on the pipeline, not a node collected from its output graph |
| `OnAfterRenderPipeline` | Partial | RenderPipeline::on_after_render (src/renderer/render_pipeline.rs:96) | tests/renderer_pipeline_hooks.rs | as `OnBeforeRenderPipeline` |
| `expression` | Present | expression (src/nodes/tsl/utils.rs:113), Node::Expression | tests/nodes_tsl_batch.rs |  |
| `debug` | Present | debug, NodeRef::debug (src/nodes/tsl/utils.rs:125,412), DebugCallback | tests/nodes_tsl_batch.rs | no callback logs to stderr in three's format; the callback gets stage, flow and snippet; no `.toStack()`, so a debug fires only if its result is read |
| `subBuild` | Partial | in_sub_build (src/nodes/tsl.rs:168) | — | internal only (not public) |
| `inspect` | N.A. | — | — | DOM inspector; InspectorNode.js |
| `addNodeElement` | N.A. | — | — | removed API: three's export only warns |
| `code` | Present | code (src/nodes/tsl.rs:4430) | tests/nodes_custom.rs, webgpu_materials (graded) |  |
| `js` | N.A. | — | — | JS codegen; CodeNode.js |
| `wgsl` | Present | wgsl (src/nodes/tsl/utils.rs:225) | tests/nodes_tsl_batch.rs | raw code for a wgslFn's includes |
| `glsl` | N.A. | — | — | WebGL-only; CodeNode.js |
| `glslFn` | N.A. | — | — | WebGL-only; FunctionNode.js |
| `wgslFn` | Present | wgsl_fn (src/nodes/code.rs:59) | tests/nodes_wgsl_varying.rs, webgpu_materials (graded) |  |
| `range` | Present | range (src/nodes/tsl.rs:4209) | tests/nodes_range_buffers.rs |  |

## What this matrix says about the next work

Every graded example passes, so graded examples cannot rank the gaps. The ranking below uses need instead: how many of three.js r187's 231 `examples/webgpu_*.html` pages call each absent piece, counted by grep, plus how often it turns up in ordinary scenes.

The first refresh of this matrix closed the previous top five. Velocity and TRAA (`velocity`, `positionPrevious`, `VelocityNode`, `TRAANode`, `MotionBlur`), the screen reads (`viewportSharedTexture`, `viewportTexture`, `viewportDepthTexture`, `viewportLinearDepth`, `linearDepth`, `viewportSafeUV`), `SkyMesh`, `CubeCamera` with a layered `CubeRenderTarget`, and the light probes (`LightProbe`, `LightProbeGenerator`, `LightProbeNode`, `LightProbeHelperGPU`, `getShIrradianceAt`) are Present. So is `transformNormalToView` (6 pages), with the rest of the accessors batch; `webgpu_tsl_raging_sea` now calls it. Of the screen reads only the shared copy has a graded page behind it; `viewportTexture`, `viewportDepthTexture`, `viewportLinearDepth` and `linearDepth` are defined but no gate or graded example renders them yet, so they stay Partial until a depth-reading page is ported.

1. **The screen-space effect nodes** (`denoise` 6 pages). `DenoiseNode` and `SSAONode` are Present (no graded page). `SSRNode` is Present (`webgpu_postprocessing_ssr`, graded). `GTAONode` and `builtinAOContext` are Present now (`webgpu_postprocessing_ao`), and so are `DepthOfFieldNode` (`webgpu_postprocessing_dof`), `SSGINode` (`webgpu_postprocessing_ssgi`) and `SSSNode` with `builtinShadowContext` (`webgpu_postprocessing_sss`): all on three's e2e exception list, so Vulkan grades none of them; on Metal the ao, dof and sss pages are graded (TRS1, TRS2) and ssgi is not, three failing its own reference there. What is left needs a velocity target and a temporal resolve, and both now exist; these pages are the direct payoff of the velocity work. Porting them also gives the depth reads (`viewportDepthTexture`, `linearDepth`, `getViewPosition`) their first graded consumer.
2. **EventDispatcher** (issues 153, 159). 8 pages subscribe to `change` or `finished` events. In ordinary use these are render-on-demand behind OrbitControls and chaining animation clips when one ends, and the first of those does not work in the port today. The scene graph's `added`/`removed`/`childadded`/`childremoved` are a typed `SceneEvent` now (#159), and `AnimationMixer`'s `loop`/`finished` are a `MixerEvent` queue drained with `take_events()` (#326), so chaining clips works; the controls still fire nothing.
3. **The TransformControls pages** (`webgpu_modifier_curve`, `webgpu_shadowmap_progressive`, `webgpu_tsl_compute_attractors_particles`). `FirstPersonControls` (8 pages), `FlyControls` (1) and now `TransformControls` are ported and gated against three's classes (`docs/controls.md`). What is left is wiring the gizmo into the pages: `webgpu_modifier_curve`'s port still leaves it out, and the viewer's controls hook is typed for `OrbitControls`.
4. The display files are all ported now; what remains in that list is Partial only (`CRT.js`, `GodraysNode.js`, `RetroPassNode.js`, `SSSNode.js`), each a documented gap rather than a missing port.

**Runners-up, and why they rank lower:**
- RectAreaLight and LTC (3 pages). Done in TRS35: `RectAreaLight`, `RectAreaLightNode`, `RectAreaLightHelper` and `RectAreaLightTexturesLib` (`webgpu_lights_rectarealight`, locally graded).
- The TSL long tail: 47 absent `three/tsl` names, most of them unused by any r187 page. They port cheaply in batches against WGSL dump gates.
- One Partial matters more than its page count suggests: `GLTFLoader` had no `KHR_lights_punctual` and no cameras. No r187 page needs them, but arbitrary glTF assets from users will. Done in TRS40: cameras, `KHR_lights_punctual`, `CUBICSPLINE` and `EXT_mesh_gpu_instancing`, held to three's loader by `tests/gltf_extensions.rs`; `KHR_animation_pointer` and custom instance attributes followed in TRS43.

**Pages three passes on Metal that are not mechanical (TRS2).** Round two ported the unported pages three's own frame passes on the M2 Max, smallest first, and stopped at the ones that need a matrix row or a feature first. Each is listed with what it needs. Round three (TRS3) ported and graded four of them on Metal, each at 0 of 100000: `webgpu_loader_gltf_dispersion` (the `dispersion` and `materialDispersion` rows, `KHR_materials_dispersion`), `webgpu_reflection_roughness` (the reflector's `generateMipmaps`, `textureBicubic` over a reflector), `webgpu_materials_displacementmap` (`displacementMap`, `displacementScale` / `displacementBias`, `envMapIntensity`) and `webgpu_cubemap_dynamic` (a PMREM rebuilt from a `CubeCamera` target every frame). What is left:

- `webgpu_custom_fog_scattering`: the `TreeGenerator` addon (Absent). Done in TRS5.

Round four (TRS4) ported and graded three more on Metal: `webgpu_caustics` (0; `shadow.mapType` on `LightShadow`, `castShadowPositionNode`), `webgpu_textures_2d-array` (0; a sampled `DataArrayTexture` with every layer uploaded, `loaders::unzip_sync`) and `webgpu_skinning_instancing` (29, three's own 29; an instanced `SkinnedMesh`). `webgpu_custom_fog_scattering` is what is left of the list.

Round five (TRS5) closed the list and went on to the next unported pages three passes on Metal, smallest that needed no absent loader first. Each passes at three's own count there: `webgpu_custom_fog_scattering` (0; the `TreeGenerator` and `createTreeMaterial` rows, `MathUtils.seededRandom`, and `densityFogFactor` over a pass's `getViewZ` mixing a half-resolution `gaussianBlur`), `webgpu_sandbox` (51; no new row: the inspector's five `Math.random` draws ahead of the points), `webgpu_cubemap_adjustments` (32; two equirect PMREMs read along `reflectVector * mat4` under one environment graph, `hue()` and `saturation()`) and `webgpu_compute_texture_3d` (0; `Storage3DTexture`, and `ComputeNode`'s dispatch split across `y` past `maxComputeWorkgroupsPerDimension`). The `examples/jsm/generators/` family (r187) was not in the matrix; its sixteen modules are seventeen rows now (`TreeGenerator.js` exports two), `TreeGenerator` and `createTreeMaterial` Present and the other fifteen Absent.

Round six (TRS6) took the two Absent or Partial rows that stood between three and two more of those pages, and the loader one of them reads. Each passes at or under three's own count on Metal: `webgpu_materials_envmaps_groundprojected` (0, three 3; the `GroundedSkybox` row, the mesh, and a new `getGroundProjectedNormal` row, the TSL the page reads, both from three's `GroundedSkybox.js` files, the first held against three's class under node) and `webgpu_lights_spotlight` (1, three 1; `SpotLight.map`, projected along `lightProjectionUV` and multiplying the light inside its frustum, so the `SpotLight` row is Present; and the `PLYLoader` row, held against three's loader under node over every PLY file the checkout ships and five synthetic ones, `Lucy100k.ply` the page's statue). `webgpu_particles_soft` is ported and not graded: 250 of 100000 where three is 0. On the way it needed the `softParticles` row (Partial, added to the matrix), the sprite's own `positionView` inside an inline `Fn()` (the builder now expands those in the material's position-view context, as three's lazy `Fn` bodies are; a second `v_positionView` was a WGSL redefinition), and `viewportDepthTexture` under MSAA (the copy was skipped there and read zeros; it now keeps the pass's sample count, as three's does). What is left is all where the smoke meets Lucy.

Round seven (TRS7) graded the three pages round six named first, each under the grader's limit on Metal, where three's own frame passes too. `webgpu_particles_soft` (0, three 0): its four `range()` buffers were filled from the seeded `Math.random` in the order their bindings were generated, fragment stage first, so the fragment-only `rotateRange` drew the values three gives `scaleRange` (which `softParticles()` also reaches in the fragment stage, through the billboard's `positionView`) and the other way round: every puff's size and texture rotation were another puff's. The depth readback was identical on both sides, and a readback of the sprite's rotation, texture alpha and fade, matched against the 24 possible fill orders, found three at offset, life, scale, rotate and the port at offset, life, rotate, scale. The renderer now fills a program's ranges in `RangeNode.setup()` order, `NodeProgram::range_fill`: a walk of the vertex flow and then the fragment flow, each node once, reading only what the analyze pass cached. `webgpu_lensflares` (15, three 15): the `LensflareMesh` row (Present), its `onBeforeRender()` a plan the renderer records ahead of the mesh's own draw: a copy of the 16 x 16 framebuffer patch under the light, the occlusion quad, a second copy, the patch restored, then the elements, each faded by nine texels of the second copy; and the glow's colour, the light's own `Color`, converted to linear in place on the first frame, so from the graded frame on the boxes are lit by the converted colour. `webgpu_materials_lightmap` (54, three 0): `ObjectLoader` (Partial: the object format's buffer geometries, textures, four mesh materials and plain objects, refusing anything else by name), `MaterialLoader` inside it, groups in `BufferGeometryLoader`, and the Phong-model flow's light map (`setupLightMap()`'s `IrradianceNode`, Partial) and Phong's `specularMap` (`materialSpecularStrength` scales the direct lobe), so the Phong, Lambert and Toon rows no longer say `no lightMap`.

Round eight (TRS8) took two of the pages round seven named, each with the rows it needed, and each passes on Metal where three's own frame passes too: `webgpu_lines_fat_wireframe` (58, three 58; core `WireframeGeometry`, `LineSegmentsGeometry.fromWireframeGeometry()`, `WireframeGeometry2` and the WebGPU `Wireframe` with its `computeLineDistances()`) and `webgpu_lights_ies_spotlight` (0, three 0; `IESLoader`, held against three's loader under node over the checkout's four profiles and ten synthetic ones in its three texture types, and `IESSpotLight` with `IESSpotLightNode`'s attenuation: the profile sampled by the angle off the light's axis and the twist round it in place of the cone). `webgpu_materials_video` is N.A. (the page table says why). `webgpu_animation_retargeting_readyplayer` and `webgpu_materials_sss` both read `FBXLoader` (Absent; the readyplayer page also needs `SkeletonUtils.retargetClip`, Absent) and were not started. Round eight also took upstream's #366 (Metal on every Apple target, erkamyaman) and fixed two films the grader could not see: a morph track on a plain glTF `Mesh` wrote a copy of its influences (`webgpu_morphtargets_face` stood still past its graded frame), and `webgpu_volume_cloud` never turned (`mesh.rotation.y = - performance.now() / 7500`).

Round nine (TRS9) ported `FBXLoader` (Partial), binary and ASCII, and held it against three's own loader under node (`tools/fbx_reference.mjs`) over every FBX file the checkout ships and one synthetic ASCII file: the tree with every local and world matrix, geometry, materials and their maps, skeletons, lights, cameras and clips, compared value by value; `nurbs.fbx` is refused by name, since `NURBSCurve` is not ported. JavaScript's object key order, `parseFloat`, `parseInt` and `Number` are ported with it, because the loader's output depends on them (three's ASCII parser keeps an untyped `Properties70` value a string, and a texture's `repeat` can be one). With it, `webgpu_materials_sss` (31, three 31) and `MeshSSSNodeMaterial` (Present): the six thickness nodes and `SSSLightingModel`'s direct term ahead of the physical model's own. `webgpu_materials_lightmap` (0, three 0; 54 at TRS7) was a port defect, not the light map: its page asks for `{ antialias: true }` and the port drew it without MSAA, so every one of the 54 pixels sat on a silhouette against the sky. `webgpu_volume_cloud`'s film camera now orbits against the cloud's own turn (`film_orbit_against`), so the film moves at the gallery's raised floor; the grader and the graded frame are unchanged. `webgpu_animation_retargeting_readyplayer` was not started (`SkeletonUtils.retargetClip`, Absent).

Round ten (TRS10) ported `SkeletonUtils` (Partial: `retarget()` and `retargetClip()` with every option, `clone()` not ported) and held it against three's module under node (`tools/skeleton_utils_reference.mjs`) over the readyplayer page's own calls, every other option, `retarget()` onto a skinned mesh and skeleton to skeleton, and `Skeleton.pose()` under a turned armature, compared value by value. Three things the port had wrong or missing came out of it: `Skeleton::pose()` read any parent's world matrix where three reads only a bone parent's; `PropertyBinding`'s `.bones[ name ]` tracks were unbound (they bind now, by name or index); and `SkeletonHelper`'s `updateMatrixWorld()` override was a call the caller had to make, where it now rides `Object3D::on_update_matrix_world`, so the graph's own update redraws the helper (`SkeletonHelper` is Present). With them `webgpu_animation_retargeting_readyplayer` passes on Metal (5, three 5). A material's `geometryNode` is ported for a `ComputeNode` (the vertex stage analyzes it, so its kernel runs before the draw each frame), and with it `webgpu_compute_geometry` passes (0, three 0); `tests/renderer_compute_geometry.rs` holds what its graded frame cannot show: at rest the jelly is the head pixel for pixel, without the geometry node there is no head, and the pointer pulls it. Three passes `webgpu_lightprobes` (0) and `webgpu_reflection_blurred` (99) on Metal too; neither was started.

Round twelve (TRS12) ported `LightProbeGrid` (the irradiance volume: a half-float cube at every probe, projected to L2 spherical harmonics with the bake shader's own Fibonacci quadrature and packed into three's padded `rgba16float` atlas, with ranged bakes, the bounce passes and three's refusals), `LightProbeGridNode` (the grid is a light whose node adds the atlas' trilinear read to the irradiance) and `LightProbeGridHelper`. Three bakes on the GPU into a `RenderTarget3D`; the port has none, so it reads each cube back and projects it on the CPU, as `LightProbeGenerator.fromCubeRenderTarget()` does, and `tests/addons_light_probe_grid.rs` holds a probe against `LightProbeGenerator` over the same cube. With them `webgpu_lightprobes` passes on Metal (0, three 0). A `geometryNode` other than a `ComputeNode` is a typed error now (`Error::UnsupportedNode`), and the renderer skips that material's draws where the build used to panic.

Round fourteen (TRS14) ported `SunLight` with its `SunLightShadow` and `SunShadowNode` (`examples/jsm/lights`): Cascaded Shadow Maps, two cascades by the practical split scheme, each fitted to a bounding sphere of its slice of the view frustum in light space and snapped to its texels, drawn into the two tiles of one depth atlas, the receiver blending them by view depth over a 10% fade band. `tests/addons_sun_light.rs` holds the fit against three's own class under node, to 1e-9, over four views. With it `webgpu_lights_sunlight` passes on Metal (0 of 100000; 275 with the cascades taken off the sun, which leaves a target-less directional light whose one small map misses the avenue). `LightProbeGrid` now bakes a sun as three does, through the `DirectionalLight` `replaceSunLights()` fits to the casters.

Round fifteen (TRS15) ported `CSMShadowNode` and `CSMFrustum` (`examples/jsm/csm`), the `WebGPURenderer` form of Cascaded Shadow Maps a page hands to a `DirectionalLight` as `light.shadow.shadowNode`: the view frustum out to `min( camera.far, maxFar )` split by the uniform, logarithmic, practical or a custom scheme, each slice given a placeholder light carrying a copy of the light's shadow whose orthographic camera is sized to the slice once and moved over it, snapped to its texels, before every frame. Unlike `SunShadowNode`'s atlas, each cascade renders a map of its own, and a receiver reads the one whose range holds its linear view depth. `tests/addons_csm.rs` holds the fit against three's own class under node, to 1e-9, over four set-ups. With it `webgpu_shadowmap_csm` passes on Metal (0 of 100000; 59 with the CSM left on the light but its cascades never drawn or read, so that nothing is shadowed). The page's count does not tell the cascades from one map: with the CSM taken off, the light's own 2048² map over its 2000-unit box grades 0 as well: its softer edges move 1684 of the 800x500 frame's 400000 pixels by more than 8 levels and 37 by more than 24, which the grader's 400x250 compare does not see; the fit tests are what hold the cascades to three's.

Round sixteen (TRS16) ported the generator `webgpu_generator_building` needs: `city/SkyscraperGenerator` (80 kB of JS, the largest of three's generators) with its facade material, `bumpNormal()` from `city/CityGeneratorUtils` and the merging half of `BufferGeometryUtils`. `tests/addons_skyscraper_generator.rs` holds six towers against three's own class under node (the page's 97 626 vertices among them) attribute by attribute; the material is the JS's node graph, rooms and shops raymarched behind the glass, keyed off flat varyings. The page's ground is a `ShadowMaterial`, which needed `ShadowNodeMaterial` and its `ShadowMaskModel`: a lighting model now sees each light's `shadowNode`. The page passes on Metal (0 of 100000; 10454 with the tower on the generator's plain standard material and no shadow catcher). The rest of three's generators are not ported: `CityGenerator` and the city's street furniture, `ForestGenerator` and `TerrainGenerator`; no page three passes on needs them yet.

Round seventeen (TRS17) ported Forward+ clustered shading for `webgpu_lights_clustered`: `ClusteredLighting` and `ClusteredLightsNode` (`examples/jsm/lighting/`, `examples/jsm/tsl/lighting/`), and the seam three gives them, `renderer.lighting`, as a `Lighting` trait a system implements. The node takes every shadowless point light out of the materials' list, sorts them by view depth into two float data textures with a per-slice range table, and dispatches a compute kernel each render that lists, per cluster of a 32-pixel tile by one of 24 exponential depth slices, up to 64 lights whose spheres reach it; every lit material then loops over its own cluster's list into its lighting model's `direct()`. `tests/addons_clustered_lighting.rs` holds the CPU half against three's node under node, bit for bit, over the page's 876 lights. The page passes on Metal (76 of 100000; 5766 with the shading loop stubbed out, the lights taken from the materials and shaded by nothing). `DynamicLighting` and its `DynamicLightsNode`, the other custom system in r187, were left for TRS18.

Round eighteen (TRS18) ported r187's other custom lighting system for `webgpu_lights_dynamic`: `DynamicLighting` and `DynamicLightsNode` with its five light data nodes, on TRS17's `renderer.lighting` seam. Ambient, directional, point, spot and hemisphere lights that cast no shadow leave the materials' list for fixed-size uniform arrays (8 directional, 16 point, 16 spot, 4 hemisphere by default) and a count, and every lit material loops over each present type; the program key is the set of types, so a light added or removed changes a count and rebuilds nothing (`tests/renderer_dynamic_lights.rs` counts it: no program and no pipeline for a third point light; the built-in path rebuilds). `tests/addons_dynamic_lighting.rs` holds every array against three's data nodes under node, over the page's lights and a mixed list with shadowed, projected and probe lights that stay out. The page passes on Metal (0 of 100000; 49044 with the loops stubbed out, the lights taken from the materials and shaded by nothing). The same round closed TRS17's heat-overlay item: the clustered page's `resize()` handed the overlay `width * devicePixelRatio`, which at a host's 2x pixel ratio built it over a grid the first frame replaced; it now hands over the drawing buffer's size (`tests/renderer_clustered_lights.rs`).

Round nineteen (TRS19) ported `TileShadowNode` (`examples/jsm/tsl/shadows/`) for `webgpu_shadowmap_array`: a `DirectionalLight` whose `shadow.shadowNode` splits its orthographic shadow camera into tiles, here 2 x 2 over the page's 360 x 340-unit box, each a placeholder light with a copy of the light's shadow whose camera spans one tile, rendered into one layer of an array depth texture. The receiver reads every tile through `.depth( layer )` and keeps the darkest. Two seams came with it: `DepthTexture` gained array layers and a compare function, and the shadow pass now draws a `BatchedMesh`'s instances after running its `onBeforeRender()` (with the main camera, so the shadow pass leaves the batch's draw list as the main pass expects it), and the whole-object frustum test reads `BatchedMesh.computeBoundingSphere()`, the union of its instances, where it read the packed geometry's sphere at the origin: the page's forest spans 300 units, and the two upper tiles, whose cameras do not see the origin, dropped it. A third came from the page's trees too: `vertexColors` on a geometry without a `color` attribute now skips the multiply, as `setupDiffuseColor()` does, where the port drew the trees black. `tests/renderer_batched_shadow.rs` holds a batch's shadow to its meshes'. `tests/renderer_tile_shadow.rs` holds the tiles to one map twice as wide over the same camera. The page passes on Metal (0 of 100000). On the way: 1787 with every tile reading the first tile's layer (and the trees black), 1121 with the tiles right, 149 with the trees coloured, 0 once the forest cast in every tile. Unlike `webgpu_shadowmap_csm`'s, this page's count does feel the shadow path; the frame tests hold the tiles and the batch to their plain forms besides. `TileShadowNodeHelper` is not ported.

Round twenty (TRS20) ported `webgpu_backdrop_water` and the one module it needed that the port did not have, `voronoiNoise.js` (`examples/jsm/tsl/math/`): `hash2d` / `voronoi2d` over the nine cells round a point and `hash3d` / `voronoi3d` over twenty-seven, the feature points orbiting in their cells with time, each a layout `fn` gated against three's own dump of the page (`tests/nodes_display_wgsl.rs`). The rest of the page was already there: `backdropNode` and `backdropAlphaNode` on a transparent `MeshBasicNodeMaterial`, `viewportSharedTexture`, `viewportDepthTexture` at a refracted uv, `linearDepth` and `viewportLinearDepth` (both Present now, this their first graded page), `triplanarTexture`, fog, a shadow-casting sun, hemisphere lights, a skinned glTF and a scene pass blurred by `gaussianBlur` with its own linear depth as the direction. The balls' heights are `sin( elapsed + object.id )`, so the frame depends on three's `Object3D` counter, which three's own modules have advanced by eight before the page runs: the port carries three's ids (16 to 115, logged by three's page under the harness; `tests/webgpu_backdrop_water_page.rs`). The page passes on Metal (4 of 100000; 5445 with both noises stubbed to 0).

Round twenty-one (TRS21) ported two of the pages three passes on Metal, named in the round's brief beside TRS20's `webgpu_backdrop_water` (three's pages are 11369 bytes and 32884). `webgpu_tsl_procedural_terrain` needed nothing new: a 500 x 500-segment plane whose `positionNode` lifts it by a warped, three-octave `mx_noise_float` elevation in a `Loop` of `type: 'float'` to a uniform, rebuilds its normal from two more elevations into a `varying` the `normalNode` reads, and colours it by height and slope, under a transmissive water plane, a shadow-casting sun whose depth pass lifts the same terrain, and a blurred HDR sky. It was 9120 of 100000 at first, and the cause was in the page's port, not the renderer: the water and the drag plane were turned by writing `rotation.x`, which the port's quaternion never sees (TRS13's lesson again), so the water stood on edge and was culled; 0 once both go through `set_rotation()`. `tests/renderer_procedural_terrain_drag.rs` holds the page's drag (an invisible plane under the pointer, the hit's movement subtracted from the `offset` uniform) to the page's arithmetic. `webgpu_geometry_loft` needed `LoftGeometry` (`examples/jsm/geometries/`), ported with a node fixture of three's own class over eight inputs. The page went 5225 (the same `rotation` writes, on the ropes, the shell and the tube), 2481, 0: the last seam was a two-sided material's own `normalNode`. Three builds it inside the material's build, where `negateOnBackSide()` reads `builder.material.side`; the port builds a page's node before any material is in scope, so the `bumpMap()` over a procedural height on the vase, the shell and the ribbon read the front's normal on the back faces. `tsl::with_material_side()`, the scope the material's own maps already open, is public now, and the page builds those three in it. A `bumpMap()` over a height with no texture in it is flat in three (its three taps are the same expression, so both slopes are zero), and the port's is too.

Round twenty-two (TRS22) ported `webgpu_animation_retargeting`, the shortest unported page three passes on Metal, and it needed nothing the port did not have: TRS10's `SkeletonUtils.retargetClip()` glTF to glTF (Michelle's dance onto the Soldier, scaled to 0.01, both turned a quarter round) through a `names` map and sixteen `localOffsets` (the Soldier's arms and legs rotated against Michelle's rest pose), a mixer on the `SkinnedMesh`, a `reflector()` as the colour of a transparent `NodeMaterial` at opacity 0.2, and a background that `blendDodge`s a hue-cycling screen-space vignette with a `lightSpeed` `Fn` (a layout, so a WGSL `fn` of its own) over `normalWorldGeometry`. The page passes on Metal (12 of 100000; 4823 with the `localOffsets` left out, the Soldier's legs and feet turned the wrong way). `tests/skeleton_utils.rs` gains the page's own calls as a `gltfPage` case against three's module under node.

Round twenty-three (TRS23) ported `WoodNodeMaterial` (Present, with `GetWoodPreset`, `WoodGenuses` and `Finishes`; `examples/jsm/materials/` was missing from the matrix, so its three files are rows now) and `webgpu_tsl_wood`, which shows it: forty blocks, ten genuses by four finishes, and a custom one, each a `MeshPhysicalNodeMaterial` whose colour is grown from `positionLocal` through MaterialX noise warps, rings, a `wgslFn` Voronoi (three's WGSL byte for byte, with its own `hash3d`), Blender's map-range and a soft-light mix, darkened and clearcoated by the finish; each block's `transformationMatrix` is a translation by `Math.random()`, drawn after the five values `new Inspector()` takes. Three's material shares one `colorNode` and rewrites its uniforms per object in `onObjectUpdate`; the port gives each material its own uniform cells over the same graph, so the WGSL (and the compiled program) is the same. The page passes on Metal (45 of 100000, three's own frame 45; 429 with every block left uncut, 261 with the Inspector's draws left out). `webgpu_tsl_vfx_tornado` needed nothing new: two open cylinders twisted by a `positionNode`, cut by skewed, scrolled taps of a Perlin texture at mip 1, over a floor read in polar coordinates, all transparent `MeshBasicNodeMaterial` `outputNode`s, through `bloom()` under ACES. It passes on Metal (38 of 100000, three's own frame 38; 23220 with the bloom left out, 12658 with the cylinders drawn front side only).

Round twenty-four (TRS24) ported `webgpu_volume_caustics`, three's rubber duck from `webgpu_caustics` (a transmissive physical duck whose transmitted shadow is a caustic texture) lighting a box of fog, and the three things it needed that the port did not have. `VolumeNodeMaterial` and its `VolumetricLightingModel` (`src/materials/volume.rs`): a back-sided, depth-less, transparent material that marches from the camera through the box in `steps` steps (a uniform, so the loop is not unrolled), gathers the scene's point and spot lights at each step, their shadows included (squared, as three's `direct()` multiplies by the shadow again), scales them by a `scatteringNode` (the page's three octaves of a 128³ `ImprovedNoise` texture), accumulates them front to back under Beer's-law falloff and stops gathering behind the scene's depth. Three re-enters the lighting model inside its `Loop` with `positionView` and the shadow's position set to the ray's point; the port's lights are eager, so the loop body builds them under an override of `positionView` and hands the ray's point to the shadow (`builder.context.positionWorld` is not overridden: only a spot light's `map` or an IES profile would read it). `bayer16()` (`Bayer.js`), the 16×16 Bayer matrix as a `textureLoad`, its embedded PNG uploaded rows reversed as three's `ImageBitmapLoader` does with `imageOrientation: 'flipY'`. And two `PassNode` options the volumetric pass uses, `depthBuffer: false` and `samples: 0` (`PassOptions::depth_buffer`, `::samples`). The page passes on Metal at its first grade (54 of 100000). Forty of those are the dither: on three's graded frame the Bayer texture has not loaded yet (three's dump binds a 1×1 placeholder, never written), so three marches every pixel from offset 0, where the port's texture is decoded at once; with the offset forced to 0, an experiment not kept, the port is 14.

Round twenty-five (TRS25) took upstream's #375 (erkamyaman: `createUniqueName()`'s counter from `_1`, an unnamed single-primitive node named after its mesh, `scene_resolver_for`, normalized samples rounded to `f32`, a plain mesh's pose read back) and carried it to three's whole naming order: each scene and its tree, then the animation targets, then the meshes as they load, one unique name per primitive of a multi-primitive mesh and `_instance_<n>` per use of a shared one; `tests/gltf_loader.rs` holds scene and node names against three's `GLTFLoader` under node over five documents. `SkeletonUtils.clone()` is ported (`SkeletonUtils` is Present), held against three's module over the Soldier cloned, moved, turned and posed by a mixer of its own. `webgpu_compute_particles_snow`, next in the list below, needed one thing more: `scene.overrideMaterial` now takes the source material's `positionNode`, as `Renderer._renderObjectDirect()` does, so the page's height map (an orthographic render from above with `positionWorld.y` as the override's colour, into an `r16float` target the update kernel reads) draws the settled flakes where their storage buffer puts them. The rest was already there: two compute kernels over `instancedArray`s seeded by `hash()` (the two `randUint()` constants and the scale seed come after the five `Math.random()` draws `new Inspector()` takes), a hundred thousand instanced spheres, fog, `pass()` over a bare mesh (the teapot, rendered as the root of its own frame under an empty scene) and two `gaussianBlur()`s under ACES. It passes on Metal (6 of 100000, three's own frame 6; 5651 with the Inspector's draws left out). The override's `positionNode` does not reach the graded frame, whose settled-flake buffer is still parked far away; `tests/renderer_override_material.rs` is its RED.

Round twenty-six (TRS26) did two things. First, a page's own `normalNode` now reads its material's side when it builds: `negateOnBackSide()` built outside every material scope defers to the build, where the `NodeBuilder` carries the material's `side` and `flatShading` (`docs/nodes.md` §68.9), so `webgpu_geometry_loft`'s vase, shell and ribbon bumps need no `tsl::with_material_side()` scope (RED: the forced-eager build grades the page 2481, as TRS21 found; GREEN: 0). Inside a scope the branch is taken at once as before, and the whole suite with every WGSL byte gate passed unchanged, so no dump moved. Second, it ported `webgpu_gaussian_splat` (three's page 9076 bytes; with `SPZLoader.js` 14902, `SPLATLoader.js` 3687, `GaussianSplat.js` 32105, `GaussianSplatUtils.js` 5586 and `CountingSort.js` 8392, 73748 bytes of three.js) at its default source, `lion.v3.spz` ("Lion" by Renaud, superspl.at, CC BY 4.0; read from the checkout): both loaders, checked against three's own under node on every splat file the checkout ships and five synthetic ones (`tests/loaders_splat.rs`), `GaussianSplatUtils`, `CountingSort` (checked on the GPU against its `computeCPU()`) and `GaussianSplat`, which draws 195099 instanced screen-space ellipses sorted back to front by depth bin, with a compute pass for the view-dependent harmonics. The page sets three's working colour space to sRGB, so its frame reaches the canvas untransformed; the port draws with its output space set to its linear working space, the path `webgpu_tsl_interoperability` takes, to the same effect. Two bugs were found on the way, both in the port: the counting sort's prefix declared its running sum inside its loop (a `toVar()` left to its first use; three's stacks where it is called), and the vertex module declared `cameraViewport` twice. Graded 0 of 100000 on Metal at the first frame that drew.

Round twenty-seven (TRS27) ported `webgpu_compute_particles_rain`, next in the list below and the snow page's sibling: two compute kernels over four `instancedArray`s, fifty thousand drops seeded by `hash()` (the two `randUint()`s of `computeInit` after the Inspector's five draws, built as `uint`s and so rounded; the third, beside `time` in the update kernel, built as a float and left unrounded, `8233502.267606809`), a height map of the box and the monkey (layer 1, the monkey from `BufferGeometryLoader`) rendered from straight above through `scene.overrideMaterial` into an `rgba16float` target the update kernel reads twice, as a `textureLoad` (a compute stage has no implicit derivatives), the drops drawn as `billboarding( { horizontalRotation: true } )` streaks and the ripples as three planes merged with `mergeGeometries`, both transparent. `tests/nodes_compute_rain_wgsl.rs` holds both kernels against three's dump line for line after the §8 renames (three's `let nodeConstN` for a temp read twice, the port's hoisted var). Nothing in the library changed for it; the one port bug was the page's own: `monkey.rotation.y = Math.PI / 2` written to the port's `rotation` field alone never reached the quaternion (1135 of 100000 until `set_rotation`, the same lesson as `webgpu_shadow_contact`'s). It passes on Metal (8 of 100000, three's own frame 8; 26212 with the Inspector's five draws left in).

The round's second page, `webgpu_materials_retroreflection`, needed three r187's `MeshPhysicalMaterial.retroreflectivity` (the Minimal Retroreflective Microfacet Model): the material field, its uniform `materialRetroreflectivity`, the `Retroreflectivity` property `setupVariants()` assigns after sheen when the field is above 0, `PhysicalLightingModel.direct()`'s Fresnel and GGX lobe recomputed about the view direction reflected in the normal and mixed in by the clamped property, and `EnvironmentNode`'s second read of the environment along the view direction leaned towards the normal by `pow4( roughness )`, mixed the same way. `tests/materials_retroreflection.rs` holds the band material's WGSL against three's dump of the page (RED with the field and the property alone, before the lobes). The page itself (five cones of `ExtrudeGeometry` and open `CylinderGeometry`, a point light on the camera and its mirror image under the floor, a floor of MaterialX noise faded by `fwidth()` whose emissive is a `reflector()` hash-blurred more on asphalt than in puddles, a night city baked by `PMREMGenerator.fromScene( …, 0.02 )`, a faint bloom, ACES) needed nothing else; the floor's `rotation.x` goes through `set_rotation`, as the rain's monkey. It passes on Metal (0 of 100000, three's own frame 0; with the bands' retroreflectivity left at 0, 1467).

Round twenty-eight (TRS28) ported two pages and wrote the gallery's credits. `webgpu_postprocessing_fog` (three's page 19783 bytes; it imports `GaussianBlurNode.js` 11001, used only behind the GUI's denoiser choice, and `RTTNode.js` 9450, whose options it is the first page to pass; `PLYLoader.js`, `PostProcessingUtils.js` and `OrbitControls` were ported already) draws Lucy (Stanford 3D Scanning Repository, read from the checkout) in volumetric cloud fog built from the scene pass's depth: a 0.4-scale `UnsignedByteType` `RedFormat` `rtt()` marches sixteen dithered steps through two octaves of a 96³ tri-noise `Data3DTexture` in the slab above the ground, joint bilateral upsampling brings the fog back to full size along the depth edges, and the scene colour mixes towards white. `rtt()` gained three's options (`rtt_with_options`, `RttOptions`), and the page's noise volume is held byte for byte against three's own `createNoise3DTexture()` run under node (`tools/postprocessing_fog_reference.mjs`, `tests/postprocessing_fog_noise.rs`: 884736 bytes, FNV-1a 02d73ca4c652346c). One bug was found on the way, in the port: a volume's plain fragment `texture3D( map, uvw ).r` stored the `vec4` fetch in its `f32` var, which naga refuses (RED: the page's fragment module failed validation, and so did `tests/nodes_texture_wgsl.rs`'s new tap; GREEN: the fetch is narrowed to `.x`, as a 2-D map's is and as the volume's `.level()` tap already was). Graded 0 of 100000 on Metal at the first frame that drew. `webgpu_lightprobes_complex` (11448 bytes; `LightProbeGrid.js` and `LightProbeGridHelper.js` were ported in TRS12, `falloff` since) puts two rooms side by side, a warm and a cool shadow-casting point light, and two 6³ `LightProbeGrid`s, one per room, each with `falloff` 1 and baked with neither grid in the scene: graded 0 of 100000 on Metal (19550 with both grids' falloff left at 0, so each lights the whole box and the rooms bleed into each other). The gallery's third-party models and textures are now named in `docs/gallery-credits.md`, one row per asset with its author, licence and source as three.js states them and the gallery images it appears in; `examples/gallery.rs` fails when a thumbnail's manifest names an asset with no row, or a row's images are not the thumbnails that need it.

Round twenty-nine (TRS29) ported one page and one geometry. `webgpu_compute_water` (three's page 20259 bytes; it imports `SimplexNoise.js` 15148, ported already, `GLTFLoader.js` 118923, `HDRLoader.js` 12079, `DRACOLoader.js` 19030 and `OrbitControls.js` 40851, all ported, and `Inspector.js` 11307 and `WebGPU.js` 1485, GUI and capability check only) ripples a 128² height field in two storage buffers that a compute kernel ping-pongs, with the cell under the mouse pushed down, and floats a hundred instanced glTF ducks on it from a second kernel over an array of `{ position: vec3, velocity: vec2 }` structs. The graded frame is the page's first `render()`: its frame counter is 1, under `7 - speed`, so no kernel runs and the frame is the water's initial simplex heights, the ducks at rest and the blurred HDR background. Two things were missing in the port. `instancedArray( array, struct )`: a storage array whose element is a struct, `getLength()` words apart, declared `array< StructType0 >` and its struct written into every stage that binds it (RED: the vertex stage without it, naga refuses the module, `no definition in scope for identifier: StructType0`; `instanced_struct_array`, `StructLayout::length`, `StorageArray::element_member`). And `renderer.compute( node, [ 8, 8, 1 ] )`, an explicit dispatch size: the page's workgroups are `[ 16, 16 ]`, so the count's dispatch leaves cells unwritten (RED: `tests/renderer_compute_water.rs` with the count's dispatch, HeightB off the CPU step by 0.085 at cell 7499; GREEN: `compute_with_dispatch_size`, both kernels within 1e-5 of the CPU). The one bug on the way was the port's own page: its water mesh's `rotation.x` written to the field alone never reached the quaternion `updateMatrix()` composes (54% different, the water standing upright), as in TRS13. Graded 0 of 100000 on Metal. `EdgesGeometry` (three's `EdgesGeometry.js`, re-derived from three's source; oneilltomhq/three-rs#380 proposes one too, read for intent only) is `edges_geometry()`, held segment for segment and bit for bit against three's own under node over ten sources (`tools/edges_geometry_reference.mjs`, `tests/geometries_edges_oracle.rs`; RED against an empty stub, and RED with an edge matched earlier added again on a fin of three triangles: three sets a matched edge to null and keeps its key).

Round thirty (TRS30) ported `webgpu_reflection` (three's page 12790 bytes; it imports `GaussianBlurNode.js` 11001, ported already, `tween.module.js` 32316, whose two repeating `Sinusoidal.InOut` tweens the port evaluates from the timer as `webgpu_postprocessing_transition` does, and `Inspector.js` 11307, whose draws from `Math.random` come after the tree and change nothing). It grows a tree of 10350 boxes by a recursive function from the seeded `Math.random` (76384 draws in the page's order: each part's early-out and its z, then every box's position, size, colour and seed, then six children, each drawing an angle and a length before it recurses). Every box is an instance of one `BoxGeometry` drawn by a plain `Mesh` whose `count` is the instance count, placed, grown and coloured from four `InstancedBufferAttribute`s read through `instancedBufferAttribute()`; its `MeshStandardNodeMaterial`'s `positionNode`, `colorNode` and `emissiveNode` swell and light the boxes two swept effectors pass. The floor is a `MeshPhongNodeMaterial` whose colour is the checkerboard at `uv * 15`, whose `normalMap` is the checkerboard's normals (`normalScale( 0.2, -0.2 )`) and whose emissive is a quarter of a `reflector( { resolutionScale: 0.2 } )` with its `uvNode` bumped by the same map; the frame is blurred by `gaussianBlur()` along the pass's linear depth remapped from [0.3, 0.7] and `blendOverlay()`ed with a vignette. Nothing in the library changed for it. It passes on Metal (0 of 100000, three's own frame 0; 1873 with the blur's direction left at its default `vec2( 1 )`; 4, still a pass, with the reflector's `uvNode` left unbumped, so that read has no RED of its own). The round also settled why `webgpu_reflection_blurred` went from 97 to 99 between ebd475c and 3d5e73d: TRS26's d8c1069, a page's `normalNode` reading its material's side when it builds. That page's background reads `normalWorld`, built outside any material scope for a `BackSide` `MeshBasicNodeMaterial`, and three negates it there (`setupNormal()` through `negateOnBackSide()`), where the port took the front's branch before d8c1069. With that one branch switched back on the same Mac the page scores 97 again (`webgpu_instance_mesh` 60 both times), and the 99 frame's top band is lit as in three's reference where the 97 frame's is black: 99 is three's own count against the same JPEG, so no code changed.

Round thirty-one (TRS31) added the locally graded column and its first page. `webgpu_hdr` (three's page 6697 bytes; it imports `AfterImageNode.js` 6274, ported already, `WebGPU.js` 1485 and `Inspector.js` 11307, the capability check and the GUI) paints an additive brush whose centre is far brighter than white into a half-float canvas (`outputType: HalfFloatType`, `outputColorSpace: ExtendedSRGBColorSpace`) and trails it with `afterImage()`. Three's own frame misses its reference by 1089 of 100000 on the M2 Max, all of it the text of a DOM box the page shows on a display without HDR, so the page can only be graded against three's own frame: `local_rung!` and `tools/metal-parity.mjs --local`, with `tools/dump-webgpu.mjs --hdr-display` answering the page's `(dynamic-range: high)` query (Chrome's media emulation does not take that feature) so that three's frame, like the port's, has no box (11200 against the reference then; the port 0 against three's frame). The renderer gained three's `outputType`: `HalfFloatType` makes the canvas, its multisampled target and every pass that draws to it `rgba16float`; the 8-bit readback clips it as a capture does, and `read_canvas_pixels_rgba16f` keeps the half floats, which `webgpu_hdr_keeps_values_past_white` checks against the page's own TSL in `f64`: three's float `colorNode` splats into all four channels before `opacityNode` multiplies the alpha, so the additive brush reaches `1 + intensity² a³`, 16.1 at its centre, linear, and 3.30 in the canvas after the output transform's sRGB curve (RED on an `Rgba8Unorm` canvas). The viewer presents it on an `Rgba16Float` surface in `ExtendedSrgb` where the adapter offers one; on Metal wgpu makes that an EDR `CAMetalLayer` in extended sRGB.

Round thirty-two (TRS32) ported `webgpu_loader_texture_ktx2` (three's page 7600 bytes; it imports `KTX2Loader.js` 37131, ported already from upstream's 026e582 with `ktx-parse.module.js` 19932, `zstddec.module.js` 39754, `WorkerPool.js` 3110, `ColorSpaces.js` 4290 and the Emscripten `basis_transcoder.js` 57529 / `.wasm` 527333 in the `ktx2`, `basisu` and `ruzstd` crates). The page loads sixteen of the eighteen `textures/ktx2/` samples, each a `MeshBasicMaterial` map on a plane with flipped UVs in a scene of its own, and draws each scene through the scissor into its 200 x 200 `<div>`, whose rectangle the page reads from the DOM; the port computes those rectangles from the page's CSS, and an e2e test holds them to the sixteen rectangles three's own page measured in Chrome 153 on the M2 Max. Only the first line of three is wholly in the graded canvas. The page is not graded: three's own frame misses its reference on Metal (651 of 100000), and that frame is mostly DOM, the headings, descriptions, labels and the cards' shadows Chrome draws over the canvas and the port does not. On the M2 Max (`tools/metal-parity.mjs`): the port against the reference 3676, three against it 651, the port against three's frame 4040 (8131 at any RGB difference), and three's own canvas, the page served with its `#content` hidden by `visibility` so the layout is unchanged, against three's own frame also 4040 (8131): every differing pixel is the DOM's. The port's canvas against three's canvas is 0 of 100000, and 0 at any RGB difference. RED (r32b, MBP): with the plane's UVs left unflipped and the layout without Chrome's LayoutUnit truncation of the `<h2>`'s 0.83em, the canvas misses three's by 1492 and the layout test fails at 219.37 against Chrome's 219.34375. The KTX2 oracle gained an Apple profile (`texture-compression-bc`, `-etc2` and `-astc` at once, the device the Metal pages run on): every case matched three at its first run; RED: with the Rust side given BC alone, 226 cases differ (UASTC to BC7 where three's worker picks ASTC 4x4). No library change. The page's frame waits for a grade that can carry its DOM: three's canvas alone, or the port's canvas under Chrome's own DOM in the web shell.

Round thirty-three (TRS33) moved the 18 ported pages three fails on the grading machine into the locally graded column: each rung is a `local_rung!`, still `#[ignore]`d for the reference grade, and in one run on the M2 Max three's own frame missed its reference on all 18 while the port's frame was within three's limit of three's own on all 18 (0 of 100000 on 17, 12 on `webgpu_refraction`). The first run graded `webgpu_textures_anisotropy`'s bare canvas, black where the canvas is transparent above the floor and three's frame shows the page's `body` colour, at 45474; its rung now composites the frame over `#f1f1f1` first, as its ordinary rung did (`local_rung!( page, over_page_background )`, which `tests/local_frame_column.rs` requires of any local page that declares a `PAGE_BACKGROUND`), and it is 0.

TRS33 also ported `webgpu_shadertoy` (three's page 7879 bytes), locally graded. The page transpiles two Shadertoy GLSL fragment shaders to TSL at run time (`Transpiler.js` 1560, `GLSLDecoder.js` 33925, `ShaderToyDecoder.js` 1033, `TSLEncoder.js` 19843, `AST.js` 8174, `Linker.js` 5079, `TranspilerUtils.js` 653) and mixes them by `oscSine( time * 0.3 )` on a full-screen quad with `outputColorSpace = LinearSRGBColorSpace`. The port does not carry the transpiler: its two shaders are the TSL three's own transpiler emits for the page's GLSL, run under node (TRS31), written with the port's `Fn` layouts, `Loop` and vars. Three misses its reference on the M2 Max by 5833 of 100000, blots across the water's hashed value noise; the port matches three's frame exactly (0 of 100000, no channel of any pixel different; 100000 with the page's linear output space left out). The graded frame is at time 0, where `oscSine` is 0 and the second shader (the flame) is weighted out, so `tests/nodes_display_wgsl.rs`' `shadertoy_shaders_match_three` holds both shaders' WGSL to three's dump of the page (every helper `fn`'s built-in calls, literals and loop, and `main()`'s). Nothing in the library changed for it.

Round thirty-four (TRS34) ported `webgpu_materials_matcap` (three's page 5713 bytes; it imports `EXRLoader.js` 87651 with `fflate.module.js` 89384, `GLTFLoader.js` 118923 and `OrbitControls.js` 40851, ported already, `MeshMatcapNodeMaterial.js` 1617 over `MeshMatcapMaterial.js` 7519 and `MatcapUV.js` 826, and `Inspector.js` 11307, the GUI) into the locally graded column: three's own frame misses its reference by 126 of 100000 on the M2 Max, and the port's frame misses it by the same 126 and three's frame by 0. The page reads its matcap from `textures/matcaps/040full.exr`, a ZIP-compressed scanline OpenEXR file, so the round ported the part of `EXRLoader` that file needs: the header, the line-offset table, ZIP blocks (zlib, then three's predictor and byte interleave), HALF and FLOAT channels, and both output types, `HalfFloatType` (three's float-to-half, which truncates) and `FloatType`. `tests/exr_loader.rs` runs three's own `EXRLoader` under node (`tools/exr_reference.mjs`) on every `.exr` in three's examples, as half and as float, and holds the port to it byte for byte; a file whose compression the port does not decode (PIZ, in `memorial.exr` and `piz_compressed.exr`) must be refused by name. `MeshMatcapNodeMaterial` is three's `setupVariants` on the unlit flow, `diffuseColor.rgb *= matcap(matcapUV)` with the map's UV transform, or `mix(0.2, 0.8, matcapUV.y)` without a map; the field registry gained `matcap`, read by the Matcap kind alone. The round's second page, `webgpu_compute_particles` (three's page 7479 bytes; it imports `OrbitControls.js` 40851, ported already, and `Inspector.js` 11307, the GUI), needed nothing new: two hundred thousand `shapeCircle()` sprites under `alphaToCoverage`, laid out and moved by two kernels over three `instancedArray`s. Three's own frame misses its reference by 464 of 100000 on the M2 Max, the port's by the same 464, and the port's frame is three's to the bit (0 at any RGB difference), so it joins the locally graded column too.

Round thirty-five (TRS35) took the three lighting pages at the top of the useful-first list, in order. `webgpu_lights_rectarealight` (three's page 4295 bytes; it imports `RectAreaLightHelper.js` 2971, `RectAreaLightTexturesLib.js` 314764, `OrbitControls.js` 40851, ported already, and `Inspector.js` 11307, the GUI; `RectAreaLight.js` 2612 and `RectAreaLightNode.js` 2974 come in through `three/webgpu`) needed all of the rect area light: `RectAreaLight` (`LightKind::RectArea`, width and height, no shadow), the LTC tables (`RectAreaLightTexturesLib`, both 64×64 float tables extracted from three's file into `ltc_mat_1.f32` / `ltc_mat_2.f32`, 65536 bytes each; selfshadow/ltc_code's BSD-style licence is in THIRD_PARTY_NOTICES.md; `the_tables_are_threes` checks their first values and length) installed by `set_ltc()`, the half extents the light node computes on the CPU, `PhysicalLightingModel.directRectArea()` (`Physical::direct_rect_area`, the specular and diffuse LTC integrals and the clearcoat's) and `RectAreaLightHelper`, whose `update()` the page calls each frame as three's `onBeforeRender` does. Three misses its reference on the M2 Max by 129 of 100000; the port misses it by the same 129 and three's frame by 0 (one pixel off by any RGB step). `webgpu_lights_projector` (7879 bytes; `PLYLoader.js` 22632, `OrbitControls.js` and `Inspector.js`; `ProjectorLight.js` 1312, `ProjectorLightNode.js` 2212 and `SpotLightHelper.js` 3596 through `three/webgpu`) needed `ProjectorLight` (a `SpotLight` with `projector` set: `ProjectorLightNode.getSpotAttenuation()`'s box distance through the shadow matrix, the penumbra's cosine held under .99999, the shadow's aspect from the light's `aspect` or its map) and the `colorNode` branch of `SpotLightNode.setupDirect()`, a function of the projected coordinate (`ProjectedColor`; the page's caustics are squared `mx_worley_noise_float` of it). RED for both (`tests/lights_projector.rs`, the box and the call taken out: two of three fail). Three misses its reference by 106; the port misses it by the same 106 and three's frame by 0. Both pages are locally graded. `webgpu_volume_lighting` (9727 bytes; `Bayer.js` 5342, `GaussianBlurNode.js` 11001, `ImprovedNoise.js` 3034, `TeapotGeometry.js` 18843 and `OrbitControls.js`, all ported) is ported and in the native viewer but not graded: three misses its reference by 460 and the port misses three's frame by 1422. Three's dump of that frame shows why: the Bayer texture's `ImageBitmapLoader` has not delivered, so three marches from offset 0 (the port with the offset forced to 0, an experiment not kept, is 552 off three's frame and 94 off the reference), and the spot light's shadow is first built inside the `inSpotLightMap` branch, so outside the map's frustum three reads the shadow variable as an earlier step left it and the cone's apex is dark. The page did fix one documented divergence of `VolumeNodeMaterial`: the ray's point now overrides `positionWorld` too, so a spot light's `map` or an IES profile inside the volume is projected from the ray (RED: `a_spot_light_map_is_projected_from_the_ray` with the override taken out). The ten locally graded pages that were not yet in the native viewer are in it now.

Round thirty-six (TRS36) ported `webgpu_tsl_compute_attractors_particles` (three's page 12338 bytes; it imports `TransformControls.js` 51706 and `OrbitControls.js` 40851, ported already, `Inspector.js` 11307, the GUI, and from three's core `RingGeometry.js` 4123, `ConeGeometry.js` 2296 over `CylinderGeometry.js` 7603, `TorusGeometry.js` 4173 for the gizmo's rings, `PlaneGeometry.js` 3142, `InstancedMesh.js` 10699, `SpriteNodeMaterial.js` 4444, `MeshBasicMaterial.js` 7031, `LoopNode.js` 9115, `UniformArrayNode.js` 8158, `StorageBufferNode.js` 8694, `BufferAttributeNode.js` 11732 and `Hash.js` 665) into the locally graded column: three's own frame misses its reference by 2093 of 100000 on the M2 Max, and the port's frame misses it by the same 2093 and three's frame by 0 (3 pixels off by any RGB step). Three attractors in two `uniformArray`s pull and spin 2^18 additive sprites on an `InstancedMesh`; each carries a double-sided ring-and-arrow helper and a `TransformControls` in rotate mode at size 0.5, the first page to draw the gizmo (its X, Y, Z, E and XYZE rings, `depthTest` off, drawn last). The page's six `uint( Math.random() * 0xffffff )` seeds are the sixth to the eleventh `DeterministicRandom` draws (`new Inspector()` draws five first), rounded as three writes a `uint` constant. One library fix: a kernel that reads a `uniformArray` bound it as a storage buffer, and wgpu refused the bind group (`tests/renderer_compute_uniform_array.rs`); it now takes the render path's uniform buffer. The gizmo's drag path (its `change` listener writing the arrays) is not wired: no host delivers gizmo drags yet, and the arrays are fixed once built. No matrix row moves.

Round thirty-seven (TRS37) graded `webgpu_volume_lighting` (three's page 9727 bytes), which TRS35 ported and left ungraded, and ported its two siblings. Two things kept three's own frame from being a grade. The first was timing: three's frame is grabbed after one deterministic `requestAnimationFrame`, and `bayer16()` (`Bayer.js` 5342) loads its PNG through an `ImageBitmapLoader` only when the first shader build reaches it, so three's frame marched every pixel from a placeholder's offset. `tools/dump-webgpu.mjs` now counts the loads a page begins (`fetch`, a response body, `createImageBitmap`, an image's `src`) and, when one begins while the frame draws, waits for every load to settle, then draws one more frame on the frozen clock from the callbacks the harness dropped (`settle` in `dump.json`; `--first-frame` keeps three's timing, `docs/grader.md`). The 24 pages in the column at TRS35 begin no load while they draw: their grades are unchanged in the same run, and the two whose bytes moved between the two modes (`webgpu_lights_projector`, `webgpu_materials_matcap`) give the same bytes twice in a row in the waiting mode. With the wait the port was 474 of 100000 off three's frame, every one of them in a 25×24 box at the spot light's apex. That was the second thing: three builds a mapped spot light's shadow inside the first arm of `inSpotLightMap.select( … )` and its builder keeps the var for the second arm, so outside the map's frustum the shadow is whatever the var last held, in a ray march the previous step's, and the fog nearer the light than the shadow camera's near plane is dark; the port built a fresh shadow there. The port now holds the shadow in a private var assigned inside the frustum test and read by both arms (`tests/lights_spot_map.rs`); the page is 0 off three's frame, three 1328 off its reference, and `webgpu_lights_spotlight` (1), `webgpu_lights_ies_spotlight` (0), `webgpu_caustics` (0) and `webgpu_lights_projector` (0, local) grade as before. `webgpu_volume_lighting_rectarea` (9888) needed the volume's `directRectArea()`: `VolumetricLightingModel` gathers a rect area light at each step by `LTC_Evaluate_Volume` from the ray's point to the panel's four corners, times the light's colour, raised to 1.5; three 910 off its reference, the port the same 910 and 0 off three's frame. `webgpu_volume_lighting_traa` (10614) draws the fog in the scene pass, a transparent additive volume that reads an opaque-only `depthPass` and starts its march from interleaved gradient noise stepped by the Halton (2, 3) sequence, resolved by `traa()` from the pass's `output` and `velocity`; three 1184 off its reference, the port 1188 and 0 off three's frame. All three are in the viewer. The round also found where `webgpu_volume_caustics`'s Metal grade went: the docs said TRS24's 54 of 100000, and TRS35's run graded 64. A search over trunk's first-parent line from TRS25's ebd475c (54) to TRS35's 50e7548 (64), into the merge that first gave 64 (f045f53, TRS26 into trs27) and down its second parent, graded each commit on the M2 Max (run r37c) and found d8c1069 (TRS26: a page's `normalNode` reads its material's side when it builds), whose parent grades 54; the volume's material is back-sided. That commit follows three, so the cause stays and the docs now say 64 (54 until TRS26's d8c1069), as they already said for `webgpu_reflection_blurred`'s 97 to 99.

Round thirty-nine (TRS39) added dk's canvas-only variant of the locally graded column (`local_rung!( page, canvas_only )`; the rule is `docs/grader.md`, "Locally graded on Metal, canvas only"): three's WebGPU canvas is captured alone by `tools/dump-webgpu.mjs --canvas-only`, every other element hidden with `visibility` so nothing moves, and the port's frame is held to it at the same threshold and limit, only where three's frame fails its reference and the port's full frame fails three's full frame. `webgpu_loader_texture_ktx2` is its first page (651, 4040 against three's full frame, 0 against three's canvas), so no page is ignored any more. The round merged EP1's fork branch `ep1` (the viewer's `--perf` / `--pace` and `tools/perf-parity.mjs`; the viewer builds and runs at the merge) and ported two pages into the locally graded column. `webgpu_instancing_morph` (three's page 4875 bytes; besides `Inspector.js` it reads three's `InstancedMesh.js` 10699, `MorphNode.js`, `GLTFLoader.js`, `SunLight` (ported in TRS14) and `AnimationMixer`): 1024 flat-shaded horses on one `InstancedMesh`, each at its own offset into the gallop; three's frame misses its reference by 2350 on the M2 Max, the port's by the same 2350 and three's frame by 0 (0 at any RGB difference). It needed `InstancedMesh.setMorphAt()` and `morphTexture`, an r32float `DataTexture` (`RedFormat` + `FloatType`, which the renderer now uploads at four bytes a texel), and `morphReference()`'s instanced branch, read in the shadow pass as in the colour pass (`tests/objects_instanced_mesh.rs`). `webgpu_skinning_instancing_individual` (three's page 15810 bytes): thirty Michelles posed one after another on the CPU from one skeleton (the clip at `elapsed + duration * i / 30`, five body types of bone scales, a belly morph and an instance scale with the feet put back on the ground), the poses written into storage buffers and skinned for every instance by one compute kernel into the `positionNode` and `normalNode` of a `Mesh` with `count = 30`; three's frame misses its reference by 177, the port's by the same 177 and three's frame by 1 (364 at any RGB difference; the round's first run had 0 and 20, the same code but for how `animate()` walks its offsets). Its one library addition is `needsUpdate` for a `StorageBufferAttribute` whose array the page rewrites: `data_mut()` then `Renderer::update_storage_attribute()`. No matrix row moves; evidence moves on `InstancedMesh`, `DataTexture`, `StorageBufferAttribute`, `morphReference` and `vertexIndex`.

The unported pages three passes on Metal, by the length of three's page (from `rung0/METAL.md`'s failing list, the N.A. table above and the ported examples; TRS12, `webgpu_shadow_contact` graded in TRS13, `webgpu_lights_sunlight` in TRS14, `webgpu_shadowmap_csm` in TRS15, `webgpu_generator_building` in TRS16, `webgpu_lights_clustered` in TRS17, `webgpu_lights_dynamic` in TRS18, `webgpu_shadowmap_array` in TRS19, `webgpu_backdrop_water` in TRS20, `webgpu_tsl_procedural_terrain` and `webgpu_geometry_loft` in TRS21, `webgpu_animation_retargeting` in TRS22, `webgpu_tsl_wood` and `webgpu_tsl_vfx_tornado` in TRS23, `webgpu_volume_caustics` in TRS24, `webgpu_compute_particles_snow` in TRS25, `webgpu_gaussian_splat` in TRS26, `webgpu_compute_particles_rain` and `webgpu_materials_retroreflection` in TRS27, `webgpu_postprocessing_fog` and `webgpu_lightprobes_complex` in TRS28, `webgpu_compute_water` in TRS29, and `webgpu_reflection` in TRS30): `webgpu_sculpt`, `webgpu_loader_materialx`, `webgpu_compute_rasterizer`. Earlier rounds' note named `webgpu_lightprobes` as the next and only one; the count over three's 231 pages finds these twenty-four more. `webgpu_shadow_contact`, the shortest, was ported in TRS12 at 4035 of 100000, its contact shadows solid black where three's fade with the height above the plane, and graded in TRS13 at 3. Three keeps the fade in `Renderer._renderObjectDirect()`: it sets a scene override's `transparent` from the source with an `||` chain that ends on `null` for an opaque source, and `null` is not `false` to `NodeBuilder.isOpaque()` or the pipeline's blend gate, so the opaque depth material keeps its alpha and blends (530 after that fix). The last 527 were the meshes' turn: the page's `rotation.x += 0.01` written to the port's `rotation` field alone never reached the quaternion the matrix is composed from.

Four more unported pages cannot be graded on Metal, because three's own frame fails its reference there: `webgpu_camera_logarithmicdepthbuffer`, `webgpu_centroid_sampling`, `webgpu_reversed_depth_buffer` and `webgpu_postprocessing_ssgi_ballpool`; two others, `webgpu_materialx_noise` and `webgpu_lights_pointlights`, are ported and locally graded since TRS38 and TRS42. `webgpu_loader_materialx`, in the list above, now misses its reference on Metal too: TRS38's capture of three's frame (16895 of 100000) logs two of its render pipelines (`Copper`, `Gold`) failing to build, so three's own frame is not one to grade against. A seventh, `webgpu_loader_texture_ktx2`, was ported and `#[ignore]`d in TRS32 (the round's paragraph above) and is locally graded on its canvas alone since TRS39.

Round thirty-eight (TRS38) made a `uniformArray` settable: `UniformArray::set( i, value )` is the page's `array[ i ].copy( value )`, and the renderer writes the array's buffer again, in place, on the next render or compute that binds it after a write (three's `UniformArrayNode.update()` copies the array on every frame, which reads the same bytes; `tests/renderer_uniform_array_set.rs`, red until the renderer re-uploaded: a kernel and a draw read the array's first values after the write). `webgpu_tsl_compute_attractors_particles` wires its gizmos' listeners with it: `pointer_down`, `pointer_move` and `pointer_up` are the page's pointer listeners through each `TransformControls`, the `dragging-changed` listener turns the orbit controls off for a drag, and the `change` listener copies the attractor's position and `( 0, 1, 0 )` through its quaternion into the two arrays. No pointer moves on the graded frame, which stays 0 of 100000 off three's own (3 off by any RGB step); the page's film drags each attractor's X or Z ring in turn (`webgpu_tsl_compute_attractors_particles_film_drags_an_attractor`). The round then took left.json's mid tier, four pages, each locally graded on the M2 Max after trunk's TRS37 merge (three's frame waiting for its textures): `webgpu_custom_fog` (three's page 10442 bytes; `TerrainGenerator.js` 17934 and `ForestGenerator.js` 12459 ported as `addons::generators::{TerrainGenerator, ForestGenerator}` with three's float rounding and held to three's classes under node by `tests/addons_terrain_generator.rs` and `tools/terrain_reference.mjs`, `BufferGeometryUtils.mergeVertices` with them; the cloud band is the page's own `fogNode` over `triNoise3D`) 0 of 100000 off three's frame, which misses its reference by 202, as the port's does; `webgpu_materials_envmaps_bpcem` (7518 bytes; a material's own `envNode`, new as `env_node`, over `getParallaxCorrectNormal`, `tests/renderer_material_env_node.rs` red first) 36 (three 2698 against its reference); `webgpu_compute_birds` (15693 bytes) 0, to the bit, after `positionView` learned `Position.js`' rule for a material with a `vertexNode` (rebuilt in the fragment stage from `clipSpace`; before it the fog saw every bird at the mesh's origin, one grey, 1786; `tests/renderer_vertex_node_fog.rs` red first); `webgpu_materialx_noise` (12240 bytes; `MaterialXHextile.js` 6250 ported as `addons::materialx_hextile`) 0 (three 154). The fifth, `webgpu_loader_materialx`, is not ported: three's own frame fails two of its pipelines on Metal (above). Matrix: `TerrainGenerator`, `ForestGenerator` and `MaterialXHextile` Absent to Present (908 to 911 Present); `BufferGeometryUtils`, `NodeMaterial`, `EnvironmentNode`, `ImprovedNoise`, `triNoise3D`, `getParallaxCorrectNormal` and `positionView` gain evidence.

Round forty-one (TRS41) ported two pieces an episode player asked for (EP1's gap list) and one page. **GPU timestamps**: three's `trackTimestamp` and `renderer.resolveTimestampsAsync()` on wgpu timestamp queries (`src/renderer/timestamps.rs`): a pool of 2048 queries per kind as three's `TimestampQueryPool` has, a begin and an end per render context's pass (across the passes a framebuffer copy splits it into) and per compute dispatch, `Renderer::resolve_timestamps()` for the last frame's sum (in `info().timestamp`) and `resolve_timestamps_all()` for every pass since the previous resolve; a device without `wgpu::Features::TIMESTAMP_QUERY` resolves to `None`, never a number (`tests/renderer_timestamps.rs`). On the M2 Max a compute kernel and a plane's render read 12.7 and 24.3 µs. The viewer's `--perf` report has a `gpu_ms` column from it (`docs/perf.md`): `webgpu_loader_gltf` at 60 Hz, GPU 0.19 ms median a frame against a 2.42 ms frame and a 1.03 ms GPU wait. **Async loading**: `LoadingManager` and `GltfLoader::load_async()`, a `GltfRequest` whose bytes are read on a worker thread and whose `poll()` returns three's progress events and one load (`tests/gltf_loading_manager.rs`, the manager's events in three's order); `webgpu_loader_gltf` loads this way and grades unchanged (4 of 100000 on Metal). **`webgpu_storage_buffer`** is ported (both canvases in one, the WebGL half's transform feedback as a copy and a read from the copy) and ignored: its last bar is a race in three's page (the ignored table above). `webgpu_lines_fat_raycasting` tracks timestamps as its page does; it stays graded on Vulkan (240 on Metal, three's own count). `webgpu_compute_reduce` is not ported.

Round forty-two (TRS42) took the infra tier's compute pages and gave a page's pointer a film. A page that listens to `pointermove` now ports the listener as `pointer_move( app, client_x, client_y )`, and a page whose film moves something other than its camera gives `film( app, delta )`; the viewer's `pointer` and `film` flags wire them (the window's cursor to the listener; `viewer <page> --headless --film` steps the film 1/60 s before each frame, or an `OrbitControls` autoRotate for a page without one). `webgpu_compute_birds`' film sweeps the pointer over the canvas so the flock scatters from its ray, and the camera stays where three's page leaves it (`the_birds_film_moves_the_pointer_not_the_camera`, red with TRS38's orbit film); its graded frame is unchanged. Three pages joined the locally graded column on the M2 Max: `webgpu_tsl_vfx_linkedparticles` (three's page 18012 bytes, `Inspector.js` and its GUI left out; 8192 particles in two storage buffers spawned along the pointer's ray, pushed by `mx_fractal_noise_vec3`, each linked to its two nearest neighbours by quads the kernel writes into two `StorageBufferAttribute`s drawn as the links' `position` and `color`, under `bloom()`) 0 of 100000 off three's frame, to the bit, which misses its reference by 25246, as the port's does: the graded frame is the lit shell, its five new particles black at a life of 1, so the particles and links are what the film shows; `webgpu_lights_pointlights` (WaltHead cut into a tetrahedron per triangle, displaced along its face normal and swollen near two orbiting point lights) 0, to the bit (three 208); `webgpu_compute_texture_pingpong` (hashed noise blurred between two half-float storage textures) 0, to the bit (three 10693). Two library fixes, each red first: a compute kernel read 0 for `deltaTime` and `frameId`, since the compute path bound only `time` (`tests/renderer_compute_delta_time.rs`; before it the linked particles never moved or aged; `webgpu_compute_particles_rain`, whose ripples grow by `deltaTime`, still grades 8 of 100000 on Metal); and a signed `textureStore()` coordinate is converted whole, `vec2<u32>( vec2<i32>( … ) )`, where the port had spliced its `i32` parts into a `vec2<u32>`, which naga refuses (`an_ivec2_store_coordinate_is_converted_whole`). `webgpu_rendertarget_2d-array_3d` and `webgpu_compute_sort_bitonic` were not ported. No matrix row moves; `deltaTime`, `textureStore` and `StorageBufferAttribute` gain evidence.

Round forty-four (TRS44) took two more pages of the infra tier and what they read. `webgpu_compute_sort_bitonic`: 16384 shuffled numbers sorted on the GPU a step every 100 ms, side by side, by `BitonicSort` (`examples/jsm/gpgpu/BitonicSort.js`, ported: the local swap and disperse in workgroup memory, the global flip and disperse in storage, the info buffer's next span) and by global swaps alone. It needed `Loop`'s string `update` (`'<<= 1'`, written after the index as three's `LoopNode` writes it; RED: the update ignored, a loop counted 127 and 63 steps for 7 and 6) and a kernel at a later clock reading opening the next node frame, as three's animation loop calls `nodeFrame.update()` before each callback (RED: a kernel before the render read the previous frame's `deltaTime`); graded frames, taken on a frozen clock, do not move. The page steps on `setTimeout`, which three's deterministic injection leaves on the wall clock, so three's frame is taken with the page's own timers held (`tools/dump-webgpu.mjs --hold-timers`, `local_rung!( page, held_timers )`; `docs/grader.md`, "Locally graded on Metal, timers held"): three 16758 of 100000 against its reference, a later step; the port 0 against three's frame, 0 at any RGB difference (each side drawn into its own target and copied to its half, where drawing through the viewport put cell edges on pixel centres, 127). `webgpu_rendertarget_2d-array_3d`: three's `RenderTarget( w, h, { depth } )` and `RenderTarget3D` drawn a layer at a time with `setRenderTarget( target, layer )` (`RenderTarget::new_with_depth`, `RenderTarget::new_3d`, `Renderer::set_render_target_face`; `tests/renderer_layered_targets.rs`, RED with the layer ignored: every layer read layer 0's colour) and `TextureHelperGPU` (`addons::texture_helper::TextureHelper`, held to three's helper run under node in six scenarios, `tools/texture_helper_reference.mjs`; RED with the slice stack's v unflipped). Its captions are DOM and its copy loop a `setInterval`, so it is graded on three's canvas with the timers held: three 9387 against its reference, the port 10186, 1281 against three's full frame and 0 against three's canvas (0 at any RGB difference). Upstream: oneilltomhq/three-rs main is still d908d34 and erkamyaman's e0fae43; #382 (the phong page's two-second assertion) is in the fork since aeeb956b, from erkamyaman's faa2628, and the graded t=0 frame does not read it. Rows: `BitonicSort` added Present, `TextureHelperGPU` and `RenderTarget3D` Absent to Partial; evidence on `RenderTarget`, `NodeFrame`, `LoopNode` and `Loop`.

Round forty-five (TRS45) ported `webgpu_compute_reduce` (three's page 43028 bytes; `Inspector.js` and its GUI left out), locally graded on its canvas alone. The page sums 262144 `u32`s six ways on the GPU: a log-step reduction over global memory (Reduce 0, eighteen passes), two workgroup-memory ones (Reduce 1 a/b/c and Reduce 2 a/b, after Richard Ansorge's CUDA book), two subgroup ones after betann's and b0nes164's kernels (Reduce 3 a/b, a row reduction through `subgroupAdd()` and a workgroup array of subgroup sums; Reduce 4, the buffer read as `uvec4`s and folded through a spine of `subgroupAdd()`s), and the deliberately racy baseline; each half-canvas shows the input buffer in one of four display modes, and the panel times each step with TRS41's compute timestamps. It needed `Loop( cond, … )` with a `bool` node, LoopNode's `isWhile` branch (`Node::While`, `tsl::loop_while`), a string `update` written after the index (`j <<= subgroupSizeLog`; TRS44's `tsl::loop_update` merged in, the round's own `loop_shift_update` dropped for it), one more blank line after a layout `Fn`'s code (`FunctionNode` stores `code + '\n'`; no other test's text moved), and `Renderer::limits()` for the page's `maxComputeWorkgroupSizeX`. `tests/nodes_compute_reduce_wgsl.rs` holds all eleven kernels and the four display nodes to three's WGSL (the page's own dump and `tools/dump-pages/compute_reduce_kernels.html`, which runs every kernel once by name), and `tests/renderer_compute_reduce.rs` runs every algorithm on fresh buffers on the GPU and checks the sum in element 0 (262144; 99999 for the baseline; Reduce 3 and 4 skipped without `wgpu::Features::SUBGROUP`) and Reduce 0's log2 ladder. Three misses its reference on the M2 Max by 1609 of 100000 and its frame carries the subgroup explanation panel over the canvas's lower half; the port is 34855 off three's full frame, all of it the panel, and 0 off three's canvas (0 at any RGB difference). The pollster lock moves to 1.0.3 (#363) in a lock commit of its own; wgpu 31 (#361, erkamyaman #5) is not taken: vulpine's GPUI engine adopts its `wgpu` 30.0.1 device into the renderer, so the fork cannot move alone (the round's receipt). Evidence moves on `LoopNode`, `Loop`, `workgroupArray` and `subgroupAdd`; no row's status changes.

Round forty-seven (TRS47) moved `LightProbeGrid`'s bake onto the GPU and ported the MaterialX loader and its page. **The bake** is three's: each probe's cube is projected to its nine L2 coefficients by a fragment pass into a 9 x n batch target (`HalfFloat`, where three's is `FloatType`: the port has no `rgba32float` colour attachment) and repacked by a second pass into the atlas, now a `RenderTarget3D` (`LightProbeGrid::render_target`); the CPU read-back and projection are gone (RED: `tests/addons_light_probe_grid_gpu.rs` failed on the CPU bake, whose atlas is no render target). `webgpu_lightprobes` and `webgpu_lightprobes_complex` still grade 0 and 0. **`MaterialXLoader`** (`src/addons/materialx_loader/`): a small XML reader, three's `getNode` caching and references, the compile registry and node library the loader's documents reach, and the `standard_surface`, `gltf_pbr`, `open_pbr_surface` and `displacement` mappings with three's log; every document of three's `examples/materialx/` translates as three's own loader translates it under node (`tests/materialx_loader.rs`, `tools/materialx_reference.mjs`). **`webgpu_loader_materialx`** (thirty-seven ShaderBalls; twelve documents from MaterialX's own examples, fetched at a pinned commit by `tools/fetch_materialx.sh`) first lost every ball in three's frame: `tools/dump-webgpu.mjs`' spy read three's reused pipeline descriptor after three reset it, which failed the async pipelines; the spy now reads it first, and every local page grades as before. Then the port was 1202 off three's reference on the two normal-mapped balls, whose tangent was zero: three's page gives `ShaderBall.glb` MikkTSpace tangents, and the port, with no MikkTSpace, gives it `BufferGeometry::compute_tangents` (three's `computeTangents()`, held to three's under node) with `w` negated as the page's call negates it. Now: three 0, the port 99 against the reference and 101 against three's own frame, one pixel over the limit, on the clear transmissive ball and the honey; the page stays `#[ignore]`d in the ignored table until the transmission gap is found. **The web gate** then failed both light-probe pages: wgpu 30's browser backend drops `depthSlice`, and Chrome refuses a 3D colour attachment without one, so the repack passes never ran. There a pass into a slice of a `RenderTarget3D` now draws into a 2D texture copied in from the slice and back out after it (`src/renderer/slices.rs`); native draws into the slice itself, and a test forces the route on Metal and holds every atlas slice to the direct bake. The round that moves to wgpu 31, which sets `depthSlice`, retires it. Upstream: oneilltomhq/three-rs main is still d908d34 and erkamyaman's e0fae43. Rows: `MaterialXLoader` Absent to Partial; evidence on `LightProbeGrid`, `RenderTarget3D`, `BufferGeometry` and `BufferGeometryUtils`.

Round forty-eight (TRS48) took the WebGL column from none passing to three. **WebGL's raster convention**: ANGLE's Metal back end draws a WebGL canvas upside down, so an edge that runs through a row of pixel centres covers the row on its other side from WebGPU's top-left rule; `webgl_loader_texture_hdr`'s 145 of 100000 (TRS46) were exactly its plane's top and bottom rows. `Renderer::set_webgl_raster( true )` draws the scene pass into the frame buffer target y-flipped (the vertex stage negates its clip-space y in a second shader module the program keeps beside the first, the front face flips, the viewport and scissor are mirrored) and the output pass reads the target at `( x, 1 - y )`, so the canvas reads upright and only the ties move (RED: `tests/renderer_webgl_raster.rs` with the setter a no-op, its band on WebGPU's rows; the page at the base renderer, 145). The hdr page is 0 of 100000 under it, 0 off three's WebGL frame by any RGB step. **PIZ in `EXRLoader`**: the range bitmap and reverse LUT, the canonical Huffman decoder with its run-length code, the 14- and 16-bit wavelet inverse and the scanline reorder, ported from three's `EXRLoader.js` (itself from OpenEXR, BSD-3-Clause, in THIRD_PARTY_NOTICES.md), and `HALF` channels read raw for half-float output (RED: `tests/exr_loader.rs` with `PIZ_COMPRESSION` in its list, the loader saying it is unsupported for `memorial.exr` and `piz_compressed.exr`; GREEN: all three of the checkout's EXR files, half and float, byte for byte against three's loader under node). `webgl_loader_texture_exr` reads `memorial.exr` that way and is 0 of 100000, 0 off three's frame by any RGB step. **`webgl_loader_texture_ultrahdr`**, a cheap page from the calibrated 36: a mirror torus knot under the UltraHDR sky, which `WebGLRenderer` draws through a cube (`WebGLCubeMaps`), as the port does: 27 of 100000 where three's own frame is 3, and 0 off three's frame at three's threshold. `webgl_loader_gltf_instancing` went from 968 to 584 under the flag and stays ignored: three's own `WebGPURenderer` on the same scene (`tools/dump-pages/gltf_instancing_webgpu.html`) misses the reference by 591 and three's WebGL frame by 509, and the port misses that WebGPU frame by 327, so most of what is left is how WebGL and WebGPU draw the normal-mapped, image-lit helmets, not the port; a pass needs WebGL's own mipmaps and image-based lighting, not WebGPU's. **`curlNoise.js`** (`examples/jsm/tsl/math/`, 107 lines: `permute`, `snoise`, `snoiseVec3`, `curlNoise`), the first piece of `webgpu_volume_fire`: each a layout `fn`, held statement by statement and in order to three's WGSL of a page of the port's own (`tools/dump-pages/curl_noise.html`, `tests/nodes_curl_noise_wgsl.rs`). The order matters: TSL makes `i.assign( mod( i, 289. ) )` the first statement of `snoise`, ahead of the values built from `i`, so three's `x0` is taken from the wrapped cell, and the port's is too. On the way, `inverseSqrt` was typed `f32` whatever its input; it is typed as its input now (`curlNoise`'s `norm` is a `vec4`). The volume-fire page itself (53800 bytes: a 100 x 100 x 200 fluid simulation in `Storage3DTexture`s over eight compute passes, raymarched with bloom and a blur) is not ported.

Round forty-nine (TRS49) closed `webgpu_loader_materialx`'s gap and took `webgpu_vxgi`'s three prerequisites. **The transmissive draw order**: three's `RenderList` keeps the transparent items whose material transmits, is `DoubleSide` and is not `forceSinglePass` in `transparentDoublePass`, and `_renderTransparents()` draws every one of them `BackSide` before the whole transparent list, those `FrontSide`; the port split each such item into its back and front draws in place. `viewportFrontSideTexture` is copied once per render, before the first front side that transmits, so in the split order every ball after the first sampled a copy without its own back side and came out lighter (the honey ball). Now the port draws three's order (`tests/renderer_transmission_double_pass.rs`: two glass balls that do not overlap, each held to its frame alone). **MikkTSpace**: `src/addons/mikktspace.rs` ports three's `libs/mikktspace.module.js` (zlib, Morten S. Mikkelsen, the notice kept) in `f32` as the module's `Math.fround` runs, and `compute_mikk_tspace_tangents` is `BufferGeometryUtils.computeMikkTSpaceTangents`; a sphere, a torus knot, a box and a hand-made mesh match three's under node bit for bit (`tests/addons_mikktspace.rs`, `tools/mikktspace_reference.mjs`), and the page takes them for `ShaderBall.glb` as three's does, in place of TRS47's `computeTangents`. The page against three's reference, its own frame and any RGB step (M2 Max, Metal): neither change 99 / 101 / 4740; MikkTSpace alone 98 / 101 / 2665; the draw order alone 1 / 1 / 3411; both **0 / 0 / 1226**, so it is graded (156 pages), out of the ignored table. **`webgpu_vxgi`'s prerequisites**: storage atomics were ported and get their own test (`tests/compute_atomic_or.rs`: `atomicOr` into shared words, `atomicLoad` and `countOneBits` over them); `builtinGIContext` is `PassNode::set_context_gi` (`getAO` is `ao.max( 1e-3 )`, `getGI` is `gi / ao`, an `IrradianceNode` in every lit, non-transparent material's lighting; `tests/gi_context.rs`); and a `Storage3DTexture` can have its mip chain (`Data3DTexture::set_generate_mipmaps`), a level of which a `storageTexture3D()` node binds alone with `set_mip_level`, keyed by texture, access and level as the page's `MipStorageTexture3DNode` is, so one kernel reads level n - 1 and writes level n (`tests/storage_texture_3d_mips.rs`, RED first: the calls did not exist). The page itself (`VXGIVolume`, `VXGISceneCollector`, `VXGIConeTracer`, `VXGINode`: 2762 lines) is the next work; three's own frame misses its reference by 709, so it is a local-column page. Upstream: oneilltomhq/three-rs main is still d908d34 and erkamyaman's e0fae43. Rows: `builtinGIContext` Absent to Present; evidence on `BufferGeometryUtils`, `BufferGeometry`, `MaterialXLoader`, `MeshPhysicalMaterial`, `MeshPhysicalNodeMaterial`, `Renderer`, `Storage3DTexture`, `StorageTexture3DNode` and `atomicOr`.

Round fifty (TRS50) gave the port a video decoder and took three's three video pages. **`three_rs::video`**: a small `VideoDecoder` trait (the video's size, duration and rate; a seek to the frame showing at a time; the next frame in presentation order) with AVFoundation's `AVAssetReader` behind it on macOS (VideoToolbox decodes), bound on `objc2`'s message sending, already in the lock through wgpu's Metal backend, and the CoreMedia and CoreVideo C entry points; elsewhere `video::open` returns `Error::Video`. AVFoundation reads MP4 and QuickTime, not Ogg Theora or WebM, so a page that offers those beside an `.mp4` is ported on its `.mp4`. A reorder buffer puts frames back in presentation order and applies the seek rule for any decoder. `Video` is the `<video>` element on the page clock, which three's injection and the port's pinned clock both hold; `VideoTexture` copies each new frame into the texture already uploaded (`Texture::set_data`), and `VideoFrameTexture::set_frame` takes one decoded frame at a time. `tests/video_decoder.rs` holds the decoder to ffmpeg on a clip of the fork's own (`tools/video_fixture.sh`: ffmpeg's `testsrc2`, H.264 High with two B-frames, BT.709 limited range): the planes of all 72 frames and of every seek equal ffmpeg's byte for byte, as H.264's bit-exact decoding promises, and the RGBA is BT.709 limited range of those planes within rounding (worst channel 3 of 255), with chroma upsampled bilinearly from samples on the even luma pixels, measured against the frame before the test was written (ffmpeg's own RGB differs from both by its own upsampling: mean 3.4, worst 162). Three's own frames of `webgpu_materials_video` and `webgpu_video_panorama` pass their references on the M2 Max (0 and 0; three's grader waits for the decoded frame, `_videosReady`), so both are graded against the reference rather than locally: `webgpu_materials_video` 0 of 100000 (on three's e2e exception list, "Video hangs the CI?"), and `webgpu_video_panorama` 40, decoded from the page's `pano.mp4` where Chrome plays its `pano.webm` (three's own frame from the `.mp4` alone is 134 off the reference, from the `.webm` 0). Chrome plays `sintel.mp4`, the port's file, for the trailer page (three's frame with only the `.mp4` offered is the same to the byte). `webgpu_video_frame` decodes the whole clip as fast as WebCodecs runs and removes its plane after the flush, so its graded frame is an emptied canvas: it stays N.A., and a new variant of the local column, `local_rung!( page, video_frame_held )`, takes three's frame with the decoder held at 3 s (`tools/dump-webgpu.mjs --video-frame-at 3`: later frames closed unseen, `flush()` never settles); three's held frame misses its black reference by 24386, the port's frame is 0 off it (21941 at any RGB difference: Chrome's colour conversion against AVFoundation's). The browser build has no decoder; `tools/web_gate.skip` lists the two graded pages. The fork's own scene `video_curved_screen` plays the fixture clip on the inside of a cylinder's arc. `VideoTexture` and `VideoFrameTexture` move from N.A. to Partial (textures 9 / 5 / 1 / 3; total Partial 147, N.A. 124, 74% of applicable).

Round fifty-three (TRS53) took the CPU out of the video upload. The decoder asks AVFoundation for IOSurface-backed, Metal-compatible pixel buffers and keeps each frame's buffer (`VideoFrame::surface`, a `VideoSurface`) when asked to (`VideoDecoder::keep_surfaces`, false by default, so the copy path TRS50 built is unchanged and stays the fallback behind the same trait). `VideoSurface::textures` makes Metal textures over the buffer's memory with a `CVMetalTextureCache` (luma `r8unorm` and chroma `rg8unorm` for the planes, `bgra8unorm` for RGBA) and hands them to wgpu through its Metal hal (`texture_from_raw`, `create_texture_from_hal`; the hal texture's drop callback releases the `CVMetalTexture` and the buffer); no crate is added, since objc2's `Retained` and `msg_send!` infer the hal's Metal types. `Texture::set_surface` takes such a frame, and the renderer puts it into the texture it already has with one GPU pass (`textureLoad` at the row `flipY` puts there, RGBA order, alpha 1), counted as `info.build.textures_shared`; a device that cannot share the buffer gets the surface's bytes uploaded as before. `VideoTexture` asks its element for surfaces, so `webgpu_materials_video`, `webgpu_video_panorama` and `video_curved_screen` take the new path. `tests/video_zero_copy.rs` holds the two paths to each other with no tolerance: all 72 frames of the fixture, the planes and the BGRA read back from the GPU equal the copy path's Y, U, V and RGBA bytes, and through the renderer a texture fed surfaces holds the texels a texture fed bytes holds, frame after frame. On the M2 Max a 1080p frame's way into the texture (medians of 120 frames of a 1080p `testsrc2`, the draw subtracted) went from 3.29 ms (1.63 copying out, 1.66 flipping and uploading) to 0.11 ms. The grades do not move: `webgpu_materials_video` 0 and `webgpu_video_panorama` 40 against the reference, `webgpu_video_frame` (a `VideoFrameTexture` fed by hand, still the copy path) 0 off three's held frame.

Round fifty-four (TRS54) took the divergence TRS49 recorded for a Lambert material with no light and no GI context, and found it the other way round. Three's own dump and frame of `tools/dump-pages/lit_materials_unlit.html` (five quads under no light and no environment: a white Lambert, a grey Phong with a 0x202020 emissive, a white Toon and two white Standards, the second transparent; the grader's three, 5f610f5, on the M2 Max) draw every one of them black plus its emissive (0, 32, 0, 0, 0): `NodeMaterial.setupOutgoingLight()` is `( this.lights === true ) ? vec3( 0 ) : diffuseColor.rgb`, and `setupLighting()` keeps it when it builds no lighting chain. The port's Lambert was already black (an empty `PhongLightingModel` chain, not three's program), and its Standard was white (the diffuse colour). Both flows now take `setupOutgoingLight()` when no chain is built, and the Phong family builds its chain under three's own condition (a light, a custom lights node, or an environment, light map, AO node or GI context); `tests/materials_no_lights.rs` holds the five fragments to three's dump and the frame to three's (RED first: the Lambert, Phong, Toon and both Standard programs, and the Standard's pixels), and `tests/gi_context.rs` now asserts three's black for its unlit quads. No row moves. The round also took TRS48's instancing follow-up, whether `WebGLRenderer`'s PMREM is its own path. By source it is not: at 5f610f5 `src/extras/PMREMGenerator.js` and `src/renderers/common/extras/PMREMGenerator.js` are the same generator (the cube a quarter of the image width rounded down to a power of two, GGX VNDF at 256 samples with the same lod bias for the sharp levels, the GGX integration for the rough ones; WebGL only sets each mip's viewport itself), and both lookups take `roughnessToMip = maxLod * r * ( 2 - r )` (`envmap_common_pars_fragment` and `PMREMUtils.js`). By frame it is not either: `tools/dump-pages/webgl_pmrem_roughness.html` and `pmrem_roughness_webgpu.html` draw the instancing page's environment (`royal_esplanade_2k.hdr.jpg`, UltraHDR, environment only) on six white metals at roughness 0 to 1 and a rough white dielectric, untone-mapped, once by each renderer (the grader's three on the M2 Max, Chrome, ANGLE Metal for WebGL), and inside the spheres the two frames differ by more than 2 RGB steps on 16 of 43742 pixels (9, 5 and 2 on the three sharpest metals, the largest step 6 on the mirror; mean absolute difference 0.001 to 0.033 per channel; `node tools/pmrem_ladder_compare.mjs`, which masks the background, since `WebGPURenderer` leaves its canvas transparent over the page's white body where WebGL clears black). So the 509 between three's two frames of `webgl_loader_gltf_instancing` is not the image-lit path; what is left on its helmets is the normal maps, the helmets' own texture mips and antialiasing (`antialias: true` on that page, none on this one), next to be split the same way. The row does not move.

Round fifty-six (TRS56) closed the lesson rounds 13, 21, 27 and 29 each learned again: a write to `Object3D.rotation`'s fields never reached the quaternion `updateMatrix()` composes from, so `rotation.set()`, `rotation.y = …` or `rotation.copy()` did not turn the object, and every ported page that wrote the field had to go through `set_rotation()` (vulpine's expression-stream morph box drew unturned for the same reason). Three keeps the two in step through `Euler` and `Quaternion` `onChange` callbacks at the write; the port's fields are plain, so `Object3D` now remembers both as they stood at the last sync and `sync_rotation_and_quaternion()` runs the callbacks late, at `updateMatrix()`, `updateMatrixWorld()` (also with `matrixAutoUpdate` off) and the start of every method that reads either field: the quaternion set from a written Euler, the Euler from a written quaternion (a camera's `lookAt()` wrote only the quaternion), the quaternion winning when both were written since. `tests/core_object3d_rotation_sync.rs` runs ten scripts (`set`, the three fields, `+=` over three frames, `copy` with a new order, an order change, `quaternion.set().normalize()`, `setFromAxisAngle` over a written Euler, `lookAt`, `rotateY` and `translateZ` after a field write) on root > parent > child with the parent turned by a field write of its own, against three's own `Object3D` under node (`tools/object3d_rotation_reference.mjs`), world matrix, quaternion and Euler to 1e-9: RED on trunk (28 mismatches), GREEN after. No graded page moved: all 158 headline grades, the local column's 42 and the WebGL column's 4 are the same numbers as before (every page already went through `set_rotation()`). No row moves; evidence on `Object3D`.

Round fifty-eight (TRS58) took `webgl_loader_gltf_instancing` off the ignore list: 3 of 100000 (584 at TRS48), 1 off three's WebGL frame. TRS54 had ruled out the PMREM; this round split the rest by factor with a dump page drawn by both of three's renderers and the port (`tools/dump-pages/webgl_instancing_factors.html` and `instancing_factors_webgpu.html`, one factor per served name: `noaa`, `nomip`, `nonormal`, `nomaps`, `single`; `tools/instancing_factor_compare.mjs`, three's grade at 400 x 250 and the pixels more than 2 steps apart at full size). Two causes, one in each half of the gap. **Three's own 509 was antialias.** Three's two frames are 509 apart with it and 2 without (838 with no mip chains, 520 with no normal maps, 479 with no maps; 1 and 2 with those and no antialias): `WebGLRenderer`, with its default `outputBufferType` (`UnsignedByteType`), tone maps and encodes each fragment in its own program into the canvas's multisampled 8-bit buffer, so an edge pixel averages tone-mapped samples, where `WebGPURenderer` resolves its HalfFloat target's linear samples and tone maps the average; on an edge between an HDR surface and a dark one the two differ by up to 242 steps (`tools/dump-pages/webgl_msaa_tone_mapped_edges.html`). `Renderer::set_webgl_output( true )` draws as `WebGLRenderer` does: an `RGBA8` frame buffer target with the renderer's samples, every material ending in `renderOutput()`, the clear colour encoded and not tone mapped, and an output pass that only copies (RED: `tests/renderer_webgl_output.rs`, four HDR quads under ACES, 1501 of 100000 off three's WebGL frame; GREEN 0, and 0 off its WebGPU frame without the flag). The four `webgl_*` pages set it; `webgl_loader_texture_ultrahdr` went from 27 to 6. **The port's own part was the normal maps.** With them removed the port was 2 off three's WebGL frame; with them, 228 with antialias off. Two things, found one behind the other. Under `set_webgl_raster` the scene pass is drawn upside down, so its `dpdy` already runs up the canvas and `WGSLNodeBuilder`'s `- dpdy` for `dFdy()` turned the derivative tangent frame over; the flipped pass now draws through a second fragment module without the sign (`flip_fragment_dpdy`), as ANGLE corrects `dFdy` on the canvas it flips (RED: `tests/renderer_webgl_derivatives.rs`, three quads with a tilted normal map, 85522 off three's frame; GREEN 0, drawn either way). That left the helmets 319 off, the same with the flag or without it, and 1 off with their `normalScale.y` flipped back; one helmet loaded uninstanced (`single`) was 0 off. Three's `GLTFMeshGpuInstancing.createNodeMesh` runs the `InstancedMesh` through `assignFinalMaterial` a second time, which clones the material again under the first clone's uuid and, for a geometry with no tangents, flips `normalScale.y` back: three's instanced helmets draw with `( 1, 1 )`, the plain one with `( 1, -1 )`. The port flipped once; now the instanced mesh takes the flip again (RED: `tests/gltf_normal_scale.rs`, both DamagedHelmet files against three's loader under node, `tools/gltf_normal_scale_reference.mjs`). The helmets' JPEG textures were not it: the port's decoder (zune-jpeg) and libjpeg-turbo's differ by at most 4 steps on the normal map, 807 of its 12.6 million channels by more than 2. No row moves; `UltraHDRLoader`'s and `GLTFLoader`'s evidence cells name the round.

Round sixty (TRS60) added a host seam beside `present()`: `Renderer::canvas_view()` hands out a view of the finished canvas, so a host that draws the frame through a pass of its own (vulpine's terminal look over a page) samples the canvas in place rather than having `present()` blit it into a texture of the host's first, a copy TRS57 measured at 0.107 ms median (0.364 ms p95) a frame at 400 x 250 on the M2 Max. The view is the canvas itself: single-sampled (the resolved colour under `antialias`), at the drawing buffer's size, in `canvas_format()`, `None` before the first frame; `present()` takes its view through it. `tests/renderer_canvas_view.rs` samples the view with a `textureLoad` pass of its own and holds it to `read_canvas_pixels()` byte for byte, at two sizes and under `antialias` (RED: no such method). Not part of the three.js port; no graded page, row or column moves.

Round sixty-one (TRS61) ported upstream PR #388 (Kay0k1, MIT; fixes upstream #328), re-derived on trunk: Basic's environment map now reflects about `negateOnBackSide( normalViewGeometry )`, the normal three's `MeshBasicNodeMaterial.setupNormal()` returns, instead of the material normal, so a normal or bump map, their scales, `normal_node` and `flat_shading` no longer move a Basic mirror's reflection; Basic's field table drops them. The WGSL test is the PR's (`materials::fields::basic_env_map_uses_the_geometry_normal`, against three's dump of the PR's page `tools/dump-pages/basic_env_normal.html` at 5f610f5); `tests/renderer_basic_env_normal.rs` is ours and draws it, front and back, holding a normal-mapped mirror to the unmapped one pixel for pixel (RED at 8f62a45d). The pages crate gains the fork's own scene `basic_env_glass`, glass reflecting a room. The row stays Partial (Phong and Lambert's env map is still loud); no graded page changes, since none of them sets a normal field on a Basic material with an env map.

Round sixty-two (TRS62) ported upstream PR #389 (Kay0k1, MIT; fixes upstream #329). The fork already drew every transmissive `DoubleSide` back face before the transparent list's front faces (TRS49), so no pixel moves: what lands is the PR's structure, `RenderItem`'s double-pass mark taken from the item's own material (per geometry group) at projection time and `RenderList::transparent_calls()` in place of a per-frame scan, and its tests: `tests/transmission_frames.rs` (six glass spheres against products of their colours; three's dump of `tools/dump-pages/transmission_double_pass.html` passes the same check), the pass order and draw counts in `tests/renderer_render_hooks.rs`, and `render_list::tests::transmissive_double_pass_is_per_material_group`. `tests/transmission_panes.rs` is ours: two overlapping panes, the far one turned, its back face seen through the near one, transparent and not. These new tests pass at 068b7167 as well (the order was TRS49's). The pages crate gains the fork's own scene `glass_panes_overlap`. No row moves; `docs/nodes.md` §96.3 no longer says the double pass is missing.

Round sixty-three (TRS63) ported upstream PR #390 (Kay0k1, MIT; fixes upstream #327). The fork had `PassOptions.samples` since TRS24 without three's rounding, and a depth texture shared between targets took the multisample flag of whichever synced last. What lands: `WebGPUUtils.getSampleCount()`'s rounding, a `DepthTexture`'s producer (`depthTexture.renderTarget`) so only the owning target moves its flag, a named refusal for a pass rendering into another pass's depth at a different count, the SSAA accumulator pinned at `samples: 0`, and `webgpu_postprocessing_ao`'s SSAO mode (`--ssao`, the scene pass at 4x) and `aoOnly` view (`--ao-only`), with the PR's tests (`renderer_mrt`'s `pass_samples_override_the_renderer`, `tests/ao_modes_frames.rs`, unit tests in `pass.rs` and `ssaa_pass.rs`). The default GTAO frame is unchanged; the SSAO mode stays ungraded. The pages crate gains the fork's own scene `msaa_pass_panels`. Rows: `SSAONode.js` and `SSAOPass` now name the wired SSAO mode; no status moves.

Round sixty-four (TRS64) ported `Line2NodeMaterial`'s dashes (`_useDash`) from three r187 and `LineSegments2.computeLineDistances()` with them; no upstream three-rs PR covers either. `dashed` with `dash_size`, `gap_size`, `dash_scale` (three's `scale`) and `dash_offset`, or a node for each, cuts a `Line2`, `LineSegments2` or `Wireframe` into dashes in screen space and in world units, the caps dropped as three drops them; `materialLineDashOffset` is the literal `0.0` for a material built at `dashOffset = 0`, as `MaterialNode` makes it. `tests/nodes_line2_dashes.rs` holds the WGSL against three's dump of `tools/dump-pages/line2_dashes.html` (screen space, an offset of 0.25, world units), and `tests/line2_dashes_frames.rs` judges the page's cuts pixel by pixel on the port's frame and, by the same rule, on three's (0 misjudged on both). The pages crate gains the fork's own scene `dashed_fat_lines`. Rows: `Line2NodeMaterial` and `LineSegments2` move Partial to Present; `dashSize`, `gapSize`, `materialLineScale`, `materialLineDashSize`, `materialLineGapSize` and `materialLineDashOffset` move Absent to Present. `LineDashedNodeMaterial` stays Absent.

Round sixty-five (TRS65) ported `LineDashedNodeMaterial` (its `setupVariants`) and `Line.computeLineDistances()` / `LineSegments.computeLineDistances()` from three r187; no upstream three-rs PR covers either. `MeshBasicNodeMaterial::line_dashed` builds the kind `MaterialKind::LineDashed`, whose unlit flow assigns `dashSize` and `gapSize`, carries `attribute('lineDistance') * scale` in a varying, adds the offset and discards where `mod( distance, dashSize + gapSize ) > dashSize`; the offset is the literal `0.0` for a material built at `dashOffset = 0`, as `MaterialNode` makes it. `compute_line_distances` writes the cumulative distance along a strip, or along each pair of a `LineSegments` carrying on from the last end, into a one-component `lineDistance` attribute, and leaves indexed geometry alone with three's warning. `tests/nodes_line_dashed.rs` holds the WGSL against three's dump of `tools/dump-pages/line_dashed.html` (a strip at zero offset, segments with an offset of 0.15 and a scale of 2, a ring) and the distances; `tests/line_dashed_frames.rs` judges the page's cuts pixel by pixel on the port's frame and, by the same rule, on three's. The pages crate gains the fork's own scene `hairline_dashes` (HUD rings, brackets, a wireframe and a floor grid in one-pixel dashes, the offsets marching without a rebuild). Rows: `LineDashedMaterial` and `LineDashedNodeMaterial` move Absent to Present; `Line` and `LineSegments` gain `computeLineDistances`.
