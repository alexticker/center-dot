//! Official Microsoft WinUI 3 `TabView` (`TabView.xaml` & `TabView_themeresources.xaml`)
//! styled for Windows 11 desktop tabs over Mica.
//!
//! Fidelity guarantees:
//! - Windows 11 tab strip (`TAB_ITEM_HEIGHT = 32px`, `8px` top strip inset = `40px` total strip
//!   height, `8px` top-left / top-right rounded active tab with `4px` outward bottom quarter-arc
//!   fillets in opaque `SolidBackgroundFillColorTertiary` and `1px` `CardStrokeColorDefault`
//!   border seamlessly meeting the `SolidBackgroundFillColorTertiary` content body below).
//! - Inactive tabs transparent at rest, `LayerOnMicaBaseAltFillColorSecondary` on hover,
//!   `LayerOnMicaBaseAltFillColorDefault` on press, with `1px × 16px` `DividerStrokeColorDefault`
//!   right-edge overlay hairlines between adjacent inactive (non-hovered) tabs and before `+`.
//! - Equal-width tab sizing (`TabWidthMode::Equal`: `100px`–`240px`) clipped cleanly inside an
//!   `overflow_hidden()` viewport with WinUI 3 `32×24` `◀` (`ScrollDecreaseButton`, `U+EDD9`) and
//!   `▶` (`ScrollIncreaseButton`, `U+EDDA`) buttons shown whenever tabs overflow, smooth `167ms`
//!   `FAST_OUT_SLOW_IN` horizontal scrolling (`0ms` under `reduce_motion()`), wheel scrolling,
//!   automatic scroll-into-view on add/select, and a cleanly docked `+` button with zero overlap.
//! - Each tab hosts an optional `16px` [`IconSource`] (`10px` right margin, dimming to
//!   `TextFillColorTertiary` on inactive press), single-line truncated `12px` (`TYPE_CAPTION`)
//!   title (`FontWeight::SEMIBOLD` & `TextFillColorPrimary` when active, `FontWeight::NORMAL` &
//!   `TextFillColorSecondary` when inactive), and optional `32×24` (`ml(4px)`) subtle close button
//!   (`IsTabStop="False"` via `.focusable(false)`) using [`SegoeGlyph::ChromeClose`].
//! - Trailing `32×24` subtle `+` button bottom-aligned (`pl(3px).pb(3px)`) using
//!   [`SegoeGlyph::Add`] when `on_add` is supplied.
//! - Keyed tab reconciliation (`nsh_core::each`) eliminating full-strip remounts and 1-frame blank
//!   chrome flashes on add/close, plus `Ctrl+F4` close, `Ctrl+Tab` / `Ctrl+Shift+Tab` cycle,
//!   middle-click close, WAI-ARIA / UIA `TabList`/`Tab`/`TabPanel` semantics, and [`focus_ring`].

use crate::{
    icons::{IconSource, paint_icon},
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::{focus_ring, paint_corner_chrome},
    },
    tokens::{
        CONTROL_CORNER_RADIUS, DURATION_FAST_MS, DURATION_FASTER_MS, FAST_OUT_SLOW_IN,
        FluentColors, OVERLAY_CORNER_RADIUS, SPACE_S, SPACE_XS, STROKE_THIN, TAB_ITEM_HEIGHT,
        TYPE_CAPTION, bezier_easing,
    },
};
use nsh_base::{button, tab, tabs as base_tabs};
use nsh_core::{
    AuxClickButton, AuxClickEvent, MouseEvent, WheelEvent,
    canvas::FillRule,
    color::Hsla,
    element::{AdaptiveColor, FontWeight, Painter, canvas, color as resolve_color},
    geometry::{Axis, Bounds, Corners, Points, px},
    keymap::When,
    prelude::*,
};
use std::{
    cell::{Cell, RefCell},
    f32::consts::{FRAC_PI_2, PI},
    rc::Rc,
};

const TAB_STRIP_TOP_INSET: f32 = SPACE_S; // 8px (`TabViewHeaderPadding = 0,8,0,0` -> 40px total)
const TAB_STRIP_EDGE_INSET: f32 = SPACE_XS; // 4px
const TAB_ITEM_MIN_WIDTH: f32 = 100.0; // `TabViewItemMinWidth`
const TAB_ITEM_MAX_WIDTH: f32 = 240.0; // `TabViewItemMaxWidth`
const TAB_BOTTOM_FILLET_RADIUS: f32 = CONTROL_CORNER_RADIUS; // 4px outward bottom quarter-arc
const TAB_ICON_SIZE: f32 = 16.0; // `TabViewItemHeaderIconSize`
const TAB_ICON_MARGIN_RIGHT: f32 = 10.0; // `TabViewItemHeaderIconMargin = 0,0,10,0`
const TAB_PAD_LEFT: f32 = SPACE_S; // 8px
const TAB_PAD_RIGHT: f32 = SPACE_S; // 8px
const TAB_PAD_RIGHT_CLOSABLE: f32 = SPACE_XS; // 4px (`TabViewItemHeaderPaddingWithCloseButton`)
const TAB_PAD_Y: f32 = 3.0; // `TabContainer.Padding = 8,3,4,3` / `8,3,8,3`
const TAB_SEPARATOR_HEIGHT: f32 = 16.0; // `TabViewItemSeparatorMargin = 0,8,0,8` -> 32 - 16
const TAB_CLOSE_BUTTON_WIDTH: f32 = 32.0; // `TabViewItemHeaderCloseButtonWidth`
const TAB_CLOSE_BUTTON_HEIGHT: f32 = 24.0; // `TabViewItemHeaderCloseButtonHeight`
const TAB_CLOSE_BUTTON_MARGIN_LEFT: f32 = SPACE_XS; // 4px
const TAB_CLOSE_GLYPH_SIZE: f32 = 12.0; // `TabViewItemHeaderCloseFontSize`
const TAB_ADD_BUTTON_WIDTH: f32 = 32.0; // `TabViewItemAddButtonWidth`
const TAB_ADD_BUTTON_HEIGHT: f32 = 24.0; // `TabViewItemAddButtonHeight`
const TAB_ADD_BUTTON_PAD_LEFT: f32 = 3.0; // `TabView.xaml:37-39` (`Padding="3,0,0,3"`)
const TAB_ADD_BUTTON_PAD_BOTTOM: f32 = 3.0;
const TAB_ADD_GLYPH_SIZE: f32 = 12.0; // `TabViewItemAddButtonFontSize`
const TAB_SCROLL_BUTTON_WIDTH: f32 = 32.0; // `TabViewItemScrollButtonWidth`
const TAB_SCROLL_BUTTON_HEIGHT: f32 = 24.0; // `TabViewItemScrollButtonHeight`
const TAB_SCROLL_GLYPH_SIZE: f32 = 8.0; // `TabViewItemScrollButonFontSize`
const TAB_SCROLL_LEFT_PAD_LEFT: f32 = 8.0; // `TabViewItemLeftScrollButtonContainerPadding = 8,0,3,3`
const TAB_SCROLL_LEFT_PAD_RIGHT: f32 = 3.0;
const TAB_SCROLL_RIGHT_PAD_LEFT: f32 = 3.0; // `TabViewItemRightScrollButtonContainerPadding = 3,0,8,3`
const TAB_SCROLL_RIGHT_PAD_RIGHT: f32 = 8.0;
const TAB_SCROLL_BUTTON_PAD_BOTTOM: f32 = 3.0;
const TAB_SCROLL_LEFT_SLOT_WIDTH: f32 =
    TAB_SCROLL_LEFT_PAD_LEFT + TAB_SCROLL_BUTTON_WIDTH + TAB_SCROLL_LEFT_PAD_RIGHT; // 43px
const TAB_SCROLL_RIGHT_SLOT_WIDTH: f32 =
    TAB_SCROLL_RIGHT_PAD_LEFT + TAB_SCROLL_BUTTON_WIDTH + TAB_SCROLL_RIGHT_PAD_RIGHT; // 43px
const TAB_SCROLL_STEP: f32 = 120.0; // ~1 tab click step on `◀` / `▶`
const TAB_SCROLL_WHEEL_LINE_PX: f32 = 40.0;
const TAB_SCROLL_EPSILON: f32 = 0.5;
const TAB_SCROLL_ANIM_MS: f32 = DURATION_FAST_MS; // 167ms `FAST_OUT_SLOW_IN`
const TAB_STRIP_TOTAL_HEIGHT: f32 = TAB_STRIP_TOP_INSET + TAB_ITEM_HEIGHT; // 40px

/// Tab descriptor for [`tab_view`].
#[derive(Clone, Debug, PartialEq)]
pub struct TabItemSpec<T: Copy + PartialEq + 'static> {
    pub id: T,
    pub title: SharedString,
    pub icon: Option<IconSource>,
    pub closable: bool,
}

impl<T: Copy + PartialEq + 'static> TabItemSpec<T> {
    /// Creates a closable [`TabItemSpec`] with no leading icon.
    pub fn new(id: T, title: impl Into<SharedString>) -> Self {
        Self {
            id,
            title: title.into(),
            icon: None,
            closable: true,
        }
    }

    /// Attaches an optional leading `16px` [`IconSource`].
    pub fn with_icon(mut self, icon: IconSource) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets whether the tab displays a subtle `32×24` close button.
    pub fn with_closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }
}

/// Returns `true` when the `1px × 16px` `DividerStrokeColorDefault` right-edge separator overlay
/// inside tab `idx` should be visible:
/// - Hidden on the active tab or any hovered tab.
/// - Between two tabs: visible unless the next tab (`idx + 1`) is active or hovered.
/// - On the last tab (`idx + 1 == count`): visible when `has_add_button` is `true` (separating the
///   last inactive, non-hovered tab from the `+` button per `TabView.cpp:217-227, 824`).
fn should_show_separator(
    idx: usize,
    count: usize,
    selected_idx: Option<usize>,
    hovered_idx: Option<usize>,
    has_add_button: bool,
) -> bool {
    if idx >= count || selected_idx == Some(idx) || hovered_idx == Some(idx) {
        return false;
    }
    let next = idx + 1;
    if next < count {
        selected_idx != Some(next) && hovered_idx != Some(next)
    } else {
        has_add_button
    }
}

/// Resolves foreground color for tab icon and title text across selection and press states
/// (`TabView_themeresources.xaml:17` — inactive pressed dims to `TextFillColorTertiary`).
#[inline]
fn tab_item_foreground(selected: bool, pressed: bool) -> AdaptiveColor {
    if selected {
        FluentColors::text_primary()
    } else if pressed {
        FluentColors::text_tertiary()
    } else {
        FluentColors::text_secondary()
    }
}

/// Predicts equal-width tab width before `on_layout` fires on a newly mounted active tab so
/// `active_chrome` never flashes blank for 1 frame on add/close.
#[inline]
fn fallback_tab_width(strip_width: f32, count: usize) -> f32 {
    if count == 0 {
        return TAB_ITEM_MIN_WIDTH;
    }
    if strip_width > 0.5 {
        (strip_width / count as f32).clamp(TAB_ITEM_MIN_WIDTH, TAB_ITEM_MAX_WIDTH)
    } else {
        TAB_ITEM_MAX_WIDTH
    }
}

/// Computes the next tab index for `Ctrl+Tab` (`delta = 1`) or `Ctrl+Shift+Tab` (`delta = -1`),
/// wrapping around ends.
#[inline]
fn cycle_tab_index(current_idx: Option<usize>, count: usize, delta: isize) -> Option<usize> {
    if count <= 1 {
        return None;
    }
    let cur = current_idx.unwrap_or(0);
    let step = delta.rem_euclid(count as isize) as usize;
    Some((cur + step) % count)
}

/// Computes the total horizontal track width for `count` tabs of width `tab_w`, including the `4px`
/// leading & trailing fillet header/footer pads (`TabView.xaml` `ItemsPresenter.Header/Footer`).
#[inline]
fn tab_strip_track_width(count: usize, tab_w: f32) -> f32 {
    if count == 0 {
        0.0
    } else {
        count as f32 * tab_w + 2.0 * TAB_BOTTOM_FILLET_RADIUS
    }
}

/// Returns `true` when `count` tabs at `TAB_ITEM_MIN_WIDTH` exceed the available strip space
/// `avail_width` (measured independently of scroll button visibility to prevent layout oscillation).
#[inline]
fn tab_strip_is_overflowing(count: usize, avail_width: f32) -> bool {
    count > 0
        && avail_width > TAB_SCROLL_EPSILON
        && tab_strip_track_width(count, TAB_ITEM_MIN_WIDTH) > avail_width + TAB_SCROLL_EPSILON
}

/// Computes the maximum horizontal scroll offset (`content_width - viewport_width`, clamped `>= 0`).
#[inline]
fn tab_strip_max_scroll(content_width: f32, viewport_width: f32) -> f32 {
    if !content_width.is_finite()
        || !viewport_width.is_finite()
        || viewport_width <= TAB_SCROLL_EPSILON
    {
        0.0
    } else {
        (content_width - viewport_width).max(0.0)
    }
}

/// Clamps a desired horizontal scroll offset cleanly into `0.0 ..= max_scroll`.
#[inline]
fn clamp_tab_scroll(offset: f32, max_scroll: f32) -> f32 {
    if !offset.is_finite() || !max_scroll.is_finite() || max_scroll <= TAB_SCROLL_EPSILON {
        0.0
    } else {
        offset.clamp(0.0, max_scroll)
    }
}

/// Computes the minimum scroll offset needed to bring tab `tab_idx` (including its `4px` left and
/// right outward bottom fillets) fully into the `[scroll_x, scroll_x + viewport_width]` window.
#[inline]
fn scroll_offset_to_reveal_tab(
    tab_idx: usize,
    tab_w: f32,
    current_scroll: f32,
    viewport_width: f32,
    max_scroll: f32,
) -> f32 {
    if viewport_width <= TAB_SCROLL_EPSILON || max_scroll <= TAB_SCROLL_EPSILON {
        return 0.0;
    }
    let cur = clamp_tab_scroll(current_scroll, max_scroll);
    let reveal_left = tab_idx as f32 * tab_w;
    let reveal_right = (tab_idx + 1) as f32 * tab_w + 2.0 * TAB_BOTTOM_FILLET_RADIUS;
    if reveal_left < cur {
        clamp_tab_scroll(reveal_left, max_scroll)
    } else if reveal_right > cur + viewport_width {
        clamp_tab_scroll(reveal_right - viewport_width, max_scroll)
    } else {
        cur
    }
}

/// Paints the active tab surface (`SolidBackgroundFillColorTertiary` interior + `1px`
/// `CardStrokeColorDefault` border) with `8px` top rounded corners and `4px` outward bottom
/// quarter-arc fillets (`Margin="-4,0"` canvas coordinate space: `cw = tab_w + 2 * 4`).
///
/// The `1px` border curves concentrically (`R_outer = 4px`, `R_inner = 5px` centered at
/// `(0, h - 5)` and `(cw, h - 5)`) so it meets the strip's `1px` bottom baseline tangentially
/// with constant `1px` thickness and zero overlap with the opaque interior fill.
fn paint_active_tab_chrome(
    painter: Painter,
    tab_w: f32,
    h: f32,
    fill: Hsla,
    stroke: Hsla,
) -> Painter {
    let f = TAB_BOTTOM_FILLET_RADIUS;
    let s = STROKE_THIN;
    let cw = tab_w + 2.0 * f;
    if tab_w <= 2.0 || h <= f + s + 1.0 {
        return painter;
    }

    let x_l = f;
    let x_r = f + tab_w;
    let r = OVERLAY_CORNER_RADIUS
        .min(tab_w * 0.5)
        .min((h - f - s).max(0.0));
    let inner_r = (r - s).max(0.0);
    let fillet_cy = h - f - s; // `h - 5.0`
    let r_out = f; // `4.0`
    let r_in = f + s; // `5.0`

    // 1. Opaque `SolidBackgroundFillColorTertiary` interior fill extending down to `y = h`.
    let p = painter
        .begin_path()
        .move_to(0.0, h)
        .arc_counterclockwise(0.0, fillet_cy, r_in, FRAC_PI_2, 0.0)
        .line_to(x_l + s, r)
        .arc(x_l + r, r, inner_r, PI, 1.5 * PI)
        .line_to(x_r - r, s)
        .arc(x_r - r, r, inner_r, 1.5 * PI, 2.0 * PI)
        .line_to(x_r - s, fillet_cy)
        .arc_counterclockwise(cw, fillet_cy, r_in, PI, FRAC_PI_2)
        .close_path()
        .fill_color(fill)
        .fill();

    // 2. Crisp `1px` `CardStrokeColorDefault` border ring tracing outer contour clockwise and
    //    inner contour counter-clockwise with zero fill double-compositing.
    p.begin_path()
        .move_to(0.0, h - s)
        .arc_counterclockwise(0.0, fillet_cy, r_out, FRAC_PI_2, 0.0)
        .line_to(x_l, r)
        .arc(x_l + r, r, r, PI, 1.5 * PI)
        .line_to(x_r - r, 0.0)
        .arc(x_r - r, r, r, 1.5 * PI, 2.0 * PI)
        .line_to(x_r, fillet_cy)
        .arc_counterclockwise(cw, fillet_cy, r_out, PI, FRAC_PI_2)
        .line_to(cw, h)
        .arc(cw, fillet_cy, r_in, FRAC_PI_2, PI)
        .line_to(x_r - s, r)
        .arc_counterclockwise(x_r - r, r, inner_r, 2.0 * PI, 1.5 * PI)
        .line_to(x_l + r, s)
        .arc_counterclockwise(x_l + r, r, inner_r, 1.5 * PI, PI)
        .line_to(x_l + s, fillet_cy)
        .arc(0.0, fillet_cy, r_in, 0.0, FRAC_PI_2)
        .close_path()
        .fill_color(stroke)
        .fill_with(FillRule::NonZero)
}

fn tab_close_button<T: Copy + PartialEq + 'static>(
    tab_id: T,
    title: impl Fn() -> SharedString + 'static,
    on_close: Option<Rc<dyn Fn(T)>>,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let pressed = signal(false);
    let a11y_label = computed(move || Some(SharedString::from(format!("Close {}", title()))));

    let glyph = canvas(move || {
        let ink = resolve_color(if pressed.get() {
            FluentColors::text_secondary()
        } else {
            FluentColors::text_primary()
        });
        paint_segoe_glyph(SegoeGlyph::ChromeClose, TAB_CLOSE_GLYPH_SIZE, ink)
    })
    .size(px(TAB_CLOSE_GLYPH_SIZE))
    .pointer_events(PointerEvents::None);

    button()
        .w(px(TAB_CLOSE_BUTTON_WIDTH))
        .h(px(TAB_CLOSE_BUTTON_HEIGHT))
        .ml(px(TAB_CLOSE_BUTTON_MARGIN_LEFT))
        .flex_shrink(0.0)
        .focusable(false)
        .rounded(px(CONTROL_CORNER_RADIUS))
        .items_center()
        .justify_center()
        .bg(AdaptiveColor::TRANSPARENT)
        .transition_colors()
        .duration(DURATION_FASTER_MS)
        .ease_bezier(x1, y1, x2, y2)
        .hover(|s| s.bg(FluentColors::subtle_secondary()))
        .active(|s| s.bg(FluentColors::subtle_tertiary()))
        .focus_visible(focus_ring)
        .accessibility_label(a11y_label)
        .on_press_down(move |_: &()| pressed.set(true))
        .on_press_up(move |_: &()| pressed.set(false))
        .on_press(move |_: &()| {
            if let Some(cb) = &on_close {
                cb(tab_id);
            }
        })
        .child(glyph)
}

fn tab_scroll_button(
    glyph: SegoeGlyph,
    label: &'static str,
    pad_left: f32,
    pad_right: f32,
    enabled: impl Fn() -> bool + Copy + 'static,
    on_step: impl Fn() + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;

    let glyph_view = canvas(move || {
        let ink = resolve_color(if enabled() {
            FluentColors::text_secondary()
        } else {
            FluentColors::text_disabled()
        });
        paint_segoe_glyph(glyph, TAB_SCROLL_GLYPH_SIZE, ink)
    })
    .size(px(TAB_SCROLL_GLYPH_SIZE))
    .pointer_events(PointerEvents::None);

    view()
        .h(px(TAB_STRIP_TOTAL_HEIGHT))
        .pl(px(pad_left))
        .pr(px(pad_right))
        .pb(px(TAB_SCROLL_BUTTON_PAD_BOTTOM))
        .flex_shrink(0.0)
        .flex_row()
        .items_end()
        .child(
            button()
                .w(px(TAB_SCROLL_BUTTON_WIDTH))
                .h(px(TAB_SCROLL_BUTTON_HEIGHT))
                .focusable(false)
                .disabled(move || !enabled())
                .rounded(px(CONTROL_CORNER_RADIUS))
                .items_center()
                .justify_center()
                .bg(AdaptiveColor::TRANSPARENT)
                .transition_colors()
                .duration(DURATION_FASTER_MS)
                .ease_bezier(x1, y1, x2, y2)
                .hover(move |s| {
                    s.bg(move || {
                        if enabled() {
                            FluentColors::subtle_secondary()
                        } else {
                            AdaptiveColor::TRANSPARENT
                        }
                    })
                })
                .active(move |s| {
                    s.bg(move || {
                        if enabled() {
                            FluentColors::subtle_tertiary()
                        } else {
                            AdaptiveColor::TRANSPARENT
                        }
                    })
                })
                .accessibility_label(Some(SharedString::from(label)))
                .on_press(move |_: &()| {
                    if enabled() {
                        on_step();
                    }
                })
                .child(glyph_view),
        )
}

fn tab_add_button(on_add: Rc<dyn Fn()>) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let pressed = signal(false);

    let glyph = canvas(move || {
        let ink = resolve_color(if pressed.get() {
            FluentColors::text_secondary()
        } else {
            FluentColors::text_primary()
        });
        paint_segoe_glyph(SegoeGlyph::Add, TAB_ADD_GLYPH_SIZE, ink)
    })
    .size(px(TAB_ADD_GLYPH_SIZE))
    .pointer_events(PointerEvents::None);

    view()
        .h(px(TAB_STRIP_TOTAL_HEIGHT))
        .pl(px(TAB_ADD_BUTTON_PAD_LEFT))
        .pb(px(TAB_ADD_BUTTON_PAD_BOTTOM))
        .flex_shrink(0.0)
        .flex_row()
        .items_end()
        .child(
            button()
                .w(px(TAB_ADD_BUTTON_WIDTH))
                .h(px(TAB_ADD_BUTTON_HEIGHT))
                .rounded(px(CONTROL_CORNER_RADIUS))
                .items_center()
                .justify_center()
                .bg(AdaptiveColor::TRANSPARENT)
                .transition_colors()
                .duration(DURATION_FASTER_MS)
                .ease_bezier(x1, y1, x2, y2)
                .hover(|s| s.bg(FluentColors::subtle_secondary()))
                .active(|s| s.bg(FluentColors::subtle_tertiary()))
                .focus_visible(focus_ring)
                .accessibility_label(Some(SharedString::from("Add new tab")))
                .on_press_down(move |_: &()| pressed.set(true))
                .on_press_up(move |_: &()| pressed.set(false))
                .on_press(move |_: &()| on_add())
                .child(glyph),
        )
}

/// Official Windows 11 WinUI 3 `TabView` with seamless active-tab-to-content
/// `SolidBackgroundFillColorTertiary` chrome, `4px` outward bottom corner fillets, equal-width
/// tabs (`100..240px`), keyed reconciliation, optional close & `+` buttons, `Ctrl+F4` / `Ctrl+Tab`
/// / middle-click close support, UIA `TabList`/`Tab`/`TabPanel` roles, and [`focus_ring`].
pub fn tab_view<T: Copy + PartialEq + 'static>(
    tabs: impl Fn() -> Vec<TabItemSpec<T>> + 'static,
    selected: impl Fn() -> T + 'static,
    on_select: impl Fn(T) + 'static,
    on_close: Option<Rc<dyn Fn(T)>>,
    on_add: Option<Rc<dyn Fn()>>,
    content: impl Fn(T) -> AnyElement + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let tab_items = computed(tabs);
    let current = computed(selected);
    let on_select = Rc::new(on_select);
    let has_add_button = on_add.is_some();
    let has_close_cb = on_close.is_some();

    // Assign stable `u64` keys per tab ID (using `PartialEq` only so `T` needs no `Hash + Eq`
    // bound), allowing `nsh_core::each` to preserve unaffected tab DOM nodes, layout sizes, and
    // keyboard focus across add/close operations.
    let key_table: Rc<RefCell<Vec<(T, u64)>>> = Rc::new(RefCell::new(Vec::new()));
    let next_key = Rc::new(Cell::new(1_u64));
    let keyed_items: Memo<Vec<(u64, TabItemSpec<T>)>> = {
        let key_table = Rc::clone(&key_table);
        let next_key = Rc::clone(&next_key);
        computed(move || {
            let items = tab_items.get();
            let mut table = key_table.borrow_mut();
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let key = if let Some(&(_, k)) = table.iter().find(|&&(id, _)| id == item.id) {
                    k
                } else {
                    let k = next_key.get();
                    next_key.set(k + 1);
                    table.push((item.id, k));
                    k
                };
                out.push((key, item));
            }
            table.retain(|&(id, _)| out.iter().any(|(_, it)| it.id == id));
            out
        })
    };

    let hovered_key = signal(None::<u64>);
    let strip_total_width = signal(0.0_f32);
    let strip_viewport_w = signal(0.0_f32);
    let scroll_x = signal(0.0_f32);
    let scroll_tx = animated_value(0.0_f32);
    let scroll_ease = bezier_easing(FAST_OUT_SLOW_IN);
    let body_size = signal((0.0_f32, 0.0_f32));
    let root_ref = element_ref();
    let focus_within = signal(false);

    root_ref.on_focus_in(move || focus_within.set(true));
    root_ref.on_focus_out(move || focus_within.set(false));

    // WinUI 3 keyboard shortcuts while focus is anywhere inside the TabView:
    // - `Ctrl+Tab` / `Ctrl+Shift+Tab`: cycle active tab forward / backward.
    // - `Ctrl+F4`: close active tab if closable.
    {
        let on_select = Rc::clone(&on_select);
        let on_close = on_close.clone();
        effect(move || {
            if !focus_within.get() {
                return;
            }
            let cycle_opts = KeyOptions {
                when: When::Always,
                repeat: true,
                for_focus: true,
                ..Default::default()
            };
            for (stroke, delta) in [("ctrl+tab", 1_isize), ("ctrl+shift+tab", -1_isize)] {
                let on_select = Rc::clone(&on_select);
                on_key_with(stroke, cycle_opts, move |_| {
                    let items = tab_items.get_untracked();
                    let cur = current.get_untracked();
                    let cur_idx = items.iter().position(|t| t.id == cur);
                    if let Some(next_idx) = cycle_tab_index(cur_idx, items.len(), delta) {
                        on_select(items[next_idx].id);
                    }
                });
            }
            if let Some(cb) = on_close.clone() {
                let close_opts = KeyOptions {
                    when: When::Always,
                    repeat: false,
                    for_focus: true,
                    ..Default::default()
                };
                on_key_with("ctrl+f4", close_opts, move |_| {
                    let items = tab_items.get_untracked();
                    let cur = current.get_untracked();
                    if let Some(active) = items.iter().find(|t| t.id == cur)
                        && active.closable
                    {
                        cb(active.id);
                    }
                });
            }
        });
    }

    let selected_idx = computed(move || {
        let cur = current.get();
        keyed_items.get().iter().position(|(_, t)| t.id == cur)
    });

    let hovered_idx = computed(move || {
        let hk = hovered_key.get()?;
        keyed_items.get().iter().position(|(k, _)| *k == hk)
    });

    let tab_count = computed(move || keyed_items.get().len());

    let avail_for_tabs = computed(move || {
        let add_w = if has_add_button {
            TAB_ADD_BUTTON_PAD_LEFT + TAB_ADD_BUTTON_WIDTH
        } else {
            0.0
        };
        (strip_total_width.get() - add_w - TAB_STRIP_EDGE_INSET).max(0.0)
    });

    let is_overflowing =
        computed(move || tab_strip_is_overflowing(tab_count.get(), avail_for_tabs.get()));

    let content_width = computed(move || {
        let count = tab_count.get();
        if is_overflowing.get() {
            tab_strip_track_width(count, TAB_ITEM_MIN_WIDTH)
        } else {
            let inner_avail = (avail_for_tabs.get() - 2.0 * TAB_BOTTOM_FILLET_RADIUS).max(0.0);
            tab_strip_track_width(count, fallback_tab_width(inner_avail, count))
        }
    });

    let effective_viewport_w = computed(move || {
        let measured = strip_viewport_w.get();
        if is_overflowing.get() {
            let expected =
                (avail_for_tabs.get() - TAB_SCROLL_LEFT_SLOT_WIDTH - TAB_SCROLL_RIGHT_SLOT_WIDTH)
                    .max(0.0);
            if measured > TAB_SCROLL_EPSILON {
                measured.min(expected)
            } else {
                expected
            }
        } else if measured > TAB_SCROLL_EPSILON {
            measured
        } else {
            avail_for_tabs.get()
        }
    });

    let max_scroll = computed(move || {
        if is_overflowing.get() {
            tab_strip_max_scroll(content_width.get(), effective_viewport_w.get())
        } else {
            0.0
        }
    });

    let show_scroll_buttons =
        computed(move || is_overflowing.get() && max_scroll.get() > TAB_SCROLL_EPSILON);
    let can_scroll_left = computed(move || scroll_x.get() > TAB_SCROLL_EPSILON);
    let can_scroll_right = computed(move || scroll_x.get() + TAB_SCROLL_EPSILON < max_scroll.get());

    // Clamp scroll offset whenever the strip resizes, tabs close, or overflow ends.
    effect(move || {
        let ms = max_scroll.get();
        let cur = scroll_x.get_untracked();
        let clamped = clamp_tab_scroll(cur, ms);
        if (clamped - cur).abs() > 0.01 {
            scroll_x.set(clamped);
            if reduce_motion() || ms <= TAB_SCROLL_EPSILON {
                scroll_tx.set(-clamped);
            } else {
                let _ = scroll_tx.timing(-clamped, TAB_SCROLL_ANIM_MS, scroll_ease);
            }
        }
    });

    // Automatically scroll an off-screen selected or newly added tab smoothly into view.
    effect(move || {
        let sel = selected_idx.get();
        let count = tab_count.get();
        let ms = max_scroll.get();
        let vp = effective_viewport_w.get();
        if ms <= TAB_SCROLL_EPSILON || count == 0 {
            return;
        }
        if let Some(idx) = sel {
            let cur = scroll_x.get_untracked();
            let next = scroll_offset_to_reveal_tab(idx, TAB_ITEM_MIN_WIDTH, cur, vp, ms);
            if (next - cur).abs() > TAB_SCROLL_EPSILON {
                scroll_x.set(next);
                if reduce_motion() {
                    scroll_tx.set(-next);
                } else {
                    let _ = scroll_tx.timing(-next, TAB_SCROLL_ANIM_MS, scroll_ease);
                }
            }
        }
    });

    let tab_list = base_tabs()
        .orientation(Some(Axis::Horizontal))
        .flex_row()
        .items_end()
        .pl(px(TAB_BOTTOM_FILLET_RADIUS))
        .pr(px(TAB_BOTTOM_FILLET_RADIUS))
        .flex_shrink(0.0)
        .style_with(move |s| {
            if is_overflowing.get() {
                s.w(px(content_width.get()))
            } else {
                s.w_full()
            }
        })
        .bind_translate_x(&scroll_tx)
        .child(each(
            keyed_items,
            |(key, _)| *key,
            move |entry, index| {
                let (tab_key, initial_item) = entry.get_untracked();
                let tab_id = initial_item.id;
                let on_select = Rc::clone(&on_select);
                let on_close_btn = on_close.clone();
                let on_close_mid = on_close.clone();
                let is_selected = move || current.get() == tab_id;
                let tab_size = signal((0.0_f32, TAB_ITEM_HEIGHT));
                let show_close = computed(move || has_close_cb && entry.get().1.closable);

                // Active tab surface with `8px` top corners, `4px` outward bottom quarter-arc
                // fillets, `SolidBackgroundFillColorTertiary` fill, and `1px` `CardStrokeColorDefault`
                // border. Uses `fallback_tab_width` before first `on_layout` so newly added active
                // tabs never flash blank for 1 frame.
                let active_chrome = canvas(move || {
                    if !is_selected() {
                        return Painter::new();
                    }
                    let (measured_w, measured_h) = tab_size.get();
                    let w = if measured_w > 2.0 {
                        measured_w
                    } else {
                        let inner_avail =
                            (avail_for_tabs.get() - 2.0 * TAB_BOTTOM_FILLET_RADIUS).max(0.0);
                        fallback_tab_width(inner_avail, tab_count.get())
                    };
                    let h = if measured_h > 2.0 {
                        measured_h
                    } else {
                        TAB_ITEM_HEIGHT
                    };
                    paint_active_tab_chrome(
                        Painter::new(),
                        w,
                        h,
                        resolve_color(FluentColors::surface_tertiary()),
                        resolve_color(FluentColors::card_stroke()),
                    )
                })
                .absolute()
                .left(px(-TAB_BOTTOM_FILLET_RADIUS))
                .right(px(-TAB_BOTTOM_FILLET_RADIUS))
                .top(px(0.0))
                .bottom(px(0.0))
                .pointer_events(PointerEvents::None);

                // Overlay `1px × 16px` right-edge separator inside each tab (no `1px` flex sibling
                // nick next to the active tab), also shown on the last inactive tab before `+`.
                let separator = view()
                    .absolute()
                    .right(px(0.0))
                    .top(px((TAB_ITEM_HEIGHT - TAB_SEPARATOR_HEIGHT) * 0.5))
                    .w(px(STROKE_THIN))
                    .h(px(TAB_SEPARATOR_HEIGHT))
                    .bg(FluentColors::divider_stroke())
                    .pointer_events(PointerEvents::None)
                    .accessibility_elements_hidden(true)
                    .transition_opacity()
                    .duration(DURATION_FASTER_MS)
                    .ease_bezier(x1, y1, x2, y2)
                    .opacity(move || {
                        if should_show_separator(
                            index.get(),
                            tab_count.get(),
                            selected_idx.get(),
                            hovered_idx.get(),
                            has_add_button,
                        ) {
                            1.0_f32
                        } else {
                            0.0_f32
                        }
                    });

                let icon_slot = view()
                    .relative()
                    .h(px(TAB_ICON_SIZE))
                    .flex_shrink(0.0)
                    .items_center()
                    .justify_center()
                    .pointer_events(PointerEvents::None)
                    .style_with(move |s| {
                        if let Some(src) = entry.get().1.icon {
                            s.w(px(src.width_for_size(TAB_ICON_SIZE)))
                                .mr(px(TAB_ICON_MARGIN_RIGHT))
                        } else {
                            s.w(px(0.0)).mr(px(0.0))
                        }
                    })
                    .child(
                        view()
                            .w_full()
                            .h(px(TAB_ICON_SIZE))
                            .opacity(1.0_f32)
                            .group_active(|s| s.opacity(0.0_f32))
                            .pointer_events(PointerEvents::None)
                            .child(
                                canvas(move || {
                                    let Some(src) = entry.get().1.icon else {
                                        return Painter::new();
                                    };
                                    let ink =
                                        resolve_color(tab_item_foreground(is_selected(), false));
                                    paint_icon(src, TAB_ICON_SIZE, ink)
                                })
                                .w_full()
                                .h(px(TAB_ICON_SIZE))
                                .pointer_events(PointerEvents::None),
                            ),
                    )
                    .child(
                        view()
                            .absolute()
                            .inset(px(0.0))
                            .w_full()
                            .h(px(TAB_ICON_SIZE))
                            .opacity(0.0_f32)
                            .group_active(|s| s.opacity(1.0_f32))
                            .pointer_events(PointerEvents::None)
                            .child(
                                canvas(move || {
                                    let Some(src) = entry.get().1.icon else {
                                        return Painter::new();
                                    };
                                    let ink =
                                        resolve_color(tab_item_foreground(is_selected(), true));
                                    paint_icon(src, TAB_ICON_SIZE, ink)
                                })
                                .w_full()
                                .h(px(TAB_ICON_SIZE))
                                .pointer_events(PointerEvents::None),
                            ),
                    );

                let title_text = text(move || entry.get().1.title)
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .text_size(px(TYPE_CAPTION))
                    .font_weight(FontWeight::NORMAL)
                    .style_when(is_selected, |s| s.font_weight(FontWeight::SEMIBOLD))
                    .text_color(move || tab_item_foreground(is_selected(), false))
                    .group_active(move |s| {
                        s.text_color(move || tab_item_foreground(is_selected(), true))
                    });

                let mut inner = view()
                    .relative()
                    .w_full()
                    .h_full()
                    .flex_row()
                    .items_center()
                    .pl(px(TAB_PAD_LEFT))
                    .py(px(TAB_PAD_Y))
                    .style_with(move |s| {
                        s.pr(px(if show_close.get() {
                            TAB_PAD_RIGHT_CLOSABLE
                        } else {
                            TAB_PAD_RIGHT
                        }))
                    })
                    .child(icon_slot)
                    .child(title_text);

                if has_close_cb {
                    inner = inner.child(
                        view()
                            .flex_shrink(0.0)
                            .style_when(move || !show_close.get(), |s| s.hidden())
                            .child(tab_close_button(
                                tab_id,
                                move || entry.get().1.title,
                                on_close_btn,
                            )),
                    );
                }

                let tab_el = tab()
                    .relative()
                    .group()
                    .selected(is_selected)
                    .w_full()
                    .h_full()
                    .rounded_tl(px(OVERLAY_CORNER_RADIUS))
                    .rounded_tr(px(OVERLAY_CORNER_RADIUS))
                    .bg(AdaptiveColor::TRANSPARENT)
                    .transition_colors()
                    .duration(DURATION_FASTER_MS)
                    .ease_bezier(x1, y1, x2, y2)
                    .hover(move |s| {
                        s.bg(move || {
                            if is_selected() {
                                AdaptiveColor::TRANSPARENT
                            } else {
                                FluentColors::layer_on_mica_base_alt_secondary()
                            }
                        })
                    })
                    .active(move |s| {
                        s.bg(move || {
                            if is_selected() {
                                AdaptiveColor::TRANSPARENT
                            } else {
                                FluentColors::layer_on_mica_base_alt_default()
                            }
                        })
                    })
                    .focus_visible(focus_ring)
                    .on_mouse_enter(move |_: &MouseEvent| hovered_key.set(Some(tab_key)))
                    .on_mouse_leave(move |_: &MouseEvent| {
                        if hovered_key.get_untracked() == Some(tab_key) {
                            hovered_key.set(None);
                        }
                    })
                    .on_layout(move |b: &Bounds<Points>| {
                        let w = b.size.width.0;
                        let h = b.size.height.0;
                        let (pw, ph) = tab_size.get_untracked();
                        if (pw - w).abs() > 0.25 || (ph - h).abs() > 0.25 {
                            tab_size.set((w, h));
                        }
                    })
                    .on_press(move |_: &()| on_select(tab_id))
                    .child(active_chrome)
                    .child(separator)
                    .child(inner);

                view()
                    .relative()
                    .z_index(move || if is_selected() { 1 } else { 0 })
                    .h(px(TAB_ITEM_HEIGHT))
                    .flex_1()
                    .min_w(px(TAB_ITEM_MIN_WIDTH))
                    .max_w(px(TAB_ITEM_MAX_WIDTH))
                    .on_aux_click(move |ev: &AuxClickEvent| {
                        if ev.button == AuxClickButton::Middle
                            && entry.get_untracked().1.closable
                            && let Some(cb) = &on_close_mid
                        {
                            cb(tab_id);
                        }
                    })
                    .child(tab_el)
            },
        ));

    let tab_viewport = view()
        .flex_1()
        .min_w(px(0.0))
        .h(px(TAB_STRIP_TOTAL_HEIGHT))
        .pt(px(TAB_STRIP_TOP_INSET))
        .flex_row()
        .items_end()
        .overflow_hidden()
        .style_with(move |s| {
            s.max_w(px(tab_strip_track_width(
                tab_count.get(),
                TAB_ITEM_MAX_WIDTH,
            )))
        })
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            if (strip_viewport_w.get_untracked() - w).abs() > 0.25 {
                strip_viewport_w.set(w);
            }
        })
        .on_wheel(move |ev: &WheelEvent| {
            let ms = max_scroll.get_untracked();
            if ms <= TAB_SCROLL_EPSILON {
                return;
            }
            let pt = ev.delta.points(px(TAB_SCROLL_WHEEL_LINE_PX));
            let delta = if pt.x.0.abs() > 0.01 { pt.x.0 } else { pt.y.0 };
            if delta.abs() > 0.01 {
                let next = clamp_tab_scroll(scroll_x.get_untracked() + delta, ms);
                scroll_x.set(next);
                scroll_tx.set(-next);
            }
        })
        .child(tab_list);

    let scroll_decrease_btn = when(
        move || show_scroll_buttons.get(),
        move || {
            tab_scroll_button(
                SegoeGlyph::CaretLeftSolid8,
                "Scroll tabs left",
                TAB_SCROLL_LEFT_PAD_LEFT,
                TAB_SCROLL_LEFT_PAD_RIGHT,
                move || can_scroll_left.get(),
                move || {
                    let ms = max_scroll.get_untracked();
                    let next = clamp_tab_scroll(scroll_x.get_untracked() - TAB_SCROLL_STEP, ms);
                    scroll_x.set(next);
                    if reduce_motion() {
                        scroll_tx.set(-next);
                    } else {
                        let _ = scroll_tx.timing(-next, TAB_SCROLL_ANIM_MS, scroll_ease);
                    }
                },
            )
        },
    );

    let scroll_increase_btn = when(
        move || show_scroll_buttons.get(),
        move || {
            tab_scroll_button(
                SegoeGlyph::CaretRightSolid8,
                "Scroll tabs right",
                TAB_SCROLL_RIGHT_PAD_LEFT,
                TAB_SCROLL_RIGHT_PAD_RIGHT,
                move || can_scroll_right.get(),
                move || {
                    let ms = max_scroll.get_untracked();
                    let next = clamp_tab_scroll(scroll_x.get_untracked() + TAB_SCROLL_STEP, ms);
                    scroll_x.set(next);
                    if reduce_motion() {
                        scroll_tx.set(-next);
                    } else {
                        let _ = scroll_tx.timing(-next, TAB_SCROLL_ANIM_MS, scroll_ease);
                    }
                },
            )
        },
    );

    // Continuous `1px` baseline across the strip beneath inactive tabs, scroll buttons, and `+`;
    // the active tab's opaque `active_chrome` (`z_index(1)`) with `4px` outward fillets covers
    // this baseline cleanly with zero seam and zero `1px` flex sibling nick.
    let strip_baseline = view()
        .absolute()
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        .h(px(STROKE_THIN))
        .bg(FluentColors::card_stroke())
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true);

    let mut strip = view()
        .relative()
        .w_full()
        .h(px(TAB_STRIP_TOTAL_HEIGHT))
        .pr(px(TAB_STRIP_EDGE_INSET))
        .flex_row()
        .items_end()
        .flex_shrink(0.0)
        .bg(AdaptiveColor::TRANSPARENT)
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            if (strip_total_width.get_untracked() - w).abs() > 0.25 {
                strip_total_width.set(w);
            }
        })
        .child(strip_baseline)
        .child(scroll_decrease_btn)
        .child(tab_viewport)
        .child(scroll_increase_btn);

    if let Some(add_cb) = on_add {
        strip = strip.child(tab_add_button(add_cb));
    }

    // Content body in `SolidBackgroundFillColorTertiary` with `1px` `CardStrokeColorDefault`
    // left/right/bottom `InnerBorderEdge` border and `0px` top border so the active tab flows
    // seamlessly into the body surface.
    let body_chrome = canvas(move || {
        let (w, h) = body_size.get();
        if w <= 2.0 || h <= 2.0 {
            return Painter::new();
        }
        let outer_radii = Corners {
            top_left: px(0.0),
            top_right: px(0.0),
            bottom_right: px(CONTROL_CORNER_RADIUS),
            bottom_left: px(CONTROL_CORNER_RADIUS),
        };
        paint_corner_chrome(
            Painter::new(),
            w,
            h,
            outer_radii,
            0.0,
            STROKE_THIN,
            STROKE_THIN,
            STROKE_THIN,
            resolve_color(FluentColors::surface_tertiary()),
            resolve_color(FluentColors::card_stroke()),
        )
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    let body = view()
        .role(AccessibilityRole::TabPanel)
        .relative()
        .w_full()
        .flex_1()
        .min_h(px(0.0))
        .pl(px(STROKE_THIN))
        .pr(px(STROKE_THIN))
        .pb(px(STROKE_THIN))
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            let h = b.size.height.0;
            let (pw, ph) = body_size.get_untracked();
            if (pw - w).abs() > 0.25 || (ph - h).abs() > 0.25 {
                body_size.set((w, h));
            }
        })
        .child(body_chrome)
        .child(dynamic(move || content(current.get())));

    view()
        .element_ref(&root_ref)
        .w_full()
        .flex_col()
        .min_w(px(0.0))
        .child(strip)
        .child(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_view_geometry_matches_winui3_xaml() {
        assert_eq!(TAB_ITEM_HEIGHT, 32.0);
        assert_eq!(TAB_STRIP_TOP_INSET, 8.0);
        assert_eq!(TAB_STRIP_TOP_INSET + TAB_ITEM_HEIGHT, 40.0);
        assert_eq!(OVERLAY_CORNER_RADIUS, 8.0);
        assert_eq!(TAB_BOTTOM_FILLET_RADIUS, 4.0);
        assert_eq!(TAB_ITEM_MIN_WIDTH, 100.0);
        assert_eq!(TAB_ITEM_MAX_WIDTH, 240.0);
        assert_eq!(TAB_ICON_SIZE, 16.0);
        assert_eq!(TAB_ICON_MARGIN_RIGHT, 10.0);
        assert_eq!(TAB_PAD_LEFT, 8.0);
        assert_eq!(TAB_PAD_RIGHT, 8.0);
        assert_eq!(TAB_PAD_RIGHT_CLOSABLE, 4.0);
        assert_eq!(TAB_PAD_Y, 3.0);
        assert_eq!(TYPE_CAPTION, 12.0);
        assert_eq!(TAB_CLOSE_BUTTON_WIDTH, 32.0);
        assert_eq!(TAB_CLOSE_BUTTON_HEIGHT, 24.0);
        assert_eq!(TAB_CLOSE_BUTTON_MARGIN_LEFT, 4.0);
        assert_eq!(TAB_ADD_BUTTON_WIDTH, 32.0);
        assert_eq!(TAB_ADD_BUTTON_HEIGHT, 24.0);
        assert_eq!(TAB_ADD_BUTTON_PAD_LEFT, 3.0);
        assert_eq!(TAB_ADD_BUTTON_PAD_BOTTOM, 3.0);
        assert_eq!(TAB_SCROLL_BUTTON_WIDTH, 32.0);
        assert_eq!(TAB_SCROLL_BUTTON_HEIGHT, 24.0);
        assert_eq!(TAB_SCROLL_GLYPH_SIZE, 8.0);
        assert_eq!(TAB_SCROLL_LEFT_PAD_LEFT, 8.0);
        assert_eq!(TAB_SCROLL_LEFT_PAD_RIGHT, 3.0);
        assert_eq!(TAB_SCROLL_RIGHT_PAD_LEFT, 3.0);
        assert_eq!(TAB_SCROLL_RIGHT_PAD_RIGHT, 8.0);
        assert_eq!(TAB_SCROLL_BUTTON_PAD_BOTTOM, 3.0);
        assert_eq!(TAB_SCROLL_LEFT_SLOT_WIDTH, 43.0);
        assert_eq!(TAB_SCROLL_RIGHT_SLOT_WIDTH, 43.0);
        assert_eq!(TAB_SCROLL_ANIM_MS, 167.0);
        assert_eq!(TAB_SEPARATOR_HEIGHT, 16.0);
        assert_eq!(SegoeGlyph::ChromeClose.codepoint(), '\u{E711}');
        assert_eq!(SegoeGlyph::Add.codepoint(), '\u{E710}');
        assert_eq!(SegoeGlyph::CaretLeftSolid8.codepoint(), '\u{EDD9}');
        assert_eq!(SegoeGlyph::CaretRightSolid8.codepoint(), '\u{EDDA}');
    }

    #[test]
    fn tab_strip_overflow_scroll_clamp_and_reveal_math() {
        // Track width includes 4px left + 4px right fillet pads.
        assert_eq!(tab_strip_track_width(0, TAB_ITEM_MIN_WIDTH), 0.0);
        assert_eq!(tab_strip_track_width(4, TAB_ITEM_MIN_WIDTH), 408.0);
        assert_eq!(tab_strip_track_width(13, TAB_ITEM_MIN_WIDTH), 1308.0);

        // Overflow detection against available width (independent of scroll buttons).
        assert!(!tab_strip_is_overflowing(0, 500.0));
        assert!(!tab_strip_is_overflowing(4, 0.0));
        assert!(!tab_strip_is_overflowing(4, 500.0)); // 408 <= 500
        assert!(!tab_strip_is_overflowing(5, 508.0)); // exact fit
        assert!(tab_strip_is_overflowing(5, 500.0)); // 508 > 500
        assert!(tab_strip_is_overflowing(13, 500.0));

        // Max scroll & clamping.
        assert_eq!(tab_strip_max_scroll(408.0, 500.0), 0.0);
        assert_eq!(tab_strip_max_scroll(1308.0, 0.0), 0.0);
        assert_eq!(tab_strip_max_scroll(1308.0, 414.0), 894.0);
        assert_eq!(clamp_tab_scroll(-50.0, 894.0), 0.0);
        assert_eq!(clamp_tab_scroll(240.0, 894.0), 240.0);
        assert_eq!(clamp_tab_scroll(1200.0, 894.0), 894.0);
        assert_eq!(clamp_tab_scroll(f32::NAN, 894.0), 0.0);
        assert_eq!(clamp_tab_scroll(100.0, 0.0), 0.0);

        // Auto-scroll-into-view math (13 tabs @ 100px, viewport 414px, max_scroll 894px).
        let vp = 414.0;
        let max_s = tab_strip_max_scroll(tab_strip_track_width(13, TAB_ITEM_MIN_WIDTH), vp);
        assert_eq!(max_s, 894.0);

        // Already fully visible tab stays put without jitter.
        assert_eq!(
            scroll_offset_to_reveal_tab(1, TAB_ITEM_MIN_WIDTH, 0.0, vp, max_s),
            0.0
        );
        // Selecting newly added last tab (index 12) scrolls cleanly to `max_scroll` (showing its 4px right fillet).
        assert_eq!(
            scroll_offset_to_reveal_tab(12, TAB_ITEM_MIN_WIDTH, 0.0, vp, max_s),
            894.0
        );
        // Partially clipped tab on the right (index 4: [400..508]) scrolls minimally to reveal it.
        assert_eq!(
            scroll_offset_to_reveal_tab(4, TAB_ITEM_MIN_WIDTH, 0.0, vp, max_s),
            94.0
        );
        // Off-screen tab on the left (index 0) scrolls back to 0.0 (showing its 4px left fillet).
        assert_eq!(
            scroll_offset_to_reveal_tab(0, TAB_ITEM_MIN_WIDTH, 500.0, vp, max_s),
            0.0
        );
        // Off-screen tab on the left (index 3: left=300) scrolls left from 500 -> 300.
        assert_eq!(
            scroll_offset_to_reveal_tab(3, TAB_ITEM_MIN_WIDTH, 500.0, vp, max_s),
            300.0
        );
        // Non-overflowing strip always stays at 0.0.
        assert_eq!(
            scroll_offset_to_reveal_tab(2, TAB_ITEM_MIN_WIDTH, 50.0, 500.0, 0.0),
            0.0
        );
    }

    #[test]
    fn adjacent_inactive_tab_separator_visibility_rules() {
        // 4 tabs: 0, 1, 2, 3. Selected = 0, Hovered = None.
        // Separator 0|1 touches selected tab 0 -> hidden.
        // Separator 1|2 and 2|3 between inactive tabs -> visible.
        // Separator after last tab 3 -> visible ONLY when `has_add_button == true`.
        assert!(!should_show_separator(0, 4, Some(0), None, true));
        assert!(should_show_separator(1, 4, Some(0), None, true));
        assert!(should_show_separator(2, 4, Some(0), None, true));
        assert!(should_show_separator(3, 4, Some(0), None, true));
        assert!(!should_show_separator(3, 4, Some(0), None, false));

        // Hovering tab 2 hides both 1|2 and 2|3 separators, leaving last tab 3 visible before `+`.
        assert!(!should_show_separator(1, 4, Some(0), Some(2), true));
        assert!(!should_show_separator(2, 4, Some(0), Some(2), true));
        assert!(should_show_separator(3, 4, Some(0), Some(2), true));

        // Hovering or selecting last tab 3 hides both 2|3 and trailing separator.
        assert!(!should_show_separator(2, 4, Some(0), Some(3), true));
        assert!(!should_show_separator(3, 4, Some(0), Some(3), true));
        assert!(!should_show_separator(2, 4, Some(3), None, true));
        assert!(!should_show_separator(3, 4, Some(3), None, true));

        // Single selected tab never shows a separator, even with `+`.
        assert!(!should_show_separator(0, 1, Some(0), None, true));
    }

    #[test]
    fn tab_foreground_fallback_width_and_cycle_helpers_match_spec() {
        assert_eq!(
            tab_item_foreground(true, false),
            FluentColors::text_primary()
        );
        assert_eq!(
            tab_item_foreground(true, true),
            FluentColors::text_primary()
        );
        assert_eq!(
            tab_item_foreground(false, false),
            FluentColors::text_secondary()
        );
        assert_eq!(
            tab_item_foreground(false, true),
            FluentColors::text_tertiary()
        );

        assert_eq!(fallback_tab_width(0.0, 3), 240.0);
        assert_eq!(fallback_tab_width(900.0, 3), 240.0);
        assert_eq!(fallback_tab_width(450.0, 3), 150.0);
        assert_eq!(fallback_tab_width(240.0, 3), 100.0);

        assert_eq!(cycle_tab_index(Some(0), 3, 1), Some(1));
        assert_eq!(cycle_tab_index(Some(2), 3, 1), Some(0));
        assert_eq!(cycle_tab_index(Some(0), 3, -1), Some(2));
        assert_eq!(cycle_tab_index(Some(0), 1, 1), None);

        // Smoke-check active tab fillet chrome painter construction.
        let _ = paint_active_tab_chrome(
            Painter::new(),
            180.0,
            TAB_ITEM_HEIGHT,
            Hsla::default(),
            Hsla::default(),
        );
    }

    #[test]
    fn tab_item_spec_builders_preserve_fields() {
        let icon = IconSource::path("M2 2H18V18H2Z");
        let spec = TabItemSpec::new(7u32, "Settings")
            .with_icon(icon)
            .with_closable(false);
        assert_eq!(spec.id, 7u32);
        assert_eq!(spec.title.as_ref(), "Settings");
        assert_eq!(spec.icon, Some(icon));
        assert!(!spec.closable);
    }
}
