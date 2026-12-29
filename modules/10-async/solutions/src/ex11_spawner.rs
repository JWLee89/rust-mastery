//! # ex11 — A multi-task executor: `Arc<Task>`, `Wake`, a channel run-queue, and `JoinHandle`
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** build the classic minimal executor (the design used in the Async Book):
//!
//! ```text
//!   Spawner ──spawn(fut)──► Arc<Task> ──send──► [ run queue: mpsc channel ] ──recv──► Executor::run
//!                              ▲                                                    │
//!                              │            waker.wake() = "send myself again"      │ poll task
//!                              └────────────────────────────────────────────────────┘
//!   Task { future: Mutex<Option<BoxFuture>>, queue: Sender<Arc<Task>> }
//! ```
//!
//! A `Waker` for a task is just `Waker::from(task.clone())`: waking re-sends the task's `Arc` into
//! the queue. The executor loops on `recv()`; when the queue is empty AND every `Sender` is gone
//! (all spawners dropped, all tasks finished or dropped), `recv` returns `Err` and `run` returns.
//!
//! `spawn` returns a `JoinHandle<T>`: a future that resolves to the task's output.
//!
//! **Concepts:** tasks vs futures, the `Wake` trait, `Arc` ownership cycles through the queue,
//! type erasure with `Pin<Box<dyn Future + Send>>`, `Send + 'static` bounds on spawn (and why),
//! a oneshot-style result slot with a waker.
//!
//! **Hints (progressive):**
//! 1. `Task::future` is `Mutex<Option<BoxFuture>>`: `None` once completed, so stale wake-ups of a
//!    finished task are ignored. The `Mutex` is needed because `Wake` requires `Task: Send + Sync`.
//! 2. `impl Wake for Task { fn wake(self: Arc<Self>) { let _ = self.queue.clone().send(self); } }`
//!    (ignore send errors: the executor may be gone).
//! 3. In `run`: take the lock, `if let Some(fut) = slot.as_mut()`, build the waker from the task,
//!    poll; on `Ready` set the slot to `None`.
//! 4. `spawn` wraps the user future: `async move { let out = fut.await; /* store, wake joiner */ }`.
//! 5. `JoinHandle::poll`: lock state; if output present → `Ready`; else store waker → `Pending`.
//!
//! **Run:** `cargo test -p m10-exercises ex11`

use std::future::Future;
use std::pin::Pin;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};

type BoxFuture = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

/// A spawned unit of work: the type-erased future plus a way to re-enqueue itself.
struct Task {
    future: Mutex<Option<BoxFuture>>,
    queue: Sender<Arc<Task>>,
}

impl Wake for Task {
    fn wake(self: Arc<Self>) {
        // Re-enqueue. The executor may already be gone (receiver dropped): then nobody will ever
        // poll us again, which is fine, so the error is ignored deliberately.
        let queue = self.queue.clone();
        let _ = queue.send(self);
    }
}

/// Runs tasks; created together with a [`Spawner`].
pub struct Executor {
    ready: Receiver<Arc<Task>>,
}

/// Cloneable handle for spawning tasks (can be moved into tasks to spawn sub-tasks).
#[derive(Clone)]
pub struct Spawner {
    queue: Sender<Arc<Task>>,
}

/// Creates a connected executor/spawner pair.
pub fn new_executor_and_spawner() -> (Executor, Spawner) {
    let (queue, ready) = mpsc::channel();
    (Executor { ready }, Spawner { queue })
}

/// The slot a finished task writes its output into.
struct JoinState<T> {
    output: Option<T>,
    waker: Option<Waker>,
}

/// Resolves to the output of a spawned task.
pub struct JoinHandle<T> {
    state: Arc<Mutex<JoinState<T>>>,
}

impl<T> JoinHandle<T> {
    /// Non-async check, usable after `Executor::run` returned.
    pub fn try_take(&self) -> Option<T> {
        self.state.lock().unwrap().output.take()
    }
}

impl<T> Future for JoinHandle<T> {
    type Output = T;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let mut st = self.state.lock().unwrap();
        match st.output.take() {
            Some(out) => Poll::Ready(out),
            None => {
                st.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }
}

impl Spawner {
    /// Spawns `fut` onto the executor.
    ///
    /// `Send + 'static`: the task is owned by the executor (not by our stack frame), may outlive
    /// the caller, and in a multi-threaded runtime could be polled on any worker thread.
    pub fn spawn<F>(&self, fut: F) -> JoinHandle<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        let state = Arc::new(Mutex::new(JoinState {
            output: None,
            waker: None,
        }));
        let slot = Arc::clone(&state);
        let wrapped = async move {
            let out = fut.await;
            let waker = {
                let mut st = slot.lock().unwrap();
                st.output = Some(out);
                st.waker.take()
            };
            if let Some(w) = waker {
                w.wake();
            }
        };
        let task = Arc::new(Task {
            future: Mutex::new(Some(Box::pin(wrapped))),
            queue: self.queue.clone(),
        });
        // Initially runnable: enqueue once.
        self.queue
            .send(task)
            .expect("executor dropped before spawn");
        JoinHandle { state }
    }
}

impl Executor {
    /// Runs until no task can ever make progress again. Returns the total number of polls.
    pub fn run(self) -> usize {
        let mut polls = 0;
        // `recv` blocks while tasks are parked waiting on outside events (their wakers keep a
        // `Sender` alive), and fails once the last `Sender` is dropped.
        while let Ok(task) = self.ready.recv() {
            let mut slot = task.future.lock().unwrap();
            // A task can be enqueued several times before it runs, or after it finished:
            // `None` means "already done", so skip it.
            if let Some(fut) = slot.as_mut() {
                let waker = Waker::from(Arc::clone(&task));
                let mut cx = Context::from_waker(&waker);
                polls += 1;
                if fut.as_mut().poll(&mut cx).is_ready() {
                    // Drop the future now: frees its memory and any captured Spawner/Sender.
                    *slot = None;
                }
            }
        }
        polls
    }
}

// Alternative approaches: tokio/async-executor use a lock-free queue, a per-task state machine
// (IDLE/SCHEDULED/RUNNING/COMPLETE) to avoid double-enqueueing, and a hand-written
// `RawWakerVTable` so that waking a task does not need an extra allocation or a Mutex.

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::Duration;

    struct YieldNow(bool);
    impl Future for YieldNow {
        type Output = ();
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            if self.0 {
                Poll::Ready(())
            } else {
                self.0 = true;
                cx.waker().wake_by_ref();
                Poll::Pending
            }
        }
    }
    fn yield_now() -> YieldNow {
        YieldNow(false)
    }

    /// Woken once by a thread after `ms`; polled exactly twice under a correct executor.
    struct ThreadDelay {
        ms: u64,
        state: Arc<Mutex<(bool, Option<Waker>)>>,
        started: bool,
    }
    fn thread_delay(ms: u64) -> ThreadDelay {
        ThreadDelay {
            ms,
            state: Arc::new(Mutex::new((false, None))),
            started: false,
        }
    }
    impl Future for ThreadDelay {
        type Output = ();
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            let mut st = self.state.lock().unwrap();
            if st.0 {
                return Poll::Ready(());
            }
            st.1 = Some(cx.waker().clone());
            drop(st);
            if !self.started {
                self.started = true;
                let (state, ms) = (self.state.clone(), self.ms);
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(ms));
                    let w = {
                        let mut st = state.lock().unwrap();
                        st.0 = true;
                        st.1.take()
                    };
                    if let Some(w) = w {
                        w.wake();
                    }
                });
            }
            Poll::Pending
        }
    }

    #[test]
    fn runs_a_single_task() {
        let (exec, spawner) = new_executor_and_spawner();
        let h = spawner.spawn(async { 40 + 2 });
        drop(spawner);
        assert_eq!(exec.run(), 1);
        assert_eq!(h.try_take(), Some(42));
    }

    #[test]
    fn run_returns_when_no_tasks() {
        let (exec, spawner) = new_executor_and_spawner();
        drop(spawner);
        assert_eq!(exec.run(), 0);
    }

    #[test]
    fn tasks_interleave_in_fifo_order() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let (exec, spawner) = new_executor_and_spawner();
        for name in ["a", "b", "c"] {
            let log = log.clone();
            spawner.spawn(async move {
                for i in 0..2 {
                    log.lock().unwrap().push(format!("{name}{i}"));
                    yield_now().await;
                }
            });
        }
        drop(spawner);
        exec.run();
        assert_eq!(
            *log.lock().unwrap(),
            ["a0", "b0", "c0", "a1", "b1", "c1"]
        );
    }

    #[test]
    fn join_handle_is_awaitable_from_another_task() {
        let (exec, spawner) = new_executor_and_spawner();
        let s2 = spawner.clone();
        let outer = spawner.spawn(async move {
            let inner = s2.spawn(async {
                yield_now().await;
                String::from("inner done")
            });
            format!("outer got: {}", inner.await)
        });
        drop(spawner);
        exec.run();
        assert_eq!(outer.try_take().as_deref(), Some("outer got: inner done"));
    }

    #[test]
    fn tasks_can_spawn_many_subtasks() {
        let counter = Arc::new(AtomicUsize::new(0));
        let (exec, spawner) = new_executor_and_spawner();
        let s = spawner.clone();
        let c = counter.clone();
        spawner.spawn(async move {
            let handles: Vec<_> = (0..10)
                .map(|i| {
                    let c = c.clone();
                    s.spawn(async move {
                        yield_now().await;
                        c.fetch_add(i, Ordering::SeqCst);
                        i * 2
                    })
                })
                .collect();
            let mut sum = 0;
            for h in handles {
                sum += h.await;
            }
            assert_eq!(sum, 90);
        });
        drop(spawner);
        exec.run();
        assert_eq!(counter.load(Ordering::SeqCst), 45);
    }

    #[test]
    fn does_not_busy_poll_while_waiting_on_external_event() {
        let (exec, spawner) = new_executor_and_spawner();
        let h = spawner.spawn(async {
            thread_delay(30).await;
            "woke"
        });
        drop(spawner);
        // Exactly two polls: the initial one, and one after the thread's wake-up.
        assert_eq!(exec.run(), 2);
        assert_eq!(h.try_take(), Some("woke"));
    }

    #[test]
    fn concurrent_external_waits_overlap() {
        let (exec, spawner) = new_executor_and_spawner();
        let start = std::time::Instant::now();
        for _ in 0..5 {
            spawner.spawn(thread_delay(40));
        }
        drop(spawner);
        exec.run();
        assert!(start.elapsed() < Duration::from_millis(180));
    }

    #[test]
    fn a_task_that_never_wakes_is_dropped_and_run_still_returns() {
        let (exec, spawner) = new_executor_and_spawner();
        let h = spawner.spawn(std::future::pending::<u8>());
        drop(spawner);
        // Nobody holds the task's waker, so after its first poll the task (and its Sender) are
        // dropped, the channel closes, and `run` returns.
        assert_eq!(exec.run(), 1);
        assert_eq!(h.try_take(), None);
    }
}
