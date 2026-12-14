//! Keyed list and grid virtualization. All long-distance offsets stay in f64.
//! Only the small coordinates passed to the renderer are rounded to f32.
use crate::{Element, Key, draw::rect_f, input::ScrollOffset, uia::Container};
use std::collections::{HashMap, VecDeque};

const BLOCK: usize = 64;

/// Measured heights are sparse. A Fenwick tree over blocks stores the
/// corrections relative to the estimated extent, not a prefix per item.
struct Heights {
    count: usize,
    estimate: f64,
    blocks: HashMap<usize, Box<[f32; BLOCK]>>,
    corrections: HashMap<usize, f64>,
}

impl Heights {
    fn new(count: usize, estimate: f32) -> Self {
        Self {
            count,
            estimate: estimate as f64,
            blocks: HashMap::new(),
            corrections: HashMap::new(),
        }
    }
    fn get(&self, row: usize) -> Option<f32> {
        let height = self.blocks.get(&(row / BLOCK))?[row % BLOCK];
        (height > 0.).then_some(height)
    }
    fn update(&mut self, row: usize, height: f32) {
        let block = row / BLOCK;
        let values = self
            .blocks
            .entry(block)
            .or_insert_with(|| Box::new([0.; BLOCK]));
        let old = std::mem::replace(&mut values[row % BLOCK], height);
        let value = |h| if h == 0. { self.estimate } else { h as f64 };
        let diff = value(height) - value(old);
        if diff != 0. {
            let mut i = block + 1;
            while i <= self.count.div_ceil(BLOCK) {
                *self.corrections.entry(i).or_default() += diff;
                i += i & i.wrapping_neg();
            }
        }
    }
    fn top(&self, row: usize) -> f64 {
        let mut block = row / BLOCK;
        let mut height = row as f64 * self.estimate;
        if let Some(values) = self.blocks.get(&block) {
            for &value in &values[..row % BLOCK] {
                if value > 0. {
                    height += value as f64 - self.estimate;
                }
            }
        }
        while block > 0 {
            height += self.corrections.get(&block).copied().unwrap_or_default();
            block &= block - 1;
        }
        height
    }
    fn at(&self, y: f64) -> usize {
        // Descend the block Fenwick tree once. No row-by-row search over
        // unvisited blocks, nor a prefix sum for each binary-search probe.
        let full = self.count / BLOCK;
        let mut step = full.next_power_of_two();
        let mut block = 0;
        let mut remaining = y.max(0.);
        while step > 0 {
            let candidate = block + step;
            if candidate <= full {
                let distance = (step * BLOCK) as f64 * self.estimate
                    + self
                        .corrections
                        .get(&candidate)
                        .copied()
                        .unwrap_or_default();
                if distance <= remaining {
                    remaining -= distance;
                    block = candidate;
                }
            }
            step >>= 1;
        }
        let first = block * BLOCK;
        let last = self.count.saturating_sub(1);
        let Some(rows) = self.blocks.get(&block) else {
            return first
                .saturating_add((remaining / self.estimate) as usize)
                .min(last);
        };
        for (index, &height) in rows.iter().enumerate() {
            remaining -= if height > 0. {
                f64::from(height)
            } else {
                self.estimate
            };
            if remaining < 0. {
                return (first + index).min(last);
            }
        }
        (first + BLOCK - 1).min(last)
    }
}

struct Row<T> {
    first: usize,
    height: f32,
    items: Vec<T>,
}

/// State for [Element::items_repeater]. Keep this alongside the data source.
/// The row estimate is used for unvisited rows only. Call [Self::remap] after
/// reordering the source. Realized rows measure in their current environment.
/// Use [Self::invalidate] for offscreen size changes known to the data source.
pub struct ItemsRepeater {
    count: usize,
    columns: usize,
    heights: Heights,
    text_scale: f32,
    width: f32,
    height: f32,
    offset: ScrollOffset,
    revision: u64,
    // Anchor and neighbours survive insertions and deletion of the anchor.
    bookmark: [Option<u64>; 3],
    reveal: Option<usize>,
}

impl ItemsRepeater {
    pub fn new(count: usize, estimated_height: f32) -> Self {
        assert!(estimated_height.is_finite() && estimated_height > 0.);
        Self {
            count,
            columns: 1,
            heights: Heights::new(count, estimated_height),
            text_scale: crate::style::text_scale(),
            width: 0.,
            height: 0.,
            offset: ScrollOffset::default(),
            revision: 0,
            bookmark: [None; 3],
            reveal: None,
        }
    }
    pub fn len(&self) -> usize {
        self.count
    }
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
    pub fn extent(&self) -> f64 {
        self.heights.top(self.heights.count)
    }
    pub fn offset(&self) -> f64 {
        self.offset.get()
    }

    /// First visible item and the number of DIPs scrolled into its row.
    pub fn anchor(&self) -> Option<(usize, f64)> {
        if self.is_empty() {
            return None;
        }
        let row = self.heights.at(self.offset());
        Some((row * self.columns, self.offset() - self.heights.top(row)))
    }
    fn reset(&mut self, anchor: (usize, f64)) {
        self.heights = Heights::new(
            self.count.div_ceil(self.columns),
            self.heights.estimate as f32,
        );
        let row = anchor.0.min(self.count.saturating_sub(1)) / self.columns;
        self.offset.set(self.heights.top(row) + anchor.1);
    }
    /// In grid mode a row takes the height of its tallest cell.
    pub fn set_columns(&mut self, columns: usize) {
        let columns = columns.max(1);
        if self.columns != columns {
            let anchor = self.anchor().unwrap_or_default();
            self.columns = columns;
            self.reset(anchor);
        }
    }
    /// Resolve a stable ID to its new index. Only the anchor and adjacent
    /// keys are queried; the repeater never searches a million-row source.
    pub fn remap(&mut self, count: usize, mut locate: impl FnMut(u64) -> Option<usize>) {
        let (previous, within) = self.anchor().unwrap_or_default();
        let anchor = self
            .bookmark
            .iter()
            .flatten()
            .find_map(|&key| locate(key).filter(|&i| i < count));
        self.count = count;
        self.revision = self.revision.wrapping_add(1);
        self.reveal = None;
        self.reset((anchor.unwrap_or(previous), within));
    }
    pub fn invalidate(&mut self, index: usize) {
        let row = index / self.columns;
        if self.heights.get(row).is_some() {
            let (first, within) = self.anchor().unwrap_or_default();
            self.heights.update(row, 0.);
            self.offset
                .set(self.heights.top(first / self.columns) + within);
        }
    }
    /// Drop widths, font-dependent measurements and cached heights together.
    pub fn remeasure(&mut self) {
        self.reset(self.anchor().unwrap_or_default());
    }
    pub fn scroll_to(&mut self, offset: f64) {
        self.reveal = None;
        self.offset
            .set(offset.min((self.extent() - self.height as f64).max(0.)));
    }
    /// Reveal on the next layout, using the item's measured height.
    pub fn reveal(&mut self, index: usize) -> bool {
        if index >= self.count {
            return false;
        }
        self.reveal = Some(index);
        true
    }
    /// Map Win32 arrows, Page Up/Down and Home/End to an item index.
    pub fn navigate(&mut self, at: usize, key: u32) -> Option<usize> {
        let last = self.count.checked_sub(1)?;
        let at = at.min(last);
        let top = self.heights.top(at / self.columns);
        let page = self.height as f64;
        let next = match key {
            36 => 0,
            35 => last,
            37 if self.columns > 1 => at.saturating_sub(1),
            39 if self.columns > 1 => at.saturating_add(1),
            38 => at.saturating_sub(self.columns),
            40 => at.saturating_add(self.columns),
            33 => (self.heights.at(top - page) * self.columns).min(at.saturating_sub(self.columns)),
            34 => (self.heights.at(top + page) * self.columns).max(at.saturating_add(self.columns)),
            _ => return None,
        }
        .min(last);
        self.reveal(next);
        Some(next)
    }

    fn layout<T>(
        &mut self,
        width: f32,
        height: f32,
        key: impl Fn(usize) -> u64,
        mut item: impl FnMut(usize) -> T,
        mut measure: impl FnMut(&T, f32) -> f32,
    ) -> (f32, VecDeque<Row<T>>) {
        self.height = height;
        let text_scale = crate::style::text_scale();
        if self.width != width || self.text_scale != text_scale {
            self.width = width;
            self.text_scale = text_scale;
            self.remeasure();
        }
        let mut rows = VecDeque::new();
        if self.is_empty() || width <= 0. || height <= 0. {
            self.bookmark = [None; 3];
            self.offset.set(0.);
            return (0., rows);
        }
        let cell = width / self.columns as f32;
        let viewport = height as f64;
        let max = (self.extent() - viewport).max(0.);
        let old = self.offset().min(max);
        // Keep the end pinned even when the last rows are taller than their
        // estimates. Centering on the old offset would leave a moving thumb.
        let reveal = self.reveal.take().map(|i| i / self.columns);
        let pin_end = reveal.is_none() && max > 0. && self.offset() >= max;
        let target = reveal.or_else(|| pin_end.then_some(self.heights.count - 1));
        let row = target.unwrap_or_else(|| self.heights.at(old));
        let top = self.heights.top(row);
        let count = self.heights.count;
        let mut build = |idx: usize| {
            let first = idx * self.columns;
            let end = self.count.min(first.saturating_add(self.columns));
            let items: Vec<T> = (first..end).map(&mut item).collect();
            // Keep prefix sums for unmounted rows. A realized declaration may
            // have changed height without a width or data source change, e.g.
            // a signal-driven expander or an asynchronously loaded image.
            let height = items
                .iter()
                .map(|v| measure(v, cell))
                .filter(|v| v.is_finite())
                .fold(1., f32::max);
            if self.heights.get(idx) != Some(height) {
                self.heights.update(idx, height);
            }
            Row {
                first,
                height,
                items,
            }
        };
        let anchor = build(row);
        let h = anchor.height as f64;
        let mut y = if pin_end {
            viewport - h
        } else if target.is_some() {
            (top - old).clamp(0., (viewport - h).max(0.))
        } else {
            (top - old).max(-h)
        };
        let mut bottom = y + h;
        rows.push_back(anchor);
        let mut next = row + 1;
        while bottom < viewport && next < count {
            let line = build(next);
            bottom += line.height as f64;
            rows.push_back(line);
            next += 1;
        }
        if next == count && bottom < viewport {
            y += viewport - bottom;
        } else if next < count {
            // One extra row lets Tab reach the next item without a jump.
            rows.push_back(build(next));
        }
        let mut first = row;
        while y > 0. && first > 0 {
            first -= 1;
            let line = build(first);
            y -= line.height as f64;
            rows.push_front(line);
        }
        y = y.min(0.);
        if first > 0 {
            first -= 1;
            let before = build(first);
            y -= before.height as f64;
            rows.push_front(before);
        }
        self.offset.set(self.heights.top(first) - y);
        let (index, _) = self.anchor().unwrap();
        self.bookmark = [
            Some(key(index)),
            (index + 1 < self.count).then(|| key(index + 1)),
            index.checked_sub(1).map(key),
        ];
        (y as f32, rows)
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Build only the viewport and one overscan row on either side. Item IDs
    /// must be unique and stable when the source is reordered.
    pub fn items_repeater(
        key: impl Into<Key>,
        name: &'a str,
        state: &'a mut ItemsRepeater,
        key_of: impl Fn(usize) -> u64 + 'a,
        item: impl FnMut(usize) -> Self + 'a,
    ) -> Self {
        let key = key.into();
        let height = state.extent().min(320.) as f32;
        Self::empty()
            .scope(move |_, ui, r| {
                let w = (r.right - r.left).max(0.);
                let h = (r.bottom - r.top).max(0.);
                ui.group_scope(key, name, Container::List, |ui| {
                    let mut item = item;
                    let (mut y, rows) = state.layout(
                        w,
                        h,
                        &key_of,
                        |index| {
                            let el = item(index);
                            let parent = crate::input::mount::Parent::of(ui.input.parent).child(
                                ui.input,
                                crate::runtime::Identity::Region(Key("item", key_of(index))),
                            );
                            el.prepare_under(ui.input, parent);
                            el
                        },
                        |el, width| el.height_for(width),
                    );
                    let width = w / state.columns as f32;
                    let limit = (state.extent() - h as f64).max(0.);
                    ui.input.virtual_collection(state.len(), state.revision);
                    ui.scroll_scope(r, &state.offset, limit, |ui| {
                        ui.viewport(r.left, r.top, r, |ui| {
                            for row in rows {
                                for (column, el) in row.items.into_iter().enumerate() {
                                    let index = row.first + column;
                                    let cursor = ui.input.cursor();
                                    let slot = rect_f(column as f32 * width, y, width, row.height);
                                    ui.keyed(Key("item", key_of(index)), |ui| el.present(ui, slot));
                                    if cursor < ui.input.cursor() {
                                        ui.input.virtual_row(index, cursor);
                                    }
                                }
                                y += row.height;
                            }
                        });
                    });
                });
            })
            .sized(200., height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_prefix_sums_match_explicit_rows_after_edits() {
        let mut h = Heights::new(300, 32.);
        let mut source = [32.; 300];
        for i in [0, 299, 104, 128, 63, 64, 103, 64] {
            let value = source[i] + (i % 9 + 1) as f32;
            source[i] = value;
            h.update(i, value);
            let mut sum = 0.;
            for (row, &height) in source.iter().enumerate() {
                assert_eq!(h.top(row), sum);
                assert_eq!(h.at(sum + 1.), row);
                sum += height as f64;
            }
            assert_eq!(h.top(300), sum);
        }
    }

    #[test]
    fn million_rows_materialize_only_the_window_and_keep_anchors() {
        let mut r = ItemsRepeater::new(1_000_000, 36.);
        let h = |i: &usize, _| if i.is_multiple_of(2) { 32. } else { 58. };
        let mut built = 0;
        for index in [0, 999_999, 345_678] {
            assert!(r.reveal(index));
            let (mut y, visible) = r.layout(
                310.,
                200.,
                |i| i as u64,
                |i| {
                    built += 1;
                    i
                },
                h,
            );
            let mut found = false;
            for line in visible {
                if line.first == index {
                    found = true;
                    assert!(y >= 0. && y + line.height <= 200.);
                }
                y += line.height;
            }
            assert!(found);
        }
        assert!(built < 30);
        assert!(r.heights.blocks.len() < 7);
        let old = r.anchor().unwrap();
        r.remap(1_000_001, |id| Some(id as usize + 1));
        r.layout(200., 200., |i| i.saturating_sub(1) as u64, |i| i, h);
        assert_eq!(r.anchor(), Some((old.0 + 1, old.1)));
        r.remap(1_000_000, |id| {
            (id as usize != old.0).then_some(id as usize)
        });
        r.layout(200., 200., |i| i as u64, |i| i, h);
        assert_eq!(r.anchor().unwrap().0, old.0 + 1);
    }

    #[test]
    fn estimated_end_and_font_changes_keep_the_last_row_visible() {
        let mut r = ItemsRepeater::new(1_000_000, 15.);
        r.scroll_to(f64::INFINITY);
        let mut show = |scale| {
            crate::style::with_text_scale(scale, || {
                let (top, rows) = r.layout(220., 200., |i| i as u64, |i| i, |_, _| 30. * scale);
                assert_eq!(rows.back().unwrap().first, 999_999);
                assert_eq!(rows.back().unwrap().height, 30. * scale);
                assert_eq!(top + rows.iter().map(|row| row.height).sum::<f32>(), 200.);
            })
        };
        show(1.);
        show(1.5);
    }

    #[test]
    fn end_anchor_allows_scrolling_inside_an_oversize_last_row() {
        let mut rows = ItemsRepeater::new(1, 200.);
        rows.layout(200., 100., |i| i as u64, |i| i, |_, _| 200.);
        rows.scroll_to(100.);
        for h in [200., 270., 130.] {
            let (y, _) = rows.layout(200., 100., |i| i as u64, |i| i, |_, _| h);
            assert_eq!(y, 100. - h);
            assert_eq!(rows.offset(), f64::from(h - 100.));
        }
        assert!(rows.reveal(0));
        assert_eq!(
            rows.layout(200., 100., |i| i as u64, |i| i, |_, _| 130.).0,
            0.
        );
    }

    #[test]
    fn stable_width_still_tracks_the_new_tallest_cell() {
        let mut r = ItemsRepeater::new(13, 32.);
        r.set_columns(3);
        let key = |i: usize| i as u64;
        let (_, rows) = r.layout(
            330.,
            90.,
            key,
            |i| i,
            |&i, w| {
                assert_eq!(w, 110.);
                (30 + i % 3) as f32
            },
        );
        assert_eq!(rows[0].height, 32.);
        let (_, rows) = r.layout(
            330.,
            90.,
            key,
            |i| i,
            |&i, _| if i == 1 { 68. } else { 32. },
        );
        assert_eq!(rows[0].height, 68.);
        assert_eq!(r.heights.top(1), 68.);
        assert_eq!(r.navigate(1, 40), Some(4));
        assert_eq!(r.navigate(4, 35), Some(12));
        assert_eq!(r.navigate(12, 37), Some(11));
        assert!(!r.reveal(13));
        r.remap(0, |_| None);
        assert!(
            r.layout(330., 90., key, |i| i, |_, _| unreachable!())
                .1
                .is_empty()
        );
        assert_eq!(r.anchor(), None);
    }
}
