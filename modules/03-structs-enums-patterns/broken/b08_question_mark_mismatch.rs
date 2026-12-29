//! b08 — E0277: the `?` operator can only be used on `Result`s, not `Option`s, in a function that returns `Result`
//! `?` on an `Option` only works in a function returning `Option` (and `?` on a
//! `Result` only in one returning a compatible `Result`). Keep the signature
//! (`Result<u32, String>`) and fix the body.
//! Run: rustc --edition 2024 --crate-type lib broken/b08_question_mark_mismatch.rs
//! Hint: convert the Option into a Result first: `.ok_or(...)` / `.ok_or_else(...)`.

pub fn second_number(csv: &str) -> Result<u32, String> {
    let field = csv.split(',').nth(1)?;
    field.trim().parse::<u32>().map_err(|e| e.to_string())
}
