//! Geometry shared by editors, pointer input and UI Automation.
use super::edit::{HitTest, Policy, grapheme_boundary, utf8_offset};
use crate::draw::rect_f;
use std::ops::Range;
use windows::Win32::Graphics::{
    Direct2D::Common::D2D_RECT_F as Rect,
    DirectWrite::{DWRITE_HIT_TEST_METRICS, IDWriteTextLayout},
};
use windows_core::BOOL;
use windows_numerics::Vector2;
fn hit(layout: &IDWriteTextLayout, text: &str, x: f32, y: f32) -> usize {
    let (mut trailing, mut inside, mut m) = (
        BOOL::default(),
        BOOL::default(),
        DWRITE_HIT_TEST_METRICS::default(),
    );
    if unsafe { layout.HitTestPoint(x, y, &mut trailing, &mut inside, &mut m) }.is_err() {
        return 0;
    }
    let position = m.textPosition + if trailing.as_bool() { m.length } else { 0 };
    grapheme_boundary(
        text,
        utf8_offset(text, position as usize),
        trailing.as_bool(),
    )
}

pub fn caret(layout: &IDWriteTextLayout, text: &str, byte: usize) -> Rect {
    let trailing = byte == text.len() && byte > 0 && !text.ends_with('\n');
    let at = if trailing {
        text.char_indices().next_back().map_or(0, |(i, _)| i)
    } else {
        byte
    };
    let units = text[..at].encode_utf16().count() as u32;
    let (mut x, mut y, mut m) = (0., 0., DWRITE_HIT_TEST_METRICS::default());
    unsafe {
        let _ = layout.HitTestTextPosition(units, trailing, &mut x, &mut y, &mut m);
    }
    rect_f(x, y, 1., m.height.max(1.))
}

/// Immutable, shared DirectWrite layout. Geometry remains in client DIPs
/// regardless of the current render target, tile or UIA caller thread.
#[derive(Clone, Default)]
pub struct Geometry {
    pub line: Option<IDWriteTextLayout>,
    pub origin: Vector2,
    pub clip: Rect,
    pub multiline: bool,
}

impl Geometry {
    pub fn lines(&self, text: &str) -> Vec<usize> {
        let mut starts = vec![0];
        let Some(line) = &self.line else {
            return starts;
        };
        let mut count = 0;
        unsafe {
            let _ = line.GetLineMetrics(None, &mut count);
            if count < 2 {
                return starts;
            }
            let mut metrics = vec![Default::default(); count as usize];
            if line.GetLineMetrics(Some(&mut metrics), &mut count).is_ok() {
                let mut at = 0;
                for m in metrics.iter().take(count as usize - 1) {
                    at += utf8_offset(&text[at..], m.length as usize);
                    starts.push(at)
                }
            }
        }
        starts
    }
}

impl HitTest for Geometry {
    fn visual_line(&self, text: &str, at: usize) -> Option<Range<usize>> {
        self.line.as_ref()?;
        let lines = self.lines(text);
        let next = lines.partition_point(|&start| start <= at);
        let start = lines[next - 1];
        let end = lines.get(next).copied().unwrap_or(text.len());
        Some(start..end - usize::from(text[start..end].ends_with('\n')))
    }
    fn viewport_height(&self) -> Option<f32> {
        Some(self.clip.bottom - self.clip.top)
    }
    fn at(&self, text: &str, x: f32, y: f32) -> usize {
        let y = if self.multiline {
            y - self.origin.y
        } else {
            (self.clip.bottom - self.clip.top) * 0.5
        };
        self.line
            .as_ref()
            .map_or(0, |line| hit(line, text, x - self.origin.x, y))
    }
    fn bounds(&self, text: &str, range: Range<usize>) -> Vec<Rect> {
        let Some(line) = &self.line else {
            return vec![];
        };
        if range.is_empty() {
            let r = caret(line, text, range.start);
            return vec![rect_f(
                self.origin.x + r.left,
                self.origin.y + r.top,
                1.,
                r.bottom - r.top,
            )];
        }
        runs(line, text, range, self.origin)
            .iter()
            .map(|r| rect_f(r.left, r.top, r.width, r.height))
            .collect()
    }
}

pub struct Editor {
    pub policy: Policy,
    /// The anchor and caret in ascending UTF-8 byte order.
    pub selection: Range<usize>,
    /// The moving endpoint, which can be the start of a backward selection.
    pub caret: usize,
    pub geometry: Geometry,
}

pub fn runs(
    layout: &IDWriteTextLayout,
    text: &str,
    range: Range<usize>,
    origin: Vector2,
) -> Vec<DWRITE_HIT_TEST_METRICS> {
    let at = text[..range.start].encode_utf16().count() as u32;
    let len = text[range].encode_utf16().count() as u32;
    // Mixed left-to-right and right-to-left text can have disjoint runs.
    let mut count = 0;
    let mut metrics = vec![DWRITE_HIT_TEST_METRICS::default(); 1];
    let read = |buffer: &mut [DWRITE_HIT_TEST_METRICS], count: &mut u32| unsafe {
        layout.HitTestTextRange(at, len, origin.x, origin.y, Some(buffer), count)
    };
    if read(&mut metrics, &mut count).is_err() {
        if count <= 1 {
            return Vec::new();
        }
        metrics.resize(count as usize, DWRITE_HIT_TEST_METRICS::default());
        if read(&mut metrics, &mut count).is_err() {
            return Vec::new();
        }
    }
    metrics.truncate(count as usize);
    metrics
}
