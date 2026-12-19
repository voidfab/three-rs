//! A `Storage3DTexture` with a mip chain, written one level at a time by
//! kernels that read the level above, as `webgpu_vxgi`'s volume builds its
//! opacity and radiance mips (`VXGIVolume.js`): its `MipStorageTexture3DNode`
//! is a `StorageTexture3DNode` with `setMipLevel( level )`, keyed by texture,
//! access and level so one kernel reads level `n - 1` (`readOnly`) and writes
//! level `n` (`writeOnly`) of the same texture. A prerequisite of the page
//! (TRS49).

use three_rs::nodes::node::StorageAccess;
use three_rs::nodes::tsl::{
    float, instance_index, instanced_array, storage_texture_3d, texture_3d_level, texture_store,
    uint, vec3_join, vec4_join,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::textures::MinFilter;
use three_rs::{Data3DTexture, Renderer, RendererParameters};

/// `( x, y, z )` of invocation `instanceIndex` in a cube of `side`.
fn coord(side: u32) -> [NodeRef; 3] {
    let i = instance_index;
    [
        i().modulo(uint(side)),
        i().div(uint(side)).modulo(uint(side)),
        i().div(uint(side * side)),
    ]
}

#[test]
fn a_kernel_reads_one_mip_of_a_storage_3d_texture_and_writes_the_next() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");

    // `_createTexture( name, HalfFloatType, true, 4, 4, 4 )`.
    let volume = Data3DTexture::storage(4, 4, 4);
    volume.set_format(wgpu::TextureFormat::Rgba16Float);
    volume.set_generate_mipmaps(true);
    volume.set_min_filter(MinFilter::LinearMipmapLinear);
    assert_eq!(volume.mip_level_count(), 3, "4, 2 and 1 texels a side");

    // Level 0: texel ( x, y, z ) holds ( x, y, z, 1 ).
    let [x, y, z] = coord(4);
    renderer
        .compute(&ComputeFlow::new(
            vec![texture_store(
                &storage_texture_3d(&volume),
                vec3_join(vec![x.clone(), y.clone(), z.clone()]),
                vec4_join(vec![
                    x.to_float(),
                    y.to_float(),
                    z.to_float(),
                    float(1.0),
                ]),
            )],
            64,
        ))
        .unwrap();

    // Level 1: the mean of the 2x2x2 block of level 0 under each texel,
    // read through level 0 and written through level 1 in one kernel.
    let source = storage_texture_3d(&volume)
        .set_access(StorageAccess::ReadOnly)
        .set_mip_level(0);
    let target = storage_texture_3d(&volume)
        .set_access(StorageAccess::WriteOnly)
        .set_mip_level(1);
    let [i, j, k] = coord(2);
    let mut sum: Option<NodeRef> = None;
    for (dx, dy, dz) in (0..8u32).map(|n| (n & 1, (n >> 1) & 1, n >> 2)) {
        let texel = source.load(
            vec3_join(vec![
                i.mul(uint(2)).add(uint(dx)),
                j.mul(uint(2)).add(uint(dy)),
                k.mul(uint(2)).add(uint(dz)),
            ])
            .to_ivec3(),
        );
        sum = Some(match sum {
            None => texel,
            Some(sum) => sum.add(texel),
        });
    }
    renderer
        .compute(&ComputeFlow::new(
            vec![texture_store(
                &target,
                vec3_join(vec![i.clone(), j.clone(), k.clone()]),
                sum.unwrap().div(8.0),
            )],
            8,
        ))
        .unwrap();

    // Read back by sampling level 1 at each of its texel centres.
    let out = instanced_array(8, Type::Vec4);
    let centre = vec3_join(vec![i.to_float(), j.to_float(), k.to_float()])
        .add(0.5)
        .div(2.0);
    renderer
        .compute(&ComputeFlow::new(
            vec![out
                .element(instance_index())
                .assign(texture_3d_level(&volume, centre, float(1.0)))],
            8,
        ))
        .unwrap();

    let texels = renderer.read_storage_buffer(&out).unwrap();
    for n in 0..8u32 {
        let (i, j, k) = (n % 2, (n / 2) % 2, n / 4);
        let want = [
            2.0 * i as f32 + 0.5,
            2.0 * j as f32 + 0.5,
            2.0 * k as f32 + 0.5,
            1.0,
        ];
        let got = &texels[n as usize * 4..n as usize * 4 + 4];
        assert_eq!(got, want, "level 1 texel ({i}, {j}, {k})");
    }
}
