//! A custom control built with public runtime APIs alone.
use crate::{
    Element, Key, Surface,
    draw::fill_rect,
    element::Rect,
    input::Drag,
    layout::{Constraints, Size},
    rendering::{Interaction, Retained},
    rgb,
    testing::TestApp,
    uia::Kind,
};
use std::{cell::Cell, rc::Rc};

/// A bare retained label used by the runtime layout and input tests.
#[derive(Clone, PartialEq)]
pub(crate) struct Label(pub String);

impl Retained for Label {
    type Visual = ();
    fn measure(&self, limits: Constraints) -> Size {
        crate::draw::text_size(&self.0, 14., limits.max_size().width)
    }
    fn interaction(&self) -> Option<Drag> {
        Some(Drag::Click)
    }
    fn describe(&self) -> (String, Kind) {
        (self.0.clone(), Kind::Button)
    }
    fn project(&self, _: &mut dyn Interaction) {}
    fn paint(&self, _: &(), surface: Surface<'_>, area: Rect) {
        surface.label(&self.0, area, 14., surface.pal.text_primary);
    }
}

#[derive(Clone, PartialEq)]
struct Meter {
    value: u8,
    measures: Rc<Cell<usize>>,
}

impl Meter {
    fn expanded(&self) -> bool {
        self.value == 100
    }
}

impl Retained for Meter {
    type Visual = f32;
    fn measure(&self, _: Constraints) -> Size {
        self.measures.set(self.measures.get() + 1);
        Size::new(100., if self.expanded() { 48. } else { 24. })
    }
    fn same_layout(&self, previous: &Self, _: Constraints) -> bool {
        self.expanded() == previous.expanded()
    }
    fn interaction(&self) -> Option<Drag> {
        Some(Drag::Click)
    }
    fn describe(&self) -> (String, Kind) {
        (format!("Meter {}%", self.value), Kind::Button)
    }
    fn project(&self, input: &mut dyn Interaction) -> f32 {
        if input.button().pressed {
            1.
        } else {
            f32::from(self.value) / 100.
        }
    }
    fn paint(&self, fraction: &f32, surface: Surface<'_>, mut area: Rect) {
        area.right = area.left + *fraction * (area.right - area.left);
        fill_rect(surface.rt, area, rgb(0x336699));
    }
}

#[test]
fn a_grid_keeps_damage_local_unless_a_measured_dimension_changes() {
    use crate::layout::{Grid, GridCell, Track};
    let mut app = TestApp::with_model(
        320.,
        180.,
        None,
        |model, env| {
            let value = model
                .get_or_insert_with(|| env.runtime.signal(10u8))
                .clone();
            Element::<u8>::grid(
                Grid::new([Track::content()], [Track::content(), Track::content()]),
                [
                    (
                        GridCell::new(0, 0),
                        Element::bound("meter", 1, move || Meter {
                            value: value.get(),
                            measures: Rc::default(),
                        }),
                    ),
                    (
                        GridCell::new(1, 0),
                        Element::bound("label", 2, || Label("Next".into())),
                    ),
                ],
            )
        },
        |_, _| false,
    );
    let value = app.model.clone().unwrap();
    assert_eq!(app.runtime().get(1).unwrap().area.top, 24.);
    value.set(50);
    assert!(app.refresh());
    assert!(app.last_damage().area() < 320 * 180);
    assert_eq!(app.pixel(40, 12), 0x336699);
    value.set(100);
    assert!(app.refresh());
    assert_eq!(app.runtime().get(1).unwrap().area.top, 48.);
    let updated = app.snapshot(|id| id.to_string());
    app.redraw();
    updated.assert_matches(&app.snapshot(|id| id.to_string()));
}

#[test]
fn custom_leaf_patches_one_target_then_reflows_on_an_intrinsic_size_change() {
    let measures = Rc::new(Cell::new(0));
    let counter = measures.clone();
    let mut app = TestApp::with_model(
        150.,
        180.,
        None,
        move |model, env| {
            let value = model.get_or_insert_with(|| env.runtime.signal(20u8));
            Element::<u32>::stack(
                0.,
                (0..1000).map(|id| {
                    let value = value.clone();
                    let measures = counter.clone();
                    Element::bound(Key("meter", id.into()), id, move || Meter {
                        value: if id == 1 { value.get() } else { 0 },
                        measures: measures.clone(),
                    })
                }),
            )
        },
        |_, _| false,
    );
    assert_eq!(measures.get(), 1000);
    let previous = app.node_at(1);
    let blank = app.pixel(64, 36);
    let value = app.model.clone().unwrap();
    value.set(40);
    value.set(80);
    assert!(app.refresh());
    assert_eq!(measures.get(), 1000);
    let stats = app.stats();
    assert_eq!(
        (stats.built, stats.measured, stats.arranged, stats.projected),
        (0, 0, 0, 1)
    );
    assert!(stats.visited <= 3);
    assert_ne!(app.pixel(64, 36), blank);
    assert_eq!(app.semantics(|id| id.to_string())[1].name(), "Meter 80%");
    assert_eq!(app.runtime().get(2).unwrap().area.top, 48.);
    assert_eq!(app.node_at(1), previous);
    value.set(80);
    assert!(!app.refresh());

    value.set(100);
    assert!(app.refresh());
    assert_eq!(app.runtime().get(2).unwrap().area.top, 72.);
    assert_eq!(app.node_at(1), previous);
    let updated = app.snapshot(|id| id.to_string());
    app.redraw();
    updated.assert_matches(&app.snapshot(|id| id.to_string()));
    assert_eq!(app.click(64., 60.), Some(1));
}
