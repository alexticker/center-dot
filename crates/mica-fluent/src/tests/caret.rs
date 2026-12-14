use crate::{controls::text::TextControls, draw::*, rgb};
use windows::Win32::Foundation::RECT;
#[test]
fn directwrite_caret_and_click_map_are_independent_of_the_dirty_tile() {
    use crate::{
        WindowRuntime,
        text::{Composition, TextEdit},
    };
    let pal = crate::theme::standard(false, rgb(0x305cb0));
    let mut canvas = D2dCanvas::new().unwrap();
    let mut target = D2dCanvas::new().unwrap();
    assert!(target.ensure_size(320, 120));
    let mut input = WindowRuntime::<u8>::default();
    input.focus = Some(1);
    let full = RECT {
        left: 0,
        top: 0,
        right: 320,
        bottom: 120,
    };
    let tile = RECT {
        left: 36,
        top: 18,
        right: 210,
        bottom: 95,
    };
    let mut draw = |edit: &TextEdit, dirty| {
        input.begin_offscreen(true, 144, dirty);
        canvas.render_region(
            target.device_context(),
            (320, 120),
            144,
            Some(pal.window_bg),
            dirty,
            |rt, dw, _, width, height| {
                crate::Frame::new(
                    crate::Surface { rt, dw, pal: &pal },
                    &mut input,
                    width,
                    height,
                    1.5,
                )
                .show(
                    0.,
                    |_| false,
                    |_| {
                        crate::Element::control(
                            (),
                            |_, _| Default::default(),
                            move |_, ui, _| {
                                ui.viewport(13., -8., rect_f(10., 6., 194., 60.), |ui| {
                                    ui.text_box(rect_f(20., 24., 128., 32.), 1, "Name", edit);
                                });
                            },
                        )
                    },
                );
            },
        );
        input.text_caret().unwrap()
    };
    let mut edit = TextEdit::new("A中😀Z");
    let end = draw(&edit, full);
    assert_eq!(draw(&edit, tile), end);
    assert!(edit.place_caret(43., false));
    assert_eq!(edit.caret(), 0);
    let start = draw(&edit, tile);
    assert_eq!(start.left, 66);
    assert!(end.left > start.left);
    edit.composition(&Composition::Update {
        text: "zhong".into(),
        caret: 4,
    });
    assert!(draw(&edit, tile).left > start.left);
    assert_eq!(edit.text(), "A中😀Z");
    edit.composition(&Composition::Cancel);
    assert!(edit.place_caret(210., true));
    assert_eq!(edit.selected_text(), "A中😀Z");
    draw(&edit, tile);
}
