//! Fluent 2 (`DESIGN.md` / `@fluentui/tokens/utils/shadows.ts`) elevation shadow ladder.
//!
//! Flat buttons and resting controls do NOT carry drop shadows; elevation applies only to
//! overlays (tooltips, menus, flyouts, popovers, dialogs).

/// Paired ambient + directional key shadow metrics for elevated overlays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FluentElevation {
    pub ambient_blur: f32,
    pub key_offset_y: f32,
    pub key_blur: f32,
}

/// `shadow2`: `0 0 2px ambient, 0 1px 2px key`.
pub const ELEVATION_2: FluentElevation = FluentElevation {
    ambient_blur: 2.0,
    key_offset_y: 1.0,
    key_blur: 2.0,
};

/// `shadow4`: `0 0 2px ambient, 0 2px 4px key`.
pub const ELEVATION_4: FluentElevation = FluentElevation {
    ambient_blur: 2.0,
    key_offset_y: 2.0,
    key_blur: 4.0,
};

/// `shadow8`: `0 0 2px ambient, 0 4px 8px key`.
pub const ELEVATION_8: FluentElevation = FluentElevation {
    ambient_blur: 2.0,
    key_offset_y: 4.0,
    key_blur: 8.0,
};

/// `shadow16`: `0 0 2px ambient, 0 8px 16px key` (ToolTip, Flyout, NumberBox popup).
pub const ELEVATION_16: FluentElevation = FluentElevation {
    ambient_blur: 2.0,
    key_offset_y: 8.0,
    key_blur: 16.0,
};

/// `shadow28`: `0 0 8px ambient, 0 14px 28px key` (Command bars, larger popovers).
pub const ELEVATION_28: FluentElevation = FluentElevation {
    ambient_blur: 8.0,
    key_offset_y: 14.0,
    key_blur: 28.0,
};

/// `shadow32`: `0 0 8px ambient, 0 16px 32px key` (Fluent 2 web `shadow32`).
pub const ELEVATION_32: FluentElevation = FluentElevation {
    ambient_blur: 8.0,
    key_offset_y: 16.0,
    key_blur: 32.0,
};

/// WinUI 3 native `ThemeShadow` at `32dp` (`Z = 32` -> `offset_y = 0.25 * Z = 8px`,
/// soft `18px` key blur + `4px` ambient halo) for `MenuFlyoutPresenter`, `FlyoutPresenter`,
/// and `TeachingTip`.
pub const THEME_SHADOW_32: FluentElevation = FluentElevation {
    ambient_blur: 4.0,
    key_offset_y: 8.0,
    key_blur: 18.0,
};

/// `shadow64`: `0 0 8px ambient, 0 32px 64px key` (Modal `ContentDialog`).
pub const ELEVATION_64: FluentElevation = FluentElevation {
    ambient_blur: 8.0,
    key_offset_y: 32.0,
    key_blur: 64.0,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elevation_ladder_is_strictly_monotonic() {
        let elevations = [
            ELEVATION_2,
            ELEVATION_4,
            ELEVATION_8,
            ELEVATION_16,
            ELEVATION_28,
            ELEVATION_32,
            ELEVATION_64,
        ];
        assert!(elevations.windows(2).all(|w| w[0].key_blur < w[1].key_blur));
        assert!(
            elevations
                .windows(2)
                .all(|w| w[0].key_offset_y < w[1].key_offset_y)
        );
        assert_eq!(THEME_SHADOW_32.ambient_blur, 4.0);
        assert_eq!(THEME_SHADOW_32.key_offset_y, 8.0);
        assert_eq!(THEME_SHADOW_32.key_blur, 18.0);
    }
}
