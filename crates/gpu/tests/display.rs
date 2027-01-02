//! Renders handed to the window as textures (`render_display` on an adopted device): the texture
//! holds exactly the pixels a readback render returns, the histogram matches, and what can't be a
//! texture (overlays, a window grown by spots) comes back as pixels. Own process: adopting a
//! device is once per process. Skips (passes with a note) without an adapter.

use std::sync::Arc;

use lightz_develop::{DevelopSettings, Spot};
use lightz_geom::Point;
use lightz_gpu::{Output, wgpu};
use lightz_pipeline::{Overlay, PixelWindow, Quality, RenderRequest, SourceInfo, StageCache};
use lightz_raster::Histogram;

/// A device made the way eframe makes the window's (adapter limits, the window's backends).
fn window_device() -> Option<(wgpu::Device, wgpu::Queue, wgpu::AdapterInfo)> {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = lightz_gpu::backend::window_backends();
    desc.backend_options = lightz_gpu::backend::backend_options();
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    let info = adapter.get_info();
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("test window"),
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .ok()?;
    Some((device, queue, info))
}

#[test]
fn display_renders_match_readback_renders() {
    // switched off for the process (`LIGHTZ_GPU=0`): there is no device to adopt
    if let Some(reason) = lightz_gpu::env_off_reason() {
        lightz_testkit::skip!(Gpu, "{reason}");
        return;
    }
    let Some((device, queue, info)) = window_device() else {
        lightz_testkit::skip!(Gpu, "no GPU adapter");
        return;
    };
    if info.device_type == wgpu::DeviceType::Cpu {
        lightz_testkit::skip!(Gpu, "software adapter");
        return;
    }
    lightz_gpu::adopt_window_device(device.clone(), queue.clone(), info, Default::default()).expect("adopted");
    assert!(lightz_gpu::on_window_device());
    let raw = SourceInfo { raw: true, ..Default::default() };
    let mut s = DevelopSettings::default();
    s.light.exposure = 0.5;
    s.light.highlights = -40.0;
    s.effects.clarity = 20.0;
    s.detail.nr_luminance = 20.0;
    s.grain.amount = 20.0;
    // Row padding, draft and full quality, and histogram subsampling over one megapixel.
    for (w, h, quality) in [(640, 427, Quality::Full), (1000, 667, Quality::Draft), (1280, 801, Quality::Full)] {
        let src = Arc::new(lightz_scenes::demo_library()[0].render(w, h));
        let req = RenderRequest { quality, ..RenderRequest::fit(w, h) };
        let stages = StageCache::default();
        let pixels = lightz_gpu::render(&src, &raw, &s, &req, Some(&stages)).expect("gpu render");
        match lightz_gpu::render_display(&src, &raw, &s, &req, Some(&stages)).expect("display render") {
            Output::Display { frame, histogram } => {
                assert_eq!((frame.width, frame.height), (pixels.image.width, pixels.image.height));
                let shown = lightz_gpu::read_texture(&device, &queue, &frame.texture, frame.width, frame.height).expect("readback");
                assert!(shown.data == pixels.image.data, "{w}×{h}: the texture holds the readback's pixels");
                assert_eq!(histogram, pixels.histogram);
                assert_eq!(histogram, Histogram::of_srgb8(&shown), "{w}×{h}: CPU histogram");
            }
            Output::Image(_) => panic!("{w}×{h}: expected a texture"),
        }
    }
    // overlays are drawn on the CPU, and a window that spots grew is cut there: pixels
    let src = Arc::new(lightz_scenes::demo_library()[0].render(3000, 2000));
    let req = RenderRequest { overlay: Overlay::Spots(50), ..RenderRequest::fit(800, 800) };
    assert!(matches!(lightz_gpu::render_display(&src, &raw, &s, &req, None), Some(Output::Image(_))), "overlay");
    s.spots = vec![Spot { points: vec![Point::new(0.5, 0.5)], size: 0.02, source_offset: Some(Point::new(0.15, 0.0)), ..Default::default() }];
    let req = RenderRequest { window: Some(PixelWindow { x: 1200, y: 800, w: 500, h: 400 }), ..RenderRequest::fit(3000, 2000) };
    match lightz_gpu::render_display(&src, &raw, &s, &req, None) {
        Some(Output::Image(r)) => assert_eq!((r.image.width, r.image.height), (500, 400)),
        _ => panic!("a grown window comes back as pixels"),
    }
}
