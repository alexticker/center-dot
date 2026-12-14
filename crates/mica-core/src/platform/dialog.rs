//! A modal, single-line prompt using the Windows EDIT control.
//! The dialog manager handles IME, native accessibility, Tab, Enter, Escape
//! and per-monitor scaling in a PerMonitorV2 process.
use crate::theme::{self, ThemePalette};
use std::{
    cell::Cell,
    panic::{AssertUnwindSafe, catch_unwind},
};
use windows::Win32::{
    Foundation::*,
    Graphics::{
        Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
        Gdi::*,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{EM_SETLIMITTEXT, EM_SETSEL, SetWindowTheme},
        Input::KeyboardAndMouse::SetFocus,
        WindowsAndMessaging::*,
    },
};
use windows_core::{BOOL, HSTRING, w};

pub struct Prompt<'a> {
    pub title: &'a str,
    pub label: &'a str,
    pub initial: &'a str,
    pub accept: &'a str,
    pub cancel: &'a str,
    /// Maximum length in UTF-16 code units.
    pub limit: u16,
}

const LABEL: u16 = 1000;
const EDIT: u16 = 1001;
const ACCEPT: u16 = 1;
const CANCEL: u16 = 2;
const BUTTON_CLASS: u16 = 0x80;
const EDIT_CLASS: u16 = 0x81;
const STATIC_CLASS: u16 = 0x82;

// Standard dialog templates store variable-length arrays immediately after
// each packed Win32 header. Each control starts on a DWORD boundary.
#[repr(C, align(4))]
struct Item {
    header: DLGITEMTEMPLATE,
    class: [u16; 2],
    text: u16,
    data: u16,
}

impl Item {
    fn new(id: u16, class: u16, style: u32, [x, y, cx, cy]: [i16; 4]) -> Self {
        Self {
            header: DLGITEMTEMPLATE {
                style: WS_CHILD.0 | WS_VISIBLE.0 | style,
                x,
                y,
                cx,
                cy,
                id,
                ..Default::default()
            },
            class: [0xffff, class],
            text: 0,
            data: 0,
        }
    }
}

#[repr(C, align(4))]
struct Template {
    header: DLGTEMPLATE,
    menu: u16,
    class: u16,
    title: u16,
    points: u16,
    font: [u16; 9],
    controls: [Item; 4],
}

fn template() -> Template {
    // Dialog units scale with Segoe UI and monitor DPI. Label precedes
    // EDIT in tab order so the standard UIA proxy can infer its name.
    Template {
        header: DLGTEMPLATE {
            style: (WS_POPUP | WS_CAPTION | WS_SYSMENU).0
                | (DS_CENTER | DS_SETFONT | DS_MODALFRAME) as u32,
            cdit: 4,
            cx: 236,
            cy: 86,
            ..Default::default()
        },
        menu: 0,
        class: 0,
        title: 0,
        points: 10,
        font: (*b"Segoe UI\0").map(u16::from),
        controls: [
            Item::new(LABEL, STATIC_CLASS, 0, [12, 10, 212, 13]),
            Item::new(
                EDIT,
                EDIT_CLASS,
                WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32,
                [12, 26, 212, 16],
            ),
            Item::new(
                ACCEPT,
                BUTTON_CLASS,
                WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32,
                [90, 58, 64, 16],
            ),
            Item::new(CANCEL, BUTTON_CLASS, WS_TABSTOP.0, [160, 58, 64, 16]),
        ],
    }
}

struct Brush(HBRUSH);
impl Drop for Brush {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = DeleteObject(self.0.into());
            }
        }
    }
}

type Validate<'a> = dyn Fn(&str) -> Result<(), String> + 'a;

struct State<'a> {
    options: Prompt<'a>,
    validate: &'a Validate<'a>,
    validating: Cell<bool>,
    result: Cell<Option<String>>,
    pal: ThemePalette,
    background: Brush,
    field: Brush,
}

fn rgb(color: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F) -> COLORREF {
    let channel = |x: f32| (x * 255.).round() as u32;
    COLORREF(channel(color.r) | (channel(color.g) << 8) | (channel(color.b) << 16))
}

/// Displays a modal prompt using the system theme. Cancellation returns None.
pub fn prompt(owner: HWND, options: Prompt<'_>) -> Option<String> {
    prompt_validated(
        owner,
        options,
        !theme::system_apps_light_theme(),
        |_| Ok(()),
    )
}

/// Rejected values keep the prompt open with a replacement label.
/// The modal message loop can reenter the owner. Release any app state
/// borrows before calling this function.
pub fn prompt_validated(
    owner: HWND,
    options: Prompt<'_>,
    dark: bool,
    validate: impl Fn(&str) -> Result<(), String>,
) -> Option<String> {
    prompt_with_palette(owner, options, theme::current_palette(dark), validate)
}

/// Use the owner's colors for native controls. GDI needs opaque fills.
/// Windows retains control of all colors in high contrast mode.
pub fn prompt_with_palette(
    owner: HWND,
    options: Prompt<'_>,
    pal: ThemePalette,
    validate: impl Fn(&str) -> Result<(), String>,
) -> Option<String> {
    let module = unsafe { GetModuleHandleW(None) }.ok()?;
    let state = State {
        options,
        validate: &validate,
        validating: Cell::new(false),
        result: Cell::new(None),
        pal,
        background: Brush(unsafe { CreateSolidBrush(rgb(pal.window_bg)) }),
        field: Brush(unsafe { CreateSolidBrush(rgb(pal.control_solid)) }),
    };
    let template = template();
    // Both pointers remain live until the synchronous modal loop returns.
    let code = unsafe {
        DialogBoxIndirectParamW(
            Some(module.into()),
            std::ptr::from_ref(&template).cast(),
            Some(owner),
            Some(dialog_proc),
            LPARAM(std::ptr::from_ref(&state) as isize),
        )
    };
    if code == ACCEPT as isize {
        state.result.take()
    } else {
        None
    }
}

fn limited(s: &str, limit: u16) -> &str {
    let mut remaining = usize::from(limit);
    for (offset, ch) in s.char_indices() {
        if ch == '\0' || ch.len_utf16() > remaining {
            return &s[..offset];
        }
        remaining -= ch.len_utf16();
    }
    s
}

fn select_edit(dialog: HWND) {
    unsafe {
        if let Ok(edit) = GetDlgItem(Some(dialog), EDIT.into()) {
            let _ = SetFocus(Some(edit));
            SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
    }
}

impl State<'_> {
    fn init(&self, h: HWND) {
        unsafe {
            let opt = &self.options;
            let _ = SetWindowTextW(h, &HSTRING::from(opt.title));
            for (id, text) in [
                (LABEL, opt.label),
                (ACCEPT, opt.accept),
                (CANCEL, opt.cancel),
            ] {
                let _ = SetDlgItemTextW(h, id.into(), &HSTRING::from(text));
            }
            if !self.pal.high_contrast {
                let dark = BOOL::from(self.pal.is_dark);
                let _ = DwmSetWindowAttribute(
                    h,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    (&raw const dark).cast(),
                    size_of::<BOOL>() as u32,
                );
                if self.pal.is_dark {
                    for id in [EDIT, ACCEPT, CANCEL] {
                        if let Ok(control) = GetDlgItem(Some(h), id.into()) {
                            let _ = SetWindowTheme(control, w!("DarkMode_Explorer"), None);
                        }
                    }
                }
            }
            if let Ok(edit) = GetDlgItem(Some(h), EDIT.into()) {
                SendMessageW(
                    edit,
                    EM_SETLIMITTEXT,
                    Some(WPARAM(opt.limit as usize)),
                    None,
                );
                let _ = SetWindowTextW(edit, &HSTRING::from(limited(opt.initial, opt.limit)));
            }
            select_edit(h);
        }
    }
    fn accept(&self, h: HWND) {
        if self.validating.replace(true) {
            return;
        }
        let mut buf = vec![0u16; usize::from(self.options.limit) + 1];
        let n = unsafe { GetDlgItemTextW(h, EDIT.into(), &mut buf) } as usize;
        let value = String::from_utf16_lossy(&buf[..n]);
        match catch_unwind(AssertUnwindSafe(|| (self.validate)(&value))) {
            Ok(Ok(())) => {
                self.result.set(Some(value));
                unsafe {
                    let _ = EndDialog(h, ACCEPT as isize);
                }
            }
            Ok(Err(message)) => {
                unsafe {
                    let _ = SetDlgItemTextW(h, LABEL.into(), &HSTRING::from(message));
                }
                select_edit(h);
                self.validating.set(false);
            }
            Err(_) => unsafe {
                let _ = EndDialog(h, 0);
            },
        }
    }
    fn color(&self, w: WPARAM, field: bool) -> isize {
        let (brush, bg) = if field {
            (&self.field, self.pal.control_solid)
        } else {
            (&self.background, self.pal.window_bg)
        };
        if self.pal.high_contrast || brush.0.is_invalid() {
            return 0;
        }
        let dc = HDC(w.0 as _);
        unsafe {
            SetBkColor(dc, rgb(bg));
            SetTextColor(dc, rgb(self.pal.text_primary));
        }
        brush.0.0 as isize
    }
}

unsafe extern "system" fn dialog_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> isize {
    unsafe {
        if msg == WM_INITDIALOG {
            SetWindowLongPtrW(h, GWLP_USERDATA, l.0);
        }
        // Installed during WM_INITDIALOG only. All access is shared since
        // setting focus and text can synchronously send more messages.
        let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const State<'_>;
        let Some(state) = ptr.as_ref() else { return 0 };
        match msg {
            WM_INITDIALOG => {
                state.init(h);
                0
            }
            WM_COMMAND if w.0 as u16 == ACCEPT => {
                state.accept(h);
                1
            }
            WM_CLOSE | WM_COMMAND if msg == WM_CLOSE || w.0 as u16 == CANCEL => {
                let _ = EndDialog(h, 0);
                1
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORDLG | WM_CTLCOLOREDIT => {
                state.color(w, msg == WM_CTLCOLOREDIT)
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(h, GWLP_USERDATA, 0);
                0
            }
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_edit_fields_have_readable_text_in_both_themes() {
        for dark in [false, true] {
            let palette = ThemePalette::standard(dark, crate::rgb(0x005fb8));
            assert_eq!(palette.control_solid.a, 1.);
            assert_ne!(rgb(palette.text_primary), rgb(palette.control_solid));
        }
    }

    #[test]
    fn resource_headers_and_controls_match_win32_alignment() {
        assert_eq!(align_of::<Template>(), 4);
        assert_eq!(std::mem::offset_of!(Template, controls), 44);
        assert_eq!(std::mem::offset_of!(Item, data), 24);
        assert_eq!(size_of::<Item>(), 28);
    }

    #[test]
    fn initial_text_limit_preserves_surrogate_pairs() {
        assert_eq!(limited("字🌙A", 2), "字");
        assert_eq!(limited("字🌙A", 3), "字🌙");
        assert_eq!(limited("界\0A", 2), "界");
    }
}
