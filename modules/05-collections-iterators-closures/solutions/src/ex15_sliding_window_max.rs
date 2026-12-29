//! # ex15 — Sliding window maximum with a monotonic VecDeque
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** compute the maximum of every window of size `k` in O(n) total, using a `VecDeque`
//! as a double-ended queue of *indices* whose values are strictly decreasing.
//!
//! **Concepts:** `VecDeque` (ring buffer: O(1) push/pop at both ends), `front`/`back`,
//! `pop_front`/`pop_back`, amortized analysis (each index is pushed once and popped at most
//! once), storing indices instead of values.
//!
//! **Hints (progressive):**
//! 1. Invariant: the deque holds indices `i1 < i2 < ...` with `v[i1] > v[i2] > ...`
//!    (strictly decreasing values). The front is the current window's max.
//! 2. For each new index `i`: pop from the back while `v[back] <= v[i]` (they can never be a max
//!    again: `i` is newer AND at least as big). Push `i`.
//! 3. Pop from the front if it fell out of the window (`front + k <= i`).
//! 4. Once `i + 1 >= k`, record `v[front]`.
//!
//! **Run:** `cargo test -p m05-exercises ex15`

use std::collections::VecDeque;

/// Max of each window of size `k`. `k == 0` or `k > v.len()` -> empty.
pub fn sliding_window_max(v: &[i32], k: usize) -> Vec<i32> {
    if k == 0 || k > v.len() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(v.len() - k + 1); // exact number of windows
    let mut dq: VecDeque<usize> = VecDeque::with_capacity(k);
    for (i, &x) in v.iter().enumerate() {
        // Drop smaller-or-equal values from the back: they are dominated by x.
        while dq.back().is_some_and(|&b| v[b] <= x) {
            dq.pop_back();
        }
        dq.push_back(i);
        // Drop the front if it slid out of the window [i+1-k, i].
        if dq.front().is_some_and(|&f| f + k <= i) {
            dq.pop_front();
        }
        if i + 1 >= k {
            // The deque is never empty here: we just pushed `i`.
            out.push(v[dq[0]]);
        }
    }
    out
}

/// Sum of the last `n` values seen, using a VecDeque as a fixed-size ring buffer.
/// Returns the running window sum after each push.
pub fn rolling_sums(v: &[i64], n: usize) -> Vec<i64> {
    let mut window: VecDeque<i64> = VecDeque::with_capacity(n);
    let mut sum = 0;
    v.iter()
        .map(|&x| {
            if n == 0 {
                return 0;
            }
            if window.len() == n {
                // O(1) pop_front: a Vec would shift every element (O(n)) to remove index 0.
                sum -= window.pop_front().unwrap_or(0);
            }
            window.push_back(x);
            sum += x;
            sum
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brute(v: &[i32], k: usize) -> Vec<i32> {
        if k == 0 {
            return vec![];
        }
        v.windows(k).map(|w| *w.iter().max().unwrap()).collect()
    }

    /// Tiny deterministic PRNG (LCG) so tests are reproducible without crates.
    fn pseudo_random(n: usize, seed: u64) -> Vec<i32> {
        let mut s = seed;
        (0..n)
            .map(|_| {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                ((s >> 33) % 21) as i32 - 10
            })
            .collect()
    }

    #[test]
    fn classic() {
        assert_eq!(
            sliding_window_max(&[1, 3, -1, -3, 5, 3, 6, 7], 3),
            vec![3, 3, 5, 5, 6, 7]
        );
    }

    #[test]
    fn edge_sizes() {
        assert_eq!(sliding_window_max(&[], 1), vec![]);
        assert_eq!(sliding_window_max(&[4, 2], 0), vec![]);
        assert_eq!(sliding_window_max(&[4, 2], 3), vec![]);
        assert_eq!(sliding_window_max(&[4, 2, 9], 1), vec![4, 2, 9]);
        assert_eq!(sliding_window_max(&[4, 2, 9], 3), vec![9]);
    }

    #[test]
    fn duplicates_and_monotone() {
        assert_eq!(sliding_window_max(&[2, 2, 2, 2], 2), vec![2, 2, 2]);
        assert_eq!(sliding_window_max(&[1, 2, 3, 4, 5], 2), vec![2, 3, 4, 5]);
        assert_eq!(sliding_window_max(&[5, 4, 3, 2, 1], 2), vec![5, 4, 3, 2]);
    }

    #[test]
    fn matches_brute_force_on_random_data() {
        for seed in 0..20 {
            let v = pseudo_random(200, seed);
            for k in [1, 2, 3, 7, 50, 200] {
                assert_eq!(sliding_window_max(&v, k), brute(&v, k), "seed {seed} k {k}");
            }
        }
    }

    #[test]
    fn rolling_sums_cases() {
        assert_eq!(rolling_sums(&[1, 2, 3, 4, 5], 3), vec![1, 3, 6, 9, 12]);
        assert_eq!(rolling_sums(&[1, 2, 3], 1), vec![1, 2, 3]);
        assert_eq!(rolling_sums(&[1, 2, 3], 0), vec![0, 0, 0]);
        assert_eq!(rolling_sums(&[], 2), vec![]);
    }
}
