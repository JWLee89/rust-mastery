//! broken/b01 — share a config between threads.
//! Goal: make it compile with the smallest correct change. Expected error: E0277
//! (`Rc<...>` cannot be sent between threads safely).
//! Run: rustc --edition 2024 --crate-type lib broken/b01_rc_across_threads.rs
use std::rc::Rc;
use std::thread;

pub fn total_len(config: Vec<String>) -> usize {
    let shared = Rc::new(config);
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let c = Rc::clone(&shared);
            thread::spawn(move || c.iter().map(String::len).sum::<usize>())
        })
        .collect();
    handles.into_iter().map(|h| h.join().unwrap()).sum()
}
