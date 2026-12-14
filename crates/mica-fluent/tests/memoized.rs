//! Owned leaves can keep a declaration and its subscription between structural changes.
use mica_core::{
    FramePath, Surface,
    element::Rect,
    input::ButtonState,
    layout::{Constraints, Size},
    prelude::*,
    primitives::{Button, Control, Skin},
    testing::TestHost,
};
use mica_fluent::{Fluent, prelude::*};
use std::{cell::Cell, rc::Rc};
type App<M> = TestHost<u64, M, (), Fluent>;

#[derive(Clone, PartialEq)]
struct CountingSkin(Rc<Cell<usize>>);
impl Skin<Button> for CountingSkin {
    fn measure(&self, _: &Button, _: Constraints) -> Size {
        self.0.set(self.0.get() + 1);
        Size::new(54., 32.)
    }
    fn paint(&self, _: &Button, _: &ButtonState, _: Surface<'_>, _: Rect) {}
}

#[test]
fn reordered_rows_keep_their_builder_result_measurements_and_input_identity() {
    let builds = Rc::new(Cell::new(0));
    let old_probes = Rc::new(Cell::new(0));
    let version = Rc::new(Cell::new(0));
    let mut app = App::with_model(
        280.,
        210.,
        None,
        {
            let builds = builds.clone();
            let probes = old_probes.clone();
            let version = version.clone();
            move |model, env| {
                let order = model.get_or_insert_with(|| env.runtime.signal(vec![1, 2]));
                let (version, builds, probes) = (version.get(), builds.clone(), probes.clone());
                Element::keyed_memo_stack(
                    "tasks",
                    2.,
                    order.clone(),
                    move |id| if id == 1 { version } else { 0 },
                    move |id| {
                        builds.set(builds.get() + 1);
                        if id == 3 {
                            return button("New").on_click(id);
                        }
                        Element::retained(
                            id,
                            Button {
                                label: format!("{id}").into(),
                                name: None,
                                enabled: true,
                            }
                            .styled(CountingSkin(probes.clone())),
                        )
                    },
                )
            }
        },
        |_, _| false,
    );
    let first = app.node_at(0).unwrap();
    assert_eq!(builds.get(), 2);
    let probes = old_probes.get();
    assert!(probes > 0);
    app.model.as_ref().unwrap().set(vec![2, 3, 1]);
    assert!(app.refresh());
    assert_eq!(app.node_at(2), Some(first));
    assert_eq!(builds.get(), 3, "only the new key was built");
    assert_eq!(old_probes.get(), probes, "the original sizes were reused");
    version.set(1);
    app.redraw();
    assert_eq!(builds.get(), 4, "only one row changed version");
    let probes = old_probes.get();
    app.resize(240., 210.);
    assert_eq!(builds.get(), 4);
    assert!(
        old_probes.get() > probes,
        "width-dependent sizes were invalidated"
    );
}

#[test]
fn cached_bindings_move_and_stop_observing_when_removed() {
    let reads = Rc::new(Cell::new(0));
    let counter = reads.clone();
    let mut app = App::with_model(
        280.,
        210.,
        None,
        move |model, env| {
            let counter = counter.clone();
            let (order, value) = model.get_or_insert_with(|| {
                (env.runtime.signal(vec![1, 2]), env.runtime.signal("Save"))
            });
            Element::keyed_memo_stack(
                "tasks",
                2.,
                order.clone(),
                |_| (),
                move |id| {
                    if id == 2 {
                        return button("Fixed").on_click(id);
                    }
                    let value = value.clone();
                    let reads = counter.clone();
                    button(move || {
                        reads.set(reads.get() + 1);
                        value.get()
                    })
                    .on_click(id)
                },
            )
        },
        |_, _| false,
    );
    let (order, value) = app.model.clone().unwrap();
    let initial = reads.get();
    let first = app.node_at(0);
    order.set(vec![2, 1]);
    assert!(app.refresh());
    assert_eq!(app.node_at(1), first);
    assert_eq!(
        reads.get(),
        initial,
        "a reorder must not rebind existing readers"
    );
    value.set("Saving");
    assert!(app.refresh());
    assert_eq!(app.stats().path, FramePath::Replay);
    let updated = app.snapshot(|id| id.to_string());
    assert_eq!(updated.nodes[1].name(), "Saving");
    app.redraw();
    updated.assert_matches(&app.snapshot(|id| id.to_string()));
    order.set(vec![2]);
    assert!(app.refresh());
    let before = reads.get();
    value.set("Saved");
    assert!(!app.refresh());
    assert_eq!(
        reads.get(),
        before,
        "a removed row must retire its dependencies"
    );
    order.set(vec![1, 2]);
    assert!(app.refresh());
    assert_ne!(app.node_at(0), first);
    assert_eq!(app.semantics(|id| id.to_string())[0].name(), "Saved");
}

#[test]
fn composite_children_keep_their_ordinary_declaration_lifetime() {
    let mut app = App::with_model(
        250.,
        110.,
        String::from("Before"),
        |model, _| {
            Element::memoized("panel", (), || {
                Element::stack(0., [button(model.as_str()).on_click(1)])
            })
        },
        |_, _| false,
    );
    assert_eq!(app.semantics(|id| id.to_string())[0].name(), "Before");
    app.model = String::from("After");
    app.redraw();
    assert_eq!(app.semantics(|id| id.to_string())[0].name(), "After");
}
