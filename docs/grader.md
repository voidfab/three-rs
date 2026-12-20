# The grader

Every graded example is judged by three.js' own end-to-end image test,
`test/e2e/` in the three.js checkout (`puppeteer.js`, `image.js`,
`deterministic-injection.js`), against three's reference screenshots in
`examples/screenshots/<example>.jpg`. `tests/e2e/main.rs` renders the port's
frame and hands it to three's comparator. These are the facts it must
reproduce exactly, because three's screenshots were taken under them:

- **Viewport 800x500.** The screenshot is downscaled by half to 400x250 with
  `image.js`'s `scale()`, a box filter. The harness runs that function under
  node rather than porting it.
- **One frame.** `performance.now()` and `Date.now()` return 0 and
  `requestAnimationFrame` fires once, so an example is graded at time zero.
- **`Math.random`** is `x = Math.sin( seed ++ ) * 10000; return x - Math.floor( x )`,
  with `seed` starting at `Math.PI / 4`. `three_rs::testing::DeterministicRandom`
  replicates it bit for bit in f64, and every example that calls
  `Math.random` uses it.
- **`window.TESTING = true`.** A few examples branch on it; their ports take
  the testing branch.
- **Pass** requires fewer than 0.1% of pixels to differ. At 400 × 250,
  99 pixels pass and 100 fail. Three's `Image.compare` counts a pixel
  when its squared RGB distance divided by `3 × 255²` exceeds `0.1²`.
  `three_rs::testing::compare` runs that code unchanged under Node.
  For a failing frame on Apple Silicon, [compare both renderers on the same device](metal.md).

## Calibration

Three's stock e2e runner rendered black on the development machine, so
before any port was graded, three's *own* frames were run through the
unmodified grader on the same Intel Iris Xe the port is graded on
(`rung0/RUNG0.md`). `rung0/grader-flags.patch` is what made that possible: the stock
runner forces lavapipe and passes `--disable-vulkan-surface`, and the patch
drops both for `--use-angle=vulkan`. It is only needed to run three's own
suite, not the port's. Examples where three itself
fails its own screenshot on this hardware, such as `webgpu_camera` (0.9% of
pixels on point and line coverage), are not graded: no port could pass them
honestly.

## Calibration on Metal

The same calibration was repeated on an Apple M2 Max, Metal
(`rung0/METAL.md`, `rung0/grader-flags-metal.patch`): three's own frames
through the unmodified grader, every one of the 231 `webgpu_*` pages. 65 of
them fail their own reference there. A page is graded on a machine only
where three's own frame passes its reference on that machine, so:

- `webgpu_layers`, `webgpu_lines_fat_raycasting` and
  `webgpu_materials_texture_manualmipmap` are `#[ignore]`d on macOS (three
  190, 240 and 115; the port the same counts) and graded on Vulkan;
- `webgpu_postprocessing_dof` and `webgpu_water`, on three's exception list,
  are graded on Metal (the port 0 and 5 of 100000) and `#[ignore]`d
  elsewhere, through `exception_list_rung!`;
- `webgpu_postprocessing_ao` and `webgpu_postprocessing_sss` are graded on
  Metal too (TRS2): the port scores 29 and 18, three's own counts. In round
  one they scored 152 and 246, single pixels over fine geometry, because the
  port's first frame was not three's. Three's `renderer.init()` runs the
  animation's `update()` once, so the frame its grader captures is frame 2,
  the id GTAO's temporal rotation and SSS's ray jitter read; and TRAA's
  jitter hooks are pushed while the render pipeline's quad builds, after
  that render has walked its (still empty) before-hooks, so the first frame
  is drawn unjittered while its after-hook still advances the jitter index
  (`tests/nodes_frame.rs`, `tests/renderer_pipeline_hooks.rs`);
- the TRS2 pages `webgpu_tonemapping`, `webgpu_morphtargets_face`,
  `webgpu_parallax_uv`, `webgpu_backdrop_area`, `webgpu_volume_cloud` and
  `webgpu_mrt_mask` are graded on Metal and not yet run on Vulkan
  (`metal_rung!`);
- the TRS3 pages `webgpu_materials_displacementmap`,
  `webgpu_reflection_roughness`, `webgpu_loader_gltf_dispersion` and
  `webgpu_cubemap_dynamic` are graded on Metal (0 of 100000 each, three's own
  counts there 0) and not yet run on Vulkan (`metal_rung!`);
- the TRS4 pages `webgpu_caustics` and `webgpu_textures_2d-array` (0 of
  100000 each, three's own counts there 0) and `webgpu_skinning_instancing`
  (29; three's own 29) are graded on Metal and not yet run on Vulkan
  (`metal_rung!`; `webgpu_textures_2d-array` spells its hyphen in an explicit
  test);
- the TRS5 pages `webgpu_custom_fog_scattering` and
  `webgpu_compute_texture_3d` (0 of 100000 each, three's own counts there 0),
  `webgpu_sandbox` (51; three's own 51) and `webgpu_cubemap_adjustments` (32;
  three's own 32) are graded on Metal and not yet run on Vulkan
  (`metal_rung!`);
- the TRS6 pages `webgpu_materials_envmaps_groundprojected` (0 of 100000;
  three's own 3) and `webgpu_lights_spotlight` (1; three's own 1) are graded
  on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS7 pages `webgpu_particles_soft` (0 of 100000; three's own 0),
  `webgpu_lensflares` (15; three's own 15) and `webgpu_materials_lightmap`
  (0 since TRS9 drew it with the page's MSAA, 54 before; three's own 0)
  are graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS8 pages `webgpu_lines_fat_wireframe` (58 of 100000; three's own
  58) and `webgpu_lights_ies_spotlight` (0; three's own 0) are
  graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS9 page `webgpu_materials_sss` (31 of 100000; three's own 31)
  is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS10 pages `webgpu_animation_retargeting_readyplayer` (5 of
  100000; three's own 5) and `webgpu_compute_geometry` (0; three's own
  0) are graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS11 page `webgpu_reflection_blurred` (99 of 100000 since TRS26's
  d8c1069, 97 before it; three's own 99) is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS12 page `webgpu_lightprobes` (0 of 100000; three's own
  0) is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS13 page `webgpu_shadow_contact` (3 of 100000; three's own frame
  passes) is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS14 page `webgpu_lights_sunlight` (0 of 100000; three's own
  frame passes) is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS16 page `webgpu_generator_building` (0 of 100000; not on three's
  e2e exception list, where its sibling `webgpu_generator_city` is) is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS15 page `webgpu_shadowmap_csm` (0 of 100000; three's own
  frame passes) is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS17 page `webgpu_lights_clustered` (76 of 100000; not on three's
  e2e exception list) is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS18 page `webgpu_lights_dynamic` (0 of 100000; not on three's
  e2e exception list) is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS19 page `webgpu_shadowmap_array` (0 of 100000; not on three's
  e2e exception list) is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS20 page `webgpu_backdrop_water` (4 of 100000; not on three's
  e2e exception list) is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS22 page `webgpu_animation_retargeting` (12 of 100000; not on
  three's e2e exception list) is graded on Metal and not yet run on Vulkan
  (`metal_rung!`);
- the TRS24 page `webgpu_volume_caustics` (64 of 100000, 54 until TRS26's
  d8c1069; not on three's
  e2e exception list) is graded on Metal and not yet run on Vulkan
  (`metal_rung!`);
- the TRS25 page `webgpu_compute_particles_snow` (6 of 100000; three's own
  frame 6) is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS26 page `webgpu_gaussian_splat` (0 of 100000; not on three's
  e2e exception list) is graded on Metal and not yet run on Vulkan
  (`metal_rung!`);
- the TRS28 pages `webgpu_postprocessing_fog` and
  `webgpu_lightprobes_complex` (0 and 0 of 100000; not on three's e2e
  exception list) are graded on Metal and not yet run on Vulkan
  (`metal_rung!`);
- the TRS27 page `webgpu_compute_particles_rain` (8 of 100000; three's own
  frame 8) is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS27 page `webgpu_materials_retroreflection` (0 of 100000; three's
  own frame 0) is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS29 page `webgpu_compute_water` (0 of 100000; not on three's e2e
  exception list) is graded on Metal and not yet run on Vulkan
  (`metal_rung!`);
- the TRS30 page `webgpu_reflection` (0 of 100000; three's own frame 0)
  is graded on Metal and not yet run on Vulkan (`metal_rung!`);
- the TRS21 pages `webgpu_tsl_procedural_terrain` and `webgpu_geometry_loft`
  (0 and 0 of 100000; not on three's e2e exception list) are graded on Metal
  and not yet run on Vulkan (`metal_rung!`);
- the TRS23 page `webgpu_tsl_wood` (45 of 100000; three's own frame 45,
  not on its e2e exception list) is graded on Metal and not yet run on Vulkan
  (`metal_rung!`);
- the TRS23 page `webgpu_tsl_vfx_tornado` (38 of 100000; three's own frame
  38, not on its e2e exception list) is graded on Metal and not yet run on
  Vulkan (`metal_rung!`);
- `webgpu_postprocessing_ssgi`, `webgpu_postprocessing_ssr_denoise` and
  `webgpu_postprocessing_traa` stay `#[ignore]`d for the reference grade:
  three itself fails there (21314, 2622 and 4222; the port, since the
  first-frame fixes, 21312, 2623 and 4220). Since TRS33 they are locally
  graded instead ("Locally graded on Metal", below).

## The local frame (report only)

A page whose reference three itself fails on a machine cannot be graded
there. To still say something about such a page, the harness can put the
port's frame beside three's *own* frame captured on the same GPU in the same
run. Set `THREE_RS_LOCAL_FRAMES` to the folder of three's e2e screenshots
(`test/e2e/output-screenshots/`, which keeps `<page>-actual.jpg`) and every
rung that compares also compares its PNG against `<page>-actual.jpg` there,
with the same `image.js` `compare()`, the same threshold 0.1 and the same
limit of 0.1%. It prints `LOCAL-FRAME <page> <pixels> <total> pass|fail`,
writes the diff under `target/e2e/<page>/local-frame/` and appends a line to
`target/e2e/local-frame.tsv`.

This is a second column and nothing more (dk, 2026-12-11). It never decides
a test, never counts as graded and never replaces the reference: the test's
result is the reference comparison, unchanged. A page stays `#[ignore]`d
until three's own frame passes three's reference on the grading machine.
`tools/trs_sh/local_frame.sh` (TRS2, not committed) captures three's frames
through the Metal calibration runner and then runs the ignored rungs with the
variable set; the column it produced is in `docs/parity.md`. On the M2 Max
(TRS2) the port's frame was within the limit of three's on all 18 ignored
pages: 0 pixels on 17 and 12 on `webgpu_refraction`.

## Locally graded on Metal

The report-only column above names three's frames from three's own runner;
this one is a rung that passes or fails (TRS31, dk 2026-12-16). It is for a
page whose reference three's own frame misses on the Mac that would grade it,
so that no port could pass the reference honestly, and it proves the port
the way that leaves open: the port's frame against three's own frame,
rendered on the same Mac in the same run.

- **The numbers** are `tools/metal-parity.mjs`' own, by three's `compare()`
  unchanged at threshold 0.1 on the 400 × 250 frames (both 800 × 500 frames
  through `image.js`' `scale()`): `rustVsReference`, the port against the
  reference (the ordinary grade's count, reported and never deciding
  anything here); `jsVsReference`, three's frame against its reference; and
  `rustVsJs`, the port against three's frame.
- **The rule.** A `local_rung!` in `tests/e2e/main.rs` passes only when
  `jsVsReference` fails three's limit (100 of 100000 or more; a page three
  passes here belongs in the ordinary grade, against the reference, and the
  rung says so) and `rustVsJs` passes it: fewer than 0.1% of the pixels, 99
  of 100000 pass and 100 of 100000 fail, the grader's own limit.
- **How it runs.** `node tools/metal-parity.mjs --local <page>` captures
  three's frame first with `tools/dump-webgpu.mjs --hdr-display`, then runs
  the page's `local_rung!` with `THREE_RS_THREE_FRAMES` naming the capture,
  and checks that the rung's `LOCAL-GRADE` line and its own numbers agree.
  Without the capture the rung fails, so every local rung is `#[ignore]`d
  and run by the script. `--hdr-display` answers the page's
  `(dynamic-range: high)` query as the Mac's built-in XDR panel does (headless
  Chrome answers `standard`, and Chrome's media emulation does not take that
  feature); it changes a page's DOM branch and nothing the renderer draws.
- **Three's frame waits for its textures** (TRS37). Three's e2e harness lets
  the page draw one frame and grabs it, so a texture whose load begins while
  that frame builds its shaders is drawn as a placeholder: `bayer16()`
  (`Bayer.js`) starts an `ImageBitmapLoader` on its embedded PNG the first
  time a material calls it, and three's first frame of a page that dithers
  with it marches every pixel from offset 0. `tools/dump-webgpu.mjs` counts
  the loads the page begins (`fetch`, a body read, `createImageBitmap`, an
  `<img>`'s `src`); when one begins during the frame it waits for every load
  to settle and draws the next frame from the callbacks the deterministic
  `requestAnimationFrame` dropped, on the same frozen clock, and grabs that
  one (`dump.json`'s `settle`). A page that begins no load while it draws is
  grabbed from its first frame as before, and `--first-frame` keeps three's
  own timing for every page. It is a change to when three's frame is taken,
  never to the comparison, its threshold or what is counted.
- **What it is not.** The column is never counted: not in the README's
  headline, not in the graded table, not in `docs/parity.md`'s graded count,
  and a matrix row whose only check is a locally graded page stays Partial.
  It never replaces the reference grade, and the thresholds and calibration
  above are unchanged. Its pages are in the README's and `docs/parity.md`'s
  "Locally graded on Metal" tables, held to the rungs by
  `tests/local_frame_column.rs`.

The first page is `webgpu_hdr` (TRS31): three's frame misses its reference
by 1089 of 100000 on the M2 Max, all of it the text of the page's DOM
warning box for a display without HDR. With the page's HDR query answered
the box is gone and three's frame misses the reference by 11200, the box
itself; the port draws no DOM and matches that frame, 0 of 100000.

TRS33 moved the 18 ported pages three fails on the grading machine into the
column, the ones the report-only column above measured: their rungs became
`local_rung!`s, still `#[ignore]`d for the reference grade, and in one run
on the M2 Max three's own frame missed its reference on all 18 while the
port's frame was within three's limit of three's own on all 18 (0 of 100000
on 17, 12 on `webgpu_refraction`). A page whose canvas is transparent above
its scene (`webgpu_textures_anisotropy`, alpha on, the floor cut by the far
plane) is composited over the page's own `body` colour first, as its
ordinary rung does and three's screenshot holds it:
`local_rung!( page, over_page_background )`, which
`tests/local_frame_column.rs` requires of any local page that declares a
`PAGE_BACKGROUND` (the first run graded the bare canvas, black where three's
frame shows `#f1f1f1`: 45474 of 100000).

TRS34 added two pages from the useful-first list, each with a new rung:
`webgpu_materials_matcap` (three's frame misses its reference by 126 of
100000 on the M2 Max, the port's by the same 126, and the port's frame
matches three's, 0 of 100000) and `webgpu_compute_particles` (three's frame
misses its reference by 464, the port's by the same 464, and the port's
frame is three's to the bit).

TRS36 added `webgpu_tsl_compute_attractors_particles`, the first page that
draws the `TransformControls` gizmo (three rotate gizmos over 2^18 compute
particles): three's frame misses its reference by 2093 of 100000 on the M2
Max, the port's by the same 2093, and the port's frame matches three's, 0
of 100000 (3 pixels off by any RGB step).

## Locally graded on Metal, canvas only

A variant of the column above for a page whose on-screen DOM text is what
keeps the port's frame from three's (TRS39, dk 2026-12-17). Three's grader
screenshots the whole page, so three's frame carries the page's headings,
captions and card shadows over its canvas; the port draws the canvas and no
DOM, and the plain local grade fails on that text, not on the 3D. The
variant compares the WebGPU canvas region alone. It never loosens the grade:
the comparator, its threshold 0.1 and its limit (fewer than 0.1%, 99 of
100000 pass and 100 of 100000 fail) are the column's, and no existing rung,
row or limit changes.

- **Three's canvas alone.** `tools/dump-webgpu.mjs --canvas-only` marks
  every canvas the page asks for a `webgpu` context and, after three's
  `clean-page.js`, hides every other element of the page by `visibility`:
  the layout, every rectangle the page reads from its DOM (the scissor
  rectangles of `webgpu_loader_texture_ktx2`) and the canvas are unchanged,
  and the body's own background stays behind it, as in three's frame.
  `dump.json`'s `canvasOnly` records the request and the WebGPU canvases'
  rectangles; a page with none is refused, and the rung refuses a capture
  whose `dump.json` does not say `canvasOnly`.
- **The numbers.** Beside the column's `rustVsReference`, `jsVsReference`
  (three's full frame, DOM included, against its reference) and `rustVsJs`
  (the port against three's full frame), `rustVsCanvas`: the port against
  three's canvas alone, by the same `compare()` at threshold 0.1 on the
  400 × 250 frames.
- **The rule.** `local_rung!( page, canvas_only )` in `tests/e2e/main.rs`
  passes only when `jsVsReference` fails (three misses its reference here),
  `rustVsJs` fails too (a page whose full frame passes three's is an ordinary
  `local_rung!( page )`, and the canvas variant would only hide that), and
  `rustVsCanvas` passes, below 100 of 100000. It prints the column's
  `LOCAL-GRADE` line for the full frame (whose verdict is `fail`) and a
  `CANVAS-GRADE` line, which decides. The rule is
  `three_rs::testing::CanvasComparison::canvas_graded`.
- **How it runs.** `node tools/metal-parity.mjs --local <page>` sees the
  rung's `canvas_only`, captures three's full frame into `<page>/` and its
  canvas into `<page>/canvas/`, runs the rung with `THREE_RS_THREE_FRAMES`
  naming both, and checks the `CANVAS-GRADE` line against its own
  `rustVsCanvas`.
- **What it is not.** Like the column, it is never counted: not in the
  README's headline, not in the graded table, not in `docs/parity.md`'s
  graded count, and a matrix row whose only check is such a page stays
  Partial. Its rows sit in the "Locally graded on Metal" tables of the README
  and `docs/parity.md`, labelled: the third cell opens with **canvas only**,
  and `tests/local_frame_column.rs` holds those labels to the
  `canvas_only` rungs in both directions.

The first page is `webgpu_loader_texture_ktx2` (TRS32's port): three's full
frame misses its reference by 651 of 100000 on the M2 Max; the port misses
three's full frame by 4040, every pixel of it the DOM (three's own canvas
against three's own full frame is the same 4040); the port against three's
canvas alone is 0 of 100000.

## Locally graded on Metal, timers held

A variant of the column for a page that steps itself on `setTimeout` or
`setInterval` (TRS44). Three's deterministic injection
(`test/e2e/deterministic-injection.js`) freezes `performance.now()` and
fires `requestAnimationFrame` once, but leaves the timers running, so three's
frame of such a page shows however many timer steps the browser ran before
the harness grabbed it, which no port can match and which three's own e2e
list files under "Timing issues?". The variant takes three's frame with the
page's own timers held to the frozen clock instead. It never loosens the
grade: the comparator, threshold 0.1 and limit (99 of 100000 pass, 100
fail) are the column's, and it changes when three's frame stands, never the
comparison.

- **Three's frame, timers held.** `tools/dump-webgpu.mjs --hold-timers`
  replaces `setTimeout` and `setInterval` before the page runs: a timer the
  page's own code (`/examples/`) asks for with a positive delay is recorded
  and never fires, and every other timer (the harness's, a library's
  zero-delay deferral) runs as before. On the frozen clock no positive delay
  ever comes due, so the frame is the page at time 0: its `init()`, the
  callbacks it runs at once, the loads the harness waits for, and one
  animation frame. `dump.json`'s `holdTimers` records the request and every
  timer held (its delay and the page line that set it).
- **The port at time 0.** The port's page runs its timers on the page's
  clock (the e2e pins it at 0), firing each one its `animate()` finds due,
  so at time 0 it draws the same state; a film moves them on.
- **The rule.** `local_rung!( page, held_timers )` in `tests/e2e/main.rs`
  is the column's rung, and refuses three's frame unless its `dump.json`
  says `holdTimers.requested`; `tools/metal-parity.mjs --local <page>` sees
  the `held_timers` and captures three's frame with `--hold-timers`. A page
  whose captions are DOM is graded on three's canvas alone as well
  (`canvas_only`, above), the two captures both taken with the timers held.
- **What it is not.** Like the column, it is never counted, and its rows
  sit in the same "Locally graded on Metal" tables.

The first page is `webgpu_compute_sort_bitonic` (TRS44): two canvases, each
stepping a 16384-element sort on its own `setTimeout` (100 ms a step, a
second on the sorted grid). With the timers running, three's frame is
whichever step the browser reached; held, it is both sides' first step.
Three's held frame misses its reference (a later step) by 16758 of 100000
on the M2 Max, and the port's frame matches it, 0 of 100000 (0 at any RGB
difference).

The second is `webgpu_rendertarget_2d-array_3d` (TRS44), canvas only as
well: a `setInterval` (50 ms) draws the next slice of a head volume into
an array and a 3D render target, and the page's title and four DOM
captions sit over the canvas. Its rung names the page as a string, the
hyphen a Rust module cannot spell (`local_rung!(
"webgpu_rendertarget_2d-array_3d", module, canvas_only, held_timers )`),
and both of three's captures are taken with the timers held. Three's held
frame misses its reference by 9387; the port's frame is 1281 off three's
full frame, every pixel of it the DOM, and 0 off three's canvas (0 at any
RGB difference).

## Locally graded on Metal, video frame held

A variant of the column for a page that decodes a video with WebCodecs
(TRS50). `webgpu_video_frame` demuxes `sintel.mp4`, hands every
`VideoFrame` its `VideoDecoder` outputs to a `VideoFrameTexture`, and when
the decoder has flushed, closes it and takes the mesh out of the scene.
Under three's harness the decoder runs flat out, so three's reference is
the page after the flush: a black canvas, with nothing of the texture in
it. The variant takes three's frame with the decoder's output held at a
fixed time instead. It never loosens the grade: the comparator, threshold
0.1 and limit (99 of 100000 pass, 100 fail) are the column's, and it
changes when three's frame stands, never the comparison.

- **Three's frame, decoder held.** `tools/dump-webgpu.mjs --video-frame-at S`
  wraps `window.VideoDecoder` before the page runs: a decoded frame whose
  timestamp is at most `S` seconds reaches the page's output callback, a
  later one is closed unseen, and `flush()` never settles, so the page never
  tears its mesh down. The dumper waits until a frame past `S` has been
  dropped (the decoder has passed the held time), then takes the frame.
  `dump.json`'s `videoFrameAt` records the request, the held time and the
  frames delivered and dropped.
- **The port at the same time.** The port's page decodes with the
  platform's decoder (`three_rs::video`, AVFoundation on macOS) and hands
  the texture every frame up to its `HELD_AT` (3 s) plus the page's clock;
  the e2e pins that clock at 0, so it shows the frame showing at 3 s, the
  one three's held decoder showed last. A film moves the clock on and plays
  the clip through to its flush.
- **The rule.** `local_rung!( page, video_frame_held )` in
  `tests/e2e/main.rs` is the column's rung, and refuses three's frame unless
  its `dump.json` says `videoFrameAt.requested`, at the page's `HELD_AT`,
  with frames both delivered and dropped; `tools/metal-parity.mjs --local
  <page>` sees the `video_frame_held` and captures three's frame with
  `--video-frame-at 3`.
- **What it is not.** Like the column, it is never counted, and its rows
  sit in the same "Locally graded on Metal" tables.

## WebGL pages graded on Metal

Three's `webgl_*` pages are drawn by its `WebGLRenderer`. Most have a
`webgpu_*` twin and are graded through it; the loader pages that have none
(TRS46, dk 2026-12-18) are graded in a class of their own. The class
never loosens the grade: the port's frame against three's reference
screenshot of the page, by three's `compare()` at threshold 0.1 and its limit
(under 0.1%: 99 of 100000 passes, 100 of 100000 fails), as every rung; no
existing rung, row or limit changes.

- **Three's WebGL frame.** `tools/dump-webgpu.mjs --webgl <page>` serves the
  page as for a WebGPU page, records every WebGL context the page creates
  with the renderer Chrome reports for it (`WEBGL_debug_renderer_info`:
  ANGLE's Metal renderer on the Apple GPU, never a software one) in
  `dump.json`'s `webgl`, and refuses a page that creates none. A WebGL page
  with no animation loop draws from its loaders' callbacks and never asks
  for a frame; three's runner (`test/e2e/puppeteer.js`) waits out its render
  timeout, 5 s, swallows it and screenshots what the page drew, and so does
  this mode (`dump.json`'s `renderTimeout`). A WebGPU page that times out is
  still an error.
- **Calibration.** A page is graded only where three's own WebGL frame
  passes its reference on the grading machine, as for every other page
  ("Calibration on Metal" above). `node tools/metal-parity.mjs --webgl
  --calibrate <page> ...` captures three's WebGL frames alone and compares
  each with its reference (`jsVsReference`); `rung0/METAL-WEBGL.md` keeps one
  row per page on the M2 Max.
- **The rung.** `webgl_rung!( page )` in `tests/e2e/main.rs` refuses a page
  whose calibration row is missing or not under three's limit, then grades
  the port's first frame against the reference and the steady frame after
  it, the body every `metal_rung!` runs. It is `#[ignore]`d off macOS, where
  no calibration has been run.
- **The column.** `node tools/metal-parity.mjs --webgl <page>` runs the rung
  beside three's WebGL frame and reports the ordinary row's numbers
  (`rustVsReference`, `jsVsReference`, `rustVsJs`) and its verdict (both
  frames pass the reference and each other).
- **What it is not.** The column is never counted: not in the README's
  headline (which counts `webgpu_*` pages), not in the graded table, not in
  the gallery, not in `docs/parity.md`'s graded count; a matrix row whose
  only check is a WebGL page stays as it is. Its pages are in the README's and
  `docs/parity.md`'s "WebGL pages graded on Metal" tables, held to the rungs
  and the calibration by `tests/webgl_column.rs`.
- **WebGL's raster convention.** ANGLE's Metal back end draws a WebGL
  canvas upside down (`gl_Position.y` negated, the front face flipped), so a
  triangle edge that runs exactly through a row of pixel centres covers the
  row on the other side of the edge from WebGPU's top-left rule. A port of a
  WebGL page calls `Renderer::set_webgl_raster( true )` (TRS48): the scene
  pass into the frame buffer target is drawn y-flipped (the clip-space y
  negated in the vertex stage, the front face and the viewport and scissor
  mirrored with it) and the output pass reads the target back at `( x, 1 - y
  )`, so the canvas reads the right way up and only the ties change
  (`tests/renderer_webgl_raster.rs`). It flips only through the frame buffer
  target; a port of a WebGPU page never sets it. `webgl_loader_texture_hdr`'s
  145 of 100000 (TRS46), all of them the plane's top and bottom rows, went to
  0 under it. The flipped pass's fragment stages take `dFdy()` without the
  sign `WGSLNodeBuilder` gives it (`- dpdy`), since in that pass `dpdy`
  already runs up the canvas, as ANGLE corrects `dFdy` on the canvas it
  flips; a derivative tangent frame (a normal map on a mesh with no
  tangents) is then the canvas's (TRS58, `tests/renderer_webgl_derivatives.rs`).
- **WebGL's output.** `WebGLRenderer`, with its default `outputBufferType`
  (`UnsignedByteType`), tone maps and encodes each fragment in its own
  program into the canvas's multisampled 8-bit buffer, so an antialiased
  edge pixel averages tone-mapped samples; `WebGPURenderer` resolves the
  linear samples of its HalfFloat target and tone maps the average. A port
  of a WebGL page calls `Renderer::set_webgl_output( true )` (TRS58): the
  frame buffer target is `RGBA8` with the renderer's samples, every material
  ends in `renderOutput()`, the clear colour is encoded and not tone mapped,
  and the output pass copies (`tests/renderer_webgl_output.rs`). Without
  antialias the two ways agree to a step.
- **What it cannot hold yet.** The port draws as three's `WebGPURenderer`
  does, and a WebGL page is graded against `WebGLRenderer`'s frame; where the
  two still differ the rung fails and is `#[ignore]`d with its count, run by
  name for its frame, until the port draws the difference.
  `webgl_loader_gltf_instancing` is 584 off (TRS48), all on its normal-mapped,
  image-lit helmets; three's own `WebGPURenderer` drawing the same scene
  (`tools/dump-pages/gltf_instancing_webgpu.html`) misses the reference by
  591 and three's WebGL frame by 509, and the port misses that WebGPU frame
  by 327, so most of the gap is how the two of three's renderers draw it.

## What keeps a pass honest

The rules are in `CONTRIBUTING.md` under *Things the grader assumes*: the
comparator and its threshold are three's, unmodified; nothing derived from
a reference screenshot is in the tree; every example goes through the same
route (scene graph, node materials, WGSL generated by the `NodeBuilder`
port, wgpu), with no hand-written shaders.

Failures on this stack are silent wrong pixels, not errors. A draw count or
the absence of a panic proves nothing; the diff does. So a rung is done when
the grader passes *and* someone has looked at `actual.png`, the reference
and the diff strip under `target/e2e/<example>/`.
