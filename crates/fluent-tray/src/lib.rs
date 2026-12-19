//! Native Windows 11 system tray icon (`Shell_NotifyIconW`) paired with a lightweight,
//! zero-GPU-VRAM WinUI 3 Acrylic `MenuFlyout` (`ContextMenu`).
//!
//! - Locale-agnostic: measures item labels and shortcuts via DirectWrite (`w!("")`), automatically
//!   sizing cleanly for any script or language.
//! - Non-activating (`WS_EX_NOACTIVATE` + `SW_SHOWNOACTIVATE`): preserves Windows 11's tray
//!   overflow flyout (`TopLevelWindowForOverflowXamlIsland`) while open, with transient dismiss
//!   hooks uninstalled immediately on hide.

mod hooks;
pub mod menu;
pub mod tray;

pub use menu::ContextMenu;
pub use tray::{Tray, TrayReceiver};

/// Theme preference for the WinUI 3 Acrylic `ContextMenu`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// Embedded Win32 icon resource selector for the system tray icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayIcon {
    /// Single icon resource ID regardless of taskbar theme.
    Resource(u16),
    /// Automatically picks `light` on a light Windows taskbar and `dark` on a dark taskbar.
    AdaptiveResource { light: u16, dark: u16 },
}

impl Default for TrayIcon {
    fn default() -> Self {
        Self::Resource(1)
    }
}

/// A single entry in a WinUI 3 Acrylic `ContextMenu`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Action {
        id: String,
        label: String,
        icon: Option<String>,
        shortcut: Option<String>,
        enabled: bool,
    },
    Separator,
}

impl MenuItem {
    pub fn action(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::Action {
            id: id.into(),
            label: label.into(),
            icon: None,
            shortcut: None,
            enabled: true,
        }
    }

    pub fn separator() -> Self {
        Self::Separator
    }

    /// Sets an optional `Segoe Fluent Icons` glyph (for example `"\u{E713}"`).
    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        if let Self::Action { icon, .. } = &mut self {
            *icon = Some(glyph.into());
        }
        self
    }

    /// Sets an optional trailing keyboard shortcut hint (for example `"Ctrl+Alt+F8"`).
    pub fn shortcut(mut self, text: impl Into<String>) -> Self {
        if let Self::Action { shortcut, .. } = &mut self {
            *shortcut = Some(text.into());
        }
        self
    }

    pub fn enabled(mut self, value: bool) -> Self {
        if let Self::Action { enabled, .. } = &mut self {
            *enabled = value;
        }
        self
    }
}

/// Complete tray state synchronized with [`Tray::start`] and [`Tray::sync`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrayConfig {
    pub tooltip: String,
    pub icon: TrayIcon,
    pub theme: Theme,
    pub items: Vec<MenuItem>,
}

/// Events emitted by a running [`Tray`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    /// Primary click (`NIN_SELECT` / `NIN_KEYSELECT`) on the tray icon.
    Click,
    /// User activated the [`MenuItem::Action`] with the given `id`.
    MenuAction(String),
}
