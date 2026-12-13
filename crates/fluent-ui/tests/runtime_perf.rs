//! Repeatable CPU probes for the windowless runtime. Run in release mode.
//! Measurements are informational. Wall-clock thresholds are unsuitable for CI.
use fluent_ui::{
    WindowRuntime,
    draw::rect_f,
    reactive::Runtime,
    rendering::{Scene, View},
};
use std::{hint::black_box, time::Instant};

fn measure(name: &str, batch: usize, mut frame: impl FnMut()) {
    for _ in 0..16 {
        frame();
    }
    let mut us = [0.; 101];
    for elapsed in &mut us {
        let start = Instant::now();
        for _ in 0..batch {
            frame();
        }
        *elapsed = start.elapsed().as_secs_f64() * 1e6 / batch as f64;
    }
    us.sort_by(f64::total_cmp);
    println!(
        "{name:<32} median {:9.3} us    p95 {:9.3} us",
        us[50], us[95]
    );
}

#[test]
#[ignore = "local performance measurement"]
fn runtime_cost() {
    for count in [16u32, 64, 256, 1024] {
        for enabled in [false, true] {
            let mut w = WindowRuntime::<u32>::default();
            w.motion.enabled = enabled;
            measure(
                &format!("{count} toggles, motion {enabled}"),
                (1024 / count) as usize,
                || {
                    w.begin_pass(false);
                    w.motion.begin((), |_| false);
                    for i in 0..count {
                        let area = rect_f(0., i as f32 * 32., 140., 32.);
                        black_box(w.toggle_base(area, i, i % 2 == 0, || unreachable!()));
                    }
                    w.end_pass();
                },
            );
            assert_eq!(w.tree().nodes().len(), count as usize);
        }
    }
    let graph = Runtime::new();
    let value = graph.signal(0u32);
    let counter = value.clone();
    let mut scene = Scene::<u32>::new(
        &graph,
        View::text("").bind_text(move || counter.get().to_string()),
    );
    let r = rect_f(0., 0., 140., 32.);
    measure("cached Scene::prepare", 1000, || {
        black_box(scene.prepare(black_box(r)));
    });
    measure("one signal to text command", 100, || {
        value.update(|n| *n += 1);
        black_box(scene.prepare(r));
    });
    assert_eq!(scene.stats().layouts, 1);
}
