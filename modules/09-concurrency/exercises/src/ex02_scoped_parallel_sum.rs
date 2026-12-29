//! # ex02 — parallel sum / max / in-place update with scoped threads
//!
//! **Difficulty:** ★ (warmup)
//!
//! **Concepts:** `std::thread::scope`, borrowing from the parent stack, `chunks` /
//! `chunks_mut` for disjoint work, ceiling division, why scoped threads need no `Arc`.
//!
//! **Hints (read one at a time, only when stuck):**
//! 1. Chunk length = `len.div_ceil(n_threads.max(1)).max(1)` (`chunks(0)` panics).
//! 2. Inside `thread::scope(|s| ...)`, `s.spawn(move || ...)` may borrow `data`: the scope joins every thread before returning.
//! 3. For in-place updates use `chunks_mut`: each thread gets a disjoint `&mut [u32]`.
//!
//! **Run:** `cargo test -p m09-exercises ex02`

use std::thread;

/// Chunk length so that `len` items are split into at most `n_threads` chunks.
/// Never returns 0 (`chunks(0)` panics).
fn chunk_len(len: usize, n_threads: usize) -> usize {
    todo!()
}

/// Sums `data` using up to `n_threads` threads (0 is treated as 1).
pub fn parallel_sum(data: &[u64], n_threads: usize) -> u64 {
    todo!()
}

/// Maximum of `data` using up to `n_threads` threads; `None` for an empty slice.
pub fn parallel_max(data: &[i64], n_threads: usize) -> Option<i64> {
    todo!()
}

/// Adds `delta` to every element in place, using up to `n_threads` threads.
pub fn parallel_add(data: &mut [u32], delta: u32, n_threads: usize) {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(n: u64) -> Vec<u64> {
        (1..=n).collect()
    }

    #[test]
    fn sum_matches_sequential_for_many_thread_counts() {
        let v = data(10_000);
        let expected: u64 = v.iter().sum();
        for t in [1, 2, 3, 4, 7, 8, 16, 64] {
            assert_eq!(parallel_sum(&v, t), expected, "n_threads = {t}");
        }
    }

    #[test]
    fn sum_edge_cases() {
        assert_eq!(parallel_sum(&[], 4), 0);
        assert_eq!(parallel_sum(&[5], 4), 5);
        assert_eq!(parallel_sum(&[1, 2, 3], 0), 6, "0 threads means 1");
        assert_eq!(parallel_sum(&[1, 2, 3], 100), 6, "more threads than items");
    }

    #[test]
    fn max_works() {
        let v: Vec<i64> = (0..1000).map(|i| (i * 7919) % 1009 - 500).collect();
        let expected = v.iter().copied().max();
        for t in [1, 3, 8, 2000] {
            assert_eq!(parallel_max(&v, t), expected);
        }
        assert_eq!(parallel_max(&[], 4), None);
        assert_eq!(parallel_max(&[-3, -1, -2], 2), Some(-1));
    }

    #[test]
    fn add_in_place() {
        let mut v: Vec<u32> = (0..101).collect();
        parallel_add(&mut v, 10, 4);
        assert_eq!(v, (10..111).collect::<Vec<u32>>());
    }

    #[test]
    fn add_edge_cases() {
        let mut empty: Vec<u32> = vec![];
        parallel_add(&mut empty, 1, 3);
        assert!(empty.is_empty());
        let mut one = vec![1];
        parallel_add(&mut one, 1, 0);
        assert_eq!(one, vec![2]);
    }
}
