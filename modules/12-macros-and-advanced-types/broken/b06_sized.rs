// Make it compile: a generic "shout" helper that should accept `&str` and `&[u8]`-like data.
// Run: rustc --edition 2024 --crate-type lib broken/b06_sized.rs
// Expected error: E0277 (the size for values of type `str` cannot be known at compilation time)
// Goal: change only the signature of `shout`. Do not change the call sites.

use std::fmt::Display;

pub fn shout<T: Display>(t: &T) -> String {
    format!("{t}!")
}

pub fn demo() -> String {
    let s: &str = "hi";
    shout(s)
}
