//! Public controls work with only the engine, including native semantics,
//! direct input, and retained updates. No application window is opened.
use mica_core::{
    Element, Pointer, Surface,
    draw::{fill_rounded_rect, rect_f},
    element::Rect,
    input::{Drag, Navigation, Phase},
    layout::{Constraints, Size},
    prelude::{IntoElement, column},
    rendering::{Interaction, Retained},
    rgb,
    testing::TestApp,
    theme::ThemePalette,
    uia::{Kind, Request},
    window::Event,
};

fn volume(value: i32, enabled: bool) -> Element<'static, u8> {
    Element::custom(
        value,
        |_, c| c.constrain(Size::new(128., 32.)),
        move |value, ctrl| {
            if !enabled {
                ctrl.passive(1, "Volume", Kind::Slider(0, 100, value));
                return;
            }
            let state = ctrl.slider(
                1,
                "Volume",
                value,
                (0, 100),
                mica_core::input::SliderGeometry {
                    inset: 12.,
                    grip_radius: 6.,
                },
            );
            let focused = ctrl.focused(state.button.node);
            ctrl.paint(|s, r| {
                let track = rect_f(
                    r.left + 12.,
                    r.top + 14.,
                    (r.right - r.left - 24.) * state.fraction,
                    4.,
                );
                fill_rounded_rect(
                    s.rt,
                    track,
                    2.,
                    if focused {
                        s.pal.accent
                    } else {
                        s.pal.text_secondary
                    },
                );
                fill_rounded_rect(
                    s.rt,
                    rect_f(track.right - 6., track.top - 4., 12., 12.),
                    6.,
                    s.pal.accent,
                );
            });
        },
    )
}

#[test]
fn external_skin_reuses_range_input_and_accessibility_at_high_dpi() {
    let mut app = TestApp::with_model(
        160.,
        32.,
        (50, true),
        |m, _| volume(m.0, m.1),
        |m, e| {
            if let Event::Set(1, v) = e {
                m.0 = v;
                return true;
            }
            false
        },
    );
    app.theme(ThemePalette::standard(true, rgb(0x336699)), 192);
    let id = app.node_at(0).unwrap();
    assert_eq!(app.tab(), Some(id));
    assert_eq!(app.key(39, false), Navigation::Set(1, 51));
    assert_eq!(app.model.0, 51);
    assert!(!app.request(id, Request::Set(101)));
    assert!(app.request(id, Request::Set(36)));
    let snapshot = app.snapshot(|_| "volume".into());
    assert_eq!(snapshot.size, (320, 64));
    assert_eq!(snapshot.nodes[0].kind(), &Kind::Slider(0, 100, 36));
    assert!(snapshot.nodes[0].focused());
    assert_eq!(app.find(|_| "volume".into(), "volume"), Some(id));
    assert_eq!(app.pointer(Phase::Down, 159., 10.), Pointer::Set(1, 100));
    assert!(app.runtime().captured());
    app.cancel_capture();
    assert!(!app.runtime().captured());
    app.pointer(Phase::Move, 0., 10.);
    assert_eq!(app.model.0, 100);
    app.model.1 = false;
    app.redraw();
    assert_eq!(app.tab(), None);
    assert!(!app.request(app.node_at(0).unwrap(), Request::Set(0)));
    assert_eq!(app.pointer(Phase::Down, 10., 10.), Pointer::Idle);
}

/// Distinct control types share a slot as the user changes folders. Both
/// publish a button, but queued requests must never cross that boundary.
#[derive(Clone, PartialEq)]
struct Counter<const ARCHIVE: bool>(u32);

impl<const ARCHIVE: bool> Retained for Counter<ARCHIVE> {
    type Visual = bool;
    fn measure(&self, _: Constraints) -> Size {
        Size::new(120., 32.)
    }
    fn interaction(&self) -> Option<Drag> {
        Some(Drag::Click)
    }
    fn describe(&self) -> (String, Kind) {
        let folder = if ARCHIVE { "Archive" } else { "Inbox" };
        (format!("{folder} ({})", self.0), Kind::Button)
    }
    fn project(&self, state: &mut dyn Interaction) -> bool {
        state.button().pressed
    }
    fn paint(&self, pressed: &bool, s: Surface<'_>, area: Rect) {
        let color = if *pressed {
            s.pal.accent
        } else {
            s.pal.text_primary
        };
        s.label(&self.describe().0, area, 14., color);
    }
}

#[test]
fn a_replacement_control_drops_old_subscriptions_focus_and_queued_requests() {
    let mut app: TestApp<u8, _> = TestApp::with_model(
        160.,
        100.,
        (false, None),
        |(archive, slots), env| {
            let (inbox, stored) = slots
                .get_or_insert_with(|| (env.runtime.signal(0), env.runtime.signal(1)))
                .clone();
            let tile = if *archive {
                Element::bound("counter", 1, move || Counter::<true>(stored.get()))
            } else {
                Element::bound("counter", 1, move || Counter::<false>(inbox.get()))
            };
            column().child(tile).into_element()
        },
        |_, _| false,
    );
    let (inbox, archive) = app.model.1.clone().unwrap();
    let old = app.tab().unwrap();
    app.model.0 = true;
    app.redraw();
    let current = app.node_at(0).unwrap();
    assert_ne!(current, old);
    assert_eq!(app.focused_node(), None);
    assert!(!app.request(old, Request::Activate));
    assert!(app.request(current, Request::Activate));
    inbox.set(9);
    assert!(!app.refresh());
    archive.set(5);
    assert!(app.refresh());
    assert_eq!(app.stats().built, 0);
    assert_eq!(app.stats().projected, 1);
    assert_eq!(app.semantics(|_| "counter".into())[0].name(), "Archive (5)");
}
