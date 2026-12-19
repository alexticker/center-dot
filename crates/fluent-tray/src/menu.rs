//! Reusable WinUI 3 Acrylic `ContextMenu` (`MenuFlyout_themeresources.xaml`).

use crate::{
    MenuItem, Theme,
    hooks::{ActiveHooks, WM_MENU_ACCEPT, WM_MENU_DISMISS, WM_MENU_NAV, set_selection},
};
use std::{cell::RefCell, sync::Arc, time::Instant};
use windows::Win32::{
    Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Direct2D::{
            Common::{D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT},
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_CLIP,
            D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
            D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES,
            D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
            D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1DCRenderTarget,
            ID2D1Factory,
        },
        DirectWrite::{
            DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
            DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
        },
        Dwm::{
            DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE, DWMWA_BORDER_COLOR,
            DWMWA_CAPTION_COLOR, DWMWA_COLOR_NONE, DWMWA_SYSTEMBACKDROP_TYPE,
            DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
            DWMWINDOWATTRIBUTE, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
        },
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleDC,
            CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint, GetMonitorInfoW,
            HBITMAP, HBRUSH, HDC, HGDIOBJ, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
            MonitorFromPoint, PAINTSTRUCT, SRCCOPY, SelectObject,
        },
    },
    System::{
        LibraryLoader::GetModuleHandleW,
        Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
    },
    UI::{
        Controls::{MARGINS, WM_MOUSELEAVE},
        HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI},
        Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN},
        WindowsAndMessaging::*,
    },
};
use windows_core::{BOOL, PCWSTR, Result, w};

const ANIM_TIMER: usize = 1;
const PAD: f32 = 4.0;
const ITEM_H: f32 = 32.0;
const ITEM_GAP: f32 = 4.0;
const SEP_H: f32 = 9.0;
const MIN_W: f32 = 180.0;
const MAX_W: f32 = 360.0;
const OPEN_SECS: f32 = 0.16;

struct RowLayout {
    top: f32,
    entry_idx: usize,
    enabled: bool,
}

struct MenuState {
    hwnd: HWND,
    _factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    rt: ID2D1DCRenderTarget,
    fmt_body: IDWriteTextFormat,
    fmt_accel: IDWriteTextFormat,
    fmt_icon: IDWriteTextFormat,
    mem_dc: HDC,
    bitmap: Option<(HBITMAP, HGDIOBJ, i32, i32)>,
    dark: bool,
    dip_w: f32,
    items: Vec<MenuItem>,
    rows: Vec<RowLayout>,
    alphas: Vec<f32>,
    has_icons: bool,
    hover: Option<usize>,
    pressed: Option<usize>,
    tracking: bool,
    visible: bool,
    hooks: Option<ActiveHooks>,
    anim_open: bool,
    anim_start: Instant,
    last_tick: Instant,
    anim_x: i32,
    from_y: f32,
    to_y: f32,
    on_select: Arc<dyn Fn(&str)>,
}

thread_local! {
    static MENU: RefCell<Option<MenuState>> = const { RefCell::new(None) };
}

/// Standalone WinUI 3 Acrylic context menu bound to the calling Win32 thread.
pub struct ContextMenu;

impl ContextMenu {
    /// Initializes the thread-local popup menu owned by `owner`.
    pub fn init(owner: Option<HWND>, on_select: impl Fn(&str) + 'static) -> Result<Self> {
        let instance: HINSTANCE = unsafe { GetModuleHandleW(None)? }.into();
        let class = w!("FluentTray.MenuFlyout");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(menu_proc),
            hInstance: instance,
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
            hbrBackground: HBRUSH::default(),
            lpszClassName: class,
            ..Default::default()
        };
        unsafe { RegisterClassExW(&wc) };

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE,
                class,
                w!("FluentTrayMenu"),
                WS_POPUP,
                0,
                0,
                200,
                100,
                owner,
                None,
                Some(instance),
                None,
            )?
        };
        match create_state(hwnd, Arc::new(on_select)) {
            Ok(state) => {
                apply_dwm(hwnd, state.dark);
                unsafe {
                    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
                }
                MENU.with(|slot| *slot.borrow_mut() = Some(state));
                Ok(Self)
            }
            Err(err) => {
                let _ = unsafe { DestroyWindow(hwnd) };
                Err(err)
            }
        }
    }

    /// Shows `items` anchored at the upper-right of `cursor` (flipping automatically at edges).
    pub fn show_at(&self, cursor: POINT, items: &[MenuItem], theme: Theme) {
        if items.is_empty() {
            return;
        }
        let plan = MENU.with(|slot| {
            let mut g = slot.borrow_mut();
            let m = g.as_mut()?;

            let dark = match theme {
                Theme::Dark => true,
                Theme::Light => false,
                Theme::System => system_dark(),
            };
            let theme_changed = std::mem::replace(&mut m.dark, dark) != dark;
            let (rows, dip_h, has_icons) = layout_items(items);
            let dip_w = measure_menu_width(&m.dwrite, &m.fmt_body, &m.fmt_accel, items, has_icons);

            m.dip_w = dip_w;
            m.items = items.to_vec();
            m.has_icons = has_icons;
            m.alphas = vec![0.0; rows.len()];
            m.rows = rows;
            m.hover = None;
            m.pressed = None;
            m.tracking = false;
            set_selection(false);

            let hmon = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) };
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let mon = if unsafe { GetMonitorInfoW(hmon, &mut mi) }.as_bool() {
                (
                    mi.rcMonitor.left,
                    mi.rcMonitor.top,
                    mi.rcMonitor.right,
                    mi.rcMonitor.bottom,
                )
            } else {
                (0, 0, 1920, 1080)
            };
            let (mut dx, mut dy) = (96u32, 96u32);
            let scale = if unsafe { GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) }
                .is_ok()
                && dx >= 96
            {
                dx as f32 / 96.0
            } else {
                1.0
            };
            let (pw, ph) = (
                (dip_w * scale).round() as i32,
                (dip_h * scale).round() as i32,
            );
            let (x, y, up) = place_menu_px(
                (cursor.x, cursor.y),
                (pw, ph),
                mon,
                (4.0 * scale).round() as i32,
            );
            let from_y = y as f32 + (12.0 * scale) * if up { 1.0 } else { -1.0 };

            m.visible = true;
            m.anim_open = true;
            m.anim_start = Instant::now();
            m.last_tick = Instant::now();
            m.anim_x = x;
            m.from_y = from_y;
            m.to_y = y as f32;
            Some((
                m.hwnd,
                dark,
                theme_changed,
                x,
                from_y.round() as i32,
                pw,
                ph,
                m.hooks.take(),
            ))
        });

        if let Some((hwnd, dark, theme_changed, x, sy, pw, ph, old_hooks)) = plan {
            if let Some(old) = old_hooks {
                old.uninstall();
            }
            if theme_changed {
                apply_dwm(hwnd, dark);
            }
            unsafe {
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 1, LWA_ALPHA);
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    x,
                    sy,
                    pw,
                    ph,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE,
                );
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                let _ = InvalidateRect(Some(hwnd), None, false);
                SetTimer(Some(hwnd), ANIM_TIMER, 10, None);
            }
            let hooks = ActiveHooks::install(hwnd);
            MENU.with(|slot| {
                if let Some(m) = slot.borrow_mut().as_mut().filter(|m| m.visible) {
                    m.hooks = Some(hooks);
                } else {
                    hooks.uninstall();
                }
            });
        }
    }

    pub fn hide(&self) {
        hide_with_select(None);
    }
}

impl Drop for ContextMenu {
    fn drop(&mut self) {
        if let Some(mut m) = MENU.with(|s| s.borrow_mut().take()) {
            if let Some(h) = m.hooks.take() {
                h.uninstall();
            }
            m.release_bitmap();
            unsafe {
                let _ = KillTimer(Some(m.hwnd), ANIM_TIMER);
                let _ = DestroyWindow(m.hwnd);
            }
        }
    }
}

fn create_state(hwnd: HWND, on_select: Arc<dyn Fn(&str)>) -> Result<MenuState> {
    let factory: ID2D1Factory =
        unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
    let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
    let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
        r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        usage: D2D1_RENDER_TARGET_USAGE_NONE,
        minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
    };
    let rt = unsafe { factory.CreateDCRenderTarget(&rt_props)? };
    unsafe {
        rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
    }
    Ok(MenuState {
        hwnd,
        _factory: factory,
        fmt_body: make_fmt(
            &dwrite,
            w!("Segoe UI Variable Text"),
            14.0,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?,
        fmt_accel: make_fmt(
            &dwrite,
            w!("Segoe UI Variable Text"),
            12.0,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        )?,
        fmt_icon: make_fmt(
            &dwrite,
            w!("Segoe Fluent Icons"),
            15.0,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?,
        dwrite,
        rt,
        mem_dc: unsafe { CreateCompatibleDC(None) },
        bitmap: None,
        dark: system_dark(),
        dip_w: MIN_W,
        items: Vec::new(),
        rows: Vec::new(),
        alphas: Vec::new(),
        has_icons: false,
        hover: None,
        pressed: None,
        tracking: false,
        visible: false,
        hooks: None,
        anim_open: false,
        anim_start: Instant::now(),
        last_tick: Instant::now(),
        anim_x: 0,
        from_y: 0.0,
        to_y: 0.0,
        on_select,
    })
}

impl MenuState {
    fn release_bitmap(&mut self) {
        if let Some((bm, old, _, _)) = self.bitmap.take() {
            unsafe {
                SelectObject(self.mem_dc, old);
                let _ = DeleteObject(bm.into());
            }
        }
    }

    fn paint(&mut self) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = unsafe { BeginPaint(self.hwnd, &mut ps) };
        let mut rc = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd, &mut rc) };
        let (pw, ph) = ((rc.right - rc.left).max(1), (rc.bottom - rc.top).max(1));
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as f32;
        let (w, h) = (pw as f32 / (dpi / 96.0), ph as f32 / (dpi / 96.0));

        if !matches!(self.bitmap, Some((_, _, bw, bh)) if bw == pw && bh == ph) {
            self.release_bitmap();
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: pw,
                    biHeight: -ph,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            if let Ok(bm) = unsafe {
                CreateDIBSection(Some(self.mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            } {
                let old = unsafe { SelectObject(self.mem_dc, bm.into()) };
                self.bitmap = Some((bm, old, pw, ph));
            }
        }

        let (wash, sep, hov_c, prs_c, fg_p, fg_s, fg_d) = if self.dark {
            (
                rgba(44, 44, 44, 0.50),
                rgba(255, 255, 255, 0.084),
                rgba(255, 255, 255, 0.061),
                rgba(255, 255, 255, 0.042),
                rgba(255, 255, 255, 1.0),
                rgba(255, 255, 255, 0.786),
                rgba(255, 255, 255, 0.363),
            )
        } else {
            (
                rgba(252, 252, 252, 0.68),
                rgba(0, 0, 0, 0.058),
                rgba(0, 0, 0, 0.037),
                rgba(0, 0, 0, 0.024),
                rgba(0, 0, 0, 0.896),
                rgba(0, 0, 0, 0.606),
                rgba(0, 0, 0, 0.361),
            )
        };

        let bind_rc = RECT {
            left: 0,
            top: 0,
            right: pw,
            bottom: ph,
        };
        unsafe {
            self.rt.SetDpi(dpi, dpi);
            if self.bitmap.is_some() && self.rt.BindDC(self.mem_dc, &bind_rc).is_ok() {
                self.rt.BeginDraw();
                self.rt.Clear(Some(&rgba(0, 0, 0, 0.0)));
                fill_rect(&self.rt, rect_f(0.0, 0.0, w, h), wash);

                let mut y = PAD;
                let mut row_i = 0usize;
                for (idx, item) in self.items.iter().enumerate() {
                    match item {
                        MenuItem::Separator => {
                            fill_rect(&self.rt, rect_f(0.0, y + 4.0, w, 1.0), sep);
                            y += SEP_H;
                        }
                        MenuItem::Action {
                            label,
                            icon,
                            shortcut,
                            enabled,
                            ..
                        } => {
                            let ir = rect_f(PAD, y, w - PAD * 2.0, ITEM_H);
                            let pressed = *enabled && self.pressed == Some(row_i);
                            if pressed {
                                fill_rr(&self.rt, ir, 4.0, prs_c);
                            } else if *enabled
                                && self.alphas.get(row_i).copied().unwrap_or(0.0) > 0.01
                            {
                                fill_rr(
                                    &self.rt,
                                    ir,
                                    4.0,
                                    D2D1_COLOR_F {
                                        a: hov_c.a * self.alphas[row_i],
                                        ..hov_c
                                    },
                                );
                            }
                            let fg = if !enabled {
                                fg_d
                            } else if pressed {
                                fg_s
                            } else {
                                fg_p
                            };
                            let text_x = if self.has_icons {
                                ir.left + 39.0
                            } else {
                                ir.left + 12.0
                            };
                            if let Some(glyph) = icon {
                                draw_str(
                                    &self.rt,
                                    &self.fmt_icon,
                                    glyph,
                                    rect_f(ir.left + 10.0, y, 20.0, ITEM_H),
                                    fg,
                                    false,
                                );
                            }
                            let sc_w = shortcut.as_deref().map_or(0.0, |s| {
                                measure_text(&self.dwrite, &self.fmt_accel, s) + 20.0
                            });
                            draw_str(
                                &self.rt,
                                &self.fmt_body,
                                label,
                                rect_f(
                                    text_x,
                                    y,
                                    (ir.right - 12.0 - sc_w - text_x).max(32.0),
                                    ITEM_H,
                                ),
                                fg,
                                true,
                            );
                            if let Some(sc) = shortcut {
                                draw_str(
                                    &self.rt,
                                    &self.fmt_accel,
                                    sc,
                                    rect_f(ir.right - 12.0 - sc_w, y, sc_w, ITEM_H),
                                    if *enabled { fg_s } else { fg_d },
                                    true,
                                );
                            }
                            row_i += 1;
                            y += ITEM_H;
                            if matches!(self.items.get(idx + 1), Some(MenuItem::Action { .. })) {
                                y += ITEM_GAP;
                            }
                        }
                    }
                }
                if self.rt.EndDraw(None, None).is_ok() {
                    let _ = BitBlt(hdc, 0, 0, pw, ph, Some(self.mem_dc), 0, 0, SRCCOPY);
                }
            }
            let _ = EndPaint(self.hwnd, &ps);
        }
    }
}

impl Drop for MenuState {
    fn drop(&mut self) {
        self.release_bitmap();
        if !self.mem_dc.is_invalid() {
            let _ = unsafe { DeleteDC(self.mem_dc) };
        }
    }
}

fn layout_items(items: &[MenuItem]) -> (Vec<RowLayout>, f32, bool) {
    let mut rows = Vec::new();
    let mut y = PAD;
    let mut has_icons = false;
    for (idx, item) in items.iter().enumerate() {
        match item {
            MenuItem::Separator => y += SEP_H,
            MenuItem::Action { icon, enabled, .. } => {
                has_icons |= icon.is_some();
                rows.push(RowLayout {
                    top: y,
                    entry_idx: idx,
                    enabled: *enabled,
                });
                y += ITEM_H;
                if matches!(items.get(idx + 1), Some(MenuItem::Action { .. })) {
                    y += ITEM_GAP;
                }
            }
        }
    }
    (rows, y + PAD, has_icons)
}

fn measure_text(dw: &IDWriteFactory, fmt: &IDWriteTextFormat, text: &str) -> f32 {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let Ok(layout) = (unsafe { dw.CreateTextLayout(&wide, fmt, 1000.0, ITEM_H) }) else {
        return text.chars().count() as f32 * 8.0;
    };
    let mut metrics = DWRITE_TEXT_METRICS::default();
    if unsafe { layout.GetMetrics(&mut metrics) }.is_ok() {
        metrics.widthIncludingTrailingWhitespace
    } else {
        0.0
    }
}

fn measure_menu_width(
    dw: &IDWriteFactory,
    fmt_body: &IDWriteTextFormat,
    fmt_accel: &IDWriteTextFormat,
    items: &[MenuItem],
    has_icons: bool,
) -> f32 {
    let left_pad = PAD + if has_icons { 39.0 } else { 12.0 };
    let right_pad = PAD + 14.0;
    let max_row = items
        .iter()
        .filter_map(|item| match item {
            MenuItem::Action {
                label, shortcut, ..
            } => {
                let lw = measure_text(dw, fmt_body, label);
                let sw = shortcut
                    .as_deref()
                    .map_or(0.0, |s| 24.0 + measure_text(dw, fmt_accel, s));
                Some(left_pad + lw + sw + right_pad)
            }
            MenuItem::Separator => None,
        })
        .fold(MIN_W, f32::max);
    max_row.ceil().clamp(MIN_W, MAX_W)
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

fn rect_f(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

fn ease_out_fluent(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv * inv
}

fn fill_rect(rt: &ID2D1DCRenderTarget, rect: D2D_RECT_F, color: D2D1_COLOR_F) {
    if let Ok(b) = unsafe { rt.CreateSolidColorBrush(&color, None) } {
        unsafe { rt.FillRectangle(&rect, &b) };
    }
}

fn fill_rr(rt: &ID2D1DCRenderTarget, rect: D2D_RECT_F, r: f32, color: D2D1_COLOR_F) {
    if let Ok(b) = unsafe { rt.CreateSolidColorBrush(&color, None) } {
        let rr = D2D1_ROUNDED_RECT {
            rect,
            radiusX: r,
            radiusY: r,
        };
        unsafe { rt.FillRoundedRectangle(&rr, &b) };
    }
}

fn draw_str(
    rt: &ID2D1DCRenderTarget,
    fmt: &IDWriteTextFormat,
    text: &str,
    rect: D2D_RECT_F,
    color: D2D1_COLOR_F,
    clip: bool,
) {
    if let Ok(b) = unsafe { rt.CreateSolidColorBrush(&color, None) } {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let opts = if clip {
            D2D1_DRAW_TEXT_OPTIONS_CLIP
        } else {
            D2D1_DRAW_TEXT_OPTIONS_NONE
        };
        unsafe { rt.DrawText(&wide, fmt, &rect, &b, opts, DWRITE_MEASURING_MODE_NATURAL) };
    }
}

fn make_fmt(
    dw: &IDWriteFactory,
    family: PCWSTR,
    size: f32,
    align: DWRITE_TEXT_ALIGNMENT,
) -> Result<IDWriteTextFormat> {
    unsafe {
        let fmt = dw.CreateTextFormat(
            family,
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!(""),
        )?;
        fmt.SetTextAlignment(align)?;
        fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        Ok(fmt)
    }
}

fn dwm_attr<T>(hwnd: HWND, attr: DWMWINDOWATTRIBUTE, val: T) {
    let _ = unsafe {
        DwmSetWindowAttribute(hwnd, attr, (&raw const val).cast(), size_of::<T>() as u32)
    };
}

fn apply_dwm(hwnd: HWND, dark: bool) {
    dwm_attr(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, BOOL::from(dark));
    dwm_attr::<DWM_WINDOW_CORNER_PREFERENCE>(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
    dwm_attr(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWM_SYSTEMBACKDROP_TYPE(3));
    dwm_attr(hwnd, DWMWA_CAPTION_COLOR, DWMWA_COLOR_NONE);
    dwm_attr::<u32>(
        hwnd,
        DWMWA_BORDER_COLOR,
        if dark { 0x00454545 } else { 0x00E5E5E5 },
    );
    let _ = unsafe {
        DwmExtendFrameIntoClientArea(
            hwnd,
            &MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            },
        )
    };
}

fn system_dark() -> bool {
    let (mut val, mut size) = (1u32, size_of::<u32>() as u32);
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut val).cast()),
            Some(&mut size),
        )
    }
    .is_ok()
        && val == 0
}

/// Anchors at the upper-right of `cursor`, flipping left or downward only on monitor overflow.
pub fn place_menu_px(
    cursor: (i32, i32),
    size: (i32, i32),
    mon: (i32, i32, i32, i32),
    margin: i32,
) -> (i32, i32, bool) {
    let ((cx, cy), (mw, mh), (ml, mt, mr, mb)) = (cursor, size, mon);
    let (min_x, max_x) = (ml + margin, (mr - mw - margin).max(ml + margin));
    let x = if cx + mw + margin <= mr { cx } else { cx - mw }.clamp(min_x, max_x);
    let (min_y, max_y) = (mt + margin, (mb - mh - margin).max(mt + margin));
    let open_up = cy - mh >= min_y;
    let y = if open_up { cy - mh } else { cy }.clamp(min_y, max_y);
    (x, y, open_up)
}

fn hit_row(hwnd: HWND, lp: LPARAM, m: &MenuState) -> Option<usize> {
    let scale = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0;
    let x = (lp.0 & 0xFFFF) as i16 as f32 / scale;
    let y = ((lp.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
    (PAD..=(m.dip_w - PAD)).contains(&x).then(|| {
        m.rows
            .iter()
            .position(|r| r.enabled && y >= r.top && y <= r.top + ITEM_H)
    })?
}

fn row_id(m: &MenuState, row_idx: usize) -> Option<String> {
    let entry = m.items.get(m.rows.get(row_idx)?.entry_idx)?;
    match entry {
        MenuItem::Action {
            id, enabled: true, ..
        } => Some(id.clone()),
        _ => None,
    }
}

fn hide_with_select(selected_id: Option<String>) {
    let pending = MENU.with(|slot| {
        let mut g = slot.borrow_mut();
        let m = g.as_mut()?;
        if !m.visible && selected_id.is_none() {
            return None;
        }
        m.visible = false;
        m.anim_open = false;
        m.hover = None;
        m.pressed = None;
        m.tracking = false;
        m.release_bitmap();
        Some((
            m.hwnd,
            m.hooks.take(),
            selected_id.map(|id| (id, Arc::clone(&m.on_select))),
        ))
    });
    if let Some((hwnd, hooks, act)) = pending {
        if let Some(h) = hooks {
            h.uninstall();
        }
        unsafe {
            let _ = KillTimer(Some(hwnd), ANIM_TIMER);
            if act.is_some() {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
            }
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        if let Some((id, cb)) = act {
            cb(&id);
        }
    }
}

fn tick_anim() {
    let step = MENU.with(|slot| {
        let mut g = slot.borrow_mut();
        let m = g.as_mut()?;
        if !m.visible {
            return Some((m.hwnd, None, false, true));
        }
        let now = Instant::now();
        let dt = (now - m.last_tick).as_secs_f32().clamp(0.001, 0.05);
        m.last_tick = now;

        let (mut more, mut paint, mut mv) = (false, false, None);
        if m.anim_open {
            let t = (m.anim_start.elapsed().as_secs_f32() / OPEN_SECS).clamp(0.0, 1.0);
            let y = (m.from_y + (m.to_y - m.from_y) * ease_out_fluent(t)).round() as i32;
            let a = ((t / 0.65).clamp(0.0, 1.0).powf(0.75) * 255.0).round() as u8;
            mv = Some((m.anim_x, y, a.max(1)));
            if t >= 1.0 {
                m.anim_open = false;
            } else {
                more = true;
            }
        }
        let k = 1.0 - (-24.0 * dt).exp();
        for (i, a) in m.alphas.iter_mut().enumerate() {
            let tgt = if m.hover == Some(i) { 1.0 } else { 0.0 };
            if (*a - tgt).abs() > 0.005 {
                *a += (tgt - *a) * k;
                more = true;
                paint = true;
            } else if *a != tgt {
                *a = tgt;
                paint = true;
            }
        }
        Some((m.hwnd, mv, paint, !more))
    });
    if let Some((hwnd, mv, paint, stop)) = step {
        unsafe {
            if let Some((x, y, a)) = mv {
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), a, LWA_ALPHA);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            if paint {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            if stop {
                let _ = KillTimer(Some(hwnd), ANIM_TIMER);
            }
        }
    }
}

unsafe extern "system" fn menu_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_PAINT => {
            MENU.with(|s| {
                if let Some(m) = s.borrow_mut().as_mut() {
                    m.paint();
                }
            });
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            return LRESULT(0);
        }
        WM_TIMER if wp.0 == ANIM_TIMER => {
            tick_anim();
            return LRESULT(0);
        }
        WM_MENU_DISMISS => {
            hide_with_select(None);
            return LRESULT(0);
        }
        WM_MENU_NAV => {
            let down = wp.0 as u16 == VK_DOWN.0;
            let start = MENU.with(|s| {
                let mut g = s.borrow_mut();
                let m = g.as_mut().filter(|m| m.visible)?;
                let enabled: Vec<usize> = m
                    .rows
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.enabled)
                    .map(|(i, _)| i)
                    .collect();
                if enabled.is_empty() {
                    return None;
                }
                let next = match m.hover.and_then(|c| enabled.iter().position(|&i| i == c)) {
                    Some(p) if down => enabled[(p + 1) % enabled.len()],
                    Some(p) => enabled[(p + enabled.len() - 1) % enabled.len()],
                    None if down => enabled[0],
                    None => *enabled.last().unwrap(),
                };
                m.hover = Some(next);
                set_selection(true);
                m.last_tick = Instant::now();
                Some(m.hwnd)
            });
            if let Some(h) = start {
                unsafe { SetTimer(Some(h), ANIM_TIMER, 10, None) };
            }
            return LRESULT(0);
        }
        WM_MENU_ACCEPT => {
            let id = MENU.with(|s| {
                let g = s.borrow();
                let m = g.as_ref().filter(|m| m.visible)?;
                row_id(m, m.hover?)
            });
            if id.is_some() {
                hide_with_select(id);
            }
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let (track, timer) = MENU.with(|s| {
                let mut g = s.borrow_mut();
                let Some(m) = g.as_mut() else {
                    return (false, false);
                };
                let track = !std::mem::replace(&mut m.tracking, true);
                let next = hit_row(hwnd, lp, m);
                if next != m.hover {
                    m.hover = next;
                    set_selection(next.is_some());
                    m.last_tick = Instant::now();
                    return (track, true);
                }
                (track, false)
            });
            if track {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = unsafe { TrackMouseEvent(&mut tme) };
            }
            if timer {
                unsafe { SetTimer(Some(hwnd), ANIM_TIMER, 10, None) };
            }
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            let (timer, paint) = MENU.with(|s| {
                let mut g = s.borrow_mut();
                let Some(m) = g.as_mut() else {
                    return (false, false);
                };
                m.tracking = false;
                let had_press = m.pressed.take().is_some();
                if m.hover.take().is_some() {
                    set_selection(false);
                    m.last_tick = Instant::now();
                    (true, false)
                } else {
                    (false, had_press)
                }
            });
            if timer {
                unsafe { SetTimer(Some(hwnd), ANIM_TIMER, 10, None) };
            } else if paint {
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let paint = MENU.with(|s| {
                let mut g = s.borrow_mut();
                let Some(m) = g.as_mut() else { return false };
                let hit = hit_row(hwnd, lp, m);
                m.pressed = hit;
                m.hover = hit;
                set_selection(hit.is_some());
                true
            });
            if paint {
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let id = MENU.with(|s| {
                let mut g = s.borrow_mut();
                let m = g.as_mut()?;
                let prev = m.pressed.take();
                let hit = hit_row(hwnd, lp, m).filter(|&h| prev == Some(h))?;
                row_id(m, hit)
            });
            if id.is_some() {
                hide_with_select(id);
            } else {
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_matches_winui3_metrics_for_arbitrary_items() {
        let items = vec![
            MenuItem::action("a", "First").icon("\u{E713}"),
            MenuItem::action("b", "Second"),
            MenuItem::separator(),
            MenuItem::action("c", "Quit"),
        ];
        let (rows, h, has_icons) = layout_items(&items);
        assert!(has_icons);
        assert_eq!(rows.len(), 3);
        assert_eq!((rows[0].top, rows[1].top, rows[2].top), (4.0, 40.0, 81.0));
        assert_eq!(h, 117.0);
    }

    #[test]
    fn placement_prefers_upper_right_and_flips_on_edges() {
        let mon = (0, 0, 3840, 2160);
        assert_eq!(
            place_menu_px((3000, 2120), (456, 240), mon, 8),
            (3000, 1880, true)
        );
        assert_eq!(
            place_menu_px((3600, 2120), (456, 240), mon, 8),
            (3144, 1880, true)
        );
        assert_eq!(
            place_menu_px((3000, 40), (456, 240), mon, 8),
            (3000, 40, false)
        );
    }
}
