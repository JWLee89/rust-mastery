//! broken/b02 — "cannot assign twice to immutable variable"  (expected error: E0384)
//!
//! Task: make it compile with the smallest change. Then ask yourself: could you
//! rewrite `count_evens` with no `mut` at all? (Hint: iterators, module 05.)
//!
//!     rustc --edition 2024 --crate-type lib broken/b02_immutable_binding.rs
//!
//! Lesson: bindings are immutable by default; `mut` is opt-in and visible at the
//! declaration, so a reader knows exactly which names can change.

pub fn count_evens(numbers: &[i32]) -> usize {
    let count = 0;
    for n in numbers {
        if n % 2 == 0 {
            count += 1;
        }
    }
    count
}
