//! # ex09 — false sharing and `CachePadded<T>` (solution)
//!
//! **Difficulty:** ★★
//!
//! **Concepts:** cache lines (64 B on x86-64, 128 B "destructive interference" on Apple
//! M-series / many aarch64 parts), false sharing, `#[repr(align(N))]`, `Deref`/`DerefMut`
//! newtypes, sharded counters (write locally, sum on read).
//!
//! **Run:** `cargo test -p m09-solutions ex09`

use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Pads and aligns `T` to 128 bytes so two `CachePadded` values never share a cache line
/// (128 covers both 64-byte lines and adjacent-line prefetching / 128-byte lines).
///
/// `repr(align(128))` raises the alignment; since a type's size is always a multiple of its
/// alignment, `size_of::<CachePadded<u8>>() == 128`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[repr(align(128))]
pub struct CachePadded<T> {
    value: T,
}

impl<T> CachePadded<T> {
    pub const fn new(value: T) -> Self {
        Self { value }
    }

    pub fn into_inner(self) -> T {
        self.value
    }
}

// Deref makes `CachePadded<AtomicU64>` usable like an `AtomicU64` (`p.fetch_add(..)`),
// which is exactly what a transparent wrapper/smart pointer should do.
impl<T> Deref for CachePadded<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> DerefMut for CachePadded<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

/// A counter split into `n` padded shards. Writers add to "their" shard (chosen by a hint,
/// e.g. a thread index), so concurrent writers touch different cache lines. Readers sum all
/// shards (slower reads, much faster contended writes).
#[derive(Debug)]
pub struct ShardedCounter {
    shards: Box<[CachePadded<AtomicU64>]>,
}

impl ShardedCounter {
    /// Panics if `n == 0`.
    pub fn new(n: usize) -> Self {
        assert!(n > 0, "need at least one shard");
        Self {
            shards: (0..n)
                .map(|_| CachePadded::new(AtomicU64::new(0)))
                .collect(),
        }
    }

    pub fn shards(&self) -> usize {
        self.shards.len()
    }

    /// Adds `v` to shard `hint % shards()`.
    pub fn add(&self, hint: usize, v: u64) {
        self.shards[hint % self.shards.len()].fetch_add(v, Relaxed);
    }

    /// Sum of all shards. Exact once writers are done; a racing reader gets some value
    /// between the before/after totals.
    pub fn sum(&self) -> u64 {
        self.shards.iter().map(|s| s.load(Relaxed)).sum()
    }
}

// Alternative approaches:
// - `crossbeam_utils::CachePadded` is the production version (it picks 128 on x86-64 and
//   aarch64, 64 or 32 elsewhere).
// - Measuring the effect: see README §Performance for a benchmark sketch; on a 10-core M-series
//   machine, 8 threads hammering adjacent unpadded AtomicU64s are several times slower
//   than padded ones.

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, size_of};
    use std::thread;

    #[test]
    fn layout_is_padded() {
        assert_eq!(align_of::<CachePadded<u8>>(), 128);
        assert_eq!(size_of::<CachePadded<u8>>(), 128);
        assert_eq!(size_of::<CachePadded<AtomicU64>>(), 128);
        assert_eq!(
            size_of::<CachePadded<[u8; 129]>>(),
            256,
            "size rounds up to align"
        );
    }

    #[test]
    fn neighbours_are_on_different_lines() {
        let arr = [CachePadded::new(0u64), CachePadded::new(0u64)];
        let a = &arr[0] as *const _ as usize;
        let b = &arr[1] as *const _ as usize;
        assert_eq!(b - a, 128);
        assert_eq!(a % 128, 0);
    }

    #[test]
    fn deref_and_into_inner() {
        let mut p = CachePadded::new(vec![1, 2]);
        p.push(3); // DerefMut
        assert_eq!(p.len(), 3); // Deref
        assert_eq!(p.into_inner(), vec![1, 2, 3]);
    }

    #[test]
    fn sharded_counter_sums() {
        let c = ShardedCounter::new(8);
        assert_eq!(c.shards(), 8);
        thread::scope(|s| {
            for t in 0..8 {
                let c = &c;
                s.spawn(move || {
                    for _ in 0..10_000 {
                        c.add(t, 1);
                    }
                });
            }
        });
        assert_eq!(c.sum(), 80_000);
    }

    #[test]
    fn hint_wraps_around() {
        let c = ShardedCounter::new(3);
        c.add(0, 1);
        c.add(3, 10);
        c.add(1_000_001, 100);
        assert_eq!(c.sum(), 111);
    }

    #[test]
    #[should_panic(expected = "at least one shard")]
    fn zero_shards_panics() {
        let _ = ShardedCounter::new(0);
    }
}
