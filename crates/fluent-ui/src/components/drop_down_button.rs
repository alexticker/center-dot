//! Official Microsoft WinUI 3 `DropDownButton` and `SplitButton`
//! (`DropDownButton_themeresources.xaml`, `DropDownButton.xaml`,
//! `SplitButton_themeresources.xaml`, `SplitButton.xaml`,
//! `AnimatedChevronDownSmallVisualSource.cpp`).
//!
//! - [`drop_down_button`]: `32px` `ControlCornerRadius` (`4px`) button supporting all
//!   [`ButtonVariant`] styles (`InnerBorderEdge` for `Standard`, `OuterBorderEdge` for `Accent` /
//!   `Destructive`, transparent rest for `Subtle`), optional leading `16px` [`IconSource`],
//!   label, `8px` gap, and animated `12×12` `AnimatedChevronDownSmall` (`0 → +1.875px` press,
//!   `-0.75px → 0px` rebound). Returns to Normal/Hover on mouse release while the anchored flyout
//!   is open, animates `MenuPopupThemeTransition`-style `250ms` reveal + `83ms` fade-out before
//!   unmount, and restores focus to the trigger on `Escape`.
//! - [`split_button`]: Unified `32px` `4px`-rounded WinUI 3 `SplitButton` container (single Tab
//!   stop with unclipped outer `focus_ring`, `Space`/`Enter` primary invoke, `Alt+Down`/`F4`
//!   flyout trigger) divided into a primary action half (`min-width: 35px`, `11px` horizontal
//!   padding), a `1px` vertical divider (`ControlStrokeColorOnAccentTertiary` on Accent/Destructive),
//!   and a `35px` right chevron trigger with `83ms` independent fill transitions, partial pressed
//!   elevation border flattening, and `FlyoutOpen` pressed visual on the secondary half only.

use crate::{
    components::button::ButtonVariant,
    icons::{IconSource, paint_icon},
    primitives::{
        segoe_glyphs::CHEVRON_DOWN_SMALL_BOX_SIZE,
        surface::{
            accent_elevation_gradient, control_elevation_gradient, focus_ring, paint_border_ring,
            paint_inner_border_edge_chrome, paint_outer_border_edge_ring,
        },
    },
    tokens::{
        CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, CONTROL_PAD_X, DURATION_FASTER_MS,
        DURATION_NORMAL_MS, FAST_OUT_SLOW_IN, FluentColors, TYPE_BODY, bezier_easing,
    },
};
use nsh_base::button;
use nsh_core::{
    AccessibilityState, KeyEvent, MouseEvent, PressEvent,
    animation::Easing,
    canvas::{LineCap, LineJoin},
    element::{
        AdaptiveColor, Animation, FontWeight, Painter, Timing, canvas, color as resolve_color,
        dark, overlay, spawn,
    },
    geometry::{Bounds, Corners, Point, Points, Size, px},
    keymap::Modifiers,
    prelude::*,
};
use std::{cell::Cell, rc::Rc};

/// Leading optional icon size (`16px`).
const BUTTON_ICON_SIZE: f32 = 16.0;
/// `DropDownButton` & `SplitButton` `AnimatedChevronDownSmall` box size (`12×12px`).
const CHEVRON_SIZE: f32 = CHEVRON_DOWN_SMALL_BOX_SIZE;
/// Gap between content and chevron in `DropDownButton` (`8px`).
const CHEVRON_GAP: f32 = 8.0;
/// WinUI 3 `SplitButtonPrimaryButtonSize` (`35px`).
const SPLIT_PRIMARY_MIN_WIDTH: f32 = 35.0;
/// WinUI 3 `SplitButtonSecondaryButtonSize` (`35px`).
const SPLIT_CHEVRON_WIDTH: f32 = 35.0;
/// WinUI 3 `SplitButtonPadding` horizontal inset (`11px` — `11,6,11,7`).
const SPLIT_PAD_X: f32 = 11.0;
/// Vertical divider thickness in `SplitButton` (`1px`).
const SPLIT_DIVIDER_WIDTH: f32 = 1.0;

/// WinUI 3 `AnimatedChevronDownSmallVisualSource.cpp:259-286,479-497` press/rebound motion.
const CHEVRON_PRESS_OFFSET_Y: f32 = 1.875;
const CHEVRON_REBOUND_OFFSET_Y: f32 = -0.75;
const CHEVRON_PRESS_MS: f32 = 150.0;
const CHEVRON_PRESS_EASING: (f32, f32, f32, f32) = (0.167, 0.167, 0.65, 1.0);
const CHEVRON_REBOUND_UP_MS: f32 = 83.0;
const CHEVRON_REBOUND_UP_EASING: (f32, f32, f32, f32) = (0.55, 0.0, 0.75, 1.0);
const CHEVRON_REBOUND_SETTLE_MS: f32 = 233.0;
const CHEVRON_REBOUND_SETTLE_EASING: (f32, f32, f32, f32) = (0.35, 0.0, 0.0, 1.0);

/// Initial vertical slide offset for `MenuPopupThemeTransition`-style flyout entrance (`-6px`).
const FLYOUT_ENTER_OFFSET_Y: f32 = -6.0;

type FlyoutBuilder = Rc<dyn Fn(Rc<dyn Fn()>) -> AnyElement>;

#[inline]
fn variant_label_color(variant: ButtonVariant, pressed: bool) -> AdaptiveColor {
    match variant {
        ButtonVariant::Accent | ButtonVariant::Destructive => {
            if pressed {
                FluentColors::text_on_accent_secondary()
            } else {
                FluentColors::text_on_accent()
            }
        }
        ButtonVariant::Standard | ButtonVariant::Subtle => {
            if pressed {
                FluentColors::text_secondary()
            } else {
                FluentColors::text_primary()
            }
        }
    }
}

#[inline]
fn variant_chevron_color(variant: ButtonVariant, hovered: bool, pressed: bool) -> AdaptiveColor {
    match variant {
        ButtonVariant::Accent | ButtonVariant::Destructive => {
            if pressed {
                FluentColors::text_on_accent_secondary()
            } else {
                FluentColors::text_on_accent()
            }
        }
        ButtonVariant::Standard | ButtonVariant::Subtle => {
            if pressed {
                FluentColors::text_tertiary()
            } else if hovered {
                FluentColors::text_primary()
            } else {
                FluentColors::text_secondary()
            }
        }
    }
}

#[inline]
fn variant_fill_color(variant: ButtonVariant, hovered: bool, pressed: bool) -> AdaptiveColor {
    match variant {
        ButtonVariant::Standard => {
            if pressed {
                FluentColors::control_tertiary()
            } else if hovered {
                FluentColors::control_secondary()
            } else {
                FluentColors::control_default()
            }
        }
        ButtonVariant::Accent => {
            if pressed {
                FluentColors::accent_tertiary()
            } else if hovered {
                FluentColors::accent_secondary()
            } else {
                FluentColors::accent_default()
            }
        }
        ButtonVariant::Subtle => {
            if pressed {
                FluentColors::subtle_tertiary()
            } else if hovered {
                FluentColors::subtle_secondary()
            } else {
                FluentColors::subtle_transparent()
            }
        }
        ButtonVariant::Destructive => {
            if pressed {
                FluentColors::critical_tertiary()
            } else if hovered {
                FluentColors::critical_secondary()
            } else {
                FluentColors::critical()
            }
        }
    }
}

#[inline]
fn split_divider_color(variant: ButtonVariant) -> AdaptiveColor {
    match variant {
        ButtonVariant::Accent | ButtonVariant::Destructive => {
            FluentColors::control_stroke_on_accent_tertiary()
        }
        ButtonVariant::Standard | ButtonVariant::Subtle => FluentColors::control_stroke_default(),
    }
}

/// Computes the X coordinate of the `1px` vertical divider inside a `SplitButton` of total width `w`.
#[inline]
fn split_divider_x(total_width: f32) -> f32 {
    (total_width - SPLIT_CHEVRON_WIDTH - SPLIT_DIVIDER_WIDTH).max(1.0)
}

/// Pure check for WinUI 3 `SplitButton.cpp:328-371` primary activation keys (`Space` / `Enter`).
#[inline]
fn is_split_primary_key(key: &str, code: &str, modifiers: Modifiers) -> bool {
    !modifiers.alt
        && !modifiers.ctrl
        && !modifiers.cmd
        && (key == "Enter" || key == " " || code == "Space")
}

/// Pure check for WinUI 3 `SplitButton.cpp:328-371` flyout trigger keys (`Alt+Down` / `F4`).
#[inline]
fn is_split_flyout_key(key: &str, code: &str, modifiers: Modifiers) -> bool {
    if modifiers.ctrl || modifiers.cmd {
        return false;
    }
    let is_f4 = !modifiers.alt && (key == "F4" || code == "F4");
    let is_alt_down = modifiers.alt && (key == "ArrowDown" || code == "ArrowDown");
    is_f4 || is_alt_down
}

/// Renders an optional leading `16px` icon tinted reactively by `color_fn`.
fn leading_icon(
    icon: Option<IconSource>,
    color_fn: impl Fn() -> AdaptiveColor + 'static,
) -> Option<AnyElement> {
    let src = icon?;
    let width = src.width_for_size(BUTTON_ICON_SIZE);
    let painted = canvas(move || paint_icon(src, BUTTON_ICON_SIZE, resolve_color(color_fn())))
        .w(px(width))
        .h(px(BUTTON_ICON_SIZE))
        .flex_shrink(0.0)
        .pointer_events(PointerEvents::None);
    Some(painted.into_element())
}

/// Renders the exact WinUI 3 `12×12` `AnimatedChevronDownSmall` (`8.10×4.60px`, `1.0px` stroke)
/// with GPU-driven `TranslateY` press (`0 → +1.875px`, `150ms`) and rebound (`+1.875 → -0.75px`
/// `83ms` → `0px` `233ms`) animation, respecting `reduce_motion()`.
fn animated_small_chevron(
    pressed: Signal<bool>,
    ink_fn: impl Fn() -> AdaptiveColor + 'static,
) -> impl IntoElement {
    let offset_y = animated_value(0.0_f32);
    let was_pressed = Cell::new(false);

    effect(move || {
        let is_pressed = pressed.get();
        let prev = was_pressed.replace(is_pressed);
        if reduce_motion() {
            offset_y.stop();
            offset_y.set(0.0);
            return;
        }
        if is_pressed && !prev {
            offset_y.stop();
            let _ = offset_y.timing(
                CHEVRON_PRESS_OFFSET_Y,
                CHEVRON_PRESS_MS,
                bezier_easing(CHEVRON_PRESS_EASING),
            );
        } else if !is_pressed && prev {
            offset_y.stop();
            let rebound = Animation::sequence([
                Animation::timing(
                    &offset_y,
                    CHEVRON_REBOUND_OFFSET_Y,
                    Timing::new(
                        CHEVRON_REBOUND_UP_MS,
                        bezier_easing(CHEVRON_REBOUND_UP_EASING),
                    ),
                ),
                Animation::timing(
                    &offset_y,
                    0.0,
                    Timing::new(
                        CHEVRON_REBOUND_SETTLE_MS,
                        bezier_easing(CHEVRON_REBOUND_SETTLE_EASING),
                    ),
                ),
            ]);
            let _ = rebound.start();
            cleanup(move || rebound.stop());
        }
    });

    canvas(move || {
        let ink = resolve_color(ink_fn());
        // Delicate WinUI 3 `AnimatedChevronDownSmall` (`~7.8×4.4dip` visual mass, `0.9px`
        // rounded stroke, optically centered at `y = 6.4` inside the `12×12` box).
        Painter::new()
            .translate(px(CHEVRON_SIZE * 0.5), px(CHEVRON_SIZE * 0.5 + 0.4))
            .stroke_color(ink)
            .line_width(px(0.9))
            .line_cap(LineCap::Round)
            .line_join(LineJoin::Round)
            .begin_path()
            .move_to(px(-3.45), px(-1.75))
            .line_to(px(0.0), px(1.75))
            .line_to(px(3.45), px(-1.75))
            .stroke()
    })
    .size(px(CHEVRON_SIZE))
    .flex_shrink(0.0)
    .pointer_events(PointerEvents::None)
    .bind_translate_y(&offset_y)
}

/// Renders the shared anchored WinUI 3 flyout overlay beneath `anchor_ref` with zero competing
/// animations: when hosting `menu_flyout_panel` (which owns WinUI 3's `250ms`
/// `MenuPopupThemeTransition` reveal), the outer overlay mounts cleanly at `opacity = 1.0`,
/// `translate_y = 0.0` and handles only the `83ms` linear close fade-out before unmount; custom
/// non-menu flyouts receive a single `250ms` `FAST_OUT_SLOW_IN` entrance + `83ms` fade-out
/// (honoring `reduce_motion()`). Restores focus to `focus_return_ref` on `Escape`.
fn anchored_flyout(
    anchor_ref: ElementRef,
    focus_return_ref: ElementRef,
    open: Signal<bool>,
    trigger_hovered: Signal<bool>,
    suppress_next_open: Stored<bool>,
    flyout: FlyoutBuilder,
) -> impl IntoElement {
    let mounted = signal(false);
    let closing = signal(false);
    let generation = stored(0u64);
    let flyout_opacity = animated_value(1.0_f32);
    let flyout_ty = animated_value(0.0_f32);

    effect(move || {
        if open.get() {
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            let was_mounted = mounted.get_untracked();
            let was_closing = closing.get_untracked();
            mounted.set(true);
            closing.set(false);
            // Re-opened mid-exit while still mounted: smoothly cancel the close fade.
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

    when(
        move || mounted.get(),
        move || {
            let close_fn: Rc<dyn Fn()> = Rc::new(move || open.set(false));
            let (content, self_animated) =
                crate::components::menu_flyout::with_open_animation_probe(|| flyout(close_fn));

            // Initialize frame-0 transform/opacity synchronously before the first paint:
            // `menu_flyout_panel` already runs `MenuPopupThemeTransition`, so keep the outer
            // overlay completely neutral on open to avoid competing double animations.
            flyout_opacity.stop();
            flyout_ty.stop();
            if self_animated || reduce_motion() {
                flyout_opacity.set(1.0);
                flyout_ty.set(0.0);
            } else {
                flyout_opacity.set(0.0);
                flyout_ty.set(FLYOUT_ENTER_OFFSET_Y);
                let _ = flyout_opacity.timing(1.0, DURATION_FASTER_MS, Easing::Linear);
                let _ = flyout_ty.timing(0.0, DURATION_NORMAL_MS, bezier_easing(FAST_OUT_SLOW_IN));
            }

            overlay()
                .anchor(&anchor_ref)
                .placement(Placement::Bottom)
                .align(Align::Start)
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
                    if trigger_hovered.get_untracked() {
                        suppress_next_open.replace(true);
                    }
                    open.set(false);
                })
                .on_cancel(move || {
                    suppress_next_open.replace(false);
                    open.set(false);
                    focus_return_ref.focus();
                })
                .child(content)
        },
    )
}

/// Official WinUI 3 `DropDownButton` (`32px` height, `4px` corner radius, optional leading `16px`
/// icon, label, `8px` gap, animated `12×12` small chevron, and anchored flyout overlay).
pub fn drop_down_button(
    label: impl IntoReactive<SharedString>,
    variant: ButtonVariant,
    icon: Option<IconSource>,
    flyout: impl Fn(Rc<dyn Fn()>) -> AnyElement + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let flyout: FlyoutBuilder = Rc::new(flyout);
    let open = signal(false);
    let hovered = signal(false);
    let pressed = signal(false);
    let suppress_next_open = stored(false);
    let box_size = signal((0.0_f32, CONTROL_HEIGHT));
    let anchor_ref = element_ref();
    let trigger_ref = element_ref();

    let pad_x = if variant == ButtonVariant::Subtle {
        10.0
    } else {
        CONTROL_PAD_X
    };

    // WinUI 3 `DropDownButton.xaml:24-84`: returns to Normal/Hover on mouse release (no FlyoutOpen
    // stuck pressed visual state).
    let chevron = animated_small_chevron(pressed, move || {
        variant_chevron_color(variant, hovered.get(), pressed.get())
    });

    let mut content_row = view()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(CHEVRON_GAP))
        .pointer_events(PointerEvents::None);

    if let Some(icon_el) = leading_icon(icon, move || variant_label_color(variant, pressed.get())) {
        content_row = content_row.child(icon_el);
    }

    content_row = content_row
        .child(
            text(label)
                .text_size(px(TYPE_BODY))
                .line_height(px(19.0))
                .font_weight(FontWeight::NORMAL)
                .text_color(move || variant_label_color(variant, pressed.get())),
        )
        .child(chevron);

    let base = button()
        .element_ref(&trigger_ref)
        .relative()
        .has_popup(true)
        .expanded(move || Some(open.get()))
        .min_h(px(CONTROL_HEIGHT))
        .pl(px(pad_x))
        .pr(px(pad_x))
        .pt(px(6.0))
        .pb(px(7.0))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_row()
        .items_center()
        .justify_center()
        .focus_visible(focus_ring)
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
            suppress_next_open.replace(false);
        })
        .on_press_down(move |_: &()| pressed.set(true))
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
            if suppress_next_open.replace(false) {
                return;
            }
            open.set(!open.get_untracked());
        });

    let trigger_btn: AnyElement = match variant {
        ButtonVariant::Standard => {
            let bg_anim = animated_value(1.0);
            let bg_paint = bg_anim.interpolate_colors(
                &[0.0, 1.0, 2.0],
                &[
                    FluentColors::control_tertiary(),
                    FluentColors::control_default(),
                    FluentColors::control_secondary(),
                ],
            );
            let last_target = Cell::new(1.0_f32);
            effect(move || {
                let target = if pressed.get() {
                    0.0
                } else if hovered.get() {
                    2.0
                } else {
                    1.0
                };
                if (target - last_target.get()).abs() > 1e-3 {
                    last_target.set(target);
                    if reduce_motion() {
                        bg_anim.set(target);
                    } else {
                        bg_anim.timing(target, DURATION_FASTER_MS, bezier_easing(FAST_OUT_SLOW_IN));
                    }
                }
            });

            let chrome = canvas(move || {
                let (w, h) = box_size.get();
                if w <= 2.0 || h <= 2.0 {
                    return Painter::new();
                }
                if pressed.get() {
                    paint_inner_border_edge_chrome(
                        Painter::new(),
                        w,
                        h,
                        CONTROL_CORNER_RADIUS,
                        &bg_paint,
                        resolve_color(FluentColors::control_stroke_default()),
                    )
                } else {
                    paint_inner_border_edge_chrome(
                        Painter::new(),
                        w,
                        h,
                        CONTROL_CORNER_RADIUS,
                        &bg_paint,
                        control_elevation_gradient(h, dark()),
                    )
                }
            })
            .absolute()
            .inset(px(0.0))
            .pointer_events(PointerEvents::None);

            base.child(chrome).child(content_row).into_element()
        }
        ButtonVariant::Accent | ButtonVariant::Destructive => {
            let border_overlay = canvas(move || {
                let (w, h) = box_size.get();
                if w <= 2.0 || h <= 2.0 || pressed.get() {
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

            base.bg(move || variant_fill_color(variant, hovered.get(), pressed.get()))
                .transition_colors()
                .duration(move || {
                    if reduce_motion() {
                        0.0
                    } else {
                        DURATION_FASTER_MS
                    }
                })
                .ease_bezier(x1, y1, x2, y2)
                .child(content_row)
                .child(border_overlay)
                .into_element()
        }
        ButtonVariant::Subtle => base
            .bg(move || variant_fill_color(variant, hovered.get(), pressed.get()))
            .transition_colors()
            .duration(move || {
                if reduce_motion() {
                    0.0
                } else {
                    DURATION_FASTER_MS
                }
            })
            .ease_bezier(x1, y1, x2, y2)
            .child(content_row)
            .into_element(),
    };

    view()
        .element_ref(&anchor_ref)
        .child(trigger_btn)
        .child(anchored_flyout(
            anchor_ref,
            trigger_ref,
            open,
            hovered,
            suppress_next_open,
            flyout,
        ))
}

/// Official WinUI 3 `SplitButton`: unified `32px` `4px`-rounded container (single keyboard Tab
/// stop with unclipped outer `focus_ring`, `Space`/`Enter` primary invoke, `Alt+Down`/`F4`
/// flyout trigger) split into a primary action segment (`min-width: 35px`), a `1px` vertical
/// divider, and a `35px` right chevron button opening the anchored flyout.
pub fn split_button(
    label: impl IntoReactive<SharedString>,
    variant: ButtonVariant,
    icon: Option<IconSource>,
    on_click: impl Fn() + 'static,
    flyout: impl Fn(Rc<dyn Fn()>) -> AnyElement + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let on_click: Rc<dyn Fn()> = Rc::new(on_click);
    let flyout: FlyoutBuilder = Rc::new(flyout);
    let open = signal(false);
    let left_hovered = signal(false);
    let left_pressed = signal(false);
    let right_hovered = signal(false);
    let right_pressed = signal(false);
    let suppress_next_open = stored(false);
    let box_size = signal((0.0_f32, CONTROL_HEIGHT));
    let container_ref = element_ref();
    let focus_ref = element_ref();

    let pad_x = if variant == ButtonVariant::Subtle {
        10.0
    } else {
        SPLIT_PAD_X
    };

    // WinUI 3 `SplitButton.xaml:79-89`: `FlyoutOpen` applies Pressed styling ONLY to the secondary
    // half — the primary half stays driven solely by `left_pressed`.
    let mut primary_content = view()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(CHEVRON_GAP))
        .pointer_events(PointerEvents::None);

    if let Some(icon_el) = leading_icon(icon, move || {
        variant_label_color(variant, left_pressed.get())
    }) {
        primary_content = primary_content.child(icon_el);
    }

    primary_content = primary_content.child(
        text(label)
            .text_size(px(TYPE_BODY))
            .line_height(px(19.0))
            .font_weight(FontWeight::NORMAL)
            .text_color(move || variant_label_color(variant, left_pressed.get())),
    );

    let chevron = animated_small_chevron(right_pressed, move || {
        variant_chevron_color(
            variant,
            right_hovered.get(),
            right_pressed.get() || open.get(),
        )
    });

    let on_click_primary = Rc::clone(&on_click);
    let mut primary_btn = view()
        .focusable(false)
        .role(AccessibilityRole::Button)
        .min_w(px(SPLIT_PRIMARY_MIN_WIDTH))
        .min_h(px(CONTROL_HEIGHT))
        .pl(px(pad_x))
        .pr(px(pad_x))
        .pt(px(6.0))
        .pb(px(7.0))
        .flex_row()
        .items_center()
        .justify_center()
        .on_mouse_enter(move |_: &MouseEvent| left_hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            left_hovered.set(false);
            left_pressed.set(false);
        })
        .on_press_down(move |_: &PressEvent| left_pressed.set(true))
        .on_press_up(move |_: &PressEvent| left_pressed.set(false))
        .on_press(move |_: &PressEvent| {
            open.set(false);
            on_click_primary();
        })
        .child(primary_content);

    let mut secondary_btn = view()
        .focusable(false)
        .role(AccessibilityRole::Button)
        .label("More options")
        .accessibility_state(move || AccessibilityState {
            has_popup: true,
            expanded: Some(open.get()),
            ..Default::default()
        })
        .w(px(SPLIT_CHEVRON_WIDTH))
        .min_h(px(CONTROL_HEIGHT))
        .p(px(0.0))
        .flex_shrink(0.0)
        .flex_row()
        .items_center()
        .justify_center()
        .on_mouse_enter(move |_: &MouseEvent| right_hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            right_hovered.set(false);
            right_pressed.set(false);
            suppress_next_open.replace(false);
        })
        .on_press_down(move |_: &PressEvent| right_pressed.set(true))
        .on_press_up(move |_: &PressEvent| right_pressed.set(false))
        .on_press(move |_: &PressEvent| {
            if suppress_next_open.replace(false) {
                return;
            }
            open.set(!open.get_untracked());
        })
        .child(chevron);

    // Non-Standard variants paint independent segment backgrounds directly on each half button
    // inside the clipped `4px`-rounded container; Standard paints both halves + divider + bevel
    // in a single Direct2D `InnerBorderEdge` canvas pass for zero fractional-DPI seams.
    if variant != ButtonVariant::Standard {
        primary_btn = primary_btn
            .bg(move || variant_fill_color(variant, left_hovered.get(), left_pressed.get()))
            .transition_colors()
            .duration(move || {
                if reduce_motion() {
                    0.0
                } else {
                    DURATION_FASTER_MS
                }
            })
            .ease_bezier(x1, y1, x2, y2);

        secondary_btn = secondary_btn
            .bg(move || {
                variant_fill_color(
                    variant,
                    right_hovered.get(),
                    right_pressed.get() || open.get(),
                )
            })
            .transition_colors()
            .duration(move || {
                if reduce_motion() {
                    0.0
                } else {
                    DURATION_FASTER_MS
                }
            })
            .ease_bezier(x1, y1, x2, y2);
    }

    let divider_el = view()
        .w(px(SPLIT_DIVIDER_WIDTH))
        .h(px(CONTROL_HEIGHT - 2.0))
        .my(px(1.0))
        .self_stretch()
        .flex_shrink(0.0)
        .pointer_events(PointerEvents::None)
        .bg(if variant == ButtonVariant::Standard {
            AdaptiveColor::TRANSPARENT
        } else {
            split_divider_color(variant)
        });

    let mut shell = view()
        .element_ref(&container_ref)
        .relative()
        .min_h(px(CONTROL_HEIGHT))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .overflow_hidden()
        .flex_row()
        .items_stretch()
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            let h = b.size.height.0;
            let (pw, ph) = box_size.get_untracked();
            if (pw - w).abs() > 0.01 || (ph - h).abs() > 0.01 {
                box_size.set((w, h));
            }
        });

    match variant {
        ButtonVariant::Standard => {
            let left_bg_anim = animated_value(1.0);
            let left_bg_paint = left_bg_anim.interpolate_colors(
                &[0.0, 1.0, 2.0],
                &[
                    FluentColors::control_tertiary(),
                    FluentColors::control_default(),
                    FluentColors::control_secondary(),
                ],
            );
            let right_bg_anim = animated_value(1.0);
            let right_bg_paint = right_bg_anim.interpolate_colors(
                &[0.0, 1.0, 2.0],
                &[
                    FluentColors::control_tertiary(),
                    FluentColors::control_default(),
                    FluentColors::control_secondary(),
                ],
            );

            {
                let last_left = Cell::new(1.0_f32);
                effect(move || {
                    let target = if left_pressed.get() {
                        0.0
                    } else if left_hovered.get() {
                        2.0
                    } else {
                        1.0
                    };
                    if (target - last_left.get()).abs() > 1e-3 {
                        last_left.set(target);
                        if reduce_motion() {
                            left_bg_anim.set(target);
                        } else {
                            left_bg_anim.timing(
                                target,
                                DURATION_FASTER_MS,
                                bezier_easing(FAST_OUT_SLOW_IN),
                            );
                        }
                    }
                });
            }

            {
                let last_right = Cell::new(1.0_f32);
                effect(move || {
                    let target = if right_pressed.get() || open.get() {
                        0.0
                    } else if right_hovered.get() {
                        2.0
                    } else {
                        1.0
                    };
                    if (target - last_right.get()).abs() > 1e-3 {
                        last_right.set(target);
                        if reduce_motion() {
                            right_bg_anim.set(target);
                        } else {
                            right_bg_anim.timing(
                                target,
                                DURATION_FASTER_MS,
                                bezier_easing(FAST_OUT_SLOW_IN),
                            );
                        }
                    }
                });
            }

            let chrome = canvas(move || {
                let (w, h) = box_size.get();
                if w <= 2.0 || h <= 2.0 {
                    return Painter::new();
                }
                let split_x = split_divider_x(w).round();
                let inner_h = (h - 2.0).max(0.0);
                let right_x = split_x + SPLIT_DIVIDER_WIDTH;
                let right_w = (w - right_x).max(0.0);

                let div_col = resolve_color(FluentColors::control_stroke_default());

                // WinUI 3 `SplitButton.xaml` uses full-bleed `OuterBorderEdge` segment fills so
                // both the `1px` vertical divider (`ControlStrokeColorDefault`) and the outer
                // `ControlElevationBorderBrush` composite ON TOP of the button fill (`(76,76,76)`
                // divider & `(80,80,80)` top bevel in Dark; `(239,239,239)` divider in Light).
                let left_radii = Corners {
                    top_left: px(CONTROL_CORNER_RADIUS),
                    top_right: px(0.0),
                    bottom_right: px(0.0),
                    bottom_left: px(CONTROL_CORNER_RADIUS),
                };
                let right_radii = Corners {
                    top_left: px(0.0),
                    top_right: px(CONTROL_CORNER_RADIUS),
                    bottom_right: px(CONTROL_CORNER_RADIUS),
                    bottom_left: px(0.0),
                };

                let p = Painter::new()
                    .begin_path()
                    .round_rect_corners(
                        Bounds::new(
                            Point::new(px(0.0), px(0.0)),
                            Size::new(px((split_x + SPLIT_DIVIDER_WIDTH).max(0.0)), px(h)),
                        ),
                        left_radii,
                    )
                    .fill_style(&left_bg_paint)
                    .fill()
                    .begin_path()
                    .round_rect_corners(
                        Bounds::new(
                            Point::new(px(right_x), px(0.0)),
                            Size::new(px(right_w), px(h)),
                        ),
                        right_radii,
                    )
                    .fill_style(&right_bg_paint)
                    .fill()
                    .fill_color(div_col)
                    .fill_rect(split_x, 1.0, SPLIT_DIVIDER_WIDTH, inner_h);

                // WinUI 3 `SplitButton.xaml:117,125,133`: flatten border only on the pressed half,
                // preserving the elevation bevel on the unpressed half.
                let left_flat = left_pressed.get();
                let right_flat = right_pressed.get() || open.get();
                let is_dark = dark();
                if left_flat == right_flat {
                    if left_flat {
                        paint_border_ring(p, w, h, CONTROL_CORNER_RADIUS, div_col)
                    } else {
                        paint_border_ring(
                            p,
                            w,
                            h,
                            CONTROL_CORNER_RADIUS,
                            control_elevation_gradient(h, is_dark),
                        )
                    }
                } else {
                    let left_clip =
                        Bounds::new(Point::new(px(0.0), px(0.0)), Size::new(px(split_x), px(h)));
                    let right_clip = Bounds::new(
                        Point::new(px(split_x), px(0.0)),
                        Size::new(px((w - split_x).max(0.0)), px(h)),
                    );
                    let p = p.save().begin_path().rect(left_clip).clip();
                    let p = if left_flat {
                        paint_border_ring(p, w, h, CONTROL_CORNER_RADIUS, div_col)
                    } else {
                        paint_border_ring(
                            p,
                            w,
                            h,
                            CONTROL_CORNER_RADIUS,
                            control_elevation_gradient(h, is_dark),
                        )
                    };
                    let p = p.restore().save().begin_path().rect(right_clip).clip();
                    let p = if right_flat {
                        paint_border_ring(p, w, h, CONTROL_CORNER_RADIUS, div_col)
                    } else {
                        paint_border_ring(
                            p,
                            w,
                            h,
                            CONTROL_CORNER_RADIUS,
                            control_elevation_gradient(h, is_dark),
                        )
                    };
                    p.restore()
                }
            })
            .absolute()
            .inset(px(0.0))
            .pointer_events(PointerEvents::None);

            shell = shell
                .child(chrome)
                .child(primary_btn)
                .child(divider_el)
                .child(secondary_btn);
        }
        ButtonVariant::Accent | ButtonVariant::Destructive => {
            let border_overlay = canvas(move || {
                let (w, h) = box_size.get();
                if w <= 2.0 || h <= 2.0 {
                    return Painter::new();
                }
                let left_flat = left_pressed.get();
                let right_flat = right_pressed.get() || open.get();
                if left_flat && right_flat {
                    return Painter::new();
                }
                let elev = accent_elevation_gradient(h, dark());
                if !left_flat && !right_flat {
                    return paint_outer_border_edge_ring(
                        Painter::new(),
                        w,
                        h,
                        CONTROL_CORNER_RADIUS,
                        elev,
                    );
                }
                let split_x = split_divider_x(w);
                let clip = if left_flat {
                    Bounds::new(
                        Point::new(px(split_x), px(0.0)),
                        Size::new(px((w - split_x).max(0.0)), px(h)),
                    )
                } else {
                    Bounds::new(Point::new(px(0.0), px(0.0)), Size::new(px(split_x), px(h)))
                };
                let p = Painter::new().save().begin_path().rect(clip).clip();
                paint_outer_border_edge_ring(p, w, h, CONTROL_CORNER_RADIUS, elev).restore()
            })
            .absolute()
            .inset(px(0.0))
            .pointer_events(PointerEvents::None);

            shell = shell
                .child(primary_btn)
                .child(divider_el)
                .child(secondary_btn)
                .child(border_overlay);
        }
        ButtonVariant::Subtle => {
            shell = shell
                .child(primary_btn)
                .child(divider_el)
                .child(secondary_btn);
        }
    }

    // Outer focusable wrapper (no `overflow_hidden()`) provides the single WinUI 3 Tab stop,
    // unclipped `focus_ring`, `Space`/`Enter` primary invoke, and `Alt+Down`/`F4` flyout trigger.
    let on_click_key = Rc::clone(&on_click);
    let focus_wrapper = view()
        .element_ref(&focus_ref)
        .focusable(true)
        .role(AccessibilityRole::Button)
        .accessibility_state(move || AccessibilityState {
            has_popup: true,
            expanded: Some(open.get()),
            ..Default::default()
        })
        .rounded(px(CONTROL_CORNER_RADIUS))
        .focus_visible(focus_ring)
        .on_key_down(move |ev: &KeyEvent| {
            if is_split_flyout_key(ev.key.as_ref(), ev.code.as_ref(), ev.modifiers) {
                suppress_next_open.replace(false);
                open.set(!open.get_untracked());
            } else if is_split_primary_key(ev.key.as_ref(), ev.code.as_ref(), ev.modifiers) {
                open.set(false);
                on_click_key();
            }
        })
        .child(shell);

    view().child(focus_wrapper).child(anchored_flyout(
        container_ref,
        focus_ref,
        open,
        right_hovered,
        suppress_next_open,
        flyout,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_button_geometry_and_animated_chevron_match_winui3_spec() {
        assert_eq!(SPLIT_PRIMARY_MIN_WIDTH, 35.0);
        assert_eq!(SPLIT_CHEVRON_WIDTH, 35.0);
        assert_eq!(SPLIT_PAD_X, 11.0);
        assert_eq!(SPLIT_DIVIDER_WIDTH, 1.0);
        assert_eq!(CHEVRON_SIZE, 12.0);
        assert_eq!(CHEVRON_GAP, 8.0);
        assert_eq!(BUTTON_ICON_SIZE, 16.0);
        assert!((split_divider_x(120.0) - 84.0).abs() < 1e-6);
        assert_eq!(split_divider_x(10.0), 1.0);

        // AnimatedChevronDownSmallVisualSource.cpp press/rebound timings & offsets.
        assert_eq!(CHEVRON_PRESS_OFFSET_Y, 1.875);
        assert_eq!(CHEVRON_REBOUND_OFFSET_Y, -0.75);
        assert_eq!(CHEVRON_PRESS_MS, 150.0);
        assert_eq!(CHEVRON_PRESS_EASING, (0.167, 0.167, 0.65, 1.0));
        assert_eq!(CHEVRON_REBOUND_UP_MS, 83.0);
        assert_eq!(CHEVRON_REBOUND_UP_EASING, (0.55, 0.0, 0.75, 1.0));
        assert_eq!(CHEVRON_REBOUND_SETTLE_MS, 233.0);
        assert_eq!(CHEVRON_REBOUND_SETTLE_EASING, (0.35, 0.0, 0.0, 1.0));
    }

    #[test]
    fn split_button_keyboard_chords_match_winui3_spec() {
        let none = Modifiers::default();
        let alt = Modifiers {
            alt: true,
            ..Default::default()
        };
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };

        assert!(is_split_primary_key("Enter", "Enter", none));
        assert!(is_split_primary_key(" ", "Space", none));
        assert!(!is_split_primary_key("Enter", "Enter", alt));
        assert!(!is_split_primary_key("Enter", "Enter", ctrl));

        assert!(is_split_flyout_key("F4", "F4", none));
        assert!(is_split_flyout_key("ArrowDown", "ArrowDown", alt));
        assert!(!is_split_flyout_key("ArrowDown", "ArrowDown", none));
        assert!(!is_split_flyout_key("F4", "F4", alt));
        assert!(!is_split_flyout_key("F4", "F4", ctrl));
    }

    #[test]
    fn variant_colors_match_winui3_tokens() {
        assert_eq!(
            variant_fill_color(ButtonVariant::Standard, false, false),
            FluentColors::control_default()
        );
        assert_eq!(
            variant_fill_color(ButtonVariant::Standard, true, false),
            FluentColors::control_secondary()
        );
        assert_eq!(
            variant_fill_color(ButtonVariant::Standard, false, true),
            FluentColors::control_tertiary()
        );
        assert_eq!(
            variant_fill_color(ButtonVariant::Accent, false, false),
            FluentColors::accent_default()
        );
        assert_eq!(
            variant_fill_color(ButtonVariant::Subtle, false, false),
            FluentColors::subtle_transparent()
        );
        assert_eq!(
            variant_fill_color(ButtonVariant::Destructive, false, false),
            FluentColors::critical()
        );

        assert_eq!(
            variant_chevron_color(ButtonVariant::Standard, false, false),
            FluentColors::text_secondary()
        );
        assert_eq!(
            variant_chevron_color(ButtonVariant::Standard, true, false),
            FluentColors::text_primary()
        );
        assert_eq!(
            variant_chevron_color(ButtonVariant::Standard, false, true),
            FluentColors::text_tertiary()
        );
        assert_eq!(
            variant_chevron_color(ButtonVariant::Accent, false, false),
            FluentColors::text_on_accent()
        );
        assert_eq!(
            variant_chevron_color(ButtonVariant::Accent, false, true),
            FluentColors::text_on_accent_secondary()
        );
        assert_eq!(
            split_divider_color(ButtonVariant::Standard),
            FluentColors::control_stroke_default()
        );
        assert_eq!(
            split_divider_color(ButtonVariant::Accent),
            FluentColors::control_stroke_on_accent_tertiary()
        );
        assert_eq!(
            split_divider_color(ButtonVariant::Destructive),
            FluentColors::control_stroke_on_accent_tertiary()
        );
    }
}
