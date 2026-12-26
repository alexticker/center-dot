//! Official Microsoft WinUI 3 `InfoBadge` (`InfoBadge_themeresources.xaml`, `InfoBadge.xaml`,
//! `InfoBadge.cpp`).
//!
//! Fidelity guarantees:
//! - Exact WinUI 3 severity brushes (`Common_themeresources_any.xaml` &
//!   `InfoBadge_themeresources.xaml`):
//!   - [`BadgeSeverity::Attention`] -> `SystemFillColorAttentionBrush` (`status_attention`)
//!   - [`BadgeSeverity::Informational`] -> `SystemFillColorSolidNeutralBrush` (`status_neutral`)
//!   - [`BadgeSeverity::Success`] -> `SystemFillColorSuccessBrush` (`status_success`)
//!   - [`BadgeSeverity::Caution`] -> `SystemFillColorCautionBrush` (`status_caution`)
//!   - [`BadgeSeverity::Critical`] -> `SystemFillColorCriticalBrush` (`status_critical`)
//! - Exact display kinds:
//!   - Dot: `4×4` default WinUI 3 dot ([`badge_dot`], `BADGE_DOT_SIZE`,
//!     `InfoBadgeMinWidth`/`InfoBadgeMinHeight = 4`), explicit-size [`badge_dot_sized`] (e.g.
//!     `10×10`), and [`badge_dot_small`] kept as a thin alias to [`badge_dot`].
//!   - Value: `16px` pill height (`BADGE_SIZE`), `16px` min width (circular for single digits,
//!     horizontally expanding pill with `4px` horizontal padding and `2px` bottom optical margin
//!     per `ValueInfoBadgeTextMargin = 4,0,4,2`), `11px` Regular (`FontWeight::NORMAL`)
//!     `TextOnAccentFillColorPrimary`.
//!   - Icon: `16×16` circular badge (`BADGE_SIZE`) hosting a centered `8px` (`4px` inset matching
//!     `IconInfoBadgeIconMargin = 4,4,4,4`) [`IconSource`] ([`badge_icon`]) or official WinUI 3
//!     severity `SegoeGlyph` preset ([`badge_icon_preset`]) in `TextOnAccentFillColorPrimary`.

use crate::{
    icons::{IconSource, icon_sized},
    primitives::segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
    tokens::{BADGE_DOT_SIZE, BADGE_SIZE, FluentColors, SPACE_XS},
};
use nsh_core::{
    element::{AdaptiveColor, FontWeight, canvas, color as resolve_color},
    geometry::px,
    prelude::*,
};

/// `InfoBadgeValueFontSize` (`11px`).
const BADGE_VALUE_FONT_SIZE: f32 = 11.0;
/// `ValueInfoBadgeTextMargin` bottom optical centering offset (`2px`).
const BADGE_VALUE_OPTICAL_PB: f32 = 2.0;
/// Centered icon size inside a `16×16` icon badge (`8px`, `4px` inset per `IconInfoBadgeIconMargin`).
const BADGE_ICON_SIZE: f32 = 8.0;

/// Semantic severity palette for WinUI 3 `InfoBadge`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeSeverity {
    Attention,
    Informational,
    Success,
    Caution,
    Critical,
}

impl BadgeSeverity {
    /// Returns the official WinUI 3 background brush for this severity.
    #[inline]
    pub fn background(self) -> AdaptiveColor {
        match self {
            Self::Attention => FluentColors::status_attention(),
            Self::Informational => FluentColors::status_neutral(),
            Self::Success => FluentColors::status_success(),
            Self::Caution => FluentColors::status_caution(),
            Self::Critical => FluentColors::status_critical(),
        }
    }
}

/// Maps each [`BadgeSeverity`] to its official WinUI 3 `InfoBadge_themeresources.xaml` preset
/// `Segoe Fluent Icons` glyph.
#[inline]
const fn severity_preset_glyph(severity: BadgeSeverity) -> SegoeGlyph {
    match severity {
        BadgeSeverity::Attention => SegoeGlyph::BadgeAttention,
        BadgeSeverity::Informational => SegoeGlyph::StatusInfo,
        BadgeSeverity::Success => SegoeGlyph::BadgeAccept,
        BadgeSeverity::Caution => SegoeGlyph::BadgeImportant,
        BadgeSeverity::Critical => SegoeGlyph::ChromeClose,
    }
}

/// Resolves a dot diameter, falling back to `BADGE_DOT_SIZE` (`4px`) for non-positive/non-finite input.
#[inline]
fn resolve_dot_size(size: f32) -> f32 {
    if size.is_finite() && size > 0.0 {
        size
    } else {
        BADGE_DOT_SIZE
    }
}

/// Visual display kind for [`info_badge`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BadgeKind {
    Dot,
    Value(u32),
    Icon(IconSource),
}

/// Official WinUI 3 `InfoBadge` dispatching across [`BadgeKind::Dot`], [`BadgeKind::Value`],
/// and [`BadgeKind::Icon`].
pub fn info_badge(kind: BadgeKind, severity: BadgeSeverity) -> impl IntoElement {
    match kind {
        BadgeKind::Dot => badge_dot(severity).into_element(),
        BadgeKind::Value(value) => badge_value(value, severity).into_element(),
        BadgeKind::Icon(source) => badge_icon(source, severity).into_element(),
    }
}

/// Default `4×4` circular WinUI 3 dot `InfoBadge` (`BADGE_DOT_SIZE = 4px`, matching
/// `InfoBadgeMinWidth`/`InfoBadgeMinHeight = 4`).
pub fn badge_dot(severity: BadgeSeverity) -> impl IntoElement {
    badge_dot_sized(BADGE_DOT_SIZE, severity)
}

/// Explicitly sized circular WinUI 3 dot `InfoBadge` (e.g. `10.0` for larger showcase dots;
/// falls back to `BADGE_DOT_SIZE` when `size <= 0.0` or non-finite).
pub fn badge_dot_sized(size: f32, severity: BadgeSeverity) -> impl IntoElement {
    let eff_size = resolve_dot_size(size);
    view()
        .size(px(eff_size))
        .flex_shrink(0.0)
        .rounded_full()
        .pointer_events(PointerEvents::None)
        .bg(move || severity.background())
}

/// Backwards-compatible thin alias for [`badge_dot`] (`4×4` compact WinUI 3 dot `InfoBadge`).
pub fn badge_dot_small(severity: BadgeSeverity) -> impl IntoElement {
    badge_dot(severity)
}

/// Numeric pill WinUI 3 `InfoBadge` (`16px` height, `16px` min width, `4px` horizontal padding,
/// `2px` bottom optical centering per `ValueInfoBadgeTextMargin = 4,0,4,2`, `11px` Regular
/// `TextOnAccentFillColorPrimary`).
pub fn badge_value(value: u32, severity: BadgeSeverity) -> impl IntoElement {
    view()
        .h(px(BADGE_SIZE))
        .min_w(px(BADGE_SIZE))
        .px(px(SPACE_XS))
        .flex_shrink(0.0)
        .rounded_full()
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .bg(move || severity.background())
        .child(
            text(value.to_string())
                .pb(px(BADGE_VALUE_OPTICAL_PB))
                .text_size(px(BADGE_VALUE_FONT_SIZE))
                .line_height(px(12.0))
                .font_weight(FontWeight::NORMAL)
                .text_color(FluentColors::text_on_accent_primary())
                .pointer_events(PointerEvents::None),
        )
}

/// Circular `16×16` icon WinUI 3 `InfoBadge` with a centered `8px` (`4px` inset) [`IconSource`]
/// tinted in `TextOnAccentFillColorPrimary`.
pub fn badge_icon(icon: impl Into<IconSource>, severity: BadgeSeverity) -> impl IntoElement {
    let source = icon.into();
    view()
        .size(px(BADGE_SIZE))
        .flex_shrink(0.0)
        .rounded_full()
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .bg(move || severity.background())
        .child(icon_sized(
            source,
            BADGE_ICON_SIZE,
            FluentColors::text_on_accent_primary(),
        ))
}

/// Circular `16×16` icon WinUI 3 `InfoBadge` rendering the official severity `SegoeGlyph` preset
/// (`Attention -> BadgeAttention`, `Informational -> StatusInfo`, `Success -> BadgeAccept`,
/// `Caution -> BadgeImportant`, `Critical -> ChromeClose`) at `8px` in
/// `TextOnAccentFillColorPrimary`.
pub fn badge_icon_preset(severity: BadgeSeverity) -> impl IntoElement {
    let glyph = severity_preset_glyph(severity);
    let glyph_view = canvas(move || {
        paint_segoe_glyph(
            glyph,
            BADGE_ICON_SIZE,
            resolve_color(FluentColors::text_on_accent_primary()),
        )
    })
    .size(px(BADGE_ICON_SIZE))
    .pointer_events(PointerEvents::None);

    view()
        .size(px(BADGE_SIZE))
        .flex_shrink(0.0)
        .rounded_full()
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .bg(move || severity.background())
        .child(glyph_view)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_maps_to_official_winui3_status_brushes() {
        assert_eq!(
            BadgeSeverity::Attention.background(),
            FluentColors::status_attention()
        );
        assert_eq!(
            BadgeSeverity::Informational.background(),
            FluentColors::status_neutral()
        );
        assert_eq!(
            BadgeSeverity::Success.background(),
            FluentColors::status_success()
        );
        assert_eq!(
            BadgeSeverity::Caution.background(),
            FluentColors::status_caution()
        );
        assert_eq!(
            BadgeSeverity::Critical.background(),
            FluentColors::status_critical()
        );
    }

    #[test]
    fn severity_preset_glyphs_match_winui3_infobadge_xaml() {
        assert_eq!(
            severity_preset_glyph(BadgeSeverity::Attention),
            SegoeGlyph::BadgeAttention
        );
        assert_eq!(
            severity_preset_glyph(BadgeSeverity::Informational),
            SegoeGlyph::StatusInfo
        );
        assert_eq!(
            severity_preset_glyph(BadgeSeverity::Success),
            SegoeGlyph::BadgeAccept
        );
        assert_eq!(
            severity_preset_glyph(BadgeSeverity::Caution),
            SegoeGlyph::BadgeImportant
        );
        assert_eq!(
            severity_preset_glyph(BadgeSeverity::Critical),
            SegoeGlyph::ChromeClose
        );

        for sev in [
            BadgeSeverity::Attention,
            BadgeSeverity::Informational,
            BadgeSeverity::Success,
            BadgeSeverity::Caution,
            BadgeSeverity::Critical,
        ] {
            let _ = paint_segoe_glyph(
                severity_preset_glyph(sev),
                BADGE_ICON_SIZE,
                nsh_core::color::Hsla::default(),
            );
        }
    }

    #[test]
    fn badge_geometry_matches_infobadge_xaml() {
        assert_eq!(BADGE_DOT_SIZE, 4.0);
        assert_eq!(BADGE_SIZE, 16.0);
        assert_eq!(BADGE_VALUE_FONT_SIZE, 11.0);
        assert_eq!(BADGE_VALUE_OPTICAL_PB, 2.0);
        assert_eq!(BADGE_ICON_SIZE, 8.0);
        assert_eq!(SPACE_XS, 4.0);

        assert_eq!(resolve_dot_size(10.0), 10.0);
        assert_eq!(resolve_dot_size(4.0), 4.0);
        assert_eq!(resolve_dot_size(0.0), BADGE_DOT_SIZE);
        assert_eq!(resolve_dot_size(-2.0), BADGE_DOT_SIZE);
        assert_eq!(resolve_dot_size(f32::NAN), BADGE_DOT_SIZE);
    }

    #[test]
    fn badge_kind_variants_hold_expected_payloads() {
        const CHECK_PATH: &str = "M2 10L8 16L18 4";
        let dot = BadgeKind::Dot;
        let val = BadgeKind::Value(42);
        let ic = BadgeKind::Icon(IconSource::path(CHECK_PATH));

        assert_eq!(dot, BadgeKind::Dot);
        assert_eq!(val, BadgeKind::Value(42));
        assert_eq!(ic, BadgeKind::Icon(IconSource::path(CHECK_PATH)));
        assert_ne!(dot, val);
    }
}
