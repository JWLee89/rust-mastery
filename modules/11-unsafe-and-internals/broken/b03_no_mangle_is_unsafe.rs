//! b03 — `#[no_mangle]` is an unsafe attribute in edition 2024
//!
//! Task: make it compile with edition 2024.
//! Run:  rustc --edition 2024 --crate-type lib broken/b03_no_mangle_is_unsafe.rs
//!
//! Hint 1: Two exported symbols with the same name are UB at link time, and the compiler
//!         can't check that. Edition 2024 makes you acknowledge it in the attribute itself.
//! Hint 2: The syntax is `#[unsafe(attribute_name)]`.

#[no_mangle]
pub extern "C" fn m11_add(a: i32, b: i32) -> i32 {
    a.wrapping_add(b)
}
