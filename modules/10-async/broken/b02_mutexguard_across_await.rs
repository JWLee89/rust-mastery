// Make it compile: `bump` increments a shared counter, then yields to other tasks.
// Run: rustc --edition 2024 --crate-type lib broken/b02_mutexguard_across_await.rs
// Expected error: "future cannot be sent between threads safely" — `MutexGuard<'_, u64>` is
// `!Send` and is held across an `.await`. (`require_send` stands in for `tokio::spawn`, which
// demands `F: Future + Send + 'static`.)
// Goal: fix it WITHOUT switching to an async mutex. Why is that the preferred fix here?

use std::future::Future;
use std::sync::{Arc, Mutex};

fn require_send<F: Future + Send + 'static>(f: F) -> F {
    f
}

async fn yield_now() {}

pub fn bump(counter: Arc<Mutex<u64>>) -> impl Future<Output = u64> {
    require_send(async move {
        let mut guard = counter.lock().unwrap();
        *guard += 1;
        yield_now().await;
        *guard
    })
}
