//! Fluent 2 / WinUI 3 `FluentCard` & `InteractiveCard` surface containers:
//! - [`CardVariant`] (`Default`, `Secondary`, `Elevated`, `Subtle`) semantic fill & elevation
//!   tokens (`card_default()`, `card_secondary()`, `card_default()` + soft [`ELEVATION_4`],
//!   `subtle_secondary()`).
//! - [`fluent_card`]: `OverlayCornerRadius = 8px`, `16px` horizontal / `12px` vertical padding,
//!   and flush `1px` `BackgroundSizing="InnerBorderEdge"` `CardStrokeColorDefault` outline with zero
//!   fractional-DPI seam.
//! - [`interactive_card`]: clickable card (`16px` horizontal / `12px` vertical padding) with
//!   smooth `83ms` (`DURATION_FASTER_MS`, `0ms` under `reduce_motion()`) hover/press background
//!   transitions (`Rest` → `ControlFillColorSecondary` → `ControlFillColorTertiary`), Direct2D
//!   `EvenOdd` `ControlElevationBorderBrush` directional bevel (flattening to
//!   `ControlStrokeColorDefault` on press), pointer drag-out/drag-back-in (`pointer_pressed &&
//!   hovered`), [`focus_ring`], UIA [`AccessibilityRole::Button`], and keyboard `Space`/`Enter`
//!   activation with visual press feedback.
//! - [`fluent_card_with_header`]: structured card with header, `1px` `DividerStrokeColorDefault`
//!   separators, body, and optional footer section.

use crate::{
    primitives::surface::{
        control_elevation_gradient, focus_ring, inner_border_edge_frame,
        paint_inner_border_edge_chrome, pick_theme,
    },
    tokens::{
        DURATION_FASTER_MS, ELEVATION_4, FAST_OUT_SLOW_IN, FluentColors, FluentElevation,
        OVERLAY_CORNER_RADIUS, SPACE_L, SPACE_M, STROKE_THIN, bezier_easing,
    },
};
use nsh_core::{
    KeyEvent, MouseEvent,
    element::{AdaptiveColor, Painter, canvas, dark},
    geometry::{Bounds, Points, px},
    prelude::*,
};
use std::cell::Cell;

/// Standard Fluent 2 / WinUI 3 card horizontal padding (`16px`).
const CARD_PADDING_X: f32 = SPACE_L;
/// Standard Fluent 2 / WinUI 3 card vertical padding (`12px`).
const CARD_PADDING_Y: f32 = SPACE_M;
/// Structured card header/footer vertical padding (`12px`).
const CARD_SECTION_PAD_Y: f32 = SPACE_M;

/// Visual surface variants for [`fluent_card`], [`interactive_card`], and
/// [`fluent_card_with_header`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardVariant {
    /// Primary WinUI 3 card surface (`CardBackgroundFillColorDefault`).
    Default,
    /// Muted nested card surface (`CardBackgroundFillColorSecondary`).
    Secondary,
    /// Elevated card surface (`CardBackgroundFillColorDefault` + soft [`ELEVATION_4`] shadow).
    Elevated,
    /// Low-emphasis subtle container (`SubtleFillColorSecondary`).
    Subtle,
}

impl CardVariant {
    /// Returns the resting background fill token for this card variant.
    #[inline]
    pub fn rest_fill(self) -> AdaptiveColor {
        match self {
            Self::Default | Self::Elevated => FluentColors::card_default(),
            Self::Secondary => FluentColors::card_secondary(),
            Self::Subtle => FluentColors::subtle_secondary(),
        }
    }

    /// Returns the paired ambient + key elevation shadow for [`Self::Elevated`], or `None`.
    #[inline]
    pub const fn elevation(self) -> Option<FluentElevation> {
        match self {
            Self::Elevated => Some(ELEVATION_4),
            Self::Default | Self::Secondary | Self::Subtle => None,
        }
    }
}

fn card_elevation_shadows(elev: FluentElevation, is_dark: bool) -> [BoxShadow; 2] {
    let ambient = pick_theme(FluentColors::shadow_ambient(), is_dark).into();
    let key = pick_theme(FluentColors::shadow_key(), is_dark).into();
    [
        BoxShadow {
            offset_x: px(0.0),
            offset_y: px(0.0),
            blur: px(elev.ambient_blur),
            spread: px(0.0),
            color: ambient,
            inset: false,
        },
        BoxShadow {
            offset_x: px(0.0),
            offset_y: px(elev.key_offset_y),
            blur: px(elev.key_blur),
            spread: px(0.0),
            color: key,
            inset: false,
        },
    ]
}

fn apply_card_elevation<S: Styled>(el: S, variant: CardVariant) -> S {
    if let Some(elev) = variant.elevation() {
        el.shadow(card_elevation_shadows(elev, false))
            .dark(move |s| s.shadow(card_elevation_shadows(elev, true)))
    } else {
        el
    }
}

/// Visual pressed state for [`interactive_card`]: gates pointer press on `hovered` so dragging
/// the pointer outside clears pressed styling (and dragging back in restores it) while preserving
/// keyboard `Space`/`Enter` press feedback regardless of pointer position.
#[inline]
const fn interactive_card_is_pressed(
    pointer_pressed: bool,
    hovered: bool,
    key_pressed: bool,
) -> bool {
    (pointer_pressed && hovered) || key_pressed
}

/// Animated background stop index for [`interactive_card`]:
/// `0.0 = Rest` (variant fill), `1.0 = PointerOver` (`ControlFillColorSecondary`),
/// `2.0 = Pressed` (`ControlFillColorTertiary`).
///
/// Ordering `Rest (0) <-> PointerOver (1) <-> Pressed (2)` ensures every standard pointer cycle
/// (`Rest -> Hover -> Pressed -> Hover -> Rest`) interpolates strictly between adjacent stops
/// without flashing through the resting surface fill during `Hover <-> Pressed` clicks.
#[inline]
const fn interactive_card_bg_target(hovered: bool, pressed: bool) -> f32 {
    if pressed {
        2.0
    } else if hovered {
        1.0
    } else {
        0.0
    }
}

/// Returns whether a key press matches `Space` or `Enter` (ignoring modifier state, used on key-up
/// so releasing a key always clears keyboard pressed styling cleanly).
#[inline]
fn is_card_activate_key_identity(e: &KeyEvent) -> bool {
    e.key.as_ref() == "Enter" || e.key.as_ref() == " " || e.code.as_ref() == "Space"
}

/// Returns whether a `KeyDown` event triggers WinUI 3 button/card activation (`Space`/`Enter`
/// without `Ctrl`/`Alt`/`Meta`, not prevented by a child capture rule, and not IME-composing).
#[inline]
fn is_card_activate_key_down(e: &KeyEvent) -> bool {
    !e.default_prevented
        && !e.is_composing
        && !(e.modifiers.ctrl || e.modifiers.alt || e.modifiers.cmd)
        && is_card_activate_key_identity(e)
}

#[inline]
fn card_divider() -> View {
    view()
        .w_full()
        .h(px(STROKE_THIN))
        .flex_shrink(0.0)
        .bg(FluentColors::divider_stroke())
}

/// Static Fluent 2 / WinUI 3 card container (`OverlayCornerRadius = 8px`, `16px` horizontal /
/// `12px` vertical padding, `InnerBorderEdge` flush `1px` `CardStrokeColorDefault` outline, and
/// optional [`ELEVATION_4`] shadow on [`CardVariant::Elevated`]).
pub fn fluent_card(variant: CardVariant, content: impl IntoElement) -> impl IntoElement {
    let inner = inner_border_edge_frame(
        OVERLAY_CORNER_RADIUS,
        variant.rest_fill(),
        FluentColors::card_stroke(),
    )
    .w_full()
    .px(px(CARD_PADDING_X))
    .py(px(CARD_PADDING_Y))
    .flex_col()
    .child(content);

    let outer = view()
        .w_full()
        .p(px(STROKE_THIN))
        .rounded(px(OVERLAY_CORNER_RADIUS));
    apply_card_elevation(outer, variant).child(inner)
}

/// Interactive clickable Fluent 2 / WinUI 3 card (`OverlayCornerRadius = 8px`, `16px` horizontal /
/// `12px` vertical padding, smooth `83ms` hover/press background transition to
/// `ControlFillColorSecondary` / `ControlFillColorTertiary`, Direct2D `InnerBorderEdge`
/// `ControlElevationBorderBrush` directional bevel, pointer drag-out handling, [`focus_ring`],
/// UIA [`AccessibilityRole::Button`], and keyboard `Space`/`Enter` activation).
pub fn interactive_card(
    variant: CardVariant,
    content: impl IntoElement,
    on_click: impl Fn() + 'static,
) -> impl IntoElement {
    let hovered = signal(false);
    let pointer_pressed = signal(false);
    let key_pressed = signal(false);
    let box_size = signal((0.0_f32, 0.0_f32));

    let is_pressed = computed(move || {
        interactive_card_is_pressed(pointer_pressed.get(), hovered.get(), key_pressed.get())
    });

    // `0.0 = Rest` (variant fill), `1.0 = PointerOver` (`ControlFillColorSecondary`),
    // `2.0 = Pressed` (`ControlFillColorTertiary`), animating over 83ms `FAST_OUT_SLOW_IN`.
    let bg_anim = animated_value(0.0_f32);
    let bg_paint = bg_anim.interpolate_colors(
        &[0.0, 1.0, 2.0],
        &[
            variant.rest_fill(),
            FluentColors::control_secondary(),
            FluentColors::control_tertiary(),
        ],
    );
    let last_target = Cell::new(0.0_f32);
    effect(move || {
        let target = interactive_card_bg_target(hovered.get(), is_pressed.get());
        if (target - last_target.get()).abs() > 1e-3 {
            last_target.set(target);
            if reduce_motion() {
                bg_anim.set(target);
            } else {
                let _ = bg_anim.timing(target, DURATION_FASTER_MS, bezier_easing(FAST_OUT_SLOW_IN));
            }
        }
    });

    let chrome = canvas(move || {
        let (w, h) = box_size.get();
        if w <= 2.0 || h <= 2.0 {
            return Painter::new();
        }
        let is_dark = dark();
        if is_pressed.get() {
            paint_inner_border_edge_chrome(
                Painter::new(),
                w,
                h,
                OVERLAY_CORNER_RADIUS,
                &bg_paint,
                pick_theme(FluentColors::control_stroke_default(), is_dark),
            )
        } else {
            paint_inner_border_edge_chrome(
                Painter::new(),
                w,
                h,
                OVERLAY_CORNER_RADIUS,
                &bg_paint,
                control_elevation_gradient(h, is_dark),
            )
        }
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    let card = view()
        .relative()
        .w_full()
        .px(px(CARD_PADDING_X + STROKE_THIN))
        .py(px(CARD_PADDING_Y + STROKE_THIN))
        .rounded(px(OVERLAY_CORNER_RADIUS))
        .flex_col()
        .items_stretch()
        .bg(AdaptiveColor::TRANSPARENT)
        .role(AccessibilityRole::Button)
        .focusable(true)
        .focus_visible(focus_ring)
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .on_press_down(move |_: &()| pointer_pressed.set(true))
        .on_press_up(move |_: &()| pointer_pressed.set(false))
        .on_blur(move || key_pressed.set(false))
        .on_key_down(move |e: &KeyEvent| {
            if is_card_activate_key_down(e) {
                key_pressed.set(true);
            }
        })
        .on_key_up(move |e: &KeyEvent| {
            if is_card_activate_key_identity(e) {
                key_pressed.set(false);
            }
        })
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            let h = b.size.height.0;
            let (pw, ph) = box_size.get_untracked();
            if (pw - w).abs() > 0.01 || (ph - h).abs() > 0.01 {
                box_size.set((w, h));
            }
        })
        .on_press(move |_: &()| on_click())
        .child(chrome)
        .child(view().w_full().min_w(px(0.0)).flex_col().child(content));

    apply_card_elevation(card, variant)
}

/// Structured Fluent 2 / WinUI 3 card with distinct header, `1px` `DividerStrokeColorDefault`
/// dividers, body content, and optional footer section.
pub fn fluent_card_with_header(
    variant: CardVariant,
    header: impl IntoElement,
    body: impl IntoElement,
    footer: Option<AnyElement>,
) -> impl IntoElement {
    let mut inner = inner_border_edge_frame(
        OVERLAY_CORNER_RADIUS,
        variant.rest_fill(),
        FluentColors::card_stroke(),
    )
    .w_full()
    .flex_col()
    .overflow_hidden()
    .child(
        view()
            .w_full()
            .flex_shrink(0.0)
            .px(px(CARD_PADDING_X))
            .py(px(CARD_SECTION_PAD_Y))
            .flex_row()
            .items_center()
            .child(header),
    )
    .child(card_divider())
    .child(
        view()
            .w_full()
            .min_w(px(0.0))
            .p(px(CARD_PADDING_X))
            .flex_col()
            .child(body),
    );

    if let Some(footer_el) = footer {
        inner = inner.child(card_divider()).child(
            view()
                .w_full()
                .flex_shrink(0.0)
                .px(px(CARD_PADDING_X))
                .py(px(CARD_SECTION_PAD_Y))
                .flex_row()
                .items_center()
                .child(footer_el),
        );
    }

    let outer = view()
        .w_full()
        .p(px(STROKE_THIN))
        .rounded(px(OVERLAY_CORNER_RADIUS));
    apply_card_elevation(outer, variant).child(inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_variants_map_to_winui3_surfaces_and_elevation() {
        assert_eq!(
            CardVariant::Default.rest_fill(),
            FluentColors::card_default()
        );
        assert_eq!(
            CardVariant::Secondary.rest_fill(),
            FluentColors::card_secondary()
        );
        assert_eq!(
            CardVariant::Elevated.rest_fill(),
            FluentColors::card_default()
        );
        assert_eq!(
            CardVariant::Subtle.rest_fill(),
            FluentColors::subtle_secondary()
        );

        assert_eq!(CardVariant::Default.elevation(), None);
        assert_eq!(CardVariant::Secondary.elevation(), None);
        assert_eq!(CardVariant::Elevated.elevation(), Some(ELEVATION_4));
        assert_eq!(CardVariant::Subtle.elevation(), None);
    }

    #[test]
    fn card_geometry_and_elevation_metrics_match_fluent2_spec() {
        assert_eq!(OVERLAY_CORNER_RADIUS, 8.0);
        assert_eq!(CARD_PADDING_X, 16.0);
        assert_eq!(CARD_PADDING_Y, 12.0);
        assert_eq!(CARD_SECTION_PAD_Y, 12.0);
        assert_eq!(STROKE_THIN, 1.0);
        assert_eq!(DURATION_FASTER_MS, 83.0);
        assert_eq!(ELEVATION_4.ambient_blur, 2.0);
        assert_eq!(ELEVATION_4.key_offset_y, 2.0);
        assert_eq!(ELEVATION_4.key_blur, 4.0);
    }

    #[test]
    fn elevated_card_shadows_resolve_distinct_light_and_dark_layers() {
        let light = card_elevation_shadows(ELEVATION_4, false);
        let dark = card_elevation_shadows(ELEVATION_4, true);

        for layers in [&light, &dark] {
            assert_eq!(layers[0].offset_x, px(0.0));
            assert_eq!(layers[0].offset_y, px(0.0));
            assert_eq!(layers[0].blur, px(ELEVATION_4.ambient_blur));
            assert_eq!(layers[0].spread, px(0.0));
            assert!(!layers[0].inset);

            assert_eq!(layers[1].offset_x, px(0.0));
            assert_eq!(layers[1].offset_y, px(ELEVATION_4.key_offset_y));
            assert_eq!(layers[1].blur, px(ELEVATION_4.key_blur));
            assert_eq!(layers[1].spread, px(0.0));
            assert!(!layers[1].inset);
        }

        assert_eq!(
            light[0].color,
            pick_theme(FluentColors::shadow_ambient(), false).into()
        );
        assert_eq!(
            dark[0].color,
            pick_theme(FluentColors::shadow_ambient(), true).into()
        );
        assert_eq!(
            light[1].color,
            pick_theme(FluentColors::shadow_key(), false).into()
        );
        assert_eq!(
            dark[1].color,
            pick_theme(FluentColors::shadow_key(), true).into()
        );
        // Dark mode shadows are stronger than Light mode shadows to remain legible on dark Mica.
        assert!((light[0].color.0 & 0xFF) < (dark[0].color.0 & 0xFF));
        assert!((light[1].color.0 & 0xFF) < (dark[1].color.0 & 0xFF));
    }

    #[test]
    fn interactive_card_pointer_drag_out_and_keyboard_press_state_machine() {
        // Rest and Hover
        assert!(!interactive_card_is_pressed(false, false, false));
        assert!(!interactive_card_is_pressed(false, true, false));
        // Pointer press inside card
        assert!(interactive_card_is_pressed(true, true, false));
        // Pointer drag-out while holding clears visual pressed state
        assert!(!interactive_card_is_pressed(true, false, false));
        // Keyboard Space/Enter shows pressed state even without pointer hover
        assert!(interactive_card_is_pressed(false, false, true));
        assert!(interactive_card_is_pressed(false, true, true));

        // Adjacent stop ordering: Rest (0.0) <-> Hover (1.0) <-> Pressed (2.0)
        assert_eq!(interactive_card_bg_target(false, false), 0.0);
        assert_eq!(interactive_card_bg_target(true, false), 1.0);
        assert_eq!(interactive_card_bg_target(true, true), 2.0);
        assert_eq!(interactive_card_bg_target(false, true), 2.0);
    }

    #[test]
    fn interactive_card_keyboard_activation_filter_accepts_plain_space_and_enter() {
        let mut enter = KeyEvent::default();
        enter.key = SharedString::new_static("Enter");

        let mut space = KeyEvent::default();
        space.key = SharedString::new_static(" ");
        space.code = SharedString::new_static("Space");

        let mut space_by_code = KeyEvent::default();
        space_by_code.code = SharedString::new_static("Space");

        let mut ctrl_enter = enter.clone();
        ctrl_enter.modifiers.ctrl = true;

        let mut prevented_space = space.clone();
        prevented_space.default_prevented = true;

        let mut composing_enter = enter.clone();
        composing_enter.is_composing = true;

        let mut escape = KeyEvent::default();
        escape.key = SharedString::new_static("Escape");

        assert!(is_card_activate_key_down(&enter));
        assert!(is_card_activate_key_down(&space));
        assert!(is_card_activate_key_down(&space_by_code));
        assert!(!is_card_activate_key_down(&ctrl_enter));
        assert!(!is_card_activate_key_down(&prevented_space));
        assert!(!is_card_activate_key_down(&composing_enter));
        assert!(!is_card_activate_key_down(&escape));

        // Key-up identity matches regardless of modifier changes during hold.
        assert!(is_card_activate_key_identity(&ctrl_enter));
        assert!(is_card_activate_key_identity(&space));
        assert!(!is_card_activate_key_identity(&escape));
    }
}
