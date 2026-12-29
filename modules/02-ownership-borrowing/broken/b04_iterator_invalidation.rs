//! b04 — E0502: cannot borrow as mutable because it is also borrowed as immutable
//! The classic C++ iterator-invalidation bug, caught at compile time.
//! Make it compile: append a doubled copy of every even number to the end of `v`.
//! Run: rustc --edition 2024 --crate-type lib broken/b04_iterator_invalidation.rs
//! Hint: why would `push` during iteration be a use-after-free in C++?

pub fn append_doubled_evens(v: &mut Vec<i32>) {
    for x in v.iter() {
        if x % 2 == 0 {
            v.push(x * 2);
        }
    }
}
