//! Single-instance startup, native window creation and shutdown.
use super::{
    APP, App, OPEN,
    messages::{overlay_proc, window_proc},
    notify,
    render::palette,
    reveal,
};
use crate::{
    platform::{autostart, monitors, tray},
    ui::{HEIGHT, SettingsState, WIDTH, WindowRuntime},
    update,
};
use center_dot::config::Config;
use mica_fluent::{draw::D2dCanvas, motion, popup::workarea};
use windows::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, POINT, RECT},
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{
        HiDpi::AdjustWindowRectExForDpi, Input::KeyboardAndMouse::UnregisterHotKey,
        WindowsAndMessaging::*,
    },
};
use windows_core::{PCWSTR, Result, w};

const CLASS: PCWSTR = w!("CenterDot.Settings");

fn settings_style() -> WINDOW_STYLE {
    WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN
}

pub(super) fn settings_bounds(width: i32, height: i32, dpi: u32) -> Result<POINT> {
    let px = |v: i32| (v * dpi as i32 + 48) / 96;
    let mut r = RECT {
        right: px(width),
        bottom: px(height),
        ..Default::default()
    };
    unsafe {
        AdjustWindowRectExForDpi(&mut r, settings_style(), false, WS_EX_APPWINDOW, dpi)?;
    }
    Ok(POINT {
        x: r.right - r.left,
        y: r.bottom - r.top,
    })
}

fn create_app() -> Result<App> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        // Win32 MAKEINTRESOURCEW(1), the executable icon embedded by winresource.
        let icon = LoadIconW(Some(instance), PCWSTR(std::ptr::without_provenance(1)))?;
        let class = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(window_proc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: icon,
            lpszClassName: CLASS,
            ..Default::default()
        };
        let dot_class = WNDCLASSW {
            lpfnWndProc: Some(overlay_proc),
            lpszClassName: w!("CenterDot.Overlay"),
            ..class
        };
        if RegisterClassW(&class) == 0 || RegisterClassW(&dot_class) == 0 {
            return Err(windows_core::Error::from_thread());
        }
        let style = settings_style();
        let (work, dpi) = workarea(POINT::default());
        let sw = work.right - work.left;
        let sh = work.bottom - work.top;
        let size = settings_bounds(WIDTH, HEIGHT, dpi)?;
        let width = size.x.min(sw);
        let height = size.y.min(sh);
        // Keep the desktop center clear of the editor when the work area permits it.
        let x = if width + 18 < sw / 2 {
            (sw / 2 - width) / 2
        } else {
            (sw - width) / 2
        };
        let main = CreateWindowExW(
            WS_EX_APPWINDOW,
            CLASS,
            w!("CenterDot"),
            style,
            work.left + x,
            work.top + (sh - height) / 2,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )?;
        let menu = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
            CLASS,
            w!("CenterDot.Menu"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance),
            None,
        )?;
        let dot = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT,
            dot_class.lpszClassName,
            w!("CenterDot.Overlay"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance),
            None,
        )?;
        let cfg = Config::load();
        let mut app = App {
            main,
            menu,
            dot,
            settings_runtime: WindowRuntime::default(),
            frames: motion::FrameQueue::new(main),
            ime: Default::default(),
            menu_runtime: WindowRuntime::default(),
            slide: None,
            view: SettingsState::new(&cfg, autostart::is_enabled()),
            updates: update::Updates::default(),
            screens: monitors(),
            palette: palette(cfg.theme),
            backdrop: false,
            cfg,
            canvas: D2dCanvas::for_window()?,
            caption_icon: None,
            task_icon: None,
            taskbar: tray::taskbar_message(),
            dirty: false,
        };
        app.theme();
        app.sync_key();
        app.tray(true);
        app.overlay();
        Ok(app)
    }
}

pub(crate) fn run() -> Result<()> {
    unsafe {
        let previous = std::env::args_os()
            .nth(1)
            .filter(|s| s == "--updated")
            .and_then(|_| std::env::args_os().nth(2)?.to_str()?.parse::<u32>().ok());
        let mut retries = if previous.is_some() { 50 } else { 0 };
        let mutex = loop {
            let handle = CreateMutexW(None, false, w!(r"Local\CenterDot.SingleInstance"))?;
            if GetLastError() != ERROR_ALREADY_EXISTS {
                break handle;
            }
            let _ = CloseHandle(handle);
            if retries == 0 {
                if let Ok(h) = FindWindowW(CLASS, w!("CenterDot")) {
                    notify(h, OPEN, 0);
                }
                return Ok(());
            }
            retries -= 1;
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        if let Some(pid) = previous {
            update::clean_previous(pid);
        }
        let first = !Config::path().exists();
        let mut app = create_app()?;
        let main = app.main;
        let open = first || previous.is_some() || !app.view.key_ok || !app.view.overlay_ok;
        if first {
            app.dirty = true;
            app.save();
        }
        if app.cfg.auto_check_updates {
            app.updates.start(main, &mut app.view.update, true);
        }
        APP.with_borrow_mut(|state| *state = Some(app));
        if open {
            reveal(main);
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if let Some(mut app) = APP.with_borrow_mut(Option::take) {
            app.save();
            tray::remove(main);
            let _ = UnregisterHotKey(Some(main), 1);
            app.settings_runtime.detach_window();
            app.menu_runtime.detach_window();
            for h in [app.dot, app.menu, main] {
                let _ = DestroyWindow(h);
            }
            for icon in [app.caption_icon, app.task_icon].into_iter().flatten() {
                let _ = DestroyIcon(icon);
            }
        }
        let _ = CloseHandle(mutex);
        Ok(())
    }
}
