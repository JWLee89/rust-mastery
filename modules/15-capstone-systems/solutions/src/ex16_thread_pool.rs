//! # ex16 — Thread pool with job handles, panic isolation and graceful shutdown
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** the execution engine of capstone 2 (HTTP server). `ThreadPool::new(n)` starts `n`
//! workers that pull boxed jobs from one shared channel. `spawn(f)` returns a `JobHandle<T>`
//! whose `join()` yields the job's result, or `Err(JobPanicked)` if it panicked. A panicking
//! job must **not** kill its worker. Dropping the pool (or calling `shutdown`) lets every
//! already-queued job finish, then joins all workers.
//!
//! ```text
//!   spawn(f) ──Box<dyn FnOnce + Send>──> [ mpsc channel ] ──> worker 0 ─┐
//!                                          shared via        worker 1 ─┼─ result ──> oneshot
//!                                     Arc<Mutex<Receiver>>   worker 2 ─┘   channel → JobHandle
//!
//!   shutdown: drop the Sender → recv() returns Err once the queue is empty → workers exit
//!             → join() each JoinHandle
//! ```
//!
//! **Concepts:** `Box<dyn FnOnce() + Send + 'static>` as a job type, `Arc<Mutex<Receiver>>`
//! (an mpsc `Receiver` is `Send` but not `Sync`, so workers must share it through a mutex),
//! holding the lock **only** for `recv()` (not while running the job!), `catch_unwind` +
//! `AssertUnwindSafe`, a channel per job as a oneshot, `Option<Sender>` so `Drop` can close
//! the channel before joining.
//!
//! **Hints (progressive):**
//! 1. Worker loop: `let job = rx.lock().unwrap().recv();` written as ONE statement so the
//!    `MutexGuard` temporary is dropped at the `;`, before the job runs. With
//!    `while let Ok(job) = rx.lock().unwrap().recv() { .. }` the guard lives for the whole
//!    loop body, so jobs would run one at a time!
//! 2. `spawn`: create `(tx, rx) = mpsc::channel()`; the boxed job runs `f` inside
//!    `catch_unwind` and sends the `Result` (ignore a send error: the handle may be dropped).
//! 3. `Drop`: `self.sender.take()` (drops it), then `for w in self.workers.drain(..)`
//!    `w.join()`.
//!
//! **Run:** `cargo test -p m15-exercises ex16`

use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

type Job = Box<dyn FnOnce() + Send + 'static>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobPanicked;

impl fmt::Display for JobPanicked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("job panicked")
    }
}

impl std::error::Error for JobPanicked {}

/// Receives the result of one job.
#[derive(Debug)]
pub struct JobHandle<T> {
    rx: Receiver<Result<T, JobPanicked>>,
}

impl<T> JobHandle<T> {
    /// Blocks until the job finishes.
    pub fn join(self) -> Result<T, JobPanicked> {
        // If the sender vanished without sending, the job never completed normally.
        self.rx.recv().unwrap_or(Err(JobPanicked))
    }
}

pub struct ThreadPool {
    workers: Vec<JoinHandle<()>>,
    // `Option` so `Drop` can drop the sender *before* joining (closing the channel is the
    // shutdown signal). Field order alone would drop it after `drop()` runs: too late.
    sender: Option<Sender<Job>>,
}

impl fmt::Debug for ThreadPool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ThreadPool")
            .field("size", &self.workers.len())
            .finish()
    }
}

impl ThreadPool {
    /// Panics with a message containing "at least one worker" if `size == 0`.
    pub fn new(size: usize) -> Self {
        assert!(size > 0, "thread pool needs at least one worker");
        let (tx, rx) = mpsc::channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        let workers = (0..size)
            .map(|i| {
                let rx = Arc::clone(&rx);
                thread::Builder::new()
                    .name(format!("pool-worker-{i}"))
                    .spawn(move || {
                        loop {
                            // The guard is a temporary dropped at the end of this statement,
                            // so other workers can receive while we run `job`.
                            // A poisoned mutex cannot happen here (no code panics while
                            // holding it), but recover anyway instead of cascading panics.
                            let msg = rx.lock().unwrap_or_else(|p| p.into_inner()).recv();
                            match msg {
                                Ok(job) => job(),
                                Err(_) => break, // channel closed and drained: shut down
                            }
                        }
                    })
                    .expect("failed to spawn worker thread")
            })
            .collect();
        Self {
            workers,
            sender: Some(tx),
        }
    }

    pub fn size(&self) -> usize {
        self.workers.len()
    }

    /// Fire-and-forget. A panic inside `f` is caught so the worker survives.
    pub fn execute<F>(&self, f: F)
    where
        F: FnOnce() + Send + 'static,
    {
        let job: Job = Box::new(move || {
            let _ = panic::catch_unwind(AssertUnwindSafe(f));
        });
        self.sender
            .as_ref()
            .expect("sender exists until drop")
            .send(job)
            .expect("workers alive while pool exists");
    }

    /// Runs `f` on the pool and returns a handle to its result.
    pub fn spawn<F, T>(&self, f: F) -> JobHandle<T>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        let (tx, rx) = mpsc::channel();
        self.execute(move || {
            // `AssertUnwindSafe`: we never observe `f`'s state after a panic, so broken
            // invariants inside it cannot leak out.
            let result = panic::catch_unwind(AssertUnwindSafe(f)).map_err(|_| JobPanicked);
            let _ = tx.send(result); // the caller may have dropped the handle; that's fine
        });
        JobHandle { rx }
    }

    /// Explicit graceful shutdown: finish queued jobs, join workers.
    pub fn shutdown(self) {
        drop(self); // all the work happens in Drop
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        drop(self.sender.take());
        for w in self.workers.drain(..) {
            // Jobs can't panic out of the worker (caught), so join only fails on a bug.
            let _ = w.join();
        }
    }
}

// Alternative approaches:
// - `crossbeam-channel` / `std::sync::mpmc` (unstable at the time of writing) give a
//   multi-consumer receiver without the Mutex.
// - Work-stealing pools (rayon) keep a deque per worker: far less contention for many tiny
//   jobs. For an HTTP server with blocking I/O, a simple shared queue is fine.
// - A *bounded* queue (`mpsc::sync_channel(n)`) adds backpressure: `spawn` blocks when the
//   server is overloaded instead of queueing unbounded work.

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    fn quiet_panics() {
        // Keep test output clean: jobs below panic on purpose.
        panic::set_hook(Box::new(|_| {}));
    }

    #[test]
    #[should_panic(expected = "at least one worker")]
    fn zero_workers_panics() {
        let _ = ThreadPool::new(0);
    }

    #[test]
    fn spawn_returns_results() {
        let pool = ThreadPool::new(3);
        assert_eq!(pool.size(), 3);
        let handles: Vec<_> = (0..20u64).map(|i| pool.spawn(move || i * i)).collect();
        let results: Vec<u64> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert_eq!(results, (0..20u64).map(|i| i * i).collect::<Vec<_>>());
    }

    #[test]
    fn jobs_run_concurrently_on_distinct_threads() {
        // 4 jobs that all wait on the same barrier can only finish if 4 workers run them
        // at the same time. If the lock were held while running a job, this would deadlock.
        let pool = ThreadPool::new(4);
        let barrier = Arc::new(Barrier::new(4));
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let b = Arc::clone(&barrier);
                pool.spawn(move || {
                    b.wait();
                    thread::current().name().map(str::to_owned)
                })
            })
            .collect();
        let names: HashSet<_> = handles
            .into_iter()
            .map(|h| h.join().unwrap().unwrap())
            .collect();
        assert_eq!(names.len(), 4);
        assert!(names.iter().all(|n| n.starts_with("pool-worker-")));
    }

    #[test]
    fn panics_are_isolated() {
        quiet_panics();
        let pool = ThreadPool::new(1); // one worker: it must survive the panic
        let bad = pool.spawn(|| -> u32 { panic!("boom") });
        assert_eq!(bad.join(), Err(JobPanicked));
        pool.execute(|| panic!("fire-and-forget boom"));
        let good = pool.spawn(|| 42);
        assert_eq!(good.join(), Ok(42));
    }

    #[test]
    fn drop_waits_for_queued_jobs() {
        let counter = Arc::new(AtomicUsize::new(0));
        {
            let pool = ThreadPool::new(2);
            for _ in 0..50 {
                let c = Arc::clone(&counter);
                pool.execute(move || {
                    thread::sleep(Duration::from_millis(1));
                    c.fetch_add(1, Ordering::SeqCst);
                });
            }
        } // drop: must finish all 50 before returning
        assert_eq!(counter.load(Ordering::SeqCst), 50);
    }

    #[test]
    fn explicit_shutdown_joins_workers() {
        let counter = Arc::new(AtomicUsize::new(0));
        let pool = ThreadPool::new(3);
        for _ in 0..10 {
            let c = Arc::clone(&counter);
            pool.execute(move || {
                c.fetch_add(1, Ordering::SeqCst);
            });
        }
        pool.shutdown();
        assert_eq!(counter.load(Ordering::SeqCst), 10);
    }

    #[test]
    fn dropping_a_handle_is_fine() {
        let pool = ThreadPool::new(1);
        drop(pool.spawn(|| 1));
        assert_eq!(pool.spawn(|| 2).join(), Ok(2));
    }

    #[test]
    fn non_copy_results_move_out() {
        let pool = ThreadPool::new(2);
        let h = pool.spawn(|| vec![String::from("a"), String::from("b")]);
        assert_eq!(h.join().unwrap().concat(), "ab");
    }
}
