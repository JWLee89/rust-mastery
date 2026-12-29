//! broken/b02 — a thread borrows a local.
//! Goal: fix it TWO ways: (a) with `move`, (b) without moving, using `thread::scope`.
//! Expected error: E0373 (closure may outlive the current function, but it borrows `data`).
//! Run: rustc --edition 2024 --crate-type lib broken/b02_borrow_in_spawn.rs
use std::thread;

pub fn sum_in_background() -> i32 {
    let data = vec![1, 2, 3];
    let handle = thread::spawn(|| data.iter().sum::<i32>());
    handle.join().unwrap()
}
