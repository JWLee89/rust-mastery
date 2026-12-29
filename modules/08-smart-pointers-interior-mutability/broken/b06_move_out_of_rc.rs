//! b06 — moving out of an `Rc` (E0507)
//!
//! Task: return the `String` inside the `Rc`. Make it work even if other owners still exist.
//! Run:  rustc --edition 2024 --crate-type lib broken/b06_move_out_of_rc.rs
//!
//! Hint 1: Only `Box` allows moving out with `*`. Other owners may still be reading the value.
//! Hint 2: `Rc::try_unwrap`, `Rc::unwrap_or_clone`, or just `(*rc).clone()`.

use std::rc::Rc;

pub fn into_string(rc: Rc<String>) -> String {
    *rc
}
