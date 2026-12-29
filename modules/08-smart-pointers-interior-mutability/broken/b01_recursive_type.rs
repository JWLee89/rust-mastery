//! b01 — a recursive type without indirection (E0072)
//!
//! Task: make this compile while keeping the cons-list shape.
//! Run:  rustc --edition 2024 --crate-type lib broken/b01_recursive_type.rs
//!
//! Hint 1: What is `size_of::<List>()`? Try to compute it by hand.
//! Hint 2: A pointer has a fixed size no matter what it points to.

pub enum List {
    Cons(i32, List),
    Nil,
}

pub fn sum(list: &List) -> i32 {
    match list {
        List::Cons(v, rest) => v + sum(rest),
        List::Nil => 0,
    }
}
