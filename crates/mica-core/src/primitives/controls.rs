use super::Control;
use crate::{
    accessibility::Kind,
    input::{ButtonState, Drag, SliderGeometry, SliderState, ToggleState},
    rendering::Interaction,
};
use std::rc::Rc;

#[derive(Clone, PartialEq)]
pub struct Button {
    pub label: Rc<str>,
    pub name: Option<Rc<str>>,
    pub enabled: bool,
}

impl Control for Button {
    type State = ButtonState;
    fn describe(&self) -> (String, Kind) {
        let name = self.name.as_ref().unwrap_or(&self.label);
        (
            name.to_string(),
            if self.enabled {
                Kind::Button
            } else {
                Kind::DisabledButton
            },
        )
    }
    fn interaction(&self) -> Option<Drag> {
        self.enabled.then_some(Drag::Click)
    }
    fn project(&self, state: &mut dyn Interaction) -> ButtonState {
        state.button()
    }
}

#[derive(Clone, PartialEq)]
pub struct Link(pub Rc<str>);

impl Control for Link {
    type State = ButtonState;
    fn describe(&self) -> (String, Kind) {
        (self.0.to_string(), Kind::Link)
    }
    fn interaction(&self) -> Option<Drag> {
        Some(Drag::Click)
    }
    fn project(&self, state: &mut dyn Interaction) -> ButtonState {
        state.button()
    }
}

#[derive(Clone, PartialEq)]
pub struct ListRow {
    pub name: Rc<str>,
    pub selected: bool,
}
impl Control for ListRow {
    type State = ButtonState;
    fn describe(&self) -> (String, Kind) {
        (self.name.to_string(), Kind::ListItem(self.selected))
    }
    fn interaction(&self) -> Option<Drag> {
        Some(Drag::Click)
    }
    fn project(&self, state: &mut dyn Interaction) -> ButtonState {
        state.button()
    }
}

/// A switch or check box. A mixed state uses the active animation track.
#[derive(Clone, PartialEq)]
pub struct Toggle {
    pub name: Rc<str>,
    pub checked: Option<bool>,
}
impl Control for Toggle {
    type State = ToggleState;
    fn describe(&self) -> (String, Kind) {
        (
            self.name.to_string(),
            self.checked.map_or(Kind::Mixed, Kind::Toggle),
        )
    }
    fn interaction(&self) -> Option<Drag> {
        Some(Drag::Click)
    }
    fn project(&self, state: &mut dyn Interaction) -> ToggleState {
        state.toggle(self.checked.unwrap_or(true))
    }
}

/// A mutually exclusive option. The parent owns the selection.
#[derive(Clone, PartialEq)]
pub struct Radio {
    pub name: Rc<str>,
    pub selected: bool,
}
impl Control for Radio {
    type State = ToggleState;
    fn describe(&self) -> (String, Kind) {
        (self.name.to_string(), Kind::Choice(self.selected))
    }
    fn interaction(&self) -> Option<Drag> {
        Some(Drag::Click)
    }
    fn project(&self, state: &mut dyn Interaction) -> ToggleState {
        state.toggle(self.selected)
    }
}

/// Keep the hit target, thumb position and accessibility range in sync.
#[derive(Clone, PartialEq)]
pub struct Slider {
    pub name: Rc<str>,
    range: (i32, i32),
    value: i32,
    pub geometry: SliderGeometry,
}
impl Slider {
    pub fn new(
        name: impl Into<Rc<str>>,
        (min, max): (i32, i32),
        value: i32,
        geometry: SliderGeometry,
    ) -> Self {
        let max = max.max(min);
        Self {
            name: name.into(),
            range: (min, max),
            value: value.clamp(min, max),
            geometry,
        }
    }
    pub fn range(&self) -> (i32, i32) {
        self.range
    }
    pub fn value(&self) -> i32 {
        self.value
    }
}
impl Control for Slider {
    type State = SliderState;
    fn describe(&self) -> (String, Kind) {
        (
            self.name.to_string(),
            Kind::Slider(self.range.0, self.range.1, self.value),
        )
    }
    fn interaction(&self) -> Option<Drag> {
        Some(Drag::Slider(
            self.range.0,
            self.range.1,
            self.value,
            self.geometry,
        ))
    }
    fn project(&self, state: &mut dyn Interaction) -> SliderState {
        state.slider(self.value, self.range)
    }
}

#[derive(Clone, PartialEq)]
pub struct Label(pub Rc<str>);
impl Control for Label {
    type State = ();
    fn describe(&self) -> (String, Kind) {
        (self.0.to_string(), Kind::Label)
    }
    fn project(&self, _: &mut dyn Interaction) {}
}

#[derive(Clone, PartialEq)]
pub struct Progress {
    pub name: Rc<str>,
    percent: u8,
}
impl Progress {
    pub fn new(name: impl Into<Rc<str>>, percent: i32) -> Self {
        Self {
            name: name.into(),
            percent: percent.clamp(0, 100) as u8,
        }
    }
    pub fn percent(&self) -> u8 {
        self.percent
    }
}
impl Control for Progress {
    type State = ();
    fn describe(&self) -> (String, Kind) {
        (
            self.name.to_string(),
            Kind::Progress(0, 100, self.percent.into()),
        )
    }
    fn project(&self, _: &mut dyn Interaction) {}
}
