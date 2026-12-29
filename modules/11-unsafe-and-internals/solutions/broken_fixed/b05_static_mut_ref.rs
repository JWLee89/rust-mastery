//! b05 fixed. Any `&STATIC_MUT` could alias another thread's (or another function's)
//! `&mut`, so edition 2024 denies creating them (`static_mut_refs`). `COUNTER += 1` compiled,
//! but it was a data race. Statics with interior mutability fix both, with zero unsafe.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);
static NAMES: Mutex<Vec<String>> = Mutex::new(Vec::new()); // Mutex::new is const

pub fn next_id() -> u64 {
    // fetch_add returns the *previous* value.
    COUNTER.fetch_add(1, Ordering::Relaxed) + 1
}

pub fn register(name: &str) -> usize {
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    names.push(name.to_string());
    names.len()
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        let a = super::next_id();
        assert!(super::next_id() > a);
        assert!(super::register("x") >= 1);
    }
}
