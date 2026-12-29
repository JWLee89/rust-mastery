//! b13 — a self-referential struct (E0505 / E0597)
//!
//! Task: redesign `Document` so it can be returned from `load`. It must own its text AND give
//! cheap access to its first line. No `unsafe`, no crates.
//! Run:  rustc --edition 2024 --crate-type lib broken/b13_self_referential.rs
//!
//! Hint 1: Moving `text` would move the String header; the `&str` would dangle if heap data moved too
//!         (and Rust cannot know it doesn't). A struct cannot borrow from itself with safe references.
//! Hint 2: Store a `Range<usize>` (indices) instead of a `&str`, and slice on demand.

pub struct Document<'a> {
    text: String,
    first_line: &'a str,
}

pub fn load(raw: &str) -> Document<'_> {
    let text = raw.to_owned();
    let first_line = text.lines().next().unwrap_or("");
    Document { text, first_line }
}
