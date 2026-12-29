//! b04 — E0005: refutable pattern in local binding
//! `let` needs an *irrefutable* pattern (one that always matches). Fix it two ways:
//! (1) with `let ... else`, (2) with `if let` / `match`. Keep the behaviour:
//! return 0 when there is no first word.
//! Run: rustc --edition 2024 --crate-type lib broken/b04_refutable_let.rs

pub fn first_word_len(s: &str) -> usize {
    let Some(word) = s.split_whitespace().next();
    word.len()
}
