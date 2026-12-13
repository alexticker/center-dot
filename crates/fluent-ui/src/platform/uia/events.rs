//! Raise UIA notifications after releasing the snapshot lock. An event
//! listener can synchronously query the provider again during delivery.
use super::{Kind, Node, Snapshot, Tree};
use windows::Win32::{System::Variant::VARIANT, UI::Accessibility::*};

pub(super) struct Changes {
    pub(super) structure: bool,
    pub(super) focus: Option<i32>,
    pub(super) properties: Vec<(Node, Node)>,
}

impl Snapshot {
    // Look up each old runtime ID once. Carry only changed properties over
    // the lock boundary, never a provider or a reference to the live tree.
    pub(super) fn changes(&mut self) -> Option<Changes> {
        let old = self.previous.take()?;
        let structure = !old
            .iter()
            .map(|n| (n.id, n.parent))
            .eq(self.nodes.iter().map(|n| (n.id, n.parent)));
        let old_focus = old.iter().find(|n| n.focus).map(|n| n.id);
        let focus = self
            .nodes
            .iter()
            .find(|n| n.focus)
            .map(|n| n.id)
            .filter(|&id| Some(id) != old_focus);
        let properties = old
            .into_iter()
            .filter_map(|previous| {
                let current = &self.nodes[self.index(previous.id)?];
                (!previous.same_properties(current)).then(|| (previous, current.clone()))
            })
            .collect();
        Some(Changes {
            structure,
            focus,
            properties,
        })
    }
}

impl Tree {
    pub(super) fn events(&self) {
        if !unsafe { UiaClientsAreListening().as_bool() } {
            self.data.lock().unwrap().previous = None;
            return;
        }
        let Some(changes) = self.data.lock().unwrap().changes() else {
            return;
        };
        if changes.structure {
            let p: IRawElementProviderSimple = self.root().into();
            unsafe {
                let _ = UiaRaiseStructureChangedEvent(
                    &p,
                    StructureChangeType_ChildrenInvalidated,
                    std::ptr::null_mut(),
                    0,
                );
            }
        }
        if let Some(id) = changes.focus {
            let p: IRawElementProviderSimple = self.child(id).into();
            unsafe {
                let _ = UiaRaiseAutomationEvent(&p, UIA_AutomationFocusChangedEventId);
            }
        }
        for (o, n) in changes.properties {
            let p: IRawElementProviderSimple = self.child(n.id).into();
            let changed = |id, from: VARIANT, to: VARIANT| unsafe {
                let _ = UiaRaiseAutomationPropertyChangedEvent(&p, id, &from, &to);
            };
            if o.help != n.help {
                changed(
                    UIA_HelpTextPropertyId,
                    o.help.as_str().into(),
                    n.help.as_str().into(),
                );
            }
            if o.name != n.name {
                changed(
                    UIA_NamePropertyId,
                    o.name.as_str().into(),
                    n.name.as_str().into(),
                );
            }
            if o.focus != n.focus {
                changed(
                    UIA_HasKeyboardFocusPropertyId,
                    o.focus.into(),
                    n.focus.into(),
                );
            }
            if o.focusable != n.focusable {
                changed(
                    UIA_IsKeyboardFocusablePropertyId,
                    o.focusable.into(),
                    n.focusable.into(),
                );
            }
            if matches!(o.kind, Kind::DisabledButton) != matches!(n.kind, Kind::DisabledButton) {
                changed(
                    UIA_IsEnabledPropertyId,
                    (!matches!(o.kind, Kind::DisabledButton)).into(),
                    (!matches!(n.kind, Kind::DisabledButton)).into(),
                );
            }
            if let (Some(before), Some(after)) = (o.expansion_state(), n.expansion_state())
                && before != after
            {
                changed(
                    UIA_ExpandCollapseExpandCollapseStatePropertyId,
                    before.0.into(),
                    after.0.into(),
                );
            }
            if o.kind != n.kind {
                match (&o.kind, &n.kind) {
                    (Kind::TabItem(a), Kind::TabItem(b))
                    | (Kind::Choice(a), Kind::Choice(b))
                    | (Kind::TreeItem(a), Kind::TreeItem(b))
                    | (Kind::ListItem(a), Kind::ListItem(b)) => {
                        changed(
                            UIA_SelectionItemIsSelectedPropertyId,
                            (*a).into(),
                            (*b).into(),
                        );
                        let event = if *b {
                            UIA_SelectionItem_ElementSelectedEventId
                        } else {
                            UIA_SelectionItem_ElementRemovedFromSelectionEventId
                        };
                        unsafe {
                            let _ = UiaRaiseAutomationEvent(&p, event);
                        }
                    }
                    (Kind::Toggle(a), Kind::Mixed) => changed(
                        UIA_ToggleToggleStatePropertyId,
                        (*a as i32).into(),
                        2i32.into(),
                    ),
                    (Kind::Mixed, Kind::Toggle(b)) => changed(
                        UIA_ToggleToggleStatePropertyId,
                        2i32.into(),
                        (*b as i32).into(),
                    ),
                    (Kind::Toggle(a), Kind::Toggle(b))
                    | (Kind::ToggleButton(a), Kind::ToggleButton(b)) => changed(
                        UIA_ToggleToggleStatePropertyId,
                        (*a as i32).into(),
                        (*b as i32).into(),
                    ),
                    (Kind::Slider(lo, hi, a), Kind::Slider(min, max, b))
                    | (Kind::Progress(lo, hi, a), Kind::Progress(min, max, b)) => {
                        for (id, from, to) in [
                            (UIA_RangeValueMinimumPropertyId, *lo, *min),
                            (UIA_RangeValueMaximumPropertyId, *hi, *max),
                            (
                                UIA_RangeValueLargeChangePropertyId,
                                crate::primitives::range_step(*lo, *hi),
                                crate::primitives::range_step(*min, *max),
                            ),
                            (UIA_RangeValueValuePropertyId, *a, *b),
                        ] {
                            if from != to {
                                changed(id, f64::from(from).into(), f64::from(to).into());
                            }
                        }
                    }
                    (Kind::Edit(_, _, a), Kind::Edit(_, _, b))
                    | (Kind::Search(a), Kind::Search(b)) => changed(
                        UIA_ValueValuePropertyId,
                        a.as_str().into(),
                        b.as_str().into(),
                    ),
                    _ => {}
                }
            }
        }
    }
}
