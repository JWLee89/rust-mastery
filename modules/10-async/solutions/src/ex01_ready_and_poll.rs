//! # ex01 — Your first `Future` by hand: `Ready`, `Never`, and polling it yourself
//!
//! **Difficulty:** ★ (warmup)
//!
//! **Goal:** implement the two simplest possible futures and a helper that polls a future once,
//! without any runtime. This is the whole contract of async Rust in miniature:
//! `poll` returns `Poll::Ready(value)` exactly once, or `Poll::Pending` ("not yet, I'll wake you").
//!
//! **Concepts:** `Future` trait, `Poll`, `Context`, `Waker::noop()`, `Pin<&mut Self>`,
//! why a manual `impl Unpin` is sound for a type that never pins its fields.
//!
//! **Hints (progressive):**
//! 1. `Ready<T>` stores an `Option<T>` and `take()`s it on the first poll.
//! 2. You need `&mut self.0` from a `Pin<&mut Self>`. That is only allowed if `Self: Unpin`,
//!    and `Ready<T>` is `Unpin` only when `T: Unpin`... unless you write `impl<T> Unpin for Ready<T> {}`.
//!    Why is that sound? (We never hand out a `Pin<&mut T>`, so `T` is never "pinned".)
//! 3. `poll_once`: `Context::from_waker(Waker::noop())`, then `Pin::new(fut).poll(&mut cx)`.
//! 4. `block_on_spin`: `std::pin::pin!(fut)` pins a `!Unpin` future on the stack; then loop on
//!    `fut.as_mut().poll(&mut cx)`.
//!
//! **Run:** `cargo test -p m10-exercises ex01`

use std::future::Future;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

/// A future that is immediately ready with a value (std has `std::future::ready`, same idea).
#[derive(Debug)]
pub struct Ready<T>(Option<T>);

/// Creates a [`Ready`] future.
pub fn ready<T>(value: T) -> Ready<T> {
    Ready(Some(value))
}

// SOUND: `Ready` never creates a `Pin<&mut T>` to its contents ("no structural pinning"),
// so moving a `Ready<T>` around can never move a pinned `T`. std does exactly the same.
impl<T> Unpin for Ready<T> {}

impl<T> Future for Ready<T> {
    type Output = T;

    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
        // `Self: Unpin`, so `Pin<&mut Self>` derefs mutably. Polling after completion is a
        // contract violation; panicking (like std's `Ready`) is the conventional response.
        Poll::Ready(self.0.take().expect("`Ready` polled after completion"))
    }
}

/// A future that never completes (std has `std::future::pending`).
#[derive(Debug, Default)]
pub struct Never;

impl Future for Never {
    type Output = ();

    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
        // Returning `Pending` WITHOUT arranging a wake-up means "never poll me again".
        // That is exactly what we want here — and exactly the bug to avoid everywhere else.
        Poll::Pending
    }
}

/// Polls `fut` exactly once with a waker that does nothing.
pub fn poll_once<F: Future + Unpin>(fut: &mut F) -> Poll<F::Output> {
    let mut cx = Context::from_waker(Waker::noop());
    // `Pin::new` is safe only because `F: Unpin`.
    Pin::new(fut).poll(&mut cx)
}

/// Busy-polls `fut` until it is ready and returns `(output, number_of_polls)`.
///
/// This is the world's worst executor: it burns CPU instead of sleeping until woken. It is
/// still handy in tests for futures that wake themselves immediately. ex03 does it properly.
pub fn block_on_spin<F: Future>(fut: F) -> (F::Output, usize) {
    // `pin!` moves `fut` into a stack slot it then never moves again, giving `Pin<&mut F>`
    // even for `!Unpin` futures such as `async` blocks.
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    let mut polls = 0;
    loop {
        polls += 1;
        // `as_mut()` reborrows `Pin<&mut F>` so we can poll repeatedly without consuming it.
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return (v, polls);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_is_ready_on_first_poll() {
        let mut f = ready(42);
        assert_eq!(poll_once(&mut f), Poll::Ready(42));
    }

    #[test]
    fn ready_works_with_non_copy_values() {
        let mut f = ready(String::from("hi"));
        assert_eq!(poll_once(&mut f), Poll::Ready(String::from("hi")));
    }

    #[test]
    #[should_panic(expected = "after completion")]
    fn ready_panics_if_polled_after_completion() {
        let mut f = ready(1);
        let _ = poll_once(&mut f);
        let _ = poll_once(&mut f);
    }

    #[test]
    fn ready_is_unpin_even_for_non_unpin_payload() {
        fn assert_unpin<T: Unpin>() {}
        assert_unpin::<Ready<std::marker::PhantomPinned>>();
    }

    #[test]
    fn never_stays_pending() {
        let mut f = Never;
        for _ in 0..10 {
            assert_eq!(poll_once(&mut f), Poll::Pending);
        }
    }

    #[test]
    fn block_on_spin_counts_polls_for_ready() {
        assert_eq!(block_on_spin(ready('x')), ('x', 1));
    }

    #[test]
    fn block_on_spin_drives_async_blocks() {
        // An `async` block is `!Unpin`, so this only works because `block_on_spin` pins it.
        let fut = async {
            let a = ready(20).await;
            let b = ready(22).await;
            a + b
        };
        assert_eq!(block_on_spin(fut), (42, 1));
    }

    #[test]
    fn std_ready_agrees() {
        let mut f = std::future::ready(5);
        assert_eq!(poll_once(&mut f), Poll::Ready(5));
    }
}
