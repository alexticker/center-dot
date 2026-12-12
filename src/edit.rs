use windows::Win32::{
    Foundation::HGLOBAL,
    System::{DataExchange::*, Memory::*},
};

// Small ASCII-only fields. Click or Tab selects the previous value for replacement.
#[derive(Debug)]
pub struct Edit {
    pub text: String,
    pub selected: bool,
    pub caret: usize,
}

impl Edit {
    pub fn new(text: String) -> Self {
        Self {
            caret: text.len(),
            text,
            selected: true,
        }
    }

    pub fn insert(&mut self, text: &str, valid: impl FnOnce(&str) -> bool) {
        let (mut next, at) = if self.selected {
            (String::new(), 0)
        } else {
            (self.text.clone(), self.caret)
        };
        next.insert_str(at, text);
        if !text.is_empty() && text.is_ascii() && valid(&next) {
            self.text = next;
            self.selected = false;
            self.caret = at + text.len();
        }
    }

    pub fn offset(&mut self, text: &str) {
        self.insert(text, |value| {
            let digits = value.strip_prefix(['-', '+']).unwrap_or(value);
            digits.len() <= 3 && digits.bytes().all(|b| b.is_ascii_digit())
        });
    }

    pub fn key(&mut self, key: u32) -> bool {
        match key {
            8 | 46 if self.selected => {
                self.text.clear();
                self.caret = 0;
            }
            8 => {
                if self.caret > 0 {
                    self.caret -= 1;
                    self.text.remove(self.caret);
                }
            }
            46 => {
                if self.caret < self.text.len() {
                    self.text.remove(self.caret);
                }
            }
            36 => self.caret = 0,
            35 => self.caret = self.text.len(),
            37 => {
                self.caret = if self.selected {
                    0
                } else {
                    self.caret.saturating_sub(1)
                }
            }
            39 => {
                self.caret = if self.selected {
                    self.text.len()
                } else {
                    (self.caret + 1).min(self.text.len())
                }
            }
            _ => return false,
        }
        self.selected = false;
        true
    }
}

pub fn paste() -> Option<String> {
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        OpenClipboard(None).ok()?;
        let value = GetClipboardData(CF_UNICODETEXT).ok().and_then(|data| {
            let mem = HGLOBAL(data.0);
            let len = (GlobalSize(mem) / 2).min(32);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_signed_pixels() {
        let mut e = Edit::new("50".into());
        e.offset("-");
        e.offset("1");
        e.offset("-3");
        e.offset("a");
        assert_eq!(e.text, "-1");
        e.key(37);
        e.offset("2");
        assert_eq!(e.text, "-21");
        e.key(8);
        e.key(46);
        assert_eq!(e.text, "-");
        e.selected = true;
        e.offset("+100");
        e.offset("0");
        assert_eq!(e.text, "+100");
    }
}
