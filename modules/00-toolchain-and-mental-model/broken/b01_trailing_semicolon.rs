//! broken/b01 — "expected `i32`, found `()`"  (expected error: E0308)
//!
//! Task: make this file compile WITHOUT changing any function signature.
//! First run it and read the WHOLE error, top to bottom (the `help:` line tells you the fix).
//!
//!     rustc --edition 2024 --crate-type lib broken/b01_trailing_semicolon.rs
//!     rustc --explain E0308
//!
//! Lesson: blocks are expressions; a trailing `;` turns the last expression into a
//! statement, so the block evaluates to `()`. Which pipeline stage reports this?

pub fn area(width: i32, height: i32) -> i32 {
    width * height;
}

pub fn perimeter(width: i32, height: i32) -> i32 {
    2 * (width + height)
}
