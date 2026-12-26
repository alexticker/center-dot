//! Official Microsoft WinUI 3 `BreadcrumbBar` (`BreadcrumbBar.xaml` &
//! `BreadcrumbBar_themeresources.xaml`).
//!
//! Fidelity guarantees:
//! - Horizontal flex row (`items_center`) with `14px` (`TYPE_BODY` / `LINE_HEIGHT_BODY = 20px`)
//!   default font size via [`breadcrumb_bar`] or explicit size via [`breadcrumb_bar_sized`].
//! - Transparent background across ALL states (`BreadcrumbBarBackgroundBrush = Transparent`;
//!   text-color-only state feedback with no hover/press pill).
//! - Ancestor segments render in `TextFillColorPrimary` at rest, dim to `TextFillColorSecondary`
//!   on hover, and dim to `TextFillColorTertiary` on press (`FontWeight::NORMAL`).
//! - Final/current segment renders in `TextFillColorPrimary` with `FontWeight::NORMAL` and ARIA
//!   `current = Page` semantics (ignores pointer clicks per `BreadcrumbBar.xaml` `LastItem` state).
//! - Segments are separated by `12px` [`SegoeGlyph::ChevronRightMed`] (`U+E974`,
//!   `BreadcrumbBarChevronLeftToRight`) in `TextFillColorPrimary` with `2px` horizontal margins
//!   (`Padding="2,0"`), and each segment uses `1px` horizontal / `3px` vertical padding.
//! - Single-Tab-stop horizontal roving keyboard focus (`Left`/`Right`/`Home`/`End` across all
//!   segments including the focusable last item), ARIA `Navigation` landmark + `Button` roles,
//!   and WinUI 3 [`focus_ring`].

use crate::{
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::focus_ring,
    },
    tokens::{
        CONTROL_CORNER_RADIUS, DURATION_FASTER_MS, FAST_OUT_SLOW_IN, FluentColors,
        LINE_HEIGHT_BODY, TYPE_BODY,
    },
};
use nsh_core::{
    AccessibilityCurrent, AccessibilityState, MouseEvent,
    element::{AdaptiveColor, FontWeight, canvas, color as resolve_color},
    geometry::px,
    keymap::When,
    prelude::*,
};
use std::{cell::RefCell, rc::Rc};

/// Default WinUI 3 `BreadcrumbBar` font size (`14px`, `ControlContentThemeFontSize` / `TYPE_BODY`).
const BREADCRUMB_DEFAULT_FONT_SIZE: f32 = TYPE_BODY;
/// `BreadcrumbBarChevronFontSize = 12` (`BreadcrumbBar_themeresources.xaml`).
const BREADCRUMB_CHEVRON_SIZE: f32 = 12.0;
const BREADCRUMB_CHEVRON_MARGIN_X: f32 = 2.0; // `Padding="2,0"`
const BREADCRUMB_ITEM_PAD_X: f32 = 1.0; // `Padding="1,3"`
const BREADCRUMB_ITEM_PAD_Y: f32 = 3.0;

/// Segment descriptor for [`breadcrumb_bar`] and [`breadcrumb_bar_sized`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BreadcrumbItem {
    pub id: SharedString,
    pub label: SharedString,
}

impl BreadcrumbItem {
    /// Creates a [`BreadcrumbItem`] from an identifier and display label.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// Returns `true` when `index` is the final (current) segment of a `len`-item trail.
#[inline]
fn is_current_segment(index: usize, len: usize) -> bool {
    len > 0 && index + 1 == len
}

/// Resolves WinUI 3 `BreadcrumbBar` item line height (`20px` at default `14px` body size, scaled
/// proportionally for explicit sizes in [`breadcrumb_bar_sized`]).
#[inline]
fn breadcrumb_line_height(font_size: f32) -> f32 {
    if (font_size - TYPE_BODY).abs() < f32::EPSILON {
        LINE_HEIGHT_BODY
    } else {
        (font_size * (LINE_HEIGHT_BODY / TYPE_BODY)).round()
    }
}

/// Resolves WinUI 3 `BreadcrumbBarItem` foreground color (`BreadcrumbBar_themeresources.xaml:8-18`).
#[inline]
fn breadcrumb_foreground(is_current: bool, hovered: bool, pressed: bool) -> AdaptiveColor {
    if is_current {
        FluentColors::text_primary()
    } else if pressed {
        FluentColors::text_tertiary()
    } else if hovered {
        FluentColors::text_secondary()
    } else {
        FluentColors::text_primary()
    }
}

/// Resolves which segment index acts as the single Tab stop for [`breadcrumb_bar`].
#[inline]
fn breadcrumb_roving_stop(
    len: usize,
    focused: Option<usize>,
    last_focused: Option<usize>,
) -> Option<usize> {
    if len == 0 {
        return None;
    }
    if let Some(idx) = focused
        && idx < len
    {
        return Some(idx);
    }
    if let Some(idx) = last_focused
        && idx < len
    {
        return Some(idx);
    }
    Some(0)
}

/// Computes the next focused segment index for horizontal roving keys (`Left`/`Right`/`Home`/`End`),
/// clamping at the ends (`0..len`) across all segments including the last item.
#[inline]
fn breadcrumb_step_index(current: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let cur = current.unwrap_or(0).min(len - 1);
    let next = if delta == isize::MIN {
        0
    } else if delta == isize::MAX {
        len - 1
    } else if delta < 0 {
        cur.saturating_sub(delta.unsigned_abs())
    } else {
        (cur + delta as usize).min(len - 1)
    };
    Some(next)
}

fn breadcrumb_chevron() -> impl IntoElement {
    canvas(move || {
        paint_segoe_glyph(
            SegoeGlyph::ChevronRightMed,
            BREADCRUMB_CHEVRON_SIZE,
            resolve_color(FluentColors::text_primary()),
        )
    })
    .size(px(BREADCRUMB_CHEVRON_SIZE))
    .mx(px(BREADCRUMB_CHEVRON_MARGIN_X))
    .flex_shrink(0.0)
    .pointer_events(PointerEvents::None)
    .accessibility_elements_hidden(true)
}

/// Official WinUI 3 `BreadcrumbBar` at the default `14px` (`TYPE_BODY` / `20px` line height)
/// item font size.
pub fn breadcrumb_bar(
    items: impl Fn() -> Vec<BreadcrumbItem> + 'static,
    on_item_clicked: impl Fn(usize, &BreadcrumbItem) + 'static,
) -> impl IntoElement {
    breadcrumb_bar_sized(items, BREADCRUMB_DEFAULT_FONT_SIZE, on_item_clicked)
}

/// Official WinUI 3 `BreadcrumbBar` with an explicit item font size (in DIPs; defaults to `14.0`
/// via [`breadcrumb_bar`]).
pub fn breadcrumb_bar_sized(
    items: impl Fn() -> Vec<BreadcrumbItem> + 'static,
    font_size: f32,
    on_item_clicked: impl Fn(usize, &BreadcrumbItem) + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let line_height = breadcrumb_line_height(font_size);
    let item_list = computed(items);
    let on_item_clicked = Rc::new(on_item_clicked);

    // Pair each item with a unique `(id, occurrence)` key so surviving segments keep their DOM
    // nodes and keyboard focus when a trail is truncated or extended.
    let keyed_items: Memo<Vec<((SharedString, usize), BreadcrumbItem)>> = computed(move || {
        let list = item_list.get();
        let mut out: Vec<((SharedString, usize), BreadcrumbItem)> = Vec::with_capacity(list.len());
        for item in list {
            let occ = out.iter().filter(|((id, _), _)| *id == item.id).count();
            out.push(((item.id.clone(), occ), item));
        }
        out
    });
    let item_count = computed(move || keyed_items.get().len());

    // Single-Tab-stop roving keyboard focus across all segments (including the last item).
    let focused_idx = signal(Option::<usize>::None);
    let last_focused_idx = signal(Option::<usize>::None);
    let stop_idx = computed(move || {
        breadcrumb_roving_stop(item_count.get(), focused_idx.get(), last_focused_idx.get())
    });

    // Track per-key `ElementRef`s so arrow navigation can focus any mounted segment by index.
    type SegmentRefs = Rc<RefCell<Vec<((SharedString, usize), ElementRef)>>>;
    let segment_refs: SegmentRefs = Rc::new(RefCell::new(Vec::new()));

    // Bind Left/Right/Home/End while any breadcrumb segment holds keyboard focus.
    {
        let segment_refs = Rc::clone(&segment_refs);
        effect(move || {
            if focused_idx.get().is_none() {
                return;
            }
            let opts = KeyOptions {
                when: When::Always,
                repeat: true,
                for_focus: true,
                ..Default::default()
            };
            for (key_name, delta) in [
                ("left", -1_isize),
                ("right", 1_isize),
                ("home", isize::MIN),
                ("end", isize::MAX),
            ] {
                let segment_refs = Rc::clone(&segment_refs);
                on_key_with(key_name, opts, move |_| {
                    let entries = keyed_items.get_untracked();
                    let cur = focused_idx.get_untracked();
                    let Some(next) = breadcrumb_step_index(cur, entries.len(), delta) else {
                        return;
                    };
                    if cur == Some(next) {
                        return;
                    }
                    let target_key = &entries[next].0;
                    let target_ref = segment_refs
                        .borrow()
                        .iter()
                        .find(|(k, _)| k == target_key)
                        .map(|(_, r)| *r);
                    if let Some(node_ref) = target_ref {
                        batch(|| {
                            focused_idx.set(Some(next));
                            last_focused_idx.set(Some(next));
                        });
                        node_ref.focus();
                    }
                });
            }
        });
    }

    view()
        .role(AccessibilityRole::Navigation)
        .label(SharedString::from("Breadcrumb"))
        .flex_row()
        .items_center()
        .min_w(px(0.0))
        .child(each(
            keyed_items,
            |(key, _)| key.clone(),
            move |entry, index| {
                let seg_key = entry.get_untracked().0;
                let node_ref = element_ref();
                segment_refs.borrow_mut().push((seg_key.clone(), node_ref));
                {
                    let segment_refs = Rc::clone(&segment_refs);
                    let seg_key = seg_key.clone();
                    cleanup(move || {
                        segment_refs.borrow_mut().retain(|(k, _)| *k != seg_key);
                    });
                }

                let on_click = Rc::clone(&on_item_clicked);
                let hovered = signal(false);
                let pressed = signal(false);
                let is_current =
                    computed(move || is_current_segment(index.get(), item_count.get()));

                let segment_el = view()
                    .element_ref(&node_ref)
                    .px(px(BREADCRUMB_ITEM_PAD_X))
                    .py(px(BREADCRUMB_ITEM_PAD_Y))
                    .rounded(px(CONTROL_CORNER_RADIUS))
                    .items_center()
                    .justify_center()
                    .bg(AdaptiveColor::TRANSPARENT)
                    .focusable(move || stop_idx.get() == Some(index.get()))
                    .focus_visible(focus_ring)
                    .role(move || {
                        if is_current.get() {
                            AccessibilityRole::None
                        } else {
                            AccessibilityRole::Button
                        }
                    })
                    .accessibility_state(move || {
                        if is_current.get() {
                            AccessibilityState {
                                current: Some(AccessibilityCurrent::Page),
                                ..Default::default()
                            }
                        } else {
                            AccessibilityState::default()
                        }
                    })
                    .on_focus(move || {
                        let idx = index.get_untracked();
                        batch(|| {
                            focused_idx.set(Some(idx));
                            last_focused_idx.set(Some(idx));
                        });
                    })
                    .on_blur(move || {
                        if focused_idx.get_untracked() == Some(index.get_untracked()) {
                            focused_idx.set(None);
                        }
                    })
                    .on_mouse_enter(move |_: &MouseEvent| {
                        if !is_current.get_untracked() {
                            hovered.set(true);
                        }
                    })
                    .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
                    .on_press_down(move |_: &()| {
                        if !is_current.get_untracked() {
                            pressed.set(true);
                        }
                    })
                    .on_press_up(move |_: &()| pressed.set(false))
                    .on_press(move |_: &()| {
                        // Pointer clicks on the current/last segment are ignored per
                        // `BreadcrumbBar.xaml` `LastItem` state.
                        if !is_current.get_untracked() {
                            let idx = index.get_untracked();
                            let item = entry.get_untracked().1;
                            on_click(idx, &item);
                        }
                    })
                    .child(
                        text(move || entry.get().1.label)
                            .text_size(px(font_size))
                            .line_height(px(line_height))
                            .font_weight(FontWeight::NORMAL)
                            .transition_colors()
                            .duration(DURATION_FASTER_MS)
                            .ease_bezier(x1, y1, x2, y2)
                            .text_color(move || {
                                breadcrumb_foreground(
                                    is_current.get(),
                                    hovered.get(),
                                    pressed.get(),
                                )
                            })
                            .whitespace_nowrap()
                            .pointer_events(PointerEvents::None),
                    );

                let chevron_wrap = view()
                    .flex_row()
                    .items_center()
                    .flex_shrink(0.0)
                    .style_when(move || is_current.get(), |s| s.hidden())
                    .child(breadcrumb_chevron());

                view()
                    .flex_row()
                    .items_center()
                    .flex_shrink(0.0)
                    .child(segment_el)
                    .child(chevron_wrap)
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breadcrumb_bar_geometry_matches_winui3_xaml() {
        assert_eq!(BREADCRUMB_DEFAULT_FONT_SIZE, 14.0);
        assert_eq!(breadcrumb_line_height(BREADCRUMB_DEFAULT_FONT_SIZE), 20.0);
        assert_eq!(LINE_HEIGHT_BODY, 20.0);
        assert_eq!(BREADCRUMB_CHEVRON_SIZE, 12.0);
        assert_eq!(BREADCRUMB_CHEVRON_MARGIN_X, 2.0);
        assert_eq!(BREADCRUMB_ITEM_PAD_X, 1.0);
        assert_eq!(BREADCRUMB_ITEM_PAD_Y, 3.0);
        assert_eq!(CONTROL_CORNER_RADIUS, 4.0);
        assert_eq!(SegoeGlyph::ChevronRightMed.codepoint(), '\u{E974}');
    }

    #[test]
    fn breadcrumb_foreground_matches_winui3_states() {
        // Ancestor: primary at rest, secondary on hover, tertiary on press.
        assert_eq!(
            breadcrumb_foreground(false, false, false),
            FluentColors::text_primary()
        );
        assert_eq!(
            breadcrumb_foreground(false, true, false),
            FluentColors::text_secondary()
        );
        assert_eq!(
            breadcrumb_foreground(false, true, true),
            FluentColors::text_tertiary()
        );
        // Current/last segment stays primary regardless of pointer state.
        assert_eq!(
            breadcrumb_foreground(true, false, false),
            FluentColors::text_primary()
        );
        assert_eq!(
            breadcrumb_foreground(true, true, true),
            FluentColors::text_primary()
        );
    }

    #[test]
    fn breadcrumb_roving_stop_and_stepping_cover_all_segments_including_last() {
        assert_eq!(breadcrumb_roving_stop(0, None, None), None);
        assert_eq!(breadcrumb_roving_stop(3, None, None), Some(0));
        assert_eq!(breadcrumb_roving_stop(3, None, Some(2)), Some(2));
        assert_eq!(breadcrumb_roving_stop(3, Some(1), Some(2)), Some(1));
        assert_eq!(breadcrumb_roving_stop(2, Some(2), Some(2)), Some(0));

        // Left/Right clamp at ends and include the last segment (index 2 of 3).
        assert_eq!(breadcrumb_step_index(Some(0), 3, -1), Some(0));
        assert_eq!(breadcrumb_step_index(Some(0), 3, 1), Some(1));
        assert_eq!(breadcrumb_step_index(Some(1), 3, 1), Some(2));
        assert_eq!(breadcrumb_step_index(Some(2), 3, 1), Some(2));
        assert_eq!(breadcrumb_step_index(Some(2), 3, -1), Some(1));
        assert_eq!(breadcrumb_step_index(Some(1), 3, isize::MIN), Some(0));
        assert_eq!(breadcrumb_step_index(Some(0), 3, isize::MAX), Some(2));
        assert_eq!(breadcrumb_step_index(None, 0, 1), None);
    }

    #[test]
    fn current_segment_detection_handles_empty_single_and_nested_paths() {
        assert!(!is_current_segment(0, 0));
        assert!(is_current_segment(0, 1));
        assert!(!is_current_segment(0, 3));
        assert!(!is_current_segment(1, 3));
        assert!(is_current_segment(2, 3));
    }

    #[test]
    fn breadcrumb_item_constructor_preserves_id_and_label() {
        let item = BreadcrumbItem::new("display", "Display");
        assert_eq!(item.id.as_ref(), "display");
        assert_eq!(item.label.as_ref(), "Display");
    }
}
