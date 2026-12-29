//! b02 — `extern` blocks must be `unsafe extern` in edition 2024
//!
//! Task: make it compile with edition 2024, and keep `c_strlen` a *safe* function.
//! Run:  rustc --edition 2024 --crate-type lib broken/b02_extern_block_needs_unsafe.rs
//!
//! Hint 1: Declaring a foreign function is itself a promise that the signature is right,
//!         so edition 2024 requires the block to say `unsafe`.
//! Hint 2: Calling `strlen` is still unsafe (it needs a NUL-terminated pointer). Which
//!         argument type makes that precondition impossible to violate from safe code?

use std::ffi::{CStr, c_char};

extern "C" {
    fn strlen(s: *const c_char) -> usize;
}

pub fn c_strlen(s: &CStr) -> usize {
    unsafe { strlen(s.as_ptr()) }
}
