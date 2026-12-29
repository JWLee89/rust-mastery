//! b09 — E0515: cannot return reference to local variable
//! Make it compile. Decide: should this function return an owned value?
//! Run: rustc --edition 2024 --crate-type lib broken/b09_return_ref_to_local.rs

pub fn make_greeting(name: &str) -> &str {
    let s = format!("hello, {name}");
    &s
}
