use super::Binding;
use crate::{Element, ToggleLabels, widget};
use std::borrow::Cow;
/// A standalone switch. Its entire slot accepts input when the track fits.
/// The accessible name is not drawn next to the on/off label.
pub fn toggle_switch<'a>() -> ToggleSwitchBuilder<'a, bool> {
    ToggleSwitchBuilder {
        name: "Toggle",
        labels: ToggleLabels {
            on: "On",
            off: "Off",
        },
        checked: false,
    }
}

#[must_use = "attach an action with on_change"]
pub struct ToggleSwitchBuilder<'a, V> {
    name: &'a str,
    labels: ToggleLabels<'static>,
    checked: V,
}

impl<'a, V> ToggleSwitchBuilder<'a, V> {
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = name;
        self
    }

    pub fn labels(mut self, labels: ToggleLabels<'static>) -> Self {
        self.labels = labels;
        self
    }

    /// Supply the current state or a keyed [binding](super::bind).
    pub fn checked<T>(self, checked: T) -> ToggleSwitchBuilder<'a, T> {
        ToggleSwitchBuilder {
            name: self.name,
            labels: self.labels,
            checked,
        }
    }
}

impl<'a> ToggleSwitchBuilder<'a, bool> {
    pub fn on_change<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        widget::switch(action, self.name, self.labels, self.checked)
    }
}

impl<'a, F: FnMut() -> bool + 'static> ToggleSwitchBuilder<'a, Binding<F>> {
    pub fn on_change<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        widget::switch_value::<false, _, _>(
            self.checked.key,
            action,
            self.name,
            self.labels,
            self.checked.read,
        )
    }
}

/// A two-state or tri-state check box. `None` represents a mixed selection.
pub fn checkbox(label: &str) -> CheckboxBuilder<'_, bool> {
    CheckboxBuilder {
        label,
        checked: false,
    }
}

#[must_use = "attach an action with on_change"]
pub struct CheckboxBuilder<'a, V> {
    label: &'a str,
    checked: V,
}

impl<'a, V> CheckboxBuilder<'a, V> {
    /// Accepts either a boolean, `Option<bool>`, or a binding of either type.
    pub fn checked<T>(self, checked: T) -> CheckboxBuilder<'a, T> {
        CheckboxBuilder {
            label: self.label,
            checked,
        }
    }
}

impl<'a, T: Into<Option<bool>>> CheckboxBuilder<'a, T> {
    pub fn on_change<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        widget::checkbox(self.label, action, self.checked)
    }
}

impl<'a, T: Into<Option<bool>>, F: FnMut() -> T + 'static> CheckboxBuilder<'a, Binding<F>> {
    pub fn on_change<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        let mut read = self.checked.read;
        widget::check_state(self.checked.key, action, self.label, move || read().into())
    }
}

/// One option in a mutually exclusive selection. The model owns the selected value.
pub fn radio_button<'a>(label: impl Into<Cow<'a, str>>) -> SelectionBuilder<'a, bool> {
    SelectionBuilder {
        kind: SelectionKind::Radio,
        label: label.into(),
        selected: false,
    }
}

/// A list option whose selected state can be bound independently of its siblings.
pub fn list_row<'a>(label: impl Into<Cow<'a, str>>) -> SelectionBuilder<'a, bool> {
    SelectionBuilder {
        kind: SelectionKind::ListRow,
        label: label.into(),
        selected: false,
    }
}

enum SelectionKind {
    Radio,
    ListRow,
}

#[must_use = "attach an action with on_select"]
pub struct SelectionBuilder<'a, V> {
    kind: SelectionKind,
    label: Cow<'a, str>,
    selected: V,
}
impl<'a, V> SelectionBuilder<'a, V> {
    pub fn selected<T>(self, selected: T) -> SelectionBuilder<'a, T> {
        SelectionBuilder {
            kind: self.kind,
            label: self.label,
            selected,
        }
    }
}
impl<'a> SelectionBuilder<'a, bool> {
    pub fn on_select<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        match self.kind {
            SelectionKind::Radio => widget::radio(&self.label, action, self.selected),
            SelectionKind::ListRow => widget::list_row(self.label, action, self.selected),
        }
    }
}
impl<'a, F: FnMut() -> bool + 'static> SelectionBuilder<'a, Binding<F>> {
    pub fn on_select<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        let Binding { key, read } = self.selected;
        match self.kind {
            SelectionKind::Radio => widget::radio_value(key, &self.label, action, read),
            SelectionKind::ListRow => widget::list_row_value(key, self.label, action, read),
        }
    }
}
