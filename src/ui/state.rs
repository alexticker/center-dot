//! Typed UI actions, navigation and transient settings state.
use super::{Field, ToggleSetting};
use crate::config::{Shape, ThemeMode};
use mica_fluent::number::NumberEdit;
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
pub type Hit = mica_fluent::Hit<Action>;
pub type Input = mica_fluent::Input<Action, Page>;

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
