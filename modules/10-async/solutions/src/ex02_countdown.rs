//! # ex02 — `CountdownFuture`: returning `Pending` correctly
//!
//! **Difficulty:** ★★
//!
//! **Goal:** a future that returns `Poll::Pending` `n` times and then `Poll::Ready("liftoff")`.
//! The catch: every `Pending` must be paired with a promise to wake. Here nothing external
//! will ever happen, so the future must wake *itself* (`cx.waker().wake_by_ref()`) before
//! returning `Pending`, otherwise a real executor would never poll it again.
//!
//! **Concepts:** the "Pending implies a wake was arranged" rule, `wake_by_ref` vs `wake`,
//! fused futures (`is_terminated`), counting polls.
//!
//! **Hints (progressive):**
//! 1. Fields: `remaining: u32`, `polls: u32`, `done: bool`.
//! 2. `CountdownFuture` is made of plain integers, so it is `Unpin` automatically and
//!    `self.remaining -= 1` just works through `Pin<&mut Self>`.
//! 3. `wake_by_ref()` avoids cloning the waker (`cx.waker().clone().wake()` works but costs a
//!    clone: for an `Arc`-based waker that is an atomic increment).
//!
//! **Run:** `cargo test -p m10-exercises ex02`

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

/// Becomes ready after returning `Pending` exactly `n` times.
#[derive(Debug)]
pub struct CountdownFuture {
    remaining: u32,
    polls: u32,
    done: bool,
}

impl CountdownFuture {
    pub fn new(n: u32) -> Self {
        CountdownFuture {
            remaining: n,
            polls: 0,
            done: false,
        }
    }

    /// How many times `poll` has been called so far.
    pub fn polls(&self) -> u32 {
        self.polls
    }

    /// `true` once the future has returned `Ready` (like `futures::future::FusedFuture`).
    pub fn is_terminated(&self) -> bool {
        self.done
    }
}

impl Future for CountdownFuture {
    type Output = &'static str;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        assert!(!self.done, "CountdownFuture polled after completion");
        self.polls += 1;
        if self.remaining == 0 {
            self.done = true;
            Poll::Ready("liftoff")
        } else {
            self.remaining -= 1;
            // We are "waiting" on nothing, so we must schedule our own re-poll. Forgetting this
            // line is the #1 hand-written-future bug: the task silently hangs forever.
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{Wake, Waker};

    /// A waker that counts how many times it was woken.
    struct CountingWaker(AtomicUsize);
    impl Wake for CountingWaker {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn counting() -> (Arc<CountingWaker>, Waker) {
        let c = Arc::new(CountingWaker(AtomicUsize::new(0)));
        (c.clone(), Waker::from(c))
    }

    #[test]
    fn zero_is_ready_immediately_without_waking() {
        let (count, waker) = counting();
        let mut cx = Context::from_waker(&waker);
        let mut f = CountdownFuture::new(0);
        assert_eq!(Pin::new(&mut f).poll(&mut cx), Poll::Ready("liftoff"));
        assert_eq!(count.0.load(Ordering::SeqCst), 0);
        assert_eq!(f.polls(), 1);
        assert!(f.is_terminated());
    }

    #[test]
    fn three_pendings_then_ready_and_one_wake_per_pending() {
        let (count, waker) = counting();
        let mut cx = Context::from_waker(&waker);
        let mut f = CountdownFuture::new(3);
        for i in 1..=3 {
            assert_eq!(Pin::new(&mut f).poll(&mut cx), Poll::Pending);
            assert_eq!(count.0.load(Ordering::SeqCst), i, "must wake before each Pending");
            assert!(!f.is_terminated());
        }
        assert_eq!(Pin::new(&mut f).poll(&mut cx), Poll::Ready("liftoff"));
        assert_eq!(count.0.load(Ordering::SeqCst), 3);
        assert_eq!(f.polls(), 4);
    }

    #[test]
    #[should_panic(expected = "after completion")]
    fn polling_after_completion_panics() {
        let (_c, waker) = counting();
        let mut cx = Context::from_waker(&waker);
        let mut f = CountdownFuture::new(0);
        let _ = Pin::new(&mut f).poll(&mut cx);
        let _ = Pin::new(&mut f).poll(&mut cx);
    }

    #[test]
    fn works_inside_async_block() {
        let fut = async {
            let a = CountdownFuture::new(2).await;
            let b = CountdownFuture::new(1).await;
            format!("{a}-{b}")
        };
        // Poll manually with a noop waker: 2 + 1 Pendings, then Ready on the 4th poll.
        let mut fut = std::pin::pin!(fut);
        let mut cx = Context::from_waker(Waker::noop());
        let mut polls = 0;
        let out = loop {
            polls += 1;
            if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
                break v;
            }
        };
        assert_eq!(out, "liftoff-liftoff");
        assert_eq!(polls, 4);
    }
}
