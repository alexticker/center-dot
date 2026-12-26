//! Official Microsoft WinUI 3 `CommandBar`, `AppBarButton`, `AppBarToggleButton`, and
//! `AppBarSeparator` (`CommandBar_themeresources.xaml`, `AppBarButton_themeresources.xaml`,
//! `AppBarToggleButton_themeresources.xaml`, `AppBarSeparator_themeresources.xaml`).
//!
//! Fidelity guarantees:
//! - Three official `DefaultLabelPosition` layouts ([`CommandBarLabelPosition`]):
//!   - [`CommandBarLabelPosition::Bottom`]: `68×60px` stacked `16px` icon + `12px` caption label.
//!   - [`CommandBarLabelPosition::Right`]: `34px`-tall compact horizontal `16px` icon + `8px` gap +
//!     `12px` label.
//!   - [`CommandBarLabelPosition::Collapsed`]: `40×40px` icon-only button with native WinUI 3
//!     hover [`fluent_tooltip`] (falling back to the item's label when no explicit tooltip is set).
//! - `AppBarButton`: subtle transparent rest -> `SubtleFillColorSecondary` hover ->
//!   `SubtleFillColorTertiary` press (`ControlCornerRadius = 4px`, `83ms` `FAST_OUT_SLOW_IN`,
//!   `0ms` under `reduce_motion()`).
//! - `AppBarToggleButton`: unchecked uses the same subtle rest/hover/press states; checked switches
//!   to `BackgroundSizing="OuterBorderEdge"` with `AccentFillColorDefault` / `Secondary` /
//!   `Tertiary` (`AccentFillColorDisabled` when disabled), `TextOnAccentFillColorPrimary` /
//!   `Secondary` / `Disabled` foreground ink, and `1px` `AccentControlElevationBorderBrush`.
//! - `AppBarSeparator`: `1×24px` `DividerStrokeColorDefault` rule centered vertically (`mx(4)`).
//! - Trailing `⋯` ([`SegoeGlyph::More`]) overflow button when `!secondary.is_empty()`, hosting
//!   [`menu_flyout_panel`] (In-App Acrylic + `THEME_SHADOW_32` + `MenuPopupThemeTransition`) in
//!   an anchored overlay with `83ms` exit fade and focus restoration on `Esc`.
//! - Keyboard [`focus_ring`], UIA `AccessibilityRole::Toolbar` container and
//!   `AccessibilityRole::Button` items (`pressed` state on toggle buttons).

use crate::{
    components::{
        button::fluent_tooltip,
        menu_flyout::{MenuFlyoutEntry, menu_flyout_panel, with_open_animation_probe},
    },
    icons::{IconSource, paint_icon},
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::{accent_elevation_gradient, focus_ring, paint_outer_border_edge_ring},
    },
    tokens::{
        CONTROL_CORNER_RADIUS, DURATION_FASTER_MS, DURATION_NORMAL_MS, FAST_OUT_SLOW_IN,
        FluentColors, LINE_HEIGHT_CAPTION, SPACE_S, SPACE_XS, TYPE_CAPTION, bezier_easing,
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
    prelude::*,
};
use std::{fmt, rc::Rc};

/// `CommandBarLabelPosition::Bottom` button dimensions (`68×60px`).
const BAR_BOTTOM_WIDTH: f32 = 68.0;
const BAR_BOTTOM_HEIGHT: f32 = 60.0;
/// `CommandBarLabelPosition::Right` compact height (`34px`).
const BAR_RIGHT_HEIGHT: f32 = 34.0;
/// `CommandBarLabelPosition::Collapsed` compact height (`40px`).
const BAR_COMPACT_HEIGHT: f32 = 40.0;
/// `CommandBarLabelPosition::Collapsed` square width (`40px`).
const BAR_COLLAPSED_WIDTH: f32 = 40.0;
/// Trailing overflow `⋯` button width (`40px`).
const BAR_MORE_BUTTON_WIDTH: f32 = 40.0;
/// Inner padding for `LabelPosition::Right` buttons (`12px` horizontal, `4px` vertical).
const BAR_RIGHT_PAD_X: f32 = 12.0;
const BAR_RIGHT_PAD_Y: f32 = 4.0;
/// WinUI 3 `CommandBar` secondary overflow flyout minimum width (`160px`).
const OVERFLOW_MENU_MIN_WIDTH: f32 = 160.0;
/// Standard `AppBarButton` icon size (`16px`).
const BAR_ICON_SIZE: f32 = 16.0;
/// `AppBarSeparator` dimensions (`1×24px`, `0.5px` radius, `4px` horizontal margin).
const BAR_SEPARATOR_WIDTH: f32 = 1.0;
const BAR_SEPARATOR_HEIGHT: f32 = 24.0;
const BAR_SEPARATOR_RADIUS: f32 = 0.5;
const BAR_SEPARATOR_MARGIN_X: f32 = SPACE_XS;
/// Spacing between items inside the primary command strip (`2px`).
const BAR_ITEM_GAP: f32 = 2.0;
/// Initial slide offset if a custom overflow panel doesn't self-animate (`-6px`).
const OVERFLOW_ENTER_OFFSET_Y: f32 = -6.0;

/// WinUI 3 `CommandBar.DefaultLabelPosition` layout modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandBarLabelPosition {
    /// Stacked `68×60px` vertical icon + caption label below.
    Bottom,
    /// Compact `34px`-tall horizontal icon + label to the right.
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
) -> AnyElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let hovered = signal(false);
    let pressed = signal(false);
    let tip = effective_tooltip(&label, tooltip.as_ref(), label_position);
    let a11y_label = label.clone();

    let fg_fn: Rc<dyn Fn() -> AdaptiveColor> =
        Rc::new(move || subtle_button_fg(disabled, pressed.get()));
    let content = render_item_content(label, icon, label_position, fg_fn);

    let mut btn = button()
        .relative()
        .disabled(disabled)
        .h(px(label_position.bar_height()))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .items_center()
        .justify_center()
        .bg(move || subtle_button_bg(disabled, hovered.get(), pressed.get()))
        .transition_colors()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FASTER_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2)
        .focus_visible(focus_ring)
        .accessibility_label(Some(a11y_label))
        .on_mouse_enter(move |_: &MouseEvent| {
            if !disabled {
                hovered.set(true);
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
        })
        .on_press_down(move |_: &()| {
            if !disabled {
                pressed.set(true);
            }
        })
        .on_press_up(move |_: &()| pressed.set(false))
        .on_press(move |_: &()| {
            if !disabled {
                on_click();
            }
        })
        .child(content);

    btn = match label_position {
        CommandBarLabelPosition::Bottom => btn.w(px(BAR_BOTTOM_WIDTH)).px(px(4.0)),
        CommandBarLabelPosition::Right => btn.px(px(BAR_RIGHT_PAD_X)).py(px(BAR_RIGHT_PAD_Y)),
        CommandBarLabelPosition::Collapsed => btn.w(px(BAR_COLLAPSED_WIDTH)).p(px(0.0)),
    };

    if let Some(tip_text) = tip {
        btn = btn.tooltip(fluent_tooltip(Placement::Bottom, move || tip_text.clone()));
    }

    btn.into_element()
}

fn render_app_bar_toggle_button(
    label: SharedString,
    icon: IconSource,
    tooltip: Option<SharedString>,
    checked: Rc<dyn Fn() -> bool>,
    disabled: bool,
    on_toggle: Rc<dyn Fn(bool)>,
    label_position: CommandBarLabelPosition,
) -> AnyElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let is_checked = computed(move || checked());
    let hovered = signal(false);
    let pressed = signal(false);
    let box_size = signal((
        label_position
            .button_width()
            .unwrap_or(label_position.bar_height()),
        label_position.bar_height(),
    ));
    let tip = effective_tooltip(&label, tooltip.as_ref(), label_position);
    let a11y_label = label.clone();

    let fg_fn: Rc<dyn Fn() -> AdaptiveColor> =
        Rc::new(move || toggle_button_fg(is_checked.get(), disabled, pressed.get()));
    let content = render_item_content(label, icon, label_position, fg_fn);

    // Checked `AppBarToggleButton` uses `BackgroundSizing="OuterBorderEdge"` with `1px`
    // `AccentControlElevationBorderBrush` (cleared on press and when disabled).
    let border_overlay = canvas(move || {
        let (w, h) = box_size.get();
        if w <= 2.0 || h <= 2.0 || !is_checked.get() || disabled || pressed.get() {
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

    let mut btn = button()
        .relative()
        .disabled(disabled)
        .h(px(label_position.bar_height()))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .items_center()
        .justify_center()
        .bg(move || toggle_button_bg(is_checked.get(), disabled, hovered.get(), pressed.get()))
        .transition_colors()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FASTER_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2)
        .focus_visible(focus_ring)
        .accessibility_label(Some(a11y_label))
        .accessibility_state(move || AccessibilityState {
            disabled,
            pressed: Some(if is_checked.get() {
                Checked::True
            } else {
                Checked::False
            }),
            ..Default::default()
        })
        .on_mouse_enter(move |_: &MouseEvent| {
            if !disabled {
                hovered.set(true);
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
        })
        .on_press_down(move |_: &()| {
            if !disabled {
                pressed.set(true);
            }
        })
        .on_press_up(move |_: &()| pressed.set(false))
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            let h = b.size.height.0;
            let (pw, ph) = box_size.get_untracked();
            if (pw - w).abs() > 0.01 || (ph - h).abs() > 0.01 {
                box_size.set((w, h));
            }
        })
        .on_press(move |_: &()| {
            if !disabled {
                let next = !is_checked.get_untracked();
                on_toggle(next);
            }
        })
        .child(content)
        .child(border_overlay);

    btn = match label_position {
        CommandBarLabelPosition::Bottom => btn.w(px(BAR_BOTTOM_WIDTH)).px(px(4.0)),
        CommandBarLabelPosition::Right => btn.px(px(BAR_RIGHT_PAD_X)).py(px(BAR_RIGHT_PAD_Y)),
        CommandBarLabelPosition::Collapsed => btn.w(px(BAR_COLLAPSED_WIDTH)).p(px(0.0)),
    };

    if let Some(tip_text) = tip {
        btn = btn.tooltip(fluent_tooltip(Placement::Bottom, move || tip_text.clone()));
    }

    btn.into_element()
}

fn render_app_bar_separator(bar_height: f32) -> AnyElement {
    view()
        .h(px(bar_height))
        .mx(px(BAR_SEPARATOR_MARGIN_X))
        .items_center()
        .justify_center()
        .flex_shrink(0.0)
        .pointer_events(PointerEvents::None)
        .child(
            view()
                .w(px(BAR_SEPARATOR_WIDTH))
                .h(px(BAR_SEPARATOR_HEIGHT))
                .rounded(px(BAR_SEPARATOR_RADIUS))
                .bg(FluentColors::divider_stroke()),
        )
        .into_element()
}

fn render_overflow_button(secondary: Vec<MenuFlyoutEntry>, bar_height: f32) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let secondary_rc = Rc::new(secondary);
    let open = signal(false);
    let mounted = signal(false);
    let closing = signal(false);
    let hovered = signal(false);
    let pressed = signal(false);
    let suppress_next_open = stored(false);
    let generation = stored(0_u64);
    let flyout_opacity = animated_value(1.0_f32);
    let flyout_ty = animated_value(0.0_f32);
    let anchor_ref = element_ref();
    let trigger_ref = element_ref();

    effect(move || {
        if open.get() {
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            let was_mounted = mounted.get_untracked();
            let was_closing = closing.get_untracked();
            mounted.set(true);
            closing.set(false);
            if was_mounted && was_closing {
                flyout_opacity.stop();
                flyout_ty.stop();
                if reduce_motion() {
                    flyout_opacity.set(1.0);
                    flyout_ty.set(0.0);
                } else {
                    let _ = flyout_opacity.timing(1.0, DURATION_FASTER_MS, Easing::Linear);
                    let _ =
                        flyout_ty.timing(0.0, DURATION_NORMAL_MS, bezier_easing(FAST_OUT_SLOW_IN));
                }
            }
        } else if mounted.get_untracked() && !closing.get_untracked() {
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            if reduce_motion() {
                mounted.set(false);
                closing.set(false);
            } else {
                closing.set(true);
                flyout_opacity.stop();
                let fade_end = flyout_opacity.timing(0.0, DURATION_FASTER_MS, Easing::Linear);
                spawn(async move {
                    let _ = fade_end.await;
                    if generation.get() == g {
                        mounted.set(false);
                        closing.set(false);
                    }
                });
            }
        }
    });

    let more_glyph = canvas(move || {
        let ink = resolve_color(if pressed.get() {
            FluentColors::text_secondary()
        } else {
            FluentColors::text_primary()
        });
        paint_segoe_glyph(SegoeGlyph::More, BAR_ICON_SIZE, ink)
    })
    .size(px(BAR_ICON_SIZE))
    .pointer_events(PointerEvents::None);

    let more_btn = button()
        .element_ref(&trigger_ref)
        .relative()
        .has_popup(true)
        .expanded(move || Some(open.get()))
        .w(px(BAR_MORE_BUTTON_WIDTH))
        .h(px(bar_height))
        .p(px(0.0))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .items_center()
        .justify_center()
        .bg(move || {
            if pressed.get() || open.get() {
                FluentColors::subtle_tertiary()
            } else if hovered.get() {
                FluentColors::subtle_secondary()
            } else {
                FluentColors::subtle_transparent()
            }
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
        .focus_visible(focus_ring)
        .accessibility_label(Some(SharedString::from("See more")))
        .tooltip(fluent_tooltip(Placement::Bottom, || {
            SharedString::from("See more")
        }))
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
            suppress_next_open.replace(false);
        })
        .on_press_down(move |_: &()| pressed.set(true))
        .on_press_up(move |_: &()| pressed.set(false))
        .on_press(move |_: &()| {
            if suppress_next_open.replace(false) {
                return;
            }
            open.set(!open.get_untracked());
        })
        .child(more_glyph);

    let overflow_overlay = when(
        move || mounted.get(),
        move || {
            let entries = (*secondary_rc).clone();
            let close_fn: Rc<dyn Fn()> = Rc::new(move || open.set(false));
            let (content, self_animated) =
                with_open_animation_probe(|| menu_flyout_panel(entries, close_fn));

            flyout_opacity.stop();
            flyout_ty.stop();
            if self_animated || reduce_motion() {
                flyout_opacity.set(1.0);
                flyout_ty.set(0.0);
            } else {
                flyout_opacity.set(0.0);
                flyout_ty.set(OVERFLOW_ENTER_OFFSET_Y);
                let _ = flyout_opacity.timing(1.0, DURATION_FASTER_MS, Easing::Linear);
                let _ = flyout_ty.timing(0.0, DURATION_NORMAL_MS, bezier_easing(FAST_OUT_SLOW_IN));
            }

            overlay()
                .anchor(&anchor_ref)
                .placement(Placement::Bottom)
                .align(Align::End)
                .offset(px(4.0))
                .margin(px(8.0))
                .closing(move || closing.get())
                .bind_opacity(&flyout_opacity)
                .bind_translate_y(&flyout_ty)
                .style_with(move |s| {
                    if closing.get() {
                        s.pointer_events(PointerEvents::None)
                    } else {
                        s.pointer_events(PointerEvents::Auto)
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
                    trigger_ref.focus();
                })
                .child(
                    view()
                        .min_w(px(OVERFLOW_MENU_MIN_WIDTH))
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
    let mut bar = view()
        .flex_row()
        .items_center()
        .min_h(px(bar_height))
        .gap(px(BAR_ITEM_GAP))
        .role(AccessibilityRole::Toolbar)
        .accessibility_orientation(Some(Axis::Horizontal));

    for item in primary {
        let child = match item {
            CommandBarItem::Button {
                label,
                icon,
                tooltip,
                disabled,
                on_click,
            } => render_app_bar_button(label, icon, tooltip, disabled, on_click, label_position),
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
            ),
            CommandBarItem::Separator => render_app_bar_separator(bar_height),
        };
        bar = bar.child(child);
    }

    if !secondary.is_empty() {
        bar = bar.child(render_overflow_button(secondary, bar_height));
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
        assert_eq!(CommandBarLabelPosition::Right.bar_height(), 34.0);
        assert_eq!(CommandBarLabelPosition::Right.button_width(), None);
        assert_eq!(CommandBarLabelPosition::Collapsed.bar_height(), 40.0);
        assert_eq!(
            CommandBarLabelPosition::Collapsed.button_width(),
            Some(40.0)
        );
        assert_eq!(BAR_RIGHT_PAD_Y, 4.0);
        assert_eq!(OVERFLOW_MENU_MIN_WIDTH, 160.0);
        assert_eq!(BAR_SEPARATOR_WIDTH, 1.0);
        assert_eq!(BAR_SEPARATOR_HEIGHT, 24.0);
        assert_eq!(BAR_SEPARATOR_MARGIN_X, 4.0);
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
    fn toggle_and_subtle_color_states_match_winui3_tokens() {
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
    }
}
