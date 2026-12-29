//! # ex16 — `spawn_blocking` from scratch: keeping blocking work off the executor
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** an executor thread must never block (no `thread::sleep`, no heavy CPU loops, no
//! synchronous file I/O inside `poll`), or every other task on that thread stalls. The standard
//! escape hatch is `tokio::task::spawn_blocking(f)`: run `f` on a separate thread and get back a
//! future for its result. Build that, including panic propagation, plus a
//! `run_cpu_chunked` helper that shows the *other* fix: split CPU work and `yield` between chunks.
//!
//! ```text
//!   async task                             blocking thread
//!   ──────────                             ───────────────
//!   spawn_blocking(f) ──thread::spawn──►   r = catch_unwind(f)
//!   handle.await: Pending (waker stored)   lock; slot.result = Some(r); take waker; unlock
//!                                          waker.wake()
//!   handle.await: Ready(r)  ◄──────────────┘
//! ```
//!
//! **Concepts:** blocking vs async, offloading, `catch_unwind` + `AssertUnwindSafe` to turn a
//! panic into a `Result`, the same lost-wake-up-free waker protocol as ex09, cooperative
//! chunking.
//!
//! **Hints (progressive):**
//! 1. Shared slot: `Arc<Mutex<Slot<T>>>` with `result: Option<thread::Result<T>>` and
//!    `waker: Option<Waker>`.
//! 2. Spawn the thread eagerly in `spawn_blocking` (like tokio: the work starts even if the
//!    handle is never awaited; dropping the handle detaches, it does not cancel).
//! 3. Map a panic payload to `JoinError::Panicked(msg)`: try `downcast_ref::<&str>()` then
//!    `downcast_ref::<String>()`.
//! 4. `run_cpu_chunked`: loop over chunks of the range, do the work, then `yield_now().await`.
//!
//! **Run:** `cargo test -p m10-exercises ex16`

use std::future::Future;
use std::ops::Range;
use std::panic::{self, AssertUnwindSafe};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::thread;

/// Error returned when the blocking closure panicked.
#[derive(Debug, PartialEq, Eq)]
pub enum JoinError {
    Panicked(String),
}

struct Slot<T> {
    result: Option<thread::Result<T>>,
    waker: Option<Waker>,
}

/// Future resolving to the closure's return value.
pub struct BlockingHandle<T> {
    slot: Arc<Mutex<Slot<T>>>,
}

/// Runs `f` on a dedicated OS thread; the returned handle completes when `f` returns.
pub fn spawn_blocking<F, T>(f: F) -> BlockingHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let slot = Arc::new(Mutex::new(Slot {
        result: None,
        waker: None,
    }));
    let shared = Arc::clone(&slot);
    thread::spawn(move || {
        // AssertUnwindSafe: we never observe `f`'s captured state after a panic, we only report
        // it, so "broken invariants" can't leak out.
        let result = panic::catch_unwind(AssertUnwindSafe(f));
        let waker = {
            let mut s = shared.lock().unwrap();
            s.result = Some(result);
            s.waker.take()
        }; // unlock before waking
        if let Some(w) = waker {
            w.wake();
        }
    });
    BlockingHandle { slot }
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic payload".to_owned()
    }
}

impl<T> Future for BlockingHandle<T> {
    type Output = Result<T, JoinError>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut s = self.slot.lock().unwrap();
        match s.result.take() {
            Some(Ok(v)) => Poll::Ready(Ok(v)),
            Some(Err(payload)) => Poll::Ready(Err(JoinError::Panicked(panic_message(&*payload)))),
            None => {
                // Registered under the same lock the worker takes: no lost wake-up.
                match &s.waker {
                    Some(old) if old.will_wake(cx.waker()) => {}
                    _ => s.waker = Some(cx.waker().clone()),
                }
                Poll::Pending
            }
        }
    }
}

/// Pending once (self-woken), then ready.
struct YieldNow(bool);

impl Future for YieldNow {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            return Poll::Ready(());
        }
        self.0 = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

/// Sums `f(i)` over `range`, yielding to the executor after every `chunk` items so other tasks
/// on the same thread can run. Returns the sum. `chunk == 0` is treated as 1.
pub async fn run_cpu_chunked(range: Range<u64>, chunk: usize, f: impl Fn(u64) -> u64) -> u64 {
    let chunk = chunk.max(1) as u64;
    let mut total = 0;
    let mut start = range.start;
    while start < range.end {
        let end = (start + chunk).min(range.end);
        total += (start..end).map(&f).sum::<u64>();
        start = end;
        if start < range.end {
            // Cooperative scheduling point: no yield after the final chunk.
            YieldNow(false).await;
        }
    }
    total
}

// Alternative approaches: tokio's `spawn_blocking` uses a pool (default up to 512 threads) rather
// than a thread per call; for CPU-bound parallelism prefer a fixed-size pool (rayon) and hand the
// result back through a oneshot channel. `tokio::task::block_in_place` converts the *current*
// worker thread into a blocking one instead (multi-thread runtime only).

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::Wake;
    use std::time::{Duration, Instant};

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

    #[test]
    fn returns_the_closure_result() {
        let h = spawn_blocking(|| (1..=10u32).product::<u32>());
        assert_eq!(block_on(h), Ok(3_628_800));
    }

    #[test]
    fn moves_owned_data_into_the_thread_and_back() {
        let data = vec![3, 1, 2];
        let h = spawn_blocking(move || {
            let mut d = data;
            d.sort();
            d
        });
        assert_eq!(block_on(h), Ok(vec![1, 2, 3]));
    }

    #[test]
    fn panic_becomes_join_error_str() {
        let h = spawn_blocking(|| -> u8 { panic!("disk on fire") });
        assert_eq!(block_on(h), Err(JoinError::Panicked("disk on fire".into())));
    }

    #[test]
    fn panic_becomes_join_error_string() {
        let code = 7;
        let h = spawn_blocking(move || -> u8 { panic!("code {code}") });
        assert_eq!(block_on(h), Err(JoinError::Panicked("code 7".into())));
    }

    #[test]
    fn first_poll_is_pending_while_work_runs() {
        let h = spawn_blocking(|| {
            thread::sleep(Duration::from_millis(30));
            1
        });
        let mut h = h;
        let mut cx = Context::from_waker(Waker::noop());
        assert!(Pin::new(&mut h).poll(&mut cx).is_pending());
        assert_eq!(block_on(h), Ok(1));
    }

    #[test]
    fn wakes_the_registered_waker() {
        struct Count(AtomicUsize);
        impl Wake for Count {
            fn wake(self: Arc<Self>) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
        let count = Arc::new(Count(AtomicUsize::new(0)));
        let waker = Waker::from(count.clone());
        let mut h = spawn_blocking(|| {
            thread::sleep(Duration::from_millis(20));
            "done"
        });
        assert!(Pin::new(&mut h).poll(&mut Context::from_waker(&waker)).is_pending());
        while count.0.load(Ordering::SeqCst) == 0 {
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(
            Pin::new(&mut h).poll(&mut Context::from_waker(&waker)),
            Poll::Ready(Ok("done"))
        );
    }

    #[test]
    fn several_blocking_jobs_overlap() {
        let start = Instant::now();
        let handles: Vec<_> = (0..4)
            .map(|i| {
                spawn_blocking(move || {
                    thread::sleep(Duration::from_millis(50));
                    i
                })
            })
            .collect();
        let results: Vec<_> = handles.into_iter().map(|h| block_on(h).unwrap()).collect();
        assert_eq!(results, vec![0, 1, 2, 3]);
        assert!(start.elapsed() < Duration::from_millis(180));
    }

    #[test]
    fn chunked_sum_is_correct() {
        let (sum, _) = poll_count(run_cpu_chunked(0..1000, 64, |x| x));
        assert_eq!(sum, 999 * 1000 / 2);
        assert_eq!(poll_count(run_cpu_chunked(0..10, 0, |x| x * x)).0, 285);
        assert_eq!(poll_count(run_cpu_chunked(5..5, 3, |x| x)).0, 0);
    }

    #[test]
    fn chunked_work_yields_between_chunks() {
        // 10 items in chunks of 3 → chunks [0..3) [3..6) [6..9) [9..10) → 3 yields → 4 polls.
        assert_eq!(poll_count(run_cpu_chunked(0..10, 3, |x| x)).1, 4);
        // Exactly divisible: 9 items / 3 → 2 yields → 3 polls (no yield after the last chunk).
        assert_eq!(poll_count(run_cpu_chunked(0..9, 3, |x| x)).1, 3);
    }

    fn poll_count<F: Future>(fut: F) -> (F::Output, usize) {
        let mut fut = std::pin::pin!(fut);
        let mut cx = Context::from_waker(Waker::noop());
        let mut polls = 0;
        loop {
            polls += 1;
            if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
                return (v, polls);
            }
        }
    }
}
