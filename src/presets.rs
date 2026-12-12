use crate::{
    APP,
    config::{Config, Cross, Preset, Shape, Style},
};
use windows::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::EM_SETLIMITTEXT, WindowsAndMessaging::*},
};
use windows_core::{HSTRING, PCWSTR, w};

pub const COUNT: usize = 4;

pub fn builtins(c: &Config) -> [Preset; COUNT] {
    let make = |name: &str, cross: Cross, outline_enabled| Preset {
        name: name.into(),
        style: Style {
            shape: Shape::Cross,
            cross,
            outline_enabled,
            ..Default::default()
        },
    };
    [
        make(c.tr("经典十字", "Classic"), Cross::default(), true),
        make(
            c.tr("紧凑带点", "Compact dot"),
            Cross {
                arm: 4,
                gap: 8,
                dot: true,
                ..Default::default()
            },
            true,
        ),
        make(
            c.tr("T 形", "T shape"),
            Cross {
                arm: 7,
                gap: 4,
                tee: true,
                ..Default::default()
            },
            true,
        ),
        make(
            c.tr("短臂带点", "Short arms"),
            Cross {
                arm: 2,
                thickness: 3,
                gap: 8,
                dot: true,
                diameter: 1,
                ..Default::default()
            },
            false,
        ),
    ]
}

// Keep native text editing and IME support. Neither modal loop holds an App borrow.
pub fn edit(owner: HWND, index: Option<usize>) {
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else {
            return;
        };
        DialogBoxParamW(
            Some(module.into()),
            PCWSTR(std::ptr::without_provenance(101)),
            Some(owner),
            Some(dialog),
            LPARAM(index.map_or(0, |i| i as isize + 1)),
        );
    }
}

unsafe extern "system" fn dialog(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> isize {
    unsafe {
        match msg {
            WM_INITDIALOG => {
                SetWindowLongPtrW(h, GWLP_USERDATA, l.0);
                let (title, label, ok, cancel, initial) = APP.with_borrow(|a| {
                    let c = &a.as_ref().unwrap().cfg;
                    let preset = (l.0 as usize).checked_sub(1).and_then(|i| c.presets.get(i));
                    (
                        if preset.is_some() {
                            c.tr("重命名预设", "Rename preset")
                        } else {
                            c.tr("保存当前准星", "Save current crosshair")
                        },
                        c.tr("预设名称", "Preset name"),
                        c.tr("保存", "Save"),
                        c.tr("取消", "Cancel"),
                        preset.map(|p| p.name.clone()).unwrap_or_default(),
                    )
                });
                let _ = SetWindowTextW(h, &HSTRING::from(title));
                let _ = SetDlgItemTextW(h, 1000, &HSTRING::from(label));
                let _ = SetDlgItemTextW(h, 1, &HSTRING::from(ok));
                let _ = SetDlgItemTextW(h, 2, &HSTRING::from(cancel));
                if let Ok(edit) = GetDlgItem(Some(h), 1001) {
                    SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(24)), None);
                    let _ = SetWindowTextW(edit, &HSTRING::from(initial));
                }
                1
            }
            WM_COMMAND if w.0 as u16 == 1 => {
                let mut buf = [0u16; 25];
                let n = GetDlgItemTextW(h, 1001, &mut buf) as usize;
                let name = String::from_utf16_lossy(&buf[..n]);
                let index = (GetWindowLongPtrW(h, GWLP_USERDATA) as usize).checked_sub(1);
                let error = APP.with_borrow_mut(|a| {
                    let app = a.as_mut()?;
                    if !app.cfg.save_preset(index, &name) {
                        return Some(
                            app.cfg
                                .tr("请输入不重复的预设名称", "Enter a unique preset name"),
                        );
                    }
                    if index.is_none() {
                        app.view.page = crate::ui::Page::Presets;
                        app.view.scroll = 0.;
                        app.user.focus = None;
                        app.user.hover = None;
                    }
                    app.changed();
                    None
                });
                if let Some(label) = error {
                    let _ = SetDlgItemTextW(h, 1000, &HSTRING::from(label));
                } else {
                    let _ = EndDialog(h, 1);
                }
                1
            }
            WM_CLOSE | WM_COMMAND if msg == WM_CLOSE || w.0 as u16 == 2 => {
                let _ = EndDialog(h, 0);
                1
            }
            _ => 0,
        }
    }
}

pub fn delete(owner: HWND, i: usize) {
    let Some((name, english)) = APP.with_borrow(|app| {
        let c = &app.as_ref()?.cfg;
        Some((c.presets.get(i)?.name.clone(), c.english))
    }) else {
        return;
    };
    let text = if english {
        format!("Delete preset “{name}”?")
    } else {
        format!("删除预设「{name}」？")
    };
    if unsafe {
        MessageBoxW(
            Some(owner),
            &HSTRING::from(text),
            w!("CenterDot"),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
        )
    } == IDYES
    {
        APP.with_borrow_mut(|app| {
            if let Some(app) = app
                && app.cfg.presets.get(i).is_some_and(|p| p.name == name)
            {
                app.cfg.presets.remove(i);
                app.user.focus = None;
                app.user.hover = None;
                app.changed();
            }
        });
    }
}
