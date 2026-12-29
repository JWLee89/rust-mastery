//! # ex01 — The Vec toolkit
//!
//! **Difficulty:** ★ (warmup)
//!
//! **Goal:** get fluent with the `Vec`/slice methods you will reach for every day, instead of
//! hand-rolling index loops: `sort_unstable`, `dedup`, `retain`, `chunks`, `windows`, `drain`,
//! `binary_search` + `insert`, `extend`.
//!
//! **Concepts:** Vec vs `&[T]` (most methods live on slices), in-place algorithms, `Result` from
//! `binary_search`, half-open ranges with `drain`.
//!
//! **Hints (progressive):**
//! 1. `dedup` only removes *consecutive* duplicates — what must you do first?
//! 2. `retain` keeps elements for which the closure returns `true`.
//! 3. `chunks(n)` yields `&[T]` of length `n` (the last may be shorter); `windows(k)` yields every
//!    overlapping run of length `k` (and nothing if `k > len`). Both panic if the size is 0.
//! 4. `binary_search` returns `Ok(i)` if found, `Err(i)` with the insertion point otherwise.
//!    `unwrap_or_else(|i| i)` gives you "where would it go" in both cases.
//! 5. `drain(..n)` removes a range and hands you an iterator over the removed items.
//!
//! **Run:** `cargo test -p m05-exercises ex01`

/// Sort and remove duplicates. `[3, 1, 3, 2, 1]` -> `[1, 2, 3]`.
pub fn sort_dedup(mut v: Vec<i32>) -> Vec<i32> {
    // sort_unstable: no allocation, faster than the stable merge sort, and stability is
    // meaningless for equal integers. clippy has `stable_sort_primitive` (pedantic) for this.
    v.sort_unstable();
    v.dedup();
    v
}

/// Remove every negative number in place, preserving the order of the rest.
pub fn remove_negatives(v: &mut Vec<i32>) {
    // retain is O(n), a single pass, and never reallocates. Calling `remove(i)` in a loop
    // would be O(n^2) because every removal shifts the tail.
    v.retain(|&x| x >= 0);
}

/// Sum consecutive groups of `n` elements. `[1,2,3,4,5]`, n=2 -> `[3, 7, 5]`.
/// Returns an empty Vec when `n == 0` (instead of panicking like `chunks(0)` would).
pub fn chunk_sums(v: &[i32], n: usize) -> Vec<i32> {
    if n == 0 {
        return Vec::new();
    }
    v.chunks(n).map(|c| c.iter().sum()).collect()
}

/// The largest sum of any `k` consecutive elements, or `None` if `k == 0` or `k > v.len()`.
pub fn max_window_sum(v: &[i32], k: usize) -> Option<i32> {
    if k == 0 {
        return None;
    }
    // windows(k) yields nothing when k > len, so `max()` naturally returns None.
    // This is O(n*k); ex15 shows the O(n) sliding-window technique.
    v.windows(k).map(|w| w.iter().sum()).max()
}

/// Remove and return the first `n` elements (or all of them if `n > len`).
pub fn take_front(v: &mut Vec<i32>, n: usize) -> Vec<i32> {
    let n = n.min(v.len()); // drain panics on an out-of-bounds range
    v.drain(..n).collect()
}

/// Insert `x` into an already-sorted Vec, keeping it sorted.
pub fn sorted_insert(v: &mut Vec<i32>, x: i32) {
    // O(log n) search + O(n) shift. For many inserts, push everything then sort once,
    // or use a BTreeSet/BinaryHeap.
    let idx = v.binary_search(&x).unwrap_or_else(|i| i);
    v.insert(idx, x);
}

/// Append all of `extra` to `v` and return the new length.
pub fn append_all(v: &mut Vec<i32>, extra: &[i32]) -> usize {
    // extend_from_slice (or extend) reserves once using the known length,
    // instead of growing repeatedly the way a push loop might.
    v.extend_from_slice(extra);
    v.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_dedup_basic() {
        assert_eq!(sort_dedup(vec![3, 1, 3, 2, 1]), vec![1, 2, 3]);
    }

    #[test]
    fn sort_dedup_empty_and_single() {
        assert_eq!(sort_dedup(vec![]), Vec::<i32>::new());
        assert_eq!(sort_dedup(vec![7]), vec![7]);
        assert_eq!(sort_dedup(vec![5, 5, 5]), vec![5]);
    }

    #[test]
    fn remove_negatives_keeps_order() {
        let mut v = vec![3, -1, 0, -7, 2, -2, 9];
        remove_negatives(&mut v);
        assert_eq!(v, vec![3, 0, 2, 9]);
    }

    #[test]
    fn remove_negatives_all_negative() {
        let mut v = vec![-1, -2];
        remove_negatives(&mut v);
        assert!(v.is_empty());
    }

    #[test]
    fn chunk_sums_basic() {
        assert_eq!(chunk_sums(&[1, 2, 3, 4, 5], 2), vec![3, 7, 5]);
        assert_eq!(chunk_sums(&[1, 2, 3], 3), vec![6]);
        assert_eq!(chunk_sums(&[1, 2, 3], 10), vec![6]);
    }

    #[test]
    fn chunk_sums_edge() {
        assert_eq!(chunk_sums(&[], 2), Vec::<i32>::new());
        assert_eq!(chunk_sums(&[1, 2], 0), Vec::<i32>::new());
    }

    #[test]
    fn max_window_sum_basic() {
        assert_eq!(max_window_sum(&[1, -2, 3, 10, -4, 7, 2, -5], 3), Some(13));
        assert_eq!(max_window_sum(&[4], 1), Some(4));
    }

    #[test]
    fn max_window_sum_edge() {
        assert_eq!(max_window_sum(&[1, 2], 3), None);
        assert_eq!(max_window_sum(&[1, 2], 0), None);
        assert_eq!(max_window_sum(&[-3, -1, -2], 1), Some(-1));
    }

    #[test]
    fn take_front_basic() {
        let mut v = vec![1, 2, 3, 4];
        assert_eq!(take_front(&mut v, 2), vec![1, 2]);
        assert_eq!(v, vec![3, 4]);
    }

    #[test]
    fn take_front_more_than_len() {
        let mut v = vec![1, 2];
        assert_eq!(take_front(&mut v, 5), vec![1, 2]);
        assert!(v.is_empty());
    }

    #[test]
    fn sorted_insert_positions() {
        let mut v = vec![1, 3, 5];
        sorted_insert(&mut v, 4);
        sorted_insert(&mut v, 0);
        sorted_insert(&mut v, 9);
        sorted_insert(&mut v, 3);
        assert_eq!(v, vec![0, 1, 3, 3, 4, 5, 9]);
    }

    #[test]
    fn sorted_insert_into_empty() {
        let mut v = vec![];
        sorted_insert(&mut v, 2);
        assert_eq!(v, vec![2]);
    }

    #[test]
    fn append_all_returns_len() {
        let mut v = vec![1];
        assert_eq!(append_all(&mut v, &[2, 3]), 3);
        assert_eq!(v, vec![1, 2, 3]);
        assert_eq!(append_all(&mut v, &[]), 3);
    }
}
