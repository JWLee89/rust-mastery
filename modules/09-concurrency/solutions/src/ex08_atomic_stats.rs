//! # ex08 — lock-free statistics with atomics (solution)
//!
//! **Difficulty:** ★★
//!
//! **Concepts:** `AtomicU64`, `fetch_add` / `fetch_min` / `fetch_max`, `Ordering::Relaxed`
//! (atomicity without ordering), a `static` atomic as a global counter, why a multi-field
//! snapshot of independent atomics is NOT a consistent snapshot.
//!
//! **Run:** `cargo test -p m09-solutions ex08`

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Global, process-wide request id generator. Statics must be `Sync`; atomics are.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Returns a unique id (1, 2, 3, ...) even when called concurrently from many threads.
pub fn next_request_id() -> u64 {
    // fetch_add is a single indivisible read-modify-write (on aarch64: `ldadd`, on
    // x86-64: `lock xadd`). Two threads can never get the same value. Relaxed is fine:
    // we need uniqueness, not ordering relative to other memory.
    NEXT_ID.fetch_add(1, Relaxed)
}

/// A point-in-time view of `Stats`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Snapshot {
    pub count: u64,
    pub sum: u64,
    pub min: Option<u64>,
    pub max: Option<u64>,
}

impl Snapshot {
    /// Mean of recorded values, `None` if nothing was recorded.
    pub fn mean(&self) -> Option<f64> {
        (self.count > 0).then_some(self.sum as f64 / self.count as f64)
    }
}

/// Thread-safe statistics recorder. All methods take `&self`: share it with `&Stats`
/// (scoped threads) or `Arc<Stats>`; no Mutex needed.
#[derive(Debug)]
pub struct Stats {
    count: AtomicU64,
    sum: AtomicU64,
    min: AtomicU64,
    max: AtomicU64,
}

impl Default for Stats {
    fn default() -> Self {
        Self::new()
    }
}

impl Stats {
    /// `const` so it can initialize a `static STATS: Stats = Stats::new();`.
    pub const fn new() -> Self {
        Self {
            count: AtomicU64::new(0),
            sum: AtomicU64::new(0),
            // Sentinels: any real value will replace these via fetch_min / fetch_max.
            min: AtomicU64::new(u64::MAX),
            max: AtomicU64::new(0),
        }
    }

    /// Records one value.
    pub fn record(&self, v: u64) {
        // Four independent RMWs. Each is atomic; together they are NOT one atomic step.
        self.count.fetch_add(1, Relaxed);
        self.sum.fetch_add(v, Relaxed);
        self.min.fetch_min(v, Relaxed);
        self.max.fetch_max(v, Relaxed);
    }

    /// Reads all fields. Only guaranteed consistent when no `record` is running
    /// concurrently (e.g. after joining the writer threads): a reader racing a writer may see
    /// the new `count` but the old `sum`.
    pub fn snapshot(&self) -> Snapshot {
        let count = self.count.load(Relaxed);
        Snapshot {
            count,
            sum: self.sum.load(Relaxed),
            min: (count > 0).then(|| self.min.load(Relaxed)),
            max: (count > 0).then(|| self.max.load(Relaxed)),
        }
    }

    /// Resets to the empty state and returns what was there. Uses `swap` so that each
    /// field's old value is read-and-replaced atomically (no lost updates per field).
    pub fn take(&self) -> Snapshot {
        let count = self.count.swap(0, Relaxed);
        let sum = self.sum.swap(0, Relaxed);
        let min = self.min.swap(u64::MAX, Relaxed);
        let max = self.max.swap(0, Relaxed);
        Snapshot {
            count,
            sum,
            min: (count > 0).then_some(min),
            max: (count > 0).then_some(max),
        }
    }
}

// Alternative approaches:
// - Need a consistent multi-field snapshot under concurrency? Put the fields in a
//   `Mutex<Inner>` (simple, and fast when uncontended), or use a seqlock.
// - Under heavy contention, one hot cache line is the bottleneck: shard the counters per
//   thread with cache-line padding (ex09) and sum on read.

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::thread;

    #[test]
    fn empty_stats() {
        let s = Stats::new();
        let snap = s.snapshot();
        assert_eq!(
            snap,
            Snapshot {
                count: 0,
                sum: 0,
                min: None,
                max: None
            }
        );
        assert_eq!(snap.mean(), None);
    }

    #[test]
    fn single_thread_record() {
        let s = Stats::default();
        for v in [5, 1, 9, 3] {
            s.record(v);
        }
        let snap = s.snapshot();
        assert_eq!(snap.count, 4);
        assert_eq!(snap.sum, 18);
        assert_eq!(snap.min, Some(1));
        assert_eq!(snap.max, Some(9));
        assert_eq!(snap.mean(), Some(4.5));
    }

    #[test]
    fn concurrent_record() {
        let s = Stats::new();
        thread::scope(|sc| {
            for t in 0..8u64 {
                let s = &s;
                sc.spawn(move || {
                    for i in 0..10_000u64 {
                        s.record(t * 10_000 + i);
                    }
                });
            }
        });
        let snap = s.snapshot();
        assert_eq!(snap.count, 80_000);
        assert_eq!(snap.sum, (0..80_000u64).sum::<u64>());
        assert_eq!(snap.min, Some(0));
        assert_eq!(snap.max, Some(79_999));
    }

    #[test]
    fn take_resets() {
        let s = Stats::new();
        s.record(10);
        s.record(20);
        let t = s.take();
        assert_eq!((t.count, t.sum, t.min, t.max), (2, 30, Some(10), Some(20)));
        assert_eq!(s.snapshot().count, 0);
        assert_eq!(s.snapshot().min, None);
        s.record(7);
        assert_eq!(s.snapshot().min, Some(7));
        assert_eq!(s.snapshot().max, Some(7));
    }

    #[test]
    fn stats_can_be_static() {
        static GLOBAL: Stats = Stats::new();
        GLOBAL.record(3);
        assert!(GLOBAL.snapshot().count >= 1);
    }

    #[test]
    fn ids_are_unique_across_threads() {
        let ids: Vec<u64> = thread::scope(|s| {
            let hs: Vec<_> = (0..8)
                .map(|_| s.spawn(|| (0..1000).map(|_| next_request_id()).collect::<Vec<_>>()))
                .collect();
            hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        let set: HashSet<u64> = ids.iter().copied().collect();
        assert_eq!(set.len(), 8000);
        assert!(!set.contains(&0), "ids start at 1");
    }
}
