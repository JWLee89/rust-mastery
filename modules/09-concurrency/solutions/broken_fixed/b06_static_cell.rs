//! b06 fixed. Cause: a `static` is reachable from every thread at once, so its type must be
//! `Sync`; `Cell<u64>: !Sync`.
//! Fix: `AtomicU64` with `fetch_add`. Note the old code also had a race-condition-shaped
//! bug even single-threaded-looking: `set(get() + 1)` then `get()` is two steps; `fetch_add`
//! returns the previous value atomically, so `+ 1` gives THIS call's number.
use std::sync::atomic::{AtomicU64, Ordering};

static HITS: AtomicU64 = AtomicU64::new(0);

pub fn hit() -> u64 {
    HITS.fetch_add(1, Ordering::Relaxed) + 1
}

#[cfg(test)]
mod tests {
    #[test]
    fn increases() {
        let a = super::hit();
        let b = super::hit();
        assert!(b > a);
    }
}
