//! # ex09 — `TimerFuture`: a leaf future backed by a thread and a waker
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** a future that completes after a duration. On its FIRST poll it spawns a helper
//! thread that sleeps, then marks the shared state completed and wakes the most recently
//! registered waker. This is a miniature "reactor": real runtimes use one timer wheel / epoll
//! thread for thousands of timers instead of a thread per timer, but the waker protocol is the
//! same.
//!
//! ```text
//!   task thread                         timer thread
//!   ───────────                         ────────────
//!   poll #1: lock, store waker, spawn ─► sleep(dur)
//!            Pending                      lock, completed = true
//!   (parked / doing other work)           take waker, unlock, waker.wake() ──┐
//!   poll #2: lock, completed? Ready  ◄───────────────────────────────────────┘
//! ```
//!
//! **Concepts:** shared state behind `Arc<Mutex<_>>`, registering the waker *under the same lock*
//! that the completer uses (prevents lost wake-ups), updating a stale waker (`will_wake`),
//! laziness (no thread until polled), waking outside the lock.
//!
//! **Hints (progressive):**
//! 1. `SharedState { completed: bool, waker: Option<Waker> }` is provided.
//! 2. In `poll`: lock; if `completed` → `Ready(())`. Otherwise store/replace the waker. A task
//!    may move between executors/threads, so always keep the LATEST waker; skip the clone when
//!    `old.will_wake(cx.waker())`.
//! 3. Spawn the thread only once (`started: bool` field).
//! 4. In the thread: set `completed`, `take()` the waker, drop the guard, THEN wake (waking while
//!    holding the lock can make the woken task immediately block on that same lock).
//!
//! **Run:** `cargo test -p m10-exercises ex09`

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::Duration;

/// State shared between the future and its timer thread (provided).
#[derive(Debug, Default)]
pub struct SharedState {
    pub completed: bool,
    pub waker: Option<Waker>,
}

/// Completes `duration` after it is first polled.
#[derive(Debug)]
pub struct TimerFuture {
    duration: Duration,
    started: bool,
    shared: Arc<Mutex<SharedState>>,
}

impl TimerFuture {
    /// Creates the timer. Does NOT start counting: futures are lazy.
    pub fn new(duration: Duration) -> Self {
        TimerFuture {
            duration,
            started: false,
            shared: Arc::new(Mutex::new(SharedState::default())),
        }
    }

    /// `true` once the helper thread has been spawned (i.e., after the first poll).
    pub fn is_started(&self) -> bool {
        self.started
    }
}

impl Future for TimerFuture {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        {
            let mut st = self.shared.lock().unwrap();
            if st.completed {
                return Poll::Ready(());
            }
            // Register (or refresh) the waker while holding the lock the timer thread also
            // takes. Either the thread already ran (we saw `completed`), or it will run later
            // and find our waker. No window where a wake-up can be lost.
            match &st.waker {
                Some(old) if old.will_wake(cx.waker()) => {}
                _ => st.waker = Some(cx.waker().clone()),
            }
        }
        if !self.started {
            self.started = true;
            let shared = Arc::clone(&self.shared);
            let duration = self.duration;
            thread::spawn(move || {
                thread::sleep(duration);
                let waker = {
                    let mut st = shared.lock().unwrap();
                    st.completed = true;
                    st.waker.take()
                }; // guard dropped here, before waking
                if let Some(w) = waker {
                    w.wake();
                }
            });
        }
        Poll::Pending
    }
}

/// Convenience: `sleep(d).await`.
pub fn sleep(duration: Duration) -> TimerFuture {
    TimerFuture::new(duration)
}

// Alternative approaches: a production timer keeps ONE background thread with a binary heap of
// (deadline, waker) entries and `Condvar::wait_timeout` until the earliest deadline (project.md
// stretch goal). Thread-per-timer costs ~a stack (often 2 MiB reserved virtual memory) per timer.

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::Wake;
    use std::time::Instant;

    struct ThreadWaker(thread::Thread);
    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    fn block_on<F: Future>(fut: F) -> F::Output {
        let mut fut = std::pin::pin!(fut);
        let waker = Waker::from(Arc::new(ThreadWaker(thread::current())));
        let mut cx = Context::from_waker(&waker);
        loop {
            match fut.as_mut().poll(&mut cx) {
                Poll::Ready(v) => return v,
                Poll::Pending => thread::park(),
            }
        }
    }

    struct CountingWaker(AtomicUsize);
    impl Wake for CountingWaker {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn completes_after_duration() {
        let start = Instant::now();
        block_on(sleep(Duration::from_millis(40)));
        assert!(start.elapsed() >= Duration::from_millis(40));
    }

    #[test]
    fn is_lazy_until_first_poll() {
        let t = TimerFuture::new(Duration::from_millis(30));
        assert!(!t.is_started());
        thread::sleep(Duration::from_millis(40));
        // Counting starts at the first poll, so we must still wait ~30 ms here.
        let start = Instant::now();
        block_on(t);
        assert!(start.elapsed() >= Duration::from_millis(30));
    }

    #[test]
    fn first_poll_is_pending_and_starts_thread() {
        let mut t = TimerFuture::new(Duration::from_millis(10));
        let mut cx = Context::from_waker(Waker::noop());
        assert_eq!(Pin::new(&mut t).poll(&mut cx), Poll::Pending);
        assert!(t.is_started());
    }

    #[test]
    fn wakes_the_latest_waker_exactly_once() {
        let first = Arc::new(CountingWaker(AtomicUsize::new(0)));
        let second = Arc::new(CountingWaker(AtomicUsize::new(0)));
        let w1 = Waker::from(first.clone());
        let w2 = Waker::from(second.clone());
        let mut t = TimerFuture::new(Duration::from_millis(30));
        assert!(Pin::new(&mut t).poll(&mut Context::from_waker(&w1)).is_pending());
        // The task "moved": polled again with a different waker before the timer fired.
        assert!(Pin::new(&mut t).poll(&mut Context::from_waker(&w2)).is_pending());
        thread::sleep(Duration::from_millis(80));
        assert_eq!(first.0.load(Ordering::SeqCst), 0, "stale waker must not be woken");
        assert_eq!(second.0.load(Ordering::SeqCst), 1);
        assert_eq!(Pin::new(&mut t).poll(&mut Context::from_waker(&w2)), Poll::Ready(()));
    }

    #[test]
    fn many_timers_run_concurrently() {
        let counter = Arc::new(CountingWaker(AtomicUsize::new(0)));
        let waker = Waker::from(counter.clone());
        let mut cx = Context::from_waker(&waker);
        let mut timers: Vec<TimerFuture> = (0..5)
            .map(|_| TimerFuture::new(Duration::from_millis(50)))
            .collect();
        let start = Instant::now();
        for t in &mut timers {
            assert!(Pin::new(t).poll(&mut cx).is_pending());
        }
        while counter.0.load(Ordering::SeqCst) < 5 {
            thread::sleep(Duration::from_millis(5));
        }
        // Five 50 ms timers in parallel take ~50 ms, not 250 ms.
        assert!(start.elapsed() < Duration::from_millis(200));
        for t in &mut timers {
            assert_eq!(Pin::new(t).poll(&mut cx), Poll::Ready(()));
        }
    }

    #[test]
    fn sequential_sleeps_add_up() {
        let start = Instant::now();
        block_on(async {
            sleep(Duration::from_millis(20)).await;
            sleep(Duration::from_millis(20)).await;
        });
        assert!(start.elapsed() >= Duration::from_millis(40));
    }
}
