//! b07 — two mutable borrows into one slice (E0499)
//!
//! Task: implement the swap-with-adjustment without `unsafe` and without `slice::swap`.
//! Run:  rustc --edition 2024 --crate-type lib broken/b07_two_mut_elements.rs
//!
//! Hint 1: The borrow checker does not reason about index values; `v[i]` and `v[j]` both borrow all of `v`.
//! Hint 2: `split_at_mut` (or `get_disjoint_mut`) proves disjointness for you.

pub fn transfer(v: &mut [i64], from: usize, to: usize, amount: i64) {
    assert!(from < to);
    let a = &mut v[from];
    let b = &mut v[to];
    *a -= amount;
    *b += amount;
}
