//! `renderer::adopt_device` natively: a host that draws the examples on a
//! device it already owns (a window toolkit's surface lives on that device)
//! parks it on its thread, and the examples' unchanged `Renderer::new()` draws
//! there. With nothing adopted, `Renderer::new()` makes its own device, as
//! before.
//!
//! Which device a renderer drew on is told by a limit: `wgpu::Device`'s `==`
//! compares ids, and two instances number their devices alike. The host asks
//! for its adapter's own `max_texture_dimension_2d`, above the WebGPU default
//! every device `Renderer::new` makes asks for.

use three_rs::{Renderer, RendererParameters};

/// Above `Limits::default()`'s 8192, and within every adapter this suite runs on.
const HOST_MAX_2D: u32 = 16384;

fn on_host(device: &wgpu::Device) -> bool {
    device.limits().max_texture_dimension_2d >= HOST_MAX_2D
}

fn host_device() -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: three_rs::BACKENDS,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.enumerate_adapters(three_rs::BACKENDS))
        .into_iter()
        .next()
        .expect("no wgpu adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("the host's device"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits {
            max_texture_dimension_2d: HOST_MAX_2D.max(adapter.limits().max_texture_dimension_2d),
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
fn renderer_new_draws_on_the_adopted_device_until_it_is_released() {
    let (adapter, device, queue) = host_device();
    three_rs::renderer::adopt_device(adapter, device.clone(), queue);

    let adopted = Renderer::new(RendererParameters::default()).unwrap();
    assert!(on_host(&device), "the host's device has its limit");
    assert!(
        on_host(adopted.device()),
        "Renderer::new made its own device while one was adopted"
    );
    let second = Renderer::new(RendererParameters::default()).unwrap();
    assert!(
        on_host(second.device()),
        "the adoption is left in place for every renderer an example makes"
    );

    // Another thread adopted nothing: it gets its own device.
    let elsewhere = std::thread::spawn(|| {
        let r = Renderer::new(RendererParameters::default()).unwrap();
        on_host(r.device())
    })
    .join()
    .unwrap();
    assert!(!elsewhere, "the adoption is per thread");

    three_rs::renderer::release_adopted_device();
    let own = Renderer::new(RendererParameters::default()).unwrap();
    assert!(
        !on_host(own.device()),
        "after release, Renderer::new makes its own device again"
    );
}
