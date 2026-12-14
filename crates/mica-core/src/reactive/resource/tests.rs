use super::*;
use std::{
    cell::Cell,
    sync::mpsc::{Receiver, channel},
    time::Duration,
};

const TIMEOUT: Duration = Duration::from_secs(5);

#[test]
fn offscreen_host_delivers_a_completion_to_the_declarative_tree_without_polling_in_the_view() {
    use crate::{Element, testing::TestApp, uia::Kind};
    let (tx, rx) = channel();
    let mut host = TestApp::with_model(
        200.,
        44.,
        None,
        move |model, env| {
            let (_, item) = model.get_or_insert_with(|| {
                let scope = env.runtime.scope();
                let wake = tx.clone();
                env.runtime.set_task_waker(move || wake.send(()).unwrap());
                let item = scope.resource::<u8, ()>();
                (scope, item)
            });
            let item = item.clone();
            Element::<u8>::observe(
                "resource",
                move || item.state(),
                |state| {
                    let action = match *state {
                        ResourceState::Ready(value) => value,
                        _ => 0,
                    };
                    Element::interactive(action, "Result", Kind::Button, |_, _, _, _| {})
                },
            )
        },
        |_, _| false,
    );
    host.model.as_ref().unwrap().1.load(|_| Ok(42));
    rx.recv_timeout(TIMEOUT).unwrap();
    assert!(host.refresh());
    assert_eq!(host.click(40., 20.), Some(42));
}

fn runtime() -> (Runtime, Receiver<()>) {
    let rt = Runtime::new();
    let (tx, rx) = channel();
    rt.set_task_waker(move || {
        let _ = tx.send(());
    });
    (rt, rx)
}

#[test]
fn installing_or_replacing_a_frame_callback_preserves_worker_notifications() {
    let (rt, wake) = runtime();
    let owner = rt.scope();
    let item = owner.resource::<u8, ()>();
    for value in [7, 9] {
        rt.set_waker(|| {});
        assert!(item.load(move |_| Ok(value)));
        wake.recv_timeout(TIMEOUT).unwrap();
        assert_eq!(rt.drain_tasks(), 1);
        assert_eq!(*item.state(), ResourceState::Ready(value));
    }
}

#[test]
fn publishes_non_clone_payloads_on_the_ui_thread_and_can_retry_after_errors() {
    let (rt, wake) = runtime();
    let owner = rt.scope();
    let file = owner.resource::<String, std::io::Error>();
    let ui = std::thread::current().id();
    let changes = Rc::new(Cell::new(0));
    owner.effect({
        let changes = changes.clone();
        let file = file.clone();
        move || {
            assert_eq!(std::thread::current().id(), ui);
            let _state = file.state();
            changes.set(changes.get() + 1);
        }
    });
    assert!(matches!(*file.state(), ResourceState::Idle));
    assert!(file.load(|_| Err(std::io::Error::other("locked"))));
    wake.recv_timeout(TIMEOUT).unwrap();
    assert!(matches!(*file.state(), ResourceState::Loading));
    assert_eq!(rt.drain_tasks(), 1);
    assert!(matches!(&*file.state(),ResourceState::Error(e) if e.to_string()=="locked"));
    assert!(file.load(move |_| {
        assert_ne!(std::thread::current().id(), ui);
        Ok(String::from("retry"))
    }));
    wake.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(rt.drain_tasks(), 1);
    assert!(matches!(&*file.state(),ResourceState::Ready(s) if s=="retry"));
    assert_eq!(changes.get(), 5);
}

#[test]
fn disposal_invalidates_queued_results_and_prevents_restarting_retained_handles() {
    let (rt, wake) = runtime();
    let owner = rt.scope();
    let item = owner.resource::<u8, ()>();
    item.load(|_| Ok(1));
    wake.recv_timeout(TIMEOUT).unwrap();
    owner.dispose();
    assert!(!item.load(|_| Ok(2)));
    assert_eq!(rt.drain_tasks(), 0);
    assert_eq!(*item.state(), ResourceState::Cancelled);
    let closed = owner.resource::<u8, ()>();
    assert!(!closed.load(|_| Ok(9)));
    assert_eq!(*closed.state(), ResourceState::Idle);
}

#[test]
fn stale_notifications_never_publish_old_results_or_clear_the_new_request() {
    let (rt, wake) = runtime();
    let owner = rt.scope();
    let item = owner.resource::<u8, &str>();
    item.load(|_| Ok(1));
    wake.recv_timeout(TIMEOUT).unwrap();
    let (tx, rx) = channel();
    item.load(move |_| {
        rx.recv_timeout(TIMEOUT).unwrap();
        Err("new")
    });
    assert_eq!(rt.drain_tasks(), 0);
    assert_eq!(*item.state(), ResourceState::Loading);
    tx.send(()).unwrap();
    wake.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(rt.drain_tasks(), 1);
    assert_eq!(*item.state(), ResourceState::Error("new"));
}

#[test]
fn cancelling_a_running_worker_signals_it_and_drops_its_late_result() {
    let (rt, wake) = runtime();
    let owner = rt.scope();
    let item = owner.resource::<u8, ()>();
    let (tx, rx) = channel();
    let (release, wait) = channel();
    item.load(move |token| {
        tx.send(token.clone()).unwrap();
        wait.recv_timeout(TIMEOUT).unwrap();
        tx.send(token).unwrap();
        Ok(9)
    });
    let token = rx.recv_timeout(TIMEOUT).unwrap();
    assert!(!token.is_cancelled());
    item.cancel();
    release.send(()).unwrap();
    assert!(rx.recv_timeout(TIMEOUT).unwrap().is_cancelled());
    assert_eq!(*item.state(), ResourceState::Cancelled);
    assert!(wake.try_recv().is_err());
    assert_eq!(rt.drain_tasks(), 0);
}

#[test]
fn a_panicked_load_finishes_and_a_new_load_can_succeed() {
    let (rt, wake) = runtime();
    let owner = rt.scope();
    let item = owner.resource::<u8, ()>();
    item.load(|_| panic!("failed worker"));
    wake.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(rt.drain_tasks(), 1);
    assert_eq!(*item.state(), ResourceState::Panicked);
    item.load(|_| Ok(2));
    wake.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(rt.drain_tasks(), 1);
    assert_eq!(*item.state(), ResourceState::Ready(2));
}

#[test]
fn a_detached_host_can_reattach_without_losing_a_completion() {
    let (rt, wake) = runtime();
    let owner = rt.scope();
    let item = owner.resource::<u8, ()>();
    item.load(|_| Ok(3));
    wake.recv_timeout(TIMEOUT).unwrap();
    rt.clear_waker();
    let (tx, rx) = channel();
    rt.set_task_waker(move || tx.send(()).unwrap());
    rx.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(rt.drain_tasks(), 1);
    assert_eq!(*item.state(), ResourceState::Ready(3));
    item.load(|_| Ok(4));
    rx.recv_timeout(TIMEOUT).unwrap();
    drop(item);
    assert_eq!(rt.drain_tasks(), 0);
}
