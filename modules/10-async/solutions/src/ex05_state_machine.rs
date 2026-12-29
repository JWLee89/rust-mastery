//! # ex05 — Desugar an `async fn` into a hand-written state machine
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** the compiler turns `compute` (below) into an anonymous enum with one variant per
//! suspension point, plus a `poll` that resumes from whichever variant it is in. Write that enum
//! (`Compute`) and its `Future` impl by hand. It must behave *identically*: same output, same
//! number of polls, same "panic if polled after completion" behaviour.
//!
//! ```text
//!            poll                   poll (x ready)                 poll (y ready)
//!  Start ──────────────► AwaitingX ──────────────► AwaitingY ──────────────► Done
//!  {base}   create fut   {fut}      doubled = x*2  {doubled, fut}  return
//!                                   create fut                     doubled + y
//! ```
//!
//! **Concepts:** async fn = state machine, locals that live across `.await` become fields of a
//! variant, locals that don't never enter the future, `loop { match }` to fall through states
//! within one `poll`, `std::mem::replace` to move out of `&mut self`.
//!
//! **Hints (progressive):**
//! 1. Variants: `Start { base }`, `AwaitingX { fut: Delay }`, `AwaitingY { doubled, fut: Delay }`, `Done`.
//! 2. `Delay` is `Unpin` (plain integers), so `Compute` is `Unpin` and you may use
//!    `let this = self.get_mut();` then `match this { ... }` freely.
//! 3. When a child returns `Pending`, return `Pending` immediately (the child already arranged
//!    the wake-up). When it returns `Ready`, assign the next state and `continue` the loop:
//!    the real state machine does NOT return to the executor between states.
//! 4. Note `x` itself is not stored in `AwaitingY`: only `doubled` is used after the 2nd await.
//!
//! **Run:** `cargo test -p m10-exercises ex05`

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

/// Leaf future (provided): ready with `value` after returning `Pending` `polls` times.
#[derive(Debug)]
pub struct Delay {
    value: u32,
    remaining: u32,
}

/// Creates a [`Delay`].
pub fn delayed(value: u32, polls: u32) -> Delay {
    Delay {
        value,
        remaining: polls,
    }
}

impl Future for Delay {
    type Output = u32;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
        if self.remaining == 0 {
            Poll::Ready(self.value)
        } else {
            self.remaining -= 1;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

/// The async fn we are desugaring (provided). Your `Compute` must match it exactly.
pub async fn compute(base: u32) -> u32 {
    let x = delayed(base, 1).await;
    let doubled = x * 2;
    let y = delayed(doubled + 1, 2).await;
    doubled + y
}

/// Hand-written equivalent of `compute(base)`.
#[derive(Debug)]
pub enum Compute {
    /// Created but never polled: just the arguments (this is why futures are lazy).
    Start { base: u32 },
    /// Suspended at the first `.await`.
    AwaitingX { fut: Delay },
    /// Suspended at the second `.await`; `doubled` lives across it, so it is stored here.
    AwaitingY { doubled: u32, fut: Delay },
    /// Returned `Ready`. Polling again panics, like the compiler-generated future.
    Done,
}

impl Compute {
    pub fn new(base: u32) -> Self {
        Compute::Start { base }
    }
}

impl Future for Compute {
    type Output = u32;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
        // Every field is `Unpin`, so `Compute: Unpin` and un-pinning is safe and free.
        let this = self.get_mut();
        loop {
            match this {
                Compute::Start { base } => {
                    // Code before the first `.await` runs on the FIRST poll, not at creation.
                    *this = Compute::AwaitingX {
                        fut: delayed(*base, 1),
                    };
                }
                Compute::AwaitingX { fut } => {
                    // `.await` = poll the child; on Pending, propagate Pending.
                    let x = match Pin::new(fut).poll(cx) {
                        Poll::Ready(x) => x,
                        Poll::Pending => return Poll::Pending,
                    };
                    let doubled = x * 2;
                    *this = Compute::AwaitingY {
                        doubled,
                        fut: delayed(doubled + 1, 2),
                    };
                }
                Compute::AwaitingY { doubled, fut } => {
                    let y = match Pin::new(fut).poll(cx) {
                        Poll::Ready(y) => y,
                        Poll::Pending => return Poll::Pending,
                    };
                    let out = *doubled + y;
                    *this = Compute::Done;
                    return Poll::Ready(out);
                }
                Compute::Done => panic!("`async fn` resumed after completion"),
            }
        }
    }
}

// Alternative approaches: `std::mem::replace(this, Compute::Done)` then `match` by value is
// handy when a state owns something you must MOVE into the next state (e.g. a `String`).
// The compiler's real generator also keeps every awaited child future *inline* in the enum
// (no boxing), which is why `size_of_val(&compute(1))` is a small constant.

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::pin;
    use std::task::Waker;

    fn drive<F: Future>(fut: F) -> (F::Output, usize) {
        let mut fut = pin!(fut);
        let mut cx = Context::from_waker(Waker::noop());
        let mut polls = 0;
        loop {
            polls += 1;
            if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
                return (v, polls);
            }
        }
    }

    #[test]
    fn same_output_as_async_fn() {
        for base in [0, 1, 5, 100, 12345] {
            assert_eq!(drive(Compute::new(base)).0, drive(compute(base)).0, "base={base}");
        }
    }

    #[test]
    fn known_values() {
        // base=5: x=5, doubled=10, y=11 → 21
        assert_eq!(drive(Compute::new(5)).0, 21);
        assert_eq!(drive(Compute::new(0)).0, 1);
    }

    #[test]
    fn same_number_of_polls_as_async_fn() {
        // 1 Pending from the first Delay, 2 from the second, then Ready: 4 polls.
        assert_eq!(drive(Compute::new(3)).1, 4);
        assert_eq!(drive(compute(3)).1, 4);
    }

    #[test]
    fn creating_does_not_run_anything() {
        let c = Compute::new(9);
        assert!(matches!(c, Compute::Start { base: 9 }));
    }

    #[test]
    fn states_progress_as_expected() {
        let mut c = Compute::new(2);
        let mut cx = Context::from_waker(Waker::noop());
        assert!(Pin::new(&mut c).poll(&mut cx).is_pending());
        assert!(matches!(c, Compute::AwaitingX { .. }));
        assert!(Pin::new(&mut c).poll(&mut cx).is_pending());
        assert!(matches!(c, Compute::AwaitingY { doubled: 4, .. }));
        assert!(Pin::new(&mut c).poll(&mut cx).is_pending());
        assert_eq!(Pin::new(&mut c).poll(&mut cx), Poll::Ready(9));
        assert!(matches!(c, Compute::Done));
    }

    #[test]
    #[should_panic(expected = "resumed after completion")]
    fn polling_after_done_panics() {
        let mut c = Compute::new(1);
        let mut cx = Context::from_waker(Waker::noop());
        while Pin::new(&mut c).poll(&mut cx).is_pending() {}
        let _ = Pin::new(&mut c).poll(&mut cx);
    }

    #[test]
    fn compute_is_unpin_and_small() {
        fn assert_unpin<T: Unpin>(_: &T) {}
        let c = Compute::new(1);
        assert_unpin(&c);
        assert!(std::mem::size_of::<Compute>() <= 16);
    }
}
