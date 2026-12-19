//! Compile-time checked, extensible multi-language internationalization (`i18n`).
//!
//! Adding a new language only requires:
//! 1. Adding a variant to [`Locale`] (and listing it in [`Locale::ALL`]).
//! 2. Adding a `src/i18n/<locale>.rs` module defining `pub const STRINGS: Strings`.
//!
//! The compiler guarantees every UI string key is translated, and the Settings language selector
//! picks up the new language automatically.

mod en_us;
mod zh_cn;

use serde::{Deserialize, Serialize};

/// Supported application UI locales (serialized as standard BCP-47 tags).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Locale {
    #[default]
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en-US")]
    EnUs,
}

impl Locale {
    /// Ordered list of all available locales shown in the Settings language picker.
    pub const ALL: &'static [Self] = &[Self::ZhCn, Self::EnUs];

    /// BCP-47 locale tag (e.g. `"zh-CN"`, `"en-US"`).
    pub const fn code(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::EnUs => "en-US",
        }
    }

    /// Endonym shown in the language picker so any user can recognize their own language.
    pub const fn native_name(self) -> &'static str {
        match self {
            Self::ZhCn => "简体中文",
            Self::EnUs => "English",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|l| l.code() == code)
    }
}

/// Returns the static translation table for `locale`.
pub const fn strings(locale: Locale) -> &'static Strings {
    match locale {
        Locale::ZhCn => &zh_cn::STRINGS,
        Locale::EnUs => &en_us::STRINGS,
    }
}

/// Complete, compile-time verified UI string table for a single locale.
#[derive(Clone, Copy, Debug)]
pub struct Strings {
    // Common
    pub on: &'static str,
    pub off: &'static str,
    pub apply: &'static str,
    pub save: &'static str,
    pub cancel: &'static str,
    pub clear: &'static str,
    pub reset: &'static str,
    pub delete: &'static str,
    pub rename: &'static str,
    pub custom: &'static str,

    // Navigation & pages
    pub nav_crosshair: &'static str,
    pub nav_presets: &'static str,
    pub nav_display: &'static str,
    pub nav_general: &'static str,

    // Sidebar footer status
    pub status_save_failed: &'static str,
    pub status_display_error: &'static str,
    pub status_key_unavailable: &'static str,
    pub status_visible: &'static str,
    pub status_hidden: &'static str,
    pub header_showing: &'static str,
    pub header_hidden: &'static str,

    // System tray & menu
    pub tray_tip_visible: &'static str,
    pub tray_tip_hidden: &'static str,
    pub tray_hide_crosshair: &'static str,
    pub tray_show_crosshair: &'static str,
    pub tray_open_settings: &'static str,
    pub tray_quit: &'static str,

    // Shapes & preview stage
    pub shape_dot: &'static str,
    pub shape_ring: &'static str,
    pub shape_cross: &'static str,
    pub shape_bullseye: &'static str,
    pub stage_dark: &'static str,
    pub stage_light: &'static str,
    pub stage_grid: &'static str,

    // Numeric fields
    pub field_arm: &'static str,
    pub field_thickness: &'static str,
    pub field_gap: &'static str,
    pub field_diameter: &'static str,
    pub field_size: &'static str,
    pub field_opacity: &'static str,
    pub field_outline: &'static str,
    pub field_x: &'static str,
    pub field_y: &'static str,

    // Crosshair page
    pub section_appearance: &'static str,
    pub section_cross_geometry: &'static str,
    pub section_center_dot: &'static str,
    pub section_outline: &'static str,
    pub label_style: &'static str,
    pub label_main_color: &'static str,
    pub label_t_shape: &'static str,
    pub desc_t_shape: &'static str,
    pub label_center_dot: &'static str,
    pub desc_center_dot: &'static str,
    pub label_match_main_color: &'static str,
    pub label_center_dot_color: &'static str,
    pub label_outline: &'static str,
    pub desc_outline: &'static str,
    pub label_outline_color: &'static str,
    pub action_reset_style: &'static str,
    pub action_save_preset: &'static str,

    // Built-in presets & presets page
    pub builtin_classic: &'static str,
    pub builtin_compact_dot: &'static str,
    pub builtin_t_shape: &'static str,
    pub builtin_short_arms: &'static str,
    pub section_my_presets: &'static str,
    pub section_builtin_presets: &'static str,
    pub action_save_current: &'static str,
    pub badge_in_use: &'static str,
    pub summary_gap: &'static str,
    pub summary_no_outline: &'static str,
    pub dialog_rename_preset: &'static str,
    pub dialog_save_current: &'static str,
    pub placeholder_preset_name: &'static str,
    pub error_unique_preset_name: &'static str,
    pub dialog_delete_preset: &'static str,
    pub confirm_delete_prefix: &'static str,
    pub confirm_delete_suffix: &'static str,

    // Display page
    pub section_display: &'static str,
    pub section_pixel_offset: &'static str,
    pub label_target_display: &'static str,
    pub desc_target_display: &'static str,
    pub monitor_primary: &'static str,
    pub monitor_secondary: &'static str,
    pub preview_centered_hint: &'static str,
    pub preview_offset_prefix: &'static str,
    pub action_recenter: &'static str,
    pub warning_off_screen: &'static str,

    // General page
    pub section_theme_and_language: &'static str,
    pub label_app_theme: &'static str,
    pub desc_app_theme: &'static str,
    pub theme_light: &'static str,
    pub theme_dark: &'static str,
    pub theme_system: &'static str,
    pub label_language: &'static str,
    pub section_startup: &'static str,
    pub label_launch_at_signin: &'static str,
    pub label_show_on_startup: &'static str,
    pub section_shortcut: &'static str,
    pub label_toggle_overlay: &'static str,
    pub shortcut_press_keys_a11y: &'static str,
    pub shortcut_press_keys: &'static str,
    pub shortcut_set: &'static str,
    pub warning_shortcut_unavailable: &'static str,
    pub section_updates: &'static str,
    pub label_check_at_launch: &'static str,
    pub desc_check_at_launch: &'static str,
    pub update_idle: &'static str,
    pub update_unpublished: &'static str,
    pub update_checking: &'static str,
    pub update_current: &'static str,
    pub update_available_prefix: &'static str,
    pub update_downloading_prefix: &'static str,
    pub update_err_network: &'static str,
    pub update_err_rate_limit: &'static str,
    pub update_err_missing: &'static str,
    pub update_err_invalid: &'static str,
    pub update_err_checksum: &'static str,
    pub update_err_install: &'static str,
    pub action_update_and_restart: &'static str,
    pub action_please_wait: &'static str,
    pub action_check_updates: &'static str,
    pub action_quit_app: &'static str,

    // Color picker dialog
    pub dialog_choose_main_color: &'static str,
    pub dialog_choose_outline_color: &'static str,
    pub dialog_choose_center_color: &'static str,
    pub color_representation: &'static str,
    pub color_more_channels: &'static str,
    pub color_red: &'static str,
    pub color_green: &'static str,
    pub color_blue: &'static str,
    pub color_hue: &'static str,
    pub color_saturation: &'static str,
    pub color_value: &'static str,
}

impl Strings {
    pub fn on_off(&self, enabled: bool) -> &'static str {
        if enabled { self.on } else { self.off }
    }

    pub fn format_delete_preset(&self, name: &str) -> String {
        format!(
            "{}{name}{}",
            self.confirm_delete_prefix, self.confirm_delete_suffix
        )
    }

    pub fn format_offset(&self, fx: &str, fy: &str) -> String {
        format!("{}  X {fx}, Y {fy} px", self.preview_offset_prefix)
    }

    pub fn format_monitor(&self, primary: bool, index: usize, width: i32, height: i32) -> String {
        let kind = if primary {
            self.monitor_primary
        } else {
            self.monitor_secondary
        };
        format!("{kind} {}  ·  {width} × {height}", index + 1)
    }

    pub fn format_update_available(&self, tag: &str) -> String {
        format!("{} {tag}", self.update_available_prefix)
    }

    pub fn format_downloading(&self, percent: u8) -> String {
        format!("{} {percent}%", self.update_downloading_prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_codes_roundtrip_and_all_tables_load() {
        for &loc in Locale::ALL {
            assert_eq!(Locale::from_code(loc.code()), Some(loc));
            assert!(!loc.native_name().is_empty());
            let s = strings(loc);
            assert!(!s.nav_crosshair.is_empty());
            assert!(!s.tray_quit.is_empty());
        }
        assert_eq!(Locale::from_code("unknown"), None);
    }
}
