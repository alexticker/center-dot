//! Official Microsoft WinUI 3 / Fluent Design 2 component library for NSH (`longbridge/nsh`).
//!
//! Architecture:
//! - [`theme`]: Verbatim WinUI 3 Light & Dark `AdaptiveColor` tokens, reactive Windows system
//!   accent color support, Segoe UI Variable Type Ramp, and control geometry constants.
//! - [`motion`]: Official Fluent Motion curves (`ControlFastOutSlowIn`, springs, entrance reveals).
//! - [`icons`]: Official Microsoft Fluent UI System Icons (`20px Regular`) rendered natively via Direct2D.
//! - [`controls`]: Pure typed Rust `Styled` WinUI 3 controls — zero Tailwind class strings.

pub mod controls;
pub mod icons;
pub mod motion;
pub mod theme;

pub use controls::{
    ButtonVariant, ColorPickerLabels, ComboBoxOption, InfoSeverity, MenuFlyoutEntry, NavItemSpec,
    accent_button, color_picker_dialog, combo_box, combo_box_sized, content_dialog,
    content_dialog_host, content_surface, destructive_button, divider, fluent_button,
    fluent_button_stretch, fluent_number_box, fluent_slider, fluent_text_box, info_bar, keycap,
    menu_flyout, menu_flyout_height, navigation_pane, page_container, section_header, segmented,
    segmented_compact, settings_card, settings_card_standalone, settings_card_with_body,
    settings_group, settings_stack, settings_sub_row, shortcut_keys, subtle_button, title_bar,
    toggle_switch,
};
pub use icons::{FluentIcon, icon, icon_colored, icon_sized};
pub use theme::{FLUENT_THEME_JSON, FluentColors, FluentPalette};
