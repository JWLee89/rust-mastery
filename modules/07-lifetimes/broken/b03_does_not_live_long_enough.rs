//! b03 — borrowed value does not live long enough (E0597)
//!
//! Task: make `main_like` compile and still print the longest string. Do not change `longest`.
//! Run:  rustc --edition 2024 --crate-type lib broken/b03_does_not_live_long_enough.rs
//!
//! Hint 1: `longest` ties the result to the SHORTER of the two regions.
//! Hint 2: Either move the use inside the inner block or move `b` outward.

pub fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() >= b.len() { a } else { b }
}

pub fn main_like() {
    let a = String::from("a fairly long string");
    let result;
    {
        let b = String::from("xyz");
        result = longest(&a, &b);
    }
    println!("{result}");
}
