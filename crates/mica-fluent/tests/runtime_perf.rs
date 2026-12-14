//! Repeatable CPU probes for the windowless runtime. Run in release mode.
//! Measurements are informational. Wall-clock thresholds are unsuitable for CI.
use mica_core::{WindowRuntime, draw::rect_f, prelude::*, testing::TestApp};
use mica_fluent::prelude::*;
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
    for count in [64u32, 1024, 4096] {
        let mut w = WindowRuntime::<u32>::default();
        w.motion.enabled = false;
        let r = rect_f(0., 0., 140., 32.);
        // Each item has a stable parent key and a child carrying a shared command.
        measure(&format!("{count} keyed rows"), 1, || {
            w.begin_pass(false);
            for i in 0..count {
                w.keyed(Key("row", i as u64), |w| {
                    w.register(r, 1, || unreachable!());
                });
            }
            w.end_pass();
        });
        let ids: Vec<_> = (0..count).map(|i| w.node_at(i as usize).unwrap()).collect();
        // The same reverse lookup is needed for each animated node's damage.
        measure(&format!("{count} node lookups"), 1, || {
            for &id in &ids {
                black_box(w.command(black_box(id)));
            }
        });
        let last = *ids.last().unwrap();
        assert!(w.focus_node(last));
        measure(&format!("Tab pair among {count} rows"), 32, || {
            w.advance(-1);
            w.advance(1);
        });
        assert_eq!(w.focused_node(), Some(last));
    }
    for (total, padding) in [(100u32, 0.), (1000, 0.), (1000, 1.)] {
        let mut app = TestApp::with_model(
            140.,
            320.,
            None,
            move |slot, env| {
                let count = slot.get_or_insert_with(|| env.runtime.signal(0u32));
                column::<u32, ()>()
                    .padding(padding)
                    .children((0..total).map(|i| {
                        let value = count.clone();
                        button(bind(Key("row", i.into()), move || {
                            if i == 0 {
                                value.get().to_string()
                            } else {
                                i.to_string()
                            }
                        }))
                        .on_click(i)
                    }))
                    .into_element()
            },
            |_, _| false,
        );
        measure("idle frame", 1000, || {
            black_box(app.refresh());
        });
        measure(&format!("one of {total}, padding {padding}"), 100, || {
            app.model.as_ref().unwrap().update(|n| *n += 1);
            black_box(app.refresh());
        });
        let stats = app.stats();
        assert_eq!(stats.projected, 1);
        assert_eq!((stats.built, stats.measured, stats.arranged), (0, 0, 0));
        assert!(stats.visited <= 3);
    }
}
