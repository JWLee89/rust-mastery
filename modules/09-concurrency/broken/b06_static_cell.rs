//! broken/b06 — a global hit counter.
//! Goal: make the global thread-safe without `unsafe` and without a lock.
//! Expected error: E0277 (`Cell<u64>` cannot be shared between threads safely; statics must be Sync).
//! Run: rustc --edition 2024 --crate-type lib broken/b06_static_cell.rs
use std::cell::Cell;

static HITS: Cell<u64> = Cell::new(0);

pub fn hit() -> u64 {
    HITS.set(HITS.get() + 1);
    HITS.get()
}
