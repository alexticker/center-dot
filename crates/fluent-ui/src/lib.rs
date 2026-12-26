//! Native Windows 11 Fluent Design 2 / WinUI 3 component library for Rust on NSH.
//!
//! Architecture:
//! - [`tokens`]: Fluent 2 & WinUI 3 design tokens (live Windows `AccentPalette`, semantic Light/Dark
//!   colors, Segoe UI Variable type ramp, shape/stroke/control geometry, spacing, elevation, motion,
//!   and [`FLUENT_THEME_JSON`]).
//! - [`primitives`]: Shared Direct2D chrome (`InnerBorderEdge`, elevation border brushes, focus ring)
//!   and cached `SegoeIcons.ttf` vector glyphs + animated chevron morph.
//! - [`icons`]: Decoupled, zero-dependency, cached standalone `.svg` & path [`IconSource`]
//!   renderer matching WinUI 3's `IconSource` / `PathIcon` design.
//! - [`components`]: Production typed-Rust WinUI 3 controls shared identically across Luma and CenterDot.

pub mod components;
pub mod icons;
pub mod primitives;
pub mod tokens;

pub use components::{
    BadgeKind, BadgeSeverity, BreadcrumbItem, ButtonVariant, CalendarDate, CardVariant, CheckState,
    ClockFormat, ClockTime, ColorPickerLabels, ComboBoxOption, CommandBarItem,
    CommandBarLabelPosition, FlyoutPlacement, InfoSeverity, ListViewItemSpec, MenuFlyoutEntry,
    NavItemSpec, PasswordRevealMode, PresenceStatus, ProgressState, RadioOption, ScrollDirection,
    SelectorBarItemSpec, SubmitHandler, TabItemSpec, TeachingTipSpec, TreeNode, accent_button,
    auto_suggest_box, badge_dot, badge_dot_sized, badge_dot_small, badge_icon, badge_icon_preset,
    badge_value, breadcrumb_bar, breadcrumb_bar_sized, calendar_date_picker, checkbox,
    checkbox_disabled, checkbox_tri_state, color_picker_dialog, combo_box, combo_box_sized,
    command_bar, content_dialog, content_dialog_host, content_surface, destructive_button, divider,
    drop_down_button, expander, expander_with_header, fluent_button, fluent_button_stretch,
    fluent_card, fluent_card_with_header, fluent_icon_button, fluent_number_box,
    fluent_scroll_view, fluent_slider, fluent_text_box, fluent_toggle_button, fluent_tooltip,
    flyout_surface, flyout_trigger, hyperlink_button, hyperlink_button_disabled, info_badge,
    info_bar, interactive_card, keycap, list_view, list_view_multi, menu_flyout_panel,
    menu_flyout_trigger, navigation_pane, page_container, password_box, person_picture,
    person_picture_with_initials, pips_pager, progress_bar, progress_bar_indeterminate,
    progress_ring, progress_ring_indeterminate, radio_button, radio_button_disabled, radio_group,
    rating_control, rating_control_readonly, section_header, segmented, segmented_compact,
    segmented_reactive, selector_bar, settings_card, settings_card_standalone,
    settings_card_with_body, settings_expander, settings_expander_row, settings_group,
    settings_stack, settings_sub_row, shortcut_keys, split_button, subtle_button, tab_view,
    teaching_tip, teaching_tip_card, time_picker, title_bar, title_bar_with_icon, toggle_switch,
    tree_view, tree_view_multi,
};
pub use icons::{IconSource, icon, icon_colored, icon_sized, paint_icon};
pub use tokens::{FLUENT_THEME_JSON, FluentColors, FluentPalette};
