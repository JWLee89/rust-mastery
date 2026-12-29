//! broken/b05 — two scoped threads write to the same Vec.
//! Goal: give each thread a DISJOINT half (`split_at_mut` or `chunks_mut`).
//! Expected error: E0499 (cannot borrow `v` as mutable more than once at a time).
//! Run: rustc --edition 2024 --crate-type lib broken/b05_two_writers.rs
use std::thread;

pub fn double_all(v: &mut Vec<u32>) {
    let mid = v.len() / 2;
    thread::scope(|s| {
        s.spawn(|| {
            for x in &mut v[..mid] {
                *x *= 2;
            }
        });
        s.spawn(|| {
            for x in &mut v[mid..] {
                *x *= 2;
            }
        });
    });
}
