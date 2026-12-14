use super::*;

#[test]
fn invalidating_from_every_notification_converges_to_a_full_repaint() {
    use crate::draw::rect_f;
    let rt = Runtime::new();
    let areas = Rc::new(RefCell::new(Vec::new()));
    let area = |n| Damage::area(rect_f(n as f32 * 100., 0., 20., 20.), 1.);
    rt.set_damage_waker({
        let areas = areas.clone();
        let target = Rc::downgrade(&rt.0);
        move |damage| {
            let mut areas = areas.borrow_mut();
            areas.push(damage);
            assert!(areas.len() <= 3);
            Runtime(target.upgrade().unwrap()).wake(area(areas.len()));
        }
    });
    rt.wake(area(0));
    assert_eq!(&*areas.borrow(), &[area(0), area(1), Damage::Full]);
}

#[test]
fn switching_hosts_during_a_full_repaint_still_wakes_the_new_host() {
    let rt = Runtime::new();
    let received = Rc::new(Cell::new(Damage::Empty));
    let area = Damage::area(crate::draw::rect_f(20., 60., 10., 10.), 1.);
    rt.set_damage_waker({
        let received = received.clone();
        let target = Rc::downgrade(&rt.0);
        move |damage| {
            let rt = Runtime(target.upgrade().unwrap());
            if damage == Damage::Full {
                let received = received.clone();
                rt.set_damage_waker(move |d| received.set(d));
            }
            rt.wake(area);
        }
    });
    rt.wake(area);
    assert_eq!(received.get(), area);
}

#[test]
fn a_replaced_waker_never_receives_the_previous_hosts_damage() {
    use crate::draw::rect_f;
    let rt = Runtime::new();
    let new_area = Damage::area(rect_f(0., 0., 5., 8.), 1.);
    let received = Rc::new(Cell::new(Damage::Empty));
    rt.set_waker({
        let target = Rc::downgrade(&rt.0);
        let received = received.clone();
        move || {
            let rt = Runtime(target.upgrade().unwrap());
            rt.wake(Damage::Full);
            let received = received.clone();
            rt.set_damage_waker(move |d| received.set(d));
            rt.wake(new_area);
        }
    });
    rt.wake(Damage::Full);
    assert_eq!(received.get(), new_area);
}

#[test]
fn disposed_effects_are_released_before_their_long_lived_scope() {
    let rt = Runtime::new();
    let scope = rt.scope();
    let signal = rt.signal(1);
    rt.batch(|| {
        for i in 0..100 {
            let value = signal.clone();
            let effect = scope.effect(move || {
                value.get();
            });
            signal.set(i);
            effect.dispose();
            assert!(effect.0.upgrade().is_none());
        }
    });
    assert!(signal.source.observers.borrow().is_empty());
}

#[test]
fn nested_dispatch_on_another_runtime_does_not_capture_the_callers_dependencies() {
    let left = Runtime::new();
    let right = Runtime::new();
    let left_scope = left.scope();
    let right_scope = right.scope();
    let trigger = left.signal(1);
    let nested = right.signal(0);
    let unrelated = left.signal(0);
    let runs = Rc::new(Cell::new(0));
    right_scope.effect({
        let (nested, unrelated) = (nested.clone(), unrelated.clone());
        move || {
            nested.get();
            unrelated.get();
        }
    });
    left_scope.effect({
        let (runs, trigger) = (runs.clone(), trigger.clone());
        move || {
            runs.set(runs.get() + 1);
            nested.set(trigger.get());
        }
    });
    unrelated.set(7);
    assert_eq!(runs.get(), 1);
    trigger.set(2);
    assert_eq!(runs.get(), 2);
}

#[test]
fn branch_switch_releases_old_dependencies() {
    let rt = Runtime::new();
    let owner = rt.scope();
    let use_a = rt.signal(true);
    let a = rt.signal(1);
    let b = rt.signal(2);
    let log = Rc::new(RefCell::new(Vec::new()));
    owner.effect({
        let (use_a, a, b, log) = (use_a.clone(), a.clone(), b.clone(), log.clone());
        move || {
            log.borrow_mut()
                .push(if use_a.get() { a.get() } else { b.get() })
        }
    });
    assert!(!a.set(1));
    b.set(3);
    use_a.set(false);
    a.set(5);
    b.update(|n| *n += 1);
    assert_eq!(&*log.borrow(), &[1, 3, 4]);
    assert!(a.source.observers.borrow().is_empty());
}

#[test]
fn memo_cuts_off_unchanged_work_and_pulls_fresh_values_inside_a_batch() {
    let rt = Runtime::new();
    let owner = rt.scope();
    let n = rt.signal(10);
    let parity = owner.memo({
        let n = n.clone();
        move || n.get() % 2
    });
    let log = Rc::new(RefCell::new(Vec::new()));
    owner.effect({
        let (log, parity) = (log.clone(), parity.clone());
        move || log.borrow_mut().push(parity.get())
    });
    n.set(12);
    rt.batch(|| {
        n.set(13);
        assert_eq!(parity.peek(), 1);
        rt.batch(|| {
            n.set(15);
        });
        assert_eq!(&*log.borrow(), &[0]);
    });
    assert_eq!(&*log.borrow(), &[0, 1]);
    drop(owner);
    n.set(22);
    assert_eq!(parity.peek(), 1);
}

#[test]
fn diamond_graph_delivers_one_consistent_snapshot() {
    let rt = Runtime::new();
    let owner = rt.scope();
    let n = rt.signal(1);
    let x = owner.memo({
        let n = n.clone();
        move || n.get() + 1
    });
    let y = owner.memo({
        let n = n.clone();
        move || n.get() * 3
    });
    let sum = owner.memo(move || x.get() + y.get());
    let log = Rc::new(RefCell::new(Vec::new()));
    owner.effect({
        let (log, n) = (log.clone(), n.clone());
        move || log.borrow_mut().push((n.get(), sum.get()))
    });
    n.set(2);
    rt.batch(|| {
        n.set(3);
        n.set(4);
    });
    assert_eq!(&*log.borrow(), &[(1, 5), (2, 9), (4, 17)]);
}

#[test]
fn bind_ignores_sink_reads_and_duplicate_results() {
    let rt = Runtime::new();
    let owner = rt.scope();
    let input = rt.signal(3);
    let unrelated = rt.signal(5);
    let writes = rt.signal(0);
    let reads = rt.signal(0);
    let token = owner.bind(
        {
            let (s, u, reads) = (input.clone(), unrelated.clone(), reads.clone());
            move || {
                reads.update(|v| *v += 1);
                let _ = u.peek();
                s.get() / 2
            }
        },
        {
            let (writes, unrelated) = (writes.clone(), unrelated.clone());
            move |v| {
                writes.set(unrelated.get() + v);
            }
        },
    );
    unrelated.set(10);
    assert_eq!(reads.peek(), 1);
    input.set(2);
    assert_eq!(writes.peek(), 6);
    input.set(4);
    assert_eq!(writes.peek(), 12);
    token.dispose();
    input.set(6);
    assert_eq!(writes.peek(), 12);
    assert!(input.source.observers.borrow().is_empty());
}

#[test]
fn drop_cancels_queued_callbacks_before_lifo_cleanup() {
    let rt = Runtime::new();
    let owner = rt.scope();
    let n = rt.signal(0);
    let log = Rc::new(RefCell::new(Vec::new()));
    owner.effect({
        let (n, log) = (n.clone(), log.clone());
        move || log.borrow_mut().push(n.get())
    });
    for i in 1..=2 {
        let (n, log) = (n.clone(), log.clone());
        owner.on_cleanup(move || {
            log.borrow_mut().push(i);
            n.set(100 + i);
        });
    }
    rt.batch(|| {
        n.set(11);
        drop(owner);
    });
    assert_eq!(&*log.borrow(), &[0, 2, 1]);
    assert!(n.source.observers.borrow().is_empty());
}

#[test]
fn nested_effect_writes_are_queued_not_recursive() {
    let rt = Runtime::new();
    let owner = rt.scope();
    let n = rt.signal(0);
    let log = Rc::new(RefCell::new(Vec::new()));
    owner.effect({
        let (n, log) = (n.clone(), log.clone());
        move || {
            let mut log = log.borrow_mut();
            let value = n.get();
            log.push(value);
            if value < 3 {
                n.set(value + 1);
            }
        }
    });
    assert_eq!(&*log.borrow(), &[0, 1, 2, 3]);
}

#[test]
fn an_effect_can_dispose_its_scope_mid_callback() {
    let rt = Runtime::new();
    let owner = Rc::new(rt.scope());
    let n = rt.signal(0);
    let later = rt.signal(0);
    owner.effect({
        let (weak, n, later) = (Rc::downgrade(&owner), n.clone(), later.clone());
        move || {
            if n.get() == 1 {
                weak.upgrade().unwrap().dispose();
                later.get();
            }
        }
    });
    n.set(1);
    assert!(later.source.observers.borrow().is_empty());
    assert!(n.source.observers.borrow().is_empty());
}

#[test]
fn runtimes_have_independent_tracking_and_batch_queues() {
    let first = Runtime::new();
    let second = Runtime::new();
    let owner = first.scope();
    let n = second.signal(1);
    let local = first.signal(3);
    let result = first.signal(0);
    owner.effect({
        let (n, local, result) = (n.clone(), local.clone(), result.clone());
        move || {
            result.set(local.get() + n.get());
        }
    });
    n.set(2);
    assert_eq!(result.peek(), 4);
    second.batch(|| {
        local.set(5);
        assert_eq!(result.peek(), 7);
    });
}

#[test]
fn panic_cancels_its_own_subscription_and_restores_tracking() {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let rt = Runtime::new();
    let scope = rt.scope();
    let n = rt.signal(0);
    let output = rt.signal(0);
    scope.effect({
        let n = n.clone();
        move || assert_eq!(n.get(), 0, "failed effect")
    });
    scope.bind(
        {
            let n = n.clone();
            move || n.get()
        },
        {
            let output = output.clone();
            move |v| {
                output.set(v);
            }
        },
    );
    let fail = catch_unwind(AssertUnwindSafe(|| n.set(1)));
    assert!(fail.is_err());
    n.set(2);
    assert_eq!(output.get(), 2);
    assert_eq!(n.source.observers.borrow().len(), 1);
}

#[test]
fn feedback_loop_is_stopped_before_it_can_affect_other_updates() {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let rt = Runtime::new();
    let scope = rt.scope();
    let n = rt.signal(false);
    let fail = catch_unwind(AssertUnwindSafe(|| {
        let n = n.clone();
        scope.effect(move || {
            n.set(!n.get());
        });
    }));
    assert!(fail.is_err());
    assert!(n.source.observers.borrow().is_empty());
    assert!(n.set(!n.peek()));
}

#[test]
fn wake_requires_a_live_consumer_and_coalesces_an_entire_turn() {
    let rt = Runtime::new();
    let n = rt.signal(0);
    let wakes = Rc::new(Cell::new(0));
    rt.set_waker({
        let wakes = wakes.clone();
        move || wakes.set(wakes.get() + 1)
    });
    n.set(1);
    let owner = rt.scope();
    owner.bind(
        {
            let n = n.clone();
            move || n.get() / 10
        },
        |_| {},
    );
    n.set(4);
    assert_eq!(wakes.get(), 0);
    owner.effect({
        let n = n.clone();
        move || {
            n.get();
        }
    });
    assert_eq!(wakes.get(), 0);
    rt.batch(|| {
        n.set(15);
        rt.batch(|| {
            n.set(40);
        });
        assert_eq!(wakes.get(), 0);
    });
    assert_eq!(wakes.get(), 1);
    rt.batch(|| {
        n.set(30);
        drop(owner);
    });
    n.set(25);
    assert_eq!(wakes.get(), 1);
}

#[test]
fn wake_may_continue_work_and_disconnect_without_recursive_wakes() {
    let rt = Runtime::new();
    let n = rt.signal(0);
    let owner = rt.scope();
    let observed = rt.signal(0);
    owner.bind(
        {
            let n = n.clone();
            move || n.get()
        },
        {
            let observed = observed.clone();
            move |value| {
                observed.set(value);
            }
        },
    );
    let wakes = Rc::new(Cell::new(0));
    rt.set_waker({
        let target = Rc::downgrade(&rt.0);
        let wakes = wakes.clone();
        let n = n.clone();
        move || {
            wakes.set(wakes.get() + 1);
            n.set(2);
            Runtime(target.upgrade().unwrap()).clear_waker();
        }
    });
    n.set(1);
    assert_eq!(observed.peek(), 2);
    n.set(3);
    assert_eq!(observed.peek(), 3);
    assert_eq!(wakes.get(), 1);
}
