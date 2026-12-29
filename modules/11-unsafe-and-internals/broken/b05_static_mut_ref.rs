//! b05 — references to `static mut` are denied in edition 2024 (`static_mut_refs`)
//!
//! Task: make it compile with **no `unsafe` at all**, and make it correct when called from
//! many threads at once.
//! Run:  rustc --edition 2024 --crate-type lib broken/b05_static_mut_ref.rs
//!
//! Hint 1: `&COUNTER` (even implicitly, e.g. via a method call taking `&self`) creates a
//!         shared reference that any other access could alias. That's instant UB.
//! Hint 2: Atomics have interior mutability and can live in a plain `static`.
//! Hint 3: Notice that only the `NAMES` lines error. `COUNTER += 1` creates no reference, so
//!         it compiles, but two threads calling `next_id` at once is still a data race (UB).
//!         Fix both.

static mut COUNTER: u64 = 0;
static mut NAMES: Vec<String> = Vec::new();

pub fn next_id() -> u64 {
    unsafe {
        COUNTER += 1;
        COUNTER
    }
}

pub fn register(name: &str) -> usize {
    unsafe {
        NAMES.push(name.to_string());
        NAMES.len()
    }
}
