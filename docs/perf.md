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
- **gpu ms** (native only, TRS41): the GPU's own time on the frame's passes,
  measured on the GPU by timestamp queries (three's `trackTimestamp` and
  `renderer.resolveTimestampsAsync()`, `Renderer::resolve_timestamps_all`
  here). Each render context's pass and each compute dispatch writes a begin
  and an end timestamp; the frame's figure is the sum of those spans, render
  and compute together. It is not gpu wait: gpu wait is what the CPU spent
  waiting, gpu ms is what the GPU spent executing, without the queue's
  scheduling, the presentation or the gaps between passes. The viewer asks for
  it whenever `--perf` is given. A device without
  `wgpu::Features::TIMESTAMP_QUERY` reports `"gpu_ms": null` and
  `"gpu_timestamps": "unsupported"`, never an estimate; a run where some
  steady frame had no resolved timestamp reports `"incomplete"` and no figure.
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

## The Air (EP1, 2026-12-17)

MacBook Air, Apple M4, macOS 27.3, the same six pages, the viewer built on the Air in the run before the
measurement (one build slot held for both, so no other lane's build ran beside it; load average 2.6 to 13 from
the host's other work), the installed Chrome 159 headless on Metal (`CHROME=`), three r187 (5f610f5) copied
beside it (`THREE_JS_REV`).

| page | side | frame ms median / p95 | cpu ms median / p95 | gpu wait ms | power (CPU %) |
| --- | --- | --- | --- | --- | --- |
| webgpu_loader_gltf | three.js / Chrome | 4.60 / 5.70 | 0.70 / 1.00 | 3.90 | 39.8 |
| | three-rs native | 2.74 / 3.28 | 0.86 / 1.30 | 1.88 | 9.4 |
| | native unpaced | 0.76 / 1.04 | | | |
| webgpu_compute_particles_rain | three.js / Chrome | 9.70 / 12.80 | 0.70 / 1.20 | 9.30 | 47.2 |
| | three-rs native | 9.04 / 11.50 | 1.57 / 4.16 | 7.74 | 14.5 |
| | native unpaced | 2.40 / 3.68 | | | |
| webgpu_shadowmap | three.js / Chrome | 8.00 / 9.10 | 1.10 / 1.40 | 7.00 | 43.6 |
| | three-rs native | 6.38 / 6.98 | 1.68 / 2.35 | 4.70 | 15.1 |
| | native unpaced | 1.59 / 3.50 | | | |
| webgpu_skinning | three.js / Chrome | 2.60 / 3.30 | 0.80 / 1.10 | 1.80 | 22.5 |
| | three-rs native | 2.31 / 2.87 | 0.86 / 1.35 | 1.46 | 8.3 |
| | native unpaced | 0.69 / 0.95 | | | |
| webgpu_postprocessing_bloom | three.js / Chrome | 6.40 / 7.50 | 1.30 / 1.60 | 5.10 | 59.1 |
| | three-rs native | 5.39 / 5.77 | 2.35 / 3.18 | 3.02 | 26.8 |
| | native unpaced | 2.18 / 3.13 | | | |
| webgpu_ocean | three.js / Chrome | 6.70 / 8.00 | 1.40 / 1.80 | 5.30 | 59.4 |
| | three-rs native | 5.38 / 5.85 | 2.50 / 3.80 | 2.84 | 29.4 |
| | native unpaced | 2.23 / 2.84 | | | |

On the Air the native frame is shorter at the median and at p95 on all six pages, and the native process uses a
fifth to a half of Chrome's CPU. The rain page is close (9.04 against 9.70 ms): both sides wait on the GPU for most
of the frame, and the native side held 58.7 fps against its 60 Hz pace. The native CPU part is again longer than
the browser callback's on every page, for the reason above.

## The GPU column (TRS41, 2026-12-17)

MacBook Pro, Apple M2 Max, the viewer alone (`--headless --frames 130 --pace 60`, 10 warm-up frames), the machine
shared with other build lanes. `gpu_timestamps` read `supported` on both pages.

| page | frame ms median / p95 | cpu ms median | gpu wait ms median | gpu ms median / p95 |
| --- | --- | --- | --- | --- |
| webgpu_loader_gltf | 2.42 / 4.63 | 1.30 | 1.03 | 0.19 / 0.32 |
| webgpu_storage_buffer | 2.84 / 6.25 | 1.97 | 0.76 | 0.13 / 0.48 |

The GPU itself spends a fifth of a millisecond on the helmet's frame: most of the gpu wait is the queue, the
submission and the device going idle, not shading. The storage page's figure is its two half-canvas renders and,
once a second, its invert kernels.
