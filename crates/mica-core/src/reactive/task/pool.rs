//! A process-wide queue shared by one-shot tasks and reactive resources. The
//! UI never waits for a worker, including when workers are blocked on I/O.
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Mutex, OnceLock,
        mpsc::{SyncSender, sync_channel},
    },
    thread,
};

type Work = Box<dyn FnOnce() + Send>;

fn workers(count: usize, backlog: usize) -> SyncSender<Work> {
    let (tx, rx) = sync_channel::<Work>(backlog);
    let rx = Arc::new(Mutex::new(rx));
    for i in 0..count {
        let rx = rx.clone();
        // If all spawns fail, the receiver is dropped and try_send rejects work.
        let _ = thread::Builder::new()
            .name(format!("mica-worker-{i}"))
            .spawn(move || {
                loop {
                    let next = rx.lock().unwrap().recv();
                    let Ok(job) = next else { break };
                    // A misbehaving custom wake callback must not kill the worker.
                    let _ = catch_unwind(AssertUnwindSafe(job));
                }
            });
    }
    tx
}

pub(super) fn submit(work: impl FnOnce() + Send + 'static) -> bool {
    static POOL: OnceLock<SyncSender<Work>> = OnceLock::new();
    let pool = POOL.get_or_init(|| {
        let count = thread::available_parallelism()
            .map_or(2, usize::from)
            .clamp(2, 4);
        workers(count, 128)
    });
    pool.try_send(Box::new(work)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::mpsc::{TrySendError, channel},
        time::Duration,
    };

    #[test]
    fn concurrency_and_backlog_are_bounded_without_blocking_submission() {
        let pool = workers(2, 2);
        let (send, receive) = channel();
        let mut release = Vec::new();
        for _ in 0..2 {
            let started = send.clone();
            let (tx, rx) = channel();
            release.push(tx);
            pool.try_send(Box::new(move || {
                started.send(()).unwrap();
                rx.recv().unwrap();
            }))
            .unwrap();
        }
        let timeout = Duration::from_secs(5);
        for _ in 0..2 {
            receive.recv_timeout(timeout).unwrap();
        }
        for _ in 0..2 {
            let completed = send.clone();
            pool.try_send(Box::new(move || completed.send(()).unwrap()))
                .unwrap();
        }
        assert!(matches!(
            pool.try_send(Box::new(|| {})),
            Err(TrySendError::Full(_))
        ));
        assert!(receive.try_recv().is_err());
        release.pop().unwrap().send(()).unwrap();
        for _ in 0..2 {
            receive.recv_timeout(timeout).unwrap();
        }
        release.pop().unwrap().send(()).unwrap();
    }
}
