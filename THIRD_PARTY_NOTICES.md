# Third-party notices

three-rs is MIT (`LICENSE`); the portions translated from three.js are under
three.js' MIT licence (`LICENSE-three.js`). This file carries the notices of
other code ported into this repository.

## fflate 0.8.2

`src/loaders/unzip.rs` is ported from fflate's `unzipSync`
(<https://github.com/101arrowz/fflate>), version 0.8.2, which three.js vendors
as `examples/jsm/libs/fflate.module.js`. fflate's licence, verbatim from the
`LICENSE` in its published 0.8.2 package:

```text
MIT License

Copyright (c) 2023 Arjun Barrett

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## erkamyaman/three-rs

`BezierInterpolant` (`src/math/interpolants/bezier.rs`), the Bézier handles on
`KeyframeTrack` and the clip edits that carry them, `js_min` / `js_max` with
three's signed-zero order, `is_power_of_two` / `is_power_of_two_number`, the
full-precision track scale (`KeyframeTrack.scale()` outside clip import), the
portable NaN-sign handling in the LUT and OBJ loader oracles and
`tools/prepare-treemap.mjs` are cherry-picked from erkamyaman/three-rs
(<https://github.com/erkamyaman/three-rs>), commits abf96e7, 658cc21 and
afd8c61 by Kam (2026-12-13), an independent continuation of three-rs with its
history; the half-speed light orbit in `examples/webgpu_lights_phong.rs` and
its check in `tests/e2e/main.rs` are from its commit faa2628 by Kam
(2026-12-16, oneilltomhq/three-rs#382). Its licence, verbatim from its `LICENSE` (the same text as ours):

```text
MIT License

Copyright (c) 2026 Tom O'Neill

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

From the same author, merged upstream as oneilltomhq/three-rs#375 (commit
0f1601d, 2026-12-16, under the licence above): the glTF loader's unnamed
single-primitive mesh name and `createUniqueName` counter start, the
normalized animation-sample rounding and `Gltf::scene_resolver_for` in
`src/loaders/gltf_loader.rs`, the pre-animation pose read from a plain
`Mesh`'s weights in `src/animation/object3d_target.rs`, the tests
`unnamed_mesh_nodes_keep_a_unique_animation_target_name` (`tests/gltf_loader.rs`)
and `facecap_mixer_drives_the_render_mesh` (`tests/gltf_meshopt.rs`), and the
`--morph` mode of `tools/meshopt_reference.mjs`.
