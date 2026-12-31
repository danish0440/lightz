//! Device-memory bookkeeping: a view's stages are counted, released buffers are pooled within
//! the pool limit, and trimming frees them. Skips when no GPU adapter exists.

use std::sync::Arc;

use lightz_develop::DevelopSettings;
use lightz_pipeline::{RenderRequest, SourceInfo, StageCache};

#[test]
fn stages_are_counted_and_the_pool_is_bounded_and_trimmed() {
    if !lightz_gpu::available() {
        lightz_testkit::skip!(Gpu, "no GPU adapter");
        return;
    }
    let limit = 64u64 << 20;
    lightz_gpu::set_pool_limit(limit);
    let info = SourceInfo { raw: true, ..Default::default() };
    let mut s = DevelopSettings::default();
    s.effects.clarity = 30.0;
    let stages = StageCache::default();
    // the photo on screen: the stages hold no source, so they count only while their photo lives
    let mut shown = None;
    // photos of slightly different sizes, like stepping through a library
    for (i, (w, h)) in [(1200usize, 800usize), (1190, 810), (1210, 790), (800, 1200)].into_iter().enumerate() {
        let src = Arc::new(lightz_scenes::demo_library()[i].render(w, h));
        let r = lightz_gpu::render(&src, &info, &s, &RenderRequest::fit(w, h), Some(&stages)).expect("gpu render");
        assert_eq!((r.image.width, r.image.height), (w, h));
        let m = lightz_gpu::memory();
        assert!(m.pooled <= limit, "pool {} over its limit", m.pooled);
        assert_eq!(m.retired, 0, "a finished render leaves nothing retired");
        shown = Some(src);
    }
    let held = lightz_gpu::stage_bytes(&stages);
    assert!(held >= 1200 * 800 * 3 * 4, "the view's stages hold at least its resampled source: {held}");
    drop(shown);
    let before = lightz_gpu::memory().allocated;
    stages.clear();
    let m = lightz_gpu::memory();
    assert_eq!(lightz_gpu::stage_bytes(&stages), 0);
    assert!(m.pooled <= limit && m.allocated <= before);
    lightz_gpu::trim_pool(0);
    let m = lightz_gpu::memory();
    assert_eq!(m.pooled, 0);
    assert!(m.allocated < before, "trimming frees the pooled buffers: {} → {}", before, m.allocated);

    // A long export under a small binding limit should reuse the same band
    // buffers. A generous pool makes fresh allocations visible after readback.
    let src = Arc::new(lightz_scenes::demo_library()[0].render(1537, 1025));
    lightz_gpu::inject_fault(lightz_gpu::Fault::Limit(1 << 20));
    lightz_gpu::try_render(&src, &info, &s, &RenderRequest::fit(1537, 1025), None).expect("banded render");
    let used = lightz_gpu::memory();
    eprintln!("banded memory {used:?}");
    assert!(used.pooled <= 8 << 20, "band buffers accumulated: {used:?}");
}
