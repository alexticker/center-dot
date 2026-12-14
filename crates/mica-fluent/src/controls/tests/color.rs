use super::*;
use crate::picker::{Channel, ColorPicker, PickerActions, PickerColor, Spectrum};
use crate::{
    controls::color::picker::ColorPickerControls, controls::color::picker::PickerControls,
};
use Channel::*;

#[derive(Debug, PartialEq, Copy, Clone)]
enum Action {
    Plane,
    Hex,
    Mode(bool),
    Set(Channel),
    Swatch(u32),
}

#[test]
fn rgb_hsv_switch_replaces_only_the_model_channels_and_keeps_alpha_focus() {
    let mut input = WindowRuntime::<Action>::default();
    let mut spectrum = Spectrum::default();
    let mut draw = |input: &mut WindowRuntime<Action>, color: PickerColor, hsv| {
        paint(input, |ui| {
            ui.color_picker(
                0.,
                ColorPicker {
                    color,
                    hsv,
                    spectrum: &mut spectrum,
                    labels: Default::default(),
                    swatches: &[0xff0000, 0x00ff00, 0x0000ff],
                    actions: PickerActions {
                        spectrum: Action::Plane,
                        hex: Action::Hex,
                        mode: Action::Mode,
                        channel: Action::Set,
                        swatch: Action::Swatch,
                    },
                },
            );
        })
    };
    let mut color = PickerColor::from_argb(0x8000ff00);
    let green = draw(&mut input, color, false);
    let nodes = semantics(&input);
    assert_eq!(node(&nodes, "#8000FF00").kind(), &Kind::Button);
    assert_eq!(node(&nodes, "Green").kind(), &Kind::Slider(0, 255, 255));
    assert_eq!(node(&nodes, "Color #00FF00").kind(), &Kind::Choice(true));
    input.focus_action(Action::Set(Green));
    let old_rgb = input.focused_node().unwrap();
    assert_eq!(
        input.navigate(39, false),
        Navigation::Set(Action::Set(Green), 255)
    );
    input.focus_action(Action::Set(Alpha));
    let alpha = input.focused_node().unwrap();
    draw(&mut input, color, true);
    assert_eq!(input.focused_node(), Some(alpha));
    assert!(!input.focus_node(old_rgb));
    assert_eq!(
        input.navigate(37, false),
        Navigation::Set(Action::Set(Alpha), 127)
    );
    let nodes = semantics(&input);
    for (name, max, value) in [
        ("Hue", 359, 120),
        ("Saturation", 100, 100),
        ("Value", 100, 100),
        ("Alpha", 255, 128),
    ] {
        assert_eq!(node(&nodes, name).kind(), &Kind::Slider(0, max, value));
    }
    assert!(nodes.iter().all(|n| n.name() != "Green"));
    input.focus_action(Action::Swatch(0xff0000));
    assert_eq!(
        input.navigate(37, false),
        Navigation::Select(Action::Swatch(0x0000ff))
    );
    color.set_channel(Hue, 240);
    let blue = draw(&mut input, color, true);
    assert_ne!(green.pixel(550, 60), blue.pixel(550, 60));
    let nodes = semantics(&input);
    assert_eq!(node(&nodes, "#800000FF").kind(), &Kind::Button);
    assert!(node(&nodes, "Color #0000FF").focused());
    assert_eq!(node(&nodes, "Color #0000FF").kind(), &Kind::Choice(true));
}

#[test]
fn dragging_beyond_the_translated_spectrum_clamps_without_losing_alpha_or_hue() {
    let mut input = WindowRuntime::<usize>::default();
    let mut color = PickerColor::from_argb(0x440000ff);
    let mut spectrum = Spectrum::default();
    paint(&mut input, |ui| {
        ui.viewport(24., 80., rect_f(24., 80., 200., 100.), |ui| {
            ui.color_spectrum(rect_f(0., 0., 200., 100.), 1, "Color", color, &mut spectrum);
        });
    });
    for (phase, point, x, y) in [
        (Phase::Down, (124., 130.), 0.5, 0.5),
        (Phase::Move, (-10., 400.), 0., 1.),
        (Phase::Up, (400., 0.), 1., 0.),
    ] {
        let event = input.pointer(phase, point, None, |_| false);
        assert_eq!(event, Pointer::Point(1, x, y));
        color.spectrum(x, y);
        assert_eq!(color.channel(Hue), 240);
        assert_eq!(color.channel(Alpha), 68);
    }
    assert!(!input.captured());
    assert_eq!(color.argb(), 0x440000ff);
}

#[test]
fn alpha_preview_preserves_checkerboard_and_rgb_channels_do_not_leak() {
    let mut input = WindowRuntime::<usize>::default();
    let mut color = PickerColor::from_argb(0x00112233);
    for (ch, value, expected) in [
        (Red, 0xaa, 0xaa2233),
        (Green, -20, 0xaa0033),
        (Blue, 999, 0xaa00ff),
    ] {
        color.set_channel(ch, value);
        assert_eq!(color.argb(), expected);
    }
    let frame = paint(&mut input, |ui| {
        ui.color_preview(rect_f(0., 0., 60., 40.), color);
        color.set_channel(Alpha, 255);
        ui.color_preview(rect_f(80., 0., 60., 40.), color);
        crate::widget::color_button("Border", color.argb() & 0xffffff, 1)
            .present(ui, rect_f(0., 48., ui.width, ROW));
    });
    assert_eq!(frame.pixel(5, 5), 0xffffff);
    assert_eq!(frame.pixel(15, 5), 0xd0d0d0);
    assert_eq!(frame.pixel(85, 5), 0xaa00ff);
    assert_eq!(frame.pixel(95, 5), 0xaa00ff);
    assert_eq!(frame.pixel(764, 76), 0xaa00ff);
    assert_eq!(click(&mut input, 690., 76.), Pointer::Activate(1));
    assert_eq!(
        node(&semantics(&input), "Border #AA00FF").kind(),
        &Kind::Button
    );
}
