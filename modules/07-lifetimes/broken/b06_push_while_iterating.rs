//! b06 — mutating a Vec while iterating it (E0502)
//!
//! Task: append to `v` a doubled copy of every even element. Make it compile without `unsafe`.
//! Run:  rustc --edition 2024 --crate-type lib broken/b06_push_while_iterating.rs
//!
//! Hint 1: Pushing may reallocate the buffer — the iterator would point at freed memory.
//! Hint 2: Collect first, then extend. Or iterate by index over the ORIGINAL length.

pub fn double_evens(v: &mut Vec<i32>) {
    for x in v.iter() {
        if x % 2 == 0 {
            v.push(x * 2);
        }
    }
}
