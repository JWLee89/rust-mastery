//! # ex18 — parallel merge sort with `thread::scope`
//!
//! **Difficulty:** ★★★
//!
//! **Concepts:** fork-join parallelism, `split_at_mut` to hand disjoint `&mut` halves to two
//! threads, a depth budget so we spawn ~2^depth threads (not one per element), a sequential
//! cutoff, a scratch buffer reused across levels, stability (ties taken from the left).
//!
//! **Hints (read one at a time, only when stuck):**
//! 1. `merge` is stable if you take from the left on ties (`a[i] <= b[j]`).
//! 2. Recursive helper `(v, buf, depth)`: split both with `split_at_mut(mid)`; if `depth > 0`, sort the left half on `s.spawn` inside `thread::scope` and the right half on the current thread.
//! 3. Below `SEQ_CUTOFF` call `v.sort()` (stable). After sorting both halves: `merge(left, right, buf)` then `v.copy_from_slice(buf)`.
//!
//! **Run:** `cargo test -p m09-exercises ex18`

use std::thread;

/// Below this length, threads cost more than they save: sort sequentially.
pub const SEQ_CUTOFF: usize = 64;

/// Merges two sorted slices into `out` (`out.len() == a.len() + b.len()`).
/// Stable: on equal elements, the one from `a` comes first.
/// Panics with "output length mismatch" if `out` has the wrong length.
pub fn merge<T: Ord + Copy>(a: &[T], b: &[T], out: &mut [T]) {
    todo!()
}

/// Sorts `v` stably. Splits recursively; at each of the top `max_depth` levels the left
/// half is sorted on a new scoped thread while the current thread sorts the right half.
/// `max_depth == 0` means fully sequential.
pub fn par_merge_sort<T: Ord + Copy + Send + Sync>(v: &mut [T], max_depth: u32) {
    todo!()
}

fn sort_rec<T: Ord + Copy + Send + Sync>(v: &mut [T], buf: &mut [T], depth: u32) {
    todo!()
}

/// How many threads (including the caller) `par_merge_sort` uses for length `len`.
/// The recursion stops spawning when depth runs out OR a piece is at most `SEQ_CUTOFF`.
pub fn threads_used(len: usize, max_depth: u32) -> usize {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering;
    use std::collections::HashSet;
    use std::sync::Mutex;
    use std::thread::ThreadId;

    fn pseudo_random(n: usize, seed: u64) -> Vec<u32> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                // xorshift64: deterministic, std-only
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x % 1000) as u32
            })
            .collect()
    }

    #[test]
    fn merge_basic() {
        let mut out = [0; 7];
        merge(&[1, 4, 9], &[2, 3, 10, 11], &mut out);
        assert_eq!(out, [1, 2, 3, 4, 9, 10, 11]);
    }

    #[test]
    fn merge_with_empty_sides() {
        let mut out = [0; 3];
        merge(&[], &[1, 2, 3], &mut out);
        assert_eq!(out, [1, 2, 3]);
        merge(&[4, 5, 6], &[], &mut out);
        assert_eq!(out, [4, 5, 6]);
        merge::<i32>(&[], &[], &mut []);
    }

    #[test]
    #[should_panic(expected = "output length mismatch")]
    fn merge_rejects_wrong_output_length() {
        let mut out = [0; 2];
        merge(&[1, 2], &[3], &mut out);
    }

    /// Ordered by `key` only, so equal keys with different tags expose instability.
    #[derive(Debug, Clone, Copy)]
    struct Rec {
        key: u8,
        tag: u32,
    }
    impl PartialEq for Rec {
        fn eq(&self, o: &Self) -> bool {
            self.key == o.key
        }
    }
    impl Eq for Rec {}
    impl PartialOrd for Rec {
        fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
            Some(self.cmp(o))
        }
    }
    impl Ord for Rec {
        fn cmp(&self, o: &Self) -> Ordering {
            self.key.cmp(&o.key)
        }
    }

    #[test]
    fn merge_is_stable() {
        let a = [Rec { key: 1, tag: 0 }, Rec { key: 2, tag: 1 }];
        let b = [Rec { key: 1, tag: 2 }, Rec { key: 2, tag: 3 }];
        let mut out = [Rec { key: 0, tag: 0 }; 4];
        merge(&a, &b, &mut out);
        let tags: Vec<u32> = out.iter().map(|r| r.tag).collect();
        assert_eq!(tags, [0, 2, 1, 3]);
    }

    #[test]
    fn sorts_like_std_for_many_sizes_and_depths() {
        for &n in &[0, 1, 2, 63, 64, 65, 129, 1000, 10_007] {
            for depth in 0..4 {
                let mut v = pseudo_random(n, n as u64 + 1);
                let mut want = v.clone();
                want.sort_unstable(); // u32: stability is unobservable
                par_merge_sort(&mut v, depth);
                assert_eq!(v, want, "n = {n}, depth = {depth}");
            }
        }
    }

    #[test]
    fn already_sorted_and_reversed() {
        let mut v: Vec<i64> = (0..5000).collect();
        par_merge_sort(&mut v, 3);
        assert!(v.is_sorted());
        let mut r: Vec<i64> = (0..5000).rev().collect();
        par_merge_sort(&mut r, 3);
        assert_eq!(r, (0..5000).collect::<Vec<_>>());
    }

    #[test]
    fn parallel_sort_is_stable() {
        let mut v: Vec<Rec> = (0..20_000u32)
            .map(|i| Rec {
                key: (i.wrapping_mul(2_654_435_761) % 7) as u8,
                tag: i,
            })
            .collect();
        par_merge_sort(&mut v, 3);
        for w in v.windows(2) {
            assert!(w[0].key <= w[1].key);
            if w[0].key == w[1].key {
                assert!(w[0].tag < w[1].tag, "unstable at {w:?}");
            }
        }
    }

    #[test]
    fn threads_used_counts() {
        assert_eq!(threads_used(10_000, 0), 1);
        assert_eq!(threads_used(10_000, 1), 2);
        assert_eq!(threads_used(10_000, 3), 8);
        assert_eq!(threads_used(SEQ_CUTOFF, 5), 1);
        // 200 -> 100 + 100 -> each 100 -> 50 + 50 (<= cutoff, stop)
        assert_eq!(threads_used(200, 10), 4);
    }

    static SEEN: Mutex<Option<HashSet<ThreadId>>> = Mutex::new(None);

    /// A `u32` whose comparisons record which thread performed them.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Spy(u32);
    impl PartialOrd for Spy {
        fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
            Some(self.cmp(o))
        }
    }
    impl Ord for Spy {
        fn cmp(&self, o: &Self) -> Ordering {
            SEEN.lock()
                .unwrap()
                .get_or_insert_with(HashSet::new)
                .insert(thread::current().id());
            self.0.cmp(&o.0)
        }
    }

    #[test]
    fn really_uses_multiple_threads() {
        let make = || -> Vec<Spy> { pseudo_random(4096, 9).into_iter().map(Spy).collect() };

        *SEEN.lock().unwrap() = None;
        let mut v = make();
        par_merge_sort(&mut v, 0);
        assert_eq!(SEEN.lock().unwrap().as_ref().unwrap().len(), 1);

        *SEEN.lock().unwrap() = None;
        let mut v = make();
        par_merge_sort(&mut v, 2);
        assert!(v.is_sorted());
        assert_eq!(SEEN.lock().unwrap().as_ref().unwrap().len(), 4);
    }
}
