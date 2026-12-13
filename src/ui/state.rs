//! Typed UI actions, navigation and transient settings state.
use super::{Field, ToggleSetting, crosshair, display, presets};
use crate::config::{Config, Shape, ThemeMode};
use fluent_ui::{ScrollBar, number::NumberEdit};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Mark,
    Presets,
    Display,
    General,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorTarget {
    Main,
    Outline,
    Center,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Page(Page),
    Show,
    Zoom,
    Background,
    Shape(Shape),
    Color(u32),
    Picker(ColorTarget),
    ToggleT,
    ToggleDot,
    ToggleOutline,
    LinkColor,
    UsePreset(usize),
    SavePreset,
    RenamePreset(usize),
    DeletePreset(usize),
    Slide(Field),
    Number(Field),
    Reset,
    Monitor(i32),
    Center,
    Setting(ToggleSetting),
    CheckUpdate,
    InstallUpdate,
    Theme(ThemeMode),
    English(bool),
    Record,
    ClearKey,
    ResetKey,
    Open,
    Exit,
}
pub type Hit = fluent_ui::Hit<Action>;
pub type Input = fluent_ui::Input<Action, Page>;

impl Action {
    pub fn fixed(self) -> bool {
        matches!(
            self,
            Self::Page(_) | Self::Show | Self::Zoom | Self::Background
        )
    }
}

pub struct View {
    pub scroll: f32,
    pub page: Page,
    pub visible: bool,
    pub zoom: bool,
    pub light: bool,
    pub launch: bool,
    pub recording: bool,
    pub number: Option<(Field, NumberEdit)>,
    pub key_ok: bool,
    pub saved: bool,
    pub update: crate::update::State,
    pub overlay_ok: bool,
}
impl View {
    pub fn scrollbar(&self, c: &Config, height: f32, width: f32) -> ScrollBar {
        let content = match self.page {
            Page::Mark => crosshair::content_height(&c.style, height),
            Page::Presets => presets::content_height(c),
            Page::Display => display::content_height(height, width),
            Page::General => self.general_height(width),
        };
        let clip = self.clip_top(height);
        ScrollBar::new(height - clip, content - clip, self.scroll).below(clip)
    }
    pub fn new(visible: bool) -> Self {
        Self {
            scroll: 0.,
            page: Page::Mark,
            visible,
            zoom: true,
            light: false,
            launch: crate::autostart::is_enabled(),
            recording: false,
            number: None,
            key_ok: true,
            saved: true,
            update: Default::default(),
            overlay_ok: true,
        }
    }
}
