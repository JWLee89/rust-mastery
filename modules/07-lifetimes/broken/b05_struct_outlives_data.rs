//! b05 — a struct holding a reference would outlive its data (E0515)
//!
//! Task: make `build` compile. Keep `Parser<'a>` borrowing (no `String` field!).
//! Run:  rustc --edition 2024 --crate-type lib broken/b05_struct_outlives_data.rs
//!
//! Hint 1: `Parser<'a>` must not outlive the `&'a str` it was built from.
//! Hint 2: Who should own the input? The caller.

pub struct Parser<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    pub fn new(input: &'a str) -> Self {
        Parser { input, pos: 0 }
    }
    pub fn rest(&self) -> &'a str {
        &self.input[self.pos..]
    }
}

pub fn build() -> Parser<'static> {
    let owned = String::from("let x = 1;");
    Parser::new(&owned)
}
