use crate::style::*;
use crate::theme::ThemePalette;
#[test]
fn typography_wraps_locally_and_restores_the_parent() {
    let button = || crate::widget::button::<u8, ()>("字体", 1, false);
    assert_eq!(button().height_for(300.), 32.);
    let scaled = button().style(Resources {
        text_scale: Some(2.),
        padding: Some([4.; 4]),
        ..Default::default()
    });
    assert_eq!(scaled.height_for(300.), 60.);
    assert_eq!(button().height_for(300.), 32.);
    let mut pal = crate::theme::standard(false, crate::rgb(0x886655));
    pal.high_contrast = true;
    let local = Resources {
        foreground: Some(crate::rgb(0x123456)),
        ..Default::default()
    };
    assert_eq!(local.resolve(pal).text_primary, pal.text_primary);
}

#[test]
fn local_states_inherit_unset_colors_and_respect_system_contrast() {
    let base = crate::theme::standard(false, crate::rgb(0x4466aa));
    let hovered = crate::rgb(0x225588);
    let focus = crate::rgb(0x884466);
    let window = Resources {
        states: ControlColors {
            hovered: Some(hovered),
            ..Default::default()
        },
        ..Default::default()
    }
    .resolve(base);
    let child = Resources {
        states: ControlColors {
            focus: Some(focus),
            ..Default::default()
        },
        ..Default::default()
    };
    let normal = child.resolve(window);
    assert_eq!((normal.control_hover, normal.focus_outer), (hovered, focus));
    assert_eq!(normal.control_fill, base.control_fill);
    let contrast = child.resolve(ThemePalette {
        high_contrast: true,
        ..base
    });
    assert_eq!(contrast.focus_outer, base.focus_outer);
    with_text_scale(1.5, || {
        let scoped = crate::widget::button::<u8, ()>("OK", 1, true).style(Resources {
            text_scale: Some(f32::NAN),
            ..Default::default()
        });
        assert_eq!(scoped.height_for(200.), 42.);
    });
    assert_eq!(text_scale(), 1.);
}

#[test]
fn tab_focus_uses_the_closest_scope_and_respects_high_contrast() {
    use crate::{prelude::*, rgb, testing::TestApp};
    use mica_core::prelude::*;

    const ROOT: u32 = 0x225588;
    const OUTER: u32 = 0x884466;
    const INNER: u32 = 0x338855;
    fn focus(color: u32) -> Resources {
        Resources {
            states: ControlColors {
                focus: Some(rgb(color)),
                ..Default::default()
            },
            ..Default::default()
        }
    }
    let mut app: TestApp<u8> = TestApp::new(200., 160., |_| {
        // Repeated actions still have distinct focus stops.
        let group = column()
            .gap(8.)
            .child(button("Outer").on_click(1).style(Resources::default()))
            .child(button("Inner").on_click(1).style(focus(INNER)))
            .into_element()
            .style(focus(OUTER));
        column()
            .gap(8.)
            .padding(8.)
            .child(group)
            .child(button("Outside").on_click(1))
            .into_element()
    });
    let mut palette = crate::theme::standard(false, rgb(0x005fb8));
    palette.focus_outer = rgb(ROOT);
    for high_contrast in [false, true] {
        palette.high_contrast = high_contrast;
        app.theme(palette, 96);
        for (i, color) in [OUTER, INNER, ROOT].into_iter().enumerate() {
            assert_eq!(app.tab(), app.node_at(i));
            app.redraw();
            let y = app.runtime().get(i).unwrap().area.top as i32;
            assert_eq!(
                app.pixel(100, y - 2),
                if high_contrast { ROOT } else { color }
            );
        }
    }
}
