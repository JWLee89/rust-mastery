//! b04 — `Cell::get` on a non-`Copy` type (E0599)
//!
//! Task: keep the `Cell` (the struct must stay mutable through `&self`) and make `current` work.
//! Run:  rustc --edition 2024 --crate-type lib broken/b04_cell_get_string.rs
//!
//! Hint 1: `get` copies the value out. A `String` can't be copied, only cloned or moved.
//! Hint 2: Look at `Cell::take` and `Cell::replace`. Or is `RefCell` the better tool here?

use std::cell::Cell;

pub struct Status {
    text: Cell<String>,
}

impl Status {
    pub fn current(&self) -> String {
        self.text.get()
    }
}
