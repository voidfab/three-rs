# Rung 0 on Metal — grader calibration (2026-12-11)

Machine: macOS, Apple M2 Max, headless Chrome (puppeteer's chrome-headless-shell)
through Dawn on Metal, node 26.3. three.js @ 5f610f5 (r187), `npm ci` clean.
The port renders through wgpu 30.0.1 on Metal (`three_rs::BACKENDS` is
`METAL` on macOS).

`grader-flags-metal.patch` against `test/e2e/puppeteer.js`: drop
`--enable-features=Vulkan` and `--disable-vulkan-surface` (Vulkan does not
exist here), pass the caller's environment through, log one
`TRS-COUNT <page> <different pixels> <pixels>` line per page and keep every
page's `-actual.jpg`. `image.js`, the threshold (0.1) and the limit (0.1%,
100 of 100000) are untouched.

## three's own frames on Metal

`node test/e2e/puppeteer.js --webgpu` over all 231 `webgpu_*` pages, by
name, so the pages on three's own exception list ran too: **166 pass, 65
fail** their own reference. The failing 65, with three's own count of
different pixels out of 100000:

| page | three on Metal |
|---|---|
| `webgpu_camera` | 1412 |
| `webgpu_camera_logarithmicdepthbuffer` | 1461 |
| `webgpu_centroid_sampling` | 422 |
| `webgpu_compute_audio` | 2533 |
| `webgpu_compute_birds` | 508 |
| `webgpu_compute_cloth` | 60478 |
| `webgpu_compute_particles` | 464 |
| `webgpu_compute_particles_fluid` | 34617 |
| `webgpu_compute_rasterizer_ibl` | 801 |
| `webgpu_compute_reduce` | 1609 |
| `webgpu_compute_sort_bitonic` | 15774 |
| `webgpu_compute_texture_pingpong` | 10693 |
| `webgpu_custom_fog` | 202 |
| `webgpu_generator_city` | 74268 |
| `webgpu_hdr` | 1089 |
| `webgpu_instance_path` | 308 |
| `webgpu_instancing_morph` | 2350 |
| `webgpu_layers` | 190 |
| `webgpu_lightprobes_sponza` | 31034 |
| `webgpu_lights_custom` | 416 |
| `webgpu_lights_pointlights` | 208 |
| `webgpu_lights_projector` | 106 |
| `webgpu_lights_rectarealight` | 129 |
| `webgpu_lines_fat_raycasting` | 240 |
| `webgpu_loader_texture_ktx2` | 651 |
| `webgpu_materials_alphahash` | 3613 |
| `webgpu_materials_arrays` | 245 |
| `webgpu_materials_envmaps_bpcem` | 2698 |
| `webgpu_materials_matcap` | 126 |
| `webgpu_materials_texture_html` | 20794 |
| `webgpu_materials_texture_manualmipmap` | 115 |
| `webgpu_materialx_noise` | 154 |
| `webgpu_multisampled_renderbuffers` | 5340 |
| `webgpu_postprocessing` | 1031 |
| `webgpu_postprocessing_afterimage` | 523 |
| `webgpu_postprocessing_dof` | 17080 |
| `webgpu_postprocessing_pixel` | 222 |
| `webgpu_postprocessing_retro` | 1481 |
| `webgpu_postprocessing_smaa` | 258 |
| `webgpu_postprocessing_ssgi` | 21314 |
| `webgpu_postprocessing_ssgi_ballpool` | 80048 |
| `webgpu_postprocessing_ssr_denoise` | 2622 |
| `webgpu_postprocessing_traa` | 4222 |
| `webgpu_refraction` | 253 |
| `webgpu_rendertarget_2d-array_3d` | 487 |
| `webgpu_reversed_depth_buffer` | 2097 |
| `webgpu_shadertoy` | 5833 |
| `webgpu_shadowmap_progressive` | 46251 |
| `webgpu_skinning_instancing_individual` | 177 |
| `webgpu_storage_buffer` | 24027 |
| `webgpu_textures_anisotropy` | 9243 |
| `webgpu_tsl_compute_attractors_particles` | 2093 |
| `webgpu_tsl_editor` | 19081 |
| `webgpu_tsl_graph` | 17455 |
| `webgpu_tsl_transpiler` | 16920 |
| `webgpu_tsl_vfx_linkedparticles` | 25246 |
| `webgpu_upscaling_fsr1` | 722 |
| `webgpu_upscaling_taau` | 563 |
| `webgpu_volume_fire` | 22043 |
| `webgpu_volume_lighting` | 460 |
| `webgpu_volume_lighting_rectarea` | 908 |
| `webgpu_volume_lighting_traa` | 1184 |
| `webgpu_vxgi` | 709 |
| `webgpu_vxgi_sponza` | 13560 |
| `webgpu_xr_cubes` | 1065 |

## What that means for the port

- Of the README's 100 graded pages, 97 pass on Metal. The other three are
  pages where three's own frame fails by the same count as the port's:
  `webgpu_layers` 190 (the port 190), `webgpu_lines_fat_raycasting` 240
  (240), `webgpu_materials_texture_manualmipmap` 115 (115). Their tests are
  `#[ignore]`d on macOS only; they stay graded on Vulkan.
- The 15 pages already `#[ignore]`d (`docs/parity.md`) fail on Metal too,
  and the port scores within 3 pixels of three on every one of them
  (`webgpu_camera` 1412 and 1412, `webgpu_refraction` 256 and 253,
  `webgpu_upscaling_fsr1` 719 and 722, the other twelve identical).
- Of the seven pages on three's exception list that the port had ported
  but never graded: `webgpu_postprocessing_dof` (three 17080: the runner's
  "Black screen"; the port 0) and `webgpu_water` (three 6; the port 5) pass
  and are graded on Metal. `webgpu_postprocessing_ao` (three 29; the port
  152) and `webgpu_postprocessing_sss` (three 18; the port 246) are port
  gaps: three passes and the port does not. `webgpu_postprocessing_ssgi`
  (three 21314; the port 21053), `webgpu_postprocessing_ssr_denoise` (2622;
  2716) and `webgpu_postprocessing_traa` (4222; 3664) cannot grade here:
  three fails its own reference.
