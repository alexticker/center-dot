use super::*;
use crate::{
    controls::buttons::ButtonsControls, controls::feedback::FeedbackControls,
    controls::feedback::progress::ProgressControls,
};
use crate::{
    feedback::{Badge, InfoBar, Progress, Severity},
    rgb,
    tooltip::ToolTip,
};
use std::time::{Duration, Instant};

#[test]
fn badges_and_notices_are_read_only_but_dismiss_has_its_own_hit_and_focus() {
    let mut input = WindowRuntime::<usize>::default();
    let mut pal = crate::theme::standard(false, rgb(0x123456));
    pal.info_bg = rgb(0xaabbcc);
    pal.success_bg = rgb(0x228844);
    pal.caution_bg = rgb(0xffcc00);
    pal.critical_bg = rgb(0xff3333);
    let frame = paint_with(&mut input, &pal, |ui| {
        for (i, severity) in [
            Severity::Info,
            Severity::Success,
            Severity::Caution,
            Severity::Error,
        ]
        .into_iter()
        .enumerate()
        {
            let area = rect_f(16., i as f32 * 80., 410., if i == 3 { 72. } else { 48. });
            ui.info_bar(
                area,
                InfoBar {
                    id: i,
                    severity,
                    title: ["", "Done", "Warning", "Failed"][i],
                    message: ["Information", "", "Review", "Try again"][i],
                    dismiss: (i == 3).then_some((20, "Dismiss error")),
                },
            );
        }
        ui.info_badge((30., 360.), "Pending", 5, Badge::Dot);
        ui.info_badge((80., 360.), "Alert", 6, Badge::Icon("!"));
        ui.info_badge((130., 360.), "Unread", 7, Badge::Count(102));
    });
    assert_eq!(
        [16, 96, 176, 256].map(|y| frame.pixel(330, y)),
        [0xaabbcc, 0x228844, 0xffcc00, 0xff3333]
    );
    assert_eq!(frame.pixel(30, 360), 0x123456);
    let nodes = semantics(&input);
    for label in [
        "Information",
        "Done",
        "Warning  Review",
        "Failed  Try again",
        "Pending",
        "Alert",
        "Unread 102",
    ] {
        assert_eq!(node(&nodes, label).kind(), &Kind::Label);
    }
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(20)));
    assert_eq!(input.navigate(9, true), Navigation::Focus(Some(20)));
    assert_eq!(click(&mut input, 130., 360.), Pointer::Idle);
    assert_eq!(click(&mut input, 100., 263.), Pointer::Idle);
    assert_eq!(click(&mut input, 402., 263.), Pointer::Activate(20));
}

#[test]
fn reduced_motion_keeps_busy_progress_static_and_exposes_no_false_percent() {
    let mut input = WindowRuntime::<usize>::default();
    input.motion.enabled = false;
    let pal = crate::theme::standard(false, rgb(0x306090));
    let frame = paint_with(&mut input, &pal, |ui| {
        let busy = Progress::Busy(Instant::now());
        ui.progress_bar(rect_f(0., 0., 200., 20.), "Loading", 1, busy);
        ui.progress_ring(rect_f(0., 30., 40., 40.), "Waiting", 2, busy);
        ui.progress_bar(rect_f(0., 80., 200., 20.), "Read", 3, Progress::Percent(25));
        for (i, p) in [0, 25, 75, 255].into_iter().enumerate() {
            ui.progress_ring(
                rect_f(50. * i as f32, 120., 40., 40.),
                "Ring",
                4 + i,
                Progress::Percent(p),
            );
        }
    });
    let accent = 0x306090;
    assert_eq!(frame.pixel(100, 10), accent);
    assert_ne!(frame.pixel(18, 10), accent);
    assert_eq!(frame.pixel(24, 90), accent);
    assert_ne!(frame.pixel(70, 90), accent);
    assert_ne!(frame.pixel(20, 122), accent);
    assert_eq!(frame.pixel(70, 122), accent);
    assert_ne!(frame.pixel(70, 157), accent);
    assert_eq!(frame.pixel(120, 157), accent);
    assert_eq!(frame.pixel(170, 157), accent);
    assert!(!input.motion.active);
    assert_eq!(input.navigate(9, false), Navigation::Focus(None));
    let nodes = semantics(&input);
    assert_eq!(node(&nodes, "Waiting").kind(), &Kind::Indeterminate);
    assert_eq!(node(&nodes, "Loading").kind(), &Kind::Indeterminate);
    assert_eq!(node(&nodes, "Read").kind(), &Kind::Progress(0, 100, 25));
    assert_eq!(nodes.last().unwrap().kind(), &Kind::Progress(0, 100, 100));
}

#[test]
fn tooltip_paint_follows_clipped_keyboard_target_and_escape_until_next_hover() {
    let mut input = WindowRuntime::<usize>::default();
    let mut tip = ToolTip::with_painter(crate::tooltip::painter());
    tip.set_locale("zh-CN");
    let draw = |input: &mut WindowRuntime<usize>, tip: &mut ToolTip<usize>, dy| {
        paint(input, |ui| {
            ui.viewport(10., dy, rect_f(10., 100., 240., 140.), |ui| {
                ui.button(rect_f(0., 0., 100., 32.), "Open", 1, false);
            });
            assert_eq!(tip.paint(ui, |_| false, |_| Some("打开文件")), None);
        });
    };
    input.focus_action(1);
    draw(&mut input, &mut tip, 120.);
    assert!(tip.visible());
    let focus = input.focused_node();
    draw(&mut input, &mut tip, 40.);
    assert!(!tip.visible());
    draw(&mut input, &mut tip, 120.);
    assert!(tip.visible());
    assert!(tip.dismiss());
    draw(&mut input, &mut tip, 120.);
    assert!(!tip.visible());
    tip.delay = Duration::ZERO;
    input.pointer(Phase::Move, (30., 130.), None, |_| false);
    draw(&mut input, &mut tip, 120.);
    assert!(tip.visible());
    assert_eq!(input.focused_node(), focus);
    assert_eq!(input.cursor(), 1);
    input.mouse_leave();
    draw(&mut input, &mut tip, 120.);
    assert!(!tip.visible());
}
