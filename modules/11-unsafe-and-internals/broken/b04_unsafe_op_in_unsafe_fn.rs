//! b04 — an `unsafe fn` body is not an `unsafe` block (lint `unsafe_op_in_unsafe_fn`)
//!
//! In edition 2024 this lint warns by default; this project denies it (as many real
//! codebases do), so it's an error here.
//!
//! Task: make it compile without removing the `deny`, and document the contract.
//! Run:  rustc --edition 2024 --crate-type lib broken/b04_unsafe_op_in_unsafe_fn.rs
//!
//! Hint 1: `unsafe fn` means "callers must uphold a contract". It no longer means "the body
//!         may do anything unsafe". Each unsafe operation needs its own `unsafe { }`.
//! Hint 2: Add a `# Safety` section to the doc comment (clippy: `missing_safety_doc`) and a
//!         `// SAFETY:` comment on the block that refers to it.

#![deny(unsafe_op_in_unsafe_fn)]

/// Returns the element at `i` without bounds checking.
pub unsafe fn get_unchecked_i32(xs: &[i32], i: usize) -> i32 {
    *xs.as_ptr().add(i)
}
