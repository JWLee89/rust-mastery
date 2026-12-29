//! b03 — E0499: cannot borrow as mutable more than once at a time
//! Make it compile so that `swap_ends` swaps the first and last element.
//! Do not use `unsafe`. There are at least three good fixes; find two.
//! Run: rustc --edition 2024 --crate-type lib broken/b03_two_mut_borrows.rs
//! Hint: `slice::swap`, `split_at_mut`, `split_first_mut`/`split_last_mut`.

pub fn swap_ends(v: &mut [i32]) {
    if v.len() < 2 {
        return;
    }
    let last = v.len() - 1;
    let a = &mut v[0];
    let b = &mut v[last];
    std::mem::swap(a, b);
}
