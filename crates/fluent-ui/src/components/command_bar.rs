//! Official Microsoft WinUI 3 `CommandBar`, `AppBarButton`, `AppBarToggleButton`, and
//! `AppBarSeparator` (`CommandBar_themeresources.xaml`, `AppBarButton_themeresources.xaml`,
//! `AppBarToggleButton_themeresources.xaml`, `AppBarSeparator_themeresources.xaml`).
//!
//! Fidelity guarantees:
//! - Three official `DefaultLabelPosition` layouts ([`CommandBarLabelPosition`]):
//!   - [`CommandBarLabelPosition::Bottom`]: `68×60px` stacked `16px` icon + `12px` caption label.
//!   - [`CommandBarLabelPosition::Right`]: `48px`-tall compact outer height (`AppBarThemeCompactHeight`)
//!     with `(2, 6, 2, 6)` inner margin (`36px` hover/checked pill, `10px` inner horizontal padding /
//!     `12px` from outer edge, `0px` outer item gap), horizontal `16px` icon + `8px` gap + `12px` label.
//!   - [`CommandBarLabelPosition::Collapsed`]: `40×40px` icon-only button with native WinUI 3
//!     hover [`fluent_tooltip`] (falling back to the item's label when no explicit tooltip is set).
//! - `AppBarButton`: subtle transparent rest -> `SubtleFillColorSecondary` hover ->
//!   `SubtleFillColorTertiary` press (`ControlCornerRadius = 4px`, `83ms` `FAST_OUT_SLOW_IN`,
//!   `0ms` under `reduce_motion()`).
//! - `AppBarToggleButton`: unchecked uses the same subtle rest/hover/press states; checked switches
//!   to `BackgroundSizing="OuterBorderEdge"` with `AccentFillColorDefault` / `Secondary` /
//!   `Tertiary` (`AccentFillColorDisabled` when disabled), `TextOnAccentFillColorPrimary` /
//!   `Secondary` / `Disabled` foreground ink, and `1px` `AccentControlElevationBorderBrush`
//!   wrapping the `36px` inner pill cleanly in `Right` mode.
//! - `AppBarSeparator`: `1px` `DividerStrokeColorDefault` rule centered vertically with
//!   `AppBarSeparatorMargin = (2, 8, 2, 8)` (`bar_height - 16px` height: `32px` in `Right`,
//!   `44px` in `Bottom`, `24px` in `Collapsed`), hidden from keyboard focus and assistive technology.
//! - Trailing `48px`-wide `⋯` ([`SegoeGlyph::More`], `20px` glyph, `(2, 6, 6, 6)` inner hover pill
//!   margin) overflow button when `!secondary.is_empty()`, painting the open primary bar with
//!   `CommandBarBackgroundOpen` (`AcrylicInAppFillColorDefault`) + `1px` `CardStrokeColorDefault`
//!   (`4px` radius) and hosting [`menu_flyout_panel`] flush (`offset(0)`) below the bar (real
//!   cross-HWND Windows 11 Compositor Acrylic + `THEME_SHADOW_32` + single `MenuPopupThemeTransition`
//!   reveal with zero `SetWindowPos` jitter) in an anchored overlay (`160px..=480px` width) with
//!   `83ms` exit fade, outside-click re-open suppression, `ArrowDown` keyboard trigger, and `Esc`
//!   focus restoration back to `⋯`.
//! - Single-Tab-stop horizontal roving keyboard navigation (`Left`/`Right`/`Home`/`End`, skipping
//!   disabled items and separators), [`focus_ring`], UIA `AccessibilityRole::Toolbar` container
//!   and `AccessibilityRole::Button` items (`pressed` state on toggle buttons).

use crate::{
    components::{
        button::fluent_tooltip,
        menu_flyout::{MenuFlyoutEntry, menu_flyout_panel},
    },
    icons::{IconSource, paint_icon},
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::{accent_elevation_gradient, focus_ring, paint_outer_border_edge_ring},
    },
    tokens::{
        CONTROL_CORNER_RADIUS, DURATION_FASTER_MS, FAST_OUT_SLOW_IN, FluentColors,
        LINE_HEIGHT_CAPTION, SPACE_S, SPACE_XS, STROKE_THIN, TYPE_CAPTION,
    },
};
use nsh_base::button;
use nsh_core::{
    AccessibilityRole, AccessibilityState, Checked, MouseEvent,
    animation::Easing,
    element::{
        AdaptiveColor, FontWeight, Painter, canvas, color as resolve_color, dark, overlay, spawn,
    },
    geometry::{Axis, Bounds, Point, Points, px},
    keymap::When,
    prelude::*,
};
use std::{fmt, rc::Rc};

/// `CommandBarLabelPosition::Bottom` button dimensions (`68×60px`).
const BAR_BOTTOM_WIDTH: f32 = 68.0;
const BAR_BOTTOM_HEIGHT: f32 = 60.0;
/// `CommandBarLabelPosition::Right` outer compact height (`AppBarThemeCompactHeight = 48px`).
const BAR_RIGHT_HEIGHT: f32 = 48.0;
/// WinUI 3 `AppBarButtonInnerBorderMargin = (2, 6, 2, 6)` -> `36px` inner hover/checked pill.
const BAR_RIGHT_INNER_MARGIN_X: f32 = 2.0;
const BAR_RIGHT_INNER_MARGIN_Y: f32 = 6.0;
const BAR_RIGHT_PILL_HEIGHT: f32 = BAR_RIGHT_HEIGHT - 2.0 * BAR_RIGHT_INNER_MARGIN_Y;
/// `CommandBarLabelPosition::Collapsed` compact height (`40px`).
const BAR_COMPACT_HEIGHT: f32 = 40.0;
/// `CommandBarLabelPosition::Collapsed` square width (`40px`).
const BAR_COLLAPSED_WIDTH: f32 = 40.0;
/// Trailing overflow `⋯` button dimensions (`CommandBar_themeresources.xaml:72,839`):
/// `48px` outer width, `20px` `EllipsisIcon` glyph, `(2, 6, 6, 6)` inner hover pill inset.
const BAR_MORE_BUTTON_WIDTH: f32 = 48.0;
const BAR_MORE_GLYPH_SIZE: f32 = 20.0;
const BAR_MORE_INNER_MARGIN_LEFT: f32 = 2.0;
const BAR_MORE_INNER_MARGIN_TOP: f32 = 6.0;
const BAR_MORE_INNER_MARGIN_RIGHT: f32 = 6.0;
const BAR_MORE_INNER_MARGIN_BOTTOM: f32 = 6.0;
/// Inner horizontal padding for `LabelPosition::Bottom` buttons (`4px`).
const BAR_BOTTOM_PAD_X: f32 = 4.0;
/// Inner horizontal padding for `LabelPosition::Right` pill (`10px`, totaling `12px` from outer edge).
const BAR_RIGHT_PAD_X: f32 = 10.0;
/// WinUI 3 `CommandBarOverflowMinWidth` (`160px`) & `CommandBarOverflowMaxWidth` (`480px`),
/// attached flush (`0px` gap) directly below the open primary bar.
const OVERFLOW_MENU_MIN_WIDTH: f32 = 160.0;
const OVERFLOW_MENU_MAX_WIDTH: f32 = 480.0;
const OVERFLOW_POPUP_OFFSET: f32 = 0.0;
/// Standard `AppBarButton` icon size (`16px`).
const BAR_ICON_SIZE: f32 = 16.0;
/// `AppBarSeparator` dimensions (`AppBarSeparator_themeresources.xaml:14`: `Margin="2,8,2,8"` ->
/// `bar_height - 16px` rule height, `1px` width, `0.5px` radius, `2px` horizontal margin).
const BAR_SEPARATOR_WIDTH: f32 = 1.0;
const BAR_SEPARATOR_RADIUS: f32 = 0.5;
const BAR_SEPARATOR_MARGIN_X: f32 = 2.0;
const BAR_SEPARATOR_MARGIN_Y: f32 = 8.0;
/// Outer spacing between items inside the primary command strip (`0px` in `Right` where buttons
/// carry `(2, 6, 2, 6)` inner margins; `2px` in `Bottom`/`Collapsed`).
const BAR_ITEM_GAP_RIGHT: f32 = 0.0;
const BAR_ITEM_GAP_COMPACT: f32 = 2.0;

/// WinUI 3 `CommandBar.DefaultLabelPosition` layout modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandBarLabelPosition {
    /// Stacked `68×60px` vertical icon + caption label below.
    Bottom,
    /// Compact `48px`-tall outer height with `36px` inner hover/checked pill and horizontal icon + label.
    Right,
    /// Compact `40×40px` icon-only button with hover `ToolTip`.
    Collapsed,
}

impl CommandBarLabelPosition {
    /// Returns the bar height in DIPs for this label position.
    #[inline]
    pub const fn bar_height(self) -> f32 {
        match self {
            Self::Bottom => BAR_BOTTOM_HEIGHT,
            Self::Right => BAR_RIGHT_HEIGHT,
            Self::Collapsed => BAR_COMPACT_HEIGHT,
        }
    }

    /// Returns the fixed or minimum button width in DIPs (`None` when content-sized in `Right`).
    #[inline]
    pub const fn button_width(self) -> Option<f32> {
        match self {
            Self::Bottom => Some(BAR_BOTTOM_WIDTH),
            Self::Right => None,
            Self::Collapsed => Some(BAR_COLLAPSED_WIDTH),
        }
    }

    /// Returns the inner hover/checked pill height in DIPs (`36px` in `Right`, full height otherwise).
    #[inline]
    const fn pill_height(self) -> f32 {
        match self {
            Self::Right => BAR_RIGHT_PILL_HEIGHT,
            Self::Bottom => BAR_BOTTOM_HEIGHT,
            Self::Collapsed => BAR_COMPACT_HEIGHT,
        }
    }

    /// Returns the outer flex gap between primary strip items (`0px` in `Right`, `2px` otherwise).
    #[inline]
    const fn item_gap(self) -> f32 {
        match self {
            Self::Right => BAR_ITEM_GAP_RIGHT,
            Self::Bottom | Self::Collapsed => BAR_ITEM_GAP_COMPACT,
        }
    }
}

/// Computes the vertical `AppBarSeparator` rule height (`bar_height - 16px` per
/// `AppBarSeparatorMargin = "2,8,2,8"`).
#[inline]
const fn separator_height(bar_height: f32) -> f32 {
    bar_height - 2.0 * BAR_SEPARATOR_MARGIN_Y
}

/// Primary command strip item matching WinUI 3 `AppBarButton`, `AppBarToggleButton`, and
/// `AppBarSeparator`.
#[derive(Clone)]
pub enum CommandBarItem {
    Button {
        label: SharedString,
        icon: IconSource,
        tooltip: Option<SharedString>,
        disabled: bool,
        on_click: Rc<dyn Fn()>,
    },
    Toggle {
        label: SharedString,
        icon: IconSource,
        tooltip: Option<SharedString>,
        checked: Rc<dyn Fn() -> bool>,
        disabled: bool,
        on_toggle: Rc<dyn Fn(bool)>,
    },
    Separator,
}

impl fmt::Debug for CommandBarItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Button {
                label,
                icon,
                tooltip,
                disabled,
                ..
            } => f
                .debug_struct("Button")
                .field("label", label)
                .field("icon", icon)
                .field("tooltip", tooltip)
                .field("disabled", disabled)
                .finish_non_exhaustive(),
            Self::Toggle {
                label,
                icon,
                tooltip,
                disabled,
                ..
            } => f
                .debug_struct("Toggle")
                .field("label", label)
                .field("icon", icon)
                .field("tooltip", tooltip)
                .field("disabled", disabled)
                .finish_non_exhaustive(),
            Self::Separator => f.write_str("Separator"),
        }
    }
}

impl CommandBarItem {
    /// Creates an enabled `AppBarButton`.
    pub fn button(
        label: impl Into<SharedString>,
        icon: impl Into<IconSource>,
        on_click: impl Fn() + 'static,
    ) -> Self {
        Self::Button {
            label: label.into(),
            icon: icon.into(),
            tooltip: None,
            disabled: false,
            on_click: Rc::new(on_click),
        }
    }

    /// Creates an enabled `AppBarToggleButton` with reactive checked state and toggle callback.
    pub fn toggle(
        label: impl Into<SharedString>,
        icon: impl Into<IconSource>,
        checked: impl Fn() -> bool + 'static,
        on_toggle: impl Fn(bool) + 'static,
    ) -> Self {
        Self::Toggle {
            label: label.into(),
            icon: icon.into(),
            tooltip: None,
            checked: Rc::new(checked),
            disabled: false,
            on_toggle: Rc::new(on_toggle),
        }
    }

    /// Creates a vertical `AppBarSeparator`.
    pub const fn separator() -> Self {
        Self::Separator
    }

    /// Attaches an explicit hover `ToolTip` string (no-op for [`Self::Separator`]).
    pub fn with_tooltip(mut self, tip: impl Into<SharedString>) -> Self {
        let tip = Some(tip.into());
        match &mut self {
            Self::Button { tooltip, .. } | Self::Toggle { tooltip, .. } => {
                *tooltip = tip;
            }
            Self::Separator => {}
        }
        self
    }

    /// Sets the disabled state (no-op for [`Self::Separator`]).
    pub fn with_disabled(mut self, is_disabled: bool) -> Self {
        match &mut self {
            Self::Button { disabled, .. } | Self::Toggle { disabled, .. } => {
                *disabled = is_disabled;
            }
            Self::Separator => {}
        }
        self
    }
}

/// Resolves the hover tooltip text for an item under `label_position`:
/// always falls back to `label` when `Collapsed` so icon-only buttons remain self-describing.
fn effective_tooltip(
    label: &SharedString,
    tooltip: Option<&SharedString>,
    label_position: CommandBarLabelPosition,
) -> Option<SharedString> {
    if let Some(tip) = tooltip {
        Some(tip.clone())
    } else if label_position == CommandBarLabelPosition::Collapsed {
        Some(label.clone())
    } else {
        None
    }
}

#[inline]
fn subtle_button_bg(disabled: bool, hovered: bool, pressed: bool) -> AdaptiveColor {
    if disabled {
        FluentColors::subtle_disabled()
    } else if pressed {
        FluentColors::subtle_tertiary()
    } else if hovered {
        FluentColors::subtle_secondary()
    } else {
        FluentColors::subtle_transparent()
    }
}

#[inline]
fn subtle_button_fg(disabled: bool, pressed: bool) -> AdaptiveColor {
    if disabled {
        FluentColors::text_disabled()
    } else if pressed {
        FluentColors::text_secondary()
    } else {
        FluentColors::text_primary()
    }
}

#[inline]
fn toggle_button_bg(checked: bool, disabled: bool, hovered: bool, pressed: bool) -> AdaptiveColor {
    if checked {
        if disabled {
            FluentColors::accent_disabled()
        } else if pressed {
            FluentColors::accent_tertiary()
        } else if hovered {
            FluentColors::accent_secondary()
        } else {
            FluentColors::accent_default()
        }
    } else {
        subtle_button_bg(disabled, hovered, pressed)
    }
}

#[inline]
fn toggle_button_fg(checked: bool, disabled: bool, pressed: bool) -> AdaptiveColor {
    if checked {
        if disabled {
            FluentColors::text_on_accent_disabled()
        } else if pressed {
            FluentColors::text_on_accent_secondary()
        } else {
            FluentColors::text_on_accent_primary()
        }
    } else {
        subtle_button_fg(disabled, pressed)
    }
}

/// WinUI 3 `MoreButton` (`⋯`) fill matching `AppBarButton_themeresources.xaml`:
/// `SubtleFillColorTertiary` while pressed, `SubtleFillColorSecondary` on hover or while the
/// overflow menu is open (`AppBarButtonBackgroundSubMenuOpened`), and transparent at rest.
#[inline]
fn more_button_bg(open: bool, hovered: bool, pressed: bool) -> AdaptiveColor {
    if pressed {
        FluentColors::subtle_tertiary()
    } else if hovered || open {
        FluentColors::subtle_secondary()
    } else {
        FluentColors::subtle_transparent()
    }
}

/// Primary `CommandBar` container background when closed vs overflow open
/// (`CommandBar_themeresources.xaml:206-214`: `CommandBarBackgroundOpen` =
/// `AcrylicInAppFillColorDefault`).
#[inline]
fn command_bar_bg(open: bool) -> AdaptiveColor {
    if open {
        FluentColors::acrylic_in_app_default()
    } else {
        AdaptiveColor::TRANSPARENT
    }
}

/// Primary `CommandBar` container `1px` border when closed vs overflow open
/// (`CardStrokeColorDefault` when open, transparent when closed).
#[inline]
fn command_bar_border(open: bool) -> AdaptiveColor {
    if open {
        FluentColors::card_stroke()
    } else {
        AdaptiveColor::TRANSPARENT
    }
}

/// Initial `(width, height)` for a checked `AppBarToggleButton`'s `AccentControlElevationBorderBrush`
/// canvas: exact fixed dimensions for `Bottom`/`Collapsed`, and `(0.0, 0.0)` for content-sized
/// `Right` so Frame 0 waits for `on_layout` on the `36px`-tall inner pill instead of flashing a
/// mis-sized square ring.
#[inline]
const fn initial_toggle_box_size(label_position: CommandBarLabelPosition) -> (f32, f32) {
    match label_position.button_width() {
        Some(w) => (w, label_position.pill_height()),
        None => (0.0, 0.0),
    }
}

/// Resolves which enabled slot index acts as the single keyboard Tab stop for the `CommandBar`.
#[inline]
fn command_bar_roving_stop(
    enabled_count: usize,
    focused: Option<usize>,
    last_focused: Option<usize>,
) -> Option<usize> {
    if enabled_count == 0 {
        return None;
    }
    if let Some(idx) = focused
        && idx < enabled_count
    {
        return Some(idx);
    }
    if let Some(idx) = last_focused
        && idx < enabled_count
    {
        return Some(idx);
    }
    Some(0)
}

/// Computes the next enabled slot index for horizontal toolbar navigation (`Left`/`Right` wrap
/// around ends; `Home`/`End` jump to first/last enabled item).
#[inline]
fn command_bar_step_index(
    current: Option<usize>,
    enabled_count: usize,
    delta: isize,
) -> Option<usize> {
    if enabled_count == 0 {
        return None;
    }
    if delta == isize::MIN {
        return Some(0);
    }
    if delta == isize::MAX {
        return Some(enabled_count - 1);
    }
    let cur = current.unwrap_or(0).min(enabled_count - 1);
    let next = if delta < 0 {
        let step = delta.unsigned_abs() % enabled_count;
        (cur + enabled_count - step) % enabled_count
    } else {
        (cur + (delta as usize)) % enabled_count
    };
    Some(next)
}

/// Keystrokes (`ArrowDown` / `Alt+ArrowDown`) that open the overflow flyout when `⋯` is focused.
const OVERFLOW_OPEN_KEYSTROKES: [&str; 2] = ["down", "alt+down"];

#[derive(Clone, Copy)]
struct ToolbarRoving {
    focused: Signal<Option<usize>>,
    last_focused: Signal<Option<usize>>,
    stop: Memo<Option<usize>>,
}

fn render_icon(icon: IconSource, fg_fn: impl Fn() -> AdaptiveColor + 'static) -> impl IntoElement {
    let width = icon.width_for_size(BAR_ICON_SIZE);
    canvas(move || paint_icon(icon, BAR_ICON_SIZE, resolve_color(fg_fn())))
        .w(px(width))
        .h(px(BAR_ICON_SIZE))
        .flex_shrink(0.0)
        .pointer_events(PointerEvents::None)
}

fn render_item_content(
    label: SharedString,
    icon: IconSource,
    label_position: CommandBarLabelPosition,
    fg_fn: Rc<dyn Fn() -> AdaptiveColor>,
) -> AnyElement {
    let fg_icon = Rc::clone(&fg_fn);
    let icon_el = render_icon(icon, move || fg_icon());

    match label_position {
        CommandBarLabelPosition::Bottom => {
            let fg_text = Rc::clone(&fg_fn);
            view()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(SPACE_XS))
                .pointer_events(PointerEvents::None)
                .child(icon_el)
                .child(
                    text(label)
                        .max_w(px(BAR_BOTTOM_WIDTH - BAR_BOTTOM_PAD_X * 2.0))
                        .text_size(px(TYPE_CAPTION))
                        .line_height(px(LINE_HEIGHT_CAPTION))
                        .font_weight(FontWeight::NORMAL)
                        .text_center()
                        .text_color(move || fg_text()),
                )
                .into_element()
        }
        CommandBarLabelPosition::Right => {
            let fg_text = Rc::clone(&fg_fn);
            view()
                .flex_row()
                .items_center()
                .justify_center()
                .gap(px(SPACE_S))
                .pointer_events(PointerEvents::None)
                .child(icon_el)
                .child(
                    text(label)
                        .whitespace_nowrap()
                        .text_size(px(TYPE_CAPTION))
                        .line_height(px(LINE_HEIGHT_CAPTION))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(move || fg_text()),
                )
                .into_element()
        }
        CommandBarLabelPosition::Collapsed => view()
            .items_center()
            .justify_center()
            .pointer_events(PointerEvents::None)
            .child(icon_el)
            .into_element(),
    }
}

fn render_app_bar_button(
    label: SharedString,
    icon: IconSource,
    tooltip: Option<SharedString>,
    disabled: bool,
    on_click: Rc<dyn Fn()>,
    label_position: CommandBarLabelPosition,
    roving_slot: Option<(usize, ElementRef, ToolbarRoving)>,
) -> AnyElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let tip = effective_tooltip(&label, tooltip.as_ref(), label_position);
    let a11y_label = label.clone();
    let is_right = label_position == CommandBarLabelPosition::Right;

    let mut btn = if disabled {
        let fg_fn: Rc<dyn Fn() -> AdaptiveColor> = Rc::new(FluentColors::text_disabled);
        let content = render_item_content(label, icon, label_position, fg_fn);
        let base = button()
            .relative()
            .disabled(true)
            .focusable(false)
            .flex_shrink(0.0)
            .h(px(label_position.bar_height()))
            .rounded(px(CONTROL_CORNER_RADIUS))
            .items_center()
            .justify_center()
            .accessibility_label(Some(a11y_label));

        if is_right {
            let inner_pill = view()
                .relative()
                .h(px(BAR_RIGHT_PILL_HEIGHT))
                .px(px(BAR_RIGHT_PAD_X))
                .rounded(px(CONTROL_CORNER_RADIUS))
                .items_center()
                .justify_center()
                .bg(FluentColors::subtle_disabled())
                .pointer_events(PointerEvents::None)
                .child(content);
            base.px(px(BAR_RIGHT_INNER_MARGIN_X))
                .py(px(BAR_RIGHT_INNER_MARGIN_Y))
                .bg(AdaptiveColor::TRANSPARENT)
                .child(inner_pill)
        } else {
            base.bg(FluentColors::subtle_disabled()).child(content)
        }
    } else {
        let hovered = signal(false);
        let pressed = signal(false);
        let fg_fn: Rc<dyn Fn() -> AdaptiveColor> =
            Rc::new(move || subtle_button_fg(false, pressed.get()));
        let content = render_item_content(label, icon, label_position, fg_fn);

        let mut b = button()
            .relative()
            .disabled(false)
            .flex_shrink(0.0)
            .h(px(label_position.bar_height()))
            .rounded(px(CONTROL_CORNER_RADIUS))
            .items_center()
            .justify_center()
            .focus_visible(focus_ring)
            .accessibility_label(Some(a11y_label))
            .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| {
                if hovered.get_untracked() {
                    hovered.set(false);
                }
                if pressed.get_untracked() {
                    pressed.set(false);
                }
            })
            .on_press_down(move |_: &()| {
                pressed.set(true);
                if let Some((slot, _, roving)) = roving_slot {
                    roving.last_focused.set(Some(slot));
                }
            })
            .on_press_up(move |_: &()| {
                if pressed.get_untracked() {
                    pressed.set(false);
                }
            })
            .on_press(move |_: &()| on_click());

        b = if is_right {
            let inner_pill = view()
                .relative()
                .h(px(BAR_RIGHT_PILL_HEIGHT))
                .px(px(BAR_RIGHT_PAD_X))
                .rounded(px(CONTROL_CORNER_RADIUS))
                .items_center()
                .justify_center()
                .bg(move || subtle_button_bg(false, hovered.get(), pressed.get()))
                .transition_colors()
                .duration(move || {
                    if reduce_motion() {
                        0.0
                    } else {
                        DURATION_FASTER_MS
                    }
                })
                .ease_bezier(x1, y1, x2, y2)
                .pointer_events(PointerEvents::None)
                .child(content);
            b.px(px(BAR_RIGHT_INNER_MARGIN_X))
                .py(px(BAR_RIGHT_INNER_MARGIN_Y))
                .bg(AdaptiveColor::TRANSPARENT)
                .child(inner_pill)
        } else {
            b.bg(move || subtle_button_bg(false, hovered.get(), pressed.get()))
                .transition_colors()
                .duration(move || {
                    if reduce_motion() {
                        0.0
                    } else {
                        DURATION_FASTER_MS
                    }
                })
                .ease_bezier(x1, y1, x2, y2)
                .child(content)
        };

        if let Some((slot, node_ref, roving)) = roving_slot {
            node_ref.on_focus_in(move || {
                batch(|| {
                    roving.focused.set(Some(slot));
                    roving.last_focused.set(Some(slot));
                });
            });
            node_ref.on_focus_out(move || {
                if pressed.get_untracked() {
                    pressed.set(false);
                }
                if roving.focused.get_untracked() == Some(slot) {
                    roving.focused.set(None);
                }
            });
            b = b
                .element_ref(&node_ref)
                .focusable(move || roving.stop.get() == Some(slot));
        }
        b
    };

    btn = match label_position {
        CommandBarLabelPosition::Bottom => btn.w(px(BAR_BOTTOM_WIDTH)).px(px(BAR_BOTTOM_PAD_X)),
        CommandBarLabelPosition::Right => btn,
        CommandBarLabelPosition::Collapsed => btn.w(px(BAR_COLLAPSED_WIDTH)).p(px(0.0)),
    };

    if let Some(tip_text) = tip {
        btn = btn.tooltip(fluent_tooltip(Placement::Bottom, move || tip_text.clone()));
    }

    btn.into_element()
}

#[allow(clippy::too_many_arguments)]
fn render_app_bar_toggle_button(
    label: SharedString,
    icon: IconSource,
    tooltip: Option<SharedString>,
    checked: Rc<dyn Fn() -> bool>,
    disabled: bool,
    on_toggle: Rc<dyn Fn(bool)>,
    label_position: CommandBarLabelPosition,
    roving_slot: Option<(usize, ElementRef, ToolbarRoving)>,
) -> AnyElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let is_checked = computed(move || checked());
    let tip = effective_tooltip(&label, tooltip.as_ref(), label_position);
    let a11y_label = label.clone();
    let is_right = label_position == CommandBarLabelPosition::Right;

    let mut btn = if disabled {
        let fg_fn: Rc<dyn Fn() -> AdaptiveColor> =
            Rc::new(move || toggle_button_fg(is_checked.get(), true, false));
        let content = render_item_content(label, icon, label_position, fg_fn);
        let base = button()
            .relative()
            .disabled(true)
            .focusable(false)
            .flex_shrink(0.0)
            .h(px(label_position.bar_height()))
            .rounded(px(CONTROL_CORNER_RADIUS))
            .items_center()
            .justify_center()
            .accessibility_label(Some(a11y_label))
            .accessibility_state(move || AccessibilityState {
                disabled: true,
                pressed: Some(if is_checked.get() {
                    Checked::True
                } else {
                    Checked::False
                }),
                ..Default::default()
            });

        if is_right {
            let inner_pill = view()
                .relative()
                .h(px(BAR_RIGHT_PILL_HEIGHT))
                .px(px(BAR_RIGHT_PAD_X))
                .rounded(px(CONTROL_CORNER_RADIUS))
                .items_center()
                .justify_center()
                .bg(move || toggle_button_bg(is_checked.get(), true, false, false))
                .pointer_events(PointerEvents::None)
                .child(content);
            base.px(px(BAR_RIGHT_INNER_MARGIN_X))
                .py(px(BAR_RIGHT_INNER_MARGIN_Y))
                .bg(AdaptiveColor::TRANSPARENT)
                .child(inner_pill)
        } else {
            base.bg(move || toggle_button_bg(is_checked.get(), true, false, false))
                .child(content)
        }
    } else {
        let hovered = signal(false);
        let pressed = signal(false);
        let box_size = signal(initial_toggle_box_size(label_position));

        let fg_fn: Rc<dyn Fn() -> AdaptiveColor> =
            Rc::new(move || toggle_button_fg(is_checked.get(), false, pressed.get()));
        let content = render_item_content(label, icon, label_position, fg_fn);

        // Checked `AppBarToggleButton` uses `BackgroundSizing="OuterBorderEdge"` with `1px`
        // `AccentControlElevationBorderBrush` (cleared on press and when disabled), mounted inside
        // the `36px` inner pill in `Right` mode so the bevel hugs the pill cleanly.
        // Short-circuit `!is_checked` first so unchecked hover/press triggers zero canvas repaints.
        let border_overlay = canvas(move || {
            if !is_checked.get() || pressed.get() {
                return Painter::new();
            }
            let (w, h) = box_size.get();
            if w <= 2.0 || h <= 2.0 {
                return Painter::new();
            }
            paint_outer_border_edge_ring(
                Painter::new(),
                w,
                h,
                CONTROL_CORNER_RADIUS,
                accent_elevation_gradient(h, dark()),
            )
        })
        .absolute()
        .inset(px(0.0))
        .pointer_events(PointerEvents::None);

        let update_box_size = move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            let h = b.size.height.0;
            let (pw, ph) = box_size.get_untracked();
            if (pw - w).abs() > 0.01 || (ph - h).abs() > 0.01 {
                box_size.set((w, h));
            }
        };

        let mut b = button()
            .relative()
            .disabled(false)
            .flex_shrink(0.0)
            .h(px(label_position.bar_height()))
            .rounded(px(CONTROL_CORNER_RADIUS))
            .items_center()
            .justify_center()
            .focus_visible(focus_ring)
            .accessibility_label(Some(a11y_label))
            .accessibility_state(move || AccessibilityState {
                disabled: false,
                pressed: Some(if is_checked.get() {
                    Checked::True
                } else {
                    Checked::False
                }),
                ..Default::default()
            })
            .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| {
                if hovered.get_untracked() {
                    hovered.set(false);
                }
                if pressed.get_untracked() {
                    pressed.set(false);
                }
            })
            .on_press_down(move |_: &()| {
                pressed.set(true);
                if let Some((slot, _, roving)) = roving_slot {
                    roving.last_focused.set(Some(slot));
                }
            })
            .on_press_up(move |_: &()| {
                if pressed.get_untracked() {
                    pressed.set(false);
                }
            })
            .on_press(move |_: &()| {
                let next = !is_checked.get_untracked();
                on_toggle(next);
            });

        b = if is_right {
            let inner_pill = view()
                .relative()
                .h(px(BAR_RIGHT_PILL_HEIGHT))
                .px(px(BAR_RIGHT_PAD_X))
                .rounded(px(CONTROL_CORNER_RADIUS))
                .items_center()
                .justify_center()
                .bg(move || toggle_button_bg(is_checked.get(), false, hovered.get(), pressed.get()))
                .transition_colors()
                .duration(move || {
                    if reduce_motion() {
                        0.0
                    } else {
                        DURATION_FASTER_MS
                    }
                })
                .ease_bezier(x1, y1, x2, y2)
                .pointer_events(PointerEvents::None)
                .on_layout(update_box_size)
                .child(content)
                .child(border_overlay);
            b.px(px(BAR_RIGHT_INNER_MARGIN_X))
                .py(px(BAR_RIGHT_INNER_MARGIN_Y))
                .bg(AdaptiveColor::TRANSPARENT)
                .child(inner_pill)
        } else {
            b.bg(move || toggle_button_bg(is_checked.get(), false, hovered.get(), pressed.get()))
                .transition_colors()
                .duration(move || {
                    if reduce_motion() {
                        0.0
                    } else {
                        DURATION_FASTER_MS
                    }
                })
                .ease_bezier(x1, y1, x2, y2)
                .on_layout(update_box_size)
                .child(content)
                .child(border_overlay)
        };

        if let Some((slot, node_ref, roving)) = roving_slot {
            node_ref.on_focus_in(move || {
                batch(|| {
                    roving.focused.set(Some(slot));
                    roving.last_focused.set(Some(slot));
                });
            });
            node_ref.on_focus_out(move || {
                if pressed.get_untracked() {
                    pressed.set(false);
                }
                if roving.focused.get_untracked() == Some(slot) {
                    roving.focused.set(None);
                }
            });
            b = b
                .element_ref(&node_ref)
                .focusable(move || roving.stop.get() == Some(slot));
        }
        b
    };

    btn = match label_position {
        CommandBarLabelPosition::Bottom => btn.w(px(BAR_BOTTOM_WIDTH)).px(px(BAR_BOTTOM_PAD_X)),
        CommandBarLabelPosition::Right => btn,
        CommandBarLabelPosition::Collapsed => btn.w(px(BAR_COLLAPSED_WIDTH)).p(px(0.0)),
    };

    if let Some(tip_text) = tip {
        btn = btn.tooltip(fluent_tooltip(Placement::Bottom, move || tip_text.clone()));
    }

    btn.into_element()
}

fn render_app_bar_separator(bar_height: f32) -> AnyElement {
    view()
        .focusable(false)
        .role(AccessibilityRole::None)
        .accessibility_elements_hidden(true)
        .h(px(bar_height))
        .mx(px(BAR_SEPARATOR_MARGIN_X))
        .items_center()
        .justify_center()
        .flex_shrink(0.0)
        .pointer_events(PointerEvents::None)
        .child(
            view()
                .w(px(BAR_SEPARATOR_WIDTH))
                .h(px(separator_height(bar_height)))
                .rounded(px(BAR_SEPARATOR_RADIUS))
                .bg(FluentColors::divider_stroke()),
        )
        .into_element()
}

fn render_overflow_button(
    secondary: Vec<MenuFlyoutEntry>,
    bar_height: f32,
    open: Signal<bool>,
    more_slot: usize,
    trigger_ref: ElementRef,
    roving: ToolbarRoving,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let secondary_rc = Rc::new(secondary);
    let mounted = signal(false);
    let closing = signal(false);
    let hovered = signal(false);
    let pressed = signal(false);
    let suppress_next_open = stored(false);
    let generation = stored(0_u64);
    let close_task: Stored<Option<Spawned<()>>> = stored(None);
    let flyout_opacity = animated_value(1.0_f32);
    let anchor_ref = element_ref();

    let cancel_close_task = move || {
        if let Some(task) = close_task.try_with(Option::take).flatten() {
            task.cancel();
        }
    };

    cleanup(move || {
        cancel_close_task();
        flyout_opacity.stop();
    });

    effect(move || {
        if open.get() {
            cancel_close_task();
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            let was_mounted = mounted.get_untracked();
            let was_closing = closing.get_untracked();
            mounted.set(true);
            closing.set(false);
            if was_mounted && was_closing {
                flyout_opacity.stop();
                if reduce_motion() {
                    flyout_opacity.set(1.0);
                } else {
                    let _ = flyout_opacity.timing(1.0, DURATION_FASTER_MS, Easing::Linear);
                }
            }
        } else if mounted.get_untracked() && !closing.get_untracked() {
            cancel_close_task();
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            if reduce_motion() {
                flyout_opacity.stop();
                flyout_opacity.set(1.0);
                mounted.set(false);
                closing.set(false);
            } else {
                closing.set(true);
                flyout_opacity.stop();
                let fade_end = flyout_opacity.timing(0.0, DURATION_FASTER_MS, Easing::Linear);
                let task = spawn(async move {
                    let _ = fade_end.await;
                    if generation.try_with(|cur| *cur) == Some(g) {
                        mounted.try_set(false);
                        closing.try_set(false);
                    }
                });
                close_task.replace(Some(task));
            }
        }
    });

    let more_glyph = canvas(move || {
        let ink = resolve_color(if pressed.get() {
            FluentColors::text_secondary()
        } else {
            FluentColors::text_primary()
        });
        paint_segoe_glyph(SegoeGlyph::More, BAR_MORE_GLYPH_SIZE, ink)
    })
    .size(px(BAR_MORE_GLYPH_SIZE))
    .pointer_events(PointerEvents::None);

    let more_pill_width =
        BAR_MORE_BUTTON_WIDTH - BAR_MORE_INNER_MARGIN_LEFT - BAR_MORE_INNER_MARGIN_RIGHT;
    let more_pill_height =
        (bar_height - BAR_MORE_INNER_MARGIN_TOP - BAR_MORE_INNER_MARGIN_BOTTOM).max(0.0);
    let more_pill = view()
        .w(px(more_pill_width))
        .h(px(more_pill_height))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .items_center()
        .justify_center()
        .bg(move || more_button_bg(open.get(), hovered.get(), pressed.get()))
        .transition_colors()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FASTER_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2)
        .pointer_events(PointerEvents::None)
        .child(more_glyph);

    trigger_ref.on_focus_in(move || {
        batch(|| {
            roving.focused.set(Some(more_slot));
            roving.last_focused.set(Some(more_slot));
        });
    });
    trigger_ref.on_focus_out(move || {
        if pressed.get_untracked() {
            pressed.set(false);
        }
        if roving.focused.get_untracked() == Some(more_slot) {
            roving.focused.set(None);
        }
    });

    effect(move || {
        if roving.focused.get() != Some(more_slot) || open.get() {
            return;
        }
        let opts = KeyOptions {
            when: When::Always,
            repeat: false,
            for_focus: true,
            ..Default::default()
        };
        for key_name in OVERFLOW_OPEN_KEYSTROKES {
            on_key_with(key_name, opts, move |_| {
                if !open.get_untracked() {
                    suppress_next_open.replace(false);
                    open.set(true);
                }
            });
        }
    });

    let more_btn = button()
        .element_ref(&trigger_ref)
        .relative()
        .flex_shrink(0.0)
        .focusable(move || roving.stop.get() == Some(more_slot))
        .has_popup(true)
        .expanded(move || Some(open.get()))
        .w(px(BAR_MORE_BUTTON_WIDTH))
        .h(px(bar_height))
        .pl(px(BAR_MORE_INNER_MARGIN_LEFT))
        .pt(px(BAR_MORE_INNER_MARGIN_TOP))
        .pr(px(BAR_MORE_INNER_MARGIN_RIGHT))
        .pb(px(BAR_MORE_INNER_MARGIN_BOTTOM))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .items_center()
        .justify_center()
        .bg(AdaptiveColor::TRANSPARENT)
        .focus_visible(focus_ring)
        .accessibility_label(Some(SharedString::from("See more")))
        .tooltip(fluent_tooltip(Placement::Bottom, || {
            SharedString::from("See more")
        }))
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            if hovered.get_untracked() {
                hovered.set(false);
            }
            if pressed.get_untracked() {
                pressed.set(false);
            }
            suppress_next_open.replace(false);
        })
        .on_press_down(move |_: &()| {
            pressed.set(true);
            roving.last_focused.set(Some(more_slot));
        })
        .on_press_up(move |_: &()| {
            if pressed.get_untracked() {
                pressed.set(false);
            }
        })
        .on_press(move |_: &()| {
            if suppress_next_open.replace(false) {
                return;
            }
            open.set(!open.get_untracked());
        })
        .child(more_pill);

    // Secondary `menu_flyout_panel` is built lazily only while `mounted` is true (zero rebuilds
    // while closed), owns its single `250ms` `MenuPopupThemeTransition` reveal + cross-HWND
    // Acrylic surface + `shadow_bounds_reserve`, while this outer overlay drives only the `83ms`
    // exit fade and dismiss/focus restoration, attached flush (`offset(0)`) below the bar.
    let overflow_overlay = when(
        move || mounted.get(),
        move || {
            let entries = (*secondary_rc).clone();
            let close_fn: Rc<dyn Fn()> = Rc::new(move || open.set(false));
            let content = menu_flyout_panel(entries, close_fn);

            flyout_opacity.stop();
            flyout_opacity.set(1.0);

            overlay()
                .anchor(&anchor_ref)
                .placement(Placement::Bottom)
                .align(Align::End)
                .offset(px(OVERFLOW_POPUP_OFFSET))
                .margin(px(8.0))
                .closing(move || closing.get())
                .bind_opacity(&flyout_opacity)
                .pointer_events(move || {
                    if closing.get() {
                        PointerEvents::None
                    } else {
                        PointerEvents::Auto
                    }
                })
                .on_press_outside(move |_: &Point<Points>| {
                    if hovered.get_untracked() {
                        suppress_next_open.replace(true);
                    }
                    open.set(false);
                })
                .on_cancel(move || {
                    suppress_next_open.replace(false);
                    open.set(false);
                    batch(|| {
                        roving.focused.set(Some(more_slot));
                        roving.last_focused.set(Some(more_slot));
                    });
                    trigger_ref.focus();
                })
                .child(
                    view()
                        .min_w(px(OVERFLOW_MENU_MIN_WIDTH))
                        .max_w(px(OVERFLOW_MENU_MAX_WIDTH))
                        .flex_col()
                        .items_stretch()
                        .child(content),
                )
        },
    );

    view()
        .element_ref(&anchor_ref)
        .flex_shrink(0.0)
        .child(more_btn)
        .child(overflow_overlay)
}

/// Official WinUI 3 `CommandBar` hosting primary [`CommandBarItem`]s (`AppBarButton`,
/// `AppBarToggleButton`, `AppBarSeparator`) and optional secondary overflow [`MenuFlyoutEntry`]s
/// behind a trailing `⋯` ([`SegoeGlyph::More`]) button.
pub fn command_bar(
    primary: Vec<CommandBarItem>,
    secondary: Vec<MenuFlyoutEntry>,
    label_position: CommandBarLabelPosition,
) -> impl IntoElement {
    let bar_height = label_position.bar_height();
    let has_overflow = !secondary.is_empty();

    // Assign dense roving-focus slots to every enabled interactive item (primary buttons, primary
    // toggles, and the trailing `⋯` overflow button), skipping disabled items and separators.
    let mut slot_refs: Vec<ElementRef> =
        Vec::with_capacity(primary.len() + usize::from(has_overflow));
    let primary_slots: Vec<Option<(usize, ElementRef)>> = primary
        .iter()
        .map(|item| match item {
            CommandBarItem::Button {
                disabled: false, ..
            }
            | CommandBarItem::Toggle {
                disabled: false, ..
            } => {
                let slot = slot_refs.len();
                let node_ref = element_ref();
                slot_refs.push(node_ref);
                Some((slot, node_ref))
            }
            _ => None,
        })
        .collect();
    let overflow_slot = if has_overflow {
        let slot = slot_refs.len();
        let node_ref = element_ref();
        slot_refs.push(node_ref);
        Some((slot, node_ref))
    } else {
        None
    };

    let enabled_count = slot_refs.len();
    let focused = signal(Option::<usize>::None);
    let last_focused = signal(Option::<usize>::None);
    let stop =
        computed(move || command_bar_roving_stop(enabled_count, focused.get(), last_focused.get()));
    let roving = ToolbarRoving {
        focused,
        last_focused,
        stop,
    };
    let overflow_open = signal(false);

    // Horizontal toolbar roving focus (`Left`/`Right` wrapping, `Home`/`End`), active only while
    // a toolbar item holds focus and the overflow menu is closed.
    if enabled_count > 1 {
        let refs_rc = Rc::new(slot_refs);
        effect(move || {
            if focused.get().is_none() || overflow_open.get() {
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
                let refs = Rc::clone(&refs_rc);
                on_key_with(key_name, opts, move |_| {
                    let cur = focused.get_untracked();
                    let Some(next) = command_bar_step_index(cur, refs.len(), delta) else {
                        return;
                    };
                    if cur == Some(next) {
                        return;
                    }
                    batch(|| {
                        focused.set(Some(next));
                        last_focused.set(Some(next));
                    });
                    refs[next].focus();
                });
            }
        });
    }

    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let mut bar = view()
        .flex_row()
        .items_center()
        .self_start()
        .min_h(px(bar_height))
        .gap(px(label_position.item_gap()))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .bg(move || command_bar_bg(overflow_open.get()))
        .style_with(move |s| {
            let open = overflow_open.get();
            s.outline(px(if open { STROKE_THIN } else { 0.0 }))
                .outline_color(command_bar_border(open))
                .outline_offset(px(0.0))
        })
        .transition_colors()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FASTER_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2)
        .role(AccessibilityRole::Toolbar)
        .accessibility_orientation(Some(Axis::Horizontal));

    for (item, slot_entry) in primary.into_iter().zip(primary_slots) {
        let roving_slot = slot_entry.map(|(slot, node_ref)| (slot, node_ref, roving));
        let child = match item {
            CommandBarItem::Button {
                label,
                icon,
                tooltip,
                disabled,
                on_click,
            } => render_app_bar_button(
                label,
                icon,
                tooltip,
                disabled,
                on_click,
                label_position,
                roving_slot,
            ),
            CommandBarItem::Toggle {
                label,
                icon,
                tooltip,
                checked,
                disabled,
                on_toggle,
            } => render_app_bar_toggle_button(
                label,
                icon,
                tooltip,
                checked,
                disabled,
                on_toggle,
                label_position,
                roving_slot,
            ),
            CommandBarItem::Separator => render_app_bar_separator(bar_height),
        };
        bar = bar.child(child);
    }

    if let Some((more_slot, trigger_ref)) = overflow_slot {
        bar = bar.child(render_overflow_button(
            secondary,
            bar_height,
            overflow_open,
            more_slot,
            trigger_ref,
            roving,
        ));
    }

    bar
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_bar_layout_dimensions_match_winui3_spec() {
        assert_eq!(CommandBarLabelPosition::Bottom.bar_height(), 60.0);
        assert_eq!(CommandBarLabelPosition::Bottom.button_width(), Some(68.0));
        assert_eq!(CommandBarLabelPosition::Bottom.pill_height(), 60.0);
        assert_eq!(CommandBarLabelPosition::Right.bar_height(), 48.0);
        assert_eq!(CommandBarLabelPosition::Right.button_width(), None);
        assert_eq!(CommandBarLabelPosition::Right.pill_height(), 36.0);
        assert_eq!(CommandBarLabelPosition::Right.item_gap(), 0.0);
        assert_eq!(CommandBarLabelPosition::Collapsed.bar_height(), 40.0);
        assert_eq!(
            CommandBarLabelPosition::Collapsed.button_width(),
            Some(40.0)
        );
        assert_eq!(CommandBarLabelPosition::Collapsed.pill_height(), 40.0);
        assert_eq!(
            initial_toggle_box_size(CommandBarLabelPosition::Bottom),
            (68.0, 60.0)
        );
        assert_eq!(
            initial_toggle_box_size(CommandBarLabelPosition::Right),
            (0.0, 0.0)
        );
        assert_eq!(
            initial_toggle_box_size(CommandBarLabelPosition::Collapsed),
            (40.0, 40.0)
        );
        assert_eq!(BAR_BOTTOM_PAD_X, 4.0);
        assert_eq!(BAR_RIGHT_INNER_MARGIN_X, 2.0);
        assert_eq!(BAR_RIGHT_INNER_MARGIN_Y, 6.0);
        assert_eq!(BAR_RIGHT_PILL_HEIGHT, 36.0);
        assert_eq!(BAR_RIGHT_PAD_X, 10.0);
        assert_eq!(BAR_RIGHT_INNER_MARGIN_X + BAR_RIGHT_PAD_X, 12.0);
        assert_eq!(BAR_MORE_BUTTON_WIDTH, 48.0);
        assert_eq!(BAR_MORE_GLYPH_SIZE, 20.0);
        assert_eq!(BAR_MORE_INNER_MARGIN_LEFT, 2.0);
        assert_eq!(BAR_MORE_INNER_MARGIN_TOP, 6.0);
        assert_eq!(BAR_MORE_INNER_MARGIN_RIGHT, 6.0);
        assert_eq!(BAR_MORE_INNER_MARGIN_BOTTOM, 6.0);
        assert_eq!(OVERFLOW_MENU_MIN_WIDTH, 160.0);
        assert_eq!(OVERFLOW_MENU_MAX_WIDTH, 480.0);
        assert_eq!(OVERFLOW_POPUP_OFFSET, 0.0);
        assert_eq!(BAR_SEPARATOR_WIDTH, 1.0);
        assert_eq!(
            separator_height(CommandBarLabelPosition::Right.bar_height()),
            32.0
        );
        assert_eq!(
            separator_height(CommandBarLabelPosition::Bottom.bar_height()),
            44.0
        );
        assert_eq!(
            separator_height(CommandBarLabelPosition::Collapsed.bar_height()),
            24.0
        );
        assert_eq!(BAR_SEPARATOR_MARGIN_X, 2.0);
        assert_eq!(BAR_SEPARATOR_MARGIN_Y, 8.0);
        assert_eq!(CONTROL_CORNER_RADIUS, 4.0);
        assert_eq!(BAR_ICON_SIZE, 16.0);
        assert_eq!(SegoeGlyph::More.codepoint(), '\u{E712}');
        assert!(!SegoeGlyph::More.path().is_empty());
    }

    #[test]
    fn command_bar_item_builders_and_tooltip_fallback() {
        let icon = IconSource::path("M0 0h16v16H0z");
        let btn = CommandBarItem::button("Save", icon, || {})
            .with_tooltip("Save document (Ctrl+S)")
            .with_disabled(true);
        match &btn {
            CommandBarItem::Button {
                label,
                tooltip,
                disabled,
                ..
            } => {
                assert_eq!(label.as_ref(), "Save");
                assert_eq!(tooltip.as_deref(), Some("Save document (Ctrl+S)"));
                assert!(*disabled);
            }
            _ => panic!("expected Button"),
        }
        assert!(format!("{btn:?}").contains("Save"));

        let toggle = CommandBarItem::toggle("Wrap", icon, || true, |_| {});
        assert!(format!("{toggle:?}").contains("Wrap"));

        let sep = CommandBarItem::separator()
            .with_tooltip("ignored")
            .with_disabled(true);
        assert!(matches!(sep, CommandBarItem::Separator));
        assert_eq!(format!("{sep:?}"), "Separator");

        let label = SharedString::from("Share");
        assert_eq!(
            effective_tooltip(&label, None, CommandBarLabelPosition::Right),
            None
        );
        assert_eq!(
            effective_tooltip(&label, None, CommandBarLabelPosition::Bottom),
            None
        );
        assert_eq!(
            effective_tooltip(&label, None, CommandBarLabelPosition::Collapsed).as_deref(),
            Some("Share")
        );
        let custom = SharedString::from("Share link");
        assert_eq!(
            effective_tooltip(&label, Some(&custom), CommandBarLabelPosition::Right).as_deref(),
            Some("Share link")
        );
    }

    #[test]
    fn toggle_subtle_and_more_color_states_match_winui3_tokens() {
        assert_eq!(
            subtle_button_bg(false, false, false),
            FluentColors::subtle_transparent()
        );
        assert_eq!(
            subtle_button_bg(false, true, false),
            FluentColors::subtle_secondary()
        );
        assert_eq!(
            subtle_button_bg(false, true, true),
            FluentColors::subtle_tertiary()
        );
        assert_eq!(
            subtle_button_bg(true, true, true),
            FluentColors::subtle_disabled()
        );
        assert_eq!(
            toggle_button_bg(true, false, false, false),
            FluentColors::accent_default()
        );
        assert_eq!(
            toggle_button_bg(true, false, true, false),
            FluentColors::accent_secondary()
        );
        assert_eq!(
            toggle_button_bg(true, false, true, true),
            FluentColors::accent_tertiary()
        );
        assert_eq!(
            toggle_button_bg(true, true, true, true),
            FluentColors::accent_disabled()
        );
        assert_eq!(
            toggle_button_fg(true, false, false),
            FluentColors::text_on_accent_primary()
        );
        assert_eq!(
            toggle_button_fg(true, false, true),
            FluentColors::text_on_accent_secondary()
        );
        assert_eq!(
            toggle_button_fg(true, true, false),
            FluentColors::text_on_accent_disabled()
        );
        // `MoreButton` uses `SubtleFillColorSecondary` while open (so pressing it still dims to
        // `SubtleFillColorTertiary`).
        assert_eq!(
            more_button_bg(false, false, false),
            FluentColors::subtle_transparent()
        );
        assert_eq!(
            more_button_bg(false, true, false),
            FluentColors::subtle_secondary()
        );
        assert_eq!(
            more_button_bg(true, false, false),
            FluentColors::subtle_secondary()
        );
        assert_eq!(
            more_button_bg(true, true, true),
            FluentColors::subtle_tertiary()
        );
        // Primary `CommandBar` open chrome (`CommandBarBackgroundOpen` + `CardStrokeColorDefault`).
        assert_eq!(command_bar_bg(false), AdaptiveColor::TRANSPARENT);
        assert_eq!(command_bar_bg(true), FluentColors::acrylic_in_app_default());
        assert_eq!(command_bar_border(false), AdaptiveColor::TRANSPARENT);
        assert_eq!(command_bar_border(true), FluentColors::card_stroke());
    }

    #[test]
    fn toolbar_roving_stop_and_arrow_navigation_wrap_cleanly() {
        assert_eq!(command_bar_roving_stop(0, None, None), None);
        assert_eq!(command_bar_roving_stop(3, None, None), Some(0));
        assert_eq!(command_bar_roving_stop(3, None, Some(2)), Some(2));
        assert_eq!(command_bar_roving_stop(3, Some(1), Some(2)), Some(1));
        assert_eq!(command_bar_roving_stop(2, Some(5), Some(4)), Some(0));

        assert_eq!(command_bar_step_index(None, 0, 1), None);
        assert_eq!(command_bar_step_index(Some(0), 3, 1), Some(1));
        assert_eq!(command_bar_step_index(Some(2), 3, 1), Some(0));
        assert_eq!(command_bar_step_index(Some(0), 3, -1), Some(2));
        assert_eq!(command_bar_step_index(Some(1), 3, -1), Some(0));
        assert_eq!(command_bar_step_index(Some(1), 3, isize::MIN), Some(0));
        assert_eq!(command_bar_step_index(Some(1), 3, isize::MAX), Some(2));
        assert_eq!(command_bar_step_index(Some(0), 1, 1), Some(0));
        assert_eq!(command_bar_step_index(Some(0), 1, -1), Some(0));
    }

    #[test]
    fn overflow_open_keystrokes_parse_cleanly() {
        assert_eq!(OVERFLOW_OPEN_KEYSTROKES, ["down", "alt+down"]);
        for stroke in OVERFLOW_OPEN_KEYSTROKES {
            assert!(
                nsh_core::keymap::Keystroke::parse_with(stroke, false).is_ok(),
                "expected valid keystroke: {stroke}"
            );
        }
    }
}
