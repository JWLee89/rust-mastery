//! b03 fixed. A `move` closure took ownership of `rx` in the first iteration (E0382 on the
//! second). `Receiver` is single-consumer: not `Clone`, and `!Sync`, so it cannot be shared
//! by reference either. Wrapping it in `Arc<Mutex<..>>` makes it shareable; each worker
//! locks only for the duration of `recv()`.
//!
//! Note the `let job = ...;` statement: the `MutexGuard` temporary dies at the `;`. Writing
//! `while let Ok(job) = rx.lock().unwrap().recv()` would hold the lock while the job runs,
//! serializing all workers.

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;

type Job = Box<dyn FnOnce() + Send + 'static>;

pub fn start(n: usize) -> (mpsc::Sender<Job>, Vec<thread::JoinHandle<()>>) {
    let (tx, rx) = mpsc::channel::<Job>();
    let rx = Arc::new(Mutex::new(rx));
    let mut workers = Vec::new();
    for _ in 0..n {
        let rx = Arc::clone(&rx);
        workers.push(thread::spawn(move || {
            loop {
                let job = rx.lock().unwrap().recv();
                match job {
                    Ok(job) => job(),
                    Err(_) => break,
                }
            }
        }));
    }
    (tx, workers)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn workers_drain_the_queue() {
        let (tx, workers) = super::start(3);
        let n = Arc::new(AtomicUsize::new(0));
        for _ in 0..30 {
            let n = Arc::clone(&n);
            tx.send(Box::new(move || {
                n.fetch_add(1, Ordering::SeqCst);
            }))
            .unwrap();
        }
        drop(tx);
        for w in workers {
            w.join().unwrap();
        }
        assert_eq!(n.load(Ordering::SeqCst), 30);
    }
}
