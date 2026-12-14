use crate::{Element, ToggleLabels, widget};
use mica_core::reactive::{IntoProp, Prop};
use std::rc::Rc;

/// A standalone switch. Its entire slot accepts input when the track fits.
/// The accessible name is not drawn next to the on/off label.
pub fn toggle_switch() -> ToggleSwitchBuilder {
    ToggleSwitchBuilder {
        name: "Toggle".into_prop(),
        labels: ToggleLabels {
            on: "On",
            off: "Off",
        },
        checked: Prop::value(false),
    }
}

#[must_use = "attach an action with on_change"]
pub struct ToggleSwitchBuilder {
    name: Prop<Rc<str>>,
    labels: ToggleLabels<'static>,
    checked: Prop<bool>,
}

impl ToggleSwitchBuilder {
    pub fn name(mut self, name: impl IntoProp<Rc<str>>) -> Self {
        self.name = name.into_prop();
        self
    }

    pub fn labels(mut self, labels: ToggleLabels<'static>) -> Self {
        self.labels = labels;
        self
    }

    pub fn checked(mut self, checked: impl IntoProp<bool>) -> Self {
        self.checked = checked.into_prop();
        self
    }

    pub fn on_change<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        widget::switch::<false, _, _>(action, self.name, self.labels, self.checked)
    }
}

/// A two-state or tri-state check box. `None` represents a mixed selection.
pub fn checkbox(label: impl IntoProp<Rc<str>>) -> CheckboxBuilder {
    CheckboxBuilder {
        label: label.into_prop(),
        checked: Prop::value(Some(false)),
    }
}

#[must_use = "attach an action with on_change"]
pub struct CheckboxBuilder {
    label: Prop<Rc<str>>,
    checked: Prop<Option<bool>>,
}

impl CheckboxBuilder {
    pub fn checked(mut self, checked: impl IntoProp<Option<bool>>) -> Self {
        self.checked = checked.into_prop();
        self
    }

    pub fn on_change<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        widget::checkbox(self.label, action, self.checked)
    }
}

/// One option in a mutually exclusive selection. The model owns the selected value.
pub fn radio_button(label: impl IntoProp<Rc<str>>) -> SelectionBuilder {
    SelectionBuilder {
        kind: SelectionKind::Radio,
        label: label.into_prop(),
        selected: Prop::value(false),
    }
}

/// A list option whose selected state can be bound independently of its siblings.
pub fn list_row(label: impl IntoProp<Rc<str>>) -> SelectionBuilder {
    SelectionBuilder {
        kind: SelectionKind::ListRow,
        label: label.into_prop(),
        selected: Prop::value(false),
    }
}

enum SelectionKind {
    Radio,
    ListRow,
}

#[must_use = "attach an action with on_select"]
pub struct SelectionBuilder {
    kind: SelectionKind,
    label: Prop<Rc<str>>,
    selected: Prop<bool>,
}
impl SelectionBuilder {
    pub fn selected(mut self, selected: impl IntoProp<bool>) -> Self {
        self.selected = selected.into_prop();
        self
    }

    pub fn on_select<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        match self.kind {
            SelectionKind::Radio => widget::radio(self.label, action, self.selected),
            SelectionKind::ListRow => widget::list_row(self.label, action, self.selected),
        }
    }
}
