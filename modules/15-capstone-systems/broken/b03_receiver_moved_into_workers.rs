//! b03 — giving every worker the job receiver (E0382)
//!
//! Task: make this compile so that all workers pull jobs from the SAME channel.
//! Run:  rustc --edition 2024 --crate-type lib broken/b03_receiver_moved_into_workers.rs
//!
//! Hint 1: A `move` closure takes ownership of `rx`; the second loop iteration has nothing
//!         left to move.
//! Hint 2: You cannot clone an mpsc `Receiver`, and it is not `Sync`. Share it with
//!         `Arc<Mutex<Receiver<Job>>>`, and drop the lock before running the job.

use std::sync::mpsc;
use std::thread;

type Job = Box<dyn FnOnce() + Send + 'static>;

pub fn start(n: usize) -> (mpsc::Sender<Job>, Vec<thread::JoinHandle<()>>) {
    let (tx, rx) = mpsc::channel::<Job>();
    let mut workers = Vec::new();
    for _ in 0..n {
        workers.push(thread::spawn(move || {
            while let Ok(job) = rx.recv() {
                job();
            }
        }));
    }
    (tx, workers)
}
