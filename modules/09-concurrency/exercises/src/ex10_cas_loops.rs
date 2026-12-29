//! # ex10 — compare-and-swap loops
//!
//! **Difficulty:** ★★★
//!
//! **Concepts:** `compare_exchange` vs `compare_exchange_weak` (spurious failure),
//! the CAS loop pattern (load, compute, CAS, retry with the freshly observed value),
//! `try_update` (formerly `fetch_update`), one-time claiming, overflow-free id allocation,
//! racy lazy initialization.
//! (Patterns from *Rust Atomics and Locks*, ch. 2.)
//!
//! **Hints (read one at a time, only when stuck):**
//! 1. CAS loop: load once, compute `new`, `compare_exchange_weak(current, new, ..)`; on `Err(actual)` retry with `actual` (no reload needed).
//! 2. For a single attempt (no loop) use the strong `compare_exchange`.
//! 3. `try_update` (formerly `fetch_update`) is a ready-made CAS loop: return `None` to abort. Beware `bool::then_some(n + 1)`: its argument is evaluated eagerly.
//!
//! **Run:** `cargo test -p m09-exercises ex10`

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// Atomically adds `n` to `a` but never lets it exceed `max` (it clamps at `max`).
/// Returns the value BEFORE the update.
pub fn saturating_add(a: &AtomicU32, n: u32, max: u32) -> u32 {
    todo!()
}

/// Returns `true` for exactly one caller: the first to flip `flag` from false to true.
pub fn claim_once(flag: &AtomicBool) -> bool {
    todo!()
}

/// Hands out ids `0, 1, ..., limit - 1` exactly once each, then `None` forever, never
/// wrapping around, even under heavy contention.
#[derive(Debug)]
pub struct IdAllocator {
    next: AtomicU32,
    limit: u32,
}

impl IdAllocator {
    pub const fn new(limit: u32) -> Self {
        todo!()
    }

    pub fn allocate(&self) -> Option<u32> {
        todo!()
    }
}

/// Racy lazy initialization: `cell == 0` means "not initialized". If uninitialized, compute
/// `init()` and try to store it; if another thread won the race, return ITS value instead.
/// All callers observe the same value. `init` must never return 0.
pub fn get_or_init(cell: &AtomicU64, init: impl FnOnce() -> u64) -> u64 {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::sync::atomic::AtomicUsize;
    use std::thread;

    #[test]
    fn saturating_add_single_thread() {
        let a = AtomicU32::new(5);
        assert_eq!(saturating_add(&a, 3, 10), 5);
        assert_eq!(a.load(Ordering::Relaxed), 8);
        assert_eq!(saturating_add(&a, 3, 10), 8);
        assert_eq!(a.load(Ordering::Relaxed), 10);
        assert_eq!(saturating_add(&a, 3, 10), 10);
        assert_eq!(a.load(Ordering::Relaxed), 10);
    }

    #[test]
    fn saturating_add_no_u32_overflow() {
        let a = AtomicU32::new(u32::MAX - 1);
        saturating_add(&a, 10, u32::MAX);
        assert_eq!(a.load(Ordering::Relaxed), u32::MAX);
    }

    #[test]
    fn saturating_add_concurrent() {
        let a = AtomicU32::new(0);
        thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    for _ in 0..1000 {
                        saturating_add(&a, 1, 5000);
                    }
                });
            }
        });
        assert_eq!(a.load(Ordering::Relaxed), 5000);

        let b = AtomicU32::new(0);
        thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    for _ in 0..1000 {
                        saturating_add(&b, 1, u32::MAX);
                    }
                });
            }
        });
        assert_eq!(b.load(Ordering::Relaxed), 8000, "no lost updates");
    }

    #[test]
    fn claim_once_has_one_winner() {
        let flag = AtomicBool::new(false);
        let winners = AtomicUsize::new(0);
        thread::scope(|s| {
            for _ in 0..16 {
                s.spawn(|| {
                    if claim_once(&flag) {
                        winners.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });
        assert_eq!(winners.load(Ordering::Relaxed), 1);
        assert!(!claim_once(&flag));
    }

    #[test]
    fn ids_unique_and_bounded() {
        let alloc = IdAllocator::new(5000);
        let ids: Vec<u32> = thread::scope(|s| {
            let hs: Vec<_> = (0..8)
                .map(|_| {
                    s.spawn(|| {
                        (0..1000)
                            .filter_map(|_| alloc.allocate())
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        assert_eq!(ids.len(), 5000, "8000 requests, only 5000 ids");
        let set: HashSet<u32> = ids.into_iter().collect();
        assert_eq!(set, (0..5000).collect());
        assert_eq!(alloc.allocate(), None);
    }

    #[test]
    fn id_allocator_never_wraps_at_u32_max() {
        let alloc = IdAllocator::new(u32::MAX);
        alloc.next.store(u32::MAX - 2, Ordering::Relaxed);
        assert_eq!(alloc.allocate(), Some(u32::MAX - 2));
        assert_eq!(alloc.allocate(), Some(u32::MAX - 1));
        assert_eq!(alloc.allocate(), None);
        assert_eq!(alloc.allocate(), None);
        assert_eq!(alloc.next.load(Ordering::Relaxed), u32::MAX);
    }

    #[test]
    fn zero_limit() {
        assert_eq!(IdAllocator::new(0).allocate(), None);
    }

    #[test]
    fn lazy_init_agrees() {
        let cell = AtomicU64::new(0);
        let calls = AtomicUsize::new(0);
        let seen: Vec<u64> = thread::scope(|s| {
            let hs: Vec<_> = (0..8u64)
                .map(|t| {
                    let (cell, calls) = (&cell, &calls);
                    s.spawn(move || {
                        get_or_init(cell, || {
                            calls.fetch_add(1, Ordering::Relaxed);
                            100 + t
                        })
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert!(seen.iter().all(|&v| v == seen[0]), "{seen:?}");
        assert_eq!(cell.load(Ordering::Relaxed), seen[0]);
        assert!(calls.load(Ordering::Relaxed) >= 1);
        // Once initialized, init is not called again.
        assert_eq!(get_or_init(&cell, || unreachable!()), seen[0]);
    }
}
