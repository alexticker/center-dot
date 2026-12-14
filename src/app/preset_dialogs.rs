//! Native dialogs for saving, renaming and deleting a custom preset.
use super::APP;
use crate::ui::Page;
use mica_core::{dialog::Prompt, dialog::prompt_with_palette};
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_YESNO, MessageBoxW},
};
use windows_core::{HSTRING, w};

// Snapshot the owner state before entering the reentrant native modal loop.
pub(super) fn edit(owner: HWND, index: Option<usize>) {
    let Some((initial, title, label, accept, cancel, error, palette)) = APP.with_borrow(|app| {
        let app = app.as_ref()?;
        let c = &app.cfg;
        let initial = match index {
            Some(i) => c.presets.get(i)?.name.clone(),
            None => String::new(),
        };
        let title = if index.is_some() {
            c.tr("重命名预设", "Rename preset")
        } else {
            c.tr("保存当前准星", "Save current crosshair")
        };
        Some((
            initial,
            title,
            c.tr("预设名称", "Preset name"),
            c.tr("保存", "Save"),
            c.tr("取消", "Cancel"),
            c.tr("请输入不重复的预设名称", "Enter a unique preset name"),
            app.palette,
        ))
    }) else {
        return;
    };
    let options = Prompt {
        title,
        label,
        initial: &initial,
        accept,
        cancel,
        limit: 24,
    };
    prompt_with_palette(owner, options, palette, |name| {
        APP.with_borrow_mut(|app| {
            let Some(app) = app.as_mut() else {
                return Ok(());
            };
            if let Some(i) = index
                && app.cfg.presets.get(i).is_none_or(|p| p.name != initial)
            {
                // The original preset disappeared while the dialog was open.
                return Ok(());
            }
            if !app.cfg.save_preset(index, name) {
                return Err(error.to_owned());
            }
            if index.is_none() {
                app.view.page = Page::Presets;
                app.view.scroll = 0.;
                app.settings_runtime.clear_focus();
                app.settings_runtime.mouse_leave();
            }
            app.changed();
            Ok(())
        })
    });
}

pub(super) fn delete(owner: HWND, i: usize) {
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
                app.settings_runtime.clear_focus();
                app.settings_runtime.mouse_leave();
                app.changed();
            }
        });
    }
}
