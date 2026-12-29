//! # ex03 — `block_on`: a real (tiny) executor that sleeps until woken
//!
//! **Difficulty:** ★★
//!
//! **Goal:** implement `block_on(fut)` that drives a future to completion on the current thread,
//! *parking* the thread while the future is `Pending` and *unparking* it from the waker.
//! No busy loop: a future that waits 50 ms must cost ~0 CPU while waiting.
//!
//! **Concepts:** the `std::task::Wake` trait, `Waker::from(Arc<impl Wake>)`, `thread::park` /
//! `Thread::unpark` (the "token" semantics that make lost wake-ups impossible), `pin!`.
//!
//! **Hints (progressive):**
//! 1. `struct ThreadWaker(std::thread::Thread);` and `impl Wake for ThreadWaker`.
//! 2. `unpark` before `park` is fine: `unpark` stores a token, and the next `park` returns
//!    immediately. That is why there is no race between "future registers waker" and "we park".
//! 3. `park` may also return spuriously; that is harmless because we simply poll again.
//! 4. Implement `wake_by_ref` too, so waking does not need to consume an `Arc` refcount.
//!
//! **Run:** `cargo test -p m10-exercises ex03`

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

/// Waking = unparking the thread that is blocked inside `block_on`.
struct ThreadWaker(Thread);

impl Wake for ThreadWaker {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
    // Default `wake_by_ref` clones the Arc then calls `wake`; overriding saves an atomic RMW pair.
    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}

/// Runs `fut` to completion on the current thread.
pub fn block_on<F: Future>(fut: F) -> F::Output {
    let mut fut = pin!(fut);
    // One waker for the whole run: futures may clone it and wake it from any thread.
    let waker = Waker::from(Arc::new(ThreadWaker(thread::current())));
    let mut cx = Context::from_waker(&waker);
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(out) => return out,
            // Sleep until someone calls `wake`. If they already did (token stored), this returns
            // immediately; if it returns spuriously, we just poll again.
            Poll::Pending => thread::park(),
        }
    }
}

// Alternative approaches: a `Mutex<bool>` + `Condvar` pair works too (that's what `park` is
// built on, roughly), and lets several threads wait on one notification. `park` is simpler here.

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::Pin;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// Pending `n` times, waking itself each time.
    struct SelfWaking(u32);
    impl Future for SelfWaking {
        type Output = u32;
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
            if self.0 == 0 {
                Poll::Ready(7)
            } else {
                self.0 -= 1;
                cx.waker().wake_by_ref();
                Poll::Pending
            }
        }
    }

    /// Completes when a helper thread (spawned on first poll) sets the flag and wakes us.
    struct WokenFromThread {
        state: Arc<Mutex<(bool, Option<Waker>)>>,
        started: bool,
        delay: Duration,
    }
    impl Future for WokenFromThread {
        type Output = &'static str;
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            let mut st = self.state.lock().unwrap();
            if st.0 {
                return Poll::Ready("woken");
            }
            st.1 = Some(cx.waker().clone());
            drop(st);
            if !self.started {
                self.started = true;
                let state = self.state.clone();
                let delay = self.delay;
                thread::spawn(move || {
                    thread::sleep(delay);
                    let mut st = state.lock().unwrap();
                    st.0 = true;
                    if let Some(w) = st.1.take() {
                        w.wake();
                    }
                });
            }
            Poll::Pending
        }
    }

    #[test]
    fn ready_value() {
        assert_eq!(block_on(async { 1 + 1 }), 2);
    }

    #[test]
    fn self_waking_future_completes() {
        assert_eq!(block_on(SelfWaking(100)), 7);
    }

    #[test]
    fn future_woken_from_another_thread() {
        let start = Instant::now();
        let fut = WokenFromThread {
            state: Arc::new(Mutex::new((false, None))),
            started: false,
            delay: Duration::from_millis(30),
        };
        assert_eq!(block_on(fut), "woken");
        assert!(start.elapsed() >= Duration::from_millis(30));
    }

    #[test]
    fn async_block_with_several_awaits() {
        let out = block_on(async {
            let a = SelfWaking(3).await;
            let b = WokenFromThread {
                state: Arc::new(Mutex::new((false, None))),
                started: false,
                delay: Duration::from_millis(5),
            }
            .await;
            format!("{a}{b}")
        });
        assert_eq!(out, "7woken");
    }

    #[test]
    fn block_on_works_on_other_threads_too() {
        let handles: Vec<_> = (0..4)
            .map(|i| thread::spawn(move || block_on(async move { SelfWaking(i).await + i })))
            .collect();
        let results: Vec<u32> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert_eq!(results, vec![7, 8, 9, 10]);
    }

    #[test]
    fn returns_non_copy_output() {
        assert_eq!(block_on(async { vec![1, 2, 3] }), vec![1, 2, 3]);
    }
}
