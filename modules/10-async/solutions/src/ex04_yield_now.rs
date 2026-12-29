//! # ex04 — `yield_now()`: cooperative scheduling in one future
//!
//! **Difficulty:** ★
//!
//! **Goal:** implement `yield_now()`, a future that returns `Pending` exactly once (after
//! waking itself) and `Ready(())` the second time. Awaiting it inside a long-running task gives
//! the executor a chance to run *other* tasks: async scheduling is cooperative, and a task that
//! never returns `Pending` starves everyone else on its thread.
//!
//! **Concepts:** cooperative multitasking, self-wake, the difference between "yield" and
//! "sleep", interleaving under a round-robin executor.
//!
//! **Hints (progressive):**
//! 1. A single `bool` field: `yielded`.
//! 2. First poll: set `yielded = true`, `wake_by_ref()`, return `Pending`.
//! 3. tokio has `tokio::task::yield_now()`, which does the same thing (plus budget bookkeeping).
//!
//! **Run:** `cargo test -p m10-exercises ex04`

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

/// Returns `Pending` once, then `Ready(())`.
#[derive(Debug, Default)]
pub struct YieldNow {
    yielded: bool,
}

/// Yields control back to the executor once.
pub fn yield_now() -> YieldNow {
    YieldNow { yielded: false }
}

impl Future for YieldNow {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.yielded {
            return Poll::Ready(());
        }
        self.yielded = true;
        // "Put me at the back of the run queue": we are immediately runnable again.
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{Wake, Waker};

    struct CountingWaker(AtomicUsize);
    impl Wake for CountingWaker {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn pending_once_then_ready_with_one_wake() {
        let count = Arc::new(CountingWaker(AtomicUsize::new(0)));
        let waker = Waker::from(count.clone());
        let mut cx = Context::from_waker(&waker);
        let mut y = yield_now();
        assert_eq!(Pin::new(&mut y).poll(&mut cx), Poll::Pending);
        assert_eq!(count.0.load(Ordering::SeqCst), 1);
        assert_eq!(Pin::new(&mut y).poll(&mut cx), Poll::Ready(()));
        assert_eq!(count.0.load(Ordering::SeqCst), 1);
    }

    /// A toy round-robin executor: poll every unfinished task once per round.
    fn run_round_robin(mut tasks: Vec<Pin<Box<dyn Future<Output = ()>>>>) {
        let mut cx = Context::from_waker(Waker::noop());
        while !tasks.is_empty() {
            tasks.retain_mut(|t| t.as_mut().poll(&mut cx).is_pending());
        }
    }

    #[test]
    fn yielding_tasks_interleave() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let make = |name: &'static str| {
            let log = log.clone();
            Box::pin(async move {
                for i in 0..3 {
                    log.borrow_mut().push(format!("{name}{i}"));
                    yield_now().await;
                }
            }) as Pin<Box<dyn Future<Output = ()>>>
        };
        run_round_robin(vec![make("a"), make("b")]);
        assert_eq!(*log.borrow(), ["a0", "b0", "a1", "b1", "a2", "b2"]);
    }

    #[test]
    fn non_yielding_task_hogs_the_thread() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let l1 = log.clone();
        let hog = Box::pin(async move {
            for i in 0..3 {
                l1.borrow_mut().push(format!("hog{i}"));
            }
        }) as Pin<Box<dyn Future<Output = ()>>>;
        let l2 = log.clone();
        let polite = Box::pin(async move {
            l2.borrow_mut().push("polite".to_string());
            yield_now().await;
        }) as Pin<Box<dyn Future<Output = ()>>>;
        run_round_robin(vec![hog, polite]);
        assert_eq!(*log.borrow(), ["hog0", "hog1", "hog2", "polite"]);
    }
}
