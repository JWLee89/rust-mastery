//! b04 — the signature links the output to the wrong input ("lifetime may not live long enough")
//!
//! Task: fix the SIGNATURE only, so that both the function and `caller` compile.
//! Run:  rustc --edition 2024 --crate-type lib broken/b04_wrong_link.rs
//!
//! Hint 1: The body always returns something derived from `haystack`. Which input should the output be tied to?
//! Hint 2: `needle` does not need to be related to the output at all.

pub fn find_after<'a, 'b>(haystack: &'a str, needle: &'b str) -> &'b str {
    match haystack.find(needle) {
        Some(i) => &haystack[i + needle.len()..],
        None => "",
    }
}

pub fn caller(text: &str) -> &str {
    let needle = String::from("=");
    find_after(text, &needle)
}
