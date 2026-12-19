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

## OpenEXR and TinyEXR notices carried by three's EXRLoader

`src/loaders/exr_loader.rs` is ported from three.js' `examples/jsm/loaders/EXRLoader.js`
(MIT, `LICENSE-three.js`). That file says it "referred to the original Industrial
Light & Magic OpenEXR implementation and the TinyEXR / Syoyo Fujita implementation"
and preserves their notices; the port takes from it the ZIP block's predictor and
byte interleave and, since TRS48, the PIZ block (`src/loaders/exr_piz.rs`: the
range bitmap and reverse lookup table, the canonical Huffman decoder with its
run-length code, and the Haar wavelet inverse), so the two notices are kept
here, verbatim from that file.

```
Copyright (c) 2014 - 2017, Syoyo Fujita
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:
    * Redistributions of source code must retain the above copyright
      notice, this list of conditions and the following disclaimer.
    * Redistributions in binary form must reproduce the above copyright
      notice, this list of conditions and the following disclaimer in the
      documentation and/or other materials provided with the distribution.
    * Neither the name of the Syoyo Fujita nor the
      names of its contributors may be used to endorse or promote products
      derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL <COPYRIGHT HOLDER> BE LIABLE FOR ANY
DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND
ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

```
Copyright (c) 2002, Industrial Light & Magic, a division of Lucas
Digital Ltd. LLC

All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:
*       Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
*       Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
*       Neither the name of Industrial Light & Magic nor the names of
its contributors may be used to endorse or promote products derived
from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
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

## The two Shadertoy shaders in `webgpu_shadertoy`

`examples/webgpu_shadertoy.rs` hand-ports the TSL three.js' own `Transpiler`
emits for the two GLSL fragment shaders in three's
`examples/webgpu_shadertoy.html` (r187, 5f610f5), which three ships under its
MIT licence (`LICENSE-three.js`) and credits there to
<https://www.shadertoy.com/view/Mt2SzR> (the water, example 1) and
<https://www.shadertoy.com/view/3tcBzH> (the flame, example 2). Shadertoy's
terms put a shader whose author names no licence under Creative Commons
Attribution-NonCommercial-ShareAlike 3.0 Unported
(<https://creativecommons.org/licenses/by-nc-sa/3.0/>); neither shader's text
in three's page names one. They are credited to those two pages here and in
the example's header, and `tests/fixtures/nodes_display/webgpu_shadertoy_m01_fragment.wgsl`
is three's WGSL for them, dumped by `tools/dump-webgpu.mjs`.

## The LTC tables in `RectAreaLightTexturesLib` (selfshadow/ltc_code)

`src/addons/lights/ltc_mat_1.f32` and `src/addons/lights/ltc_mat_2.f32` are
the `LTC_MAT_1` / `LTC_MAT_2` arrays of three.js'
`examples/jsm/lights/RectAreaLightTexturesLib.js` (r187, 5f610f5) as
`Float32Array`s; three takes them from
<https://github.com/selfshadow/ltc_code> (`fit/results/ltc.js`), the code of
"Real-Time Polygonal-Light Shading with Linearly Transformed Cosines" (Eric
Heitz, Jonathan Dupuy, Stephen Hill and David Neubelt, ACM Transactions on
Graphics (Proceedings of ACM SIGGRAPH 2016) 35(4), 2016; project page
<https://eheitzresearch.wordpress.com/415-2/>). `ltc_code`'s licence:

```
Copyright (c) 2017, Eric Heitz, Jonathan Dupuy, Stephen Hill and David Neubelt.
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

* If you use (or adapt) the source code in your own work, please include a
  reference to the paper:

  Real-Time Polygonal-Light Shading with Linearly Transformed Cosines.
  Eric Heitz, Jonathan Dupuy, Stephen Hill and David Neubelt.
  ACM Transactions on Graphics (Proceedings of ACM SIGGRAPH 2016) 35(4), 2016.
  Project page: https://eheitzresearch.wordpress.com/415-2/

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice,
  this list of conditions and the following disclaimer in the documentation
  and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```


## The Khronos glTF sample assets in `tests/gltf/khronos`

Five files under `tests/gltf/khronos/` come from the Khronos Group's
glTF-Sample-Assets (<https://github.com/KhronosGroup/glTF-Sample-Assets>,
commit 6927e3f720516e33929f0361d564a2c075f4b3d2, `Models/<name>/`). Each
model's `metadata.json` there states its licence:

| file | model | artist | licence |
|---|---|---|---|
| `Cameras.gltf` | `Cameras` (2017) | Marco Hutter (<https://github.com/javagl/>) | CC0 1.0 Universal |
| `InterpolationTest.glb` | `InterpolationTest` (2017) | Khronos | CC0 1.0 Universal |
| `SimpleInstancing.glb` | `SimpleInstancing` (2023) | Marco Hutter (<https://github.com/javagl/>) | CC0 1.0 Universal |
| `LightsPunctualLamp-lights.gltf` | `LightsPunctualLamp` (2021) | DGG | CC BY 4.0 |
| `PotOfCoalsAnimationPointer-animation.gltf` | `PotOfCoalsAnimationPointer` (2024) | Eric Chadwick; © 2024 Darmstadt Graphics Group GmbH | CC BY 4.0 |

`LightsPunctualLamp-lights.gltf` is a derivative of "Lights Punctual Lamp"
(© 2021 DGG), licensed under Creative Commons Attribution 4.0 International
(<https://creativecommons.org/licenses/by/4.0/>): only its nodes, scene and
`KHR_lights_punctual` lights are kept; its meshes, materials, textures and
buffers were removed, and its `asset.copyright` says so.
`PotOfCoalsAnimationPointer-animation.gltf` is a derivative of "Pot of Coals
Animation Pointer" (© 2024 Darmstadt Graphics Group GmbH, artist Eric
Chadwick), under the same licence: its animation, its nodes and its
materials' factors are kept; its meshes were replaced by stand-in triangles,
its textures, images and samplers removed, and its `asset.generator` says so.
The model's licence excludes the Khronos, glTF and DGG logos its textures
show; the cut keeps no texture, so it carries none of them. The other three
files are unchanged copies.

`tests/gltf/extensions.gltf` is ours (written by
`tools/gltf_extensions_fixture.mjs`), and `src/math/interpolants/gltf_cubic_spline.rs`,
`src/loaders/gltf_camera.rs` and the camera, light and CUBICSPLINE parts of
`src/loaders/gltf_loader.rs` are translated from three.js r187's
`examples/jsm/loaders/GLTFLoader.js` (MIT, `LICENSE-three.js`).

## @needle-tools/three-animation-pointer 1.0.7

`src/loaders/gltf_animation_pointer.rs` and the `KHR_animation_pointer`
parts of `src/loaders/gltf_loader.rs` and `src/animation/object3d_target.rs`
are translated from `src/GLTFLoaderAnimationPointer.js` of
`@needle-tools/three-animation-pointer` 1.0.7
(<https://github.com/needle-tools/three-animation-pointer>), the plugin
three.js' `webgl_loader_gltf_animation_pointer` example registers with its
`GLTFLoader`. `tools/vendor/three-animation-pointer/` holds that file
unchanged, with its licence, for `tools/gltf_animation_pointer_reference.mjs`.
`tests/gltf/animation_pointer.gltf` is ours (written by
`tools/gltf_animation_pointer_fixture.mjs`).

```
The MIT License (MIT)

Copyright (c) 2025 Needle Tools GmbH

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

## MikkTSpace (three's `examples/jsm/libs/mikktspace.module.js`)

`src/addons/mikktspace.rs` is ported from three.js r187's
`examples/jsm/libs/mikktspace.module.js`, three's JavaScript port of Morten S.
Mikkelsen's MikkTSpace reference implementation
(<https://github.com/mmikk/MikkTSpace/tree/3e895b49d05ea07e4c2133156cfa94369e19e409>),
which `BufferGeometryUtils.computeMikkTSpaceTangents()` calls. Both are altered
source versions of the reference, and the Rust file says so in its header. The
notice, verbatim from three's file:

```text
Copyright (C) 2011 by Morten S. Mikkelsen

This software is provided 'as-is', without any express or implied
warranty. In no event will the authors be held liable for any damages
arising from the use of this software.

Permission is granted to anyone to use this software for any purpose,
including commercial applications, and to alter it and redistribute it
freely, subject to the following restrictions:

1. The origin of this software must not be misrepresented; you must not
   claim that you wrote the original software. If you use this software
   in a product, an acknowledgment in the product documentation would be
   appreciated but is not required.
2. Altered source versions must be plainly marked as such, and must not be
   misrepresented as being the original software.
3. This notice may not be removed or altered from any source distribution.
```

