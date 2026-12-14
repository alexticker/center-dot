//! Shared WinUI dimensions (DIPs) and interaction timings (seconds).
//! Compare the Microsoft WinUI templates in microsoft-ui-xaml/controls/dev.
//! Card spacing is a local layout choice for the settings pages.

pub const CAPTION: f32 = 12.;
pub const BODY: f32 = 14.;
pub const SUBTITLE: f32 = 20.;
pub const TITLE: f32 = 28.;
pub const CONTROL_RADIUS: f32 = 4.;
pub const CONTROL_HEIGHT: f32 = 32.;
pub const CONTROL_BORDER: f32 = 1.;
pub const CARD_PADDING: f32 = 16.;
/// Left, top, right, bottom.
pub const BUTTON_PADDING: [f32; 4] = [11., 5., 11., 6.];

pub const SCROLL_THUMB_MIN_LENGTH: f32 = mica_core::ScrollBar::MIN_LENGTH;
pub const SCROLL_THUMB_WIDTH: f32 = 8.;

pub const SLIDER_TRACK: f32 = 4.;
pub const SLIDER_TRACK_CONTRAST: f32 = 2.;
pub const SLIDER_THUMB_INSET: f32 = 9.;
pub const SLIDER_THUMB_OUTER: f32 = SLIDER_THUMB_INSET + 2.;
pub const SLIDER_GEOMETRY: mica_core::input::SliderGeometry = mica_core::input::SliderGeometry {
    inset: SLIDER_THUMB_INSET,
    grip_radius: SLIDER_THUMB_OUTER,
};
pub const SLIDER_THUMB_RADIUS: f32 = 10.;
pub const SLIDER_INNER_DIAMETER: f32 = 12.;
pub const SLIDER_NORMAL_SCALE: f32 = 0.86;
pub const SLIDER_HOVER_SCALE: f32 = 1.167;
pub const SLIDER_PRESSED_SCALE: f32 = 0.71;

pub const TOGGLE_WIDTH: f32 = 40.;
pub const TOGGLE_HEIGHT: f32 = 20.;
pub const TOGGLE_KNOB: f32 = 12.;
pub const TOGGLE_KNOB_HOVER: f32 = 14.;
pub const TOGGLE_KNOB_PRESSED: f32 = 17.;
pub const TOGGLE_LABEL_GAP: f32 = 12.;

pub use mica_core::motion::{FAST, FASTER, NORMAL, SLOW};
