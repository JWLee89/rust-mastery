//! b12 — closures returning references don't get elision ("lifetime may not live long enough")
//!
//! Task: make `trim_all` compile while keeping a closure (or equivalent callable) named `trim`.
//! Run:  rustc --edition 2024 --crate-type lib broken/b12_closure_returns_ref.rs
//!
//! Hint 1: Closure signatures are inferred; the input and output get two DIFFERENT unknown lifetimes.
//! Hint 2: Use a `fn` item, or pass the closure through a helper bounded by `for<'a> Fn(&'a str) -> &'a str`.

pub fn trim_all(lines: &[String]) -> Vec<&str> {
    let trim = |s: &str| -> &str { s.trim() };
    lines.iter().map(|l| trim(l)).collect()
}
