use super::{
    Element, Rect,
    layout::{Node, Paint},
};
use crate::{
    Key, Surface, WidgetContext,
    animation::{Animated, Interpolate, Keyframes, Sample, Transition},
    damage::{Damage, PaintRegion},
    layout::{Constraints, Size},
    reactive::{IntoProp, Prop},
    rendering::scene,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
    time::Instant,
};

enum Playback<T> {
    Target(T, Transition),
    Timeline(Keyframes<T>),
}
enum Player<T> {
    Value(Animated<T>),
    Sequence(Instant, Keyframes<T>),
}
impl<T: Interpolate> Player<T> {
    fn start(spec: Playback<T>, now: Instant) -> Self {
        match spec {
            Playback::Target(target, _) => Self::Value(Animated::new(target)),
            Playback::Timeline(sequence) => Self::Sequence(now, sequence),
        }
    }
    fn update(&mut self, spec: Playback<T>, now: Instant) {
        match (&mut *self, spec) {
            (Self::Value(anim), Playback::Target(target, timing)) => {
                anim.retarget(now, target, timing)
            }
            (Self::Sequence(_, old), Playback::Timeline(new)) if *old == new => {}
            (_, spec) => *self = Self::start(spec, now),
        }
    }
    fn sample(&mut self, now: Instant, enabled: bool) -> Sample<T> {
        match self {
            Self::Value(anim) => {
                if enabled {
                    anim.sample(now)
                } else {
                    anim.finish()
                }
            }
            Self::Sequence(start, sequence) => {
                if enabled {
                    sequence.sample(now.saturating_duration_since(*start))
                } else {
                    Sample {
                        value: sequence.rest(),
                        running: false,
                    }
                }
            }
        }
    }
}

enum Source<T> {
    Static(Playback<T>),
    Binding(Prop<T>, Transition),
}
type Wake = Rc<OnceCell<Box<dyn Fn()>>>;
struct Live<T> {
    latest: Rc<Cell<T>>,
    wake: Wake,
    timing: Transition,
}

struct Animation<T, F> {
    key: Key,
    spec: Source<T>,
    paint: F,
}
impl<
    A: Copy + PartialEq,
    P: Copy + PartialEq,
    T: Interpolate,
    F: Fn(Surface<'_>, Rect, T) + 'static,
> Node<A, P> for Animation<T, F>
{
    fn paint(&self) -> Paint {
        Paint::Retained
    }
    fn can_measure_children(&self) -> bool {
        false
    }
    fn measure(&self, _: Constraints) -> Size {
        Size::default()
    }
    fn present(self: Box<Self>, ui: &mut WidgetContext<'_, A, P>, area: Rect, damage: Damage) {
        let Self { key, spec, paint } = *self;
        match spec {
            Source::Static(spec) => play(ui, area, damage, key, spec, None, paint),
            Source::Binding(prop, timing) => {
                let identity =
                    crate::runtime::Identity::Property(key, std::any::TypeId::of::<Player<T>>());
                ui.subscribe_at(
                    identity,
                    |scope| {
                        let latest = Rc::new(Cell::new(T::ZERO));
                        let wake: Wake = Rc::default();
                        let set = latest.clone();
                        let notify = wake.clone();
                        let effect = scope.bind(prop.mount(scope), move |target| {
                            set.set(target);
                            if let Some(wake) = notify.get() {
                                wake()
                            }
                        });
                        let region = PaintRegion::subtree();
                        region.set(damage);
                        effect.in_region(region);
                        (
                            effect,
                            Live {
                                latest,
                                wake,
                                timing,
                            },
                        )
                    },
                    |ui, live| {
                        let spec = Playback::Target(live.latest.get(), timing);
                        play(ui, area, damage, key, spec, Some(live), paint);
                    },
                );
            }
        }
    }
}
fn play<A: Copy + PartialEq, P: Copy + PartialEq, T: Interpolate>(
    ui: &mut WidgetContext<'_, A, P>,
    area: Rect,
    damage: Damage,
    key: Key,
    spec: Playback<T>,
    live: Option<Live<T>>,
    paint: impl Fn(Surface<'_>, Rect, T) + 'static,
) {
    let now = ui.input.motion.now();
    let mut spec = Some(spec);
    let state = ui.retained(
        key,
        |_| Rc::new(RefCell::new(Player::start(spec.take().unwrap(), now))),
        |_, state| state.clone(),
    );
    if let Some(spec) = spec {
        state.borrow_mut().update(spec, now);
    }
    let sample = state.borrow_mut().sample(now, ui.input.motion.enabled);
    let value = Rc::new(Cell::new(sample.value));
    let current = value.clone();
    scene::record_visual(ui, area, damage, move |surface, bounds| {
        paint(surface, bounds, current.get())
    });
    let viewport = crate::draw::rect_f(0., 0., ui.width, ui.height);
    if (sample.running || live.is_some()) && ui.input.visible_bounds(area, viewport).is_some() {
        let wake = live.as_ref().map(|target| target.wake.clone());
        let schedule = scene::animate(ui, area, damage, sample.running, move |now, enabled| {
            let mut player = state.borrow_mut();
            if let Some(target) = &live {
                player.update(Playback::Target(target.latest.get(), target.timing), now);
            }
            let sample = player.sample(now, enabled);
            value.set(sample.value);
            sample.running
        });
        if let Some(wake) = wake {
            let _ = wake.set(schedule);
        }
    }
}
impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Retain an interpolated target across declarations. The first value is
    /// immediate. The painter runs on the UI thread and must stay within bounds.
    pub fn animated<T: Interpolate>(
        key: impl Into<Key>,
        target: T,
        transition: Transition,
        paint: impl Fn(Surface<'_>, Rect, T) + 'static,
    ) -> Self {
        Self::node(
            Animation {
                key: key.into(),
                spec: Source::Static(Playback::Target(target, transition)),
                paint,
            },
            false,
        )
    }
    /// Animate a signal, memo or derived property in place, without
    /// reconstructing the parent for target changes or animation ticks.
    pub fn animated_prop<T: Interpolate>(
        key: impl Into<Key>,
        target: impl IntoProp<T>,
        transition: Transition,
        paint: impl Fn(Surface<'_>, Rect, T) + 'static,
    ) -> Self {
        match target.into_prop().into_static() {
            Ok(target) => Self::animated(key, target, transition, paint),
            Err(prop) => Self::node(
                Animation {
                    key: key.into(),
                    spec: Source::Binding(prop, transition),
                    paint,
                },
                false,
            ),
        }
    }
    /// A clock-driven visual. Change its key or sequence to restart playback.
    pub fn timeline<T: Interpolate>(
        key: impl Into<Key>,
        sequence: Keyframes<T>,
        paint: impl Fn(Surface<'_>, Rect, T) + 'static,
    ) -> Self {
        Self::node(
            Animation {
                key: key.into(),
                spec: Source::Static(Playback::Timeline(sequence)),
                paint,
            },
            false,
        )
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> WidgetContext<'_, A, P> {
    /// Clocked motion for custom controls with borrowed content. Supply the
    /// entire paint range, including the old position and possible overshoot.
    pub fn transition<T: Interpolate>(
        &mut self,
        key: impl Into<Key>,
        bounds: Rect,
        target: T,
        timing: Transition,
    ) -> T {
        self.retained(
            key,
            |_| Animated::new(target),
            |ui, anim| {
                let now = ui.input.motion.now();
                anim.retarget(now, target, timing);
                if !ui.input.motion.enabled {
                    return anim.finish().value;
                }
                let sample = anim.sample(now);
                if sample.running {
                    ui.input.animate_region(bounds);
                }
                sample.value
            },
        )
    }
}
