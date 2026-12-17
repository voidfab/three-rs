# The performance column

`tools/perf-parity.mjs` sits beside `tools/metal-parity.mjs`: where the parity
grade asks whether the port draws three's frame, this asks what each side pays
to draw it. It runs one page twice on the same Mac, three.js in Chrome on the
GPU and the native viewer, and writes `<out>/<page>/{browser,native-paced,
native-cost}.json` and `<out>/perf.json`, then prints the table.

```sh
THREE_JS_DIR=<three.js r187> cargo build --release --bin viewer
node tools/perf-parity.mjs --seconds 20 --viewer target/release/viewer \
    --out target/perf webgpu_loader_gltf webgpu_shadowmap
```

What it measures, per page, at 800 x 500:

- **frame ms** (median, p95): from the start of a frame's work to the GPU
  finishing it. In the browser, a wrapped `requestAnimationFrame` callback's
  start to `GPUQueue.onSubmittedWorkDone`; natively, `viewer --perf` from
  `animate()`'s start to the device going idle.
- **cpu ms**: the frame's CPU part: the callback's own time in the browser,
  the viewer's animate and encode natively.
- **gpu wait ms**: frame ms less cpu ms, the time spent waiting on the GPU.
- **fps** over the run. Both sides are paced at 60 Hz (the viewer's `--pace
  60`; Chrome's display link), so this is a check, not a score.
- **still**: whether the page's frame changes between two screenshots 1 s
  apart. Every page here renders each frame whether or not anything moves:
  a page's `setAnimationLoop` and the viewer both draw every tick. Drawing
  nothing while nothing moves is a player's property (vulpine-gpui-episode's
  stage), not a page's.
- **power**: `top`'s POWER column summed over the process tree (Chrome's
  browser, GPU and renderer processes; the viewer's one process), one sample a
  second, the first dropped. On the MBP's macOS that column equals `%CPU` for these
  processes, so it is a CPU figure, not a GPU energy one; GPU energy needs
  `powermetrics`, which needs root, and the tool never asks for it.
- **native unpaced cost**: the viewer's frame ms with no pacing (310 frames),
  the native side's cost when nothing holds it to 60.

The browser is refused unless WebGPU reports Apple's Metal adapter and no
fallback (`adapter.info`), so a row never compares the native viewer against a
software rasterizer. No deterministic clock is injected: both sides animate on
their own clocks.

## First numbers (EP1, 2026-12-17)

MacBook Pro, Apple M2 Max, three r187 (5f610f5), Chrome 153 (puppeteer's
build) headless, 20 s a page at 60 Hz. The machine was shared with other build lanes
(load average 7 to 8 of 12 cores), which widens every p95; read the medians.

| page | side | frame ms median / p95 | cpu ms median / p95 | gpu wait ms | power (CPU %) |
| --- | --- | --- | --- | --- | --- |
| webgpu_loader_gltf | three.js / Chrome | 3.20 / 4.80 | 0.60 / 1.20 | 2.50 | 40.9 |
| | three-rs native | 1.72 / 3.27 | 0.84 / 2.25 | 0.92 | 9.6 |
| | native unpaced | 0.55 / 0.77 | | | |
| webgpu_compute_particles_rain | three.js / Chrome | 5.90 / 9.20 | 0.30 / 1.30 | 5.50 | 47.9 |
| | three-rs native | 3.95 / 6.47 | 1.83 / 4.31 | 2.12 | 16.5 |
| | native unpaced | 1.32 / 1.89 | | | |
| webgpu_shadowmap | three.js / Chrome | 4.20 / 6.00 | 0.90 / 1.80 | 3.30 | 45.4 |
| | three-rs native | 3.69 / 6.61 | 2.20 / 5.41 | 1.37 | 20.0 |
| | native unpaced | 1.14 / 2.11 | | | |
| webgpu_skinning | three.js / Chrome | 2.30 / 4.30 | 0.70 / 1.50 | 1.60 | 26.5 |
| | three-rs native | 2.23 / 3.96 | 1.24 / 3.02 | 0.97 | 11.8 |
| | native unpaced | 0.68 / 0.95 | | | |
| webgpu_postprocessing_bloom | three.js / Chrome | 4.90 / 7.90 | 1.10 / 2.90 | 3.90 | 65.0 |
| | three-rs native | 4.45 / 9.44 | 3.84 / 8.69 | 0.68 | 38.1 |
| | native unpaced | 1.82 / 2.21 | | | |
| webgpu_ocean | three.js / Chrome | 4.90 / 7.60 | 1.20 / 2.60 | 3.70 | 66.7 |
| | three-rs native | 4.18 / 9.40 | 3.56 / 8.71 | 0.64 | 34.7 |
| | native unpaced | 1.88 / 2.16 | | | |

What they say:

- The native frame is shorter at the median on all six pages (1.0x to 1.9x),
  and the native process tree uses a quarter to a half of the CPU Chrome's
  does at the same 60 Hz.
- The native CPU part is *longer* than the browser's callback on every page
  (0.84 against 0.60 ms on the glTF page, 3.84 against 1.10 on bloom): the
  browser's callback only records commands, and its encoding and submission
  happen in Chrome's GPU process, which the callback's timer does not see
  (and the power column does). The viewer's cpu ms includes all of it.
- The native p95 is worse on the three heaviest pages (shadowmap, bloom,
  ocean: 6.6 to 9.4 ms against 6.0 to 7.9): the CPU part's tail, on a loaded
  machine. A finding, not a win.
- Unpaced, the native frame costs 0.55 to 1.9 ms: these pages would run at
  500 to 1800 frames a second if nothing held them to the display.
- Chrome's `fps` on the rain page reads 90 because it counts queue submits
  (compute and render each submit); its frame times are per frame.
