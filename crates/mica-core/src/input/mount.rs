use super::{Drag, Input, Rect};
use crate::{
    Key, NodeId, Ui, accessibility::Kind, primitives::ButtonState, reactive, runtime::Identity,
};
use std::{
    any::TypeId,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
};

struct Mount<T> {
    _scope: reactive::Scope,
    value: T,
}

// Return the state and restore the parent even if the caller catches a
// projection panic. The error always propagates. No rollback of user data.
fn project_scoped<H, S, R>(
    host: &mut H,
    mut state: S,
    project: impl FnOnce(&mut H, &mut S) -> R,
    restore: impl FnOnce(&mut H, S),
) -> R {
    let result = catch_unwind(AssertUnwindSafe(|| project(host, &mut state)));
    restore(host, state);
    result.unwrap_or_else(|error| resume_unwind(error))
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Input<A, P> {
    /// Keep leaf identity separate from user-supplied automation IDs. Labels
    /// occupy a semantic slot but do not participate in pointer or Tab input.
    pub(crate) fn register_leaf(
        &mut self,
        leaf: TypeId,
        area: Rect,
        action: A,
        drag: Option<Drag>,
        describe: impl FnOnce() -> (String, Kind),
    ) -> ButtonState {
        let index = self.cursor();
        let (hover, pressed) = self.add(Some(Identity::Leaf(leaf)), area, action, drag, |_| {
            describe()
        });
        let node = self.node_at(index).expect("just registered");
        // Disabling a button keeps its accessibility identity, but enabling
        // it again must not revive an old focus or hover.
        if drag.is_none() {
            if self.focus_id == Some(node) {
                self.clear_focus();
            }
            if self.hover_id == Some(node) {
                self.mouse_leave();
            }
        }
        ButtonState {
            node,
            hover,
            pressed,
        }
    }

    fn begin_mount<T: 'static>(
        &mut self,
        key: Key,
        create: impl FnOnce(&reactive::Scope) -> T,
    ) -> (NodeId, Option<NodeId>, Box<Mount<T>>) {
        let id = self
            .tree
            .visit(self.parent, Identity::Component(key, TypeId::of::<T>()));
        let state = self.tree.take_state::<Mount<T>>(id).unwrap_or_else(|| {
            let scope = self.graph.scope();
            let value = create(&scope);
            Box::new(Mount {
                _scope: scope,
                value,
            })
        });
        let previous = self.parent.replace(id);
        (id, previous, state)
    }
    fn end_mount<T: 'static>(
        &mut self,
        id: NodeId,
        previous: Option<NodeId>,
        state: Box<Mount<T>>,
    ) {
        self.parent = previous;
        self.tree.put_state(id, state);
    }
    /// The native and windowless hosts use the same component lifetimes.
    /// A change to the key or state type replaces the entire subtree.
    pub fn retained<T: 'static, R>(
        &mut self,
        key: impl Into<Key>,
        create: impl FnOnce(&reactive::Scope) -> T,
        project: impl FnOnce(&mut Self, &mut T) -> R,
    ) -> R {
        let (id, previous, state) = self.begin_mount(key.into(), create);
        project_scoped(
            self,
            state,
            |input, state| project(input, &mut state.value),
            |input, state| input.end_mount(id, previous, state),
        )
    }
    pub(crate) fn enter_key(&mut self, key: Key) -> Option<NodeId> {
        let id = self.tree.visit(self.parent, Identity::Region(key));
        self.parent.replace(id)
    }
    pub fn keyed<R>(&mut self, key: impl Into<Key>, body: impl FnOnce(&mut Self) -> R) -> R {
        let previous = self.enter_key(key.into());
        project_scoped(
            self,
            previous,
            |input, _| body(input),
            |input, previous| input.parent = previous,
        )
    }
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> Ui<'_, A, P> {
    // A declaration can close over new signals or borrowed model snapshots
    // on each full projection. Keep its parent identity, replacing just the
    // effect. A property-only frame never reaches this path.
    pub(crate) fn subscribe<R>(
        &mut self,
        key: Key,
        bind: impl FnOnce(&reactive::Scope) -> (reactive::Effect, R),
        show: impl FnOnce(&mut Self, R),
    ) {
        let (id, previous, state) = self.input.begin_mount(key, |_| None::<reactive::Effect>);
        project_scoped(
            self,
            state,
            |ui, state| {
                if let Some(old) = state.value.take() {
                    old.dispose();
                }
                let (effect, value) = bind(&state._scope);
                state.value = Some(effect);
                show(ui, value)
            },
            |ui, state| ui.input.end_mount(id, previous, state),
        );
    }

    /// Create once per parent, key and state type. Removing or replacing
    /// the component drops its subscriptions and local state at frame commit.
    pub fn retained<T: 'static, R>(
        &mut self,
        key: impl Into<Key>,
        create: impl FnOnce(&reactive::Scope) -> T,
        draw: impl FnOnce(&mut Self, &mut T) -> R,
    ) -> R {
        let (id, previous, state) = self.input.begin_mount(key.into(), create);
        project_scoped(
            self,
            state,
            |ui, state| draw(ui, &mut state.value),
            |ui, state| ui.input.end_mount(id, previous, state),
        )
    }
    pub fn keyed<R>(&mut self, key: impl Into<Key>, body: impl FnOnce(&mut Self) -> R) -> R {
        let previous = self.input.enter_key(key.into());
        project_scoped(
            self,
            previous,
            |ui, _| body(ui),
            |ui, previous| ui.input.parent = previous,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::RefCell,
        panic::{AssertUnwindSafe, catch_unwind},
        rc::Rc,
    };

    #[test]
    fn cleanup_writes_only_notify_surviving_components_once() {
        let mut input = Input::<u8>::default();
        let n = input.reactive().signal(0);
        let log = Rc::new(RefCell::new(Vec::new()));
        let watch = |name| {
            let (n, log) = (n.clone(), log.clone());
            move |scope: &reactive::Scope| {
                scope.effect(move || log.borrow_mut().push((name, n.get())));
            }
        };
        input.begin_pass(false);
        input.retained("live", watch("live"), |_, _| {});
        input.retained("retiring", watch("retiring"), |w, _| {
            for i in 0..2 {
                let n = n.clone();
                w.retained(
                    Key("child", i),
                    |scope| {
                        scope.on_cleanup(move || {
                            n.update(|n| *n += 1);
                        })
                    },
                    |_, _| {},
                );
            }
        });
        input.end_pass();
        input.begin_pass(false);
        input.retained("live", watch("live"), |_, _| {});
        input.end_pass();
        assert_eq!(*log.borrow(), [("live", 0), ("retiring", 0), ("live", 2)]);
    }

    #[test]
    fn window_teardown_does_not_run_effects_of_retiring_ancestors() {
        let mut input = Input::<u8>::default();
        let value = input.reactive().signal(0);
        let log = Rc::new(RefCell::new(Vec::new()));
        let output = log.clone();
        let watched = value.clone();
        input.begin_pass(false);
        input.retained(
            "parent",
            |scope| {
                scope.effect(move || output.borrow_mut().push(watched.get()));
            },
            |w, _| {
                w.retained(
                    "child",
                    |scope| {
                        scope.on_cleanup(move || {
                            value.set(1);
                        })
                    },
                    |_, _| {},
                )
            },
        );
        input.end_pass();
        drop(input);
        assert_eq!(*log.borrow(), [0]);
    }

    #[test]
    fn a_new_state_type_remounts_the_subtree_and_retires_children_first() {
        let mut input = Input::<u8>::default();
        let log = Rc::new(RefCell::new(Vec::new()));
        let mount = |name| {
            let log = log.clone();
            move |scope: &reactive::Scope| scope.on_cleanup(move || log.borrow_mut().push(name))
        };
        input.begin_pass(false);
        input.retained("parent", mount("parent"), |w, _| {
            w.retained("child", mount("child"), |_, _| {});
        });
        input.end_pass();
        let before = input.tree().nodes().to_vec();
        input.begin_pass(false);
        input.retained(
            "parent",
            |_| 0u32,
            |w, _| {
                w.retained("child", mount("replacement"), |_, _| {});
            },
        );
        input.end_pass();
        assert_eq!(*log.borrow(), ["child", "parent"]);
        assert!(before.iter().all(|id| !input.tree().contains(*id)));
    }

    #[test]
    fn unwinding_projection_restores_parent_and_retained_state() {
        let mut input = Input::<u8>::default();
        input.begin_pass(false);
        let failure = catch_unwind(AssertUnwindSafe(|| {
            input.retained(
                "outer",
                |_| 42,
                |w, _| w.keyed("inner", |_| panic!("projection failed")),
            )
        }));
        assert!(failure.is_err());
        assert!(input.parent.is_none());
        input.end_pass();
        input.begin_pass(false);
        let value = input.retained("outer", |_| 0, |_, value| *value);
        assert_eq!(value, 42);
    }
}
