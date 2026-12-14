//! System and app theme tokens. Read Windows settings at theme-change time,
//! never from a per-control paint callback.
use windows::{
    UI::ViewManagement::{UIColorType, UISettings},
    Win32::{
        Graphics::{Direct2D::Common::D2D1_COLOR_F as Color, Gdi::*},
        System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW},
        },
    },
};
use windows_core::w;

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    /// Independent of monitor DPI. Use 1.0 for reference screenshots.
    pub text_scale: f32,
    pub is_dark: bool,
    pub high_contrast: bool,
    pub window_bg: Color,
    pub card_bg: Color,
    pub card_bg_hover: Color,
    pub card_border: Color,
    pub control_fill: Color,
    pub control_hover: Color,
    pub control_pressed: Color,
    pub control_disabled: Color,
    pub control_recessed: Color,
    pub control_border: Color,
    pub control_elevation_edge: Color,
    pub control_strong_border: Color,
    pub control_alt: Color,
    pub control_alt_hover: Color,
    pub control_alt_pressed: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_disabled: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_pressed: Color,
    pub accent_disabled: Color,
    pub accent_text: Color,
    pub accent_text_pressed: Color,
    pub accent_text_disabled: Color,
    pub slider_track: Color,
    pub thumb_outer: Color,
    pub thumb_border: Color,
    pub subtle_hover: Color,
    pub nav_selected_bg: Color,
    pub focus_outer: Color,
    pub focus_inner: Color,
    pub info: Color,
    pub info_bg: Color,
    pub success: Color,
    pub success_bg: Color,
    pub caution: Color,
    pub caution_bg: Color,
    pub critical: Color,
    pub critical_bg: Color,
}

pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: r as f32 / 255.,
        g: g as f32 / 255.,
        b: b as f32 / 255.,
        a,
    }
}

fn argb(value: u32) -> Color {
    rgba(
        (value >> 16) as u8,
        (value >> 8) as u8,
        value as u8,
        (value >> 24) as f32 / 255.,
    )
}

fn from_colorref(value: u32) -> Color {
    rgba(value as u8, (value >> 8) as u8, (value >> 16) as u8, 1.)
}

fn read_hkcu_dword(subkey: windows_core::PCWSTR, value: windows_core::PCWSTR) -> Option<u32> {
    let mut data = 0u32;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey,
            value,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut data).cast()),
            Some(&mut size),
        )
    }
    .is_ok()
    .then_some(data)
}

pub fn system_apps_light_theme() -> bool {
    read_hkcu_dword(
        w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
        w!("AppsUseLightTheme"),
    )
    .unwrap_or_default()
        != 0
}

pub fn system_taskbar_light_theme() -> bool {
    read_hkcu_dword(
        w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
        w!("SystemUsesLightTheme"),
    )
    .unwrap_or_default()
        != 0
}

pub fn system_high_contrast() -> bool {
    let mut hc = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some((&raw mut hc).cast()),
            Default::default(),
        )
    }
    .is_ok()
        && hc.dwFlags.contains(HCF_HIGHCONTRASTON)
}

fn system_accent(dark: bool) -> Color {
    // AccentFillColorDefaultBrush uses different members of the OS accent ramp.
    let shade = if dark {
        UIColorType::AccentLight2
    } else {
        UIColorType::AccentDark1
    };
    if let Ok(c) = UISettings::new().and_then(|ui| ui.GetColorValue(shade)) {
        return rgba(c.R, c.G, c.B, 1.);
    }
    let Some(abgr) = read_hkcu_dword(w!(r"Software\Microsoft\Windows\DWM"), w!("AccentColor"))
    else {
        return argb(if dark { 0xff60cdff } else { 0xff0067c0 });
    };
    // Older systems may only supply the raw DWM accent.
    let c = from_colorref(abgr);
    let y = 0.299 * c.r + 0.587 * c.g + 0.114 * c.b;
    let adjust = |v: f32| {
        if dark && y < 0.54 {
            v * 0.6 + 0.4
        } else if !dark && y > 0.56 {
            v * 0.72
        } else {
            v
        }
    };
    Color {
        r: adjust(c.r),
        g: adjust(c.g),
        b: adjust(c.b),
        a: 1.,
    }
}

impl ThemePalette {
    /// Build a palette from an already theme-adjusted OS accent. Colors use
    /// the light and dark resource pairs in WinUI's generic.xaml.
    pub fn standard(is_dark: bool, accent: Color) -> Self {
        let pair = |light, dark| argb(if is_dark { dark } else { light });
        let control_hover = pair(0x80f9f9f9, 0x15ffffff);
        let subtle_hover = pair(0x09000000, 0x0fffffff);
        let control_border = pair(0x0f000000, 0x12ffffff);
        let control_strong_border = pair(0x72000000, 0x8bffffff);
        let text_primary = pair(0xe4000000, 0xffffffff);
        Self {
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

    /// A contrast theme is supplied by Windows, including user-defined colors.
    fn contrast(color: impl Fn(SYS_COLOR_INDEX) -> Color) -> Self {
        let bg = color(COLOR_WINDOW);
        let fg = color(COLOR_WINDOWTEXT);
        let face = color(COLOR_BTNFACE);
        let button = color(COLOR_BTNTEXT);
        let gray = color(COLOR_GRAYTEXT);
        let highlight = color(COLOR_HIGHLIGHT);
        let selected = color(COLOR_HIGHLIGHTTEXT);
        Self {
            text_scale: 1.,
            is_dark: bg.r * 0.299 + bg.g * 0.587 + bg.b * 0.114 < 0.5,
            high_contrast: true,
            window_bg: bg,
            card_bg: bg,
            card_bg_hover: bg,
            card_border: fg,
            control_fill: face,
            control_hover: highlight,
            control_pressed: highlight,
            control_disabled: face,
            control_recessed: bg,
            control_border: button,
            control_elevation_edge: button,
            control_strong_border: button,
            control_alt: face,
            control_alt_hover: face,
            control_alt_pressed: face,
            text_primary: fg,
            text_secondary: fg,
            text_muted: fg,
            text_disabled: gray,
            accent: highlight,
            accent_hover: highlight,
            accent_pressed: highlight,
            accent_disabled: face,
            accent_text: selected,
            accent_text_pressed: selected,
            accent_text_disabled: gray,
            slider_track: button,
            thumb_outer: button,
            thumb_border: button,
            subtle_hover: face,
            nav_selected_bg: face,
            focus_outer: fg,
            focus_inner: bg,
            info: fg,
            success: fg,
            caution: fg,
            critical: fg,
            info_bg: bg,
            success_bg: bg,
            caution_bg: bg,
            critical_bg: bg,
        }
    }
}

pub fn current_palette(is_dark: bool) -> ThemePalette {
    let mut palette = if system_high_contrast() {
        ThemePalette::contrast(|index| from_colorref(unsafe { GetSysColor(index) }))
    } else {
        ThemePalette::standard(is_dark, system_accent(is_dark))
    };
    palette.text_scale = UISettings::new()
        .and_then(|s| s.TextScaleFactor())
        .unwrap_or(1.)
        .clamp(1., 2.25) as f32;
    palette
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorref_and_xaml_have_different_channel_order() {
        assert_eq!(from_colorref(0xcc332211), rgba(0x11, 0x22, 0x33, 1.));
        assert_eq!(argb(0x66112233), rgba(0x11, 0x22, 0x33, 0.4));
    }

    #[test]
    fn contrast_uses_the_users_color_pairs() {
        let bg = rgba(5, 7, 21, 1.);
        let fg = rgba(255, 205, 34, 1.);
        let pal = ThemePalette::contrast(|i| match i {
            COLOR_WINDOW | COLOR_HIGHLIGHTTEXT | COLOR_BTNFACE => bg,
            _ => fg,
        });
        assert!(pal.high_contrast && pal.is_dark);
        assert_eq!(pal.window_bg, bg);
        assert_eq!(pal.accent_text, bg);
        assert_eq!(pal.success, fg);
        assert_eq!(pal.focus_outer, fg);
        assert_eq!(pal.focus_inner, bg);
    }
}
