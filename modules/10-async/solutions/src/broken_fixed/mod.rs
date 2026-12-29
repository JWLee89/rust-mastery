//! Fixed versions of the files in `broken/`, each with an explanation of the error and the
//! reasoning behind the fix. They compile (and are tested) as part of the solutions crate.

pub mod b01_await_outside_async;
pub mod b02_mutexguard_across_await;
pub mod b03_rc_across_await;
pub mod b04_pin_new_on_async_block;
pub mod b05_recursive_async_fn;
pub mod b06_spawn_borrows_local;
pub mod b07_dyn_async_trait;
pub mod b08_afit_send_bound;
pub mod b09_pin_escapes_scope;

/// Busy-polls a future with a no-op waker (every future in this folder is immediately ready
/// or self-waking).
#[cfg(test)]
pub(crate) fn drive<F: std::future::Future>(fut: F) -> F::Output {
    use std::task::{Context, Poll, Waker};
    let mut fut = std::pin::pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
    }
}
