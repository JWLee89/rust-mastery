//! b10 — using a `Weak` as if it were a reference (E0609)
//!
//! Task: return the parent's name, or `None` if the parent is gone.
//! Run:  rustc --edition 2024 --crate-type lib broken/b10_weak_is_not_a_pointer.rs
//!
//! Hint 1: A `Weak` doesn't keep the value alive, so `Weak` can't implement `Deref`.
//!         The value might already have been dropped.
//! Hint 2: `upgrade()` returns `Option<Rc<T>>`.

use std::rc::{Rc, Weak};

pub struct Node {
    pub name: String,
    pub parent: Weak<Node>,
}

pub fn parent_name(n: &Rc<Node>) -> Option<String> {
    Some(n.parent.name.clone())
}
