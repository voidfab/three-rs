# Gallery credits

Some of the frames under [`gallery/`](gallery/) render models, textures, fonts, light profiles and colour tables
from three.js's own `examples/` folder. Those files are not in this repository: the e2e ladder, the gallery
generator and the browser shell read them from a three.js checkout, or from three.js's pinned
`raw.githubusercontent.com` URLs, at run time (`examples/web_manifests.rs`). The thumbnails, though, are our renders
of them, so each one is credited here.

Every row below names an asset by its path under three.js r187's `examples/` folder (a path ending in `/` is the
whole folder; `MaterialX/` alone is the MaterialX repository's tree, which `webgpu_loader_materialx` reads as three's
page does), what three.js itself says of its author and licence, where it comes from, and the three.js file that
says so. Nothing here goes beyond that: where three.js names no author or licence the row says "not stated in
three.js", and the asset is credited to the three.js examples it ships with. The images column is every committed
thumbnail whose example reads the asset, from `web/manifests/<example>.json`.

`the_gallery_credits_cover_every_asset` (in `examples/gallery.rs`, run by `cargo test -p three-rs --example
gallery`) fails when a thumbnail's example reads an asset no row covers, or when a row does not list a thumbnail
whose example reads its asset. To add a row: read the asset's folder in three.js for a readme or licence file and
the example page's info text for its credit, then add the row and the thumbnails.

Licences that limit reuse: **CC BY-NC** (`DamagedHelmet`, `venice_mask.glb`), **CC BY-NC-SA 3.0**
(`textures/lensflare/`), the **Humus** cube maps (commercial distribution needs the author's approval), **CPOL**
(`head256x256x109.zip`), and `spiritedaway.ktx2`, frames of a Studio Ghibli film whose licence three.js does not
state.

| asset | author | licence | source | stated in | gallery images |
|---|---|---|---|---|---|
| `fonts/` | MAGENTA Ltd. (MgOpen typefaces) | MgOpen font licence | https://web.archive.org/web/20050528114140/https://ellak.gr/fonts/mgopen/index.en | `fonts/README.md`, `fonts/LICENSE` | `webgpu_materials_toon`, `webgpu_modifier_curve`, `webgpu_tsl_wood` |
| `ies/` | IES Library profiles | not stated in three.js | https://ieslibrary.com/en/home | `ies/README.md` | `webgpu_lights_ies_spotlight` |
| `luts/` | RocketStock; FreePresets.com | not stated in three.js | https://www.rocketstock.com/free-after-effects-templates/35-free-luts-for-color-grading-videos/ ; https://www.freepresets.com/product/free-luts-cinematic/ | `webgpu_postprocessing_3dlut.html` | `webgpu_postprocessing_3dlut` |
| `MaterialX/` | the MaterialX project (Academy Software Foundation): its StandardSurface example documents and the images they name, read from MaterialX's own tree as three's page reads them, not from three.js | Apache-2.0 | https://github.com/AcademySoftwareFoundation/MaterialX | MaterialX's `LICENSE` (three.js names `SAMPLE_PATH` only) | `webgpu_loader_materialx` |
| `materialx/` | not stated in three.js | not stated in three.js | three.js examples | - | `webgpu_loader_materialx` |
| `models/fbx/bunny_thickness.jpg` | Stanford bunny thickness map (three.js; art support by Shaochun Lin) | not stated in three.js | https://github.com/shaochun | `webgpu_materials_sss.html` | `webgpu_materials_sss` |
| `models/fbx/stanford-bunny.fbx` | Stanford bunny (art support by Shaochun Lin) | not stated in three.js | https://github.com/shaochun | `webgpu_materials_sss.html` | `webgpu_materials_sss` |
| `models/fbx/mixamo.fbx` | Mixamo | not stated in three.js | https://www.mixamo.com/ | `webgpu_animation_retargeting_readyplayer.html` | `webgpu_animation_retargeting_readyplayer` |
| `models/gltf/AnisotropyBarnLamp.glb` | Anisotropy Barn Lamp, Khronos glTF-Sample-Assets | not stated in three.js | https://github.com/KhronosGroup/glTF-Sample-Assets/tree/main/Models/AnisotropyBarnLamp | `webgpu_loader_gltf_anisotropy.html` | `webgpu_loader_gltf_anisotropy` |
| `models/gltf/DamagedHelmet/` | Battle Damaged Sci-fi Helmet - PBR by theblueturtle_ | CC BY-NC (Creative Commons Attribution-NonCommercial) | https://sketchfab.com/models/b81008d513954189a063ff901f7abfe4 ; https://github.com/KhronosGroup/glTF-Sample-Models/tree/master/2.0/DamagedHelmet | `models/gltf/DamagedHelmet/README.md` | `webgpu_cubemap_adjustments`, `webgpu_cubemap_mix`, `webgpu_custom_fog_background`, `webgpu_loader_gltf`, `webgpu_mrt`, `webgpu_postprocessing_bloom_emissive` |
| `models/gltf/DiffuseRoughnessParameterSweep.glb` | KHR_materials_diffuse_roughness parameter sweep, Khronos glTF-Sample-Assets | not stated in three.js | https://github.com/KhronosGroup/glTF-Sample-Assets/pull/288 | `webgpu_loader_gltf_diffuse_roughness.html` | `webgpu_loader_gltf_diffuse_roughness` |
| `models/gltf/DispersionTest.glb` | Khronos KHR_materials_dispersion test model | not stated in three.js | https://github.com/KhronosGroup/glTF/tree/main/extensions/2.0/Khronos/KHR_materials_dispersion | `webgpu_loader_gltf_dispersion.html` | `webgpu_loader_gltf_dispersion` |
| `models/gltf/DragonAttenuation.glb` | not stated in three.js | not stated in three.js | three.js examples | - | `webgpu_postprocessing_sobel`, `webgpu_shadowmap_opacity` |
| `models/gltf/IridescenceLamp.glb` | Iridescence Lamp, Khronos glTF-Sample-Models | not stated in three.js | https://github.com/KhronosGroup/glTF-Sample-Models/tree/master/2.0/IridescenceLamp | `webgpu_loader_gltf_iridescence.html` | `webgpu_loader_gltf_iridescence` |
| `models/gltf/IridescentDishWithOlives.glb` | Iridescent Dish With Olives by Eric Chadwick | not stated in three.js | https://github.com/echadwick-artist | `webgpu_loader_gltf_transmission.html` | `webgpu_loader_gltf_transmission` |
| `models/gltf/LeePerrySmith/` | Infinite, 3D Head Scan by Lee Perry-Smith | CC BY 3.0 | www.triplegangers.com ; http://www.ir-ltd.net/ | `models/gltf/LeePerrySmith/LeePerrySmith_License.txt` | `webgpu_compute_geometry` |
| `models/gltf/Michelle.glb` | Mixamo | not stated in three.js | https://www.mixamo.com/ | `webgpu_skinning.html` ("a model from Mixamo") | `webgpu_animation_retargeting`, `webgpu_backdrop`, `webgpu_backdrop_area`, `webgpu_backdrop_water`, `webgpu_mrt_mask`, `webgpu_reflection_blurred`, `webgpu_skinning`, `webgpu_skinning_instancing`, `webgpu_skinning_points`, `webgpu_tsl_halftone` |
| `models/gltf/PrimaryIonDrive.glb` | Primary Ion Drive by Mike Murdock | CC BY 4.0 | https://blog.sketchfab.com/art-spotlight-primary-ion-drive/ | `webgpu_postprocessing_bloom.html` | `webgpu_postprocessing_bloom` |
| `models/gltf/ShaderBall.glb` | not stated in three.js | not stated in three.js | three.js examples | - | `webgpu_loader_materialx` |
| `models/gltf/SheenChair.glb` | Sheen Chair, Khronos glTF-Sample-Models | not stated in three.js | https://github.com/KhronosGroup/glTF-Sample-Models/tree/master/2.0/SheenChair | `webgpu_loader_gltf_sheen.html` | `webgpu_loader_gltf_sheen` |
| `models/gltf/Soldier.glb` | Mixamo | not stated in three.js | https://www.mixamo.com/ | `webgl_animation_multiple.html`, `webgl_animation_skinning_blending.html` | `webgpu_animation_retargeting` |
| `models/gltf/Xbot.glb` | Mixamo | not stated in three.js | https://www.mixamo.com/ | `webgl_animation_skinning_additive_blending.html` | `webgpu_portal`, `webgpu_postprocessing_motion_blur` |
| `models/gltf/bath_day.glb` | Bath day by Stan.St | CC BY 4.0 | https://skfb.ly/opNFG | `webgpu_postprocessing_dof_basic.html` | `webgpu_postprocessing_dof_basic` |
| `models/gltf/coffeeMug.glb` | after the Three.js Journey coffee smoke lesson | not stated in three.js | https://threejs-journey.com/lessons/coffee-smoke-shader | `webgpu_postprocessing_3dlut.html` | `webgpu_postprocessing_3dlut` |
| `models/gltf/coffeemat.glb` | Coffeemat by Roman Red | not stated in three.js | https://sketchfab.com/3d-models/coffeemat-7fb196a40a6e4697aad9ca2f75c8b33d | `webgl_loader_gltf_compressed.html` | `webgpu_loader_gltf_compressed` |
| `models/gltf/duck.glb` | not stated in three.js | not stated in three.js | three.js examples | - | `webgpu_caustics`, `webgpu_compute_water`, `webgpu_volume_caustics` |
| `models/gltf/facecap.glb` | Face Cap | not stated in three.js | https://www.bannaflak.com/face-cap | `webgpu_morphtargets_face.html` | `webgpu_morphtargets_face` |
| `models/gltf/ferrari.glb` | Ferrari 458 Italia by vicent091036 | not stated in three.js | https://sketchfab.com/models/57bf6cc56931426e87494f554df1dab6 | `webgpu_materials_envmaps_groundprojected.html` | `webgpu_materials_envmaps_groundprojected` |
| `models/gltf/ferrari_ao.png` | Ferrari 458 Italia by vicent091036 (its ambient occlusion map) | not stated in three.js | https://sketchfab.com/models/57bf6cc56931426e87494f554df1dab6 | `webgpu_materials_envmaps_groundprojected.html` | `webgpu_materials_envmaps_groundprojected` |
| `models/gltf/gears.glb` | not stated in three.js | not stated in three.js | three.js examples | - | `webgpu_tsl_angular_slicing` |
| `models/gltf/godrays_demo.glb` | not stated in three.js | not stated in three.js | three.js examples | - | `webgpu_postprocessing_godrays` |
| `models/gltf/nemetona.glb` | Nemetona_NatureBeauty by JOJObrush | CC BY 4.0 | https://skfb.ly/pAQvU | `webgpu_postprocessing_sss.html` | `webgpu_postprocessing_sss` |
| `models/gltf/pool.glb` | The Night Pool by syntheticplants | CC BY 4.0 | https://skfb.ly/6WOOR | `webgpu_water.html` | `webgpu_water` |
| `models/gltf/readyplayer.me.glb` | readyplayer.me | not stated in three.js | https://readyplayer.me/ | `webgpu_animation_retargeting_readyplayer.html` | `webgpu_animation_retargeting_readyplayer` |
| `models/gltf/space_ship_hallway.glb` | Space Ship Hallway by yeeyeeman | CC BY 4.0 | https://skfb.ly/6SqUF | `webgpu_postprocessing_lensflare.html` | `webgpu_postprocessing_lensflare` |
| `models/gltf/steampunk_camera.glb` | Steampunk Camera by dylanheyes | CC BY 4.0 | https://skfb.ly/6tqYD | `webgpu_postprocessing_ssr.html` | `webgpu_postprocessing_ssr` |
| `models/gltf/tennyson-bust.glb` | Tennyson bust, Three D Scans | not stated in three.js | https://threedscans.com/lincoln/tennyson/ | `webgpu_postprocessing_ao.html` | `webgpu_postprocessing_ao` |
| `models/gltf/venice_mask.glb` | Venice Mask by DailyArt | CC BY-NC 4.0 | https://sketchfab.com/D.art | `webgpu_tonemapping.html` | `webgpu_tonemapping` |
| `models/json/lightmap/` | textures from OpenGameArt | not stated in three.js | http://opengameart.org/node/7506 ; http://opengameart.org/node/8038 | `models/json/lightmap/readme.txt` | `webgpu_materials_lightmap` |
| `models/json/suzanne_buffergeometry.json` | not stated in three.js | not stated in three.js | three.js examples | - | `webgpu_compute_particles_rain`, `webgpu_instance_mesh` |
| `models/obj/ninja/` | Ninja head from AMD GPU MeshMapper | not stated in three.js | https://web.archive.org/web/2024/https://gpuopen.com/archive/gamescgi/amd-gpu-meshmapper/ | `webgpu_materials_displacementmap.html` | `webgpu_materials_displacementmap` |
| `models/obj/tree.obj` | not stated in three.js | not stated in three.js | three.js examples | - | `webgpu_postprocessing_outline` |
| `models/ply/binary/Lucy100k.ply` | Lucy, Stanford 3D Scanning Repository | not stated in three.js | http://graphics.stanford.edu/data/3Dscanrep/ | `webgl_materials_cubemap_refraction.html` | `webgpu_lights_spotlight`, `webgpu_particles_soft`, `webgpu_postprocessing_fog` |
| `models/spz/lion.v3.spz` | Lion by Renaud | CC BY 4.0 | https://superspl.at/scene/56155c3f | `models/spz/lion.license.txt` | `webgpu_gaussian_splat` |
| `textures/2294472375_24a3b8ef46_o.jpg` | photo by Jón Ragnarsson | not stated in three.js | https://www.flickr.com/photos/jonragnarsson/2294472375/ | `webgpu_equirectangular.html`, `webgpu_materials_envmaps.html` | `webgpu_equirectangular`, `webgpu_postprocessing_masking` |
| `textures/3d/head256x256x109.zip` | Divine Augustine | CPOL (The Code Project Open License) | https://www.codeproject.com/Articles/352270/Getting-started-with-Volume-Rendering | `textures/3d/Readme.txt` | `webgpu_textures_2d-array` |
| `textures/758px-Canestra_di_frutta_(Caravaggio).jpg` | Basket of Fruit, painting by Caravaggio | not stated in three.js | https://en.wikipedia.org/wiki/Basket_of_Fruit_%28Caravaggio%29 | `webgpu_materials_texture_manualmipmap.html` | `webgpu_materials_texture_manualmipmap`, `webgpu_postprocessing_masking` |
| `textures/ambientcg/` | ambientCG | not stated in three.js | https://ambientcg.com/view?id=Ice002 | `webgpu_parallax_uv.html` | `webgpu_parallax_uv` |
| `textures/cube/Bridge2/` | Emil Persson (Humus) | free for any use with credit; commercial distribution needs the author's approval (Humus readme) | http://www.humus.name | `textures/cube/Bridge2/readme.txt` | `webgpu_materials_envmaps` |
| `textures/cube/Park3Med/` | Emil Persson (Humus) | free for any use with credit; commercial distribution needs the author's approval (Humus readme) | http://www.humus.name | `textures/cube/Park3Med/readme.txt` | `webgpu_display_stereo`, `webgpu_pmrem_scene` |
| `textures/cube/SwedishRoyalCastle/` | Emil Persson (Humus) | free for any use with credit; commercial distribution needs the author's approval (Humus readme) | http://www.humus.name | `textures/cube/SwedishRoyalCastle/readme.txt` | `webgpu_instance_uniform`, `webgpu_materials_displacementmap`, `webgpu_postprocessing_dof` |
| `textures/decal/` | not stated in three.js | CC0 1.0 | three.js examples | `textures/decal/LICENSE.TXT` | `webgpu_mirror` |
| `textures/equirectangular/752-hdri-skies-com_1k.hdr` | HDRI Skies | not stated in three.js | https://hdri-skies.com/free-hdris/ | `webgpu_parallax_uv.html` | `webgpu_cubemap_adjustments`, `webgpu_parallax_uv` |
| `textures/equirectangular/blouberg_sunrise_2_1k.hdr` | Blouberg Sunrise 2 by Greg Zaal, Poly Haven | not stated in three.js | https://polyhaven.com/a/blouberg_sunrise_2 | `webgpu_materials_envmaps_groundprojected.html` | `webgpu_compute_water`, `webgpu_materials_envmaps_groundprojected` |
| `textures/equirectangular/ice_planet_close.jpg` | Ice Planet Close, Space Spheremaps | not stated in three.js | https://www.spacespheremaps.com/planetary-spheremaps/ | `webgpu_postprocessing_lensflare.html` | `webgpu_postprocessing_lensflare` |
| `textures/equirectangular/pedestrian_overpass_1k.hdr` | Poly Haven | not stated in three.js | https://polyhaven.com/ | `webgpu_cubemap_adjustments.html` | `webgpu_cubemap_adjustments`, `webgpu_loader_gltf_dispersion`, `webgpu_tsl_procedural_terrain` |
| `textures/equirectangular/royal_esplanade_2k.hdr.jpg` | Royal Esplanade, HDRI Haven (now Poly Haven) | not stated in three.js | https://hdrihaven.com/hdri/?h=royal_esplanade | `webgpu_loader_gltf.html` | `webgpu_custom_fog_background`, `webgpu_deferred`, `webgpu_loader_gltf`, `webgpu_loader_gltf_anisotropy`, `webgpu_loader_gltf_sheen`, `webgpu_loader_gltf_transmission`, `webgpu_materials_transmission`, `webgpu_mrt`, `webgpu_pmrem_equirectangular`, `webgpu_tsl_angular_slicing` |
| `textures/equirectangular/venice_sunset_1k.hdr` | Venice Sunset, HDRI Haven (now Poly Haven) | not stated in three.js | https://hdrihaven.com/hdri/?h=venice_sunset | `webgpu_tonemapping.html` | `webgpu_loader_gltf_iridescence`, `webgpu_tonemapping` |
| `textures/floors/` | not stated in three.js | not stated in three.js | three.js examples | - (the folder has no readme) | `webgpu_mirror`, `webgpu_postprocessing_motion_blur`, `webgpu_reflection` |
| `textures/lensflare/` | ROME "3 Dreams of Black" | CC BY-NC-SA 3.0 | https://rome.mrdoob.com | `textures/lensflare/LICENSE.txt` | `webgpu_lensflares` |
| `textures/noises/perlin/128x128.png` | Perlin Noise Maker | not stated in three.js | http://kitfox.com/projects/perlinNoiseMaker/ | `webgpu_postprocessing_3dlut.html` | `webgpu_postprocessing_3dlut` |
| `textures/pano.mp4` | not stated in three.js | not stated in three.js | three.js examples | - | `webgpu_video_panorama` |
| `textures/planets/earth_bump_roughness_clouds_4096.jpg` | Solar System Scope (resized and merged) | not stated in three.js | https://www.solarsystemscope.com/textures/ | `webgpu_tsl_earth.html` | `webgpu_tsl_earth` |
| `textures/planets/earth_day_4096.jpg` | Solar System Scope (resized and merged) | not stated in three.js | https://www.solarsystemscope.com/textures/ | `webgpu_tsl_earth.html` | `webgpu_tsl_earth` |
| `textures/planets/earth_night_4096.jpg` | Solar System Scope (resized and merged) | not stated in three.js | https://www.solarsystemscope.com/textures/ | `webgpu_tsl_earth.html` | `webgpu_tsl_earth` |
| `textures/sintel.mp4` | the Sintel trailer, the Durian open movie project (Blender Foundation) | not stated in three.js | https://durian.blender.org/ | `webgpu_materials_video.html` | `webgpu_materials_video` |
| `textures/spiritedaway.ktx2` | a loop from the film Spirited Away, Studio Ghibli | not stated in three.js | https://www.ghibli.jp/ | `webgpu_textures_2d-array_compressed.html` | `webgpu_textures_2d-array_compressed` |
| `textures/` | not stated in three.js | not stated in three.js | three.js examples | - | `webgpu_backdrop_water`, `webgpu_caustics`, `webgpu_clearcoat`, `webgpu_cubemap_dynamic`, `webgpu_cubemap_mix`, `webgpu_instance_sprites`, `webgpu_layers`, `webgpu_lightprobe`, `webgpu_lightprobe_cubecamera`, `webgpu_lights_phong`, `webgpu_lights_physical`, `webgpu_lights_selective`, `webgpu_lights_spotlight`, `webgpu_loader_materialx`, `webgpu_materials`, `webgpu_materials_basic`, `webgpu_materials_cubemap_mipmaps`, `webgpu_multiple_rendertargets`, `webgpu_multiple_rendertargets_readback`, `webgpu_ocean`, `webgpu_particles`, `webgpu_particles_soft`, `webgpu_pmrem_cubemap`, `webgpu_pmrem_test`, `webgpu_postprocessing_bloom_emissive`, `webgpu_postprocessing_difference`, `webgpu_postprocessing_dof_basic`, `webgpu_postprocessing_motion_blur`, `webgpu_postprocessing_transition`, `webgpu_reflection_blurred`, `webgpu_reflection_roughness`, `webgpu_rtt`, `webgpu_sandbox`, `webgpu_sprites`, `webgpu_texturegrad`, `webgpu_textures_partialupdate`, `webgpu_tsl_interoperability`, `webgpu_tsl_vfx_flames`, `webgpu_tsl_vfx_tornado`, `webgpu_tsl_wood`, `webgpu_volume_caustics`, `webgpu_water` |
