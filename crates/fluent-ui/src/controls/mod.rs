//! Official Microsoft WinUI 3 controls built purely on NSH typed styles and Fluent Motion.

pub mod button;
pub mod color_picker;
pub mod combo_box;
pub mod content_dialog;
pub mod info_bar;
pub mod keycap;
pub mod menu_flyout;
pub mod navigation_view;
pub mod segmented;
pub mod settings_card;
pub mod slider;
pub mod text_box;
pub mod toggle_switch;

pub use button::{
    ButtonVariant, accent_button, destructive_button, fluent_button, fluent_button_stretch,
    subtle_button,
};
pub use color_picker::{ColorPickerLabels, color_picker_dialog};
pub use combo_box::{ComboBoxOption, combo_box, combo_box_sized};
pub use content_dialog::{content_dialog, content_dialog_host};
pub use info_bar::{InfoSeverity, info_bar};
pub use keycap::{keycap, shortcut_keys};
pub use menu_flyout::{MenuFlyoutEntry, menu_flyout, menu_flyout_height};
pub use navigation_view::{
    NavItemSpec, content_surface, navigation_pane, page_container, title_bar,
};
pub use segmented::{segmented, segmented_compact};
pub use settings_card::{
    divider, section_header, settings_card, settings_card_standalone, settings_card_with_body,
    settings_group, settings_stack, settings_sub_row,
};
pub use slider::{fluent_number_box, fluent_slider};
pub use text_box::fluent_text_box;
pub use toggle_switch::toggle_switch;
