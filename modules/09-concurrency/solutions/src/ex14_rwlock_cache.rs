//! # ex14 — a concurrent cache with `RwLock` (solution)
//!
//! **Difficulty:** ★★★
//!
//! **Concepts:** `RwLock` (many readers XOR one writer), read-mostly workloads,
//! double-checked locking (re-check under the write lock), why you cannot "upgrade" a read
//! guard in std, hit/miss counters with atomics, holding a write lock during a slow
//! computation as a trade-off.
//!
//! **Run:** `cargo test -p m09-solutions ex14`

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::RwLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
}

#[derive(Debug)]
pub struct Cache<K, V> {
    map: RwLock<HashMap<K, V>>,
    hits: AtomicU64,
    misses: AtomicU64,
}

impl<K: Eq + Hash, V: Clone> Default for Cache<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Eq + Hash, V: Clone> Cache<K, V> {
    pub fn new() -> Self {
        Self {
            map: RwLock::new(HashMap::new()),
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
        }
    }

    /// Looks up `key` under a READ lock (many threads can do this at once). Counts a hit
    /// or a miss. Returns a clone: we cannot return a reference that outlives the guard.
    pub fn get(&self, key: &K) -> Option<V> {
        let found = self.map.read().unwrap().get(key).cloned();
        // The read guard was a temporary, already dropped: count outside the lock.
        let counter = if found.is_some() {
            &self.hits
        } else {
            &self.misses
        };
        counter.fetch_add(1, Relaxed);
        found
    }

    pub fn insert(&self, key: K, value: V) -> Option<V> {
        self.map.write().unwrap().insert(key, value)
    }

    pub fn remove(&self, key: &K) -> Option<V> {
        self.map.write().unwrap().remove(key)
    }

    pub fn len(&self) -> usize {
        self.map.read().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the cached value, or computes it with `compute`, stores it and returns it.
    /// Even if many threads miss on the same key at the same time, `compute` runs AT MOST
    /// ONCE per key (as long as the key isn't removed in between).
    pub fn get_or_insert_with(&self, key: K, compute: impl FnOnce() -> V) -> V {
        // Fast path: shared read lock.
        if let Some(v) = self.map.read().unwrap().get(&key) {
            self.hits.fetch_add(1, Relaxed);
            return v.clone();
        }
        // The read guard (a temporary in the `if let` scrutinee) is dropped at the end of
        // the `if let` statement. Holding it while calling write() below would deadlock
        // on ourselves (or panic: std documents re-entrant locking as unspecified).

        // Slow path: exclusive write lock. std's RwLock has no upgrade from read to write,
        // so another thread may have inserted the key between our read and write locks.
        // Double-check under the write lock: the entry API does exactly that.
        let mut map = self.map.write().unwrap();
        let mut computed = false;
        let v = map
            .entry(key)
            .or_insert_with(|| {
                computed = true;
                // Trade-off: computing while holding the write lock blocks ALL readers.
                // That buys "exactly once" cheaply; see Alternative approaches.
                compute()
            })
            .clone();
        drop(map);
        if computed {
            self.misses.fetch_add(1, Relaxed);
        } else {
            self.hits.fetch_add(1, Relaxed);
        }
        v
    }

    pub fn stats(&self) -> CacheStats {
        CacheStats {
            hits: self.hits.load(Relaxed),
            misses: self.misses.load(Relaxed),
        }
    }
}

// Alternative approaches:
// - Slow `compute`: store `Arc<OnceLock<V>>` per key. Take the write lock only to insert
//   the empty OnceLock, release it, then `get_or_init(compute)` outside the map lock. Other
//   keys stay readable; same-key callers block on the OnceLock.
// - Heavy write traffic: shard the map (N RwLocks chosen by hash), or use `dashmap`.
// - RwLock is not free: a read lock is still an atomic RMW on a shared counter. Under
//   very high read concurrency that cache line ping-pongs; benchmark against Mutex.

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;
    use std::sync::atomic::AtomicUsize;
    use std::thread;

    #[test]
    fn basic_get_insert_remove() {
        let c: Cache<&str, i32> = Cache::new();
        assert!(c.is_empty());
        assert_eq!(c.get(&"a"), None);
        assert_eq!(c.insert("a", 1), None);
        assert_eq!(c.insert("a", 2), Some(1));
        assert_eq!(c.get(&"a"), Some(2));
        assert_eq!(c.len(), 1);
        assert_eq!(c.remove(&"a"), Some(2));
        assert_eq!(c.get(&"a"), None);
        assert_eq!(c.stats(), CacheStats { hits: 1, misses: 2 });
    }

    #[test]
    fn get_or_insert_with_computes_once_single_thread() {
        let c = Cache::new();
        let mut calls = 0;
        assert_eq!(
            c.get_or_insert_with(1, || {
                calls += 1;
                "one".to_string()
            }),
            "one"
        );
        assert_eq!(
            c.get_or_insert_with(1, || {
                calls += 1;
                "uno".to_string()
            }),
            "one"
        );
        assert_eq!(calls, 1);
        assert_eq!(c.stats(), CacheStats { hits: 1, misses: 1 });
    }

    #[test]
    fn get_or_insert_with_computes_once_per_key_under_contention() {
        let c: Cache<u32, u64> = Cache::new();
        let computes = AtomicUsize::new(0);
        let start = Barrier::new(8);
        thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    start.wait(); // maximize the chance that threads miss simultaneously
                    for key in 0..50u32 {
                        let v = c.get_or_insert_with(key, || {
                            computes.fetch_add(1, Relaxed);
                            u64::from(key) * 10
                        });
                        assert_eq!(v, u64::from(key) * 10);
                    }
                });
            }
        });
        assert_eq!(computes.load(Relaxed), 50, "exactly one compute per key");
        assert_eq!(c.len(), 50);
        let st = c.stats();
        assert_eq!(st.misses, 50);
        assert_eq!(st.hits + st.misses, 8 * 50);
    }

    #[test]
    fn concurrent_readers_see_inserted_values() {
        let c: Cache<u32, u32> = Cache::default();
        for i in 0..100 {
            c.insert(i, i * i);
        }
        thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    for i in 0..100 {
                        assert_eq!(c.get(&i), Some(i * i));
                    }
                });
            }
        });
        assert_eq!(c.stats().hits, 800);
    }

    #[test]
    fn cache_is_sync_when_contents_are() {
        fn assert_sync<T: Sync>() {}
        assert_sync::<Cache<String, Vec<u8>>>();
    }
}
