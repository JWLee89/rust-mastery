//! b02 — `std::sync::MutexGuard` held across `.await` makes the future `!Send`.
//!
//! **Why it fails:** every local that is alive at an `.await` becomes a field of the state
//! machine. `MutexGuard` is `!Send` (on some platforms a mutex must be unlocked by the thread that
//! locked it), so the whole future is `!Send`, and `tokio::spawn` (here `require_send`) rejects it.
//! Even on a single thread it would be a bug: the lock stays held while the task is suspended, so
//! every other task touching the mutex blocks its *thread*, and a deadlock is one `.await` away.
//!
//! **Fix:** scope the guard so it is dropped before the `.await`. Do the critical section
//! synchronously, copy out what you need, then await. This is preferred over
//! `tokio::sync::Mutex` because a std mutex is cheaper and the critical section never needs to
//! await. Reach for an async mutex only when you truly must hold the lock across an await
//! (e.g. guarding an I/O resource). `clippy::await_holding_lock` catches the broken pattern.

use std::future::Future;
use std::sync::{Arc, Mutex};

fn require_send<F: Future + Send + 'static>(f: F) -> F {
    f
}

async fn yield_now() {}

pub fn bump(counter: Arc<Mutex<u64>>) -> impl Future<Output = u64> {
    require_send(async move {
        let value = {
            let mut guard = counter.lock().unwrap();
            *guard += 1;
            *guard
        }; // guard dropped here: not part of the state machine across the await
        yield_now().await;
        value
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bumps() {
        let c = Arc::new(Mutex::new(41));
        assert_eq!(super::super::drive(bump(c.clone())), 42);
        assert_eq!(*c.lock().unwrap(), 42);
    }
}
