# Changelog

All notable changes to `three-rs` are documented here. `sdf-text` and
`three-rs-controls`, the other crates in this workspace, version separately and
have their own sections after the release they ship with. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- **A dashed exact end and smooth fat chrome for `addons::hud_chrome`**
  (TRS69): on a dashed part, `Hud::set_value_exact`'s tail now carries the
  dashes through the partial last chord instead of drawing it solid. The tail
  is drawn with the part's own dashed material (`LineDashedNodeMaterial`, or a
  dashed `Line2NodeMaterial` for a fat part) over distances that run 0 to 1
  along its chord, its `dashOffset` set to the part's dash coordinate at the
  chord's start and its `scale` to the part's times the tail's length, so the
  pattern runs on to the value's point in phase; `Hud::set_dash_offset`
  marches the tail with its part. Both are uniforms, so a moving value still
  rebuilds and uploads nothing; the tail's offset is never exactly zero (one
  period stands in) so a first build cannot take the literal. Solid parts'
  tails stay solid. `HudChrome::alpha_to_coverage(on)` builds every fat stroke
  with `alphaToCoverage` on, for a renderer with `antialias`.
  `tests/hud_chrome_dashed_end.rs` holds the phase at both ends of the tail,
  the literal-zero rule and the march; the pages crate's
  `the_hud_chrome_dashed_gauge_moves_without_a_rebuild` and
  `the_hud_chrome_smooth_page_moves_without_a_rebuild` hold it on a renderer.
  The `hud_chrome` scene gains an amber dashed gauge, faceted (sixteen chords
  over its sweep) and 1.5 px wide, inside the cyan twin, driven exactly to the
  same value; `three_rs_pages::hud_chrome_msaa(msaa)` opens the page on a
  four-sample renderer with smooth fat strokes, for a host's cost row.
- **A fat-line twin and an exact end for `addons::hud_chrome`** (TRS68):
  `Stroke::width(px)` builds a piece as a fat line that many screen pixels
  wide (a strip a `Line2`, pairs a `LineSegments2`, `Line2NodeMaterial` with
  `alphaToCoverage` off, dashed when the stroke is; `measured_fat_line` is
  the helper), and `Hud::set_value` moves a fat part by its geometry's
  `instanceCount` (one instance a chord or a pair), with nothing rebuilt.
  `Hud::set_value_exact(part, value)` stops a strip, thin or fat, exactly at
  its value: whole chords as `set_value` draws them, plus the drawn share of
  the next chord as the part's tail (`TAIL`), a one-chord line moved by its
  transform alone, so no vertex is written. `tests/hud_chrome_fat_gauge.rs`
  holds the build, the instance counts, the tail and the no-rebuild; the
  pages crate's `the_hud_chrome_fat_gauge_moves_without_a_rebuild` holds it
  on a renderer. The `hud_chrome` scene shows a 1.5 px cyan twin of its
  gauge inside the instrument, and `three_rs_pages::hud_chrome_held(value)`
  opens the page with both gauges held still, for a host's cost row.
- **A value-driven gauge in `addons::hud_chrome`** (TRS67): `Piece::Gauge`
  (and the `HudChrome::gauge` shorthand, `GAUGE_SEGMENTS_PER_TURN` = 720
  chords a turn) is an arc built whole once and drawn to a value in `0..=1`
  through `geometry.drawRange`; `Hud::set_value(part, value)` moves that
  range on any built part (whole chords of a strip, whole pairs of a
  `LineSegments`, so a tick ring becomes a segmented gauge), clamps the value
  (NaN is 0) and returns the share drawn. Nothing is rebuilt: the geometry
  keeps its id, attributes and versions, and the renderer uploads nothing.
  `tests/hud_chrome_gauge.rs` holds the vertex ranges and the no-rebuild;
  the pages crate's `the_hud_chrome_gauge_moves_without_a_rebuild` holds it
  on a renderer. The `hud_chrome` scene's gauge arc now rides an
  underdamped spring (`three_rs_pages::hud_chrome_gauge(t)` gives its value)
  with a needle at its end.
- **`addons::hud_chrome`** (TRS66), the fork's own heads-up chrome builder
  (not a port: three.js has no such helper). Rings, arcs, tick rings with
  optional longer majors, bracket arcs, crop-mark corners, a floor grid and
  any line geometry (`Piece`) are data; `HudChrome` pairs each with a
  `Stroke` (solid, `LineBasicNodeMaterial`, or dashed,
  `LineDashedNodeMaterial` with `dash_size`, `gap_size`, `scale` and
  `dash_offset`) and builds them into one `Group` of `Line` /
  `LineSegments` whose `lineDistance` attribute `computeLineDistances()`
  wrote (`Hud`: the group and its parts in order; `set_dash_offset` marches
  one). `measured_line` runs `toNonIndexed()` before measuring, so an
  indexed wire dashes where `computeLineDistances()` alone leaves it undashed
  (that rule stays as three has it). `build_with(false)` keeps the lines and
  drops the dashes, for a host that times them. `tests/hud_chrome.rs` holds
  the pieces, distances, strokes and de-indexing.
- **`hud_chrome`** (TRS66), the fork's own scene in the pages crate: a ring
  instrument (marching rings, a tick ring, a gauge arc, inward ticks, turning
  brackets) and crop marks round a dashed indexed wireframe cube over a dashed
  floor grid, every line from `addons::hud_chrome`.
  `three_rs_pages::hud_chrome(dashed)` builds it with every stroke solid too.
- **`LineDashedNodeMaterial`** (TRS65), as three r187 builds it:
  `MeshBasicNodeMaterial::line_dashed(color)` (`MaterialKind::LineDashed`),
  a one-pixel `Line` or `LineSegments` cut into dashes by its
  `setupVariants()`: every fragment past `dash_size` in each
  `dash_size + gap_size` period of the `lineDistance` attribute, times
  `dash_scale` (three's `scale`), plus `dash_offset`, is discarded. The four
  values are the same fields and nodes `Line2NodeMaterial`'s dashes read;
  `dashOffset` is a uniform once it is not 0, so marching dashes rebuild
  nothing. `tests/nodes_line_dashed.rs` holds the generated WGSL against
  three's own, and `tests/line_dashed_frames.rs` judges the cuts pixel by
  pixel on the port's frame and on three's.
- **`Line::compute_line_distances` and `LineSegments::compute_line_distances`**
  (TRS65): three's `Line.computeLineDistances()` (each vertex's distance from
  the first, run on across the strip) and `LineSegments`' (pairs, each
  segment starting where the last ended), as the `lineDistance` attribute; an
  indexed geometry is left alone with three's warning.
- **`hairline_dashes`** (TRS65), the fork's own scene in the pages crate: a
  heads-up targeting frame in one-pixel dashes. Two rings' dashes march round
  them in opposite directions, four bracket arcs turn, a dashed wireframe
  icosahedron turns inside them and a dashed grid floor's dashes run toward
  the viewer, all over a solid crosshair. Three.js has no page for it.
  `three_rs_pages::hairline_dashes(dashed)` builds it with every line a solid
  `LineBasicNodeMaterial` too, for a host that times what the dashes cost.
- **Dashed fat lines** (TRS64): `Line2NodeMaterial`'s `_useDash`, as three
  r187 builds it. `dashed: true` with `dash_size`, `gap_size`, `dash_scale`
  (three's `scale`) and `dash_offset`, or a node for any of the four, cuts a
  `Line2`, `LineSegments2` or `Wireframe` into dashes along the distances
  `compute_line_distances()` writes, in screen space and in world units; the
  caps are dropped under dashes, as three drops them. `dashOffset` is a
  uniform, so marching dashes rebuild nothing. The TSL names `dashSize`,
  `gapSize`, `materialLineScale`, `materialLineDashSize`,
  `materialLineGapSize` and `materialLineDashOffset` come with it.
  `tests/nodes_line2_dashes.rs` holds the generated WGSL against three's own,
  and `tests/line2_dashes_frames.rs` judges the cuts pixel by pixel on the
  port's frame and on three's.
- **`LineSegments2::compute_line_distances` and `Line2::compute_line_distances`**
  (TRS64): three's `computeLineDistances()`, cumulative along every segment.
  `Wireframe::compute_line_distances` now calls it.
- **`dashed_fat_lines`** (TRS64), the fork's own scene in the pages crate: a
  heads-up data frame in dashed fat lines. A ring gauge's dashes march round
  it, a ring of thick ticks turns the other way, a dashed wireframe
  icosahedron turns inside them, ants march round the border and a
  world-units scan bar sweeps across, all over a solid crosshair. Three.js has
  no page for it. `three_rs_pages::dashed_fat_lines(dashed)` builds it with
  every line solid too, for a host that times what the dashes cost.
- **`msaa_pass_panels`** (TRS63), the fork's own scene in the pages crate:
  five thin cards turning slowly on a floor in front of a wall, with a
  glowing orb among them, on a renderer without `antialias`. Only the scene
  pass is built with `PassOptions { samples: Some( 4 ) }`, so the cards'
  long edges resolve smooth while the normal pre-pass, SSAO and its blur
  stay single-sampled, and SSAO shades each card's foot. Three.js has no
  page for it. `three_rs_pages::msaa_pass_panels(scene_samples)` builds it
  at any scene sample count, for a host that times what the MSAA costs.
- **The AO page's SSAO mode** (#327; from upstream oneilltomhq/three-rs PR
  #390 by Kay0k1, MIT, in TRS63): `webgpu_postprocessing_ao --ssao` renders
  full-resolution SSAO with the scene pass at `options.samples = 4` and the
  pre-pass single-sampled, and `--ao-only` shows either occlusion mask in
  grey with tone mapping off (`init_with_ao( AoType, ao_only )`). The
  default, graded GTAO state is unchanged. `tests/ao_modes_frames.rs`
  renders all four graphs.
- **`glass_panes_overlap`** (TRS62), the fork's own scene in the pages
  crate: two clear panes of transmissive glass in front of a glowing orb
  and a barred wall, an amber one turning slowly behind a nearer cyan one
  that sways across it. While the amber pane shows its back, the overlap
  reads cyan over amber, because every transmissive `DoubleSide` back face
  is drawn before any front face. Three.js has no page for it.
  `three_rs_pages::glass_panes_overlap(double_pass)` builds it with or
  without the double pass (`force_single_pass` on both panes), for a host
  that times what the double pass costs.
- **`basic_env_glass`** (TRS61), the fork's own scene in the pages crate:
  two see-through panes of glass, one flat and one curved like a control
  screen, swaying in front of a glowing orb, each a Basic material
  reflecting a studio room drawn texel by texel in the page (no
  third-party image) through its `env_map`. Three.js has no page for it.
  `three_rs_pages::basic_env_glass(env_map)` builds it with or without the
  map, for a host that times what the reflection costs.
- **`Renderer::canvas_view()`** (TRS60): a view of the finished canvas
  texture, for a host that samples the frame in a pass of its own (a post
  look over it) instead of having `Renderer::present()` blit it into a
  texture of the host's first. It is the canvas itself (single-sampled, the
  resolved colour under `antialias`, at the drawing buffer's size, in
  `canvas_format()`), `None` before the first frame; `present()` now takes
  its view through it. `tests/renderer_canvas_view.rs` samples the view with
  a pass of its own and holds it to `read_canvas_pixels()` byte for byte,
  across a resize and under `antialias`. Not part of the three.js port: the
  viewer's seam (`src/renderer/present.rs`).
- **A video decoder and the video textures** (TRS50): `three_rs::video`, a
  small `VideoDecoder` trait (frames in presentation order, a seek to the
  frame showing at a time) with AVFoundation's `AVAssetReader` behind it on
  macOS, which decodes through VideoToolbox, bound on `objc2`'s message
  sending and the CoreMedia and CoreVideo C entry points (no new crate:
  `objc2` was already in the tree through wgpu's Metal backend). Elsewhere
  `video::open` says there is no decoder. Frames come out as the codec's
  4:2:0 planes or as the platform's RGBA, copied on the CPU into
  `Texture::set_data`'s write into the texture already uploaded (an
  IOSurface `CVMetalTextureCache` path is the next step). `Video` is the
  `<video>` element (play, pause, `currentTime`, `loop`, `playbackRate`, the
  page's clock); `VideoTexture` and `VideoFrameTexture` are three's
  textures over it. `tests/video_decoder.rs` holds the decoder to ffmpeg on
  a clip of the fork's own (`tools/video_fixture.sh`, ffmpeg's `testsrc2`,
  H.264 High with B-frames): every frame's planes byte for byte, seeks to
  the frame showing, and the RGBA as BT.709 limited range of those planes
  within rounding (AVFoundation upsamples chroma bilinearly from samples on
  the even luma pixels; BT.601 is shown to miss).
- **The video pages** (TRS50): `webgpu_materials_video` (the Sintel
  trailer on 200 Phong boxes) and `webgpu_video_panorama` (a 360° video
  inside a sphere), N.A. until now for want of a decoder, are graded on
  Metal against three's reference: 0 and 40 of 100000, three's own frames
  0 and 0 (the port reads the panorama's `.mp4`; Chrome plays its `.webm`).
  The headline goes from 155 of 214 gradeable pages to 157 of 216 (15
  N.A.). `webgpu_video_frame` (WebCodecs `VideoFrame`s into a
  `VideoFrameTexture`) stays N.A., since unheld its frame is an emptied
  canvas, and is locally graded in a new variant, `video_frame_held`:
  three's frame taken with its decoder held at 3 s
  (`tools/dump-webgpu.mjs --video-frame-at`), 24386 off its black
  reference, the port 0 off it. `video_curved_screen`, the fork's own
  scene, plays the decoder's fixture clip on a curved screen. The browser
  build has no decoder, so `tools/web_gate.skip` lists the two graded
  pages.
- **`addons::mikktspace`** and
  **`BufferGeometryUtils::compute_mikk_tspace_tangents`** (TRS49): three's
  `examples/jsm/libs/mikktspace.module.js` (Morten S. Mikkelsen's MikkTSpace,
  zlib, its notice in `THIRD_PARTY_NOTICES.md`) and
  `computeMikkTSpaceTangents`, held bit for bit to three's own under node
  (`tests/addons_mikktspace.rs`, `tools/mikktspace_reference.mjs`).
  `webgpu_loader_materialx` takes them for `ShaderBall.glb`, as three's page
  does, in place of TRS47's `compute_tangents`.
- **`PassNode::set_context_gi`** (TRS49), three's `builtinGIContext( ao, gi
  )`: the pass's lit, non-transparent materials add `gi / max( ao, 1e-3 )`
  to their irradiance, ahead of the AO (`tests/gi_context.rs`).
- **Mip-level storage 3D textures** (TRS49):
  `Data3DTexture::set_generate_mipmaps` gives a storage volume its mip
  chain, and `StorageTextureNode::set_mip_level` binds one level of it,
  keyed by texture, access and level as `webgpu_vxgi`'s
  `MipStorageTexture3DNode`, so one kernel can read a level and write the
  next (`tests/storage_texture_3d_mips.rs`). Storage atomics have a test of
  their own too (`tests/compute_atomic_or.rs`).
- **`webgpu_loader_materialx` is graded** (TRS49): 0 of 100000 against
  three's reference on Metal and 0 against three's own frame, from 99 and
  101 at TRS47; its rung is no longer `#[ignore]`d.

- **WebGL's raster convention** (TRS48): `Renderer::set_webgl_raster( true )`
  draws a `webgl_*` page the way ANGLE draws a WebGL canvas on Metal, upside
  down, so a triangle edge through a row of pixel centres covers the row
  WebGL covers. The scene pass into the frame buffer target is drawn
  y-flipped (the vertex stage's clip-space y negated in a second module the
  program keeps, the front face, viewport and scissor flipped with it) and
  the output pass reads the target at `( x, 1 - y )`, so the canvas reads
  upright (`tests/renderer_webgl_raster.rs`). The WebGL column goes from none
  passing to three: `webgl_loader_texture_hdr` 0 of 100000 (145 before, all
  of it the plane's top and bottom rows), `webgl_loader_texture_exr` 0 and
  `webgl_loader_texture_ultrahdr` 27, each 0 off three's WebGL frame at
  three's threshold. `webgl_loader_gltf_instancing` is 584 (968 before) and
  stays ignored: three's own `WebGPURenderer` misses its reference by 591.
- **PIZ in `EXRLoader`** (TRS48): `uncompressPIZ()` and what it calls (the
  range bitmap and reverse lookup table, the canonical Huffman decoder with
  its run-length code, the Haar wavelet inverse), and `HALF` channels read
  raw for half-float output. All three of the checkout's EXR files, half and
  float, equal three's loader byte for byte (`tests/exr_loader.rs`).
- **`webgl_loader_texture_exr` and `webgl_loader_texture_ultrahdr`**
  (TRS48), ported, in the viewer and the pages crate with
  `webgl_loader_texture_hdr`, and passing in the WebGL column.
- **`curlNoise.js`** (TRS48): `permute`, `snoise`, `snoiseVec3` and
  `curlNoise`, each a layout `fn`, held statement by statement to three's
  WGSL of `tools/dump-pages/curl_noise.html`
  (`tests/nodes_curl_noise_wgsl.rs`), the first piece of
  `webgpu_volume_fire`.
- **`addons::materialx_loader::MaterialXLoader`** (TRS47),
  `examples/jsm/loaders/MaterialXLoader.js` and `loaders/materialx/`: a
  MaterialX document's `surfacematerial`s become physical node materials
  (`standard_surface`, `open_pbr_surface`, `gltf_pbr`, `displacement`) and
  its node graphs node trees, with three's log (`unsupported-node`,
  `ignored-surface-input`, `missing-reference`, …) and `throwOnErrors`.
  Every document of three's `examples/materialx/` translates as three's
  loader translates it under node (`tests/materialx_loader.rs`,
  `tools/materialx_reference.mjs`). What is not ported yet is in the
  module's docs.
- **`webgpu_loader_materialx`** (TRS47): thirty-seven MaterialX documents on
  `ShaderBall.glb`, twelve of them MaterialX's own examples, fetched at a
  pinned commit by `tools/fetch_materialx.sh` (`MATERIALX_DIR`).
- **`BufferGeometry::compute_tangents`** (TRS47), three's `computeTangents()`,
  held to three's own under node (`tests/core_buffer_geometry.rs`).
- **`Renderer::copy_texture_3d_to_texture_3d`** (TRS47): one 3D texture
  copied into another of its size, on the GPU.

- **`webgpu_compute_reduce`** (TRS45): three's six ways to sum 262144
  `u32`s on the GPU (a log-step global reduction, two workgroup-memory ones,
  two subgroup ones after betann's and b0nes164's kernels, and the racy
  baseline) with its four display modes on two half-canvases and TRS41's
  compute timestamps in its panel. `Loop( cond, … )` with a `bool` node is
  `while ( cond )` (`Node::While`, `tsl::loop_while`), a string `update`
  is TRS44's `tsl::loop_update`, and
  `Renderer::limits()` hands back the device's limits.
  `tests/nodes_compute_reduce_wgsl.rs` holds every kernel and display node
  to three's WGSL (fixtures from the page and from
  `tools/dump-pages/compute_reduce_kernels.html`);
  `tests/renderer_compute_reduce.rs` checks every algorithm's sum on the GPU.
  Locally graded on Metal, canvas only (`docs/nodes.md` §97).
- **`webgpu_compute_sort_bitonic`** (TRS44), locally graded with three's
  timers held: 16384 shuffled numbers sorted on the GPU a step every 100 ms,
  side by side, by `BitonicSort` (its first step sorting every block of 128
  in workgroup memory) and by global swaps alone, drawn as two 128 x 128
  grids with the compared halves tinted. Three's page steps on `setTimeout`,
  which three's deterministic injection leaves running, so its frame is
  taken with the page's own timers held to the frozen clock
  (`tools/dump-webgpu.mjs --hold-timers`, `local_rung!( page, held_timers )`;
  `docs/grader.md`, "Locally graded on Metal, timers held"): three 16758 of
  100000 against its reference (a later step), the port 0 against three's
  frame, to the bit. In the pages crate and the viewer.
- **`addons::bitonic_sort::BitonicSort`** (TRS44), `examples/jsm/gpgpu/
  BitonicSort.js`: the local swap and disperse in workgroup memory, the
  global flip and disperse in storage, the info buffer's next span, a step
  at a time (`tests/renderer_bitonic_sort.rs`).
- **`Loop( { update: '<<= 1' } )`** (TRS44): a string update written after
  the index as three's `LoopNode` writes it (`tsl::loop_update`).
- **`addons::texture_helper::TextureHelper`** (TRS44),
  `examples/jsm/helpers/TextureHelperGPU.js`: a texture's planes, slice
  stack or cube box with the `uvw` attribute, alpha and material three's
  helper builds, held to three's own helper run under node
  (`tools/texture_helper_reference.mjs`, `tests/addons_texture_helper.rs`).
- **Array and 3D render targets drawn a layer at a time** (TRS44): three's
  `RenderTarget( w, h, { depth } )` is `RenderTarget::new_with_depth`, its
  `RenderTarget3D` `RenderTarget::new_3d` (a render-target
  `Data3DTexture`, `texture_3d()`), both colour only as three's are, and
  `setRenderTarget( target, layer )` is
  `Renderer::set_render_target_face` (`tests/renderer_layered_targets.rs`).
- **`webgpu_rendertarget_2d-array_3d`** (TRS44), locally graded on three's
  canvas with its timers held: a head volume drawn a slice at a time into
  both kinds of layered target every 50 ms and shown through
  `TextureHelper` in four views. The page's captions are DOM and its copy
  loop is a `setInterval`, so the rung is `local_rung!(
  "webgpu_rendertarget_2d-array_3d", module, canvas_only, held_timers )`,
  the first to name a hyphenated page as a string. In the pages crate and
  the viewer.
- **WebGL pages graded on Metal** (TRS46): a `webgl_*` page three.js has no
  WebGPU version of is graded against three's reference where three's own
  WebGL frame passes it on the M2 Max. `tools/dump-webgpu.mjs --webgl`
  captures three's WebGL frame (the context recorded, a software context
  refused, a page that draws once and stops caught after three's own
  five-second render timeout); `tools/metal-parity.mjs --webgl --calibrate`
  writes one calibration row per page into `rung0/METAL-WEBGL.md` (36 of the
  47 `webgl_loader_*` pages pass), and `--webgl` grades the port by three's
  `compare()` at its own threshold and limit. `webgl_rung!` refuses a page
  without a passing row. The column is its own (`tests/webgl_column.rs`) and
  never counted in the headline.
- **`webgl_loader_texture_hdr` and `webgl_loader_gltf_instancing`** (TRS46),
  ported, in the viewer and measured in the WebGL column, neither passing yet
  (both rungs `#[ignore]`d with their counts). The Memorial Church probe from
  its Radiance file is 145 of 100000 off its reference, all of it the plane's
  top and bottom rows: the plane's edges fall on pixel centres, and WebGL on
  Metal gives that tie to the other edge. The sixty-four instanced Damaged
  Helmets are 968 off, all on the image-lit helmets; cause not found yet.
- **`KHR_node_visibility` through `KHR_animation_pointer`** (TRS46): a
  pointer channel on `/nodes/N/extensions/KHR_node_visibility/visible` is a
  boolean `.visible` track, as Needle's plugin makes it from an unsigned-byte
  accessor, and the scene resolver binds it to the node's `visible`, so the
  node hides and shows. The plugin hands three the numbers 1 and 0, which
  three's renderers, testing `visible === false`, never hide on; the port
  hides, and `tests/gltf_animation_pointer.rs` holds both the tracks and the
  plugin's meaning against three's loader under node. A node's own
  `KHR_node_visibility` is not read, as three r187's loader does not read it.
  `gltf_pointer_dusk`'s stars come out at night through it.

- **`KHR_animation_pointer`** (TRS43, the episode gap list): `GltfLoader`
  turns pointer channels into tracks on material, light, camera and node
  values, a port of the `@needle-tools/three-animation-pointer` 1.0.7 plugin
  (MIT) that three's `webgl_loader_gltf_animation_pointer` page registers:
  its pointer table (base colour with an `opacity` track from the alpha,
  roughness, metalness, emissive and its strength, alpha cutoff, occlusion
  strength, the base colour and emissive texture transforms' offset and
  scale, transmission, ior, volume, iridescence, clearcoat, sheen and
  specular; light colour, intensity, range and cones; camera fov, aspect,
  near, far and the orthographic magnification as `zoom`; node transforms and
  weights) and its track names (`.materials.<name>.color`). `Gltf::scene_resolver`
  binds them: a material track writes every mesh that shares three's material
  object and bumps its version; `Gltf::animated_camera(node)` reads a camera
  with its animated values and projection matrix. A `CUBICSPLINE` pointer
  sampler plays as a cubic spline, where the plugin plays its tangents
  linearly. `tests/gltf_animation_pointer.rs` holds every track and a mixer's
  results to three's loader with the plugin under node within 1e-6, over a
  file of our own and the Khronos `PotOfCoalsAnimationPointer` (cut to its
  animation, CC BY 4.0). Retires the pilot's stage tweens in code.

- **Custom instance attributes** (TRS43): an `EXT_mesh_gpu_instancing`
  attribute other than `TRANSLATION`, `ROTATION`, `SCALE` and `_COLOR_0`
  (`_ID`, `_FEATURE_ID_0`, ...) becomes an instanced attribute of that name
  on a copy of the mesh's geometry, as three's `GLTFMeshGpuInstancing` makes
  it; held to three by `tests/gltf_extensions.rs`.
- **A page's pointer, in the viewer and in its film** (TRS42): a page that
  listens to `pointermove` ports the listener as `pointer_move( app,
  client_x, client_y )`, and a page whose film moves something other than
  the camera gives `film( app, delta )`. The viewer's `pointer` flag wires
  the window's cursor to the page's listener, and its `film` flag runs the
  page's own film; `viewer <page> --headless --film` steps that film (or,
  for a page without one, an `OrbitControls` autoRotate) 1/60 s before each
  frame. `webgpu_compute_birds` now has both: its film sweeps the pointer
  over the canvas so the birds scatter from the pointer's ray, as a user's
  mouse would, and the camera stays where three's page leaves it
  (`the_birds_film_moves_the_pointer_not_the_camera`).
- **`webgpu_tsl_vfx_linkedparticles`** (TRS42), locally graded: 8192
  particles in two storage buffers, spawned along the pointer's ray, pushed
  by a MaterialX fractal-noise turbulence and linked to their two nearest
  neighbours by quads the kernel writes straight into the links' vertex
  buffer, under bloom inside a black faceted shell (three 25246 of 100000
  against its reference, the port the same 25246 and 0 against three's
  frame, to the bit; the graded frame is the lit shell, its five new
  particles black at a life of 1). In the pages crate and the viewer, with
  the page's `pointermove` listener and a film that moves the pointer
  (`the_linked_particles_film_spawns_particles_that_fly_apart`).
- **`webgpu_lights_pointlights`** (TRS42), locally graded: Walt's head cut
  into tetrahedra, each pushed out along its face normal by a vertex node
  that also swells it near two orbiting point lights (three 208 of 100000
  against its reference, the port the same 208 and 0 against three's frame,
  to the bit). In the pages crate and the viewer.
- **`webgpu_compute_texture_pingpong`** (TRS42), locally graded: hashed
  noise in a half-float storage texture, blurred back and forth between two
  storage textures by a compute kernel each frame and reseeded every second
  (three 10693 of 100000 against its reference, the port the same 10693 and
  0 against three's frame, to the bit). In the pages crate and the viewer.

- **GPU timestamps** (TRS41): three's `trackTimestamp` and
  `renderer.resolveTimestampsAsync()` on wgpu timestamp queries.
  `RendererParameters::track_timestamp` (or
  `Renderer::set_track_timestamp()`) asks for them; the renderer requests
  `wgpu::Features::TIMESTAMP_QUERY` when the adapter has it
  (`TIMESTAMP_FEATURES`). Each render context's pass and each compute
  dispatch writes a begin and an end timestamp into a pool of 2048 queries
  per kind, as three's `TimestampQueryPool` does;
  `Renderer::resolve_timestamps( TimestampQuery::Render | Compute )` returns
  the last frame's summed GPU time and stores it in
  `info().timestamp` (`TimestampCounts`), and
  `resolve_timestamps_all()` the time of every pass since the previous
  resolve. A device without the feature returns `None` and says once that
  tracking is disabled: never an estimate (`tests/renderer_timestamps.rs`).
  The viewer's `--perf` report gains `gpu_ms` and `gpu_timestamps`
  (`docs/perf.md`). `webgpu_lines_fat_raycasting` now tracks timestamps as
  its page does.

- **`webgpu_storage_buffer`, ported and ignored** (TRS41): four storage
  buffers inverted by a kernel with a `workgroupBarrier()`, both of the page's
  canvases in one (the WebGL half's transform feedback as a copy and a read
  from the copy), its `#timestamps` panel's text from
  `Renderer::resolve_timestamps()` ("unsupported" where the device cannot
  measure). Not graded: the last bar of three's WebGPU half is a race between
  out-of-range writes, bright in every band of the reference and in the green
  band only of three's frame on the M2 Max (709 of 100000); the port, whose
  wgpu drops those writes, is 155 off three's frame, that bar its one
  visible difference. In the
  viewer and the pages crate.

- **`LoadingManager` and `GltfLoader::load_async`** (TRS41): three's
  `LoadingManager` (`onStart`, `onProgress`, `onLoad`, `onError`,
  `itemStart` / `itemEnd` / `itemError`, `setURLModifier`) and
  `GLTFLoader.load( url, onLoad, onProgress, onError )` as a
  `GltfRequest`: the model and its external buffers and images are read on a
  worker thread (inline on wasm32), the request's `poll()` hands back
  `GltfEvent::Progress` chunks of the model file, then one `Load` (or
  `Error`), and the manager sees each file start and end in three's order,
  the loader's own item last, so a host can draw a progress state instead of
  a frozen first frame (`tests/gltf_loading_manager.rs`).
  `webgpu_loader_gltf` loads its helmet this way and grades unchanged.

- **glTF cameras, `KHR_lights_punctual` and `CUBICSPLINE`** (TRS40, the
  episode gap list): `GltfLoader` loads `cameras` as three's `loadCamera`
  does (`GltfCamera`: a perspective camera on its node, or an orthographic
  one), in `gltf.cameras` and `gltf.scene_cameras`, with `Gltf::camera(node)`;
  `KHR_lights_punctual` point, spot and directional lights (range as
  `distance`, the cones as `angle` and `penumbra`, the target child at
  (0, 0, -1)); a node holding a mesh with a camera or light becomes a `Group`
  of them, and a camera or light several nodes share is cloned per use as
  three's `_getNodeRef` does; camera and light names are reserved in three's
  order. `CUBICSPLINE` samplers keep their tangents: the track carries
  `GltfCubicSplineInterpolant` (three's, its quaternion variant normalised)
  instead of being resampled linearly. `tests/gltf_extensions.rs` holds every
  node, camera, light and track value and a mixer's poses to three's
  `GLTFLoader` under node within 1e-6, over a file of our own, the Khronos
  `Cameras`, `LightsPunctualLamp` (lights only, CC BY 4.0) and
  `InterpolationTest` samples (`THIRD_PARTY_NOTICES.md`) and the shot below.

- **`EXT_mesh_gpu_instancing`** (TRS40): an instanced node's meshes load as
  `InstancedMesh`es, as three's `GLTFMeshGpuInstancing` makes them: one
  matrix per instance composed from `TRANSLATION`, `ROTATION` and `SCALE`
  (a missing one keeps its default), `_COLOR_0` as `instanceColor`, a triangle
  mode required. Custom instance attributes followed in TRS43 (above).
  `tests/gltf_extensions.rs` holds the counts, matrices and colours to three's
  over our file and the Khronos `SimpleInstancing` (CC0). The extension and
  `KHR_lights_punctual` no longer refuse a file that requires them.

- **`gltf_authored_shot`, the fork's own scene** (TRS40): three.js has no page
  for the three features above, so the pages crate carries one of ours: a
  stage whose camera (dollied on `CUBICSPLINE` keys), lights
  (`KHR_lights_punctual`), instanced grass (`EXT_mesh_gpu_instancing`) and
  eased hops all come from
  `examples/gltf_authored_shot.gltf` (`tools/gltf_authored_shot.mjs`). Not
  graded; its loader values are in the fixture above.

- **The locally graded column's canvas-only variant** (TRS39, dk
  2026-12-17): `local_rung!( page, canvas_only )` holds the port's frame to
  three's WebGPU canvas alone, for a page whose full frame differs from
  three's only by the page's DOM text. `tools/dump-webgpu.mjs --canvas-only`
  hides every element but the page's WebGPU canvases by `visibility`;
  `tools/metal-parity.mjs --local` captures both of three's frames and
  checks the rung's `CANVAS-GRADE` line; the rule is
  `testing::CanvasComparison::canvas_graded`. Same comparator, threshold 0.1
  and limit, never counted, and the rung passes only where three misses its
  reference and the port misses three's full frame. Its rows are labelled
  **canvas only** in both tables. `webgpu_loader_texture_ktx2` is its first
  page: three 651 against its reference, the port 4040 against three's full
  frame (all DOM) and 0 against three's canvas; no page is `#[ignore]`d now.

- **`webgpu_instancing_morph`, locally graded** (TRS39): 1024 horses on one
  `InstancedMesh`, each galloping at its own offset. Three 2350 of 100000
  against its reference on the M2 Max, the port 0 against three's frame.
  `InstancedMesh::set_morph_at()` and `morph_texture` (three's `setMorphAt()`
  / `morphTexture`): an r32float `DataTexture` (`DataTexture::new_red_f32`,
  `RedFormat` + `FloatType`) of influences + 1 texels by `count`, read per
  instance by `morphReference()` in the colour and the shadow pass.

- **`webgpu_skinning_instancing_individual`, locally graded** (TRS39):
  thirty individually posed Michelles skinned by one compute kernel into a
  `Mesh` with `count = 30`. Three 177 of 100000 against its reference, the
  port 1 against three's frame (0 at the round's first run). `StorageBufferAttribute::data_mut()` and
  `Renderer::update_storage_attribute()`: three's `needsUpdate` on a storage
  attribute whose array the page rewrites, written into the buffer its
  `storage()` node binds.

- **`webgpu_volume_lighting`, `webgpu_volume_lighting_rectarea` and
  `webgpu_volume_lighting_traa`, locally graded** (TRS37): three 1328, 910
  and 1184 of 100000 against their references on the M2 Max, the port 0
  against three's frame on all three. The volume's
  `VolumetricLightingModel` gathers rect area lights (`directRectArea()`,
  `LTC_Evaluate_Volume` raised to 1.5).
- **Three's local frame waits for its textures** (TRS37):
  `tools/dump-webgpu.mjs` draws one more frame on the frozen clock when a load
  begins during the first (`bayer16()`'s `ImageBitmapLoader`), and grabs
  that; `--first-frame` keeps three's own timing. The 24 pages already in the
  column begin no load while they draw and grade as before.

- **`RectAreaLight`** (TRS35): `RectAreaLight::new( color, intensity,
  width, height )`, lit by `PhysicalLightingModel.directRectArea()`
  (`Physical::direct_rect_area`) through the LTC tables
  `RectAreaLightTexturesLib::init()` builds and `lights::set_ltc()`
  installs (selfshadow/ltc_code's tables, BSD-style, in
  THIRD_PARTY_NOTICES.md), and `RectAreaLightHelper`. `webgpu_lights_rectarealight`
  is locally graded: three 129 of 100000 against its reference, the port 0
  against three's frame.
- **`ProjectorLight`** and a spot light's **`colorNode`** (TRS35):
  `ProjectorLight::new( color, intensity )` attenuates by the box of its
  shadow frustum (`ProjectorLightNode`), and `LightObject::projected_color`
  (`ProjectedColor`) is called with the light's projected coordinate, as
  `SpotLightNode.setupDirect()` calls `light.colorNode`.
  `webgpu_lights_projector` is locally graded: three 106, the port 0 against
  three's frame.
- **`webgpu_volume_lighting`** (TRS35), ported and in the native viewer, not
  graded (three's frame binds its Bayer texture before the image arrives and
  reads a spot shadow outside its branch; the example's docs say how);
  locally graded since TRS37 (above).
- **The native viewer** (TRS35) carries the ten locally graded pages it
  lacked.
- **A performance column beside the parity grade** (EP1): `tools/perf-parity.mjs`
  runs one page in GPU Chrome (refusing any adapter but Apple Metal hardware)
  and in the native viewer on the same Mac, both paced at 60 Hz, and reports
  frame time (median, p95), its CPU part, the GPU wait, fps, whether the page
  is still, and `top`'s power column summed over each side's processes. The
  viewer gains `--perf PATH` and `--pace HZ` (headless) to write the same
  figures. First numbers for six pages are in `docs/perf.md`: the native frame
  is shorter at the median on all six and the native process uses a quarter to
  a half of Chrome's CPU; its p95 is worse on shadowmap, bloom and ocean. On a MacBook Air (M4) the native frame is shorter at
  the median and p95 on all six. A copied three.js checkout names its revision in `THREE_JS_REV`, and
  `perf.json` is written after every page.

- **The 18 ungradable pages, locally graded** (TRS33): the ported pages three
  fails on the grading machine (twelve on the Iris Xe, retro, taau, fsr1, and
  ssgi, ssr_denoise and traa on three's e2e exception list) are `local_rung!`s,
  still `#[ignore]`d for the reference grade: in one run on the M2 Max three
  missed its reference on all 18 and the port was within three's limit of
  three's own frame on all 18 (0 of 100000 on 17, 12 on `webgpu_refraction`).
  `local_rung!( page, over_page_background )` composites a transparent canvas
  over the page's `body` colour first (`webgpu_textures_anisotropy`), and
  `tests/local_frame_column.rs` requires it of a local page that declares
  `PAGE_BACKGROUND`. Not counted: the headline stays 155.
- **`webgpu_shadertoy`** (TRS33), locally graded: two Shadertoy GLSL shaders
  as the TSL three's transpiler emits for them (the transpiler itself is not
  ported), mixed by `oscSine( time * 0.3 )` on a full-screen quad. Three 5833
  of 100000 against its reference; the port 0 against three's frame, every
  byte equal. `tests/nodes_display_wgsl.rs`' `shadertoy_shaders_match_three`
  holds both shaders' WGSL to three's dump, since the graded frame weights the
  second out.
- **Locally graded on Metal** (TRS31): a second column for pages whose
  reference three's own frame misses on the Mac. `local_rung!` grades the
  port's frame against three's own frame from the same run, by three's
  `compare()` at its threshold and limit, and passes only where three fails
  the reference; `node tools/metal-parity.mjs --local <page>` runs it, and
  `tools/dump-webgpu.mjs --hdr-display` answers a page's
  `(dynamic-range: high)` query. Never counted in the headline or the graded
  table; `tests/local_frame_column.rs` holds the README's and
  `docs/parity.md`'s tables to the rungs (`docs/grader.md`).
- **`webgpu_hdr`** (TRS31), the first locally graded page (three 1089 of
  100000 against its reference, all of it a DOM warning box; the port 0
  against three's frame), on three's `outputType: HalfFloatType`: an
  `rgba16float` canvas in extended sRGB (`EXTENDED_SRGB`), read back clipped
  to 8 bits or whole with `Renderer::read_canvas_pixels_rgba16f`. The viewer
  presents it on an `Rgba16Float` extended-sRGB surface where the adapter has
  one (an EDR `CAMetalLayer` on Metal).
- **`webgpu_loader_texture_ktx2`** (TRS32), ported and `#[ignore]`d: sixteen
  `textures/ktx2/` samples, one `MeshBasicMaterial` map to a scene, drawn
  through the scissor into the page's `<div>`s, whose rectangles the port
  computes from the page's CSS (an e2e test holds them to Chrome's). Three's
  frame misses its reference on Metal (651) and is mostly DOM text; the port's
  canvas is three's canvas to the bit (0 of 100000, 0 at any RGB difference).
  In the pages crate (film: a scroll down the page and back) and the viewer.
- **`webgpu_materials_matcap`** (TRS34), the second locally graded page
  (three 126 of 100000 against its reference, the port the same 126; the port
  0 against three's frame): `MeshMatcapNodeMaterial` (`MaterialKind::Matcap`,
  the `matcap` field) and `ExrLoader`, three's `EXRLoader` for ZIP-compressed
  scanline files read to `HalfFloatType` or `FloatType`, held byte for byte to
  three's own loader under node by `tests/exr_loader.rs`; other compressions
  are refused with `Error::UnsupportedFormat`.
- **`webgpu_compute_particles`** (TRS34), locally graded: two hundred
  thousand compute-driven sprites, three's frame to the bit on Metal (three
  464 of 100000 against its reference, the port the same 464). In the pages
  crate (film: the orbit, as the particles settle) and the viewer.
- **`webgpu_tsl_compute_attractors_particles`** (TRS36), locally graded:
  2^18 particles pulled and spun by three attractors, under each one's
  `TransformControls` rotate gizmo, the first page that draws the gizmo
  (three 2093 of 100000 against its reference, the port the same 2093 and
  0 against three's frame). In the pages crate and the viewer.
- **A settable `uniformArray`** (TRS38): `UniformArray::set( i, value )`
  writes element `i` as a page's `array[ i ].copy( value )` does, and the
  next render or compute that binds the array reads it (`get( i )`, `len()`
  beside it). `webgpu_tsl_compute_attractors_particles` wires its gizmos'
  `change` and `dragging-changed` listeners with it (`pointer_down`,
  `pointer_move`, `pointer_up` for a host with a pointer); its film drags
  the attractors. `BufferSource::UniformArray` holds `UniformArrayValues`
  in place of an `Rc<Vec<f32>>`.
- **`TerrainGenerator` and `ForestGenerator`** (TRS38): three's terrain
  addon (seeded value noise, erosion, valley bias, the slope and height
  colour ramp) and the forest scatter that plants instanced trees on it,
  ported with three's float rounding; `tests/addons_terrain_generator.rs`
  checks positions, colours, slopes and the forest's matrices against
  `tools/terrain_reference.mjs` (a committed fixture, and three live when
  `THREE_JS_DIR` is set). `BufferGeometryUtils.mergeVertices` came with
  them (`merge_vertices`).
- **A material's `envNode`** (TRS38): `Material::env_node` lights a
  material from its own `EnvironmentNode` in place of the scene's
  environment, as three's `material.envNode` does (a box-projected cube
  camera reflection, say); `tests/renderer_material_env_node.rs`.
- **`MaterialXHextile`** (TRS38): `mx_hextile_coord()` and
  `mx_hextile_compute_blend_weights()`, three's MaterialX hex tiling as a
  node graph (three tiles around each coordinate, each rotated, scaled and
  offset by a hash, blended by luminance), node for node.
- **`webgpu_custom_fog`** (TRS38), locally graded: a generated mountain
  range under half a million instanced trees, a `triNoise3D` cloud band as
  the page's own `fogNode` (three 202 of 100000 against its reference, the
  port the same 202 and 0 against three's frame). In the pages crate (film:
  the first-person glide) and the viewer.
- **`webgpu_materials_envmaps_bpcem`** (TRS38), locally graded: a brick room
  lit by two `RectAreaLight`s, its floor reflecting a `CubeCamera` capture
  through a box-projected material `envNode` (three 2698 of 100000 against
  its reference, the port 36 against three's frame). In the pages crate and
  the viewer.
- **`webgpu_compute_birds`** (TRS38), locally graded: 8192 boids flocking in
  a compute kernel, each bird placed by its material's `vertexNode` (three
  508 of 100000 against its reference, the port the same 508 and 0 against
  three's frame, to the bit). In the pages crate and the viewer.
- **`webgpu_materialx_noise`** (TRS38), locally graded: 21 spheres coloured
  by MaterialX noises and a hex-tiled checkerboard, labelled in
  `TextGeometry` (three 154 of 100000 against its reference, the port the
  same 154 and 0 against three's frame). In the pages crate and the viewer.
- The KTX2 oracle's Apple profile (TRS32): `tests/ktx2_loader.rs` and
  `tools/ktx2_reference.mjs` also run the device that presents BC, ETC2 and
  ASTC at once, as Apple silicon does on Metal, where three's worker ranks
  the families (ETC1 for ETC1S, ASTC 4x4 for UASTC, BC6H for UASTC HDR).
- **Upstream merged** (UPM1): oneilltomhq/three-rs `main` at d908d34 is
  merged into this fork (one merge commit; the upstream authors' commits stay
  in history), so later upstream changes merge incrementally. Taken from it:
  `tools/metal-parity.mjs` and `docs/metal.md` (7125a74: the port's frame and
  three's own frame from Chrome on the same Mac, each against the reference
  and against each other) and the dumper's macOS path (Chrome on its default
  Metal adapter, the adapter it used recorded in `dump.json`); the compute
  grid split at the device's own `maxComputeWorkgroupsPerDimension`, as the
  public `nodes::compute_dispatch`, with a grid the device cannot take or a
  flattened index past `u32` refused as `Error::ComputeDispatch` (#376); a
  varying's sampling mode on both WGSL stages,
  `to_varying_with_interpolation` and `Interpolation` (#374); the viewer's
  asset checks (a scene names the first missing file before the GPU starts,
  `[` / `]` skip scenes whose files are missing, `--screenshot` saves the
  requested frame before the strip) with its scene table in
  `src/bin/viewer_scenes.rs` and an asset manifest per scene, the 155 graded
  pages' from `web/manifests`, the other eight's in `src/bin/viewer_manifests`
  (#373); `testing::try_write_png` and `Strip::try_write_png`; a quaternion
  track's Bézier mode (#372); the checks of `webgpu_sandbox`'s points and
  lines, `webgpu_parallax_uv`'s two sliders (its `scaleUV` and
  `parallaxScale` now settable uniforms) and `webgpu_tonemapping`'s operator
  selector (`TONE_MAPPING_OPTIONS`), as e2e tests beside the graded rungs
  (#377); draco-core 2.5.1 and the CI action bumps. Where both sides had the
  same change (Metal #369, signed zero #370, the NaN oracles #371, Bézier
  tracks #372, glTF names #375, the curvature controls, the three pages of
  #377) this fork's version stays.

- **Metal** (TRS1): on macOS `three_rs::BACKENDS` is `METAL` and wgpu is
  built with its `metal` feature. The grader was calibrated there
  (`rung0/METAL.md`, `docs/grader.md`): three's own frames fail their
  reference on 65 of the 231 pages on an M2 Max, and a page is graded on a
  machine only where three passes there.
- **`webgpu_postprocessing_dof` and `webgpu_water` graded on Metal** (0 and
  5 of 100000): two pages on three's e2e exception list, through
  `exception_list_rung!`. `ao`, `sss`, `ssgi`, `ssr_denoise` and `traa` got
  rungs too, `#[ignore]`d with their Metal counts.
- **`webgpu_postprocessing_ao` and `webgpu_postprocessing_sss` graded on
  Metal** (TRS2; 29 and 18 of 100000, three's own counts there). Both
  failed in TRS1 (152 and 246) because the port's first frame was not
  three's: see *Fixed*.
- **Six more pages, graded on Metal** (TRS2, `metal_rung!`, not yet run on
  Vulkan): `webgpu_tonemapping`, `webgpu_morphtargets_face`,
  `webgpu_parallax_uv`, `webgpu_backdrop_area`, `webgpu_volume_cloud` and
  `webgpu_mrt_mask`, each also a `three-rs-pages` page.
- **The local frame, report only** (TRS2, dk 2026-12-11): with
  `THREE_RS_LOCAL_FRAMES` set to three's e2e screenshot folder, every rung
  also compares its frame against three's own frame from the same GPU, with
  the same `compare()`, threshold and limit, and prints `LOCAL-FRAME`. It
  never decides a test and never counts as graded (`docs/grader.md`).
- **`renderer::adopt_device` on native** (and `release_adopted_device`):
  a host that owns a wgpu device hands it to the next `Renderer::new` on
  the same thread, as the wasm path already did.
- **`testing::set_three_js_dir`**: a host names the three.js checkout the
  pages read their assets from, before `THREE_JS_DIR`.
- **`three-rs-pages`** (workspace crate, unpublished): the ported pages
  behind one `Page` trait (`build( name )`), for a host that shows them.

- **`webgpu_portal`** (graded, 77 of 100000; #351): a plane whose colour is
  `pass( scenePortal, camera ).context( { getUV: () => screenUV } )` — a
  second scene, with its own `backgroundNode`, rendered inside the main
  render and read at the screen position. `PassNode::sample( coord )`
  is the port's spelling of that context, a second tap on the pass's output
  at the caller's uv (`texture()` fixes its uv when the tap is made; #352 is
  the general fix).
- **Four more pages, graded on Metal** (TRS3, `metal_rung!`, 0 of 100000
  each, three's own counts 0; not yet run on Vulkan), each landing with the
  rows it is the evidence for, and each a `three-rs-pages` page:
  - `webgpu_materials_displacementmap`: **`displacementMap`**,
    `displacementScale` and `displacementBias` on the lit node materials
    (`NodeMaterial.setupPosition()`'s third step, after skinning), and
    **`envMapIntensity`**, which `materialEnvIntensity` now reads for a
    material with an environment of its own.
  - `webgpu_reflection_roughness`: the reflector's **`generateMipmaps`**
    (a `LinearMipMapLinear` half-float target whose chain is rebuilt after
    every reflection render, as `finishRender()` does) and
    `textureBicubic` over a reflector (`ReflectorNode::texture`).
  - `webgpu_loader_gltf_dispersion`: **dispersion**. `dispersion` on the
    physical material, the `dispersion` property and `materialDispersion`,
    `getIBLVolumeRefraction`'s loop over three IORs, and
    `KHR_materials_dispersion` in `GltfLoader`.
  - `webgpu_cubemap_dynamic`: a PMREM of a `CubeCamera` target rebuilt every
    frame. `CubeTexture::set_needs_pmrem_update` / `pmrem_version`
    (`needsPMREMUpdate`), set by `CubeCamera::update`, and
    `PmremEnvironment::update` regenerates when the source cube's version
    moved (`tests/pmrem_dynamic_cube.rs`).
- **Web manifests for the Metal-graded pages** (TRS3): the ten graded in
  TRS1 and TRS2 and the four above have `web/manifests/` entries, rows in the
  browser shell, `web/index.html` and the viewer. They are on
  `tools/web_gate.skip` until the web gate has run them, so the README's
  browser cell says so.
- **Three more pages, graded on Metal** (TRS4, `metal_rung!`, each at
  three's own count there; not yet run on Vulkan), each landing with the
  rows it is the evidence for, and each a `three-rs-pages` page:
  - `webgpu_caustics` (0): **`shadow.mapType`** on `LightShadow` (the planar
    shadow's colour target takes its type, so a `HalfFloatType` map keeps
    caustics above 1) and **`castShadowPositionNode`** on the node materials
    (the shadow pass draws a caster there ahead of its `positionNode`;
    `tests/shadow_material_nodes.rs`).
  - `webgpu_textures_2d-array` (0): a **sampled `DataArrayTexture`**.
    `Texture::data_array_r8`, every layer uploaded (one copy per layer, as
    `WebGPUTextureUtils` does; `tests/texture_data_array.rs`), and a
    `NearestFilter` array read with `textureLoad` (three's `isUnfilterable`).
    The page's volume comes zipped, so **`loaders::unzip_sync`** ports
    fflate's `unzipSync` (stored and deflated entries; inflate by
    `miniz_oxide`, MIT / Zlib / Apache-2.0, already in the tree through
    `flate2`; `tests/loaders_unzip.rs`).
    `three_rs::io::read` is public for it: the page reads the archive whole
    (three's `FileLoader` with an `arraybuffer` response) through the
    loaders' seam, so the browser shell's manifest lists it.
- **The web gate passes the seventeen Metal-graded pages** (TRS4): the
  browser shell built for wasm32 and run in headless Chrome on software WebGPU
  (SwiftShader) on the M2 Max, graded by `src/testing/compare.mjs` at three's
  threshold; every page is at or under 0.06%. They leave
  `tools/web_gate.skip`, so the README's browser cell says yes.
  - `webgpu_skinning_instancing` (29, three's own 29): an **instanced
    `SkinnedMesh`**. A page that gives a skinned mesh `isInstancedMesh`, an
    `instanceMatrix` and a `count` gets `count` skinned copies, skinned first
    and instanced second as `setupPosition()` orders them
    (`SkinnedMesh::instance_matrix`, `tests/skinned_mesh_instancing.rs`).
- **Four more pages, graded on Metal** (TRS5, `metal_rung!`, each at
  three's own count there; not yet run on Vulkan), each landing with the
  rows it is the evidence for, and each a `three-rs-pages` page:
  - `webgpu_custom_fog_scattering` (0): **`addons::generators::TreeGenerator`**
    and **`create_tree_material`** (three's `TreeGenerator.js`: the branch
    sweep, parallel-transport rings, pipe-model radii and the bark grain),
    held against three's class under node for its defaults and the page's ten
    trees (`tools/tree_generator_reference.mjs`,
    `tests/addons_tree_generator.rs`); **`math_utils::seeded_random`**
    (`MathUtils.seededRandom`, mulberry32); and `densityFogFactor` over a
    pass's `getViewZ`, mixing a half-resolution `gaussianBlur`.
  - `webgpu_sandbox` (51): six ingredients graded elsewhere on one page.
  - `webgpu_cubemap_adjustments` (32): two equirect PMREMs under one
    environment graph, read along `reflectVector * mat4`, with `hue()` and
    `saturation()`.
  - `webgpu_compute_texture_3d` (0): a 200³ **`Storage3DTexture`** written by
    a kernel and raymarched; see *Fixed* for its dispatch.
- **Two more pages, graded on Metal** (TRS10, `metal_rung!`, where three's
  own frame passes too; not yet run on Vulkan), each a `three-rs-pages` page:
  - `webgpu_animation_retargeting_readyplayer` (5; three 5): a Mixamo dance
    read by `FBXLoader` and a Ready Player Me avatar dancing it, through
    **`addons::skeleton_utils`** (three's `SkeletonUtils.retarget()` and
    `retargetClip()` with every option; `clone()` not ported), held against
    three's module under node (`tools/skeleton_utils_reference.mjs`,
    `tests/skeleton_utils.rs`): the page's calls, an options case, two
    `retarget()` cases and `Skeleton.pose()`, compared value by value.
  - `webgpu_compute_geometry` (0; three 0): **`MeshBasicNodeMaterial::geometry_node`**
    (three's `NodeMaterial.geometryNode`, for a `ComputeNode`:
    `tsl::compute`) runs a kernel with an `onInit` before every draw;
    `tests/renderer_compute_geometry.rs` checks the head at rest, without
    the node, and pulled by the pointer.
- **`webgpu_reflection_blurred`, graded on Metal** (TRS11, `metal_rung!`;
  97 of 100000, three's own 99; not yet run on Vulkan), a `three-rs-pages`
  page, with the rows it is the evidence for:
  - **`reflector( { depth: true } )` and `ReflectorNode::depth_node()`**
    (three's `getDepthNode()`): the mirrored camera's targets carry a
    `DepthTexture`, and the depth node reads it
    (`tests/nodes_reflector_depth.rs`).
  - **`tsl::sample_at( callback, uv )`**: `sample()` keeps its uv, and
    **`hash_blur_node`** blurs a sample node round it, as `hashBlur` does.
  - **`LightObject::color_node`**: three's `light.colorNode`, read by
    `AnalyticLightNode` in place of `color * intensity` for every light but
    a spot light (`tests/lights_color_node.rs`).
- **`webgpu_lightprobes`, graded on Metal** (TRS12, `metal_rung!`;
  0 of 100000, three's own 0; not yet run on Vulkan), a
  `three-rs-pages` page, with the rows it is the evidence for:
  - **`addons::lighting::LightProbeGrid`** (three's `LightProbeGrid`, the
    `WebGPURenderer` grid): `bake()` (and `bake_async()` for a browser)
    renders a half-float cube at every probe, projects it to L2 spherical
    harmonics with the bake shader's own quadrature and packs three's
    `rgba16float` atlas, `nx × ny × 7 (nz + 2)` with its padding slices;
    ranged bakes (`start`, `count`, `pass`) and `bounces` as three's, its
    errors three's messages. The projection runs on the CPU, where three's
    runs on the GPU into a `RenderTarget3D` the port does not have; the
    atlas a material reads is the same (`tests/addons_light_probe_grid.rs`
    holds a probe against `LightProbeGenerator` over the same cube).
  - **`LightProbeGridNode`**: the grid is a light (`LightKind::ProbeGrid`)
    whose node adds the atlas' trilinear read at the world position, offset
    along the normal, to the irradiance, with three's `falloff`.
  - **`addons::helpers::LightProbeGridHelper`**: a sphere at every probe in
    one `InstancedMesh` draw, each shaded by its own probe.
- **`material.geometryNode` other than a `ComputeNode` is a typed error**
  (TRS12): `check_supported()` and `NodeBuilder::try_build()` return
  `Error::UnsupportedNode`, and `render()` skips that material's draws and
  says so once, where the build used to panic inside `render()`
  (`tests/nodes_geometry_node_error.rs`).
- **`webgpu_shadow_contact`, graded on Metal** (TRS13, `metal_rung!`;
  3 of 100000; not yet run on Vulkan), a `three-rs-pages` page, with the
  row it is the evidence for:
  - **`tsl::depth()`**: `ViewportDepthNode.DEPTH`, the fragment's depth from
    its view-space z, perspective or orthographic by the projection matrix
    (three picks by `camera.isPerspectiveCamera` at setup).
- **`BezierInterpolant` and Bézier keyframe tracks** (TRS13, cherry-picked
  from erkamyaman/three-rs abf96e7 and 658cc21 by Kam, MIT; see
  `THIRD_PARTY_NOTICES.md`): three's `BezierInterpolant.js` with per-component
  time handles and its Newton solve, the settings' tangents as
  `BezierHandles` on `KeyframeTrack` (incomplete arrays are
  `Error::InvalidTangents`), carried through trim, shift, scale and optimize,
  so a Bézier clip plays through the mixer; `KeyframeTrack.scale()` keeps full
  precision outside clip import; `js_min` / `js_max` order -0 before +0, and
  `is_power_of_two` / `is_power_of_two_number` follow three's current
  `isPowerOfTwo` (`tests/animation_keyframe_track.rs`,
  `tests/animation_animation_mixer.rs`, `tests/math_math_utils.rs`,
  `examples/bezier_clip.rs`).
- **`webgpu_shadowmap_csm`, graded on Metal** (TRS15, `metal_rung!`;
  0 of 100000; not yet run on Vulkan), a `three-rs-pages` page, with the
  rows it is the evidence for:
  - **`addons::csm::CsmShadowNode`**: three's `CSMShadowNode`
    (`examples/jsm/csm`), given to a directional light as
    `LightShadow::csm`. The uniform, logarithmic, practical and custom split
    schemes; each cascade a copy of the light's shadow with its own map and
    `bias * ( i + 1 )`, fitted to its slice once and moved over it, snapped to
    its texels, every frame; the receiver reads the cascade whose range holds
    its linear view depth (`ShadowMap::Csm`), with three's fade path and a
    VSM blur per cascade (`tests/addons_csm.rs` holds four fits against
    three's own class under node to 1e-9).
  - **`addons::csm::CsmFrustum`**: three's `CSMFrustum`, its vertices from a
    projection matrix, its split by breaks and its move into a camera's space.
- **`webgpu_lights_sunlight`, graded on Metal** (TRS14, `metal_rung!`;
  0 of 100000; not yet run on Vulkan), a `three-rs-pages` page, with the
  rows it is the evidence for:
  - **`addons::lights::SunLight`**: three's `SunLight` (`examples/jsm/lights`),
    parallel rays from its position towards the origin, no target.
  - **Its `SunLightShadow`** (`LightShadow::cascades`, `SunCascades`): two
    cascades by the practical split, a 10% fade band, each fitted to a
    bounding sphere of its slice in light space, snapped to its texels, the
    ceiling raised one shadow range towards the light, the tiles inset by
    the filter radius (`tests/addons_sun_light.rs` holds four fits against
    three's own class under node to 1e-9).
  - **Its `SunShadowNode`**: one depth atlas two maps across, cleared once
    and drawn once per cascade into its tile; the receiver picks and blends
    the cascades by view depth (`ShadowMap::Cascaded`). `VSMShadowMap`
    falls back to PCF with a warning, as three's does.
- **`LightProbeGrid` bakes a `SunLight`** (TRS14): three's `replaceSunLights()`
  / `restoreSunLights()` — a shadow-casting sun is hidden for the bake and a
  `DirectionalLight` fitted to the casters' bounding sphere lights the probes
  in its place, then removed (`tests/addons_light_probe_grid.rs`).
- **`webgpu_generator_building`, graded on Metal** (TRS16, `metal_rung!`;
  0 of 100000; not yet run on Vulkan), a `three-rs-pages` page, with the
  rows it is the evidence for:
  - **`addons::generators::SkyscraperGenerator`**: three's
    `city/SkyscraperGenerator` — footprint, tiers, bays, piers, windows,
    spandrels, cornices, parapets, finials, arcades and storefronts baked
    into one non-indexed geometry with `partId`, `roomCenter` and
    `roomSize` — with `pick_building_color()` and `BUILDING_PALETTE`
    (`tests/addons_skyscraper_generator.rs` holds six towers against
    three's class under node).
  - **`create_skyscraper_material()`** and **`bump_normal()`**
    (`city/CityGeneratorUtils`): the facade's one `MeshStandardNodeMaterial`,
    brick, stone, interior-mapped rooms and shops, AC units and awnings.
  - **`addons::buffer_geometry_utils::merge_geometries()`** and
    **`merge_attributes()`**: three's `mergeGeometries()` /
    `mergeAttributes()` (morph and interleaved attributes refused).
  - **`ShadowNodeMaterial`** (`MeshBasicNodeMaterial::shadow`): the shadow
    catcher, drawn by `lighting_model::ShadowMaskModel`;
    `DirectLightData::shadow_node` gives a lighting model each light's
    shadow factor.
  - **`tsl::to_varying_flat()`**: `varying( … ).setInterpolation( FLAT,
    EITHER )` for any type.
- **`webgpu_lights_clustered`, graded on Metal** (TRS17, `metal_rung!`;
  76 of 100000; not yet run on Vulkan), a `three-rs-pages` page, with the
  rows it is the evidence for:
  - **`Renderer::lighting`** and **`renderer::lighting::Lighting`**: three's
    `renderer.lighting`, a lighting system whose node takes lights out of
    the materials' list, runs once per render and appends its own loop to
    every lit material's `setupLights()` (Phong and the physical models).
  - **`addons::clustered_lighting::ClusteredLighting`** and
    **`ClusteredLightsNode`**: three's Forward+ clustered shading — the
    lights sorted by view depth into two float data textures, a compute
    kernel binning them into 32-pixel tiles by 24 depth slices, each lit
    fragment looping over its own cluster's lights;
    `get_cluster_light_count()` for a debug overlay
    (`tests/addons_clustered_lighting.rs` holds the CPU half against three's
    node under node, bit for bit; `tests/renderer_clustered_lights.rs`
    reads the kernel's lists back against the same binning on the CPU).
  - **`materials::phong::direct_point_light()`**: TSL's
    `directPointLight()`, a point light's direction and attenuated colour.
- **`webgpu_compute_water`, graded on Metal** (TRS29, `metal_rung!`; 0 of
  100000; not yet run on Vulkan), a `three-rs-pages` page: a 128² height
  field rippled by two ping-ponged compute kernels, the cell under the
  mouse pushed down, and a hundred instanced glTF ducks floated on it by a
  third. With the rows it is the evidence for:
  - **`nodes::tsl::instanced_struct_array()`**: `instancedArray( array,
    struct )`, a storage array whose element is a struct
    (`StorageArray::element_member()` reads one member;
    `StructLayout::length()` is `getLength()`); its struct is declared in
    every stage that binds the array.
  - **`Renderer::compute_with_dispatch_size()`**: `renderer.compute( node,
    dispatchSize )`, the workgroup counts given outright.
  - `tests/renderer_compute_water.rs` reads one step of both kernels back
    against the same step on the CPU.
- **`geometries::edges_geometry()`** (TRS29): three's `EdgesGeometry`, the
  edges whose faces meet at more than the threshold angle, held against
  three's own under node segment for segment
  (`tools/edges_geometry_reference.mjs`,
  `tests/geometries_edges_oracle.rs`).
- **`webgpu_reflection`, graded on Metal** (TRS30, `metal_rung!`; 0 of
  100000, three's own frame 0; not yet run on Vulkan), a `three-rs-pages`
  page: a tree of 10350 instanced boxes grown from the seeded
  `Math.random` (after oosmoxiecode's Recursive Tree Cubes), four
  `instancedBufferAttribute()`s on a plain `Mesh` with a `count`, a
  normal-mapped Phong floor whose emissive is a 0.2-scale `reflector()`,
  and the frame blurred along its own linear depth and vignetted with
  `blendOverlay()`. Nothing in the library changed for it.
- **`webgpu_postprocessing_fog` and `webgpu_lightprobes_complex`, graded
  on Metal** (TRS28, `metal_rung!`; 0 and 0 of 100000; not yet run on
  Vulkan), two `three-rs-pages` pages. The fog page draws Lucy (Stanford
  3D Scanning Repository, read from the three.js checkout) in volumetric
  cloud fog marched at 0.4 scale from the scene's depth and upsampled
  along its edges; the other lights two rooms through a doorway with two
  `LightProbeGrid`s whose `falloff` blends them. With the rows they are
  the evidence for:
  - **`nodes::display::rtt_with_options()` and `RttOptions`**: `rtt()`'s
    options (the target's type, `RedFormat` and `resolutionScale`).
  - **The fog page's noise volume** is held byte for byte against three's
    own `createNoise3DTexture()` run under node
    (`tools/postprocessing_fog_reference.mjs`,
    `tests/postprocessing_fog_noise.rs`).
- **`docs/gallery-credits.md`** (TRS28): the author, licence and source of
  every three.js model and texture a gallery image draws, as three.js
  states them, with the images each appears in; `examples/gallery.rs`
  checks every thumbnail's assets have a row.
- **`webgpu_gaussian_splat`, graded on Metal** (TRS26, `metal_rung!`;
  0 of 100000; not yet run on Vulkan), a `three-rs-pages` page at its
  default source, `lion.v3.spz` ("Lion" by Renaud via superspl.at, CC BY
  4.0, read from the three.js checkout), with the rows it is the evidence
  for:
  - **`loaders::SpzLoader` and `loaders::SplatLoader`**: three's SPZ
    (versions 1 to 4, gzip and v4's zstd streams) and `.splat` loaders,
    checked against three's own under node on every splat file the
    checkout ships and five synthetic files (`tests/loaders_splat.rs`).
  - **`addons::gaussian_splat_utils`**: `GaussianSplatUtils.js`, the
    geometry both loaders build (covariance, colour bytes, packed
    spherical-harmonics bands) and its refusals.
  - **`addons::counting_sort::CountingSort`**: three's GPU counting sort
    (`examples/jsm/gpgpu/`), checked on the GPU against its
    `computeCPU()` (`tests/renderer_counting_sort.rs`).
  - **`addons::objects::GaussianSplat`**: instanced screen-space splat
    ellipses, depth-sorted by a `CountingSort`, with their view-dependent
    harmonics from a compute pass; a page calls `update_sort()` /
    `before_render()` where three hooks `onBeforeRender`.
- **`webgpu_volume_caustics`, graded on Metal** (TRS24, `metal_rung!`;
  54 of 100000; not yet run on Vulkan), a `three-rs-pages` page, with the
  rows it is the evidence for:
  - **`materials::volume::VolumeNodeMaterial`** and its
    **`VolumetricLightingModel`**: three's ray-marched volume, the scene's
    point and spot lights (and their shadows, the transmitted colour
    included) gathered at each step of a `Loop` over the `steps` uniform,
    scaled by a `scatteringNode`, falling off by Beer's law and occluded by
    a `depthNode`. The lights are built inside the loop with the ray's
    point as `positionView` (`tsl::with_position_view`, crate-private).
  - **`nodes::display::bayer16()`**: `Bayer.js`'s 16×16 Bayer-matrix
    `textureLoad`, its PNG embedded and uploaded as three's
    `ImageBitmapLoader` does (`imageOrientation: 'flipY'`, `flipY = false`).
  - **`PassOptions::depth_buffer` and `::samples`**: a pass's
    `{ depthBuffer: false }` (a colour-only target) and `{ samples }`
    (its own sample count over the renderer's).
- **`webgpu_tsl_wood`, graded on Metal** (TRS23, `metal_rung!`; 45 of
  100000, three's own frame 45; not yet run on Vulkan), a `three-rs-pages`
  page, with the rows it is the evidence for:
  - **`addons::wood_node_material::WoodNodeMaterial`**: three's procedural
    wood (`examples/jsm/materials/WoodNodeMaterial.js`), with
    `get_wood_preset()`, `WOOD_GENUSES` and `FINISHES`: MaterialX noise
    warps, rings, a `wgslFn` Voronoi and a soft-light mix grown from
    `positionLocal` under a per-material `transformationMatrix`, on a
    clearcoated `MeshPhysicalNodeMaterial`. Each material keeps its own
    uniform cells where three rewrites one shared graph's uniforms per
    object.
- **`webgpu_tsl_vfx_tornado`, graded on Metal** (TRS23, `metal_rung!`;
  38 of 100000, three's own frame 38; not yet run on Vulkan), a
  `three-rs-pages` page. Nothing new in the library: `positionNode` and
  `outputNode` graphs on transparent `MeshBasicNodeMaterial`s, Perlin taps at
  mip 1 and `bloom()` under ACES.
- **`webgpu_animation_retargeting`, graded on Metal** (TRS22,
  `metal_rung!`; 12 of 100000; not yet run on Vulkan), a `three-rs-pages`
  page. Nothing new in the library: `SkeletonUtils.retargetClip()` glTF to
  glTF with a `names` map and `localOffsets`, a `reflector()` floor and a
  `blendDodge` background with a layout `Fn` (`lightSpeed`).
  `tests/skeleton_utils.rs` gains the page's calls as a `gltfPage` case
  against three's module under node.
- **`webgpu_backdrop_water`, graded on Metal** (TRS20, `metal_rung!`;
  4 of 100000; not yet run on Vulkan), a `three-rs-pages` page, with the
  rows it is the evidence for:
  - **`nodes::tsl::{voronoi2d, voronoi3d, voronoi_hash2d,
    voronoi_hash3d}`**: `voronoiNoise.js`'s animated Voronoi noise, each a
    layout `fn` gated against three's own dump of the page
    (`tests/nodes_display_wgsl.rs`, found by signature through a new
    `Region::Signature`).
  - `linearDepth` and `viewportLinearDepth` get their first graded page.
  - `tests/webgpu_backdrop_water_page.rs` holds the page's CPU half to what
    three's page logged under the harness: the balls' `Object3D` ids (16 to
    115), their seeded rotations and the camera after two auto-rotation
    steps.
- **`webgpu_lights_dynamic`, graded on Metal** (TRS18, `metal_rung!`;
  0 of 100000; not yet run on Vulkan), a `three-rs-pages` page, with the
  rows it is the evidence for:
  - **`addons::dynamic_lighting::DynamicLighting`** and
    **`DynamicLightsNode`**: three's batched lighting system on
    `renderer.lighting` — ambient, directional, point, spot and hemisphere
    lights that cast no shadow leave the materials' list for fixed-size
    uniform arrays and a count, one loop per type, so adding or removing a
    light rebuilds no program (`tests/addons_dynamic_lighting.rs` holds every
    array against three's five data nodes under node;
    `tests/renderer_dynamic_lights.rs` draws every type through the loops
    against the built-in lights and counts the builds a light costs).
  - **`tsl::UniformArray::element_vec4()`**: `.element( i )` on a `Vector4`
    array with a node index, the whole padded element.
- **`webgpu_lights_clustered`'s heat overlay at a 2x pixel ratio** (TRS18):
  `resize()` hands the overlay the drawing buffer's size, so a host drawing
  at another pixel ratio than the page's no longer builds it over a grid the
  first frame replaces.
- **`webgpu_shadowmap_array`, graded on Metal** (TRS19, `metal_rung!`;
  0 of 100000; not yet run on Vulkan), a `three-rs-pages` page, with the
  rows it is the evidence for:
  - **`addons::tile_shadow::TileShadowNode`** (`LightShadow::tile`):
    three's tiled shadow map, a directional light's shadow camera split
    into tiles, each rendered into one layer of an array depth texture
    and read back through `.depth( layer )`, the receiver keeping the
    darkest (`tests/renderer_tile_shadow.rs` holds 2 x 2 tiles to one
    map twice as wide).
  - **`DepthTexture::new_array`** and **`set_compare_function`**: array
    layers (`texture_depth_2d_array`) and the comparison sampler's
    function; **`tsl::shadow_map_compare_layer`** reads a layer.
- **A `BatchedMesh` casts shadows** (TRS19): the shadow pass draws its
  instances, after running its `onBeforeRender()` with the main camera,
  and **`BatchedMesh::compute_bounding_sphere`** (three's
  `computeBoundingSphere()`) is what the frustum test culls it by.
- **`vertexColors` on a geometry without colours** (TRS19) skips the
  colour multiply, as three's `setupDiffuseColor()` does; it read the
  missing attribute as zero and drew black.
- **`webgpu_tsl_procedural_terrain`, graded on Metal** (TRS21,
  `metal_rung!`; 0 of 100000; not yet run on Vulkan), a `three-rs-pages`
  page: a plane lifted in its `positionNode` by a warped MaterialX noise
  elevation, its normal passed in a `varying`, over transmissive water,
  with the page's terrain drag as `pointer_move()` / `pointer_down()` /
  `pointer_up()` (`tests/renderer_procedural_terrain_drag.rs`).
- **`webgpu_geometry_loft`, graded on Metal** (TRS21, `metal_rung!`; 0 of
  100000; not yet run on Vulkan), a `three-rs-pages` page, with the row it
  is the evidence for:
  - **`addons::loft_geometry::loft_geometry`**: three's `LoftGeometry`, a
    surface skinned through cross sections with arc-length uvs, a smooth
    closed seam and flat caps (`tests/addons_loft_geometry.rs` replays
    three's own class, run under node by
    `tools/loft_geometry_reference.mjs`).
- **`tsl::with_material_side()` is public** (TRS21): a page that builds its
  own `normalNode` over `normalView` for a `DoubleSide` or `BackSide`
  material builds it in this scope, so its back faces flip as three's
  `negateOnBackSide()` does.
- **The curvature graft** (TRS11): `three-rs-controls` 0.3.0, Tom O'Neill's
  unmerged upstream PR #348, merged into the fork with his three commits
  kept; see its section below.
- **`Object3D::on_update_matrix_world`** (TRS10): a class's
  `updateMatrixWorld()` override, run by `ObjectRef::update_matrix_world`
  before the node's own update. `SkeletonHelper` installs one, so the scene
  graph's update redraws it from the bones' current pose as three's does
  (`SkeletonHelper` is Present).
- **`.bones[ name ]` tracks** (TRS10): `SceneResolver` binds
  `PropertyBinding`'s `bones` object name to a bone of the node's skeleton,
  by name or by index, as `PropertyBinding.bind()` does.
- **One more page, graded on Metal** (TRS9, `metal_rung!`, where three's
  own frame passes too; not yet run on Vulkan), a `three-rs-pages` page:
  `webgpu_materials_sss` (31): **`loaders::FbxLoader`** (three's
  `FBXLoader`, binary and ASCII, into the port's meshes, skinned meshes,
  bones, lights, cameras, Phong and Lambert materials and clips; held
  against three's loader under node over every FBX file the checkout ships
  and a synthetic ASCII file, `tools/fbx_reference.mjs`,
  `tests/loaders_fbx.rs`; NURBS curves refused by name) and
  **`MaterialKind::Sss`** (three's `MeshSSSNodeMaterial`:
  `MeshBasicNodeMaterial::sss` and the six `thickness_*_node` fields;
  `SSSLightingModel`'s translucency term in the physical direct flow).
- **`BufferAttribute::name`** (TRS9): three's `BufferAttribute.name`,
  carried by `copy()` and `clone()`; `FBXLoader` names its morph targets
  with it.
- **`three_rs_pages::film_orbit_against`** (TRS9): the page's own orbit run
  backwards, for `webgpu_volume_cloud`, whose cloud turns the way
  `autoRotate` does: a film orbiting with it cancelled the turn.
- **Two more pages, graded on Metal** (TRS8, `metal_rung!`, where three's
  own frame passes too; not yet run on Vulkan), each a `three-rs-pages` page:
  - `webgpu_lines_fat_wireframe` (58; three 58): core
    **`geometries::wireframe_geometry`** (three's `WireframeGeometry`),
    **`LineSegmentsGeometry::from_wireframe_geometry`**,
    **`addons::lines::WireframeGeometry2`** and the WebGPU
    **`addons::lines::Wireframe`** with `compute_line_distances()`.
  - `webgpu_lights_ies_spotlight` (0; three 0):
    **`loaders::IesLoader`** (three's `IESLoader` and its `IESLamp`, half
    float, float and byte textures, held against three's loader under node,
    `tools/ies_reference.mjs`, `tests/loaders_ies.rs`) and
    **`IesSpotLight`** (`LightObject::ies_map`; `IESSpotLightNode`'s
    attenuation in the spot light's direct flow).
- **`three_rs_pages::Page::film`** (TRS8): one step of a film-only camera
  path for a host filming a page that moves only under the user's controls
  (the page's own `OrbitControls` turned by `autoRotate`, or its own
  `film()`: `webgpu_lensflares`' `FlyControls`,
  `webgpu_custom_fog_scattering`'s `FirstPersonControls`,
  `webgpu_materials_displacementmap`'s circling camera). Never called for a
  graded frame.
- **Three more pages, graded on Metal** (TRS7, `metal_rung!`, each under
  the grader's limit there, where three's own frame passes too; not yet run
  on Vulkan), each a
  `three-rs-pages` page:
  - `webgpu_particles_soft` (0; three 0), see *Fixed*.
  - `webgpu_lensflares` (15; three 15): **`addons::objects::LensflareMesh`**
    and `LensflareElement` (three's `LensflareMesh.js`): the mid-pass
    framebuffer-patch copies, the occlusion quad and the elements faded by
    the occlusion texels, recorded by the renderer ahead of the mesh's draw.
  - `webgpu_materials_lightmap` (54; three 0): **`loaders::ObjectLoader`**
    (three's `ObjectLoader` and `MaterialLoader` for the object format's
    buffer geometries, textures, four mesh materials and plain objects;
    anything else refused by name), `groups` in `BufferGeometryLoader`, and
    **`lightMap` on Phong, Lambert and Toon** (`setupLightMap()`'s
    irradiance) with Phong's **`specularMap`** scaling the direct lobe.
- **Two more pages, graded on Metal** (TRS6, `metal_rung!`, each at or
  under three's own count there; not yet run on Vulkan), each landing with
  the rows it is the evidence for, and each a `three-rs-pages` page:
  - `webgpu_materials_envmaps_groundprojected` (0; three 3):
    **`addons::grounded_skybox`** (three's `GroundedSkybox` mesh, held
    against three's class under node, `tools/grounded_skybox_reference.mjs`,
    `tests/addons_grounded_skybox.rs`) and **`get_ground_projected_normal`**
    (the TSL `getGroundProjectedNormal` the page reads).
  - `webgpu_lights_spotlight` (1; three 1): **`SpotLight.map`**
    (`LightObject::map`, read along `lightProjectionUV` inside the light's
    frustum, `tests/lights_spot_map.rs`) and **`loaders::PlyLoader`**
    (three's `PLYLoader`: ASCII and binary of both endians, face lists,
    texture coordinates, colours, the name mappings and custom attributes,
    held against three's loader under node, `tools/ply_reference.mjs`,
    `tests/loaders_ply.rs`).
- **`addons::soft_particles`** (TRS6): three's `softParticles()` and its
  `contrastCurve`. Its page, `webgpu_particles_soft`, is ported as an
  example and not yet graded (250 of 100000 where three is 0).
- **The web gate passes the twenty-one Metal-graded pages** (TRS5): the
  seventeen of TRS4 and the four above, in headless Chrome on SwiftShader on
  the M2 Max at three's threshold; the worst is 0.06%
  (`webgpu_tonemapping`), the new four 0.00%, 0.00%, 0.04% and 0.00%.
- **`addons::skeleton_utils::clone`** (TRS25): three's `SkeletonUtils.clone()`.
  The tree is cloned and every `SkinnedMesh` in it is bound to a new
  `Skeleton` over the copy's own bones, with the source's `boneInverses` and
  `bindMatrix`, so a mixer on the copy poses the copy alone. The
  `tests/skeleton_utils.rs` `clone` case holds it against three's module
  under node (the Soldier cloned, moved, turned and posed by its own mixer:
  names, bones, bind matrices and bone matrices, value by value).
  `SkeletonUtils` is Present.
- **`webgpu_compute_particles_snow`, graded on Metal** (TRS25,
  `metal_rung!`; 6 of 100000, three's own frame 6; not yet run on Vulkan),
  a `three-rs-pages` page: a hundred thousand instanced flakes from two
  compute kernels, settling on a height map rendered each frame through
  `scene.overrideMaterial` (which now takes the source's `positionNode`,
  see *Fixed*), with a teapot `pass()` over a bare mesh blurred for a glow.
- **`webgpu_compute_particles_rain`, graded on Metal** (TRS27,
  `metal_rung!`; 8 of 100000, three's own frame 8; not yet run on Vulkan),
  a `three-rs-pages` page: fifty thousand raindrops from two compute
  kernels, streaks turned to the camera by `billboarding()`, ripples where
  they land on a height map of the box and the monkey rendered from above
  through `scene.overrideMaterial` each frame. Both kernels are held against
  three's WGSL (`tests/nodes_compute_rain_wgsl.rs`).
- **`MeshPhysicalMaterial.retroreflectivity`** (TRS27, three r187): the
  material field, `materialRetroreflectivity` and the `Retroreflectivity`
  property; above 0, the direct light's Fresnel and GGX lobe and the
  environment's radiance are mixed towards their values about the view
  direction (light returned towards its source). `tests/materials_retroreflection.rs`
  holds the WGSL against three's; at 0 the material builds as before.
- **`webgpu_materials_retroreflection`, graded on Metal** (TRS27,
  `metal_rung!`; 0 of 100000, three's own frame 0; not yet run on Vulkan),
  a `three-rs-pages` page: retroreflective cone bands under a flashlight on
  the camera, wet MaterialX asphalt with a hash-blurred reflector, a night
  city baked by `PMREMGenerator.fromScene`, a faint bloom.
- **`GltfLoader::scene_resolver_for`** (TRS25, after upstream #375 by
  erkamyaman): a resolver rooted at any object of the loaded tree, for a
  mixer on a sub-tree.

### Changed

- **`InstancedBufferGeometry.instanceCount` is set through `&self`**
  (TRS68): `set_instance_count(&self, Option<usize>)` and the getter
  `instance_count()`, the count behind a `Cell` (the field is no longer
  public), for `drawRange`'s reason below: three draws a fat line to a value
  by setting `instanceCount` on the shared geometry every frame. Every reader
  (the renderer's instance count, the fat lines' geometry and raycast, the
  Gaussian splat geometry, the drawindirect example) uses the getter or the
  setter; the values are the same.

- **`BufferGeometry.drawRange` is set through `&self`** (TRS67):
  `set_draw_range(&self, start, count)` and the getter `draw_range()`, the
  range behind a `Cell` (the field is no longer public). A geometry is
  shared as `Rc<BufferGeometry>` and the renderer holds a `Weak` on it, so a
  range set every frame (three sets `drawRange` on the shared object) could
  only be set through `Rc::make_mut`, which moves the geometry away from that
  `Weak`: the renderer swept it and uploaded it again on every set. Every
  reader (the renderer's draw, `Mesh`, `InstancedMesh`, `SkinnedMesh`,
  `Line` and `Points` raycasts) reads the getter; the values are the same.

- **Per-pass MSAA follows three** (#327; ported from upstream
  oneilltomhq/three-rs PR #390 by Kay0k1, MIT, in TRS63). The fork has had
  `PassOptions.samples` since TRS24; it now rounds as
  `WebGPUUtils.getSampleCount()` does (below 4 is single-sampled, 4 and
  over is 4) at construction, at the build-time sync and before the pass
  renders. A `DepthTexture` records the target that produced it: a target
  given an unowned depth texture adopts it and moves its multisample flag
  with its own count, while a shared one stays its producer's, and a pass
  rendering into another pass's depth texture at a different count is
  refused by name before wgpu would refuse the pass. The SSAA accumulator
  is `pass( …, { samples: 0 } )`, so an antialiased renderer no longer
  makes it 4x at the build-time sync. Tests from the PR:
  `renderer_mrt`'s `pass_samples_override_the_renderer` (both colour
  attachments of an MRT pass resolve partial edge coverage only at 4x, and
  its depth binds multisampled only then, on a plain and an antialiased
  renderer) and unit tests in `pass.rs` and `ssaa_pass.rs`.
- **`RenderList.transparentDoublePass` is marked at projection time**
  (#329; ported from upstream oneilltomhq/three-rs PR #389 by Kay0k1, MIT,
  in TRS62). Each render item records whether its own material, per
  geometry group, needs the double pass, and
  `RenderList::transparent_calls()` yields `_renderTransparents()`' calls:
  every double-pass back face, then the whole transparent list with those
  items front-sided. The draw order is the one TRS49 introduced, now
  without a per-frame scan of the list for each item. PR #389's tests come
  with it: `tests/transmission_frames.rs` (six glass spheres, overlapping,
  nested and with `transparent = false`, against products of their
  colours), the pass order and draw counts in
  `tests/renderer_render_hooks.rs`, a per-group render-list test and the
  dump page `tools/dump-pages/transmission_double_pass.html`. Ours,
  `tests/transmission_panes.rs`, shows the far pane's back face through a
  nearer pane.
- **Video frames reach the GPU with no copy** (TRS53): AVFoundation's
  frames stay in their IOSurface-backed `CVPixelBuffer`s
  (`VideoDecoder::keep_surfaces`, `VideoFrame::surface`, `VideoSurface`)
  and `VideoSurface::textures` makes Metal textures over the same memory
  (`CVMetalTextureCache`, handed to wgpu through its Metal hal,
  `create_texture_from_hal`): luma `r8unorm` and chroma `rg8unorm` for the
  planes, `bgra8unorm` for RGBA. `Texture::set_surface` takes such a frame;
  the renderer puts it into the texture it already has in one GPU pass
  (`textureLoad` at the row `flipY` puts there, RGBA order, alpha 1,
  written through an untagged view when the texture is `rgba8unorm-srgb`), so
  the texture holds exactly the texels `set_data` would have uploaded, and
  `info.build.textures_shared` counts it. `VideoTexture` asks its element
  for surfaces, so the three video pages take the new path; the copy path
  stays behind the same trait (`keep_surfaces` defaults to false, and a
  device that cannot share the buffer gets `VideoSurface::to_bytes`
  uploaded). `tests/video_zero_copy.rs` holds the two paths to each other
  byte for byte, every frame of the fixture: the planes read back from the
  GPU, and the texture through the renderer. On the M2 Max, a 1080p frame's way from the
  decoder into the texture (medians over 120 frames, the draw itself
  subtracted) goes from 3.29 ms (1.63 ms copying the pixel buffer out,
  1.66 ms flipping and uploading) to 0.11 ms.
- **The web gate no longer loads the pages `tools/web_gate.skip` lists**
  (TRS59): it keeps each one's row and reason but opens no page for it, so
  the two video pages, which the browser build cannot decode, stop costing
  the 300 s timeout each on every run. `--run-skipped` loads and grades them
  as before, still without failing on them. `web/build.sh` (and the CI and
  Pages workflows' copy of its line) reads the wasm-bindgen pin with a sed
  script BSD sed accepts too (`q;}`), so a Mac without GNU sed first on its
  PATH builds the shell. `tests/web_tooling.rs` holds both: a stand-in
  puppeteer that records every page the gate opens, and build.sh run under
  `/usr/bin/sed`.

- **`LightProbeGrid` bakes on the GPU** (TRS47), as three's does: each
  probe's cube is projected to L2 spherical harmonics by a fragment pass
  and repacked into the atlas, now a RenderTarget3D
  (`LightProbeGrid::render_target`), where the port read every cube back
  and projected it on the CPU. `probe_coefficients` takes the renderer and
  reads the atlas back; `bake_async` is `bake`.

- **A kernel opens the next node frame** (TRS44): three's animation loop
  calls `nodeFrame.update()` before each callback, so a `compute()` before
  the render reads the new frame's `deltaTime`, `time` and `frameId`; the
  port opened frames on renders only. A kernel at a later clock reading than
  the last frame's now opens the next frame and the render joins it
  (`tests/renderer_compute_delta_time.rs`). Graded frames, taken on a
  frozen clock, do not move.

- **Dependencies** (TRS41): basisu 0.1.0 to 0.1.1, draco-core 2.5.1 to
  2.6.0, image-webp 0.2.4 to 0.2.5, in Cargo.lock only (upstream's
  dependabot #386, #385, #387; the manifest's ranges already allow them).
  Proof for basisu: `tests/ktx2_loader.rs` and `webgpu_loader_texture_ktx2`'s
  canvas-only grade (0 of 100000), both on the M2 Max.
- **`webgpu_reflection_blurred` grades 99 on Metal, three's own count**
  (TRS30): it scored 97 until TRS26's d8c1069 (the entry below), which
  negates the page's background `normalWorld` for its `BackSide` material
  as three's `setupNormal()` does; the 99 frame's top band is lit as in
  three's reference, where the 97 frame's was black.
- **A page's `normalNode` reads its material's side when it builds**
  (TRS26): `negateOnBackSide()` built outside every material scope (a
  page's `bumpMap()` or `normalMap()` for a `BackSide` or `DoubleSide`
  material) is deferred to the build, where it reads the material's `side`
  and `flatShading` as three's does, instead of taking the front's branch.
  `webgpu_geometry_loft` no longer wraps its three bump nodes in
  `tsl::with_material_side()` and still grades 0; inside a scope nothing
  changed, and no committed WGSL dump moved (`docs/nodes.md` §68.9).
- **Metal on every Apple target** (TRS8, after upstream #366 by
  erkamyaman): `three_rs::BACKENDS` is `METAL` on `target_vendor =
  "apple"` (iOS as well as macOS), wgpu's `metal` feature is keyed the same
  way, and the `heli` demo takes `BACKENDS` instead of naming Vulkan (it
  panicked on a Mac). `tests/renderer_backends.rs` refuses a device that
  names a backend of its own.
- **One `Renderer::render`, whatever holds the camera** (#356): `render`
  takes `&Scene` and any `IntoSceneCamera` — `&mut camera` as before, or
  `&camera` for the `Rc<RefCell<_>>` a page gave to `pass( scene, camera )`.
  A page whose main render shares its camera with a pass (`webgpu_portal`)
  passes the `Rc` it has; the `render_shared` the portal branch added for
  that, and the crate-internal `render_nested`, are gone. A shared camera
  that is borrowed by anything other than an outer render of the frame now
  panics at `render()` with a message, instead of inside a pass's draw.
  `render(&mut scene, &mut camera)` still compiles; clippy's
  `unnecessary_mut_passed` asks for `&scene`. `docs/api.md` decision 14.
- **Duplicate glTF names start at `_1`** (TRS25, after upstream #375 and
  #379 by erkamyaman): the second node named `jaw` is `jaw_1`, not `jaw_2`,
  as three's `createUniqueName()` counts. Names are now reserved in three's
  order — each scene and its node tree first, then the animation targets,
  then the meshes in the order they are loaded — so a duplicate gets the
  suffix three gives it; an unnamed node takes its single primitive's name
  (`mesh_<index>` when the mesh has none), a multi-primitive mesh's
  children are named one unique name each, and a mesh used by several nodes
  names each use `<name>_instance_<n>`. `tests/gltf_loader.rs` holds the
  names against three's loader under node over five documents
  (`tools/gltf_names_reference.mjs`). Update lookups that depend on the old
  suffixes.

### Fixed

- **Basic environment reflections** (#328; ported from upstream
  oneilltomhq/three-rs PR #388 by Kay0k1, MIT, in TRS61) use the geometry
  normal adjusted for the material's side, as
  `MeshBasicNodeMaterial.setupNormal()` does. Normal and bump maps, their
  scales, `normal_node` and `flat_shading` have no effect on the
  reflection, and Basic's field table no longer reads them.
  `materials::fields` holds both WGSL stages to three's dump
  (`tools/dump-pages/basic_env_normal.html`, from the PR) and
  `tests/renderer_basic_env_normal.rs` draws it: with a normal map every
  pixel equals the frame without, front and back.

- **`Object3D.rotation` and `Object3D.quaternion` kept in step** (TRS56), as
  three's `Euler` and `Quaternion` `onChange` callbacks keep them: a direct
  write to `rotation` (`rotation.set()`, `rotation.y = …`, `+=`,
  `rotation.copy()`, `rotation.order = …`) now reaches the quaternion
  `updateMatrix()` composes from, so it turns the object; before, only
  `set_rotation()` did, and every page that wrote the field had to be
  rewritten through it (TRS13, TRS21, TRS27, TRS29). A direct quaternion
  write (a camera's `lookAt()`, `quaternion.set()`) reaches the Euler the
  same way. The callbacks run late, at `updateMatrix()`,
  `updateMatrixWorld()` and the start of every `Object3D` method that reads
  either field (`Object3D::sync_rotation_and_quaternion`, public, for a
  caller that reads one field right after writing the other); if both were
  written since, the quaternion wins. `Object3D` gains a crate-private
  field, so it can no longer be built with a struct literal outside the
  crate (`Object3D::default()` and `..Default::default()` inside it are
  unchanged). `tests/core_object3d_rotation_sync.rs` holds ten scripts
  against three's own `Object3D` under node
  (`tools/object3d_rotation_reference.mjs`).
- **A `webgl_*` page's antialiased canvas** (TRS58):
  `Renderer::set_webgl_output` draws the canvas as `WebGLRenderer` does with
  its default `outputBufferType` (`UnsignedByteType`): every material, the
  background's too, tone maps and encodes its own fragments into an `RGBA8`
  multisampled frame buffer target, the clear colour is encoded and not tone
  mapped, and the output pass only copies. `WebGPURenderer`'s way, which the
  port keeps without the flag, resolves linear samples and tone maps the
  average; on an edge between an HDR surface and a dark one the two differ by
  up to 242 steps. This was all of the gap between three's own two renderers
  on `webgl_loader_gltf_instancing` (509 of 100000 with antialias, 2 without;
  `tools/instancing_factor_compare.mjs`). `tests/renderer_webgl_output.rs`
  holds four HDR quads under ACES to three's WebGL frame (0 pixels at three's
  threshold, RED 1501) and, without the flag, to its WebGPU frame. The four
  `webgl_*` pages set it.
- **A normal map with no tangents under WebGL's raster convention** (TRS58):
  the y-flipped scene pass of `set_webgl_raster` now draws through a fragment
  module that takes `dFdy()` without `WGSLNodeBuilder`'s `-`
  (`flip_fragment_dpdy`), since that pass's `dpdy` already runs up the canvas;
  with it, every derivative tangent frame flipped and a normal map tilted the
  other way. ANGLE corrects `dFdy` the same way on the flipped canvas it
  draws on Metal. `tests/renderer_webgl_derivatives.rs` holds three quads with
  a tilted normal map under `MeshNormalMaterial` to three's frame drawn both
  ways (RED 85522 pixels at three's threshold). Before it, a `webgl_*` page
  drew a normal map on a mesh with no tangents leaning the other way from the
  same page without the flag.
- **An `EXT_mesh_gpu_instancing` mesh's `normalScale`** (TRS58): three's
  `GLTFMeshGpuInstancing.createNodeMesh` runs the `InstancedMesh` it builds
  through `assignFinalMaterial` a second time, and for a geometry with no
  tangents that clones the material again and flips `normalScale.y` back, so
  three's instanced mesh draws with `( 1, 1 )` where the same mesh
  uninstanced has `( 1, -1 )`. The port flipped it once. This was the port's
  own part of `webgl_loader_gltf_instancing`'s gap: its 64 helmets' normal
  maps leaned the other way along the bitangent, 319 of 100000 off both of
  three's frames with antialias off, 1 with the scale flipped back and 0 for
  one helmet loaded uninstanced. `tests/gltf_normal_scale.rs` holds both
  DamagedHelmet files to three's loader under node
  (`tools/gltf_normal_scale_reference.mjs`).
- **A lit material with nothing to light it** (TRS54) is black plus its
  emissive, as three draws it: `NodeMaterial.setupOutgoingLight()` is `(
  this.lights === true ) ? vec3( 0 ) : diffuseColor.rgb`, and
  `setupLighting()` keeps it when there is no light and no material lighting
  (environment, light map, AO, GI context). The Standard flow used the
  diffuse colour there, so an unlit `MeshStandardNodeMaterial` drew white;
  the Phong family built an empty lighting chain, black but not three's
  program, and now builds it under three's condition. Held to three's own
  dump and frame of `tools/dump-pages/lit_materials_unlit.html` (Lambert,
  Phong with an emissive, Toon and two Standards) by
  `tests/materials_no_lights.rs`. TRS49 had recorded the divergence the
  other way round (three's unlit Lambert white); `tests/gi_context.rs` now
  asserts three's black for its unlit and transparent quads.
- **Two transmissive `DoubleSide` objects** (TRS49) are drawn as three's
  `transparentDoublePass` draws them: every such object's back side first,
  farthest first, then the whole transparent list with them `FrontSide`.
  The port drew each one's back and front before the next, so a nearer
  object's front read a viewport copy without its own back side
  (`tests/renderer_transmission_double_pass.rs`; the honey ball of
  `webgpu_loader_materialx`).
- **`inverseSqrt` of a vector** (TRS48): it was typed `f32` whatever its
  input, so `inverseSqrt( vec4( … ) )` declared an `f32` and dropped the
  swizzle after it; it is typed as its input now.

- **A pass into a `RenderTarget3D` in the browser** (TRS47): wgpu 30's
  WebGPU backend drops `depthSlice` from a colour attachment, and Chrome
  refuses a 3D attachment without one, so the GPU light-probe bake failed
  `webgpu_lightprobes` and `webgpu_lightprobes_complex` on the web gate.
  There, a pass into a slice now draws into a 2D texture of the slice's size,
  copied in from the slice before the pass and back out after it
  (`src/renderer/slices.rs`); native backends draw into the slice itself, as
  before. A test forces the route on native and holds every atlas slice to
  the direct bake. wgpu 31 sets `depthSlice`, so the round that moves to it
  retires the route.

- **`tools/dump-webgpu.mjs` failed three's async pipelines** (TRS47): three
  r187 reuses one pipeline descriptor and resets it as soon as
  `createRenderPipelineAsync` returns, and the spy read it in the promise's
  callback, so three's frame of `webgpu_loader_materialx` lost every
  MaterialX ball. The spy now reads the descriptor first.

- **`deltaTime` and `frameId` in a compute kernel** (TRS42): three's
  render-group clock uniforms update from the `NodeFrame` on each render
  id, `compute()` included, so a kernel reads the frame's own values. The
  port's compute path bound only `time` and left both at 0:
  `webgpu_tsl_vfx_linkedparticles`' particles never moved or aged, and
  `webgpu_compute_particles_rain`'s ripples never grew
  (`tests/renderer_compute_delta_time.rs`, red first).
- **A signed `textureStore()` coordinate** (TRS42): three builds the
  coordinate as a `uvec2` / `uvec3` whatever its own type, so an `ivec2(
  … )` is converted whole, `vec2<u32>( vec2<i32>( … ) )`; the port spliced
  any join's parts into the `vec2<u32>`, and `vec2<u32>( i32( … ), … )`
  failed naga's validation (`webgpu_compute_texture_pingpong`'s blur
  kernel; `an_ivec2_store_coordinate_is_converted_whole`, red first).

- **A glTF clip keeps its file name** (TRS40): `GltfLoader` passed each
  animation's name through `sanitizeNodeName`, so `Step Scale` loaded as
  `Step_Scale`; three's `loadAnimation` names the clip as the file does. Found
  by `tests/gltf_extensions.rs` on the Khronos `InterpolationTest`.

- **`webgpu_volume_caustics`'s documented grade** (TRS37): 64 of 100000 on
  the M2 Max since TRS26's d8c1069 (a page's `normalNode` reads its
  material's side), found by grading trunk's commits from TRS25 to TRS35;
  the docs had kept TRS24's 54.
- **A mapped spot light's shadow outside its map** (TRS37): three builds the
  shadow inside `setupDirect()`'s `inSpotLightMap` arm and keeps its var for
  the other arm, so outside the map's frustum the shadow is what the var last
  held; the port held a fresh shadow there. It now holds it in a
  private var assigned inside the frustum (`webgpu_volume_lighting`'s
  apex, 474 pixels).
- **The fog over a material with a `vertexNode`** (TRS38): in the fragment
  stage `positionView` is rebuilt from the interpolated clip-space position,
  as three's `Position.js` does when `material.vertexNode` is set, so the fog
  reads where the vertex node put the surface rather than where
  `positionLocal` is (`webgpu_compute_birds`' birds were all one grey);
  `tests/renderer_vertex_node_fog.rs`.
- **One draw under two programs keeps two sets of buffers** (TRS38): a draw's
  per-draw buffers are keyed by its program too, as a kernel's are, so the
  scene background an MRT pass draws and the one a plain pass draws no longer
  share a slot whose group sizes differ (`webgpu_deferred` made a bind group
  on its second frame once the MRT background read
  `cameraProjectionMatrixInverse`).
- **`VolumeNodeMaterial`** (TRS35): the ray's point overrides
  `positionWorld` as well as `positionView`, so a spot light's `map` or an
  IES profile inside the volume is projected from the ray, not from the
  box's surface.
- A compute kernel that reads a `uniformArray()` (TRS36): the compute path
  bound every `BufferNode` as a storage buffer, so a kernel reading a
  `uniformArray` (declared `var<uniform>`, as three declares it) failed
  wgpu's bind group validation. It now takes the render path's uniform
  buffer; `tests/renderer_compute_uniform_array.rs`.
- **A volume's plain `texture3D( map, uvw ).r` in a fragment** (TRS28)
  stored the `vec4` fetch in its `f32` var, which naga refuses; the fetch
  is narrowed to `.x` now, as a 2-D map's is and the volume's `.level()`
  tap already was (`tests/nodes_texture_wgsl.rs`).
- **`webgpu_lights_phong`'s lights orbit at half speed** (TRS24), as the
  page's `lightTime = time * 0.5` has them; the port read `time`. The graded
  frame is at time 0, where both agree; the e2e rung now also checks a light
  at 2 s. From erkamyaman/three-rs faa2628 (Kam, oneilltomhq/three-rs#382),
  MIT; see THIRD_PARTY_NOTICES.md.
- **`scene.overrideMaterial` over opaque objects** (TRS13): three sets the
  override's `transparent` from its source with an `||` chain that ends on
  `null`, not `false`, for an opaque source, so its pipeline keeps the
  fragment alpha and NormalBlending while the `=== true` tests still read
  it as opaque. The port drew the override as an opaque material with alpha
  forced to 1. It now carries the same null through
  `materials::apply_scene_override()`; this is where
  webgpu_shadow_contact's fade lives (4035 to 530 of 100000).
- **A turn written to `rotation` alone** (TRS13): three's Euler `onChange`
  refreshes the quaternion the matrix is composed from; the port's public
  field does not, so `webgpu_shadow_contact`, `webgpu_mrt_mask` and
  `webgpu_tsl_earth` now turn through `set_rotation()` (the latter two
  never turned in the viewer or the browser; their graded frames, at a
  delta of 0, are unchanged).
- **The LUT and OBJ oracles on Apple silicon** (TRS13, erkamyaman/three-rs
  afd8c61 by Kam): `loaders_lut::three_dl_quirks_match_three` and
  `loaders_obj::synthetic_inputs_match_three` failed on aarch64 because the
  oracles were made on x86-64, whose default NaN carries the sign bit. Only
  that one NaN (0 / 0 in the all-zero 3dl table, -inf - -inf in the malformed
  OBJ face normal) is compared sign-free now, and two tests hold that no
  other bit pattern is touched. `tools/prepare-treemap.mjs` fetches the
  treemap input of the sdf-text d3 cases by checksum.
- **A reflector read only through its depth node** (TRS11) was dropped from
  the reflector registry, which counted samplers of the colour texture
  alone, and its depth was never rendered; it now counts the depth
  texture's too.
- **`Skeleton::pose()` under a non-bone parent** (TRS10): a bone whose
  parent is not a bone (the skeleton's root under the skinned mesh's group)
  takes its bind matrix as its local matrix, as three's `pose()` does
  (`bone.parent && bone.parent.isBone`); the port took the parent's world
  matrix whatever the parent was.
- **`webgpu_materials_lightmap` now draws with MSAA** (TRS9; 54 → 0 of
  100000, three's own 0): three's page asks for `{ antialias: true }`, and
  the port's example built its renderer with the defaults. The 54 pixels
  were all on the big box's silhouette against the sky; the light-map term
  itself was never off.
- **`webgpu_morphtargets_face` moves** (TRS8): a glTF animation track now
  names an unnamed target node by its uuid, as `GLTFLoader` does (`object.name
  ? object.name : object.uuid`), and `SceneResolver::find_node` matches
  `uuid` beside `name`, as `PropertyBinding.findNode` does. facecap's head is
  an unnamed node, so its weights track was `.morphTargetInfluences`, which
  binds the mixer's root: the 52 blend shapes never moved, and the graded
  frame could not show it. A `weights` channel also gets three's
  `collectMorphTargets` (one track per sub-mesh of a multi-primitive mesh),
  and a plain `Mesh` keeps the influences the mixer writes.
  `Object3D::uuid()` is new (a stable identity from `id`; three's is random
  and only ever compared). `tests/animation_mesh_morph.rs`.
- **`webgpu_volume_cloud` turns** (TRS8): the port left out the page's
  `mesh.rotation.y = - performance.now() / 7500` (0 on the graded frame).
- **`range()` buffers filled in `RangeNode.setup()` order** (TRS7): the
  renderer filled each `range()` buffer from the page's `Math.random` when
  its binding was first resolved, which is generate order, fragment stage
  first. Three draws them as its setup pass reaches them, the vertex flow
  before the fragment flow, so `webgpu_particles_soft`'s fragment-only
  `rotateRange` took the values three gives `scaleRange` (which
  `softParticles()` also reads, through the billboard's `positionView`) and
  the other way round; the page was 250 off where three is 0. A program
  now carries its ranges in setup order (`NodeProgram::range_fill`, a walk
  of the vertex flow and then the fragment flow over what the analyze pass
  cached) and the renderer fills them in that order before the bind
  groups; the page is 0, and the four other `range()` pages are unchanged.
- **`viewportDepthTexture()` under MSAA** (TRS6): the depth copy was
  skipped in a multisampled pass, so the read saw zeros. The copy now keeps
  the pass's sample count and the read is declared
  `texture_depth_multisampled_2d`, as three's `getTextureSampleData()`
  gives a render-target-less `DepthTexture` `renderer.currentSamples`.
- **One `v_positionView` per sprite** (TRS6): an inline `Fn()` the builder
  expands now runs in the material's position-view context
  (`MaterialFlow::position_view`), as three's lazy `Fn` bodies do, so a
  node that reads `positionView` under a `SpriteNodeMaterial` gets the
  sprite's `vec4` and not a second varying of the base class' `vec3`
  under the same name (a WGSL redefinition).
- **A compute dispatch past 65 535 workgroups** (TRS5): `build_compute`
  now splits it as `WebGPUBackend.compute()` does, `x` held at
  `maxComputeWorkgroupsPerDimension` and the rest across `y` (the kernel's
  `instanceIndex` already folds `globalId.y` in). It was a validation error
  (`tests/nodes_tsl_batch.rs`).
- **One `cameraViewport` per thread** (TRS3): the transmission sample's
  `toConst( 'cameraViewport' )` was a new node per call, so a shader that
  read it twice in one scope (the dispersion loop) declared it twice.

- **A new renderer's first frame is three's frame 2** (TRS2): three's
  `Renderer.init()` runs the animation loop's `update()` once, so the frame
  its grader captures has `frameId` 2, the id GTAO's temporal rotation and
  SSS's ray jitter read. `Renderer::new` now runs that `update()` too
  (`tests/nodes_frame.rs`).
- **The render pipeline skips its before-hooks on the render that builds
  its quad** (TRS2): three walks `beforeRender` callbacks before the quad's
  build runs `TRAANode.setup()`, which pushes them, so a page's first TRAA
  frame is drawn unjittered while the after-hook still advances the jitter
  index (`tests/renderer_pipeline_hooks.rs`). TRAA, TAAU and temporal
  reprojection share it.
- **A 2D texture sampled with a vec3 or vec4 uv** builds the uv as a vec2,
  as three's `TextureNode` does (`uvNode.build( builder, 'vec2' )`); the
  WGSL was invalid before (`webgpu_parallax_uv`, whose `parallaxUV()` is a
  vec3).
- **`steady_frame_builds_nothing` overflowed its stack in a debug build**
  (#344): the e2e test's 115 `rung!` expansions shared one stack frame, and
  a debug build keeps every expansion's `App` and strip in its own slot, so
  the frame was the sum of every page's renderer. Each rung now runs in its
  own `#[inline(never)]` frame and is dropped before the next page is built.
  `cargo test --workspace --no-fail-fast` passes without the release-mode
  second run of the e2e target that `docs/RELEASING.md` carried since #339.
- **A user-set morph pose on a plain glTF `Mesh` survives a clip** (TRS25,
  after upstream #375 by erkamyaman): `get_value` read the pose to restore
  from the shared influences cell, which may still hold the loader's
  weights, so stopping a `weights` clip threw away a pose set on the mesh;
  it reads the mesh's own influences now. A normalized sampler output
  is rounded to `f32`, as three's typed array holds it
  (`tests/gltf_meshopt.rs`' `facecap_mixer_drives_the_render_mesh`, against
  three's loader and mixer under node).
- **`scene.overrideMaterial` takes the source's `positionNode`** (TRS25):
  three draws an override where the object's own material puts it; the
  port drew it at the geometry's own positions. The program is keyed by the
  node (`tests/renderer_override_material.rs`).

## three-rs-controls 0.3.0 - 2026-10-09

Breaking: the ground's knob is a signed curvature `k` instead of a radius,
and the sphere can now close round the camera. Ships on its own, against
`three-rs` 0.3.

By Tom O'Neill (oneilltomhq), whose three commits (8eaff81, 5061755,
ddf4fe1) are upstream PR #348, not yet merged there. The voidfab fork
grafted them unchanged into `trs11` with a merge commit that keeps them
(TRS11); the fork's only addition is the `heli` demo's `--film DIR`, which
walks a scripted curvature sweep (plane, planet, small planet, bowl,
panopticon) into numbered frames and a `reel.json` for a film, with two
tests that the sweep reaches each beat.

- **`Ground` takes a curvature.** `Ground::new(k)` with `k = 0` the plane
  exactly, `k > 0` a planet of radius `1 / k` (what 0.2 had), and `k < 0` a
  bowl: the camera inside the sphere, looking at the grid on its inner
  surface. `Ground::flat()` is the plane; `curvature()` and `set_curvature(k)`
  read and set it, clamped to `±MAX_CURVATURE` (`1 / MIN_RADIUS`). No formula
  divides by `k`, so the ground passes through the plane without a seam.
  `radius`, `set_radius`, `scale_radius`, `centre` and `MAX_RADIUS` are gone:
  where 0.2 code wrote `Ground::new(r)`, write `Ground::new(1.0 / r)`, and
  where it wrote `Ground::new(1e7)` for a plane, write `Ground::flat()`.
- **`Ground::intersect(origin, direction)`** returns the ground coordinates a
  ray hits: the near side of a planet, the far wall of a bowl, a plane test
  at `0`. `Ground::normal` is on the camera's side, so it points into a bowl.
- **`Pose::clamped(ground)`** takes the ground. In a bowl the distance is
  capped at the radius `1 / |k|`, where the camera is the sphere's centre
  whatever way it looks (the panopticon), and the polar angle may tip past
  the horizon, as far as `π - MIN_POLAR` far enough up from the floor.
  `MAX_POLAR` is the ceiling on the plane and on a planet only.
- **`MapControls::set_curvature(k)` and `target_curvature()`** replace
  `set_radius`, `scale_radius` and `target_radius`. The curvature is damped
  linearly, so a planet can morph into a bowl through the plane; setting
  `k = -1 / distance` carries the camera to the centre.
- Grabbing and zooming to the cursor solve by Newton's method, and stay
  pinned to `1e-6` at the panopticon, where 0.2's fixed-point step slipped.
- The `heli` demo: `[` and `]` step the curvature through `0`, `P` flattens,
  `O` is the panopticon, and `--radius R` is `--curvature K` (signed, and
  `-1/300` works).

## [0.3.0] - 2026-10-05

Ships with `sdf-text` 0.3.0 and `three-rs-controls` 0.2.0; their sections
follow this one. Breaking: see *Changed*, starting with the `ObjectRef` rename.

### Added

- **Animation mixer events** (#326): `MixerEvent` (`Loop { action,
  loop_delta }`, `Finished { action, direction }`) and
  `AnimationMixer::take_events()`. The mixer used to perform three's
  `'loop'` and `'finished'` state changes and drop the notifications; it now
  queues them from `AnimationAction._updateTime` at three's three dispatch
  points, so a caller learns that an action looped or finished by draining
  the queue after `update()` instead of polling `time` and `loop_count`.
  `update()` clears what the previous update queued. `docs/api.md` decision
  12 says why it is a queue and not listeners;
  `tests/animation_animation_action.rs` now ports 'StartAt when already
  executed once', which drives the action from a `'finished'` handler.
- **Scene-graph events** (#159, #153 option C): `SceneEvent` (`Added`,
  `Removed`, `ChildAdded(child)`, `ChildRemoved(child)`), `SceneEventType`,
  and `ObjectRef::add_event_listener` / `has_event_listener` /
  `remove_event_listener` / `dispatch_event`, with an opaque
  `ListenerHandle` standing for the listener. `ObjectRef::add`, `remove` (and so
  `clear` and `remove_from_parent`) and `attach` dispatch at three's points
  and in three's order. Dispatch copies the list first, so a listener may
  remove itself. `tests/core_event_dispatcher.rs` ports
  `EventDispatcher.tests.js`; `tests/core_object3d.rs` checks the dispatch
  from the tree methods. No string-keyed dispatcher: `docs/api.md`
  decision 12 says why.
- **`on_before_render` / `on_after_render`** (#159): `Option<Box<dyn ...>>`
  fields on `Object3D` (`ObjectRenderHook`: `FnMut(&ObjectRef, &Renderer,
  &Scene, &dyn RenderCamera, Option<&Group>)`) and on `Scene`
  (`SceneRenderHook`: `Fn(&Renderer, &Scene, &dyn RenderCamera,
  Option<&RenderTarget>)`), with `set_on_before_render` /
  `set_on_after_render` setters. The renderer calls them in
  `_renderScene()`'s order on every scene render (`docs/api.md` decision
  12); `tests/renderer_render_hooks.rs` (GPU) checks the order and the
  arguments. `LightProbeHelper` now installs three's `onBeforeRender()` as
  its hook, so `webgpu_lightprobe` and `webgpu_lightprobe_cubecamera` no
  longer call `helper.update()` each frame (pixel counts unchanged).
- **`dispose()`** (#159): documented no-op aliases for `Drop` on `Texture`,
  `CubeTexture`, `DataTexture`, `Data3DTexture`, `DataArrayTexture`,
  `DepthTexture`, `CubeDepthTexture`, `RenderTarget`, `CubeRenderTarget`,
  `MeshBasicNodeMaterial` (`dispose(self)`) and `BufferGeometry`
  (`dispose(self: Rc<Self>)`), so three.js code ports line for line.
- **The renderer's cache window is a documented contract** (#249,
  `docs/api.md` decision 13): the renderer forgets what it has not drawn
  for four frames. A thumbnail, an on-demand preview or a timer-driven view
  drawn less often than every fourth frame rebuilds its programs, buffers
  and bind groups on each draw. The behaviour is unchanged; a configurable
  window and eviction by liveness stay open if a consumer needs them.

- **`KHR_materials_iridescence` and `webgpu_loader_gltf_iridescence`**
  (graded, 0 pixels; #229): the thin-film half of `PhysicalLightingModel`
  (`evalIridescence` as a WGSL `fn` with its early return and `m <= 2` loop,
  `evalSensitivity`, `Fresnel0ToIor` / `IorToFresnel0`, the iridescent F0s
  `computeMultiscattering` blends towards, and `BRDF_GGX`'s
  `USE_IRIDESCENCE` mix), the `iridescence*` material fields and their
  `materialIridescence*` / `Iridescence*` TSL nodes, and the glTF extension.
  Gated by `gltf_iridescence_lamp_matches_three` against three's dump of the
  page, `tests/gltf_loader.rs`'s `iridescence_lamp_materials` and the e2e
  rung. The page's auto-rotating camera turns three times before the
  screenshot, as three's does (docs/nodes.md §95).
- **`webgpu_loader_gltf_transmission`** (graded, 6 of 100000 pixels; #230):
  `IridescentDishWithOlives.glb` under the blurred `royal_esplanade` PMREM,
  ported forward from `rung-gltf-transmission` now that the Draco decoder
  has landed. The ladder's first graded frame of two stacked transmissive
  materials over one opaque copy, a `thicknessTexture`, a
  `specularColorTexture`, glTF `COLOR_0`, an `AnimationMixer` on a
  non-skinned node and an auto-rotating `OrbitControls` updated with no
  delta. The gold leaf's `alphaMode: MASK` is gated against three's dump of
  the page as the `materialAlphaTest` uniform
  (`gltf_transmission_gold_leaf_alpha_test_matches_three`;
  docs/nodes.md §94).
- **`webgpu_materials_transmission`** (graded, 16 of 100000): a
  `transmission: 1`, `DoubleSide` glass sphere with a striped `alphaMap` in
  front of the royal esplanade. It is the ladder's direct test of the
  transmission path. `tests/nodes_transmission_wgsl.rs` gates both halves of
  the split against three's dump (#228; `docs/nodes.md` §96).
- **`webgpu_postprocessing_ssr_denoise`** (ungraded: three's own e2e
  exception list): the stochastic `ssr()`, `temporal_reproject()` and
  `recurrent_denoise()` in a history loop, added to the beauty, graded and
  resolved by `traa()` and `sharpen()`. `MeshBasicNodeMaterial` gains
  `environment_specular`, the page's `indirectSpecular` patch, and
  `nodes::tsl` gains `material_metalness_value()` /
  `material_roughness_value()`, the map-resolved values the page writes to
  its MRT. The floor material and the SSR, denoise, grading and sharpen
  quads are gated against three's dump of the page, and
  `tests/ssr_denoise_frames.rs` checks the chain converges in place. Also
  fixed on the way: the recurrent denoiser allocates its target before its
  input reads it, a struct-typed var declares its struct, and
  `saturation()` shares its `.rgb` as three does (docs/nodes.md §89).
- **Typed `BufferAttribute`s** (#294): an attribute's array is a `TypedArray`
  of any of three's nine kinds (`Int8` to `Float64`, plus `Float16`), with a
  `normalized` flag, `get`/`set` accessors that decode and encode like
  three's, and `InterleavedBuffer` / `InterleavedBufferAttribute` views over
  a shared stride. The vertex-input `format()` follows three's table
  (`tests/core_vertex_format.rs`, 144 rows), non-normalized 8/16-bit
  attributes are widened to 32-bit on upload as `createAttribute()` does,
  and the renderer's program key carries the geometry's attribute layout.
  `StorageBufferAttribute` backs `storage()` over a typed array.
  `BufferGeometryLoader` reads typed and interleaved attributes;
  `LineSegmentsGeometry` carries three's interleaved instanced views, so
  Line2's vertex inputs match three's fat-lines WGSL. Skinning, `BatchedMesh`
  and `computeVertexNormals()` read and write through the typed accessors.
  WGSL dumps are gated in `tests/nodes_typed_attributes.rs`, the GPU path in
  `tests/renderer_typed_attributes.rs`. See the module doc of
  `core::buffer_attribute` for the design note.
- **Clipping planes** through **`ClippingGroup`** (`objects`), a port of
  `ClippingGroup.js` and `ClippingContext.js`: a group's `clipping_planes`
  clip every descendant, as a union or, with `clip_intersection`, an
  intersection, nested groups combine, and `clip_shadows` carries them into
  the shadow passes. `NodeMaterial.setupClipping()` /
  `setupHardwareClipping()` push three's `clipping()`, `clippingAlpha()`
  (alpha-to-coverage edges under MSAA) or `hardwareClipping()` (WGSL
  `clip_distances`, on an adapter with `CLIP_DISTANCES`). All three modes are
  gated against three's WGSL in `tests/nodes_clipping_wgsl.rs`. See
  `docs/nodes.md` §6.
- **Stencil state on materials**: `stencil_write`, `stencil_func`,
  `stencil_ref`, `stencil_func_mask`, `stencil_write_mask`, `stencil_fail`,
  `stencil_z_fail` and `stencil_z_pass` (`StencilFunc`, `StencilOp`), and
  `color_write`, as pipeline state per draw. They take effect on a renderer
  created with `RendererParameters::stencil`, whose depth buffer is then
  `depth24plus-stencil8`.
- **`webgpu_clipping`** and **`webgpu_clipping_stencil`**, graded green at 17
  and 0 of 100000 pixels, in the steady-frame strip, the native viewer and
  the browser shell.
- **The core helpers** (`helpers`, #300): `AxesHelper`, `ArrowHelper`,
  `BoxHelper`, `Box3Helper`, `PlaneHelper`, `PolarGridHelper`,
  `DirectionalLightHelper`, `HemisphereLightHelper`, `PointLightHelper`,
  `SpotLightHelper` and `SkeletonHelper`, ports of `src/helpers/`. Each
  keeps three's geometry, material, flags and child transforms, and
  `tests/helpers_core.rs` compares all of them node for node against
  three's own classes under node (`tools/helpers_reference.mjs`, 24
  scenarios). `Box3Helper`, `PlaneHelper` and `SkeletonHelper`'s
  `updateMatrixWorld` overrides are an explicit `update_matrix_world(force)`
  the caller runs each frame; see the `helpers` module docs.
- **`ssr()`'s stochastic path** (`nodes::display`): `SsrOptions` gains
  `stochastic`, `reflect_non_metals`, `environment`,
  `env_importance_sampling`, `diffuse` and `binary_refine`, and `SsrNode`
  gains `set_env_map`, `set_history`, `render_target` and the mirror-bias,
  screen-edge-fade and environment-intensity uniforms. This ports the rest
  of `examples/jsm/tsl/display/SSRNode.js`: GGX-sampled rays jittered by a
  per-frame noise index, binary refinement, the environment fallback on a
  miss and the multi-bounce history. The three SSR quads of
  `tools/dump-pages/ssr_stochastic.html` are gated against three's dump in
  `tests/nodes_display_wgsl.rs`, and `tests/ssr_stochastic_frames.rs` checks
  a mirror floor's reflection. See `docs/nodes.md` §65.3.
- **`temporal_reproject`** (`nodes::display`), a port of
  `examples/jsm/tsl/display/TemporalReprojectNode.js`, the temporal stage of
  `webgpu_postprocessing_ssr_denoise`'s denoiser. It reprojects a history
  along the velocity attachment with a depth- and normal-weighted 4-tap
  fetch, clips it to the neighbourhood's YCoCg variance box, and writes
  `1 / frameCount` in alpha. It covers both modes (`Specular` adds the
  parallax hit-point history), `accumulate`, `set_history_texture()`, and
  the `max_frames`, `hit_point_reprojection`, `clamp_intensity` and
  `flicker_suppression` uniforms as `SettableValue`s. The seed quad and both
  resolve quads are gated against three's dump in
  `tests/nodes_display_wgsl.rs`, and `tests/temporal_reproject_frames.rs`
  checks the history on the GPU. See `docs/nodes.md` §87.
- **`taau`** (`nodes::display`), a port of
  `examples/jsm/tsl/display/TAAUNode.js`: temporal anti-aliased upsampling
  of a reduced-resolution scene pass to the drawing buffer's size, with the
  page **`webgpu_upscaling_taau`** in the native viewer. The page is
  ungraded: three.js misses its own reference on this machine (540 of
  100000 pixels), and the port scores 539, so its e2e rung is ignored. The
  seed and resolve quads are gated against three's dump, and
  `tests/taau_frames.rs` checks the node on the GPU. The `TAAUtils.js`
  helpers it shares with `traa` now live in one crate-private module. See
  `docs/nodes.md` §90.
- **`ImportanceSampledEnvironment`** and **`EnvMapCdfGenerator`**
  (`nodes::display`), with the SpecularHelpers microfacet helpers
  (`d_gtr`, `ggx_reflection_sample`, `mis_power_heuristic`, …) and
  `bind_analytic_noise` in `nodes::tsl`. These port
  `examples/jsm/tsl/display/ImportanceSampledEnvironment.js`,
  `tsl/utils/SpecularHelpers.js` and `tsl/utils/RNoise.js`: the CPU
  luminance CDF tables and the reflect, BRDF and MIS environment lookups the
  SSR-denoise stack shares. The WGSL is gated against three's dump of
  `tools/dump-pages/specular_helpers.html` in `tests/nodes_display_wgsl.rs`,
  and the CDF tables by a hand-computed 4×2 unit test.
- **`WaterMesh`** (`addons::objects`), a port of
  `examples/jsm/objects/WaterMesh.js`: a planar `reflector()` distorted by
  four scrolling taps of a normal map, with a sun highlight and a Fresnel mix
  into the water colour. Every uniform is a public `SettableValue`.
  `webgpu_ocean` is graded green at 0 of 100000 pixels, and the material's
  WGSL is gated against three's dump in `tests/nodes_water_wgsl.rs`.
- **`Water2Mesh`** (`addons::objects`), a port of
  `examples/jsm/objects/Water2Mesh.js`: two normal maps scrolled along a
  flow direction or a flow map and cross-faded on a half cycle, with a
  Fresnel mix of a refraction (`viewportSharedTexture( viewportSafeUV() )`)
  and a planar `reflector()`. `flowConfig` advances by the frame's delta
  time in the node's `updateBefore`. Every uniform is a public
  `SettableValue`. Both flow branches' WGSL is gated against three's dumps
  in `tests/nodes_water_wgsl.rs`, and `tests/water2_frames.rs` checks the
  flow, the refraction and the tint on the GPU. `examples/webgpu_water.rs`
  ports the page. Three's e2e skips the page, so it has no rung; scored
  informally, its first frame is 0.006% off three's screenshot. See
  `docs/nodes.md` §83.
- **`transmission_map`** on materials, three's `transmissionMap`: its red
  channel multiplies `transmission`. The glTF loader reads
  `KHR_materials_transmission.transmissionTexture` into it.
- **`ReflectorNode::add_target_on_setup()`**: adds the mirror's `target` to
  an object just before the reflector's first update, which is when three
  runs an `add()` written inside a material's `Fn()`. See `docs/nodes.md`
  §76.
- **`nodes::display::sss`** (`SssNode`), a port of `SSSNode.js`. It casts
  screen-space shadows by marching a ray from each pixel towards one light
  through a depth pre-pass. `maxDistance`, `thickness`, `shadowIntensity` and
  `quality` are `SettableValue`s, and `set_resolution_scale` and
  `set_use_temporal_filtering` stand in for three's properties. Its shader is
  gated against three's dump in `tests/nodes_display_wgsl.rs`, and its frames
  in `tests/sss_frames.rs`. See `docs/nodes.md` §71.
- **`builtinShadowContext`**: `PassNode::set_context_shadow( shadow, &light )`
  multiplies `shadow` into that light's colour, after its shadow-map factor,
  for every draw the pass makes where the light's shadow map applies.
  `clear_context_shadow()` removes it. The page's ground material, with the
  context, is gated against three's dump.
- **`webgpu_postprocessing_sss`**, the page: a depth and velocity pre-pass,
  SSS from the directional light with temporal filtering, and TRAA resolving
  the scene pass. It is in three's e2e exception list, so it is in the native
  viewer and not graded.
- **`ssgi()` / `SsgiNode`** (`nodes::display`), a port of
  `examples/jsm/tsl/display/SSGINode.js`. It is screen space global
  illumination with a visibility bitmask, and writes an AO and a one-bounce
  GI texture. Every option is a public `SettableValue`, and
  `set_use_temporal_filtering()` is three's property. The SSGI shader, the
  page's composite and its TRAA resolve are gated against three's dump in
  `tests/nodes_display_wgsl.rs`, and `tests/ssgi_frames.rs` checks the
  frames, the three boolean options included. `webgpu_postprocessing_ssgi`
  is ported, ungraded because three's e2e harness skips it, and in the
  viewer. An arbitrary `normalNode`, `normalNode = null`, a logarithmic
  depth buffer, the `SSGI.AO` name, `contextNode` and `dispose()` are not
  ported. Without `RG11B10UFLOAT_RENDERABLE` the effect fails, as three's
  does.
- The renderer requests `RG11B10UFLOAT_RENDERABLE` when the adapter has it.
- **`nodes::display::ao`** (`GtaoNode`), a port of `GTAONode.js`: ground
  truth ambient occlusion from a depth and a packed-normal pre-pass, with
  `radius`, `thickness` and `scale` as `SettableValue`s and `set_samples`,
  `set_resolution_scale` and `set_use_temporal_filtering` as three's
  properties. Its shader is gated against three's dump in
  `tests/nodes_display_wgsl.rs`, its frames in `tests/gtao_frames.rs`. See
  `docs/nodes.md` §64.
- **`builtinAOContext`**: `PassNode::set_context_ao( node )` multiplies an
  occlusion into every non-transparent material the pass draws, through the
  same `AmbientOcclusion` property an `aoMap` writes
  (`SetupContext::ambient_occlusion`). Basic, Lambert, Phong, Toon, Standard
  and Physical read it.
- **`webgpu_postprocessing_ao`**, the page: a normal + velocity pre-pass,
  GTAO at half resolution with temporal filtering, and TRAA resolving it.
  It is in three's e2e exception list, so it is in the native viewer and
  not graded.
- **`tsl::depth_texture_gather`** (`texture( depth ).gather()`), with the
  non-filtering sampler binding a gathered depth texture needs;
  `tsl::get_screen_position_from_clip`;
  `TraaNode::set_use_subpixel_correction`.
- **Texture wrapping on `textureLoad`**: an unfilterable (`NearestFilter`)
  texture is read through three's `tsl_coord_<S>S_<T>T_2d` wrap function
  built from its `wrapS` / `wrapT`, instead of always clamping.
- **`TransformControls`** (`addons::controls`), a port of
  `examples/jsm/controls/TransformControls.js` as of the pinned 5f610f5
  (r187dev): the translate, rotate and scale gizmo with the same picker,
  gizmo and helper graph, the same drag math, snaps and limits, and
  perspective and orthographic cameras. Pointer input arrives as method calls
  (`on_pointer_down`, `pointer_hover`, …), events are returned as
  `Vec<TransformControlsEvent>`, and the host calls `update(camera)` where
  three's renderer runs the helper's matrix update. `toneMapped: false` is
  dropped, and `enabled`, `show*` and `min*`/`max*` are plain fields that send
  no events. `tools/transform_controls_reference.mjs` runs three's class under
  node through 17 scenarios and writes `tests/fixtures/transform_controls.json`;
  `tests/addons_transform_controls.rs` replays them and matches every event,
  transform, handle state and working vector to 1e-9, and compares the gizmo
  graph node for node. See `docs/controls.md`.
- **`FirstPersonControls`** and **`FlyControls`** (`addons::controls`), ports
  of `examples/jsm/controls/FirstPersonControls.js` and `FlyControls.js` as
  of the pinned 5f610f5 (r187dev), with the same fields, defaults and `update( delta )`. Input
  arrives as method calls (`pointer_down`, `pointer_move`, `key_down` with a
  new `KeyCode`, …) rather than DOM listeners, the camera is passed to
  `update` as a `&ObjectRef`, and Fly's `change` event is `update`'s return value.
  `tools/first_person_controls_reference.mjs` and
  `tools/fly_controls_reference.mjs` run three's own classes under node over
  scripted input and write `tests/fixtures/first_person_controls.json` and
  `fly_controls.json`; `tests/addons_first_person_controls.rs` and
  `tests/addons_fly_controls.rs` replay the scripts and match every camera
  position and quaternion to 1e-9. See `docs/controls.md`.
- **TSL sweep 1**: the last absent `three/tsl` math names and nine texture
  utilities (`texture_bicubic_level` is now public), each gated against three's own WGSL dump in
  `tests/nodes_tsl_batch.rs`.
  - Packing: `pack_snorm_2x16`, `pack_unorm_2x16`, `pack_half_2x16`,
    `pack_snorm_4x8`, `pack_unorm_4x8` and the five matching `unpack_*`,
    which print WGSL's `pack2x16snorm` family.
  - Packed 4x8 integers: `pack_4x_i8`, `pack_4x_u8`, `pack_4x_i8_clamp`,
    `pack_4x_u8_clamp`, `unpack_4x_i8`, `unpack_4x_u8`, `dot_4u8_packed` and
    `dot_4i8_packed`. These print the native builtins. Three's emulation for
    devices without `packed_4x8_integer_dot_product` is not ported.
  - `any` (function and method), `transform_normal_by_view_matrix`,
    `transform_normal_by_inverse_view_matrix`, and the deprecated spellings
    `faceforward` and `inversesqrt`. `all` already existed; it is now gated.
  - Textures: `equirect_direction`, `matcap_uv`, `max_mip_level`,
    `spritesheet_uv`, `triplanar_textures`, `texture_bicubic`,
    `texture_bicubic_level`, `texture_3d_load` and `texture_3d_level`. The
    functions that take a texture node in three take the `Texture` here,
    as `triplanar_texture` already did.
- **TSL sweep 2**: thirty-one `three/tsl` accessors, each gated against three's
  own WGSL dump in `tests/nodes_tsl_batch.rs`. See `docs/nodes.md` §67.
  - Tangent frame: `bitangent_geometry`, `bitangent_local`, `bitangent_world`,
    `tangent_world`, and `tangent_geometry` and `tangent_local`, now public.
    Also `parallax_direction` and `parallax_uv`.
  - Camera: `camera_normal_matrix`. `camera_near` and `camera_far` already
    existed and are now gated.
  - Model and object: `model_direction`, `model_position`, `model_scale`,
    `model_view_position` and `model_radius`, plus the `object_*` forms of
    each, which take the target `&ObjectRef`. Also `mediump_model_view_matrix`,
    `highp_model_view_matrix` and `highp_model_normal_view_matrix`.
  - `transform_normal` (function and method), `transform_normal_to_view`,
    `reflect_view`, `refract_view`, `refract_vector` and `clip_space`.
  - `material_refraction_ratio`, with a new
    `MeshBasicNodeMaterial::refraction_ratio`: 0.98 from `new`, `lambert`
    and `phong`, whose three.js materials have `refractionRatio`, and 0
    from the other constructors.
  - `reflect_vector` is now cached per normal, like `refract_vector`.
  - `object_direction` refreshes the target's world matrix and negates a
    camera's direction, as `getWorldDirection()` does.
  - A geometry without a `tangent` attribute no longer fails to draw when
    the material reads the tangent in the vertex stage. The attribute
    becomes three's `vec4( 0, 0, 0, 1 )` constant, with three's warning.
  - `clip_space` warns and yields `vec4()` outside the fragment stage.
  - `webgpu_tsl_raging_sea` uses the crate's `transform_normal_to_view` in
    place of its local helper.
- **TSL sweep 3**: twenty-nine display, lighting and material `three/tsl` names.
  Every shader-building addition is gated against three's own WGSL dump in
  `tests/nodes_tsl_batch.rs`; `get_texture_index`, a CPU helper, is
  unit-tested only. Divergences are recorded in `docs/nodes.md` §68.
  - Depth: `view_z_to_reversed_orthographic_depth`,
    `orthographic_depth_to_view_z`, `view_z_to_reversed_perspective_depth`,
    `view_z_to_logarithmic_depth` and `logarithmic_depth_to_view_z`.
  - Colour: `blend_burn`, `blend_dodge`, `blend_screen`, `blend_color`,
    `vibrance`, `cdl` and `cineon_tone_mapping`. `ToneMapping::Cineon`
    selects it as a material or pass tone mapping, as `CineonToneMapping`
    does.
  - Screen: `get_screen_position`, `get_normal_from_depth`,
    `viewport_coordinate` and `viewport_uv`. `screen_size` already existed
    and is now gated. `direction_to_face_direction`, three's deprecated alias
    of `negateOnBackSide`, takes the material side as a parameter.
  - Passes: `depth_pass( scene, camera )`, whose node is the scene's linear
    depth (`PassNode::a` follows it), and `PassNode::linear_depth_node`.
    `nodes::get_texture_index` is the MRT name lookup; it takes attachment
    names and returns an `Option`.
  - Lighting: `light_projection_uv`, `direct_point_light` (returns the
    `( lightDirection, lightColor )` pair) and `get_parallax_correct_normal`.
    `shadow_matrix( i )` now returns one shared node per light, as three's
    `lightShadowMatrix` does. The renderer now refreshes `light.shadow.matrix`
    every render for a light whose shadow is not rendered (`cast_shadow` or
    `shadow_map_enabled` off), as `lightShadowMatrix`'s render update does,
    so `light_projection_uv` follows a light that casts nothing.
  - Material: `material_normal`, `material_clearcoat_normal`,
    `material_specular_strength`, `material_light_map` and `material_ao`.
    Each takes the material it reads the maps from; `material_normal` and
    `material_clearcoat_normal` also read its `side` and `flat_shading`. Also
    `material_point_size` and `point_width`. New `MeshBasicNodeMaterial` fields:
    `light_map`, `light_map_intensity` (default 1), `specular_map` and
    `size` (default 1). The material flows do not apply `light_map` or
    `specular_map`; the renderer warns once per material that only the
    accessors read them, and `check_supported()` does not fail on them.
- **TSL sweep 4**: the `three/tsl` utils names. Each one that emits WGSL is
  gated against three's own dump in `tests/nodes_tsl_batch.rs`. See
  `docs/nodes.md` §70.
  - Context: `uniform_flow` makes a two-branch `select()` print WGSL's
    `select()`. `set_name` names the first uniform built under it, unless
    that uniform has a name of its own; either way the name is used up.
    `label` is three's deprecated alias of `set_name`. MaterialX's
    `mx_select` and `mx_negate_if` now use `uniform_flow`, with
    byte-identical output.
  - The method `NodeRef::set_name` (and `label`) on a uniform renames it in
    place and returns it, as three's `UniformNode.setName()` does.
    `UniformNode::name` is now a `Cell`.
  - `bypass`, `vertex_stage` (method `to_vertex_stage`), `unpack_normal`,
    `unpack_rgb_to_normal`, `expression( snippet, type )`, `debug` with an
    optional `DebugCallback`, `sample` with its `SampleNode` handle, and raw
    `wgsl( code, includes )` for a `wgsl_fn`'s includes. `direction_to_color`
    and `color_to_direction` are ported as three's deprecated aliases.
  - Event hooks: `on_object_update`, `on_material_update`, `on_frame_update`,
    `on_after_object_update`, `on_before_object_update`,
    `on_before_material_update` and `on_before_frame_update`. Each is a
    `void` node attached with `.bypass()`. Its callback runs in three's update
    phase and receives the `Renderer`.
- **TSL sweep 5**: lighting and material `three/tsl` names, in
  `nodes::tsl`. Each one that emits WGSL is gated against three's own dump in
  `tests/nodes_tsl_batch.rs`. See `docs/nodes.md` §78.
  - `material_anisotropy( material )`. The physical material's anisotropy
    setup now reads it, and its WGSL is unchanged.
  - `d_ggx_anisotropic`, `v_ggx_smith_correlated_anisotropic` and
    `schlick_to_f0`. These are standalone: the physical lighting still
    evaluates only the isotropic lobe.
  - `ltc_uv`, `ltc_evaluate` and `ltc_evaluate_volume`. These are standalone
    too, because there is no `RectAreaLight`.
  - `lights( indices )` builds `MeshBasicNodeMaterial::lights_node`.
    `webgpu_lights_selective` uses it.
- **TSL sweep 6**: the compute, storage and subgroup `three/tsl` names, in
  `nodes::tsl`, each gated against three's own dump in
  `tests/nodes_tsl_batch.rs`. See `docs/nodes.md` §84.
  - The subgroup family: `subgroup_add`, `subgroup_mul`, `subgroup_and`,
    `subgroup_or`, `subgroup_xor`, `subgroup_min` and `subgroup_max` with
    their inclusive and exclusive scans where three has them, `subgroup_all`,
    `subgroup_any`, `subgroup_ballot`, `subgroup_elect`,
    `subgroup_broadcast_first`, `subgroup_broadcast`, `subgroup_shuffle`
    and its `_xor`/`_up`/`_down` forms, `quad_swap_x`/`_y`/`_diagonal` and
    `quad_broadcast`. Also the builtins `subgroup_size`, `subgroup_index` and
    `invocation_subgroup_index`. A stage that uses any of them gets
    `enable subgroups;`. The renderer requests `wgpu::Features::SUBGROUP`
    when the adapter has it. Without the feature, a subgroup kernel or a
    material whose fragment stage uses subgroups logs three's message and is
    skipped.
  - Known gaps: naga 30 cannot parse `subgroup_elect`, and accepts only `u32`
    ids for `subgroup_broadcast`, `subgroup_shuffle` and `quad_broadcast`.
    Three cannot build `quadBroadcast` at all; the port takes the id it
    needs.
  - `attribute_array`: the `StorageArray` whose `to_attribute()` steps once
    per vertex rather than once per instance.
  - `storage_element`, `atomic_func` (public now, under three's name) and
    `texture_barrier`. `storage_texture_3d` is now gated.
- **`SkyMesh`** (`addons::objects`), a port of `examples/jsm/objects/SkyMesh.js`.
  It is the Preetham daylight model with a sun disc and an fbm cloud layer.
  Every uniform is a public `SettableValue`. `webgpu_sky` is graded green at 0
  of 100000 pixels, and its WGSL is gated against three's dump in
  `tests/nodes_sky_wgsl.rs`.
- **`CubeCamera`** and **`CubeRenderTarget`**: `new CubeCamera( near, far,
  renderTarget )` and `update( renderer, scene )` render the scene into a
  cube's six faces. `activeMipmapLevel` is not ported.
- **`tsl::to_var_intent()`**, the assigned form of three's `toVarIntent()`.
  It is a function-scope `var` declared where it is first built. See
  `docs/nodes.md` §59.
- **`LightProbe`**, a light holding nine spherical-harmonic coefficients
  (`SphericalHarmonics3`) that adds `getShIrradianceAt( normalWorld )` to a
  lit material's irradiance and nothing to its radiance, through the same
  `setupLight` funnel as the other lights, so Standard, Physical, Phong,
  Lambert, Toon and custom lighting models all take it. The coefficients ride
  a per-draw uniform array premultiplied by the intensity, so changing them
  rebuilds nothing. `tsl::get_sh_irradiance_at` is the TSL function.
- **`addons::lights::LightProbeGenerator`**: `from_cube_texture` projects an
  RGBA8 `CubeTexture`'s decoded faces on the CPU, `from_cube_render_target`
  reads a rendered cube back (RGBA8 or half float) and projects that. Both
  are checked against three's own `LightProbeGenerator.js`, the first under
  node (`tools/light_probe_generator_reference.mjs`), the second against the
  first on the same environment.
- **`addons::helpers::LightProbeHelper`**, a sphere showing a probe's
  irradiance over π.
- Rungs `webgpu_lightprobe` and `webgpu_lightprobe_cubecamera`. The second
  is native only for now: its readback blocks, which the browser cannot do,
  so `tools/web_gate.skip` (new) lists it.
- **Screen reads** (#169): `viewportSharedTexture`, `viewportTexture`,
  `viewportDepthTexture`, `viewportLinearDepth` and `viewportSafeUV`, the
  `screenSize` and `screenCoordinate` scopes, and the `cameraNear` and
  `cameraFar` uniforms. The renderer copies the framebuffer before the first
  draw that reads it, in three's opaque/transparent order. A pass that reads
  nothing is recorded as before. See `docs/nodes.md` §61.
- **`backdropNode` and `backdropAlphaNode`** on node materials, a custom
  `lighting_model` included. A backdrop material goes in the transparent
  list. On a Normal material the field is loud (`docs/api.md` decision 7).
- TSL `grayscale`, `posterize` and `blendOverlay`.
- `webgpu_backdrop`, graded green (23 pixels, the same as three's own frame).
  `webgpu_refraction` is ported, but not graded on this machine, because
  three.js itself fails its reference there.
- **`velocity`** (`nodes::velocity`): the screen-space motion since the last
  frame, as an MRT member, with three's previous-frame model, view and
  projection matrices. The history lives in the renderer's `NodeFrameState`.
  Skinned meshes skin `positionPrevious` with last frame's bones when the MRT
  has `velocity`. `Renderer::set_velocity_projection_matrix()` is
  `velocity.setProjectionMatrix()`. (#163)
- **`motion_blur`** (`nodes::display`), `MotionBlur.js`. (#163)
- **`webgpu_postprocessing_motion_blur`** is graded: 5 of 100000 pixels. Its
  graded frame has zero velocity, so it proves the page builds and composes.
  `tests/velocity_frames.rs` checks the motion on the GPU. (#163)
- **`traa`** (`nodes::display`), `TRAANode.js` with `TAAUtils.js`:
  temporal reprojection anti-aliasing. `TraaNode::attach()` installs its
  camera jitter on a `RenderPipeline`, where three's `setup()` does it
  itself. Three's resolve dump gates the shader; three lists the page in its
  e2e exception list, so it has no graded rung. `tests/traa_frames.rs` checks
  it over sixteen frames. (#165)
- **`webgpu_postprocessing_traa`** in the native viewer. (#165)
- **Node graph pieces** used by TRAA: struct values (`struct_new`,
  `struct_get`), `texture_load`, `texture_load_offset`,
  `depth_texture_load`, `all`, `view_z_to_perspective_depth` and
  `get_view_position`. Also `Renderer::init_render_target` and
  `RenderPipeline::claim_view_offset`. (#165)
- **`retro_pass`** (`nodes::display`), `RetroPassNode.js`: a scene pass at a
  quarter of the canvas, nearest-filtered, that draws classic materials with
  snapped vertices, level-0 textures and optional affine mapping. A node
  material is drawn as itself, as in three. See `docs/nodes.md` §79.
- **The CRT effects** of `CRT.js` (`barrel_uv`, `barrel_mask`,
  `color_bleeding`, `scanlines`, `vignette`), `circle` from `Shape.js`, and
  `bayer_dither` from `Bayer.js`.
- **`film`, `sepia` and `bleach`**, from `FilmNode.js`, `Sepia.js` and
  `BleachBypass.js`. No three page uses them, so they are gated against
  `tools/dump-pages/film_sepia_bleach.html`. See `docs/nodes.md` §80.
- **`tsl::replace_default_uv`** and **`MeshBasicNodeMaterial::context_node`**.
  `texture()` now takes its uv from a `getUV` in the build context, and a
  `getTextureLevel` makes it sample at that level.
- **`PassNode::set_resolution_scale`** and a crate-private per-draw
  render-object function on `PassNode`.
- **glTF `KHR_materials_unlit`**: such a material loads as a basic material.
- **`webgpu_postprocessing_retro`** in the native viewer. three.js misses its
  own reference for the page on this machine (1503 of 100000 pixels), so its
  e2e rung is ignored. Three's dump gates its two post-processing shaders,
  and `tests/retro_frames.rs` checks the pass on the GPU.
- **`oit_pass`** (`nodes::display`), `OITPassNode.js`: weighted blended
  order-independent transparency. Transparent `NormalBlending` materials
  accumulate into an `rgba16float` / `r8unorm` pair that shares the pass's
  depth, and the composite does not depend on draw order.
  `webgpu_oit` is graded at 0 of 100000 pixels. Its shaders are gated against
  three's dump and `tests/oit_frames.rs` checks order independence on the
  GPU. See `docs/nodes.md` §82.
- **`BlendMode` is public** (`materials`), with `BlendMode::new( blending )`
  and `From<Blending>`. `MrtNode::set_clear_color` / `clear_color` are three's
  `setClearColor` / `getClearColor`: a per-attachment clear value.
- **`RenderTarget::set_texture_name( 0, name )`** names the first
  attachment, which used to answer only to `output` and panic otherwise.
- **`StereoCamera`** (`cameras`), a port of `StereoCamera.js`, and
  **`addons::camera_utils::frame_corners`**, `CameraUtils.frameCorners()`.
  Both are checked against three's own code run under node
  (`tools/stereo_camera_reference.mjs`).
- **The stereo display passes** (`nodes::display`): `stereo_pass`,
  `anaglyph_pass` (all seven `AnaglyphAlgorithm`s in all three
  `AnaglyphColorMode`s) and `parallax_barrier_pass`. The two composite quads
  are gated against three's dumps, and `tests/stereo_frames.rs` checks where
  each eye lands. See `docs/nodes.md` §81.
- **`webgpu_display_stereo`** is graded: 0 of 100000 pixels.
- **`outline`** (`nodes::display`), `OutlineNode.js`: selection outlines,
  with visible and hidden edges, `edgeThickness`, `edgeGlow` and
  `downSampleRatio`. Its two scene renders go through a crate-private
  renderer hook that stands in for `setRenderObjectFunction()`. The depth
  and mask scene materials, the copy, edge-detection, X-blur and composite
  quads, and the page's output are gated against three's dump; the sprite
  depth and mask materials (the page has no sprites, so the dump has none)
  and the Y blurs (one module with the X blur in three) are not.
  `tests/outline_frames.rs` checks what a selection draws.
- **`webgpu_postprocessing_outline`** is graded: 15 of 100000 pixels, the
  same as three's own frame. Nothing is selected in the graded frame.
- **`lut_3d`** (`nodes::display`), `Lut3DNode.js`, and
  **`tsl::texture_3d_sampled`**, `texture3D( texture )` with no level.
- **`LutCubeLoader`**, **`Lut3dlLoader`** and **`LutImageLoader`**
  (`loaders`). Each is checked byte for byte against three's own loader,
  quirks included (`tests/loaders_lut.rs`).
- **`webgpu_postprocessing_3dlut`** is graded: 0 of 100000 pixels.
  `tests/lut_3d_frames.rs` checks intensity and table swaps.
- **`ObjLoader`** (`loaders`), `OBJLoader.js` for meshes: `v`, `vn`, `vt`,
  `f`, `o`, `g`, `s`, `usemtl` and `mtllib`. `l` and `p` elements are
  refused. There is no `MTLLoader`. Checked against three's parse
  (`tests/loaders_obj.rs`).
- **`ssr`** (`nodes::display`), `SSRNode.js`: screen-space reflections, a
  march through the depth buffer with roughness taken from a blurred mip
  chain. `stochastic`, `binaryRefine`, `reflectNonMetals`,
  `screenEdgeFadeBlack`, multi-bounce history and orthographic cameras are
  not ported. See `docs/nodes.md` §65.
- **`smaa`** (`nodes::display`), `SMAANode.js`: SMAA 1x with colour edge
  detection, with three's area and search textures.
- **`webgpu_postprocessing_ssr`** is graded: 4 of 100000 pixels, with the
  reflections in the graded frame. Its six fragment shaders are gated against
  three's dumps.
- `webgpu_postprocessing_smaa` and `webgpu_postprocessing_pixel` are ported
  and in the native viewer, but not graded on this machine, because three.js
  itself fails their references there (258 and 405 pixels). The port scores
  the same 258 and 405, and differs from three's own frames in no graded
  pixel.
- **`Renderer::size()`**, three's `renderer.getSize()`: the canvas size in
  logical pixels.
- **Rendering into a mip level**: `RenderTarget::set_mip_level_count()`,
  `Renderer::set_render_target_level()` (three's `setRenderTarget( rt, 0,
  level )`) and `Renderer::active_mipmap_level()`.
- TSL `continue_loop()` (`Continue()`) and `get_screen_position()`.
- **`dof`** (`nodes::display`), `DepthOfFieldNode.js`: bokeh depth of field
  in nine full-screen draws. All seven distinct quad shaders are gated against
  three's dump (`dof_*` in `tests/nodes_display_wgsl.rs`). three lists the
  page in its e2e exception list, so it has no graded rung.
  `webgpu_postprocessing_dof` is in the native viewer. See `docs/nodes.md`
  §66.
- **`webgpu_postprocessing_dof_basic`** is graded: 36 of 100000 pixels. It
  is the page's own `boxBlur` + `smoothstep` mix, not `DepthOfFieldNode`.
- **`tsl::output_struct()`**, `outputStruct()` as a material's `outputNode`.
  Each member keeps its own type, where an `mrt()` member takes its
  attachment's type.
- **Red render targets**: `RenderTarget::set_red_format()`. A texture node
  over a one-channel map is now a `float` node read as `.x`, as three's
  `getTextureType()` makes it.
- **`tsl::uniform_array_vec2()`** and `UniformArray::element_xy()`.
- **`Scene::environment_rotation`**, `scene.environmentRotation`, applied
  through `materialEnvRotation`.
- **`godrays`**, **`bilateral_blur`** and **`depth_aware_blend`**
  (`nodes::display`), ports of `GodraysNode.js`, `BilateralBlurNode.js` and
  `depthAwareBlend.js`. The godrays node ray-marches a point light's cube
  shadow map. The `DirectionalLight` branch is not ported. Three's dump
  gates all three shaders. `webgpu_postprocessing_godrays` is graded green
  at 3 of 100000 pixels. See `docs/nodes.md` §74.
- **`lensflare`** (`nodes::display`), a port of `LensflareNode.js`.
  `webgpu_postprocessing_lensflare` is graded green at 0 of 100000 pixels.
  Each quad the page adds is gated against three's dump. See `docs/nodes.md`
  §75.
- **`LightShadow::point_depth_texture()`**, three's
  `light.shadow.map.depthTexture` for a point light. The renderer draws the
  light's shadow into the texture it returns.
- **`Scene::background_intensity`** and **`Scene::environment_intensity`**,
  three's `scene.backgroundIntensity` and `scene.environmentIntensity`.
- **`tsl::const_array_of`**, a literal array of vectors, and
  `UniformArray::element_xyz`.
- **`sharpen()` / `SharpenNode`** (`nodes::display`), a port of
  `examples/jsm/tsl/display/SharpenNode.js`: AMD FidelityFX FSR 1's RCAS,
  a contrast-limited five-tap sharpen drawn once a frame into a half-float
  target, with optional noise attenuation. `sharpness` is a number (a
  constant, as in three) or any float node, such as a `uniform_settable`.
  Both variants' WGSL is gated against three's dump of
  `tools/dump-pages/sharpen.html` in `tests/nodes_display_wgsl.rs`, and
  `tests/sharpen_frames.rs` checks on the GPU that it steepens a soft edge
  without moving flat regions. See `docs/nodes.md` §86.
- **`recurrent_denoise()` / `RecurrentDenoiseNode`** (`nodes::display`), a
  port of `examples/jsm/tsl/display/RecurrentDenoiseNode.js`: the
  edge-aware eight-tap Vogel-disk denoiser of the SSR-denoise stack, in
  `'diffuse'` or `'specular'` mode, with luma, plane, lobe-normal, albedo,
  roughness and ray-length or AO edge stopping, and an optional Karis
  temporal blend that writes the frame weight to alpha. Every three uniform
  is a public `SettableValue`; `set_alpha_source` rebuilds the shader. Both
  of `tools/dump-pages/recurrent_denoise.html`'s quads (diffuse with AO,
  and the page's specular configuration) are gated against three's dump in
  `tests/nodes_display_wgsl.rs`, with function gates for the layouted
  helpers, and `tests/recurrent_denoise_frames.rs` checks on the GPU that it
  cuts a noisy face's variance without moving its mean or its silhouette,
  and keeps cutting it as frames accumulate. See `docs/nodes.md` §88.
- **`denoise()` / `DenoiseNode`** (`nodes::display`), a port of
  `examples/jsm/tsl/display/DenoiseNode.js`: the single-pass 16-tap
  Poisson-disk denoiser with luma, depth-plane and normal edge stopping,
  rotated per pixel by a 64x64 simplex-noise texture; the normal input is
  optional (`None` reconstructs it from depth). With it,
  **`addons::simplex_noise::SimplexNoise`**, a port of
  `examples/jsm/math/SimplexNoise.js` (2D, 3D and 4D) with a unit test
  against three's JS. Both of `tools/dump-pages/denoise.html`'s quads are
  gated against three's dump in `tests/nodes_display_wgsl.rs`, and
  `tests/denoise_frames.rs` checks on the GPU that it flattens a
  pixel-scale checkerboard while keeping a depth edge sharp. See
  `docs/nodes.md` §92.
- **`ssao()` / `SsaoNode`** (`nodes::display`) and
  **`tsl::depth_aware_blur`**, ports of
  `examples/jsm/tsl/display/SSAONode.js` and `depthAwareBlur.js`:
  Vogel-disk SSAO with one depth tap per sample, drawn into its own target
  at `resolutionScale` and cleaned by a separable five-tap blur weighted by
  view-Z difference (`blurEnabled`, `blurSharpness`). The AO and blur quads
  are gated against three's dump of `tools/dump-pages/ssao.html` in
  `tests/nodes_display_wgsl.rs`, and `tests/ssao_frames.rs` checks on the
  GPU that a box's crease is darker than open floor and that the blur cuts
  the pixel-to-pixel noise. See `docs/nodes.md` §93.
- **`fsr1()` / `Fsr1Node`** (`nodes::display`), a port of
  `examples/jsm/tsl/display/FSR1Node.js`: AMD FidelityFX Super Resolution
  1.0. It draws two half-float passes a frame at the drawing-buffer size.
  EASU is edge-adaptive Lanczos2 upsampling over a 12-texel footprint, and
  RCAS is `SharpenNode`'s sharpen over the result. The EASU and RCAS WGSL
  is gated against three's dump of `webgpu_upscaling_fsr1` in
  `tests/nodes_display_wgsl.rs`. `tests/fsr1_frames.rs` checks on the GPU
  that a half-resolution pass comes out at canvas size, with flat regions
  unchanged and an edge steeper than bilinear's. See `docs/nodes.md` §91.
- **`webgpu_upscaling_fsr1`**, ported but not graded: three.js scores 703 of
  100000 pixels against its own reference on this machine, over the 0.1%
  limit, and the port scores 698. Its e2e rung is `#[ignore]`d. It is in
  the steady-frame strip and the native viewer, but not the gallery or the
  browser shell.

### Changed

- **The scene-graph handle is `ObjectRef`, not `Node`** (#250, breaking).
  `core::Node` is renamed `ObjectRef` and `WeakNode` is `WeakObjectRef`;
  the crate-root re-export follows. The shader-graph `nodes::Node` keeps
  its name. The handle wraps `Object3D` and every other `Rc` handle in the
  crate is already `<Thing>Ref` after the struct it points at, so the
  scene handle now matches `NodeRef`, `SceneRef` and `CameraRef`; why
  this name and not `core::Object` is `docs/api.md` decision 2. Migration
  is a rename: `three_rs::Node` → `three_rs::ObjectRef`, `WeakNode` →
  `WeakObjectRef`. No method moved.
- **`Object3D` has three more public fields**, `listeners`,
  `on_before_render` and `on_after_render` (#159). A struct literal that
  ends in `..Default::default()` still builds; one that names every field
  does not. `Object3D`'s `Debug` is written by hand now and prints whether
  each hook is set; `Clone` copies neither the listeners nor the hooks, as
  three's `copy()` does not. `Scene` gains `on_before_render` and
  `on_after_render`.
- `LightProbeHelper` has a private field, so it can no longer be built
  with a struct literal; `LightProbeHelper::new` is the constructor, as
  before (#159).
- Which fields each material kind reads is declared once, in
  `MaterialKind::table()` (`src/materials/fields.rs`): an exhaustive `match`
  that gives each kind its fragment flow, the fields it reads, the fields it
  is loud about and its draw-time rules. `materials::setup()` picks the flow
  from it, `unsupported_fields()` is derived from it, and the renderer's
  once-per-material warning reads it under one registry, replacing the
  `if`/`else` chain and the two hand-kept rule lists that disagreed (#253).
  A no-GPU test checks every kind's program against its row. No shader
  changes, apart from the `env_map` fix under Fixed.
- **`MrtNode::set_blend_mode` takes `impl Into<BlendMode>`** rather than a
  `Blending`, and returns `&mut Self` so calls chain. `blend_mode()` returns
  a `BlendMode`. A bare `Blending` still converts. Under an MRT, a target's
  first attachment now follows `getBlendMode( texture.name )` as in three:
  the material's blending only when it is named `output`, and no blending
  for any other unset name. Members take their attachment's channel count as
  their type, so a one-channel attachment gets an `f32` output.
- A plain texture sample built outside the fragment stage emits
  `textureSampleLevel( …, 0 )`, as three's `_generateTextureSample()` does.
  It used to emit `textureSample`, which WGSL rejects in a vertex shader.
  The 3dlut page's smoke vertex shader is gated against three's dump.
- **`InstancedBufferAttribute.array` is private**, read through `array()` and
  written through `array_mut()`, which bumps the new `version()`;
  `set_needs_update()` and `id()` join them. `set_matrix_at` / `set_color_at`
  bump the version when they change a value. (#89)
- `step()` builds both operands at the wider type, as `MathNode` does, so a
  scalar edge against a vector emits `step( vec3<f32>( 0.5 ), x )`.
- `hashBlur`'s WGSL gate compares three's loop exactly. It now blurs
  `viewportSharedTexture()`, as `webgpu_backdrop_area` does.
- **`SpotLight::new` and `DirectionalLight::new` start the light at
  `DEFAULT_UP`, (0, 1, 0)**, as three's constructors do. They used to leave
  it at the origin. A light whose position the application never sets now
  shines down from one unit up, as in three; a scene that relied on the old
  origin should set the position itself.
- **A compute kernel with a barrier has no bounds check, and its vars are
  local to `main`**, as `BarrierNode.setup()` makes them in three. Before,
  `workgroup_barrier()` and `storage_barrier()` kernels kept the
  `if ( instanceIndex >= count ) { return; }` guard and module-scope
  `var<private>`s. Without the guard, every invocation of the last workgroup
  runs, as in three: the dispatch is still `ceil( count / workgroup )`, so
  tail invocations index past `count`, and a kernel must guard its own
  accesses, e.g. `If( instanceIndex < count )` around the stores after the
  barrier. See `docs/nodes.md` §84.6.
- **Nested renders save and restore the renderer's state in one place**
  (#252). `RendererUtils.saveRendererState()` / `resetRendererState()` /
  `restoreRendererState()` are one crate-private value in
  `src/renderer/renderer_state.rs`, used through a scope that restores on
  every exit, a panic included. `PassNode`, the display effects (bloom,
  SMAA, TRAA, SSR, GTAO, outline, stereo and the rest), SSAA, PMREM, the
  cube captures and the reflector all use it, where each kept its own
  hand-rolled subset before. Sites calling `resetRendererState()` now also
  clear the render-object function and restore everything three's list
  holds, as three does; no ladder frame changes. `Renderer::render`,
  `render_shared` and `render_nested` share one body.

### Fixed

- A transmissive material drawn `BackSide` reads its own viewport texture,
  copied before the first back-side draw, as three's `viewportBackSideTexture`
  is. The front side's `viewportOpaqueMipTexture()` is now copied at the first
  front-side draw, so the front face of double-sided glass refracts its own
  back faces. The port used to copy once, before either half, and bind that
  copy to both (`docs/nodes.md` §96.3).
- The transmission copies magnify `Nearest`, like three's
  `FramebufferTexture`. `textureBicubicLevel` reads level 0 at an explicit
  level wherever the LOD is below 1, so the filter there is the mag filter
  (`docs/nodes.md` §96.4).
- `ssaaPass` renders its samples with the pass's own MRT and puts the
  frame's MRT back afterwards (#252), as `SSAAPassNode.updateBefore()` does.
  It used to render under whatever MRT the caller had set.
- A map's filters and wrap modes changed after the first draw rebuild the
  program (#276). Three's WebGPU backend folds every texture property's
  `magFilter`, `minFilter`, `wrapS` and `wrapT` into the material cache key;
  the port keyed programs on the material's id and version only, so switching
  a map to `Nearest` (unfilterable: `textureLoad`, no sampler) or changing an
  unfilterable map's `wrap_s` (its `tsl_coord_*` wrap function) kept the stale
  program. The sampler state is now read off the material's textures into the
  dynamic half of the key at every draw. `tests/texture_sampler_rebuild.rs`
  covers it.
- Phong, Lambert and Toon materials zero each lighting accumulator
  (`irradiance`, `directDiffuse`, `directSpecular`, `indirectDiffuse`, and
  Lambert's specular pair) once, right above its first use, as three's dumps
  do (#281). Each accumulator is a var with a zero initialiser, and the flow
  also assigned the same zero explicitly, so the WGSL had every zero twice in
  a row. The physical flow keeps its hoisted zeros but emits each once,
  `clearcoat*`, `radiance` and `iblIrradiance` included.
  `sss_shadow_context_matches_three` no longer drops repeated lines; it
  checks the zero count and position against the dump, and
  `lit_accumulators_are_zeroed_once` covers the other lit flows.
- A depth-stencil texture is sampled through a depth-only view. With
  `RendererParameters::stencil` on, `viewportDepthTexture()`'s copy of the
  `depth24plus-stencil8` canvas depth failed bind-group validation, because
  the view had both aspects. `tests/renderer_viewport_depth.rs` covers it.
- The glTF loader applies `occlusionTexture.strength` as `ao_map_intensity`,
  as three's `GLTFLoader` does. It was ignored, so `pool.glb`'s
  `SPWallsFloorStairs`, which sets it to 0, was darkened by its AO map.
- `positionViewDirection` is `vec3( 0, 0, 1 )` under an orthographic
  camera, as three's is. It was always the perspective
  `normalize( -positionView )`, which moved Phong and physical specular
  highlights under an `OrthographicCamera`.
- `smaa()` renders its input inside the reset renderer state, as three's
  lazily updated input does. A scene pass behind it now clears to opaque
  black instead of the renderer's clear alpha, so an anti-aliased line over
  an empty background is no longer brightened back by `renderOutput`'s
  unpremultiply.
- glTF `alphaMode: MASK` now sets `alpha_test = alphaCutoff`. Before, masked
  cut-outs drew as solid quads.
- A `negate()` read more than once becomes a shared `var`, as three's
  `MathNode` does. It used to be inlined at every read.
- A `Fn()` block read twice counts its result twice, so the result is
  promoted to a `var` where three promotes it.
- `GaussianBlurNode::render()` runs its input's update-before first. On the
  first frame, a blur over an `rtt()` or another display node used to size
  its targets from a 1×1 input.
- A `HemisphereLight` with no `AmbientLight` beside it no longer has its
  irradiance overwritten with zero before the Phong, Lambert and Toon models
  read it.
- An `InstancedMesh`'s `instanceMatrix` and `instanceColor` are no longer
  written to the GPU on every draw: each attribute keeps one buffer and is
  re-written only when its version moves, and each write counts in
  `info.build.buffers_written`. The render list no longer copies the arrays
  each frame either. A still 131072-instance mesh goes from about 25 ms a
  frame to about 3 ms (`benches/instanced_mesh.rs`). (#89)
- A lit `MeshBasicNodeMaterial` zeroes `indirectDiffuse` before it adds to
  it, as `BasicLightingModel` does.
- **Skinned shadow casters** are skinned in directional and spot shadow maps.
  Point-light shadows of skinned meshes are still unskinned. (#163)
- A texture sampled outside the fragment stage, such as in a `positionNode`,
  emits `textureSampleLevel( …, 0 )`, as three does. It used to emit
  `textureSample`, which WGSL rejects in a vertex shader.
- A background that is an inline `Fn()` call is built inside the skybox
  material, as three builds every `Fn` body. So `normalWorld` in it is the
  back-side normal.
- A Sprite, Points or Line2 material with `env_map` set no longer samples
  it (#253). Only `MeshBasicNodeMaterial.setupEnvironment()` wraps the env
  map in a `BasicEnvironmentNode` in three; the port's unlit flow sampled it
  for every kind that reached it, while `unsupported_fields()` warned that
  those kinds ignore it. The warning stays; the sample is gone.
- A glTF that lists `KHR_materials_iridescence` under `extensionsRequired`
  loads (#330). The loader has read the extension since
  `webgpu_loader_gltf_iridescence`, but it was missing from the list of
  extensions the required-extension check accepts, so such a file was
  refused. `IridescenceLamp.glb` only lists it under `extensionsUsed`.
- `cargo run --example web_manifests` records `webgpu_lightprobe_cubecamera`
  again (#271). Its `init()` became `async` and the generator dropped the
  future without running it, so a regeneration wrote an empty manifest for
  the page. It now blocks on the future, as the page's own `main()` does.

## sdf-text 0.3.0 - 2026-10-05

Breaking only in what it depends on: it moves to `three-rs` 0.3, whose
scene-graph handle is `ObjectRef` (#250), and exposes that type where it
exposed `Node`. No API of its own changed.

## three-rs-controls 0.2.0 - 2026-10-05

Breaking only in what it depends on: it moves to `three-rs` 0.3, whose
scene-graph handle is `ObjectRef` (#250). No API of its own changed.

## [0.2.0] - 2026-09-29

Ships with `sdf-text` 0.2.0 and the first release of `three-rs-controls`
(0.1.0); their sections follow this one.

### Changed

Breaking changes, settled in [`docs/api.md`](docs/api.md) after 0.1.0's first
outside consumers and batched together for the 0.2.0 release:

- **`Node` is a newtype**, not a `pub type Node = Rc<RefCell<Object3D>>` alias,
  with the tree operations (`add`, `children`, `matrix_world`, ...) inherent
  instead of living on a separately-imported `Object3DNode` trait. Call sites
  are unchanged; `use three_rs::core::Object3DNode` is no longer needed.
  `WeakNode` gets the same treatment and `Rc::ptr_eq` becomes `Node::ptr_eq`.
  In the same change, **`Mesh::new` takes the material**:
  `Mesh::new(geometry, material)`, matching `new Mesh(geometry, material)`,
  instead of `Mesh::new(geometry)` followed by setting `.material` by hand.
  (#72)
- **Fallible entry points return `Result`.** Loaders, `Renderer::new`,
  `Renderer::with_instance`, `Renderer::read_canvas_pixels`,
  `RenderTarget::new_with_options`, `DepthTexture::set_type`,
  `AnimationClip`/`KeyframeTrack` parsing and `VectorFont::parse` return
  `three_rs::Error` (or `sdf_text::Error`) instead of panicking. Both error
  enums are `#[non_exhaustive]`. Constructors, geometry builders and the rest
  of the scene-graph API stay infallible. (#74)
- **`Renderer::with_device(parameters, adapter, device, queue)`** lets a host
  that already owns a `wgpu::Device` and `Queue` hand them to the renderer
  instead of the renderer creating its own; `Renderer::new` and
  `with_instance` now end in it. `Texture::external(gpu, color_space)` wraps
  a `wgpu::Texture` the renderer never re-uploads or destroys, and
  `Texture::set_data` / `set_needs_update` / `version` let a texture whose
  pixels change every frame (a screencast, a shared-memory client buffer)
  keep its GPU allocation instead of being recreated. (#64)
- **Passes render themselves.** `PassNode`, `RttNode` and `BloomNode` are now
  `Rc` handles with `&self` setters; give one its scene and camera with
  `pass(scene, camera)` or `set_scene`, and the renderer runs it from its
  `updateBefore()` hook the first time a frame samples the pass's texture,
  the way three.js does. Their explicit `render()` methods are deprecated
  (see *Removed*). (#206)
- **A scene's or material's environment is an `Environment` enum** —
  `Environment::Pmrem(PmremHandle)` or `Environment::Node(EnvironmentNode)` —
  instead of a raw PMREM handle, so an environment can be a generated cube or
  a graph of `pmremTexture()` reads. (#208)
- **Options structs are `#[non_exhaustive]`**, so a field added later is not
  a break: `PassOptions`, `RenderTargetOptions`, `RendererParameters`,
  `GaussianBlurOptions`, `BoxBlurOptions`, `HashBlurOptions`,
  `RadialBlurOptions`, `Billboarding`, `ExtrudeGeometryOptions`,
  `TextGeometryOptions`, `ReflectorParameters`, `OverrideNodes`,
  `Ktx2Support`, `RaycasterParams`, and sdf-text's `LayoutParams` and
  `BatchedTextOptions`. Replace `RendererParameters { antialias: true }` (and
  `S { a, ..S::default() }`) with `let mut p = RendererParameters::default();
  p.antialias = true;`. `ComputeFlow` literals become `ComputeFlow::new(
  statements, count)`, with `workgroup_size`, `name` and `on_init` set as
  fields afterwards; `MaterialFlow` literals become `MaterialFlow::new(output,
  position)`. `Info`, `RenderCounts`, `BuildCounts`, `MemoryCounts`,
  `ComputeCounts` and sdf-text's `TextRenderInfo` are `#[non_exhaustive]` too:
  read their fields, and destructure them with `..`. (`docs/api.md` decision
  3; #217)
- **One `ColorSpace`.** `math::ColorSpace` and `textures::ColorSpace` are
  merged into `three_rs::math::ColorSpace` (also `three_rs::ColorSpace`),
  with the variants `NoColorSpace`, `Srgb` and `LinearSrgb`. Replace
  `textures::ColorSpace` with `math::ColorSpace`. `ColorManagement::convert`,
  `working_to_color_space`, `color_space_to_working` and `get_transfer` take a
  `ColorSpace` instead of an `Option<ColorSpace>`: write
  `ColorSpace::NoColorSpace` where you passed `None`, and drop the `Some(..)`.
  The HDR, cube HDR, Ultra HDR and KTX2 loaders now tag linear textures
  `LinearSrgb` rather than `NoColorSpace`, as three.js does. Both sample the
  same way. (#216)
- **Acronyms in public names use Rust casing** (API Guidelines C-CASE), with
  the three.js name in the doc comment:
  `ColorSpace::SRGB` becomes `Srgb`, `ColorSpace::LinearSRGB` becomes `LinearSrgb`,
  `GLTFLoader` becomes `GltfLoader`, and
  `CoordinateSystem::WebGL`/`WebGPU` become `WebGl`/`WebGpu`.
  Dimension suffixes (`Data3DTexture`), axis orders (`EulerOrder::XYZ`) and
  glam-style vector types (`Type::UVec2`) are unchanged; see
  [`docs/api.md`](docs/api.md) decision 3. (#216)
- **The public surface was audited** (`docs/api.md` decision 11, #213).
  About 290 items that were public only for the crate's own tests and
  examples are now `pub(crate)`, 79 more are `#[doc(hidden)]` (the grader
  readbacks, the `draco`/`meshopt` loader modules), and about 25 dead items
  are gone, among them `Renderer::program_builds` and `ColorManagement`'s
  deprecated helpers. Items re-exported one level up lost their long paths:
  import them from the parent module. `CurveVector` is sealed. 18 enums are
  `#[non_exhaustive]`, `nodes::Node` among them, so match them with a `_`
  arm.
- **`RenderCamera` is sealed**, matching `CurveVector`: it cannot be
  implemented for a type outside this crate. Nothing that legitimately used
  it as a trait object or bound needs to change. (#218)
- **`NodeRef`, `RootId` and `ActionHandle` are opaque handles**: their tuple
  field is private. `NodeRef::node()` (or `as_rc()` for the `Rc<Node>`
  itself) replaces reading `.0`; `RootId::MIXER_ROOT` replaces
  `RootId(0)`. `ActionHandle` and `RootId` are otherwise unchanged — get one
  from the `AnimationMixer` that owns it. (#218)

Other changes:

- The `rust-version` in `Cargo.toml` is documented as 1.90, which is what the
  lockfile already needed. (#73)

### Added

- **glTF loading.** `GltfLoader` for `.gltf`/`.glb` (#119), with
  `KHR_materials_sheen` (#122), `KHR_materials_anisotropy` (#124),
  `KHR_draco_mesh_compression` via `draco-core` (#150), `KHR_texture_basisu`
  / KTX2 textures (#176), `EXT_meshopt_compression` (#182),
  `EXT_texture_webp` (#183, AVIF evaluated and left out), and
  `KHR_materials_diffuse_roughness` with the EON diffuse lobe (#204). A required
  extension the loader cannot read is now a load error rather than a
  silently wrong scene (#125), and every glTF texture reference is a
  `GltfTextureRef` carrying its own sampler and wrap state (#127).
- **Post-processing.** SSAA (#100), selective bloom and `uniformArray()`
  (#108), a previous-frame texture and pass `getOutput` hook (#109),
  anamorphic flare (`rtt()`, node-valued loop bounds, mirrored-repeat wrap)
  (#111), chromatic aberration (#118), a node library covering GaussianBlur,
  Sobel, DotScreen, RGBShift, Transition, AfterImage, Pixelation, hashBlur
  and boxBlur (#148), FXAA (#197) and halftone (#209).
- **PMREM environment lighting.** HDR and half-float texture loading and
  readback (#102); `PMREMGenerator` ports `from_cubemap` (#105),
  `from_equirectangular` (#107, plus `UltraHDRLoader`, #117), `from_scene`
  (#110, #112) and the furnace-test path (#110), each gated against three's
  own numbers; `RoomEnvironment` (#118); an LDR cubemap upload path for
  `webgpu_materials_envmaps` and `_cubemap_mipmaps` (#114).
- **Compute.** Compute kernels and storage buffers (#96); indirect
  draw/dispatch, atomics and workgroup memory (#178); `Data3DTexture` and
  storage textures (#175).
- **Rendering.** Multiple render targets and MRT readback (#106, #207);
  `Renderer::copy_texture_to_texture` and in-place partial texture updates
  (#202); Basic and VSM shadow filters with `filterNode`/`shadowNode` hooks
  (#177); occlusion queries and `isOccluded` (#190); `ArrayCamera` and
  user-defined `LightingModel`s (#191); `reflector()`, a planar mirror node
  (#208); layer-based render filtering (#203); `MeshToonNodeMaterial` and a
  toon outline pass (#193); `BatchedMesh` drawn as one `drawIndexed` per
  range (#95); fat lines (`Line2NodeMaterial` and the `lines` addon) with
  viewport/scissor state and `CatmullRomCurve3` (#101, #104); `Raycaster`,
  `Sprite` and instanced sprites (#149, #192); skinned and instanced points
  (#199); an `alphaHash` blend mode and multi-material geometry groups
  (#201); `textureGrad`/`textureGather` sampling (#188); per-object uniform
  buffers and `wgslFn` varyings (#116); `wgslFn` and a MaterialX node
  function library for TSL (#98, #151); the direct clearcoat lighting lobe,
  with every other unsupported material field now warning once (or, via
  `check_supported()`/`unsupported_fields()`, failing before the first
  frame) instead of being silently ignored (#181).
- **Nodes.** `Node::Custom(Rc<dyn CustomNode>)` for user node types that
  compose existing variants, `tsl::custom()`, and `tsl::context()` /
  `tsl::isolate()` (`.context()` / `.isolate()`) for three's `ContextNode`
  and `IsolateNode`, sharing one parent-chained cache during a build (#185,
  #189, #194).
- **Geometry, math and cameras.** `Shape`, `Path` and the curve family
  (`CurvePath`, Béziers, ellipses/arcs, splines) with `ShapeUtils`/Earcut
  triangulation (#180); `Fog` and `FogExp2` behind `scene.fog` (#145);
  `Box3::set_from_object` and a camera-fit helper (#79); `project`/
  `unproject` on any camera, and `crossed` (#77); `OrthographicCamera::
  look_at`, matching the perspective camera (#83); `RenderCamera::
  set_view_offset` and render-pipeline before/after hooks (#186); mutable
  geometry attributes and render-target readback (#81); a cached geometry
  bounding box and sphere (#136).
- **Controls.** `OrbitControls`, in the native viewer and the browser
  (#130); map-style controls over a curved ground (#86).
- **Browser.** The graded examples run in the browser on wasm32 + WebGPU,
  animated on a clock (#129, #130), with a live gallery published to GitHub
  Pages (#131).
- **Diagnostics.** `Renderer::info()` reports per-frame draw-call and
  triangle counts (#76).
- **Documentation.** Every public item in `three-rs`, `sdf-text` and
  `three-rs-controls` has a doc comment naming the three.js (or lib3) item it
  ports, each crate has a crate-level overview with an example, and
  `#![warn(missing_docs)]` keeps it that way (#215, #219–#225). A
  `CHANGELOG.md`, a code of conduct and issue templates were added (#212).
- 69 more three.js examples graded green since 0.1.2, for 79 in total — see
  the README's gallery table for the full list.

### Fixed

- `texture()` reads an unfilterable map with `textureLoad` instead of a
  filtering sample. (#121)
- An instanced attribute uploads once per array instead of once per draw.
  (#90)
- The renderer keeps uniform buffers, views, samplers and bind groups across
  frames instead of rebuilding them every frame. (#138)
- The texture and view caches are swept by liveness, closing a leak on
  long-running scenes. (#174)
- `map` is read on every material path, and `vertexColors` is honoured.
  (#78)
- Non-skinned glTF materials read a `vec4` `COLOR_0`, matching skinned ones.
  (#113)

### Removed

- **`PassNode::render`, `RttNode::render` and `BloomNode::render()`**,
  deprecated since the passes-render-themselves change above, are removed.
  Give a pass its scene and camera and the renderer runs it automatically.
- `d3-hierarchy` moved out of this workspace into its own repository; its
  examples and gates no longer live here. The SDF examples and gates moved
  into `sdf-text` in the same change. (#66)

## sdf-text 0.2.0 - 2026-09-29

Breaking, because of the `Result` and `Option` signatures below; it depends on
`three-rs` 0.2.

### Changed

- `sdf_text::Error`, a `#[non_exhaustive]` crate-level error enum, replaces
  the remaining panics on fallible paths, mirroring `three-rs::Error`.
- **`BatchedText::add_text` returns `Option<usize>`** (`None` at capacity)
  and **`Text::member_id` returns `Option<usize>`** (`None` when the member
  has not joined a batch), replacing the `-1`-sentinel `i64` both used to
  return. (#218)

### Added

- `VectorFont::measure()`, for laying out text before there is an object to
  measure. (#75)
- A refilled `BatchedText`'s newly-added glyphs draw without waiting for a
  full rebuild. (#85)
- Batch members honour their own full `matrix_world`, and a batch's bounds
  come from its members rather than its node. (#75)
- Roboto ships inside the package so the example runs standalone. (#75)

## three-rs-controls 0.1.0 - 2026-09-29

### Added

- First release: `MapControls`, a map camera over a ground with curvature,
  in the spirit of three.js' `MapControls` and damped the way camera-controls
  damps, for `three-rs` 0.2. (#86, #92)

## [0.1.2] - 2026-09-13

### Fixed

- Geometry, attribute and texture caches are keyed by never-reused ids
  instead of `Rc` address, closing a freed-address ABA bug a two-plane
  dendrogram scene hit. (#58)

_Ships alongside the 0.1.1 fix, both already on `main` before this tag._

## [0.1.1] - 2026-09-13

### Fixed

- Program cache keys are bindings hashed by identity and shape instead of
  their `Debug` string, so a frame with a large texture no longer formats
  its pixels into a cache key. (#56)

## [0.1.0] - 2026-09-13

### Added

- First crates.io release: three.js core and math (`Object3D` scene graph,
  `BufferGeometry`, cameras, `Vector`/`Matrix`/`Quaternion`/`Euler`/`Color`),
  the `WebGPURenderer` port on wgpu with a TSL-generated node system, the
  core materials, lights and shadow maps, and the first graded examples.

[Unreleased]: https://github.com/oneilltomhq/three-rs/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/oneilltomhq/three-rs/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/oneilltomhq/three-rs/compare/v0.1.2...v0.2.0
[0.1.2]: https://github.com/oneilltomhq/three-rs/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/oneilltomhq/three-rs/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/oneilltomhq/three-rs/releases/tag/v0.1.0
