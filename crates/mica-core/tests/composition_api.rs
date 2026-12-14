use mica_core::{draw::rect_f, layout::Constraints, prelude::*, testing::TestApp};
use std::{cell::Cell, rc::Rc};

#[test]
fn provider_survives_component_prepare_effects_replay_and_cleanup() {
    let events = Rc::new(Cell::new(0_u32));
    let shared = events.clone();
    let mut app = TestApp::<u8, _>::with_model(
        200.,
        130.,
        (true, None),
        move |(visible, signal), env| {
            if !*visible {
                return Element::empty();
            }
            let signal = signal.get_or_insert_with(|| env.runtime.signal(1)).clone();
            let events = shared.clone();
            Element::provide(9_u8, || {
                Element::provide(12_u8, || {
                    Element::component(
                        "test",
                        move |scope| {
                            assert_eq!(Context::get::<u8>().as_deref(), Some(&12));
                            let (init, updates) = (events.clone(), events.clone());
                            scope.on_mount(move || {
                                assert_eq!(*Context::get::<u8>().unwrap(), 12);
                                init.set(init.get() + 1);
                            });
                            scope.on_cleanup(move || {
                                assert_eq!(*Context::get::<u8>().unwrap(), 12);
                                events.set(events.get() + 10);
                            });
                            scope.effect(move || {
                                let _ = signal.get();
                                assert_eq!(*Context::get::<u8>().unwrap(), 12);
                                updates.set(updates.get() + 100);
                            });
                        },
                        |_| Element::visual(|_, _| assert_eq!(*Context::get::<u8>().unwrap(), 12)),
                    )
                })
            })
        },
        |_, _| false,
    );
    assert!(Context::get::<u8>().is_none());
    assert_eq!(events.get(), 101);
    app.redraw();
    assert_eq!(events.get(), 101);
    app.model.1.as_ref().unwrap().set(2);
    assert_eq!(events.get(), 201);
    app.model.0 = false;
    app.redraw();
    app.model.1.as_ref().unwrap().set(3);
    assert_eq!(events.get(), 211);
}

#[test]
fn slots_are_lazy_and_templates_can_borrow_data() {
    #[derive(PartialEq, Eq, Hash)]
    enum Part {
        Header,
        Footer,
    }
    let template = Template::<String, u8>::new(|name| {
        Element::canvas(move |_, _| assert_eq!(name, "File")).sized(name.len() as f32, 10.)
    });
    let name = String::from("File");
    let mut slots = Slots::new()
        .with(Part::Header, || template.render(&name))
        .with(Part::Footer, || panic!("unused override"));
    let header = slots.resolve(Part::Header, || panic!("unneeded fallback"));
    assert_eq!(
        header
            .measure(Constraints::new(
                Default::default(),
                mica_core::layout::Size::new(200., 100.)
            ))
            .width,
        4.
    );
    assert!(slots.take(Part::Header).is_none());
    let alternate = slots.resolve(Part::Header, || {
        Element::empty().at(rect_f(0., 0., 10., 20.))
    });
    assert_eq!(alternate.height_for(200.), 20.);
}

#[test]
fn context_restores_after_panic() {
    assert!(
        std::panic::catch_unwind(|| Context::current().with(1_u8).run(|| panic!("abort"))).is_err()
    );
    assert!(Context::get::<u8>().is_none());
}
