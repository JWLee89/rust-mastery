//! b07 — returning tokens that borrow from a String created inside the function (E0515)
//!
//! Task: make this compile. Two valid fixes exist; pick one and explain the trade-off.
//! Run:  rustc --edition 2024 --crate-type lib broken/b07_tokens_borrow_local.rs
//!
//! Hint 1: `normalized` is dropped when the function returns; the `&str`s point into it.
//! Hint 2: Either return owned `String`s, or take the already-normalized text as a
//!         parameter so the caller owns it (zero-copy tokens tied to the input's lifetime).

pub fn tokenize(src: &str) -> Vec<&str> {
    let normalized = src.to_lowercase();
    normalized.split_whitespace().collect()
}
