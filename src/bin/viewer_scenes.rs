/// An example's three.js name: its module's, unless the table gives one.
/// Three's `webgpu_textures_2d-array_compressed` has a hyphen, which a Rust
/// module name cannot.
macro_rules! example_name {
    ($module:ident) => {
        stringify!($module)
    };
    ($module:ident $name:literal) => {
        $name
    };
}

/// The example's `init()`, driven to completion when it is `async` — a row
/// that carries `await`, for a page whose `init()` awaits something. Native
/// code can block, and the futures a port's `init()` awaits (a readback) are
/// already finished natively, so blocking on them is free.
///
/// A row's trailing words are flags, in any order: `await`, and for the
/// viewer `film` (the page has its own film path, `film( app, delta )`) and
/// `pointer` (the page listens to the pointer, `pointer_move( app, x, y )`).
macro_rules! example_init {
    ($module:ident) => {
        $module::init()
    };
    ($module:ident await $( $flag:ident )*) => {
        pollster::block_on($module::init())
    };
    ($module:ident $other:ident $( $flag:ident )*) => {
        example_init!($module $( $flag )*)
    };
}

// Read by both the viewer and the manifest generator. Keep indices stable.
examples! {
    web DepthTexture, webgpu_depth_texture, "../../examples/webgpu_depth_texture.rs";
    web InstanceMesh, webgpu_instance_mesh, "../../examples/webgpu_instance_mesh.rs";
    web MaterialsBasic, webgpu_materials_basic, "../../examples/webgpu_materials_basic.rs";
    web Rtt, webgpu_rtt, "../../examples/webgpu_rtt.rs";
    web LightsPhong, webgpu_lights_phong, "../../examples/webgpu_lights_phong.rs";
    web Morphtargets, webgpu_morphtargets, "../../examples/webgpu_morphtargets.rs";
    web Shadowmap, webgpu_shadowmap, "../../examples/webgpu_shadowmap.rs";
    web LightsPhysical, webgpu_lights_physical, "../../examples/webgpu_lights_physical.rs";
    web PostprocessingMasking, webgpu_postprocessing_masking, "../../examples/webgpu_postprocessing_masking.rs";
    web TslGalaxy, webgpu_tsl_galaxy, "../../examples/webgpu_tsl_galaxy.rs";
    web Skinning, webgpu_skinning, "../../examples/webgpu_skinning.rs";
    web MeshBatch, webgpu_mesh_batch, "../../examples/webgpu_mesh_batch.rs";
    web PostprocessingRadialBlur, webgpu_postprocessing_radial_blur, "../../examples/webgpu_postprocessing_radial_blur.rs";
    web Materials, webgpu_materials, "../../examples/webgpu_materials.rs";
    web PostprocessingSsaa, webgpu_postprocessing_ssaa, "../../examples/webgpu_postprocessing_ssaa.rs";
    web PmremCubemap, webgpu_pmrem_cubemap, "../../examples/webgpu_pmrem_cubemap.rs";
    web PostprocessingBloomSelective, webgpu_postprocessing_bloom_selective, "../../examples/webgpu_postprocessing_bloom_selective.rs";
    web ComputePoints, webgpu_compute_points, "../../examples/webgpu_compute_points.rs";
    web LinesFat, webgpu_lines_fat, "../../examples/webgpu_lines_fat.rs";
    web LinesFatRaycasting, webgpu_lines_fat_raycasting, "../../examples/webgpu_lines_fat_raycasting.rs";
    web PmremTest, webgpu_pmrem_test, "../../examples/webgpu_pmrem_test.rs";
    web PostprocessingDifference, webgpu_postprocessing_difference, "../../examples/webgpu_postprocessing_difference.rs";
    web PostprocessingDirect, webgpu_postprocessing_direct, "../../examples/webgpu_postprocessing_direct.rs";
    web FurnaceTest, webgpu_furnace_test, "../../examples/webgpu_furnace_test.rs";
    web PostprocessingAnamorphic, webgpu_postprocessing_anamorphic, "../../examples/webgpu_postprocessing_anamorphic.rs";
    web PmremScene, webgpu_pmrem_scene, "../../examples/webgpu_pmrem_scene.rs";
    web PostprocessingBloom, webgpu_postprocessing_bloom, "../../examples/webgpu_postprocessing_bloom.rs";
    web MaterialsEnvmaps, webgpu_materials_envmaps, "../../examples/webgpu_materials_envmaps.rs";
    web MaterialsCubemapMipmaps, webgpu_materials_cubemap_mipmaps, "../../examples/webgpu_materials_cubemap_mipmaps.rs";
    web PostprocessingBloomEmissive, webgpu_postprocessing_bloom_emissive, "../../examples/webgpu_postprocessing_bloom_emissive.rs";
    web InstanceUniform, webgpu_instance_uniform, "../../examples/webgpu_instance_uniform.rs";
    web TslInteroperability, webgpu_tsl_interoperability, "../../examples/webgpu_tsl_interoperability.rs";
    web PmremEquirectangular, webgpu_pmrem_equirectangular, "../../examples/webgpu_pmrem_equirectangular.rs";
    web PostprocessingCa, webgpu_postprocessing_ca, "../../examples/webgpu_postprocessing_ca.rs";
    web LoaderGltf, webgpu_loader_gltf, "../../examples/webgpu_loader_gltf.rs";
    web Mrt, webgpu_mrt, "../../examples/webgpu_mrt.rs";
    web CustomFogBackground, webgpu_custom_fog_background, "../../examples/webgpu_custom_fog_background.rs";
    web LoaderGltfSheen, webgpu_loader_gltf_sheen, "../../examples/webgpu_loader_gltf_sheen.rs";
    web Deferred, webgpu_deferred, "../../examples/webgpu_deferred.rs";
    web LoaderGltfAnisotropy, webgpu_loader_gltf_anisotropy, "../../examples/webgpu_loader_gltf_anisotropy.rs";
    web LoaderGltfTransmission, webgpu_loader_gltf_transmission, "../../examples/webgpu_loader_gltf_transmission.rs";
    web MaterialsTextureManualmipmap, webgpu_materials_texture_manualmipmap, "../../examples/webgpu_materials_texture_manualmipmap.rs";
    web TslVfxFlames, webgpu_tsl_vfx_flames, "../../examples/webgpu_tsl_vfx_flames.rs";
    web ProceduralTexture, webgpu_procedural_texture, "../../examples/webgpu_procedural_texture.rs";
    web PostprocessingSobel, webgpu_postprocessing_sobel, "../../examples/webgpu_postprocessing_sobel.rs";
    web PostprocessingFxaa, webgpu_postprocessing_fxaa, "../../examples/webgpu_postprocessing_fxaa.rs";
    web PostprocessingTransition, webgpu_postprocessing_transition, "../../examples/webgpu_postprocessing_transition.rs";
    web TslRagingSea, webgpu_tsl_raging_sea, "../../examples/webgpu_tsl_raging_sea.rs";
    web TslAngularSlicing, webgpu_tsl_angular_slicing, "../../examples/webgpu_tsl_angular_slicing.rs";
    web Textures2dArrayCompressed, webgpu_textures_2d_array_compressed, "../../examples/webgpu_textures_2d-array_compressed.rs", "webgpu_textures_2d-array_compressed";
    web ComputeTexture, webgpu_compute_texture, "../../examples/webgpu_compute_texture.rs";
    web VolumePerlin, webgpu_volume_perlin, "../../examples/webgpu_volume_perlin.rs";
    web ShadowmapVsm, webgpu_shadowmap_vsm, "../../examples/webgpu_shadowmap_vsm.rs";
    web ShadowmapPointlight, webgpu_shadowmap_pointlight, "../../examples/webgpu_shadowmap_pointlight.rs";
    web StructDrawindirect, webgpu_struct_drawindirect, "../../examples/webgpu_struct_drawindirect.rs";
    web Particles, webgpu_particles, "../../examples/webgpu_particles.rs";
    web Clearcoat, webgpu_clearcoat, "../../examples/webgpu_clearcoat.rs";
    web ModifierCurve, webgpu_modifier_curve, "../../examples/webgpu_modifier_curve.rs";
    web CameraArray, webgpu_camera_array, "../../examples/webgpu_camera_array.rs";
    web Sprites, webgpu_sprites, "../../examples/webgpu_sprites.rs";
    web InstanceSprites, webgpu_instance_sprites, "../../examples/webgpu_instance_sprites.rs";
    web MaterialsToon, webgpu_materials_toon, "../../examples/webgpu_materials_toon.rs";
    web Occlusion, webgpu_occlusion, "../../examples/webgpu_occlusion.rs";
    web FogHeight, webgpu_fog_height, "../../examples/webgpu_fog_height.rs";
    web ShadowmapOpacity, webgpu_shadowmap_opacity, "../../examples/webgpu_shadowmap_opacity.rs";
    web MultipleRendertargets, webgpu_multiple_rendertargets, "../../examples/webgpu_multiple_rendertargets.rs";
    web MultipleRendertargetsReadback, webgpu_multiple_rendertargets_readback, "../../examples/webgpu_multiple_rendertargets_readback.rs";
    web Texturegrad, webgpu_texturegrad, "../../examples/webgpu_texturegrad.rs";
    web Texturegather, webgpu_texturegather, "../../examples/webgpu_texturegather.rs";
    web LightsSelective, webgpu_lights_selective, "../../examples/webgpu_lights_selective.rs";
    web LoaderGltfCompressed, webgpu_loader_gltf_compressed, "../../examples/webgpu_loader_gltf_compressed.rs";
    web Equirectangular, webgpu_equirectangular, "../../examples/webgpu_equirectangular.rs";
    web SkinningPoints, webgpu_skinning_points, "../../examples/webgpu_skinning_points.rs";
    web InstancePoints, webgpu_instance_points, "../../examples/webgpu_instance_points.rs";
    web TexturesPartialupdate, webgpu_textures_partialupdate, "../../examples/webgpu_textures_partialupdate.rs";
    web Layers, webgpu_layers, "../../examples/webgpu_layers.rs";
    web LoaderGltfDiffuseRoughness, webgpu_loader_gltf_diffuse_roughness, "../../examples/webgpu_loader_gltf_diffuse_roughness.rs";
    web CubemapMix, webgpu_cubemap_mix, "../../examples/webgpu_cubemap_mix.rs";
    web Mirror, webgpu_mirror, "../../examples/webgpu_mirror.rs";
    web TslHalftone, webgpu_tsl_halftone, "../../examples/webgpu_tsl_halftone.rs";
    web TslEarth, webgpu_tsl_earth, "../../examples/webgpu_tsl_earth.rs";
    web Lightprobe, webgpu_lightprobe, "../../examples/webgpu_lightprobe.rs";
    web LightprobeCubecamera, webgpu_lightprobe_cubecamera, "../../examples/webgpu_lightprobe_cubecamera.rs", await;
    web Sky, webgpu_sky, "../../examples/webgpu_sky.rs";
    web Backdrop, webgpu_backdrop, "../../examples/webgpu_backdrop.rs";
    web PostprocessingMotionBlur, webgpu_postprocessing_motion_blur, "../../examples/webgpu_postprocessing_motion_blur.rs";
    web Portal, webgpu_portal, "../../examples/webgpu_portal.rs";
    viewer PostprocessingTraa, webgpu_postprocessing_traa, "../../examples/webgpu_postprocessing_traa.rs";
    web DisplayStereo, webgpu_display_stereo, "../../examples/webgpu_display_stereo.rs";
    web Ocean, webgpu_ocean, "../../examples/webgpu_ocean.rs";
    web Water, webgpu_water, "../../examples/webgpu_water.rs";
    web PostprocessingAo, webgpu_postprocessing_ao, "../../examples/webgpu_postprocessing_ao.rs";
    web PostprocessingGodrays, webgpu_postprocessing_godrays, "../../examples/webgpu_postprocessing_godrays.rs";
    web PostprocessingLensflare, webgpu_postprocessing_lensflare, "../../examples/webgpu_postprocessing_lensflare.rs";
    web PostprocessingDofBasic, webgpu_postprocessing_dof_basic, "../../examples/webgpu_postprocessing_dof_basic.rs";
    web PostprocessingDof, webgpu_postprocessing_dof, "../../examples/webgpu_postprocessing_dof.rs";
    web PostprocessingSsr, webgpu_postprocessing_ssr, "../../examples/webgpu_postprocessing_ssr.rs";
    viewer PostprocessingSmaa, webgpu_postprocessing_smaa, "../../examples/webgpu_postprocessing_smaa.rs";
    viewer PostprocessingPixel, webgpu_postprocessing_pixel, "../../examples/webgpu_postprocessing_pixel.rs";
    viewer PostprocessingSsgi, webgpu_postprocessing_ssgi, "../../examples/webgpu_postprocessing_ssgi.rs";
    web PostprocessingSss, webgpu_postprocessing_sss, "../../examples/webgpu_postprocessing_sss.rs";
    web Postprocessing3dlut, webgpu_postprocessing_3dlut, "../../examples/webgpu_postprocessing_3dlut.rs";
    web PostprocessingOutline, webgpu_postprocessing_outline, "../../examples/webgpu_postprocessing_outline.rs";
    web Oit, webgpu_oit, "../../examples/webgpu_oit.rs";
    viewer PostprocessingRetro, webgpu_postprocessing_retro, "../../examples/webgpu_postprocessing_retro.rs";
    viewer PostprocessingSsrDenoise, webgpu_postprocessing_ssr_denoise, "../../examples/webgpu_postprocessing_ssr_denoise.rs";
    viewer UpscalingFsr1, webgpu_upscaling_fsr1, "../../examples/webgpu_upscaling_fsr1.rs";
    web Clipping, webgpu_clipping, "../../examples/webgpu_clipping.rs";
    web ClippingStencil, webgpu_clipping_stencil, "../../examples/webgpu_clipping_stencil.rs";
    web LoaderGltfIridescence, webgpu_loader_gltf_iridescence, "../../examples/webgpu_loader_gltf_iridescence.rs";
    web MaterialsTransmission, webgpu_materials_transmission, "../../examples/webgpu_materials_transmission.rs";
    viewer UpscalingTaau, webgpu_upscaling_taau, "../../examples/webgpu_upscaling_taau.rs";
    web Tonemapping, webgpu_tonemapping, "../../examples/webgpu_tonemapping.rs";
    web MorphtargetsFace, webgpu_morphtargets_face, "../../examples/webgpu_morphtargets_face.rs";
    web ParallaxUv, webgpu_parallax_uv, "../../examples/webgpu_parallax_uv.rs";
    web BackdropArea, webgpu_backdrop_area, "../../examples/webgpu_backdrop_area.rs";
    web VolumeCloud, webgpu_volume_cloud, "../../examples/webgpu_volume_cloud.rs";
    web MrtMask, webgpu_mrt_mask, "../../examples/webgpu_mrt_mask.rs";
    web MaterialsDisplacementmap, webgpu_materials_displacementmap, "../../examples/webgpu_materials_displacementmap.rs";
    web ReflectionRoughness, webgpu_reflection_roughness, "../../examples/webgpu_reflection_roughness.rs";
    web LoaderGltfDispersion, webgpu_loader_gltf_dispersion, "../../examples/webgpu_loader_gltf_dispersion.rs";
    web CubemapDynamic, webgpu_cubemap_dynamic, "../../examples/webgpu_cubemap_dynamic.rs";
    web Textures2dArray, webgpu_textures_2d_array, "../../examples/webgpu_textures_2d-array.rs", "webgpu_textures_2d-array";
    web Caustics, webgpu_caustics, "../../examples/webgpu_caustics.rs";
    web SkinningInstancing, webgpu_skinning_instancing, "../../examples/webgpu_skinning_instancing.rs";
    web CustomFogScattering, webgpu_custom_fog_scattering, "../../examples/webgpu_custom_fog_scattering.rs";
    web Sandbox, webgpu_sandbox, "../../examples/webgpu_sandbox.rs";
    web CubemapAdjustments, webgpu_cubemap_adjustments, "../../examples/webgpu_cubemap_adjustments.rs";
    web ComputeTexture3d, webgpu_compute_texture_3d, "../../examples/webgpu_compute_texture_3d.rs";
    web MaterialsEnvmapsGroundprojected, webgpu_materials_envmaps_groundprojected, "../../examples/webgpu_materials_envmaps_groundprojected.rs";
    web LightsSpotlight, webgpu_lights_spotlight, "../../examples/webgpu_lights_spotlight.rs";
    web ParticlesSoft, webgpu_particles_soft, "../../examples/webgpu_particles_soft.rs";
    web Lensflares, webgpu_lensflares, "../../examples/webgpu_lensflares.rs";
    web MaterialsLightmap, webgpu_materials_lightmap, "../../examples/webgpu_materials_lightmap.rs";
    web LightsIesSpotlight, webgpu_lights_ies_spotlight, "../../examples/webgpu_lights_ies_spotlight.rs";
    web LinesFatWireframe, webgpu_lines_fat_wireframe, "../../examples/webgpu_lines_fat_wireframe.rs";
    web MaterialsSss, webgpu_materials_sss, "../../examples/webgpu_materials_sss.rs";
    web AnimationRetargetingReadyplayer, webgpu_animation_retargeting_readyplayer, "../../examples/webgpu_animation_retargeting_readyplayer.rs";
    web ComputeGeometry, webgpu_compute_geometry, "../../examples/webgpu_compute_geometry.rs";
    web ReflectionBlurred, webgpu_reflection_blurred, "../../examples/webgpu_reflection_blurred.rs";
    web Lightprobes, webgpu_lightprobes, "../../examples/webgpu_lightprobes.rs";
    web ShadowContact, webgpu_shadow_contact, "../../examples/webgpu_shadow_contact.rs";
    web LightsSunlight, webgpu_lights_sunlight, "../../examples/webgpu_lights_sunlight.rs";
    web GeneratorBuilding, webgpu_generator_building, "../../examples/webgpu_generator_building.rs";
    web ShadowmapCsm, webgpu_shadowmap_csm, "../../examples/webgpu_shadowmap_csm.rs";
    web LightsClustered, webgpu_lights_clustered, "../../examples/webgpu_lights_clustered.rs";
    web LightsDynamic, webgpu_lights_dynamic, "../../examples/webgpu_lights_dynamic.rs";
    web ShadowmapArray, webgpu_shadowmap_array, "../../examples/webgpu_shadowmap_array.rs";
    web BackdropWater, webgpu_backdrop_water, "../../examples/webgpu_backdrop_water.rs";
    web AnimationRetargeting, webgpu_animation_retargeting, "../../examples/webgpu_animation_retargeting.rs";
    web TslProceduralTerrain, webgpu_tsl_procedural_terrain, "../../examples/webgpu_tsl_procedural_terrain.rs";
    web GeometryLoft, webgpu_geometry_loft, "../../examples/webgpu_geometry_loft.rs";
    web TslWood, webgpu_tsl_wood, "../../examples/webgpu_tsl_wood.rs";
    web TslVfxTornado, webgpu_tsl_vfx_tornado, "../../examples/webgpu_tsl_vfx_tornado.rs";
    web VolumeCaustics, webgpu_volume_caustics, "../../examples/webgpu_volume_caustics.rs";
    web ComputeParticlesSnow, webgpu_compute_particles_snow, "../../examples/webgpu_compute_particles_snow.rs";
    web GaussianSplat, webgpu_gaussian_splat, "../../examples/webgpu_gaussian_splat.rs";
    web PostprocessingFog, webgpu_postprocessing_fog, "../../examples/webgpu_postprocessing_fog.rs";
    web LightprobesComplex, webgpu_lightprobes_complex, "../../examples/webgpu_lightprobes_complex.rs";
    web ComputeParticlesRain, webgpu_compute_particles_rain, "../../examples/webgpu_compute_particles_rain.rs";
    web MaterialsRetroreflection, webgpu_materials_retroreflection, "../../examples/webgpu_materials_retroreflection.rs";
    web ComputeWater, webgpu_compute_water, "../../examples/webgpu_compute_water.rs";
    web Reflection, webgpu_reflection, "../../examples/webgpu_reflection.rs";
    viewer Hdr, webgpu_hdr, "../../examples/webgpu_hdr.rs";
    viewer Shadertoy, webgpu_shadertoy, "../../examples/webgpu_shadertoy.rs";
    viewer VolumeLighting, webgpu_volume_lighting, "../../examples/webgpu_volume_lighting.rs";
    viewer VolumeLightingRectarea, webgpu_volume_lighting_rectarea, "../../examples/webgpu_volume_lighting_rectarea.rs";
    viewer VolumeLightingTraa, webgpu_volume_lighting_traa, "../../examples/webgpu_volume_lighting_traa.rs";
    viewer LightsRectarealight, webgpu_lights_rectarealight, "../../examples/webgpu_lights_rectarealight.rs";
    viewer LightsProjector, webgpu_lights_projector, "../../examples/webgpu_lights_projector.rs";
    viewer LoaderTextureKtx2, webgpu_loader_texture_ktx2, "../../examples/webgpu_loader_texture_ktx2.rs";
    viewer MaterialsMatcap, webgpu_materials_matcap, "../../examples/webgpu_materials_matcap.rs";
    viewer ComputeParticles, webgpu_compute_particles, "../../examples/webgpu_compute_particles.rs";
    viewer Camera, webgpu_camera, "../../examples/webgpu_camera.rs";
    viewer InstancePath, webgpu_instance_path, "../../examples/webgpu_instance_path.rs";
    viewer LightsCustom, webgpu_lights_custom, "../../examples/webgpu_lights_custom.rs";
    viewer MaterialsAlphahash, webgpu_materials_alphahash, "../../examples/webgpu_materials_alphahash.rs";
    viewer MaterialsArrays, webgpu_materials_arrays, "../../examples/webgpu_materials_arrays.rs";
    viewer MultisampledRenderbuffers, webgpu_multisampled_renderbuffers, "../../examples/webgpu_multisampled_renderbuffers.rs";
    viewer Postprocessing, webgpu_postprocessing, "../../examples/webgpu_postprocessing.rs";
    viewer PostprocessingAfterimage, webgpu_postprocessing_afterimage, "../../examples/webgpu_postprocessing_afterimage.rs";
    viewer Refraction, webgpu_refraction, "../../examples/webgpu_refraction.rs";
    viewer TexturesAnisotropy, webgpu_textures_anisotropy, "../../examples/webgpu_textures_anisotropy.rs";
    viewer TslComputeAttractorsParticles, webgpu_tsl_compute_attractors_particles, "../../examples/webgpu_tsl_compute_attractors_particles.rs";
    viewer InstancingMorph, webgpu_instancing_morph, "../../examples/webgpu_instancing_morph.rs";
    viewer SkinningInstancingIndividual, webgpu_skinning_instancing_individual, "../../examples/webgpu_skinning_instancing_individual.rs";
    viewer CustomFog, webgpu_custom_fog, "../../examples/webgpu_custom_fog.rs";
    viewer MaterialsEnvmapsBpcem, webgpu_materials_envmaps_bpcem, "../../examples/webgpu_materials_envmaps_bpcem.rs";
    viewer ComputeBirds, webgpu_compute_birds, "../../examples/webgpu_compute_birds.rs", film, pointer;
    viewer MaterialxNoise, webgpu_materialx_noise, "../../examples/webgpu_materialx_noise.rs";
    viewer TslVfxLinkedparticles, webgpu_tsl_vfx_linkedparticles, "../../examples/webgpu_tsl_vfx_linkedparticles.rs", film, pointer;
    viewer LightsPointlights, webgpu_lights_pointlights, "../../examples/webgpu_lights_pointlights.rs";
    viewer ComputeTexturePingpong, webgpu_compute_texture_pingpong, "../../examples/webgpu_compute_texture_pingpong.rs";
    viewer ComputeSortBitonic, webgpu_compute_sort_bitonic, "../../examples/webgpu_compute_sort_bitonic.rs";
    viewer Rendertarget2dArray3d, webgpu_rendertarget_2d_array_3d, "../../examples/webgpu_rendertarget_2d-array_3d.rs", "webgpu_rendertarget_2d-array_3d";
    viewer StorageBuffer, webgpu_storage_buffer, "../../examples/webgpu_storage_buffer.rs";
    viewer WebglLoaderGltfInstancing, webgl_loader_gltf_instancing, "../../examples/webgl_loader_gltf_instancing.rs";
    viewer WebglLoaderTextureHdr, webgl_loader_texture_hdr, "../../examples/webgl_loader_texture_hdr.rs", film;
    viewer WebglLoaderTextureExr, webgl_loader_texture_exr, "../../examples/webgl_loader_texture_exr.rs", film;
    viewer WebglLoaderTextureUltrahdr, webgl_loader_texture_ultrahdr, "../../examples/webgl_loader_texture_ultrahdr.rs";
    web MaterialsVideo, webgpu_materials_video, "../../examples/webgpu_materials_video.rs";
    web VideoPanorama, webgpu_video_panorama, "../../examples/webgpu_video_panorama.rs";
    viewer VideoFrame, webgpu_video_frame, "../../examples/webgpu_video_frame.rs";
    viewer ComputeReduce, webgpu_compute_reduce, "../../examples/webgpu_compute_reduce.rs";
}
