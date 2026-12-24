//! App-owned standalone `.svg` icon catalog for CenterDot.

use fluent_ui::IconSource;

/// All standalone `.svg` icons bundled in `assets/icons/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CenterDotIcon {
    Border,
    Bullseye,
    Color,
    Contrast,
    Crosshair,
    Eye,
    Gap,
    Globe,
    Info,
    Keyboard,
    Length,
    LineWeight,
    Monitor,
    MoveHorizontal,
    MoveVertical,
    Power,
    Settings,
    Shapes,
    Star,
    Sync,
    Tee,
    Theme,
}

impl CenterDotIcon {
    /// Returns the embedded standalone `.svg` document for this icon.
    pub const fn svg(self) -> &'static str {
        match self {
            Self::Border => include_str!("../../assets/icons/border.svg"),
            Self::Bullseye => include_str!("../../assets/icons/bullseye.svg"),
            Self::Color => include_str!("../../assets/icons/color.svg"),
            Self::Contrast => include_str!("../../assets/icons/contrast.svg"),
            Self::Crosshair => include_str!("../../assets/icons/crosshair.svg"),
            Self::Eye => include_str!("../../assets/icons/eye.svg"),
            Self::Gap => include_str!("../../assets/icons/gap.svg"),
            Self::Globe => include_str!("../../assets/icons/globe.svg"),
            Self::Info => include_str!("../../assets/icons/info.svg"),
            Self::Keyboard => include_str!("../../assets/icons/keyboard.svg"),
            Self::Length => include_str!("../../assets/icons/length.svg"),
            Self::LineWeight => include_str!("../../assets/icons/line-weight.svg"),
            Self::Monitor => include_str!("../../assets/icons/monitor.svg"),
            Self::MoveHorizontal => include_str!("../../assets/icons/move-horizontal.svg"),
            Self::MoveVertical => include_str!("../../assets/icons/move-vertical.svg"),
            Self::Power => include_str!("../../assets/icons/power.svg"),
            Self::Settings => include_str!("../../assets/icons/settings.svg"),
            Self::Shapes => include_str!("../../assets/icons/shapes.svg"),
            Self::Star => include_str!("../../assets/icons/star.svg"),
            Self::Sync => include_str!("../../assets/icons/sync.svg"),
            Self::Tee => include_str!("../../assets/icons/tee.svg"),
            Self::Theme => include_str!("../../assets/icons/theme.svg"),
        }
    }
}

impl From<CenterDotIcon> for IconSource {
    #[inline]
    fn from(icon: CenterDotIcon) -> Self {
        Self::svg(icon.svg())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_ICONS: [CenterDotIcon; 22] = [
        CenterDotIcon::Border,
        CenterDotIcon::Bullseye,
        CenterDotIcon::Color,
        CenterDotIcon::Contrast,
        CenterDotIcon::Crosshair,
        CenterDotIcon::Eye,
        CenterDotIcon::Gap,
        CenterDotIcon::Globe,
        CenterDotIcon::Info,
        CenterDotIcon::Keyboard,
        CenterDotIcon::Length,
        CenterDotIcon::LineWeight,
        CenterDotIcon::Monitor,
        CenterDotIcon::MoveHorizontal,
        CenterDotIcon::MoveVertical,
        CenterDotIcon::Power,
        CenterDotIcon::Settings,
        CenterDotIcon::Shapes,
        CenterDotIcon::Star,
        CenterDotIcon::Sync,
        CenterDotIcon::Tee,
        CenterDotIcon::Theme,
    ];

    #[test]
    fn all_icons_have_valid_20x20_svgs_and_paint_cleanly() {
        assert_eq!(ALL_ICONS.len(), 22);
        assert!(ALL_ICONS.contains(&CenterDotIcon::Crosshair));
        for icon in ALL_ICONS {
            let svg = icon.svg();
            assert!(!svg.trim().is_empty(), "{icon:?} SVG must be non-empty");
            let source: IconSource = icon.into();
            assert_eq!(
                source.viewbox_size(),
                (20.0, 20.0),
                "{icon:?} must have a (20.0, 20.0) viewBox"
            );
            let _ = fluent_ui::paint_icon(icon, 18.0, Default::default());
        }
    }
}
