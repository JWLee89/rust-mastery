//! broken/b04 — "lock here, unlock over there".
//! Goal: restructure so each thread locks for itself. Explain WHY std forbids this.
//! Expected error: E0277 (`MutexGuard<'_, Vec<i32>>` cannot be sent between threads safely).
//! Run: rustc --edition 2024 --crate-type lib broken/b04_guard_to_thread.rs
use std::sync::Mutex;
use std::thread;

pub fn push_from_helper(m: &Mutex<Vec<i32>>) {
    let mut guard = m.lock().unwrap();
    thread::scope(|s| {
        s.spawn(move || guard.push(1));
    });
}
