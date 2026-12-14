//! Review of PR #4992: a test that needs a device takes the render device (`shared_device`) and
//! creates one of its own only when no render device can exist in the process (a second Vulkan
//! instance races the render device: Vulkan-Loader#1863). Another test turning GPU rendering off,
//! or the window's device being adopted, must not make `shared_device` say there is none while a
//! render could still create it. One test in its own process: the switches are process-wide.

use std::time::Duration;

#[test]
fn the_shared_device_is_settled_while_gpu_rendering_is_off_or_the_window_device_pending() {
    lightz_gpu::set_window_device_pending(true);
    lightz_gpu::set_enabled(false);
    let t0 = std::time::Instant::now();
    let adoption = std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(200));
        // (the adoption couldn't start)
        lightz_gpu::set_window_device_pending(false);
    });
    let shared = lightz_gpu::shared_device();
    let waited = t0.elapsed();
    adoption.join().unwrap();
    if lightz_gpu::env_off_reason().is_none() {
        assert!(waited >= Duration::from_millis(200), "waited for the window's device ({waited:?})");
    }
    // created, or failed for good, or switched off by the environment: no render device can appear later
    assert!(lightz_gpu::ready(), "the render device is settled");
    lightz_gpu::set_enabled(true);
    assert_eq!(shared.is_some(), lightz_gpu::available(), "the device renders use");
    if shared.is_none() {
        lightz_testkit::skip!(Gpu, "no GPU device: {:?}", lightz_gpu::unavailable_reason());
    }
}
