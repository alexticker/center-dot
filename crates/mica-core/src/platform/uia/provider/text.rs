//! Text ranges keep their owning control's generation. They never borrow the
//! mutable editor, and cannot select text on a replacement control.
use super::{Child_Impl, Node, Request, Tree, doubles, invalid, unavailable};
use crate::text::edit::{HitTest, grapheme_boundary, utf8_offset};
use std::{ops::Range, sync::Mutex};
use unicode_segmentation::UnicodeSegmentation;
use windows::Win32::{
    Foundation::{E_OUTOFMEMORY, E_POINTER},
    System::{
        Com::SAFEARRAY,
        Ole::{SafeArrayCreateVector, SafeArrayDestroy, SafeArrayPutElement},
        Variant::{VARIANT, VT_UNKNOWN},
    },
    UI::Accessibility::*,
};
use windows_core::{BOOL, BSTR, Error, HRESULT, Interface, Ref, Result, implement};

#[implement(ITextRangeProvider)]
struct TextRange {
    tree: Tree,
    owner: i32,
    bytes: Mutex<Range<usize>>,
}

fn range(tree: &Tree, owner: i32, bytes: Range<usize>) -> ITextRangeProvider {
    TextRange {
        tree: tree.clone(),
        owner,
        bytes: Mutex::new(bytes),
    }
    .into()
}

fn ranges(items: &[ITextRangeProvider]) -> Result<*mut SAFEARRAY> {
    unsafe {
        let arr = SafeArrayCreateVector(VT_UNKNOWN, 0, items.len() as u32);
        if arr.is_null() {
            return Err(Error::from_hresult(E_OUTOFMEMORY));
        }
        for (index, item) in items.iter().enumerate() {
            if let Err(e) = SafeArrayPutElement(arr, &(index as i32), item.as_raw()) {
                let _ = SafeArrayDestroy(arr);
                return Err(e);
            }
        }
        Ok(arr)
    }
}

fn unsupported() -> Error {
    Error::from_hresult(HRESULT(UIA_E_INVALIDOPERATION as i32))
}

impl ITextProvider2_Impl for Child_Impl {
    fn RangeFromAnnotation(&self, _: Ref<IRawElementProviderSimple>) -> Result<ITextRangeProvider> {
        // Plain-text editors have no annotation children.
        Err(invalid())
    }

    fn GetCaretRange(&self, active: *mut BOOL) -> Result<ITextRangeProvider> {
        if active.is_null() {
            return Err(Error::from_hresult(E_POINTER));
        }
        let node = self.node()?;
        let editor = node.editor.as_ref().ok_or_else(unavailable)?;
        let at = grapheme_boundary(node.text().ok_or_else(unavailable)?, editor.caret, false);
        // The snapshot folds native focus and active-window state together.
        unsafe { active.write(node.focus.into()) };
        Ok(range(&self.tree, self.id, at..at))
    }
}

impl ITextProvider_Impl for Child_Impl {
    fn GetSelection(&self) -> Result<*mut SAFEARRAY> {
        let editor = self.node()?.editor.ok_or_else(invalid)?;
        ranges(&[range(&self.tree, self.id, editor.selection.clone())])
    }
    fn GetVisibleRanges(&self) -> Result<*mut SAFEARRAY> {
        let n = self.node()?;
        let Some((clip, _, _)) = clip(&n, &self.tree)? else {
            return ranges(&[]);
        };
        let g = &n.editor.as_ref().ok_or_else(invalid)?.geometry;
        let text = n.text().ok_or_else(invalid)?;
        let a = g.at(text, clip.left, clip.top);
        let b = g.at(text, clip.right - 0.01, clip.bottom - 0.01);
        ranges(&[range(&self.tree, self.id, a.min(b)..a.max(b))])
    }
    fn RangeFromChild(&self, _: Ref<IRawElementProviderSimple>) -> Result<ITextRangeProvider> {
        Err(invalid())
    }
    fn RangeFromPoint(&self, point: &UiaPoint) -> Result<ITextRangeProvider> {
        let n = self.node()?;
        let view = self.tree.bounds(None)?;
        let geometry = &n.editor.as_ref().ok_or_else(invalid)?.geometry;
        let at = geometry.at(
            n.text().ok_or_else(invalid)?,
            (point.x - view.left) as f32 / n.scale,
            (point.y - view.top) as f32 / n.scale,
        );
        Ok(range(&self.tree, self.id, at..at))
    }
    fn DocumentRange(&self) -> Result<ITextRangeProvider> {
        let n = self.node()?;
        Ok(range(
            &self.tree,
            self.id,
            0..n.text().ok_or_else(invalid)?.len(),
        ))
    }
    fn SupportedTextSelection(&self) -> Result<SupportedTextSelection> {
        self.node()?;
        Ok(SupportedTextSelection_Single)
    }
}

fn clip(n: &Node, tree: &Tree) -> Result<Option<(crate::element::Rect, f64, f64)>> {
    let origin = tree.bounds(None)?;
    let area = tree.bounds(Some(n.rect))?;
    let mut clip = n.editor.as_ref().ok_or_else(invalid)?.geometry.clip;
    clip.left = clip.left.max((area.left - origin.left) as f32 / n.scale);
    clip.top = clip.top.max((area.top - origin.top) as f32 / n.scale);
    clip.right = clip
        .right
        .min((area.left + area.width - origin.left) as f32 / n.scale);
    clip.bottom = clip
        .bottom
        .min((area.top + area.height - origin.top) as f32 / n.scale);
    Ok(
        (clip.left < clip.right && clip.top < clip.bottom).then_some((
            clip,
            origin.left,
            origin.top,
        )),
    )
}

fn stops(n: &Node, unit: TextUnit) -> Result<Vec<usize>> {
    let text = n.text().ok_or_else(invalid)?;
    let mut stops: Vec<_> = match unit {
        TextUnit_Character => text.grapheme_indices(true).map(|(i, _)| i).collect(),
        TextUnit_Word => text
            .split_word_bound_indices()
            .filter(|(_, s)| !s.trim().is_empty())
            .map(|(i, _)| i)
            .collect(),
        TextUnit_Line => n.editor.as_ref().ok_or_else(invalid)?.geometry.lines(text),
        TextUnit_Paragraph => text.match_indices('\n').map(|(i, _)| i + 1).collect(),
        TextUnit_Document | TextUnit_Page | TextUnit_Format => vec![0],
        _ => return Err(invalid()),
    };
    if stops.first() != Some(&0) {
        stops.insert(0, 0)
    }
    if stops.last() != Some(&text.len()) {
        stops.push(text.len())
    }
    Ok(stops)
}

fn endpoint(r: &Range<usize>, end: TextPatternRangeEndpoint) -> Result<usize> {
    match end {
        TextPatternRangeEndpoint_Start => Ok(r.start),
        TextPatternRangeEndpoint_End => Ok(r.end),
        _ => Err(invalid()),
    }
}

fn unit_range(stops: &[usize], index: usize) -> Range<usize> {
    stops[index]..stops.get(index + 1).copied().unwrap_or(stops[index])
}

impl TextRange_Impl {
    fn current(&self) -> Result<(Node, Range<usize>)> {
        let data = self.tree.data.lock().unwrap();
        let n = data.nodes[data.index(self.owner).ok_or_else(unavailable)?].clone();
        if n.editor.is_none() {
            return Err(unavailable());
        }
        let text = n.text().ok_or_else(unavailable)?;
        let r = self.bytes.lock().unwrap();
        let bounded =
            grapheme_boundary(text, r.start, false)..grapheme_boundary(text, r.end, false);
        Ok((n, bounded))
    }
    fn other(&self, range: Ref<ITextRangeProvider>) -> Result<Range<usize>> {
        let item = range.ok()?.cast_object_ref::<TextRange>()?;
        if item.owner != self.owner || !item.tree.same_instance(&self.tree) {
            return Err(invalid());
        }
        Ok(item.current()?.1)
    }
    fn assign(&self, range: Range<usize>) {
        *self.bytes.lock().unwrap() = range;
    }
    fn assign_endpoint(
        &self,
        r: Range<usize>,
        end: TextPatternRangeEndpoint,
        at: usize,
    ) -> Result<()> {
        self.assign(match end {
            TextPatternRangeEndpoint_Start => at..at.max(r.end),
            TextPatternRangeEndpoint_End => at.min(r.start)..at,
            _ => return Err(invalid()),
        });
        Ok(())
    }
    fn send(&self, request: Request) -> Result<()> {
        let child: IRawElementProviderSimple = self.tree.child(self.owner).into();
        child.cast_object_ref::<super::Child>()?.queue(request)
    }
}

impl ITextRangeProvider_Impl for TextRange_Impl {
    fn Clone(&self) -> Result<ITextRangeProvider> {
        Ok(range(&self.tree, self.owner, self.current()?.1))
    }
    fn Compare(&self, target: Ref<ITextRangeProvider>) -> Result<BOOL> {
        Ok((self.current()?.1 == self.other(target)?).into())
    }
    fn CompareEndpoints(
        &self,
        end: TextPatternRangeEndpoint,
        target: Ref<ITextRangeProvider>,
        other: TextPatternRangeEndpoint,
    ) -> Result<i32> {
        let a = endpoint(&self.current()?.1, end)?;
        let b = endpoint(&self.other(target)?, other)?;
        Ok(a.cmp(&b) as i32)
    }
    fn ExpandToEnclosingUnit(&self, unit: TextUnit) -> Result<()> {
        let (n, r) = self.current()?;
        let marks = stops(&n, unit)?;
        let index = marks
            .partition_point(|p| *p <= r.start)
            .saturating_sub(1)
            .min(marks.len().saturating_sub(2));
        self.assign(unit_range(&marks, index));
        Ok(())
    }
    fn FindAttribute(
        &self,
        id: UIA_TEXTATTRIBUTE_ID,
        value: &VARIANT,
        _: BOOL,
    ) -> Result<ITextRangeProvider> {
        if id == UIA_IsReadOnlyAttributeId
            && bool::try_from(value)? == bool::try_from(&self.GetAttributeValue(id)?)?
        {
            return self.Clone();
        }
        Err(Error::empty())
    }
    fn FindText(
        &self,
        needle: &BSTR,
        backward: BOOL,
        ignorecase: BOOL,
    ) -> Result<ITextRangeProvider> {
        let (n, r) = self.current()?;
        let text = &n.text().ok_or_else(invalid)?[r.clone()];
        let needle = String::from_utf16(needle).map_err(|_| invalid())?;
        if needle.is_empty() {
            return Err(invalid());
        }
        let mut hits = text.char_indices().map(|(i, _)| i).filter_map(|i| {
            let tail = &text[i..];
            let bytes = if ignorecase.as_bool() {
                let mut cursor = tail.chars();
                if !needle.chars().all(|ch| {
                    cursor
                        .next()
                        .is_some_and(|c| c.to_lowercase().eq(ch.to_lowercase()))
                }) {
                    return None;
                }
                tail.len() - cursor.as_str().len()
            } else if tail.starts_with(&needle) {
                needle.len()
            } else {
                return None;
            };
            let start = r.start + grapheme_boundary(text, i, false);
            let end = r.start + grapheme_boundary(text, i + bytes, true);
            Some(start..end)
        });
        let found = if backward.as_bool() {
            hits.next_back()
        } else {
            hits.next()
        }
        .ok_or_else(Error::empty)?;
        Ok(range(&self.tree, self.owner, found))
    }
    fn GetAttributeValue(&self, id: UIA_TEXTATTRIBUTE_ID) -> Result<VARIANT> {
        let (n, _) = self.current()?;
        if id == UIA_IsReadOnlyAttributeId {
            return Ok(n.editor.ok_or_else(invalid)?.policy.read_only.into());
        }
        Ok(unsafe { UiaGetReservedNotSupportedValue()? }.into())
    }
    fn GetBoundingRectangles(&self) -> Result<*mut SAFEARRAY> {
        let (n, r) = self.current()?;
        let Some((clip, x, y)) = clip(&n, &self.tree)? else {
            return doubles(&[]);
        };
        let geometry = &n.editor.as_ref().ok_or_else(invalid)?.geometry;
        let scale = n.scale as f64;
        let mut values = Vec::new();
        for run in geometry.bounds(n.text().ok_or_else(invalid)?, r) {
            let left = run.left.max(clip.left);
            let top = run.top.max(clip.top);
            let right = run.right.min(clip.right);
            let bottom = run.bottom.min(clip.bottom);
            if left < right && top < bottom {
                values.extend([
                    x + left as f64 * scale,
                    y + top as f64 * scale,
                    (right - left) as f64 * scale,
                    (bottom - top) as f64 * scale,
                ]);
            }
        }
        doubles(&values)
    }
    fn GetEnclosingElement(&self) -> Result<IRawElementProviderSimple> {
        self.current()?;
        Ok(self.tree.child(self.owner).into())
    }
    fn GetText(&self, maxlength: i32) -> Result<BSTR> {
        if maxlength < -1 {
            return Err(invalid());
        }
        let (n, r) = self.current()?;
        let text = &n.text().ok_or_else(invalid)?[r];
        let stop = if maxlength < 0 {
            text.len()
        } else {
            utf8_offset(text, maxlength as usize)
        };
        Ok(text[..stop].into())
    }
    fn Move(&self, unit: TextUnit, count: i32) -> Result<i32> {
        let (n, r) = self.current()?;
        if count == 0 {
            return Ok(0);
        }
        let marks = stops(&n, unit)?;
        let last = marks.len().saturating_sub(if r.is_empty() { 1 } else { 2 });
        let from = marks
            .partition_point(|p| *p <= r.start)
            .saturating_sub(1)
            .min(last);
        let target = from.saturating_add_signed(count as isize).min(last);
        self.assign(if r.is_empty() {
            marks[target]..marks[target]
        } else {
            unit_range(&marks, target)
        });
        Ok(target as i32 - from as i32)
    }
    fn MoveEndpointByUnit(
        &self,
        end: TextPatternRangeEndpoint,
        unit: TextUnit,
        count: i32,
    ) -> Result<i32> {
        let (n, r) = self.current()?;
        let origin = endpoint(&r, end)?;
        if count == 0 {
            return Ok(0);
        }
        let marks = stops(&n, unit)?;
        let from = if count > 0 {
            marks.partition_point(|p| *p <= origin) - 1
        } else {
            marks.partition_point(|p| *p < origin)
        };
        let target = from
            .saturating_add_signed(count as isize)
            .min(marks.len() - 1);
        self.assign_endpoint(r, end, marks[target])?;
        Ok(target as i32 - from as i32)
    }
    fn MoveEndpointByRange(
        &self,
        end: TextPatternRangeEndpoint,
        target: Ref<ITextRangeProvider>,
        other: TextPatternRangeEndpoint,
    ) -> Result<()> {
        let at = endpoint(&self.other(target)?, other)?;
        self.assign_endpoint(self.current()?.1, end, at)
    }
    fn Select(&self) -> Result<()> {
        let (node, r) = self.current()?;
        self.send(Request::TextSelection(
            r,
            node.text().ok_or_else(invalid)?.to_owned(),
        ))
    }
    fn AddToSelection(&self) -> Result<()> {
        Err(unsupported())
    }
    fn RemoveFromSelection(&self) -> Result<()> {
        Err(unsupported())
    }
    fn ScrollIntoView(&self, align_top: BOOL) -> Result<()> {
        let (n, range) = self.current()?;
        if n.editor.as_ref().is_some_and(|e| e.policy.multiline) {
            self.send(Request::TextScroll(
                range,
                align_top.as_bool(),
                n.text().ok_or_else(invalid)?.to_owned(),
            ))
        } else {
            self.send(Request::Scroll)
        }
    }
    fn GetChildren(&self) -> Result<*mut SAFEARRAY> {
        ranges(&[])
    }
}
