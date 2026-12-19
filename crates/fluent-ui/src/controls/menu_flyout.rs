//! Official Microsoft WinUI 3 `MenuFlyout` (`MenuFlyout_themeresources.xaml`) built purely on
//! typed NSH styles and Fluent Motion.
//!
//! Pixel-aligned with `MenuFlyout_themeresources.xaml` and Windows 11 native Acrylic menus:
//! - Presenter surface: translucent WinUI 3 Acrylic luminosity tint over the host window's
//!   `Backdrop::Popover` (`DWMSBT_TRANSIENTWINDOW`) with native Windows 11 DWM `8px` rounded
//!   corners and drop shadow (zero double-border artifact).
//! - Padding: `4px` outer vertical padding (`py(4)`), `4px` item horizontal margin (`mx(4)`),
//!   `2px` inter-item gap.
//! - Item (`MenuFlyoutItem`): `32px` height (`MenuFlyoutThemeMinHeight`), `11px` horizontal
//!   padding (`MenuFlyoutItemThemePadding`), `4px` corner radius (`ControlCornerRadius`),
//!   `16px` Fluent icon, `14px` primary label, optional right-aligned `12px` accelerator text.
//! - Separator (`MenuFlyoutSeparator`): `1px` `DividerStrokeColorDefault`, `4px` vertical margin.

use crate::{
    icons::{FluentIcon, icon_sized},
    motion::{DURATION_FASTER_MS, FAST_OUT_SLOW_IN, flyout_entrance},
    theme::{
        FluentColors,
        geometry::{CONTROL_CORNER_RADIUS, TYPE_BODY, TYPE_CAPTION},
    },
};
use nsh_base::button;
use nsh_core::{
    AccessibilityRole,
    color::rgba,
    element::{AdaptiveColor, FontWeight},
    geometry::px,
    prelude::*,
};

/// Height of a single `MenuFlyoutItem` (`MenuFlyoutThemeMinHeight`).
pub const MENU_FLYOUT_ITEM_HEIGHT: f32 = 32.0;
/// Vertical gap between items (`MenuFlyoutItemMargin` top + bottom = 4px).
const MENU_FLYOUT_ITEM_MARGIN_Y: f32 = 2.0;
/// Vertical margin around a `MenuFlyoutSeparator`.
const MENU_FLYOUT_SEPARATOR_MARGIN_Y: f32 = 4.0;
/// Outer top/bottom padding inside the `MenuFlyoutPresenter`.
const MENU_FLYOUT_PAD_Y: f32 = 4.0;

/// Luminous Acrylic tint matching WinUI 3 `AcrylicBackgroundFillColorDefaultBrush` so the popup
/// stays bright, frosted, and legible over any light or dark desktop wallpaper.
fn flyout_surface_tint() -> AdaptiveColor {
    AdaptiveColor::new(rgba(0xFCFCFCC8), rgba(0x2C2C2CD8))
}

pub enum MenuFlyoutEntry {
    Action {
        icon: FluentIcon,
        label: SharedString,
        shortcut: Option<SharedString>,
        on_select: Box<dyn Fn()>,
    },
    Separator,
}

impl MenuFlyoutEntry {
    pub fn action(
        icon: FluentIcon,
        label: impl Into<SharedString>,
        shortcut: Option<SharedString>,
        on_select: impl Fn() + 'static,
    ) -> Self {
        Self::Action {
            icon,
            label: label.into(),
            shortcut,
            on_select: Box::new(on_select),
        }
    }

    pub const fn separator() -> Self {
        Self::Separator
    }
}

/// Computes the exact logical height of a `MenuFlyout` presenter for `actions` items and
/// `separators` dividers so top-level `WindowKind::Popup` hosts size with zero slack or clipping.
pub fn menu_flyout_height(actions: usize, separators: usize) -> f32 {
    let items_h = actions as f32 * (MENU_FLYOUT_ITEM_HEIGHT + MENU_FLYOUT_ITEM_MARGIN_Y * 2.0);
    let seps_h = separators as f32 * (1.0 + MENU_FLYOUT_SEPARATOR_MARGIN_Y * 2.0);
    MENU_FLYOUT_PAD_Y * 2.0 + items_h + seps_h
}

/// Official WinUI 3 `MenuFlyoutPresenter` container designed for a `Backdrop::Popover` Acrylic
/// `WindowKind::Popup` host.
pub fn menu_flyout(entries: Vec<MenuFlyoutEntry>) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let enter = motion().entering(flyout_entrance());

    let mut list = view()
        .role(AccessibilityRole::Menu)
        .w_full()
        .h_full()
        .flex_col()
        .justify_center()
        .py(px(MENU_FLYOUT_PAD_Y))
        .bg(flyout_surface_tint())
        .bind_motion(&enter);

    for entry in entries {
        match entry {
            MenuFlyoutEntry::Separator => {
                list = list.child(
                    view()
                        .h(px(1.0))
                        .w_full()
                        .my(px(MENU_FLYOUT_SEPARATOR_MARGIN_Y))
                        .bg(FluentColors::divider_stroke()),
                );
            }
            MenuFlyoutEntry::Action {
                icon,
                label,
                shortcut,
                on_select,
            } => {
                let mut row = button()
                    .group()
                    .role(AccessibilityRole::Menuitem)
                    .h(px(MENU_FLYOUT_ITEM_HEIGHT))
                    .mx(px(4.0))
                    .my(px(MENU_FLYOUT_ITEM_MARGIN_Y))
                    .px(px(11.0))
                    .rounded(px(CONTROL_CORNER_RADIUS))
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(16.0))
                    .bg(AdaptiveColor::TRANSPARENT)
                    .transition_colors()
                    .duration(DURATION_FASTER_MS)
                    .ease_bezier(x1, y1, x2, y2)
                    .hover(|s| s.bg(FluentColors::subtle_secondary()))
                    .active(|s| s.bg(FluentColors::subtle_tertiary()))
                    .focus_visible(|s| {
                        s.ring(px(2.0))
                            .ring_color(FluentColors::focus_stroke_outer())
                            .ring_offset(px(1.0))
                            .ring_offset_color(FluentColors::focus_stroke_inner())
                    })
                    .on_press(move |_: &()| on_select())
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(12.0))
                            .child(icon_sized(icon, 16.0, FluentColors::text_primary()))
                            .child(
                                text(label)
                                    .text_size(px(TYPE_BODY))
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(FluentColors::text_primary())
                                    .group_active(|s| s.text_color(FluentColors::text_secondary())),
                            ),
                    );

                if let Some(accel) = shortcut {
                    row = row.child(
                        text(accel)
                            .text_size(px(TYPE_CAPTION))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(FluentColors::text_secondary()),
                    );
                }

                list = list.child(row);
            }
        }
    }

    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_menu_height_matches_item_and_separator_metrics() {
        // 3 actions * 36 + 1 separator * 9 + 8 outer padding = 125.0
        assert!((menu_flyout_height(3, 1) - 125.0).abs() < 0.01);
    }
}
