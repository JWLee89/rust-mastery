//! b10 — E0597: borrowed value does not live long enough
//! Make it compile while keeping `longest` as a `&str` that points into a String.
//! Run: rustc --edition 2024 --crate-type lib broken/b10_does_not_live_long_enough.rs
//! Hint: the owner must outlive every borrow of it. Move the owner up a scope.

pub fn pick() -> usize {
    let longest: &str;
    {
        let words = String::from("alpha beta gamma-delta");
        longest = words.split(' ').max_by_key(|w| w.len()).unwrap();
    }
    longest.len()
}
