//! Official Microsoft **Fluent UI System Icons** (`20px Regular`, `viewBox="0 0 20 20"`) rendered
//! natively via Direct2D cached SVG [`Path`]s, plus CenterDot's matching `20×20` reticle icon.
//!
//! Because every icon shares Microsoft's `20×20` optical keyline grid (`1px` uniform regular
//! stroke weight, rounded joints/caps, built-in square/circle optical balance), every navigation
//! item (`16px`) and `SettingsCard` (`20px`) achieves identical visual weight with zero font
//! hinting or per-glyph scaling artifacts.

mod paths;

use crate::theme::FluentColors;
use nsh_core::{
    canvas::{FillRule, LineCap, Path, svg_path},
    element::{AdaptiveColor, Painter, canvas, color as resolve_color},
    geometry::px,
    prelude::*,
};
use std::{f32::consts::TAU, sync::OnceLock};

const ICON_VIEWBOX: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum FluentIcon {
    Crosshair = 0,
    Star,
    Monitor,
    Settings,
    Shapes,
    Color,
    Contrast,
    Length,
    LineWeight,
    Gap,
    Tee,
    Bullseye,
    Border,
    MoveHorizontal,
    MoveVertical,
    Theme,
    Globe,
    Power,
    Eye,
    Keyboard,
    Sync,
    Info,
    Warning,
    Error,
    Success,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    Refresh,
    ZoomIn,
    Edit,
    Delete,
}

const ICON_COUNT: usize = 32;

impl FluentIcon {
    /// Official `microsoft/fluentui-system-icons` `20px Regular` SVG path string (`None` for custom
    /// procedural `Crosshair`).
    pub const fn svg_path_data(self) -> Option<&'static str> {
        match self {
            Self::Crosshair => None,
            Self::Star => Some(paths::STAR),
            Self::Monitor => Some(paths::MONITOR),
            Self::Settings => Some(paths::SETTINGS),
            Self::Shapes => Some(paths::SHAPES),
            Self::Color => Some(paths::COLOR),
            Self::Contrast => Some(paths::CONTRAST),
            Self::Length => Some(paths::LENGTH),
            Self::LineWeight => Some(paths::LINE_WEIGHT),
            Self::Gap => Some(paths::GAP),
            Self::Tee => Some(paths::TEE),
            Self::Bullseye => Some(paths::BULLSEYE),
            Self::Border => Some(paths::BORDER),
            Self::MoveHorizontal => Some(paths::MOVE_HORIZONTAL),
            Self::MoveVertical => Some(paths::MOVE_VERTICAL),
            Self::Theme => Some(paths::THEME),
            Self::Globe => Some(paths::GLOBE),
            Self::Power => Some(paths::POWER),
            Self::Eye => Some(paths::EYE),
            Self::Keyboard => Some(paths::KEYBOARD),
            Self::Sync => Some(paths::SYNC),
            Self::Info => Some(paths::INFO),
            Self::Warning => Some(paths::WARNING),
            Self::Error => Some(paths::ERROR),
            Self::Success => Some(paths::SUCCESS),
            Self::ChevronLeft => Some(paths::CHEVRON_LEFT),
            Self::ChevronRight => Some(paths::CHEVRON_RIGHT),
            Self::ChevronDown => Some(paths::CHEVRON_DOWN),
            Self::Refresh => Some(paths::REFRESH),
            Self::ZoomIn => Some(paths::ZOOM_IN),
            Self::Edit => Some(paths::EDIT),
            Self::Delete => Some(paths::DELETE),
        }
    }

    fn cached_path(self) -> Option<&'static Path> {
        static CACHE: [OnceLock<Path>; ICON_COUNT] = [const { OnceLock::new() }; ICON_COUNT];
        let d = self.svg_path_data()?;
        Some(CACHE[self as usize].get_or_init(|| svg_path(d)))
    }
}

/// Renders an 18×18 WinUI 3 navigation/inline icon (`14.4px` optical glyph on `20×20` grid).
pub fn icon(kind: FluentIcon) -> impl IntoElement {
    icon_colored(kind, FluentColors::text_primary())
}

/// Renders a WinUI 3 icon at an explicit `size × size` (e.g. `16px` for NavigationView, `20px`
/// native 1:1 for `SettingsCard`) with an `AdaptiveColor`.
pub fn icon_sized(kind: FluentIcon, size: f32, color: AdaptiveColor) -> impl IntoElement {
    let scale = size / ICON_VIEWBOX;

    let painter = canvas(move || {
        let ink = resolve_color(color);
        if let Some(path) = kind.cached_path() {
            return Painter::new()
                .scale(scale, scale)
                .fill_color(ink)
                .fill_path(path, FillRule::NonZero);
        }

        // Custom CenterDot reticle aligned cleanly on Microsoft's `20×20` optical grid:
        // open circle ring needs slightly larger ring radius (`r = 5.9`) and outer reach (`1.25..18.75`)
        // to match the optical visual mass of `Star`, `Desktop`, and `Settings`.
        let c = 10.0;
        let r = 5.9;
        let dot = 1.85;
        let outer = 1.25;
        let inner = c - r;
        Painter::new()
            .scale(scale, scale)
            .stroke_color(ink)
            .fill_color(ink)
            .line_width(1.2)
            .line_cap(LineCap::Round)
            .begin_path()
            .arc(c, c, r, 0.0, TAU)
            .stroke()
            .begin_path()
            .move_to(c, outer)
            .line_to(c, inner)
            .move_to(c, ICON_VIEWBOX - inner)
            .line_to(c, ICON_VIEWBOX - outer)
            .move_to(outer, c)
            .line_to(inner, c)
            .move_to(ICON_VIEWBOX - inner, c)
            .line_to(ICON_VIEWBOX - outer, c)
            .stroke()
            .begin_path()
            .arc(c, c, dot, 0.0, TAU)
            .fill()
    })
    .size(px(size))
    .pointer_events(PointerEvents::None);

    view()
        .size(px(size))
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
        .child(painter)
}

/// Renders an 18×18 WinUI 3 navigation/inline icon with an explicit `AdaptiveColor`.
pub fn icon_colored(kind: FluentIcon, color: AdaptiveColor) -> impl IntoElement {
    icon_sized(kind, 18.0, color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_fluent_svg_paths_parse_cleanly() {
        let all = [
            FluentIcon::Star,
            FluentIcon::Monitor,
            FluentIcon::Settings,
            FluentIcon::Shapes,
            FluentIcon::Color,
            FluentIcon::Contrast,
            FluentIcon::Length,
            FluentIcon::LineWeight,
            FluentIcon::Gap,
            FluentIcon::Tee,
            FluentIcon::Bullseye,
            FluentIcon::Border,
            FluentIcon::MoveHorizontal,
            FluentIcon::MoveVertical,
            FluentIcon::Theme,
            FluentIcon::Globe,
            FluentIcon::Power,
            FluentIcon::Eye,
            FluentIcon::Keyboard,
            FluentIcon::Sync,
            FluentIcon::Info,
            FluentIcon::Warning,
            FluentIcon::Error,
            FluentIcon::Success,
            FluentIcon::ChevronLeft,
            FluentIcon::ChevronRight,
            FluentIcon::ChevronDown,
            FluentIcon::Refresh,
            FluentIcon::ZoomIn,
            FluentIcon::Edit,
            FluentIcon::Delete,
        ];
        for icon in all {
            assert!(
                icon.cached_path().is_some(),
                "missing cached SVG path for {icon:?}"
            );
        }
        assert!(FluentIcon::Crosshair.cached_path().is_none());
    }
}
