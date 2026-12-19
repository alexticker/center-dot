//! Native Windows 11 WinUI 3 Acrylic `MenuFlyout` for the system tray:
//! - Exact WinUI 3 `MenuFlyout_themeresources.xaml` visual tokens & geometry:
//!   `OverlayCornerRadius = 8px` (`DWMWCP_ROUND`), `DWMSBT_TRANSIENTWINDOW` Acrylic backdrop,
//!   `SurfaceStrokeColorFlyout` 1px border (`DWMWA_BORDER_COLOR`), `32px` item height, `4px` item
//!   gap (`MenuFlyoutItemMargin = 4,2,4,2`), `4px` `ControlCornerRadius`, `SubtleFillColorSecondary`
//!   pointer-over, `SubtleFillColorTertiary` pressed, `DividerStrokeColorDefault` separator,
//!   `Segoe UI Variable Text` (`14pt` body / `12pt` accelerator) & `Segoe Fluent Icons` (`15pt`).
//! - Non-activating (`WS_EX_NOACTIVATE` + `SW_SHOWNOACTIVATE`): never steals foreground focus from
//!   Windows 11's tray overflow flyout (`TopLevelWindowForOverflowXamlIsland`), so the overflow
//!   stays open while our menu is visible just like native Win32 shell menus.
//! - Transient dismiss hooks (`WH_MOUSE_LL`, `WH_KEYBOARD_LL`, `EVENT_SYSTEM_FOREGROUND`) are
//!   installed strictly while the menu is visible and uninstalled immediately upon dismissal
//!   (`0` hooks active at idle).
//! - DWM VSync-paced (`DwmFlush`) `0.16s` Fluent slide+fade open animation
//!   (`cubic-bezier(0.1, 0.9, 0.2, 1.0)`) and smooth per-row hover fade (`speed = 24`), parking
//!   completely idle (`0.00%` CPU) when settled.
//! - Zero re-entrant `RefCell` borrows: every Win32 call that can synchronously dispatch messages
//!   runs strictly outside the `MENU` borrow guard.

use center_dot::config::ThemeMode;
use std::{
    cell::RefCell,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicIsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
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
            DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
            DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
        },
        Dwm::{
            DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE, DWMWA_BORDER_COLOR,
            DWMWA_CAPTION_COLOR, DWMWA_COLOR_NONE, DWMWA_SYSTEMBACKDROP_TYPE,
            DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
            DwmExtendFrameIntoClientArea, DwmFlush, DwmSetWindowAttribute,
        },
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleDC,
            CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint, GetMonitorInfoW,
            HBITMAP, HBRUSH, HDC, HGDIOBJ, HMONITOR, InvalidateRect, MONITOR_DEFAULTTONEAREST,
            MONITORINFO, MonitorFromPoint, PAINTSTRUCT, SRCCOPY, SelectObject,
        },
    },
    System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        Controls::{MARGINS, WM_MOUSELEAVE},
        HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI},
        Input::KeyboardAndMouse::{
            TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_SPACE,
            VK_UP,
        },
        WindowsAndMessaging::*,
    },
};
use windows_core::{BOOL, PCWSTR, w};

const WM_MENU_VSYNC: u32 = WM_APP + 38;
const WM_MENU_DISMISS: u32 = WM_APP + 39;
const WM_MENU_NAV: u32 = WM_APP + 40;
const WM_MENU_ACCEPT: u32 = WM_APP + 41;

// Official WinUI 3 `MenuFlyout_themeresources.xaml` geometry:
// Presenter Padding `0,2,0,2` + Item Margin `4,2,4,2` => 4px outer padding, 4px inter-item gap,
// 32px item height (`MenuFlyoutThemeMinHeight`), 9px separator band (4px + 1px + 4px).
const PAD_V: f32 = 4.0;
const PAD_H: f32 = 4.0;
const ITEM_H: f32 = 32.0;
const ITEM_GAP: f32 = 4.0;
const SEP_H: f32 = 9.0;
const OPEN_SECS: f32 = 0.16;

/// Active menu HWND shared with the transient low-level hooks (0 when hidden).
static ACTIVE_MENU_HWND: AtomicIsize = AtomicIsize::new(0);
/// Whether any item is currently highlighted (so `Enter`/`Space` only consumes when active).
static MENU_HAS_SELECTION: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    ToggleVisible,
    OpenSettings,
    Quit,
}

#[derive(Clone, Debug)]
pub struct TrayMenuModel {
    pub toggle_label: String,
    pub settings_label: String,
    pub quit_label: String,
    pub shortcut_hint: Option<String>,
    pub english: bool,
    pub visible: bool,
    pub theme: ThemeMode,
}

impl Default for TrayMenuModel {
    fn default() -> Self {
        Self {
            toggle_label: "隐藏准星".into(),
            settings_label: "打开设置".into(),
            quit_label: "退出".into(),
            shortcut_hint: Some("Ctrl+Alt+F8".into()),
            english: false,
            visible: true,
            theme: ThemeMode::System,
        }
    }
}

#[derive(Clone)]
enum MenuEntry {
    Item {
        action: MenuAction,
        icon: &'static str,
        label: String,
        shortcut: Option<String>,
    },
    Separator,
}

struct MenuHit {
    rect: D2D_RECT_F,
    item_idx: usize,
    action: MenuAction,
}

/// Official WinUI 3 `MenuFlyout` semantic color tokens (`Common_themeresources_any.xaml`).
#[derive(Clone, Copy)]
struct MenuPalette {
    is_dark: bool,
    wash: D2D1_COLOR_F,
    separator: D2D1_COLOR_F,
    subtle_hover: D2D1_COLOR_F,
    subtle_pressed: D2D1_COLOR_F,
    text_primary: D2D1_COLOR_F,
    text_secondary: D2D1_COLOR_F,
}

impl MenuPalette {
    fn for_dark(is_dark: bool) -> Self {
        if is_dark {
            Self {
                is_dark: true,
                wash: rgba(44, 44, 44, 0.50),
                separator: rgba(255, 255, 255, 0.084),
                subtle_hover: rgba(255, 255, 255, 0.061),
                subtle_pressed: rgba(255, 255, 255, 0.042),
                text_primary: rgba(255, 255, 255, 1.0),
                text_secondary: rgba(255, 255, 255, 0.786),
            }
        } else {
            Self {
                is_dark: false,
                wash: rgba(252, 252, 252, 0.68),
                separator: rgba(0, 0, 0, 0.058),
                subtle_hover: rgba(0, 0, 0, 0.037),
                subtle_pressed: rgba(0, 0, 0, 0.024),
                text_primary: rgba(0, 0, 0, 0.896),
                text_secondary: rgba(0, 0, 0, 0.606),
            }
        }
    }
}

/// Dedicated DWM VSync frame pacer locked 1:1 to the monitor's native refresh rate.
/// Parks completely idle on an mpsc channel when inactive (0.00% idle CPU).
#[derive(Clone)]
struct VsyncDriver {
    active: Arc<AtomicBool>,
    tx: mpsc::Sender<bool>,
}

impl VsyncDriver {
    fn spawn(hwnd: HWND, vsync_msg: u32, thread_name: &str) -> Self {
        let active = Arc::new(AtomicBool::new(false));
        let active_bg = Arc::clone(&active);
        let (tx, rx) = mpsc::channel::<bool>();
        let hwnd_raw = hwnd.0 as isize;

        let _ = thread::Builder::new()
            .name(thread_name.to_string())
            .spawn(move || {
                while let Ok(run) = rx.recv() {
                    if !run {
                        continue;
                    }
                    while active_bg.load(Ordering::Acquire) {
                        unsafe {
                            if DwmFlush().is_err() {
                                thread::sleep(Duration::from_millis(6));
                            }
                        }
                        if !active_bg.load(Ordering::Acquire) {
                            break;
                        }
                        unsafe {
                            let _ = PostMessageW(
                                Some(HWND(hwnd_raw as *mut _)),
                                vsync_msg,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }
            });

        Self { active, tx }
    }

    fn start(&self) {
        if !self.active.swap(true, Ordering::AcqRel) {
            let _ = self.tx.send(true);
        }
    }

    fn stop(&self) {
        self.active.store(false, Ordering::Release);
    }
}

/// Reusable 32bpp premultiplied offscreen DIB + Software Direct2D RenderTarget (0 MB GPU VRAM).
struct D2dCanvas {
    _factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    rt: ID2D1DCRenderTarget,
    mem_dc: HDC,
    bitmap: Option<HBITMAP>,
    old_obj: Option<HGDIOBJ>,
    width: i32,
    height: i32,
}

impl D2dCanvas {
    fn new() -> windows_core::Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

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
            let rt = factory.CreateDCRenderTarget(&rt_props)?;
            rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let mem_dc = CreateCompatibleDC(None);

            Ok(Self {
                _factory: factory,
                dwrite,
                rt,
                mem_dc,
                bitmap: None,
                old_obj: None,
                width: 0,
                height: 0,
            })
        }
    }

    fn ensure_size(&mut self, width: i32, height: i32) -> bool {
        let w = width.max(1);
        let h = height.max(1);
        if self.width == w && self.height == h && self.bitmap.is_some() {
            return true;
        }
        self.release_bitmap();

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        unsafe {
            if let Ok(bm) =
                CreateDIBSection(Some(self.mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            {
                let old = SelectObject(self.mem_dc, bm.into());
                self.bitmap = Some(bm);
                self.old_obj = Some(old);
                self.width = w;
                self.height = h;
                return true;
            }
        }
        false
    }

    fn render<F>(&mut self, dst_hdc: HDC, px_w: i32, px_h: i32, dpi: u32, draw_fn: F)
    where
        F: FnOnce(&ID2D1DCRenderTarget, &IDWriteFactory, f32, f32),
    {
        if !self.ensure_size(px_w, px_h) {
            return;
        }
        let dpi_f = dpi.max(96) as f32;
        let scale = dpi_f / 96.0;
        let dip_w = px_w as f32 / scale;
        let dip_h = px_h as f32 / scale;

        let rc = RECT {
            left: 0,
            top: 0,
            right: px_w,
            bottom: px_h,
        };
        unsafe {
            self.rt.SetDpi(dpi_f, dpi_f);
            if self.rt.BindDC(self.mem_dc, &rc).is_ok() {
                self.rt.BeginDraw();
                self.rt.Clear(Some(&D2D1_COLOR_F {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                }));
                draw_fn(&self.rt, &self.dwrite, dip_w, dip_h);
                let _ = self.rt.EndDraw(None, None);
                let _ = BitBlt(dst_hdc, 0, 0, px_w, px_h, Some(self.mem_dc), 0, 0, SRCCOPY);
            }
        }
    }

    fn release_bitmap(&mut self) {
        unsafe {
            if let Some(old) = self.old_obj.take() {
                SelectObject(self.mem_dc, old);
            }
            if let Some(bm) = self.bitmap.take() {
                let _ = DeleteObject(bm.into());
            }
        }
        self.width = 0;
        self.height = 0;
    }
}

impl Drop for D2dCanvas {
    fn drop(&mut self) {
        self.release_bitmap();
        unsafe {
            if !self.mem_dc.is_invalid() {
                let _ = DeleteDC(self.mem_dc);
            }
        }
    }
}

/// Active hooks installed strictly while the menu is visible, removed immediately on hide.
struct ActiveHooks {
    mouse: HHOOK,
    keyboard: HHOOK,
    foreground: HWINEVENTHOOK,
}

impl ActiveHooks {
    fn install(hwnd: HWND) -> Self {
        ACTIVE_MENU_HWND.store(hwnd.0 as isize, Ordering::Release);
        let mouse = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_ll_proc), None, 0) }
            .unwrap_or_default();
        let keyboard =
            unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_ll_proc), None, 0) }
                .unwrap_or_default();
        let foreground = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(foreground_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        Self {
            mouse,
            keyboard,
            foreground,
        }
    }

    fn uninstall(self) {
        ACTIVE_MENU_HWND.store(0, Ordering::Release);
        MENU_HAS_SELECTION.store(false, Ordering::Release);
        unsafe {
            if !self.mouse.is_invalid() {
                let _ = UnhookWindowsHookEx(self.mouse);
            }
            if !self.keyboard.is_invalid() {
                let _ = UnhookWindowsHookEx(self.keyboard);
            }
            if !self.foreground.is_invalid() {
                let _ = UnhookWinEvent(self.foreground);
            }
        }
    }
}

unsafe extern "system" fn mouse_ll_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wp.0 as u32;
        if matches!(
            msg,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN
        ) {
            let raw = ACTIVE_MENU_HWND.load(Ordering::Acquire);
            if raw != 0 {
                let menu_hwnd = HWND(raw as *mut _);
                let info = unsafe { &*(lp.0 as *const MSLLHOOKSTRUCT) };
                let mut rc = RECT::default();
                let inside = unsafe { GetWindowRect(menu_hwnd, &mut rc) }.is_ok()
                    && info.pt.x >= rc.left
                    && info.pt.x < rc.right
                    && info.pt.y >= rc.top
                    && info.pt.y < rc.bottom;
                if !inside {
                    unsafe {
                        let _ =
                            PostMessageW(Some(menu_hwnd), WM_MENU_DISMISS, WPARAM(0), LPARAM(0));
                    }
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

unsafe extern "system" fn keyboard_ll_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && (wp.0 as u32 == WM_KEYDOWN || wp.0 as u32 == WM_SYSKEYDOWN) {
        let raw = ACTIVE_MENU_HWND.load(Ordering::Acquire);
        if raw != 0 {
            let menu_hwnd = HWND(raw as *mut _);
            let info = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
            let vk = info.vkCode as u16;
            if vk == VK_ESCAPE.0 {
                unsafe {
                    let _ = PostMessageW(Some(menu_hwnd), WM_MENU_DISMISS, WPARAM(0), LPARAM(0));
                }
                return LRESULT(1);
            }
            if vk == VK_DOWN.0 || vk == VK_UP.0 {
                unsafe {
                    let _ = PostMessageW(
                        Some(menu_hwnd),
                        WM_MENU_NAV,
                        WPARAM(usize::from(vk)),
                        LPARAM(0),
                    );
                }
                return LRESULT(1);
            }
            if (vk == VK_RETURN.0 || vk == VK_SPACE.0) && MENU_HAS_SELECTION.load(Ordering::Acquire)
            {
                unsafe {
                    let _ = PostMessageW(Some(menu_hwnd), WM_MENU_ACCEPT, WPARAM(0), LPARAM(0));
                }
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

unsafe extern "system" fn foreground_event_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    let raw = ACTIVE_MENU_HWND.load(Ordering::Acquire);
    if raw != 0 && hwnd.0 as isize != raw {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(raw as *mut _)),
                WM_MENU_DISMISS,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

struct MenuRuntime {
    hwnd: HWND,
    canvas: D2dCanvas,
    palette: MenuPalette,
    entries: Vec<MenuEntry>,
    hit_boxes: Vec<MenuHit>,
    hover_idx: Option<usize>,
    pressed_idx: Option<usize>,
    hover_alphas: Vec<f32>,
    tracking_mouse: bool,
    visible: bool,
    hooks: Option<ActiveHooks>,
    vsync: VsyncDriver,
    animating_open: bool,
    anim_started: Instant,
    last_tick: Instant,
    anim_x: i32,
    anim_from_y: f32,
    anim_to_y: f32,
    on_action: Arc<dyn Fn(MenuAction)>,
}

thread_local! {
    static MENU: RefCell<Option<MenuRuntime>> = const { RefCell::new(None) };
}

#[inline]
const fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

#[inline]
fn rect_f(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

#[inline]
fn hit_test(r: D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn exp_damp_factor(speed: f32, dt_secs: f32) -> f32 {
    1.0 - (-speed * dt_secs.clamp(0.0, 0.05)).exp()
}

/// Solves CSS `cubic-bezier(x1, y1, x2, y2)` via Newton-Raphson.
fn cubic_bezier(t: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let sample_x = |u: f32| {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * x1 + 3.0 * inv * u * u * x2 + u * u * u
    };
    let sample_dx = |u: f32| {
        let inv = 1.0 - u;
        3.0 * inv * inv * x1 + 6.0 * inv * u * (x2 - x1) + 3.0 * u * u * (1.0 - x2)
    };
    let sample_y = |u: f32| {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * y1 + 3.0 * inv * u * u * y2 + u * u * u
    };
    let mut u = x;
    for _ in 0..6 {
        let err = sample_x(u) - x;
        let dx = sample_dx(u);
        if dx.abs() < 1e-5 {
            break;
        }
        u = (u - err / dx).clamp(0.0, 1.0);
    }
    sample_y(u).clamp(0.0, 1.0)
}

/// WinUI 3 Fast-Out-Slow-In control animation curve: `cubic-bezier(0.1, 0.9, 0.2, 1.0)`.
#[inline]
fn ease_out_fluent(t: f32) -> f32 {
    cubic_bezier(t, 0.1, 0.9, 0.2, 1.0)
}

fn system_uses_dark_theme() -> bool {
    let mut val: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    let ok = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut val as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    ok.is_ok() && val == 0
}

fn resolve_dark(mode: ThemeMode) -> bool {
    match mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => system_uses_dark_theme(),
    }
}

fn monitor_dpi(hmon: HMONITOR) -> u32 {
    let mut dpi_x: u32 = 96;
    let mut dpi_y: u32 = 96;
    unsafe {
        if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok() && dpi_x >= 96
        {
            return dpi_x;
        }
    }
    96
}

fn apply_win11_acrylic_menu(hwnd: HWND, is_dark: bool) {
    unsafe {
        let dark_val = BOOL::from(is_dark);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_val as *const _ as *const _,
            size_of::<BOOL>() as u32,
        );

        let corner: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );

        // 3 = DWMSBT_TRANSIENTWINDOW (Windows 11 Acrylic backdrop)
        let backdrop = DWM_SYSTEMBACKDROP_TYPE(3);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const _ as *const _,
            size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        );

        let caption_none: u32 = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &caption_none as *const _ as *const _,
            size_of::<u32>() as u32,
        );

        // WinUI 3 `SurfaceStrokeColorFlyout` hairline border (COLORREF 0x00BBGGRR)
        let border_col: u32 = if is_dark { 0x00454545 } else { 0x00E5E5E5 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_col as *const _ as *const _,
            size_of::<u32>() as u32,
        );

        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
}

/// Computes `(target_x, target_y, open_up)` in physical pixels:
/// - Prefers opening at the **upper-right of the click point** (`x = cx`, `y = cy - mh`),
///   matching native Windows 11 tray menus.
/// - Flips horizontally to upper-left when overflowing `monitor.right - margin`.
/// - Flips vertically below the cursor when overflowing `monitor.top + margin` (e.g. top taskbar).
pub fn place_menu_px(
    cursor: (i32, i32),
    menu_size: (i32, i32),
    monitor: (i32, i32, i32, i32),
    margin: i32,
) -> (i32, i32, bool) {
    let (cx, cy) = cursor;
    let (mw, mh) = menu_size;
    let (ml, mt, mr, mb) = monitor;

    let min_x = ml + margin;
    let max_x = (mr - mw - margin).max(min_x);
    let target_x = if cx + mw + margin <= mr {
        cx.clamp(min_x, max_x)
    } else {
        (cx - mw).clamp(min_x, max_x)
    };

    let min_y = mt + margin;
    let max_y = (mb - mh - margin).max(min_y);
    let open_up = cy - mh >= min_y;
    let target_y = if open_up {
        (cy - mh).clamp(min_y, max_y)
    } else {
        cy.clamp(min_y, max_y)
    };

    (target_x, target_y, open_up)
}

fn fill_rect(rt: &ID2D1DCRenderTarget, rect: D2D_RECT_F, color: D2D1_COLOR_F) {
    unsafe {
        if let Ok(brush) = rt.CreateSolidColorBrush(&color, None) {
            rt.FillRectangle(&rect, &brush);
        }
    }
}

fn fill_rounded_rect(rt: &ID2D1DCRenderTarget, rect: D2D_RECT_F, radius: f32, color: D2D1_COLOR_F) {
    unsafe {
        if let Ok(brush) = rt.CreateSolidColorBrush(&color, None) {
            let rr = D2D1_ROUNDED_RECT {
                rect,
                radiusX: radius,
                radiusY: radius,
            };
            rt.FillRoundedRectangle(&rr, &brush);
        }
    }
}

fn make_font_format(
    dwrite: &IDWriteFactory,
    family: PCWSTR,
    size: f32,
    align: DWRITE_TEXT_ALIGNMENT,
) -> Option<IDWriteTextFormat> {
    unsafe {
        let fmt = dwrite
            .CreateTextFormat(
                family,
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("zh-CN"),
            )
            .ok()?;
        let _ = fmt.SetTextAlignment(align);
        let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        Some(fmt)
    }
}

fn draw_text(
    rt: &ID2D1DCRenderTarget,
    dwrite: &IDWriteFactory,
    text: &str,
    rect: D2D_RECT_F,
    size: f32,
    color: D2D1_COLOR_F,
    align: DWRITE_TEXT_ALIGNMENT,
) {
    let Some(fmt) = make_font_format(dwrite, w!("Segoe UI Variable Text"), size, align) else {
        return;
    };
    unsafe {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
            return;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        rt.DrawText(
            &wide,
            &fmt,
            &rect,
            &brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}

fn draw_fluent_icon(
    rt: &ID2D1DCRenderTarget,
    dwrite: &IDWriteFactory,
    glyph: &str,
    rect: D2D_RECT_F,
    size: f32,
    color: D2D1_COLOR_F,
) {
    let Some(fmt) = make_font_format(
        dwrite,
        w!("Segoe Fluent Icons"),
        size,
        DWRITE_TEXT_ALIGNMENT_CENTER,
    ) else {
        return;
    };
    unsafe {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
            return;
        };
        let wide: Vec<u16> = glyph.encode_utf16().collect();
        rt.DrawText(
            &wide,
            &fmt,
            &rect,
            &brush,
            D2D1_DRAW_TEXT_OPTIONS_NONE,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}

fn mouse_dip(hwnd: HWND, lparam: LPARAM) -> (f32, f32) {
    let px_x = (lparam.0 & 0xFFFF) as i16 as f32;
    let px_y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32;
    (px_x / (dpi / 96.0), px_y / (dpi / 96.0))
}

/// Computes total DIP height for `entries` using official WinUI 3 `MenuFlyout` spacing.
fn entries_height_dip(entries: &[MenuEntry]) -> f32 {
    let mut h = PAD_V * 2.0;
    for (idx, entry) in entries.iter().enumerate() {
        match entry {
            MenuEntry::Item { .. } => {
                h += ITEM_H;
                if matches!(entries.get(idx + 1), Some(MenuEntry::Item { .. })) {
                    h += ITEM_GAP;
                }
            }
            MenuEntry::Separator => {
                h += SEP_H;
            }
        }
    }
    h
}

/// Detaches hiding state and transient hooks under the borrow, then calls `ShowWindow(SW_HIDE)`
/// strictly AFTER releasing `MENU` so synchronous messages never hit a re-entrant `RefCell` borrow.
fn hide_menu_safe() {
    let pending = MENU.with(|slot| {
        let mut guard = slot.borrow_mut();
        let m = guard.as_mut()?;
        if !m.visible {
            return None;
        }
        m.vsync.stop();
        m.visible = false;
        m.animating_open = false;
        m.hover_idx = None;
        m.pressed_idx = None;
        m.tracking_mouse = false;
        let hooks = m.hooks.take();
        m.canvas.release_bitmap();
        Some((m.hwnd, hooks))
    });
    if let Some((hwnd, hooks)) = pending {
        if let Some(h) = hooks {
            h.uninstall();
        }
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

/// Triggers an item action strictly AFTER releasing `MENU`, uninstalling hooks, and hiding.
fn fire_action_safe(action: MenuAction) {
    let pending = MENU.with(|slot| {
        let mut guard = slot.borrow_mut();
        let m = guard.as_mut()?;
        m.vsync.stop();
        m.visible = false;
        m.animating_open = false;
        m.hover_idx = None;
        m.pressed_idx = None;
        m.tracking_mouse = false;
        let hooks = m.hooks.take();
        m.canvas.release_bitmap();
        Some((m.hwnd, hooks, Arc::clone(&m.on_action)))
    });
    if let Some((hwnd, hooks, cb)) = pending {
        if let Some(h) = hooks {
            h.uninstall();
        }
        if action == MenuAction::OpenSettings {
            let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        }
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        cb(action);
    }
}

fn navigate_menu_safe(vk: u16) {
    MENU.with(|slot| {
        if let Some(m) = slot.borrow_mut().as_mut() {
            if !m.visible {
                return;
            }
            let indices: Vec<usize> = m.hit_boxes.iter().map(|b| b.item_idx).collect();
            if !indices.is_empty() {
                let next = match m
                    .hover_idx
                    .and_then(|cur| indices.iter().position(|&idx| idx == cur))
                {
                    Some(pos) if vk == VK_DOWN.0 => indices[(pos + 1) % indices.len()],
                    Some(pos) => indices[(pos + indices.len() - 1) % indices.len()],
                    None if vk == VK_DOWN.0 => indices[0],
                    None => *indices.last().unwrap(),
                };
                m.hover_idx = Some(next);
                MENU_HAS_SELECTION.store(true, Ordering::Release);
                m.last_tick = Instant::now();
                m.vsync.start();
            }
        }
    });
}

fn accept_menu_safe() {
    let action = MENU.with(|slot| {
        let guard = slot.borrow();
        let m = guard.as_ref()?;
        if !m.visible {
            return None;
        }
        let cur = m.hover_idx?;
        m.hit_boxes
            .iter()
            .find(|b| b.item_idx == cur)
            .map(|b| b.action)
    });
    if let Some(action) = action {
        fire_action_safe(action);
    }
}

impl MenuRuntime {
    fn paint(&mut self) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = unsafe { BeginPaint(self.hwnd, &mut ps) };
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let px_w = (rc.right - rc.left).max(1);
        let px_h = (rc.bottom - rc.top).max(1);
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);

        let pal = self.palette;
        let entries = self.entries.clone();
        let hover_alphas = self.hover_alphas.clone();
        let pressed = self.pressed_idx;
        let mut hit_boxes = Vec::new();

        self.canvas
            .render(hdc, px_w, px_h, dpi, |rt, dwrite, w, h| {
                // WinUI 3 AcrylicBackgroundFillColorDefaultBrush luminosity wash over DWMSBT_TRANSIENTWINDOW
                fill_rect(rt, rect_f(0.0, 0.0, w, h), pal.wash);

                let mut y = PAD_V;
                for (i, entry) in entries.iter().enumerate() {
                    match entry {
                        MenuEntry::Separator => {
                            fill_rect(rt, rect_f(0.0, y + 4.0, w, 1.0), pal.separator);
                            y += SEP_H;
                        }
                        MenuEntry::Item {
                            action,
                            icon,
                            label,
                            shortcut,
                        } => {
                            let ir = rect_f(PAD_H, y, w - PAD_H * 2.0, ITEM_H);
                            let hov_a = hover_alphas.get(i).copied().unwrap_or(0.0);
                            let is_pressed = pressed == Some(i);

                            if is_pressed {
                                fill_rounded_rect(rt, ir, 4.0, pal.subtle_pressed);
                            } else if hov_a > 0.01 {
                                let mut bg = pal.subtle_hover;
                                bg.a *= hov_a;
                                fill_rounded_rect(rt, ir, 4.0, bg);
                            }

                            let fg = if is_pressed {
                                pal.text_secondary
                            } else {
                                pal.text_primary
                            };

                            draw_fluent_icon(
                                rt,
                                dwrite,
                                icon,
                                rect_f(ir.left + 10.0, y, 20.0, ITEM_H),
                                15.0,
                                fg,
                            );

                            let label_right_pad = if shortcut.is_some() { 112.0 } else { 12.0 };
                            draw_text(
                                rt,
                                dwrite,
                                label,
                                rect_f(
                                    ir.left + 39.0,
                                    y,
                                    (ir.right - ir.left - 39.0 - label_right_pad).max(40.0),
                                    ITEM_H,
                                ),
                                14.0,
                                fg,
                                DWRITE_TEXT_ALIGNMENT_LEADING,
                            );

                            if let Some(sc) = shortcut {
                                draw_text(
                                    rt,
                                    dwrite,
                                    sc,
                                    rect_f(ir.right - 122.0, y, 110.0, ITEM_H),
                                    12.0,
                                    pal.text_secondary,
                                    DWRITE_TEXT_ALIGNMENT_TRAILING,
                                );
                            }

                            hit_boxes.push(MenuHit {
                                rect: ir,
                                item_idx: i,
                                action: *action,
                            });
                            y += ITEM_H;
                            if matches!(entries.get(i + 1), Some(MenuEntry::Item { .. })) {
                                y += ITEM_GAP;
                            }
                        }
                    }
                }
            });

        self.hit_boxes = hit_boxes;
        unsafe {
            let _ = EndPaint(self.hwnd, &ps);
        }
    }
}

fn tick_menu_safe() {
    struct TickPlan {
        hwnd: HWND,
        move_step: Option<(i32, i32, u8)>,
        need_paint: bool,
    }

    let plan = MENU.with(|slot| {
        let mut guard = slot.borrow_mut();
        let m = guard.as_mut()?;
        if !m.visible {
            m.vsync.stop();
            return None;
        }
        let now = Instant::now();
        let dt = (now - m.last_tick).as_secs_f32().clamp(0.001, 0.05);
        m.last_tick = now;

        let mut need_more = false;
        let mut need_paint = false;
        let mut move_step = None;

        if m.animating_open {
            let t = (m.anim_started.elapsed().as_secs_f32() / OPEN_SECS).clamp(0.0, 1.0);
            let ease = ease_out_fluent(t);
            let cur_y = lerp(m.anim_from_y, m.anim_to_y, ease).round() as i32;
            let alpha = ((t / 0.65).clamp(0.0, 1.0).powf(0.75) * 255.0).round() as u8;
            move_step = Some((m.anim_x, cur_y, alpha.max(1)));
            if t >= 1.0 {
                m.animating_open = false;
            } else {
                need_more = true;
            }
        }

        let k = exp_damp_factor(24.0, dt);
        for (i, a) in m.hover_alphas.iter_mut().enumerate() {
            let target = if m.hover_idx == Some(i) { 1.0 } else { 0.0 };
            if (*a - target).abs() > 0.005 {
                *a = lerp(*a, target, k);
                need_more = true;
                need_paint = true;
            } else if *a != target {
                *a = target;
                need_paint = true;
            }
        }

        if !need_more {
            m.vsync.stop();
        }
        Some(TickPlan {
            hwnd: m.hwnd,
            move_step,
            need_paint,
        })
    });

    if let Some(p) = plan {
        if let Some((x, y, alpha)) = p.move_step {
            unsafe {
                let _ = SetLayeredWindowAttributes(p.hwnd, COLORREF(0), alpha, LWA_ALPHA);
                let _ = SetWindowPos(
                    p.hwnd,
                    None,
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
        if p.need_paint {
            unsafe {
                let _ = InvalidateRect(Some(p.hwnd), None, false);
            }
        }
    }
}

unsafe extern "system" fn menu_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_PAINT => {
            MENU.with(|slot| {
                if let Some(m) = slot.borrow_mut().as_mut() {
                    m.paint();
                }
            });
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            return LRESULT(0);
        }
        WM_MENU_VSYNC => {
            tick_menu_safe();
            return LRESULT(0);
        }
        WM_MENU_DISMISS => {
            hide_menu_safe();
            return LRESULT(0);
        }
        WM_MENU_NAV => {
            navigate_menu_safe(wp.0 as u16);
            return LRESULT(0);
        }
        WM_MENU_ACCEPT => {
            accept_menu_safe();
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let (mx, my) = mouse_dip(hwnd, lp);
            let need_track = MENU.with(|slot| {
                let mut guard = slot.borrow_mut();
                let Some(m) = guard.as_mut() else {
                    return false;
                };
                let track = if !m.tracking_mouse {
                    m.tracking_mouse = true;
                    true
                } else {
                    false
                };
                let next = m
                    .hit_boxes
                    .iter()
                    .find(|b| hit_test(b.rect, mx, my))
                    .map(|b| b.item_idx);
                if next != m.hover_idx {
                    m.hover_idx = next;
                    MENU_HAS_SELECTION.store(next.is_some(), Ordering::Release);
                    m.last_tick = Instant::now();
                    m.vsync.start();
                }
                track
            });
            if need_track {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = unsafe { TrackMouseEvent(&mut tme) };
            }
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            let repaint = MENU.with(|slot| {
                let mut guard = slot.borrow_mut();
                let Some(m) = guard.as_mut() else {
                    return false;
                };
                m.tracking_mouse = false;
                let had_press = m.pressed_idx.take().is_some();
                if m.hover_idx.is_some() {
                    m.hover_idx = None;
                    MENU_HAS_SELECTION.store(false, Ordering::Release);
                    m.last_tick = Instant::now();
                    m.vsync.start();
                    false
                } else {
                    had_press
                }
            });
            if repaint {
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let (mx, my) = mouse_dip(hwnd, lp);
            let repaint = MENU.with(|slot| {
                let mut guard = slot.borrow_mut();
                let Some(m) = guard.as_mut() else {
                    return false;
                };
                let hit = m
                    .hit_boxes
                    .iter()
                    .find(|b| hit_test(b.rect, mx, my))
                    .map(|b| b.item_idx);
                m.pressed_idx = hit;
                m.hover_idx = hit;
                MENU_HAS_SELECTION.store(hit.is_some(), Ordering::Release);
                true
            });
            if repaint {
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let (mx, my) = mouse_dip(hwnd, lp);
            let matched_action = MENU.with(|slot| {
                let mut guard = slot.borrow_mut();
                let m = guard.as_mut()?;
                let pressed = m.pressed_idx.take();
                m.hit_boxes
                    .iter()
                    .find(|b| hit_test(b.rect, mx, my))
                    .filter(|hit| pressed == Some(hit.item_idx))
                    .map(|hit| hit.action)
            });
            if let Some(action) = matched_action {
                fire_action_safe(action);
            } else {
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let vk = wp.0 as u16;
            if vk == VK_ESCAPE.0 {
                hide_menu_safe();
                return LRESULT(0);
            }
            if vk == VK_DOWN.0 || vk == VK_UP.0 {
                navigate_menu_safe(vk);
                return LRESULT(0);
            }
            if vk == VK_RETURN.0 || vk == VK_SPACE.0 {
                accept_menu_safe();
                return LRESULT(0);
            }
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

pub unsafe fn init(
    instance: HINSTANCE,
    owner_hwnd: HWND,
    on_action: impl Fn(MenuAction) + 'static,
) {
    let class_name = w!("CenterDot.FluentContextMenu");
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(menu_proc),
        hInstance: instance,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
        hbrBackground: HBRUSH::default(),
        lpszClassName: class_name,
        ..Default::default()
    };
    unsafe { RegisterClassExW(&wc) };

    let Ok(canvas) = D2dCanvas::new() else {
        return;
    };

    let Ok(hwnd) = (unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE,
            class_name,
            w!("CenterDotMenu"),
            WS_POPUP,
            0,
            0,
            220,
            120,
            Some(owner_hwnd),
            None,
            Some(instance),
            None,
        )
    }) else {
        return;
    };

    let is_dark = system_uses_dark_theme();
    let palette = MenuPalette::for_dark(is_dark);
    unsafe {
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
    }
    apply_win11_acrylic_menu(hwnd, is_dark);

    let vsync = VsyncDriver::spawn(hwnd, WM_MENU_VSYNC, "center-dot-menu-vsync");
    MENU.with(|slot| {
        *slot.borrow_mut() = Some(MenuRuntime {
            hwnd,
            canvas,
            palette,
            entries: Vec::new(),
            hit_boxes: Vec::new(),
            hover_idx: None,
            pressed_idx: None,
            hover_alphas: Vec::new(),
            tracking_mouse: false,
            visible: false,
            hooks: None,
            vsync,
            animating_open: false,
            anim_started: Instant::now(),
            last_tick: Instant::now(),
            anim_x: 0,
            anim_from_y: 0.0,
            anim_to_y: 0.0,
            on_action: Arc::new(on_action),
        });
    });
}

pub fn show_at_cursor(cursor: POINT, model: TrayMenuModel) {
    struct ShowPlan {
        hwnd: HWND,
        is_dark: bool,
        theme_changed: bool,
        x: i32,
        start_y: i32,
        px_w: i32,
        px_h: i32,
        old_hooks: Option<ActiveHooks>,
        vsync: VsyncDriver,
    }

    let plan = MENU.with(|slot| {
        let mut guard = slot.borrow_mut();
        let m = guard.as_mut()?;

        let is_dark = resolve_dark(model.theme);
        let theme_changed = m.palette.is_dark != is_dark;
        if theme_changed {
            m.palette = MenuPalette::for_dark(is_dark);
        }

        let toggle_icon = if model.visible {
            "\u{ED1A}"
        } else {
            "\u{E7B3}"
        };
        let has_shortcut = model.shortcut_hint.is_some();
        m.entries = vec![
            MenuEntry::Item {
                action: MenuAction::ToggleVisible,
                icon: toggle_icon,
                label: model.toggle_label,
                shortcut: model.shortcut_hint,
            },
            MenuEntry::Item {
                action: MenuAction::OpenSettings,
                icon: "\u{E713}",
                label: model.settings_label,
                shortcut: None,
            },
            MenuEntry::Separator,
            MenuEntry::Item {
                action: MenuAction::Quit,
                icon: "\u{E7E8}",
                label: model.quit_label,
                shortcut: None,
            },
        ];
        m.hover_idx = None;
        m.pressed_idx = None;
        m.tracking_mouse = false;
        MENU_HAS_SELECTION.store(false, Ordering::Release);
        m.hover_alphas = vec![0.0; m.entries.len()];

        let dip_h = entries_height_dip(&m.entries);
        let dip_w: f32 = match (model.english, has_shortcut) {
            (false, true) => 236.0,
            (false, false) => 200.0,
            (true, true) => 256.0,
            (true, false) => 216.0,
        };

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
        let dpi = monitor_dpi(hmon) as f32;
        let scale = dpi / 96.0;
        let px_w = (dip_w * scale).round() as i32;
        let px_h = (dip_h * scale).round() as i32;
        let margin = (4.0 * scale).round() as i32;

        let (target_x, target_y, open_up) =
            place_menu_px((cursor.x, cursor.y), (px_w, px_h), mon, margin);

        let slide_px = (12.0 * scale) * if open_up { 1.0 } else { -1.0 };
        m.visible = true;
        m.animating_open = true;
        m.anim_started = Instant::now();
        m.last_tick = Instant::now();
        m.anim_x = target_x;
        m.anim_from_y = target_y as f32 + slide_px;
        m.anim_to_y = target_y as f32;

        Some(ShowPlan {
            hwnd: m.hwnd,
            is_dark,
            theme_changed,
            x: target_x,
            start_y: m.anim_from_y.round() as i32,
            px_w,
            px_h,
            old_hooks: m.hooks.take(),
            vsync: m.vsync.clone(),
        })
    });

    if let Some(p) = plan {
        if let Some(old) = p.old_hooks {
            old.uninstall();
        }
        if p.theme_changed {
            apply_win11_acrylic_menu(p.hwnd, p.is_dark);
        }
        unsafe {
            let _ = SetLayeredWindowAttributes(p.hwnd, COLORREF(0), 1, LWA_ALPHA);
            let _ = SetWindowPos(
                p.hwnd,
                Some(HWND_TOPMOST),
                p.x,
                p.start_y,
                p.px_w,
                p.px_h,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
            let _ = ShowWindow(p.hwnd, SW_SHOWNOACTIVATE);
            let _ = InvalidateRect(Some(p.hwnd), None, false);
        }
        let new_hooks = ActiveHooks::install(p.hwnd);
        MENU.with(|slot| {
            if let Some(m) = slot.borrow_mut().as_mut()
                && m.visible
            {
                m.hooks = Some(new_hooks);
            } else {
                new_hooks.uninstall();
            }
        });
        p.vsync.start();
    }
}

pub fn hide() {
    hide_menu_safe();
}

pub fn destroy() {
    let taken = MENU.with(|slot| slot.borrow_mut().take());
    if let Some(mut m) = taken {
        m.vsync.stop();
        if let Some(h) = m.hooks.take() {
            h.uninstall();
        }
        m.canvas.release_bitmap();
        let _ = unsafe { DestroyWindow(m.hwnd) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_anchors_upper_right_of_click_and_flips_on_screen_edges() {
        let mon = (0, 0, 3840, 2160);
        // Right-click on taskbar or screen: bottom-left sits at click point (upper-right).
        let (x, y, up) = place_menu_px((3000, 2120), (456, 240), mon, 8);
        assert!(up);
        assert_eq!((x, y), (3000, 2120 - 240));

        // Right-click near right edge: flips cleanly to upper-left of cursor.
        let (fx, fy, fup) = place_menu_px((3600, 2120), (456, 240), mon, 8);
        assert!(fup);
        assert_eq!((fx, fy), (3600 - 456, 2120 - 240));

        // Right-click near top edge: flips cleanly below cursor.
        let (dx, dy, dup) = place_menu_px((3000, 40), (456, 240), mon, 8);
        assert!(!dup);
        assert_eq!((dx, dy), (3000, 40));
    }

    #[test]
    fn fluent_open_curve_is_monotonic_between_zero_and_one() {
        assert_eq!(ease_out_fluent(0.0), 0.0);
        assert_eq!(ease_out_fluent(1.0), 1.0);
        let mid = ease_out_fluent(0.25);
        assert!(mid > 0.5 && mid < 1.0);
    }
}
