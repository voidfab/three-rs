# webgpu_postprocessing_ao

Branch `gtao-denoise`.

**Graded on Metal** (TRS2): 29 of 100000 pixels on the M2 Max, three's own
frame scoring the same 29 there. three lists `webgpu_postprocessing_ao` in
its own e2e exception list (`test/e2e/puppeteer.js`, under "Black screen"),
so its runner skips the page and Vulkan does not grade it; on Metal three's
frame passes its reference, which is what a grade needs (`docs/grader.md`).
Round one scored 152: the port's first frame was frame 1 with TRAA's jitter,
where three's is frame 2 (`renderer.init()` runs the animation's `update()`
once) without it (the jitter hooks are installed while that frame's quad
builds). The frame id picks GTAO's temporal rotation and spatial offset.

## What is checked instead

- **The shader.** The `GTAO` quad material, compared with three's dump of
  this page: `gtao_matches_three` checks the fragment body and its bindings
  (including the sampler the depth gather binds; that it is a
  non-filtering one is the layout's doing, in `programs.rs`, which the
  dump does not show), and
  `gtao_screen_position_from_clip_matches_three` checks the one `Fn()` with
  a layout (`tests/nodes_display_wgsl.rs`, fixture
  `webgpu_postprocessing_ao_m18_gtao.wgsl`).
- **The noise.** `generate_magic_square( 5 )` is held to three's numbers in
  a unit test.
- **The frames.** `tests/gtao_frames.rs`, on the GPU: a white box on a white
  floor, 64×64, with the AO texture as the pipeline's output. The sky keeps
  the white clear, the open floor is unoccluded, the foot of the box is
  dark, half resolution (the `textureGather` path) and a rebuilt sample
  count with temporal filtering still put the contact dark, nothing is NaN,
  and with `builtinAOContext` a Standard material's beauty is darker at the
  contact and unchanged in the open.
- **The page.** `examples/webgpu_postprocessing_ao.rs` builds the page's
  initial `GTAO` state by default in the viewer (`viewer ao`, or
  `--headless --frames 40`). `tests/ao_modes_frames.rs` renders the
  GTAO and SSAO graphs and both AO-only views. To capture a frame with
  the environment described in the README, run

  ```sh
  cargo run --example webgpu_postprocessing_ao -- --ssao target/scene.png
  cargo run --example webgpu_postprocessing_ao -- --ssao --ao-only target/ao.png
  ```

## What is left out

`docs/nodes.md` §64.3 lists them: a normal reconstructed from depth, a
logarithmic depth buffer, the unread `distanceExponent` / `distanceFallOff`
uniforms.
The page's GUI, its transparent-mesh toggle and `scene.environmentIntensity`
(folded into the environment node as a factor of 0.3) are in the example's
module docs.

The page is not in the browser shell. The shell builds only the README's
graded examples, and the web gate grades every one it builds (see
`web/README.md`, "Adding an example").
