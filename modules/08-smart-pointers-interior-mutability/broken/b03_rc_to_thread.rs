//! b03 — sending an `Rc` to another thread (E0277)
//!
//! Task: make this compile and keep the counter shared between threads.
//! Run:  rustc --edition 2024 --crate-type lib broken/b03_rc_to_thread.rs
//!
//! Hint 1: Read the error: which trait is missing, and for which type?
//! Hint 2: The non-atomic refcount is the problem. Is there an atomic version? (Module 09 goes deep.)

use std::rc::Rc;
use std::thread;

pub fn total() -> usize {
    let data = Rc::new(vec![1, 2, 3]);
    let d = Rc::clone(&data);
    let handle = thread::spawn(move || d.iter().sum::<usize>());
    handle.join().unwrap() + data.len()
}
