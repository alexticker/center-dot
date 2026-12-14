mod events;
mod routing;
use super::*;
use crate::{
    draw::fill_rect,
    element::Rect,
    layout::{Constraints, Size},
    rendering::{Interaction, Retained},
};

#[derive(Clone, PartialEq)]
struct Toggle(bool);

impl Retained for Toggle {
    type Visual = f32;

    fn interaction(&self) -> Option<crate::input::Drag> {
        Some(crate::input::Drag::Click)
    }

    fn measure(&self, _: Constraints) -> Size {
        Size::new(100., 24.)
    }
    fn describe(&self) -> (String, uia::Kind) {
        ("Toggle".into(), uia::Kind::Toggle(self.0))
    }
    fn project(&self, input: &mut dyn Interaction) -> f32 {
        input.toggle(self.0).position
    }
    fn paint(&self, position: &f32, surface: Surface<'_>, mut area: Rect) {
        area.right = area.left + (area.right - area.left) * position;
        fill_rect(surface.rt, area, crate::rgb(0x336699));
    }
}

#[test]
fn a_bound_animation_starts_on_the_update_frame_after_idle() {
    let mut app = TestApp::with_model(
        100.,
        100.,
        None,
        |model, env| {
            let value = model
                .get_or_insert_with(|| env.runtime.signal(false))
                .clone();
            Element::<u8>::stack(
                0.,
                [Element::bound("toggle", 1, move || Toggle(value.get()))],
            )
        },
        |_, _| false,
    );
    app.advance(Duration::ZERO);
    let background = app.pixel(90, 12);
    // No intervening paint while this window sits idle.
    app.now += Duration::from_secs(1);
    app.model.as_ref().unwrap().set(true);
    assert!(app.refresh());
    assert_eq!(app.stats().built, 0);
    app.advance(Duration::from_millis(16));
    assert_ne!(app.pixel(10, 12), background);
    assert_eq!(app.pixel(90, 12), background);
    app.advance(Duration::from_millis(200));
    assert_ne!(app.pixel(90, 12), background);
    assert!(!app.runtime().motion.active);
}
