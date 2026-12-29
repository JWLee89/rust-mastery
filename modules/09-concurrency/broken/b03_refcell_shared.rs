//! broken/b03 — a shared counter with interior mutability.
//! Goal: replace the single-threaded interior mutability with the thread-safe equivalent.
//! Expected error: E0277 (`RefCell<u64>` cannot be shared between threads safely).
//! Run: rustc --edition 2024 --crate-type lib broken/b03_refcell_shared.rs
use std::cell::RefCell;
use std::sync::Arc;
use std::thread;

pub fn count_to(n: u64) -> u64 {
    let counter = Arc::new(RefCell::new(0u64));
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let c = Arc::clone(&counter);
            thread::spawn(move || {
                for _ in 0..n {
                    *c.borrow_mut() += 1;
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    let total = *counter.borrow();
    total
}
