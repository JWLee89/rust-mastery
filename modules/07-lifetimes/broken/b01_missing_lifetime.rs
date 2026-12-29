//! b01 — missing lifetime specifier (E0106)
//!
//! Task: make this compile WITHOUT changing the function bodies.
//! Run:  rustc --edition 2024 --crate-type lib broken/b01_missing_lifetime.rs
//!
//! Hint 1: Which of the three elision rules applies when there are TWO reference inputs and no `self`?
//! Hint 2: The struct stores a reference: it needs a lifetime parameter too.

pub fn longest(a: &str, b: &str) -> &str {
    if a.len() >= b.len() { a } else { b }
}

pub struct Highlight {
    pub text: &str,
}
