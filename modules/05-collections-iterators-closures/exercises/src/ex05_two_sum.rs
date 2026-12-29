//! # ex05 — Two-sum and friends (HashMap / HashSet lookups)
//!
//! **Difficulty:** ★
//!
//! **Goal:** trade memory for time: turn O(n²) "check every pair" into O(n) with a hash map of
//! "what I've seen so far".
//!
//! **Concepts:** `HashMap::get`, `insert`, `HashSet::insert` returning `bool`, `with_capacity`,
//! single-pass algorithms.
//!
//! **Hints (progressive):**
//! 1. For each `x` at index `i`, the partner you need is `target - x`. Have you seen it before?
//! 2. Store `value -> index` *after* checking, so an element can't pair with itself.
//! 3. `HashSet::insert` returns `false` if the value was already present — a free duplicate test.
//! 4. For `has_nearby_duplicate`, store the *last index* each value was seen at.
//!
//! **Run:** `cargo test -p m05-exercises ex05`

use std::collections::{HashMap, HashSet};

/// Return indices `(i, j)` with `i < j` and `nums[i] + nums[j] == target`, choosing the pair
/// with the smallest possible `j` (any valid `i` for that `j` is accepted). `None` if no pair
/// exists. Must not panic on overflow (`i64::MIN`/`i64::MAX` inputs): see `checked_sub`.
pub fn two_sum(nums: &[i64], target: i64) -> Option<(usize, usize)> {
    todo!()
}

/// Does the slice contain any value twice?
pub fn contains_duplicate(nums: &[i32]) -> bool {
    todo!()
}

/// Are there two equal values whose indices differ by at most `k`?
pub fn has_nearby_duplicate(nums: &[i32], k: usize) -> bool {
    todo!()
}

/// Count pairs `i < j` with `nums[i] + nums[j] == target`. O(n).
pub fn count_pairs(nums: &[i64], target: i64) -> usize {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(nums: &[i64], target: i64, got: Option<(usize, usize)>) {
        let (i, j) = got.expect("expected a pair");
        assert!(i < j, "indices must be ordered");
        assert_eq!(nums[i] + nums[j], target);
        // j must be the minimal possible j.
        for jj in 0..j {
            for ii in 0..jj {
                assert_ne!(nums[ii] + nums[jj], target, "an earlier pair exists");
            }
        }
    }

    #[test]
    fn two_sum_classic() {
        let nums = [2, 7, 11, 15];
        assert_eq!(two_sum(&nums, 9), Some((0, 1)));
    }

    #[test]
    fn two_sum_various() {
        let nums = [3, 2, 4, -1, 8, 3];
        for t in [6, 7, 1, 11, 12] {
            check(&nums, t, two_sum(&nums, t));
        }
    }

    #[test]
    fn two_sum_does_not_reuse_element() {
        assert_eq!(two_sum(&[3, 4], 6), None);
        assert_eq!(two_sum(&[3, 3], 6), Some((0, 1)));
    }

    #[test]
    fn two_sum_none_and_empty() {
        assert_eq!(two_sum(&[], 0), None);
        assert_eq!(two_sum(&[1], 2), None);
        assert_eq!(two_sum(&[1, 2, 3], 100), None);
    }

    #[test]
    fn two_sum_extremes_no_overflow_panic() {
        assert_eq!(two_sum(&[i64::MAX, i64::MIN], -1), Some((0, 1)));
        assert_eq!(two_sum(&[i64::MIN, 5], i64::MAX), None);
    }

    #[test]
    fn contains_duplicate_cases() {
        assert!(contains_duplicate(&[1, 2, 3, 1]));
        assert!(!contains_duplicate(&[1, 2, 3]));
        assert!(!contains_duplicate(&[]));
    }

    #[test]
    fn nearby_duplicate_cases() {
        assert!(has_nearby_duplicate(&[1, 2, 3, 1], 3));
        assert!(!has_nearby_duplicate(&[1, 2, 3, 1], 2));
        assert!(has_nearby_duplicate(&[1, 0, 1, 1], 1));
        assert!(!has_nearby_duplicate(&[1, 2, 3], 10));
        assert!(!has_nearby_duplicate(&[1, 1], 0));
    }

    #[test]
    fn count_pairs_cases() {
        assert_eq!(count_pairs(&[1, 5, 7, -1, 5], 6), 3);
        assert_eq!(count_pairs(&[1, 1, 1, 1], 2), 6);
        assert_eq!(count_pairs(&[], 2), 0);
    }
}
