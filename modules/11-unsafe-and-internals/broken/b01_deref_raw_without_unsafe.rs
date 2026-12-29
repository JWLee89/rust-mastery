//! b01 — dereferencing a raw pointer outside `unsafe` (E0133)
//!
//! Task: make it compile *soundly*. Do not change the signature of `first_or_zero`.
//! Run:  rustc --edition 2024 --crate-type lib broken/b01_deref_raw_without_unsafe.rs
//!
//! Hint 1: Creating a raw pointer is safe; dereferencing it is one of the five superpowers.
//! Hint 2: An `unsafe` block is a promise. Write the `// SAFETY:` comment that justifies it:
//!         why is the pointer valid, aligned and pointing at an initialized `i32` here?

pub fn first_or_zero(xs: &[i32]) -> i32 {
    if xs.is_empty() {
        return 0;
    }
    let p: *const i32 = xs.as_ptr();
    *p
}
