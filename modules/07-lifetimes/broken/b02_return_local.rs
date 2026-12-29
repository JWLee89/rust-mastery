//! b02 — returning a reference to a local (E0515)
//!
//! Task: make this compile. Adding lifetime annotations will NOT help — think about who owns the data.
//! Run:  rustc --edition 2024 --crate-type lib broken/b02_return_local.rs
//!
//! Hint 1: A lifetime annotation describes a relationship; it cannot extend how long a value lives.
//! Hint 2: Return an owned value instead.

pub fn shout(s: &str) -> &str {
    let upper = s.to_uppercase();
    &upper
}
