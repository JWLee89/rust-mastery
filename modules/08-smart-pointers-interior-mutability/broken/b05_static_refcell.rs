//! b05 — a global `RefCell` (E0277: not `Sync`)
//!
//! Task: a process-wide setting that is written once at startup and read afterwards.
//! Run:  rustc --edition 2024 --crate-type lib broken/b05_static_refcell.rs
//!
//! Hint 1: Every `static` can be reached from every thread at once, so its type must be `Sync`.
//! Hint 2: Written once, read many times: which std type is made exactly for that?

use std::cell::RefCell;

static GREETING: RefCell<Option<String>> = RefCell::new(None);

pub fn set_greeting(s: &str) {
    *GREETING.borrow_mut() = Some(s.to_string());
}
