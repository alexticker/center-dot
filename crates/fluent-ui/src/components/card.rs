//! Fluent 2 / WinUI 3 `FluentCard` & `InteractiveCard` surface containers:
//! - [`CardVariant`] (`Default`, `Secondary`, `Elevated`, `Subtle`) semantic fill & elevation
//!   tokens (`card_default()`, `card_secondary()`, `card_default()` + soft [`ELEVATION_4`],
//!   `subtle_secondary()`).
//! - [`fluent_card`]: `OverlayCornerRadius = 8px`, `16px` horizontal / `12px` vertical padding,
//!   and flush `1px` `BackgroundSizing="InnerBorderEdge"` `CardStrokeColorDefault` outline with zero
//!   fractional-DPI seam.
//! - [`interactive_card`]: clickable card (`16px` horizontal / `12px` vertical padding) with
//!   smooth `83ms` (`DURATION_FASTER_MS`, `0ms` under `reduce_motion()`) hover/press background
//!   transitions (`ControlFillColorSecondary` / `ControlFillColorTertiary`), Direct2D `EvenOdd`
//!   `ControlElevationBorderBrush` directional bevel (flattening to `ControlStrokeColorDefault`
//!   on press), [`focus_ring`], and keyboard `Space`/`Enter` activation.
//! - [`fluent_card_with_header`]: structured card with header, `1px` `DividerStrokeColorDefault`
//!   separators, body, and optional footer section.

use crate::{
    primitives::surface::{
        control_elevation_gradient, focus_ring, inner_border_edge_frame,
        paint_inner_border_edge_chrome,
    },
    tokens::{
        DURATION_FASTER_MS, ELEVATION_4, FAST_OUT_SLOW_IN, FluentColors, FluentElevation,
        OVERLAY_CORNER_RADIUS, SPACE_L, SPACE_M, STROKE_THIN, bezier_easing,
    },
};
use nsh_base::button;
use nsh_core::{
    MouseEvent,
    element::{AdaptiveColor, Painter, canvas, color as resolve_color, dark},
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

fn card_elevation_shadows(elev: FluentElevation) -> [BoxShadow; 2] {
    let ambient = resolve_color(FluentColors::shadow_ambient()).into();
    let key = resolve_color(FluentColors::shadow_key()).into();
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

fn apply_card_elevation(v: View, variant: CardVariant) -> View {
    if let Some(elev) = variant.elevation() {
        v.style_with(move |s| s.shadow(card_elevation_shadows(elev)))
    } else {
        v
    }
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
/// `ControlElevationBorderBrush` directional bevel, [`focus_ring`], and keyboard `Space`/`Enter`
/// activation).
pub fn interactive_card(
    variant: CardVariant,
    content: impl IntoElement,
    on_click: impl Fn() + 'static,
) -> impl IntoElement {
    let hovered = signal(false);
    let pressed = signal(false);
    let box_size = signal((0.0_f32, 0.0_f32));

    // `0.0 = Pressed` (`ControlFillColorTertiary`), `1.0 = Rest` (variant fill),
    // `2.0 = PointerOver` (`ControlFillColorSecondary`), animating over 83ms `FAST_OUT_SLOW_IN`.
    let bg_anim = animated_value(1.0_f32);
    let bg_paint = bg_anim.interpolate_colors(
        &[0.0, 1.0, 2.0],
        &[
            FluentColors::control_tertiary(),
            variant.rest_fill(),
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
                let _ = bg_anim.timing(target, DURATION_FASTER_MS, bezier_easing(FAST_OUT_SLOW_IN));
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
                OVERLAY_CORNER_RADIUS,
                &bg_paint,
                resolve_color(FluentColors::control_stroke_default()),
            )
        } else {
            paint_inner_border_edge_chrome(
                Painter::new(),
                w,
                h,
                OVERLAY_CORNER_RADIUS,
                &bg_paint,
                control_elevation_gradient(h, dark()),
            )
        }
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    let mut card_btn = button()
        .relative()
        .w_full()
        .px(px(CARD_PADDING_X + STROKE_THIN))
        .py(px(CARD_PADDING_Y + STROKE_THIN))
        .rounded(px(OVERLAY_CORNER_RADIUS))
        .flex_col()
        .items_stretch()
        .bg(AdaptiveColor::TRANSPARENT)
        .focus_visible(focus_ring)
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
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
        .on_press(move |_: &()| on_click())
        .child(chrome)
        .child(view().w_full().flex_col().child(content));

    if let Some(elev) = variant.elevation() {
        card_btn = card_btn.style_with(move |s| s.shadow(card_elevation_shadows(elev)));
    }

    card_btn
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
            .px(px(CARD_PADDING_X))
            .py(px(CARD_SECTION_PAD_Y))
            .flex_row()
            .items_center()
            .child(header),
    )
    .child(
        view()
            .w_full()
            .h(px(STROKE_THIN))
            .bg(FluentColors::divider_stroke()),
    )
    .child(view().w_full().p(px(CARD_PADDING_X)).flex_col().child(body));

    if let Some(footer_el) = footer {
        inner = inner
            .child(
                view()
                    .w_full()
                    .h(px(STROKE_THIN))
                    .bg(FluentColors::divider_stroke()),
            )
            .child(
                view()
                    .w_full()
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
}
