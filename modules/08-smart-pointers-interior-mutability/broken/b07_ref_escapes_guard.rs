//! b07 — returning a plain reference out of a `RefCell` guard (E0515)
//!
//! Task: let callers read the first item without cloning the whole vector.
//! Run:  rustc --edition 2024 --crate-type lib broken/b07_ref_escapes_guard.rs
//!
//! Hint 1: The `Ref` guard is a temporary that dies at the end of the function. When it dies,
//!         the RefCell would think nobody is reading any more.
//! Hint 2: Return the guard itself, projected with `Ref::map`. Or return a copy.

use std::cell::RefCell;

pub struct Inbox {
    items: RefCell<Vec<String>>,
}

impl Inbox {
    pub fn first(&self) -> &String {
        &self.items.borrow()[0]
    }
}
