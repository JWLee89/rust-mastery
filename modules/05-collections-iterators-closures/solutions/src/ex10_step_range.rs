//! # ex10 — A double-ended, exact-size stepping range
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** implement the iterator traits that unlock `.rev()`, `.len()`, `.next_back()`,
//! `.rposition()` and accurate pre-allocation in `collect`.
//!
//! **Concepts:** `size_hint` (lower, upper) and why `collect` uses it, `DoubleEndedIterator`
//! (`next_back`), `ExactSizeIterator` (`len`), `FusedIterator`, invariants that must hold when
//! consuming from both ends.
//!
//! **Spec:** `StepRange::new(start, end, step)` yields `start, start+step, ...` while `< end`
//! (half-open, like `(start..end).step_by(step)`), for `i64` values. `step` must be > 0
//! (panic otherwise). Mixing `next()` and `next_back()` must never yield an element twice.
//!
//! **Hints (progressive):**
//! 1. Don't store `end`; store the number of remaining elements `remaining: usize`. Then
//!    `next` = `start + 0*step`, `next_back` = `start + (remaining-1)*step`.
//! 2. Count: if `start >= end` then 0 else `ceil((end - start) / step)`. Use `i128` or `u64`
//!    arithmetic so `end - start` cannot overflow (e.g. `i64::MIN..i64::MAX`).
//! 3. `size_hint` must return `(remaining, Some(remaining))` for `ExactSizeIterator` to be honest.
//!
//! **Run:** `cargo test -p m05-exercises ex10`

use std::iter::FusedIterator;

#[derive(Debug, Clone)]
pub struct StepRange {
    front: i64,
    step: u64,
    remaining: usize,
}

impl StepRange {
    pub fn new(start: i64, end: i64, step: u64) -> Self {
        assert!(step > 0, "step must be positive");
        // i128 can hold end - start for any pair of i64s without overflow.
        let span = end as i128 - start as i128;
        let remaining = if span <= 0 {
            0
        } else {
            // ceil(span / step) for positive integers.
            ((span + step as i128 - 1) / step as i128) as usize
        };
        StepRange {
            front: start,
            step,
            remaining,
        }
    }

    /// The k-th element from the current front (k < remaining). Computed in i128 so that
    /// intermediate products never overflow; the *result* is always in range by construction.
    fn nth_from_front(&self, k: usize) -> i64 {
        (self.front as i128 + k as i128 * self.step as i128) as i64
    }
}

impl Iterator for StepRange {
    type Item = i64;

    fn next(&mut self) -> Option<i64> {
        if self.remaining == 0 {
            return None;
        }
        let out = self.front;
        self.remaining -= 1;
        if self.remaining > 0 {
            // Only advance when there IS a next element: advancing past the last one could
            // overflow i64 (e.g. a range ending near i64::MAX).
            self.front = self.nth_from_front(1);
        }
        Some(out)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        // Exact. `collect::<Vec<_>>()` will allocate precisely once from this.
        (self.remaining, Some(self.remaining))
    }
}

impl DoubleEndedIterator for StepRange {
    fn next_back(&mut self) -> Option<i64> {
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        // The back element is front + remaining*step (after the decrement).
        Some(self.nth_from_front(self.remaining))
    }
}

// `len()` has a default implementation based on size_hint; implementing the marker trait is the
// promise that size_hint is exact.
impl ExactSizeIterator for StepRange {}
impl FusedIterator for StepRange {}

#[cfg(test)]
mod tests {
    use super::*;

    fn std_version(start: i64, end: i64, step: u64) -> Vec<i64> {
        (start..end).step_by(step as usize).collect()
    }

    #[test]
    fn forward_matches_std() {
        for (s, e, st) in [(0, 10, 3), (0, 9, 3), (-5, 5, 2), (5, 5, 1), (7, 3, 1), (0, 1, 100)] {
            let mine: Vec<i64> = StepRange::new(s, e, st).collect();
            assert_eq!(mine, std_version(s, e, st), "({s}, {e}, {st})");
        }
    }

    #[test]
    fn reverse_matches_std() {
        for (s, e, st) in [(0, 10, 3), (0, 9, 3), (-5, 5, 2), (5, 5, 1)] {
            let mine: Vec<i64> = StepRange::new(s, e, st).rev().collect();
            let mut expected = std_version(s, e, st);
            expected.reverse();
            assert_eq!(mine, expected, "({s}, {e}, {st})");
        }
    }

    #[test]
    fn len_and_size_hint_are_exact() {
        let mut r = StepRange::new(0, 10, 3); // 0 3 6 9
        assert_eq!(r.len(), 4);
        assert_eq!(r.size_hint(), (4, Some(4)));
        r.next();
        r.next_back();
        assert_eq!(r.len(), 2);
        assert_eq!(StepRange::new(3, 0, 1).len(), 0);
    }

    #[test]
    fn mixing_ends_never_duplicates() {
        let mut r = StepRange::new(1, 8, 2); // 1 3 5 7
        assert_eq!(r.next(), Some(1));
        assert_eq!(r.next_back(), Some(7));
        assert_eq!(r.next_back(), Some(5));
        assert_eq!(r.next(), Some(3));
        assert_eq!(r.next(), None);
        assert_eq!(r.next_back(), None);
        assert_eq!(r.next(), None); // fused
    }

    #[test]
    fn extreme_bounds_do_not_overflow() {
        // span = 2^64 - 1; one step of u64::MAX would land exactly on i64::MAX, which is excluded.
        let r = StepRange::new(i64::MIN, i64::MAX, u64::MAX);
        assert_eq!(r.len(), 1);
        assert_eq!(r.collect::<Vec<_>>(), vec![i64::MIN]);

        let r = StepRange::new(i64::MIN, i64::MAX, 1 << 63);
        assert_eq!(r.len(), 2);
        assert_eq!(r.rev().collect::<Vec<_>>(), vec![0, i64::MIN]);

        let tail: Vec<i64> = StepRange::new(i64::MAX - 2, i64::MAX, 1).collect();
        assert_eq!(tail, vec![i64::MAX - 2, i64::MAX - 1]);

        let back = StepRange::new(i64::MIN, i64::MAX, 1).next_back();
        assert_eq!(back, Some(i64::MAX - 1));
    }

    #[test]
    #[should_panic(expected = "step must be positive")]
    fn zero_step_panics() {
        let _ = StepRange::new(0, 10, 0);
    }

    #[test]
    fn works_with_std_adapters() {
        let r = StepRange::new(0, 20, 5);
        assert_eq!(r.clone().rposition(|x| x == 5), Some(1));
        assert_eq!(r.clone().map(|x| x * 2).next_back(), Some(30));
        assert_eq!(r.sum::<i64>(), 30);
    }
}
