//! Official Microsoft WinUI 3 `SelectorBar` (`SelectorBar.xaml` &
//! `SelectorBar_themeresources.xaml`) built on `nsh_base::tabs` roving keyboard focus and a
//! GPU-driven sliding bottom selection indicator pill.
//!
//! Fidelity guarantees:
//! - Horizontal row (`py(4px)` bar padding, `0px` item gap) with `MinHeight = 40px` per item,
//!   `12px` horizontal padding, `10px` top / `7px` bottom content padding above the `3px` pill
//!   slot, and `ControlCornerRadius = 4px` focus geometry.
//! - Transparent background across ALL states (`SelectorBarItemBackground* = Transparent`).
//! - Optional `16px` leading [`IconSource`] + `8px` spacing (`SelectorBarItemSpacing`) + `14px`
//!   (`TYPE_BODY` / `LINE_HEIGHT_BODY`) text in `FontWeight::NORMAL` across both unselected and
//!   selected states (zero text-width jitter):
//!   - Rest (unselected & selected): `TextFillColorPrimary`
//!   - Hover (unselected & selected) & selected press: `TextFillColorSecondary`
//!   - Unselected press: `TextFillColorTertiary`
//!   - Disabled: `TextFillColorDisabled`
//! - Fixed centered `16px × 3px` (`radius 1.5px`) `AccentFillColorDefault` bottom indicator pill
//!   (`AccentFillColorDisabled` when the selected item is disabled) animating over `167ms`
//!   (`DURATION_FAST_MS`, `ControlFastOutSlowIn` `(0, 0, 0, 1)`) via `AnimatedValue` +
//!   `bind_translate_x`, respecting Windows Reduce Motion (`reduce_motion()`).
//! - Full WAI-ARIA / UIA `TabList` & `Tab` semantics with Left / Right / Home / End keyboard
//!   navigation (skipping disabled items) and WinUI 3 [`focus_ring`].

use crate::{
    icons::{IconSource, paint_icon},
    primitives::surface::focus_ring,
    tokens::{
        CONTROL_CORNER_RADIUS, CONTROL_PAD_X, DURATION_FAST_MS, DURATION_FASTER_MS,
        FAST_OUT_SLOW_IN, FluentColors, LINE_HEIGHT_BODY, SPACE_S, SPACE_XS, TYPE_BODY,
        bezier_easing,
    },
};
use nsh_base::{tab, tabs};
use nsh_core::{
    MouseEvent,
    element::{AdaptiveColor, FontWeight, canvas, color as resolve_color},
    geometry::{Axis, Bounds, Points, px},
    prelude::*,
};
use std::rc::Rc;

const SELECTOR_BAR_PAD_Y: f32 = SPACE_XS; // 4px (`SelectorBarPadding = 0,4`)
const SELECTOR_BAR_ITEM_GAP: f32 = 0.0; // `StackLayout` default `Spacing = 0`
const SELECTOR_BAR_ITEM_MIN_HEIGHT: f32 = 40.0; // `10 + 20 + 7 + 3` pill row
const SELECTOR_BAR_ITEM_PAD_X: f32 = CONTROL_PAD_X; // 12px (`SelectorBarItemPadding`)
const SELECTOR_BAR_ITEM_PAD_TOP: f32 = 10.0;
const SELECTOR_BAR_ITEM_PAD_BOTTOM: f32 = 7.0;
const SELECTOR_BAR_ICON_SIZE: f32 = 16.0;
const SELECTOR_BAR_ICON_TEXT_GAP: f32 = SPACE_S; // 8px (`SelectorBarItemSpacing`)
const SELECTOR_BAR_PILL_WIDTH: f32 = 16.0; // `SelectorBarItemPillWidth(4) * ScaleX(4)`
const SELECTOR_BAR_PILL_HEIGHT: f32 = 3.0; // `SelectorBarItemPillHeight`
const SELECTOR_BAR_PILL_RADIUS: f32 = SELECTOR_BAR_PILL_HEIGHT * 0.5;

/// Item specification for [`selector_bar`].
#[derive(Clone, Debug, PartialEq)]
pub struct SelectorBarItemSpec<T: Copy + PartialEq + 'static> {
    pub value: T,
    pub label: SharedString,
    pub icon: Option<IconSource>,
    pub disabled: bool,
}

impl<T: Copy + PartialEq + 'static> SelectorBarItemSpec<T> {
    /// Creates an enabled [`SelectorBarItemSpec`] with no leading icon.
    pub fn new(value: T, label: impl Into<SharedString>) -> Self {
        Self {
            value,
            label: label.into(),
            icon: None,
            disabled: false,
        }
    }

    /// Attaches an optional leading `16px` [`IconSource`].
    pub fn with_icon(mut self, icon: IconSource) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Marks this item as disabled.
    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Computes `(pill_x, pill_width)` for item `idx` from measured item widths, centering the fixed
/// `16px` WinUI 3 pill under the active item (clamped to `item_w` for ultra-narrow items).
fn selector_pill_metrics(widths: &[f32], idx: usize) -> Option<(f32, f32)> {
    let item_w = *widths.get(idx)?;
    if item_w <= 0.5 || widths[..idx].iter().any(|&pw| pw <= 0.5) {
        return None;
    }
    let item_x = widths[..idx].iter().sum::<f32>() + idx as f32 * SELECTOR_BAR_ITEM_GAP;
    let pill_w = SELECTOR_BAR_PILL_WIDTH.min(item_w);
    let pill_x = item_x + (item_w - pill_w) * 0.5;
    Some((pill_x, pill_w))
}

/// Resolves WinUI 3 `SelectorBarItem` foreground color across all visual states
/// (`SelectorBar_themeresources.xaml:15-19` & `SelectorBar.xaml:69-149`).
#[inline]
fn selector_item_foreground(
    disabled: bool,
    selected: bool,
    hovered: bool,
    pressed: bool,
) -> AdaptiveColor {
    if disabled {
        FluentColors::text_disabled()
    } else if pressed {
        if selected {
            FluentColors::text_secondary()
        } else {
            FluentColors::text_tertiary()
        }
    } else if hovered {
        FluentColors::text_secondary()
    } else {
        FluentColors::text_primary()
    }
}

fn selector_item_icon(
    source: IconSource,
    disabled: bool,
    is_selected: impl Fn() -> bool + Copy + 'static,
    hovered: Signal<bool>,
) -> impl IntoElement {
    let width = source.width_for_size(SELECTOR_BAR_ICON_SIZE);
    let resting_layer = view()
        .w(px(width))
        .h(px(SELECTOR_BAR_ICON_SIZE))
        .opacity(1.0_f32)
        .group_active(move |s| s.opacity(if disabled { 1.0_f32 } else { 0.0_f32 }))
        .pointer_events(PointerEvents::None)
        .child(
            canvas(move || {
                let color = selector_item_foreground(disabled, is_selected(), hovered.get(), false);
                paint_icon(source, SELECTOR_BAR_ICON_SIZE, resolve_color(color))
            })
            .w(px(width))
            .h(px(SELECTOR_BAR_ICON_SIZE))
            .pointer_events(PointerEvents::None),
        );

    let pressed_layer = view()
        .absolute()
        .inset(px(0.0))
        .w(px(width))
        .h(px(SELECTOR_BAR_ICON_SIZE))
        .opacity(0.0_f32)
        .group_active(move |s| s.opacity(if disabled { 0.0_f32 } else { 1.0_f32 }))
        .pointer_events(PointerEvents::None)
        .child(
            canvas(move || {
                let color = selector_item_foreground(disabled, is_selected(), hovered.get(), true);
                paint_icon(source, SELECTOR_BAR_ICON_SIZE, resolve_color(color))
            })
            .w(px(width))
            .h(px(SELECTOR_BAR_ICON_SIZE))
            .pointer_events(PointerEvents::None),
        );

    view()
        .relative()
        .w(px(width))
        .h(px(SELECTOR_BAR_ICON_SIZE))
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .child(resting_layer)
        .child(pressed_layer)
}

/// Official WinUI 3 horizontal `SelectorBar` with fixed centered `16px × 3px`
/// `AccentFillColorDefault` bottom indicator pill (`167ms` `ControlFastOutSlowIn`, respecting
/// `reduce_motion()`), Left/Right/Home/End keyboard navigation, WinUI 3 [`focus_ring`], and UIA
/// `TabList`/`Tab` roles.
pub fn selector_bar<T: Copy + PartialEq + 'static>(
    items: Vec<SelectorBarItemSpec<T>>,
    selected: impl Fn() -> T + 'static,
    on_change: impl Fn(T) + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let slide_ease = bezier_easing(FAST_OUT_SLOW_IN);
    let current = computed(selected);
    let on_change = Rc::new(on_change);

    let count = items.len();
    let values: Vec<T> = items.iter().map(|i| i.value).collect();
    let disabled_flags: Vec<bool> = items.iter().map(|i| i.disabled).collect();
    let widths = signal(vec![0.0_f32; count]);
    let pill_x = animated_value(0.0_f32);
    let initialized = stored(false);
    let last_target_x = stored(0.0_f32);

    // Animate the fixed 16px × 3px bottom indicator pill whenever selection or measured widths change.
    {
        let values = values.clone();
        effect(move || {
            let active = current.get();
            let ws = widths.get();
            let Some(idx) = values.iter().position(|&v| v == active) else {
                return;
            };
            let Some((target_x, _)) = selector_pill_metrics(&ws, idx) else {
                return;
            };
            if !initialized.get() || reduce_motion() {
                initialized.replace(true);
                last_target_x.replace(target_x);
                pill_x.set(target_x);
            } else if (last_target_x.get() - target_x).abs() > 0.25 {
                last_target_x.replace(target_x);
                let _ = pill_x.timing(target_x, DURATION_FAST_MS, slide_ease);
            }
        });
    }

    let pill_width = {
        let values = values.clone();
        computed(move || {
            let active = current.get();
            let ws = widths.get();
            let Some(idx) = values.iter().position(|&v| v == active) else {
                return 0.0_f32;
            };
            selector_pill_metrics(&ws, idx)
                .map(|(_, w)| w)
                .unwrap_or(0.0)
        })
    };

    let selected_disabled = computed(move || {
        let active = current.get();
        values
            .iter()
            .position(|&v| v == active)
            .and_then(|idx| disabled_flags.get(idx).copied())
            .unwrap_or(false)
    });

    let sliding_pill = view()
        .absolute()
        .left(px(0.0))
        .bottom(px(SELECTOR_BAR_PAD_Y))
        .h(px(SELECTOR_BAR_PILL_HEIGHT))
        .rounded(px(SELECTOR_BAR_PILL_RADIUS))
        .bg(move || {
            if selected_disabled.get() {
                FluentColors::accent_disabled()
            } else {
                FluentColors::accent_default()
            }
        })
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .bind_translate_x(&pill_x)
        .style_with(move |s| {
            let w = pill_width.get();
            if w > 0.5 {
                s.w(px(w)).opacity(1.0)
            } else {
                s.w(px(0.0)).opacity(0.0)
            }
        });

    let mut bar = tabs()
        .orientation(Some(Axis::Horizontal))
        .relative()
        .py(px(SELECTOR_BAR_PAD_Y))
        .flex_row()
        .items_center()
        .gap(px(SELECTOR_BAR_ITEM_GAP));

    for (idx, item) in items.into_iter().enumerate() {
        let value = item.value;
        let disabled = item.disabled;
        let on_change = Rc::clone(&on_change);
        let hovered = signal(false);
        let is_selected = move || current.get() == value;

        let mut content_row = view()
            .flex_row()
            .items_center()
            .justify_center()
            .gap(px(SELECTOR_BAR_ICON_TEXT_GAP))
            .pl(px(SELECTOR_BAR_ITEM_PAD_X))
            .pr(px(SELECTOR_BAR_ITEM_PAD_X))
            .pt(px(SELECTOR_BAR_ITEM_PAD_TOP))
            .pb(px(SELECTOR_BAR_ITEM_PAD_BOTTOM));

        if let Some(icon_src) = item.icon {
            content_row =
                content_row.child(selector_item_icon(icon_src, disabled, is_selected, hovered));
        }

        content_row = content_row.child(
            text(item.label)
                .text_size(px(TYPE_BODY))
                .line_height(px(LINE_HEIGHT_BODY))
                .whitespace_nowrap()
                .font_weight(FontWeight::NORMAL)
                .transition_colors()
                .duration(DURATION_FASTER_MS)
                .ease_bezier(x1, y1, x2, y2)
                .text_color(move || {
                    selector_item_foreground(disabled, is_selected(), hovered.get(), false)
                })
                .group_active(move |s| {
                    s.text_color(move || {
                        selector_item_foreground(disabled, is_selected(), hovered.get(), true)
                    })
                }),
        );

        let pill_slot = view()
            .h(px(SELECTOR_BAR_PILL_HEIGHT))
            .pointer_events(PointerEvents::None);

        let item_el = tab()
            .relative()
            .group()
            .selected(is_selected)
            .disabled(disabled)
            .min_h(px(SELECTOR_BAR_ITEM_MIN_HEIGHT))
            .rounded(px(CONTROL_CORNER_RADIUS))
            .flex_col()
            .items_center()
            .justify_end()
            .bg(AdaptiveColor::TRANSPARENT)
            .focus_visible(focus_ring)
            .on_mouse_enter(move |_: &MouseEvent| {
                if !disabled {
                    hovered.set(true);
                }
            })
            .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
            .on_layout(move |b: &Bounds<Points>| {
                let w = b.size.width.0;
                if w > 0.5 {
                    widths.update(|ws| {
                        if let Some(slot) = ws.get_mut(idx)
                            && (*slot - w).abs() > 0.25
                        {
                            *slot = w;
                        }
                    });
                }
            })
            .on_press(move |_: &()| {
                if !disabled {
                    on_change(value);
                }
            })
            .child(content_row)
            .child(pill_slot);

        bar = bar.child(item_el);
    }

    if count > 0 {
        bar = bar.child(sliding_pill);
    }

    bar
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selector_bar_geometry_matches_winui3_spec() {
        assert_eq!(SELECTOR_BAR_PAD_Y, 4.0);
        assert_eq!(SELECTOR_BAR_ITEM_GAP, 0.0);
        assert_eq!(SELECTOR_BAR_ITEM_MIN_HEIGHT, 40.0);
        assert_eq!(SELECTOR_BAR_ITEM_PAD_X, 12.0);
        assert_eq!(SELECTOR_BAR_ITEM_PAD_TOP, 10.0);
        assert_eq!(SELECTOR_BAR_ITEM_PAD_BOTTOM, 7.0);
        assert_eq!(
            SELECTOR_BAR_ITEM_PAD_TOP
                + LINE_HEIGHT_BODY
                + SELECTOR_BAR_ITEM_PAD_BOTTOM
                + SELECTOR_BAR_PILL_HEIGHT,
            SELECTOR_BAR_ITEM_MIN_HEIGHT
        );
        assert_eq!(CONTROL_CORNER_RADIUS, 4.0);
        assert_eq!(SELECTOR_BAR_ICON_SIZE, 16.0);
        assert_eq!(SELECTOR_BAR_ICON_TEXT_GAP, 8.0);
        assert_eq!(SELECTOR_BAR_PILL_WIDTH, 16.0);
        assert_eq!(SELECTOR_BAR_PILL_HEIGHT, 3.0);
        assert_eq!(SELECTOR_BAR_PILL_RADIUS, 1.5);
        assert_eq!(DURATION_FAST_MS, 167.0);
        assert_eq!(FAST_OUT_SLOW_IN, (0.0, 0.0, 0.0, 1.0));
    }

    #[test]
    fn selector_pill_metrics_centers_fixed_16px_pill() {
        // Three items: 64px, 80px, 56px with 0px gap.
        // Item 0: x=0, w=64 -> centered 16px -> (24, 16)
        // Item 1: x=64, w=80 -> centered 16px -> (96, 16)
        // Item 2: x=144, w=56 -> centered 16px -> (164, 16)
        let widths = [64.0, 80.0, 56.0];
        assert_eq!(selector_pill_metrics(&widths, 0), Some((24.0, 16.0)));
        assert_eq!(selector_pill_metrics(&widths, 1), Some((96.0, 16.0)));
        assert_eq!(selector_pill_metrics(&widths, 2), Some((164.0, 16.0)));
        assert_eq!(selector_pill_metrics(&widths, 3), None);

        // Ultra-narrow item clamps pill width safely to item width.
        assert_eq!(selector_pill_metrics(&[24.0], 0), Some((4.0, 16.0)));
        assert_eq!(selector_pill_metrics(&[12.0], 0), Some((0.0, 12.0)));

        // Unmeasured preceding item yields None until layout completes.
        assert_eq!(selector_pill_metrics(&[0.0, 64.0], 1), None);
        assert_eq!(selector_pill_metrics(&[64.0, 0.0], 1), None);
    }

    #[test]
    fn selector_item_foreground_matches_winui3_states() {
        // Rest: primary for both unselected and selected.
        assert_eq!(
            selector_item_foreground(false, false, false, false),
            FluentColors::text_primary()
        );
        assert_eq!(
            selector_item_foreground(false, true, false, false),
            FluentColors::text_primary()
        );
        // Hover: dims to secondary for both unselected and selected.
        assert_eq!(
            selector_item_foreground(false, false, true, false),
            FluentColors::text_secondary()
        );
        assert_eq!(
            selector_item_foreground(false, true, true, false),
            FluentColors::text_secondary()
        );
        // Press: tertiary when unselected, secondary when selected.
        assert_eq!(
            selector_item_foreground(false, false, true, true),
            FluentColors::text_tertiary()
        );
        assert_eq!(
            selector_item_foreground(false, true, true, true),
            FluentColors::text_secondary()
        );
        // Disabled overrides all states.
        assert_eq!(
            selector_item_foreground(true, true, true, true),
            FluentColors::text_disabled()
        );
    }

    #[test]
    fn selector_bar_item_spec_builders_preserve_fields() {
        let icon = IconSource::path("M2 2H18V18H2Z");
        let spec = SelectorBarItemSpec::new(2u8, "Recent")
            .with_icon(icon)
            .with_disabled(true);
        assert_eq!(spec.value, 2u8);
        assert_eq!(spec.label.as_ref(), "Recent");
        assert_eq!(spec.icon, Some(icon));
        assert!(spec.disabled);
    }
}
