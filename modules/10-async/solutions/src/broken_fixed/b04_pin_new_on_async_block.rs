//! b04 — E0277: an `async` block "cannot be unpinned".
//!
//! **Why it fails:** `Pin::new(&mut x)` is the *safe* constructor, so it only accepts `T: Unpin`
//! (types for which pinning is meaningless). Compiler-generated async state machines are
//! `!Unpin` because they may contain references into themselves (a local borrowed across an
//! `.await`). `std::future::Ready<T>` is a plain struct and is `Unpin`.
//!
//! **Fix 1:** `let mut fut = pin!(async { .. });` pins it in this stack frame (zero cost; the
//! original binding is shadowed, so it can never be moved again).
//! **Fix 2:** `Box::pin(async { .. })` pins it on the heap (one allocation; can be returned or
//! stored, and `Pin<Box<_>>` is itself `Unpin`).

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

pub fn poll_once() -> Poll<u32> {
    let mut fut = pin!(async {
        let x = std::future::ready(5).await;
        x * 2
    });
    let mut cx = Context::from_waker(Waker::noop());
    fut.as_mut().poll(&mut cx)
}

// clippy::unnecessary_box_pin would (rightly) suggest `pin!` here: Box::pin is only worth its
// allocation when the pinned future must outlive this frame. Shown for comparison.
#[allow(clippy::unnecessary_box_pin)]
pub fn poll_once_boxed() -> Poll<u32> {
    let mut fut = Box::pin(async {
        let x = std::future::ready(5).await;
        x * 2
    });
    let mut cx = Context::from_waker(Waker::noop());
    fut.as_mut().poll(&mut cx)
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_ready() {
        assert_eq!(super::poll_once(), std::task::Poll::Ready(10));
        assert_eq!(super::poll_once_boxed(), std::task::Poll::Ready(10));
    }
}
