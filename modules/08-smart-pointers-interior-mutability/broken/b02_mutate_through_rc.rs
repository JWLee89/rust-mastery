//! b02 — mutating through an `Rc` (E0596)
//!
//! Task: two owners share one list of log lines and BOTH must be able to append.
//! Run:  rustc --edition 2024 --crate-type lib broken/b02_mutate_through_rc.rs
//!
//! Hint 1: `Rc<T>` only gives you `&T`. Why must that be so?
//! Hint 2: Which wrapper lets you get a `&mut Vec` out of a `&` at runtime?

use std::rc::Rc;

pub fn shared_log() -> usize {
    let log = Rc::new(Vec::new());
    let other = Rc::clone(&log);
    log.push("from log");
    other.push("from other");
    log.len()
}
