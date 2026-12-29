//! b02 — E0507 (cannot move out of `self`...behind a shared reference) + E0308
//! Make `title` compile WITHOUT cloning the whole `Doc`, and without changing
//! its signature. Then fix `into_title`: its name promises ownership transfer
//! (`into_*` = consumes self), so change the receiver rather than cloning.
//! Run: rustc --edition 2024 --crate-type lib broken/b02_move_out_of_borrow.rs
//! Hint: `match *self` says "match the place itself"; a by-value binding then
//! tries to *move* the String out of something you only borrowed.

pub enum Doc {
    Titled(String),
    Untitled,
}

impl Doc {
    pub fn title(&self) -> &str {
        match *self {
            Doc::Titled(t) => &t,
            Doc::Untitled => "(untitled)",
        }
    }

    pub fn into_title(&self) -> Option<String> {
        match self {
            Doc::Titled(t) => Some(t),
            Doc::Untitled => None,
        }
    }
}
