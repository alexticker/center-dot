//! Owned records retained between Element projections.
mod geometry;
pub(crate) mod projection;
#[cfg(test)]
mod tests;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Button,
    DisabledButton,
    CheckBox(Option<bool>),
    Toggle(bool, &'static str, &'static str),
    /// Inclusive minimum, maximum and current value.
    Slider(i32, i32, i32),
    /// A read-only percentage in the range 0–100.
    Progress(i32),
    ProgressRing(i32),
    Text,
}

/// A reference to an existing control and its resolved properties in DIPs.
#[derive(Clone, Debug)]
pub struct Command<A> {
    pub kind: Kind,
    pub area: Rect,
    pub action: Option<A>,
    pub label: String,
    pub accent: bool,
    pub secondary: bool,
    pub size: f32,
    pub description: Option<String>,
}

impl<A> Command<A> {
    pub fn accessible_name(&self) -> String {
        match &self.description {
            Some(name) => format!("{name}: {}", self.label),
            None => self.label.clone(),
        }
    }
}
