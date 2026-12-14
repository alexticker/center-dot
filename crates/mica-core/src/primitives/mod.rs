//! Unstyled controls. Behavior and automation belong to the control. The
//! theme supplies a [Skin] for sizing and painting. Both custom and built-in
//! controls use the same [Retained] projection and property binding path.

mod controls;
pub use controls::*;

use crate::{
    Surface,
    accessibility::Kind,
    element::Rect,
    input::Drag,
    layout::{Constraints, Size},
    rendering::{Interaction, Retained},
};

/// Describe a control without coupling it to a theme or font.
pub trait Control: Clone + PartialEq + 'static {
    type State: 'static;

    fn describe(&self) -> (String, Kind);
    fn interaction(&self) -> Option<Drag> {
        None
    }
    fn project(&self, input: &mut dyn Interaction) -> Self::State;

    fn styled<S: Skin<Self>>(self, skin: S) -> Styled<Self, S> {
        Styled {
            control: self,
            skin,
        }
    }
}

/// Measurement and painting for a particular control. A skin may choose
/// to skip remeasurement when only the color or interaction state changed.
pub trait Skin<C: Control>: Clone + PartialEq + 'static {
    const MIN_SIZE: Size = Size {
        width: 0.,
        height: 0.,
    };
    fn measure(&self, control: &C, limits: Constraints) -> Size;
    fn same_layout(&self, _control: &C, _previous: &Styled<C, Self>, _limits: Constraints) -> bool {
        false
    }
    fn paint(&self, control: &C, state: &C::State, surface: Surface<'_>, area: Rect);
}

/// One complete retained value. Pass it directly to [crate::Element::retained]
/// or return it from a [crate::reactive::Prop::map] for a reactive leaf.
#[derive(Clone, PartialEq)]
pub struct Styled<C, S> {
    pub control: C,
    pub skin: S,
}
impl<C: Control, S: Skin<C>> Retained for Styled<C, S> {
    type Visual = C::State;
    const MIN_SIZE: Size = S::MIN_SIZE;
    fn measure(&self, limits: Constraints) -> Size {
        self.skin.measure(&self.control, limits)
    }
    fn same_layout(&self, previous: &Self, limits: Constraints) -> bool {
        self.skin.same_layout(&self.control, previous, limits)
    }
    fn interaction(&self) -> Option<Drag> {
        self.control.interaction()
    }
    fn describe(&self) -> (String, Kind) {
        self.control.describe()
    }
    fn project(&self, input: &mut dyn Interaction) -> Self::Visual {
        self.control.project(input)
    }
    fn paint(&self, state: &Self::Visual, surface: Surface<'_>, area: Rect) {
        self.skin.paint(&self.control, state, surface, area)
    }
}
