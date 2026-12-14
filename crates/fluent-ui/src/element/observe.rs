use super::Element;
use crate::damage::PaintRegion;
use std::{cell::RefCell, rc::Rc};

struct Subscription<T> {
    value: Rc<RefCell<Option<T>>>,
    region: PaintRegion,
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Bind any subtree to a derived value. The subscription is owned by
    /// this key until unmount, so its read closure should capture signals.
    /// The parent assigns a stable slot. The contents can reflow inside it.
    /// For content which resizes its ancestors, use a measured scene.
    pub fn observe<T: Clone + PartialEq + 'static>(
        key: impl Into<crate::Key>,
        read: impl FnMut() -> T + 'static,
        view: impl FnOnce(T) -> Self + 'a,
    ) -> Self {
        let key = key.into();
        Self::widget(move |ui, r| {
            ui.retained(
                key,
                |scope| {
                    let region = PaintRegion::default();
                    let value = Rc::new(RefCell::new(None));
                    let sink = value.clone();
                    scope
                        .bind(read, move |v| *sink.borrow_mut() = Some(v))
                        .in_region(region.clone());
                    Subscription { value, region }
                },
                |ui, sub| {
                    ui.input.track_region(&sub.region, r, ui.scale);
                    let value = sub
                        .value
                        .borrow()
                        .clone()
                        .expect("initial binding runs synchronously");
                    view(value).present(ui, r);
                },
            );
        })
    }
}
