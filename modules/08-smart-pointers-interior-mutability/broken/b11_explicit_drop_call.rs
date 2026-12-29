//! b11 — calling `Drop::drop` yourself (E0040)
//!
//! Task: release the lock guard early, before the slow work.
//! Run:  rustc --edition 2024 --crate-type lib broken/b11_explicit_drop_call.rs
//!
//! Hint 1: If you could call `drop(&mut self)` directly, the destructor would run AGAIN at scope end.
//! Hint 2: `std::mem::drop(x)` takes `x` by value, so the compiler knows it is gone.

pub struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {}
}

pub fn work() {
    let g = Guard;
    g.drop();
    // ... slow work that must not hold the guard ...
}
