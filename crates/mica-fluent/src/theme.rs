//! Fluent Design system colors. High contrast always uses the user's OS colors.
pub use mica_core::theme::*;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F as Color;
pub fn current_palette(dark: bool) -> ThemePalette {
    resolve_palette(dark, standard)
}

/// Build a palette from an already theme-adjusted OS accent. Colors use
/// the light and dark resource pairs in WinUI's generic.xaml.
pub fn standard(is_dark: bool, accent: Color) -> ThemePalette {
    let pair = |light, dark| argb(if is_dark { dark } else { light });
    let control_hover = pair(0x80f9f9f9, 0x15ffffff);
    let subtle_hover = pair(0x09000000, 0x0fffffff);
    let control_border = pair(0x0f000000, 0x12ffffff);
    let control_strong_border = pair(0x72000000, 0x8bffffff);
    let text_primary = pair(0xe4000000, 0xffffffff);
    ThemePalette {
        focus_radius: crate::tokens::CONTROL_RADIUS,
        text_scale: 1.,
        is_dark,
        high_contrast: false,
        window_bg: pair(0xfff3f3f3, 0xff202020),
        card_bg: pair(0xb3ffffff, 0x0dffffff),
        card_bg_hover: control_hover,
        card_border: pair(0x0f000000, 0x19000000),
        control_fill: pair(0xb3ffffff, 0x0fffffff),
        control_hover,
        control_pressed: pair(0x4df9f9f9, 0x08ffffff),
        control_disabled: pair(0x4df9f9f9, 0x0bffffff),
        control_recessed: pair(0x09000000, 0x33000000),
        control_border,
        control_elevation_edge: pair(0x29000000, 0x18ffffff),
        control_strong_border,
        control_alt: pair(0x06000000, 0x19000000),
        control_alt_hover: pair(0x0f000000, 0x0bffffff),
        control_alt_pressed: pair(0x18000000, 0x12ffffff),
        text_primary,
        text_secondary: pair(0x9e000000, 0xc5ffffff),
        text_muted: pair(0x72000000, 0x87ffffff),
        text_disabled: pair(0x5c000000, 0x5dffffff),
        accent,
        accent_hover: Color { a: 0.9, ..accent },
        accent_pressed: Color { a: 0.8, ..accent },
        accent_disabled: pair(0x37000000, 0x28ffffff),
        accent_text: pair(0xffffffff, 0xff000000),
        accent_text_pressed: pair(0xb3ffffff, 0x80000000),
        accent_text_disabled: pair(0xffffffff, 0x87ffffff),
        slider_track: control_strong_border,
        thumb_outer: pair(0xffffffff, 0xff454545),
        thumb_border: control_border,
        subtle_hover,
        nav_selected_bg: subtle_hover,
        focus_outer: text_primary,
        focus_inner: pair(0xb3ffffff, 0xb3000000),
        info: accent,
        info_bg: pair(0x80f6f6f6, 0x08ffffff),
        success: pair(0xff0f7b0f, 0xff6ccb5f),
        success_bg: pair(0xffdff6dd, 0xff393d1b),
        caution: pair(0xff9d5d00, 0xfffce100),
        caution_bg: pair(0xfffff4ce, 0xff433519),
        critical: pair(0xffc42b1c, 0xffff99a4),
        critical_bg: pair(0xfffde7e9, 0xff442726),
    }
}
