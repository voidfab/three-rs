# Calibration: three's WebGL frames on Metal

A `webgl_*` page has no WebGPU version, so three's reference screenshot was
taken from its WebGL renderer. Before a port of such a page is graded, three's
own WebGL frame is drawn on the grading machine and compared with that
reference by three's own `compare()` (threshold 0.1, limit 0.1%: a page fails
at 100 of 100000 pixels of the 400x250 downscale). A page is graded only where
three's frame passes; the grader is the same one every WebGPU page is graded by,
and a calibration row never loosens it (`docs/grader.md`, "WebGL pages graded on
Metal").

- Machine: Apple M2 Max (macOS), the Metal grading machine.
- Browser: Chrome/153.0.8010.36 through puppeteer, three's e2e page set-up
  (`test/e2e/deterministic-injection.js`, `test/e2e/clean-page.js`).
- WebGL context: `ANGLE (Apple, ANGLE Metal Renderer: Apple M2 Max, Unspecified Version)` for every page (WebGL 2,
  recorded by `tools/dump-webgpu.mjs --webgl`; a SwiftShader or llvmpipe
  context is refused).
- three.js at `5f610f516730eb11e0166d9fc21dfc34538dcdeb` (clean), the revision every other row is graded
  against.
- Command: `node tools/metal-parity.mjs --webgl --calibrate <pages>`
  (TRS46, 2026-12-18, host mbp2023-hermes).

36 of the 47 `webgl_loader_*` pages pass, 10 fail and 1 reports errors.
A failing page is not graded on this machine until three's own frame passes.

| page | three's WebGL frame vs its reference | how three's frame was drawn |
| --- | --- | --- |
| `webgl_loader_3dm` | 714 of 100000 (fails) | in its animation loop, on the settled frame |
| `webgl_loader_3ds` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_3dtiles` | none: the page reported errors | its CloudsMaterial shader did not compile on ANGLE Metal, and a 3D Tiles request was refused (403) |
| `webgl_loader_3mf` | 0 of 100000 (passes) | after the five-second render timeout (the page draws on load and then only on input) |
| `webgl_loader_3mf_materials` | 0 of 100000 (passes) | after the five-second render timeout (the page draws on load and then only on input) |
| `webgl_loader_amf` | 0 of 100000 (passes) | after the five-second render timeout (the page draws on load and then only on input) |
| `webgl_loader_bvh` | 10 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_collada` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_collada_kinematics` | 304 of 100000 (fails) | in its animation loop, on the settled frame |
| `webgl_loader_collada_skinning` | 89 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_draco` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_fbx` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_fbx_nurbs` | 2 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_gcode` | 390 of 100000 (fails) | after the five-second render timeout (the page draws on load and then only on input) |
| `webgl_loader_gltf_animation_pointer` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_gltf_avif` | 25 of 100000 (passes) | after the five-second render timeout (the page draws on load and then only on input) |
| `webgl_loader_gltf_instancing` | 0 of 100000 (passes) | after the five-second render timeout (the page draws on load and then only on input) |
| `webgl_loader_gltf_progressive_lod` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_gltf_variants` | 1 of 100000 (passes) | after the five-second render timeout (the page draws on load and then only on input) |
| `webgl_loader_ifc` | 210 of 100000 (fails) | after the five-second render timeout (the page draws on load and then only on input) |
| `webgl_loader_imagebitmap` | 22 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_kmz` | 0 of 100000 (passes) | after the five-second render timeout (the page draws on load and then only on input) |
| `webgl_loader_ldraw` | 218 of 100000 (fails) | in its animation loop, on the settled frame |
| `webgl_loader_md2` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_md2_control` | 6 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_mdd` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_nrrd` | 177 of 100000 (fails) | in its animation loop, on the settled frame |
| `webgl_loader_obj` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_pcd` | 671 of 100000 (fails) | after the five-second render timeout (the page draws on load and then only on input) |
| `webgl_loader_pdb` | 353 of 100000 (fails) | in its animation loop, on the settled frame |
| `webgl_loader_ply` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_stl` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_svg` | 1 of 100000 (passes) | after the five-second render timeout (the page draws on load and then only on input) |
| `webgl_loader_texture_dds` | 6 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_texture_exr` | 0 of 100000 (passes) | after the five-second render timeout (the page draws on load and then only on input) |
| `webgl_loader_texture_hdr` | 0 of 100000 (passes) | after the five-second render timeout (the page draws on load and then only on input) |
| `webgl_loader_texture_ktx` | 36465 of 100000 (fails) | in its animation loop, on the settled frame |
| `webgl_loader_texture_lottie` | 2 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_texture_pvrtc` | 33767 of 100000 (fails) | in its animation loop, on the settled frame |
| `webgl_loader_texture_tga` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_texture_tiff` | 0 of 100000 (passes) | after the five-second render timeout (the page draws on load and then only on input) |
| `webgl_loader_texture_ultrahdr` | 3 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_ttf` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_usdz` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_vox` | 0 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_vrml` | 1 of 100000 (passes) | in its animation loop, on the settled frame |
| `webgl_loader_xyz` | 16 of 100000 (passes) | in its animation loop, on the settled frame |
