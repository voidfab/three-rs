//! A page built on a host's adopted device draws there, resizes, and presents
//! into the host's own target.

fn host_device() -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: three_rs::BACKENDS,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.enumerate_adapters(three_rs::BACKENDS))
        .into_iter()
        .next()
        .expect("no wgpu adapter");
    // What `Renderer::new` asks for where the adapter has it: SSGI renders
    // its GI into `rg11b10ufloat`.
    let required_features = adapter.features()
        & (wgpu::Features::FLOAT32_FILTERABLE | wgpu::Features::RG11B10UFLOAT_RENDERABLE);
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("the host's device"),
        required_features,
        // Above the default every device `Renderer::new` makes asks for: how
        // the test tells the host's device from one the page made
        // (`wgpu::Device`'s `==` compares ids, which two instances share).
        required_limits: wgpu::Limits {
            max_texture_dimension_2d: 16384,
            ..wgpu::Limits::default()
        },
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        trace: wgpu::Trace::Off,
    }))
    .expect("no wgpu device");
    (adapter, device, queue)
}

#[test]
fn a_page_draws_on_the_adopted_device_and_presents_into_the_hosts_target() {
    let (adapter, device, queue) = host_device();
    three_rs::renderer::adopt_device(adapter, device.clone(), queue);

    // SSGI reads no three.js asset, so it runs with no checkout named.
    assert_eq!(
        three_rs_pages::needs_assets("webgpu_postprocessing_ssgi"),
        Some(false)
    );
    let mut page = three_rs_pages::build("webgpu_postprocessing_ssgi").expect("a page");
    assert_eq!(page.name(), "webgpu_postprocessing_ssgi");
    assert_eq!(
        page.renderer().device().limits().max_texture_dimension_2d,
        16384,
        "the page made its own device"
    );

    page.resize(320.0, 200.0);
    page.animate();

    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("the host's drawable"),
        size: wgpu::Extent3d {
            width: 320,
            height: 200,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    assert!(
        page.renderer()
            .present(&view, wgpu::TextureFormat::Bgra8Unorm),
        "a page that drew a frame has a canvas to present"
    );

    let (width, height, pixels) = page.renderer().read_canvas_pixels().unwrap();
    assert_eq!((width, height), (320, 200), "the canvas follows resize()");
    let lit = pixels
        .chunks_exact(4)
        .filter(|p| p[0] > 8 || p[1] > 8 || p[2] > 8)
        .count();
    assert!(
        lit > 320 * 200 / 4,
        "the page drew a scene, not a clear ({lit} lit pixels)"
    );

    three_rs::renderer::release_adopted_device();
}
