//! broken/b07 — a job queue of boxed closures.
//! Goal: fix the job type so jobs can be handed to a worker thread.
//! Expected error: E0277 (`dyn FnOnce()` cannot be sent between threads safely).
//! Run: rustc --edition 2024 --crate-type lib broken/b07_closure_not_send.rs
use std::thread;

type Job = Box<dyn FnOnce()>;

pub fn run_on_worker(jobs: Vec<Job>) {
    thread::spawn(move || {
        for job in jobs {
            job();
        }
    })
    .join()
    .unwrap();
}
