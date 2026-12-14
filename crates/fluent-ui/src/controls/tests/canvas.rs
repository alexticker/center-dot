//! Paint real controls into an in-memory 32-bit DIB without creating an HWND.
use crate::{Input, Ui, draw::D2dCanvas, rgb, theme::ThemePalette};
use windows::Win32::{Foundation::RECT, Graphics::Gdi::GetPixel};

const SIZE: (i32, i32) = (800, 640);

pub(crate) struct Frame(D2dCanvas);

impl Frame {
    /// Sample an opaque pixel as 0xRRGGBB. GDI returns 0x00BBGGRR.
    pub(crate) fn pixel(&self, x: i32, y: i32) -> u32 {
        let color = unsafe { GetPixel(self.0.test_dc(), x, y) }.0;
        assert_ne!(color, u32::MAX, "invalid pixel at ({x}, {y})");
        color.swap_bytes() >> 8
    }
}

pub(crate) fn paint<A: Copy + PartialEq, P: Copy + PartialEq>(
    input: &mut Input<A, P>,
    draw: impl FnOnce(&mut Ui<'_, A, P>),
) -> Frame {
    paint_with(input, &ThemePalette::standard(false, rgb(0x005fb8)), draw)
}

pub(crate) fn paint_with<A: Copy + PartialEq, P: Copy + PartialEq>(
    input: &mut Input<A, P>,
    pal: &ThemePalette,
    draw: impl FnOnce(&mut Ui<'_, A, P>),
) -> Frame {
    let mut canvas = D2dCanvas::new().unwrap();
    let mut target = D2dCanvas::new().unwrap();
    assert!(target.ensure_size(SIZE.0, SIZE.1));
    let rect = RECT {
        left: 0,
        top: 0,
        right: SIZE.0,
        bottom: SIZE.1,
    };
    input.begin_offscreen(true, 96, rect);
    assert!(canvas.render_region(
        target.test_dc(),
        SIZE,
        96,
        Some(pal.window_bg),
        rect,
        |rt, dw, _, width, height| {
            let mut ui = Ui {
                rt,
                dw,
                pal,
                input,
                width,
                height,
                scale: 1.,
                left: 0.,
                padding: 0.,
            };
            draw(&mut ui);
            ui.finish(|_| false);
        }
    ));
    Frame(target)
}
