//! b16 — holding a reference across a mutation of the same map (E0502)
//!
//! Task: count word frequencies and return the count of `focus`. Make it compile; prefer the entry API.
//! Run:  rustc --edition 2024 --crate-type lib broken/b16_entry_vs_double_borrow.rs
//!
//! Hint 1: `first` keeps a shared borrow of `counts` alive while you insert.
//! Hint 2: Copy the value out (`u32` is `Copy`) or re-look it up at the end.

use std::collections::HashMap;

pub fn count(words: &[&str], focus: &str) -> u32 {
    let mut counts: HashMap<&str, u32> = HashMap::new();
    counts.insert(focus, 0);
    let first = counts.get(focus).unwrap();
    for w in words {
        *counts.entry(w).or_insert(0) += 1;
    }
    *first
}
