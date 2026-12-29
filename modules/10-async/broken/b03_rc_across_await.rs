// Make it compile: a task that logs names after an await point.
// Run: rustc --edition 2024 --crate-type lib broken/b03_rc_across_await.rs
// Expected error: "future cannot be sent between threads safely" — `Rc<String>` is `!Send`
// and lives across the `.await`, so it becomes a field of the state machine.
// Goal: two fixes: (a) `Arc`; (b) keep `Rc` but end its lifetime before the `.await`.

use std::future::Future;
use std::rc::Rc;

fn require_send<F: Future + Send + 'static>(f: F) -> F {
    f
}

async fn flush() {}

pub fn task(name: String) -> impl Future<Output = usize> {
    require_send(async move {
        let shared = Rc::new(name);
        let len = shared.len();
        flush().await;
        len + shared.len()
    })
}
