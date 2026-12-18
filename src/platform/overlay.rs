//! Layered window presentation for the screen marker.
use super::Screen;
use center_dot::{config::Config, mark::Bitmap};
use windows::Win32::{
    Foundation::{COLORREF, HWND, POINT, SIZE},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};
use windows_core::Result;

pub fn reposition(hwnd: HWND, screen: &Screen, b: &Bitmap, cfg: &Config) -> Result<()> {
    let pos = screen.origin(b, cfg);
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            pos.x,
            pos.y,
            b.width,
            b.height,
            SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW,
        )?;
    }
    Ok(())
}

pub fn update_with_bitmap(
    hwnd: HWND,
    screen: &Screen,
    cfg: &Config,
    visible: bool,
    pre_rendered: Option<&Bitmap>,
) -> Result<()> {
    if !visible {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        return Ok(());
    }
    let owned;
    let b = match pre_rendered {
        Some(bmp) => bmp,
        None => {
            owned = screen.bitmap(cfg);
            &owned
        }
    };
    let pos = screen.origin(b, cfg);
    let size = SIZE {
        cx: b.width,
        cy: b.height,
    };
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: b.width,
            biHeight: -b.height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    unsafe {
        let bitmap = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
        std::ptr::copy_nonoverlapping(b.pixels.as_ptr(), bits.cast(), b.pixels.len());
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, bitmap.into());
        let result = UpdateLayeredWindow(
            hwnd,
            None,
            Some(&pos),
            Some(&size),
            Some(dc),
            Some(&POINT::default()),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        result?;
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            pos.x,
            pos.y,
            size.cx,
            size.cy,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )?;
    }
    Ok(())
}
