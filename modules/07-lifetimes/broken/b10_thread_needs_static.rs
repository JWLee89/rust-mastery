//! b10 — `thread::spawn` requires `F: 'static` (E0373)
//!
//! Task: sum the vector on another thread. Two valid fixes exist — find both.
//! Run:  rustc --edition 2024 --crate-type lib broken/b10_thread_needs_static.rs
//!
//! Hint 1: `T: 'static` means "contains no non-'static borrows", NOT "lives forever". An owned Vec is 'static.
//! Hint 2: `move` the Vec in — or use `std::thread::scope`, whose threads may borrow.

pub fn sum_in_thread(v: Vec<u64>) -> u64 {
    let handle = std::thread::spawn(|| v.iter().sum::<u64>());
    handle.join().unwrap()
}
