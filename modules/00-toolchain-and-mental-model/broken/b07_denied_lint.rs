//! broken/b07 — a warning promoted to an error  (expected: error: variable does not
//! need to be mutable, from `#[deny(unused_mut)]`)
//!
//! Task: fix the CODE, not the attribute. Then explain how this relates to running
//! `cargo clippy -- -D warnings` in CI.
//!
//!     rustc --edition 2024 --crate-type lib broken/b07_denied_lint.rs
//!
//! Lesson: lints have levels (allow / warn / deny / forbid). `-D warnings` on the
//! command line (or `#![deny(...)]` in code) turns warnings into hard errors.

#![deny(unused_mut)]

pub fn double(x: i32) -> i32 {
    let mut result = x * 2;
    result
}
