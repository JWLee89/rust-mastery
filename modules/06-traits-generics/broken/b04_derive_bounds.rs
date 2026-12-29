// Make it compile: typed IDs that are cheap to copy, for ANY entity type.
// Run: rustc --edition 2024 --crate-type lib broken/b04_derive_bounds.rs
// Expected error: E0599 (the method `clone` exists for struct `Id<User>`, but its trait bounds
// were not satisfied). Remove the `.clone()` call and you get E0382 (use of moved value) instead.
// Goal: do NOT add `#[derive(Clone, Copy)]` to `User` (in real code it may hold a socket).
// Explain what bound `#[derive(Clone, Copy)]` put on the generated impls, then fix `Id<T>`.

use std::marker::PhantomData;

pub struct User {
    pub name: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Id<T> {
    raw: u64,
    _marker: PhantomData<T>,
}

impl<T> Id<T> {
    pub fn new(raw: u64) -> Self {
        Id { raw, _marker: PhantomData }
    }
}

pub fn demo() -> (u64, u64) {
    let a: Id<User> = Id::new(7);
    let b = a.clone();
    let c = a; // should be a copy
    (a.raw + b.raw, c.raw)
}
