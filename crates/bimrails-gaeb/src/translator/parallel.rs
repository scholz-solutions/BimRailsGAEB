//! Runs two computations on scoped threads when the `parallel` feature is enabled.
//! Without the feature, both run in sequence on the calling thread.

use std::thread;

fn joined<T>(worker: thread::ScopedJoinHandle<'_, T>) -> T {
    worker
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

pub(super) fn both<T: Send, U>(worker: impl Fn() -> T + Sync, local: impl FnOnce() -> U) -> (T, U) {
    if !cfg!(feature = "parallel") {
        return (worker(), local());
    }
    thread::scope(|scope| {
        let handle = thread::Builder::new().spawn_scoped(scope, &worker);
        let value = local();
        (handle.map_or_else(|_| worker(), joined), value)
    })
}
