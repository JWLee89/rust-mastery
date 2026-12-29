//! b12 — a `static` must be `Sync` (E0277)
//!
//! Task: make the global registry compile with no `unsafe` and no `static mut`.
//! Run:  rustc --edition 2024 --crate-type lib broken/b12_mutable_static_needs_sync.rs
//!
//! Hint 1: Any thread can reach a `static`, so its type must be `Sync`. `RefCell` isn't
//!         (its borrow flag is a plain integer).
//! Hint 2: `Mutex::new` is a `const fn`, so `static REGISTRY: Mutex<Vec<String>> =
//!         Mutex::new(Vec::new());` works.

use std::cell::RefCell;

static REGISTRY: RefCell<Vec<String>> = RefCell::new(Vec::new());

pub fn register(name: &str) -> usize {
    let mut r = REGISTRY.borrow_mut();
    r.push(name.to_owned());
    r.len()
}
