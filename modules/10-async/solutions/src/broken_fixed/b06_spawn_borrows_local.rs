//! b06 — E0373: async block may outlive the current function, but it borrows `config`.
//!
//! **Why it fails:** a non-`move` async block captures `config` by reference. `spawn` requires
//! `'static`: the task is owned by the runtime and may run after `start` has returned and
//! `config` has been freed.
//!
//! **Fix:** `async move { .. }` so the task owns the `String`. If many tasks need the same
//! data, wrap it in `Arc<str>`/`Arc<Config>` and clone the `Arc` into each task (a refcount
//! bump, not a deep copy). Scoped async tasks that borrow from the parent (like
//! `std::thread::scope`) are not available in safe async Rust, because a future can be leaked
//! (`mem::forget`) without running its destructor.

use std::future::Future;
use std::sync::Arc;

fn spawn<F: Future + Send + 'static>(f: F) -> F {
    f
}

pub fn start() -> impl Future<Output = usize> {
    let config = String::from("port=8080");
    spawn(async move { config.len() })
}

pub fn start_many(n: usize) -> Vec<impl Future<Output = usize>> {
    let config: Arc<str> = Arc::from("port=8080");
    (0..n)
        .map(|_| {
            let config = Arc::clone(&config);
            spawn(async move { config.len() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn owns_its_data() {
        assert_eq!(super::super::drive(super::start()), 9);
        let total: usize = super::start_many(3).into_iter().map(super::super::drive).sum();
        assert_eq!(total, 27);
    }
}
