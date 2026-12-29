//! # ex16 — a thread pool (The Book, ch. 21, hardened) (solution)
//!
//! **Difficulty:** ★★★★
//!
//! **Concepts:** type-erased jobs (`Box<dyn FnOnce() + Send + 'static>`), sharing one
//! `Receiver` between workers via `Arc<Mutex<Receiver<Job>>>`, guard lifetimes in `let`
//! vs `while let`, graceful shutdown by dropping the `Sender` in `Drop`, surviving panicking
//! jobs with `catch_unwind`, returning results through a per-job channel.
//!
//! **Run:** `cargo test -p m09-solutions ex16`

use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};

/// A unit of work. `Send` because it crosses to a worker thread; `'static` because the
/// worker may run it after the caller's stack frame is gone.
type Job = Box<dyn FnOnce() + Send + 'static>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolCreationError;

impl fmt::Display for PoolCreationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("thread pool size must be at least 1")
    }
}

impl std::error::Error for PoolCreationError {}

pub struct ThreadPool {
    workers: Vec<Worker>,
    // `Option` so `Drop` can take and drop the sender BEFORE joining the workers.
    sender: Option<mpsc::Sender<Job>>,
}

struct Worker {
    id: usize,
    handle: Option<JoinHandle<()>>,
}

impl Worker {
    fn spawn(id: usize, receiver: Arc<Mutex<mpsc::Receiver<Job>>>) -> Worker {
        let handle = thread::Builder::new()
            .name(format!("pool-worker-{id}"))
            .spawn(move || {
                loop {
                    // The guard is a temporary of THIS `let` statement, so the lock is
                    // released at the `;`, before the job runs. Writing
                    // `while let Ok(job) = receiver.lock().unwrap().recv() { job() }`
                    // would keep the guard alive for the whole loop body: jobs would run
                    // one at a time while holding the lock.
                    let message = receiver
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .recv();
                    match message {
                        Ok(job) => {
                            // A panicking job must not kill the worker (the pool would
                            // silently shrink). AssertUnwindSafe: we never observe the
                            // job's state after a panic, so no broken invariant leaks.
                            let _ = panic::catch_unwind(AssertUnwindSafe(job));
                        }
                        // All senders dropped: the pool is shutting down.
                        Err(mpsc::RecvError) => break,
                    }
                }
            })
            .expect("failed to spawn worker thread");
        Worker {
            id,
            handle: Some(handle),
        }
    }
}

impl ThreadPool {
    /// Creates a pool with `size` workers.
    /// Panics if `size == 0` (the test expects the message to contain `ThreadPool::new(0)`).
    pub fn new(size: usize) -> ThreadPool {
        Self::build(size).expect("ThreadPool::new(0)")
    }

    /// Fallible constructor: `Err(PoolCreationError)` if `size == 0`.
    pub fn build(size: usize) -> Result<ThreadPool, PoolCreationError> {
        if size == 0 {
            return Err(PoolCreationError);
        }
        let (sender, receiver) = mpsc::channel::<Job>();
        // Receiver is !Sync (single consumer), so N workers need a Mutex around it.
        let receiver = Arc::new(Mutex::new(receiver));
        let workers = (0..size)
            .map(|id| Worker::spawn(id, Arc::clone(&receiver)))
            .collect();
        Ok(ThreadPool {
            workers,
            sender: Some(sender),
        })
    }

    pub fn size(&self) -> usize {
        self.workers.len()
    }

    /// Queues `f` to run on some worker.
    pub fn execute<F>(&self, f: F)
    where
        F: FnOnce() + Send + 'static,
    {
        self.sender
            .as_ref()
            .expect("sender only taken in Drop")
            .send(Box::new(f))
            // Can only fail if every worker died, which catch_unwind prevents.
            .expect("all workers have exited");
    }

    /// Queues `f` and returns a receiver for its result. If `f` panics, the receiver's
    /// `recv()` returns `Err(RecvError)` because the sender is dropped during unwinding.
    pub fn submit<F, T>(&self, f: F) -> mpsc::Receiver<T>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        // A capacity-1 sync_channel never blocks the single `send`.
        let (tx, rx) = mpsc::sync_channel(1);
        self.execute(move || {
            // The receiver may have been dropped (caller lost interest): ignore.
            let _ = tx.send(f());
        });
        rx
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        // 1. Drop the sender: once the queue drains, every `recv()` returns Err and the
        //    workers leave their loops. Jobs already queued still run (graceful).
        drop(self.sender.take());
        // 2. Join everyone. `take()` because `join` consumes the handle and we only
        //    have `&mut self`.
        for worker in &mut self.workers {
            if let Some(handle) = worker.handle.take() {
                // Worker bodies never panic (jobs are caught), but don't double-panic.
                if handle.join().is_err() {
                    eprintln!("worker {} panicked", worker.id);
                }
            }
        }
    }
}

// Alternative approaches:
// - Crossbeam's MPMC channel (or std's mpmc, still unstable) removes the Mutex around the
//   receiver. Rayon's pool uses per-worker deques with work stealing instead of one queue.
// - `thread::scope` + `available_parallelism()` is simpler when the work is a fixed batch.

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[test]
    fn build_rejects_zero() {
        assert_eq!(ThreadPool::build(0).err(), Some(PoolCreationError));
        assert_eq!(ThreadPool::build(3).unwrap().size(), 3);
    }

    #[test]
    #[should_panic(expected = "ThreadPool::new(0)")]
    fn new_panics_on_zero() {
        let _ = ThreadPool::new(0);
    }

    #[test]
    fn runs_every_job_before_drop_returns() {
        let counter = Arc::new(AtomicUsize::new(0));
        {
            let pool = ThreadPool::new(4);
            for _ in 0..100 {
                let c = Arc::clone(&counter);
                pool.execute(move || {
                    thread::sleep(Duration::from_micros(100));
                    c.fetch_add(1, Ordering::Relaxed);
                });
            }
        } // Drop: must drain the queue and join.
        assert_eq!(counter.load(Ordering::Relaxed), 100);
    }

    #[test]
    fn jobs_actually_run_in_parallel() {
        // 4 jobs that all wait on a 4-party barrier can only finish if 4 run at once.
        let pool = ThreadPool::new(4);
        let barrier = Arc::new(Barrier::new(4));
        let (tx, rx) = mpsc::channel();
        for _ in 0..4 {
            let b = Arc::clone(&barrier);
            let tx = tx.clone();
            pool.execute(move || {
                b.wait();
                tx.send(()).unwrap();
            });
        }
        for _ in 0..4 {
            if rx.recv_timeout(Duration::from_secs(5)).is_err() {
                std::mem::forget(pool); // don't hang in Drop on failure
                panic!("jobs did not run concurrently (lock held while running a job?)");
            }
        }
    }

    #[test]
    fn workers_have_names() {
        let pool = ThreadPool::new(2);
        let name = pool
            .submit(|| thread::current().name().map(str::to_owned))
            .recv()
            .unwrap()
            .unwrap();
        assert!(name.starts_with("pool-worker-"), "got {name}");
    }

    #[test]
    fn submit_returns_results() {
        let pool = ThreadPool::new(3);
        let rxs: Vec<_> = (0..20u64).map(|i| pool.submit(move || i * i)).collect();
        let got: Vec<u64> = rxs.into_iter().map(|rx| rx.recv().unwrap()).collect();
        assert_eq!(got, (0..20u64).map(|i| i * i).collect::<Vec<_>>());
    }

    #[test]
    fn panicking_job_does_not_shrink_pool() {
        let pool = ThreadPool::new(1);
        let bad = pool.submit(|| -> u32 { panic!("job failed") });
        assert!(bad.recv().is_err(), "panicked job reports RecvError");
        // The single worker must still be alive.
        let good = pool.submit(|| 7);
        assert_eq!(good.recv_timeout(Duration::from_secs(5)), Ok(7));
    }

    #[test]
    fn single_worker_runs_jobs_in_fifo_order() {
        let pool = ThreadPool::new(1);
        let log = Arc::new(Mutex::new(Vec::new()));
        for i in 0..10 {
            let log = Arc::clone(&log);
            pool.execute(move || log.lock().unwrap().push(i));
        }
        drop(pool);
        assert_eq!(*log.lock().unwrap(), (0..10).collect::<Vec<_>>());
    }

    #[test]
    fn pool_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<ThreadPool>();
    }
}
