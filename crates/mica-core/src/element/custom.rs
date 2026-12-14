//! Custom controls use the same layout, behavior and semantics as native skins.
use super::{Element, Rect};
use crate::{
    Surface, Ui,
    layout::{Constraints, Size},
    primitives::{ButtonState, SliderState, ToggleState},
    uia::Kind,
};

/// Only the capabilities declared here can register input. Pure paint
/// callbacks have no mutation access to focus, routing or capture.
pub struct Control<'a, 'frame, A, P> {
    ui: &'a mut Ui<'frame, A, P>,
    pub bounds: Rect,
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> Control<'_, '_, A, P> {
    pub fn button(&mut self, action: A, name: &str, kind: Kind) -> ButtonState {
        self.ui
            .input
            .button_base(self.bounds, action, || (name.into(), kind))
    }
    pub fn toggle(&mut self, action: A, name: &str, checked: bool) -> ToggleState {
        self.ui.input.toggle_base(self.bounds, action, checked, || {
            (name.into(), Kind::Toggle(checked))
        })
    }
    pub fn slider(
        &mut self,
        action: A,
        name: &str,
        value: i32,
        range: (i32, i32),
        geometry: crate::input::SliderGeometry,
    ) -> SliderState {
        self.ui
            .input
            .slider_base(self.bounds, action, name, value, range, geometry)
    }
    pub fn passive(&mut self, action: A, name: &str, kind: Kind) {
        self.ui
            .input
            .passive(self.bounds, action, || (name.into(), kind));
    }
    pub fn paint(&self, draw: impl FnOnce(Surface<'_>, Rect)) {
        if self.ui.input.needs_paint(self.bounds) {
            draw(self.ui.surface(), self.bounds)
        }
    }
    pub fn animate(&mut self) {
        self.ui.input.animate_region(self.bounds);
    }
    pub fn focused(&self, id: crate::NodeId) -> bool {
        self.ui.input.focused_node() == Some(id)
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Mount local state and effects for a component with a stable slot.
    /// A new key or state type disposes its scope, including pending tasks.
    /// The returned declaration can borrow the state until it is painted.
    pub fn component<T: 'static>(
        key: impl Into<crate::Key>,
        create: impl FnOnce(&crate::reactive::Scope) -> T + 'a,
        build: impl for<'b> FnOnce(&'b mut T) -> Element<'b, A, P> + 'a,
    ) -> Self
    where
        A: 'static,
        P: 'static,
    {
        let key = key.into();
        Self::widget(move |ui, area| {
            ui.retained(key, create, move |ui, state| build(state).present(ui, area))
        })
    }
    /// Both callbacks see the same state. Measure may run more than once.
    pub fn custom<T: 'a>(
        state: T,
        measure: impl Fn(&T, Constraints) -> Size + 'a,
        show: impl FnOnce(T, &mut Control<'_, '_, A, P>) + 'a,
    ) -> Self {
        Self::with_content(state, measure, move |state, ui, bounds| {
            show(state, &mut Control { ui, bounds })
        })
    }
    /// A container assigns one local rectangle per child. Its coordinates
    /// are translated once by the framework, including nested viewports.
    pub fn custom_panel(
        children: impl IntoIterator<Item = Self>,
        layout: impl for<'b> Fn(Constraints, &[Element<'b, A, P>]) -> (Size, Vec<Rect>) + 'a,
    ) -> Self {
        Self::panel(children.into_iter().collect(), move |limits, items| {
            let (size, slots) = layout(limits, items);
            assert_eq!(
                items.len(),
                slots.len(),
                "custom panel must arrange each child once"
            );
            (limits.constrain(size), slots)
        })
    }
}
impl<'frame, A: Copy + PartialEq, P: Copy + PartialEq> Ui<'frame, A, P> {
    pub fn control(&mut self, bounds: Rect) -> Control<'_, 'frame, A, P> {
        Control { ui: self, bounds }
    }
}
