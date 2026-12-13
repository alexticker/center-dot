//! Native clipboard operations only run for explicit copy, cut or paste keys.
use crate::primitives::{EditResult, NumberEdit, SearchBox, TextEdit};
use windows::Win32::{
    Foundation::{GlobalFree, HANDLE, HGLOBAL},
    System::{DataExchange::*, Memory::*},
    UI::Input::KeyboardAndMouse::GetActiveWindow,
};

const CF_UNICODETEXT: u32 = 13;

fn paste_text(max_units: usize) -> Option<String> {
    unsafe {
        OpenClipboard(None).ok()?;
        let value = GetClipboardData(CF_UNICODETEXT).ok().and_then(|data| {
            let mem = HGLOBAL(data.0);
            let len = (GlobalSize(mem) / 2).min(max_units);
            let ptr = GlobalLock(mem).cast::<u16>();
            if ptr.is_null() {
                return None;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let text = slice
                .iter()
                .position(|&ch| ch == 0)
                .and_then(|n| String::from_utf16(&slice[..n]).ok());
            let _ = GlobalUnlock(mem);
            text
        });
        let _ = CloseClipboard();
        value
    }
}

fn copy_text(text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        // EmptyClipboard assigns ownership to the window passed at open.
        let owner = GetActiveWindow();
        if owner.is_invalid() {
            return false;
        }
        let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(wide.as_slice())) else {
            return false;
        };
        let ptr = GlobalLock(mem).cast::<u16>();
        if !ptr.is_null() {
            ptr.copy_from_nonoverlapping(wide.as_ptr(), wide.len());
            let _ = GlobalUnlock(mem);
            if OpenClipboard(Some(owner)).is_ok() {
                let transferred = EmptyClipboard().is_ok()
                    && SetClipboardData(CF_UNICODETEXT, Some(HANDLE(mem.0))).is_ok();
                let _ = CloseClipboard();
                if transferred {
                    return true;
                }
            }
        }
        // Ownership transfers only after a successful SetClipboardData call.
        let _ = GlobalFree(Some(mem));
        false
    }
}

impl NumberEdit {
    pub fn handle_key(
        &mut self,
        key: u32,
        ctrl: bool,
        current: i32,
        bounds: (i32, i32),
    ) -> EditResult {
        self.handle_key_modifiers(key, ctrl, false, current, bounds)
    }
    pub fn handle_key_modifiers(
        &mut self,
        key: u32,
        ctrl: bool,
        shift: bool,
        current: i32,
        bounds: (i32, i32),
    ) -> EditResult {
        let paste = if ctrl && key == 86 && !self.composing() {
            paste_text(32)
        } else {
            None
        };
        self.key_input(
            (key, ctrl, shift),
            current,
            bounds,
            paste.as_deref(),
            copy_text,
        )
    }
}

impl TextEdit {
    /// Dispatch a Win32 virtual key, consulting the clipboard only as needed.
    pub fn key_modifiers(&mut self, key: u32, ctrl: bool, shift: bool) -> bool {
        let paste = if ctrl && key == 86 && !self.composing() {
            paste_text(8193)
        } else {
            None
        };
        self.input(key, ctrl, shift, paste.as_deref(), copy_text)
    }
}

impl SearchBox {
    pub fn key(&mut self, key: u32, ctrl: bool) -> bool {
        self.key_modifiers(key, ctrl, false)
    }
    pub fn key_modifiers(&mut self, key: u32, ctrl: bool, shift: bool) -> bool {
        self.edit.key_modifiers(key, ctrl, shift)
    }
}
