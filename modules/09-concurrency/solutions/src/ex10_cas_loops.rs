//! # ex10 — compare-and-swap loops (solution)
//!
//! **Difficulty:** ★★★
//!
//! **Concepts:** `compare_exchange` vs `compare_exchange_weak` (spurious failure),
//! the CAS loop pattern (load, compute, CAS, retry with the freshly observed value),
//! `try_update` (formerly `fetch_update`), one-time claiming, overflow-free id allocation,
//! racy lazy initialization.
//! (Patterns from *Rust Atomics and Locks*, ch. 2.)
//!
//! **Run:** `cargo test -p m09-solutions ex10`

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// Atomically adds `n` to `a` but never lets it exceed `max` (it clamps at `max`).
/// Returns the value BEFORE the update.
pub fn saturating_add(a: &AtomicU32, n: u32, max: u32) -> u32 {
    let mut current = a.load(Ordering::Relaxed);
    loop {
        let new = current.saturating_add(n).min(max);
        // `_weak` may fail spuriously even if the value matched (on LL/SC architectures
        // like older ARM), which is fine inside a loop and can compile to tighter code.
        match a.compare_exchange_weak(current, new, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(prev) => return prev,
            // On failure we get the value someone else wrote: retry from THAT, no reload.
            Err(actual) => current = actual,
        }
    }
}

/// Returns `true` for exactly one caller: the first to flip `flag` from false to true.
pub fn claim_once(flag: &AtomicBool) -> bool {
    // A single strong CAS: no loop, so use the strong version (weak could fail spuriously
    // and wrongly report "someone else claimed it"). Acquire on success so the winner
    // sees anything published before the flag was last reset (Release) by someone else.
    flag.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_ok()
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
        Self {
            next: AtomicU32::new(0),
            limit,
        }
    }

    pub fn allocate(&self) -> Option<u32> {
        // Why not `fetch_add` + check? Because the increment happens even when we then
        // reject it: with enough callers the counter itself overflows and wraps to 0,
        // handing out duplicate ids. `try_update` (long called `fetch_update`, which is
        // deprecated on current stable) is a CAS loop that only writes when the closure
        // returns Some, so the counter never moves past `limit`.
        //
        // Careful: `(n < limit).then_some(n + 1)` would be a BUG here. `then_some`'s
        // argument is evaluated eagerly, so `n + 1` overflows (panics in debug) when
        // `n == u32::MAX`. `then` with a closure is lazy and correct.
        #[allow(clippy::unnecessary_lazy_evaluations)] // laziness is load-bearing
        self.next
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                (n < self.limit).then(|| n + 1)
            })
            .ok()
    }
}

/// Racy lazy initialization: `cell == 0` means "not initialized". If uninitialized, compute
/// `init()` and try to store it; if another thread won the race, return ITS value instead.
/// All callers observe the same value. `init` must never return 0.
pub fn get_or_init(cell: &AtomicU64, init: impl FnOnce() -> u64) -> u64 {
    let v = cell.load(Ordering::Acquire);
    if v != 0 {
        return v;
    }
    let mine = init();
    assert_ne!(mine, 0, "0 is the 'uninitialized' sentinel");
    // Several threads may run `init` concurrently (that is the "racy" part, acceptable when
    // init is cheap and pure). Only the first CAS wins; losers adopt the winner's value.
    match cell.compare_exchange(0, mine, Ordering::AcqRel, Ordering::Acquire) {
        Ok(_) => mine,
        Err(winner) => winner,
    }
}

// Alternative approaches:
// - `std::sync::OnceLock` / `LazyLock` do non-racy one-time init (init runs once, others
//   block), and work for any T, not just non-zero integers.
// - On x86-64 every CAS is "strong" (`lock cmpxchg`); on aarch64 with LSE atomics (all
//   Apple silicon) both compile to `cas`. The weak/strong split matters on LL/SC targets.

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
