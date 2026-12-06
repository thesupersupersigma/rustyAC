// SPDX-License-Identifier: GPL-3.0-or-later

//! The graphics adapters wgpu finds here, with each one's features and limits, and whether it
//! has what kgl asks for (`kgl_wgpu::wanted_features`: BC textures, filterable and blendable
//! 32-bit floats, line polygons). For a tester's log and a new system's first look (Task P3e:
//! Metal on macOS).
//!
//! `cargo run --release -p rustyac-render --features backend-wgpu --example adapter_info [backends]`
//! (`backends`: wgpu's comma list, `metal`, `vulkan`, `dx12`, `gl`; all compiled in by default)

use wgpu::{Backends, Features};

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(v) = future.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}

fn main() {
    let backends = std::env::args().nth(1).map_or(Backends::all(), |list| Backends::from_comma_list(&list));
    let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
    d.backends = backends;
    let instance = wgpu::Instance::new(d);
    let adapters = block_on(instance.enumerate_adapters(backends));
    if adapters.is_empty() {
        println!("no adapter for {backends:?}");
    }
    let wanted = [
        ("TEXTURE_COMPRESSION_BC (AC's DDS textures)", Features::TEXTURE_COMPRESSION_BC),
        ("FLOAT32_FILTERABLE", Features::FLOAT32_FILTERABLE),
        ("FLOAT32_BLENDABLE", Features::FLOAT32_BLENDABLE),
        ("POLYGON_MODE_LINE", Features::POLYGON_MODE_LINE),
    ];
    for adapter in adapters {
        let info = adapter.get_info();
        println!("adapter: {} ({:?}, {:?}, vendor {:#x}, device {:#x}, driver {:?} {:?})", info.name, info.backend, info.device_type, info.vendor, info.device, info.driver, info.driver_info);
        let features = adapter.features();
        for (name, feature) in wanted {
            println!("  kgl wants {name}: {}", if features.contains(feature) { "yes" } else { "MISSING" });
        }
        println!("  features: {features:?}");
        println!("  limits: {:#?}", adapter.limits());
        println!("  downlevel: {:?}", adapter.get_downlevel_capabilities());
    }
}
