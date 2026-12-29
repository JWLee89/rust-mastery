//! # ex10 — Two pointers over slices ★★★
//!
//! **Goal:** classic two-pointer algorithms expressed with borrowed slices, including
//! one that *returns two disjoint mutable sub-slices* of its input.
//!
//! **Concepts:** indices as "pointers" (always safe, bounds-checked), shrinking a slice
//! from both ends with pattern matching on slices (`[first, rest @ ..]`), returning
//! `(&mut [T], &mut [T])` from one `&mut [T]` via `split_at_mut`.
//!
//! **Hints:**
//! 1. `pair_with_sum` on a *sorted* slice: `lo = 0, hi = len - 1`; move `lo` up if the
//!    sum is too small, `hi` down if too big. Beware `len == 0` (`0 - 1` underflows!).
//! 2. `partition_evens`: write-cursor swap (see ex09), then `split_at_mut(w)`.
//!    The returned borrows keep the caller's slice mutably borrowed until they're dead.
//! 3. `is_subsequence`: one cursor per input; advance the needle cursor on a match.
//!
//! Run: `cargo test -p m02-exercises ex10`

use std::cmp::Ordering;

/// In a slice sorted ascending, find indices `(i, j)`, `i < j`, with `xs[i] + xs[j] == target`.
/// Returns the pair with the smallest `i` found by the two-pointer scan, or `None`.
pub fn pair_with_sum(xs: &[i32], target: i32) -> Option<(usize, usize)> {
    if xs.len() < 2 {
        return None;
    }
    let (mut lo, mut hi) = (0, xs.len() - 1);
    while lo < hi {
        // Widen to i64 so that adding two i32s can never overflow.
        let sum = i64::from(xs[lo]) + i64::from(xs[hi]);
        match sum.cmp(&i64::from(target)) {
            Ordering::Equal => return Some((lo, hi)),
            Ordering::Less => lo += 1,
            Ordering::Greater => hi -= 1,
        }
    }
    None
}

/// Reorder so that all even numbers come first, then return `(evens, odds)` as two
/// disjoint mutable views into `xs`. Order within each group is unspecified.
pub fn partition_evens(xs: &mut [i32]) -> (&mut [i32], &mut [i32]) {
    let mut w = 0;
    for r in 0..xs.len() {
        if xs[r] % 2 == 0 {
            xs.swap(w, r);
            w += 1;
        }
    }
    // One `&mut [i32]` in, two non-overlapping `&mut [i32]` out. The borrow checker
    // can't prove disjointness of `&mut xs[..w]` and `&mut xs[w..]` by itself,
    // but `split_at_mut` (implemented with a little unsafe in std) guarantees it.
    xs.split_at_mut(w)
}

/// Is `needle` a subsequence of `hay` (same order, not necessarily contiguous)?
pub fn is_subsequence(needle: &[u8], hay: &[u8]) -> bool {
    let mut rest = needle;
    for &b in hay {
        // Slice patterns peel off the head without any index arithmetic.
        match rest {
            [] => return true,
            [first, tail @ ..] if *first == b => rest = tail,
            _ => {}
        }
    }
    rest.is_empty()
}

/// Merge two sorted slices into a new sorted Vec (allocates exactly once).
pub fn merge_sorted(a: &[i32], b: &[i32]) -> Vec<i32> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i] <= b[j] {
            out.push(a[i]);
            i += 1;
        } else {
            out.push(b[j]);
            j += 1;
        }
    }
    // At most one of these is non-empty; `extend_from_slice` is a memcpy for Copy types.
    out.extend_from_slice(&a[i..]);
    out.extend_from_slice(&b[j..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pair_sum_found() {
        assert_eq!(pair_with_sum(&[1, 2, 4, 7, 11, 15], 15), Some((2, 4)));
        assert_eq!(pair_with_sum(&[-3, 0, 3], 0), Some((0, 2)));
        assert_eq!(pair_with_sum(&[2, 2], 4), Some((0, 1)));
    }

    #[test]
    fn pair_sum_not_found_and_edges() {
        assert_eq!(pair_with_sum(&[1, 2, 3], 100), None);
        assert_eq!(pair_with_sum(&[], 0), None);
        assert_eq!(pair_with_sum(&[5], 10), None);
        assert_eq!(pair_with_sum(&[i32::MAX - 1, i32::MAX], -1), None);
        assert_eq!(pair_with_sum(&[i32::MIN, i32::MAX], -1), Some((0, 1)));
    }

    #[test]
    fn partition_returns_disjoint_views() {
        let mut v = vec![1, 2, 3, 4, 5, 6, 7];
        let (evens, odds) = partition_evens(&mut v);
        assert!(evens.iter().all(|x| x % 2 == 0));
        assert!(odds.iter().all(|x| x % 2 != 0));
        assert_eq!((evens.len(), odds.len()), (3, 4));
        // Both halves are usable mutably at the same time:
        evens[0] = 100;
        odds[0] = 101;
        let mut sorted = v.clone();
        sorted.sort_unstable();
        assert!(sorted.contains(&100) && sorted.contains(&101));
    }

    #[test]
    fn partition_edges() {
        let mut e: [i32; 0] = [];
        let (a, b) = partition_evens(&mut e);
        assert!(a.is_empty() && b.is_empty());
        let mut neg = [-1, -2, 0];
        let (a, b) = partition_evens(&mut neg);
        assert_eq!((a.len(), b.len()), (2, 1));
    }

    #[test]
    fn subsequence() {
        assert!(is_subsequence(b"ace", b"abcde"));
        assert!(!is_subsequence(b"aec", b"abcde"));
        assert!(is_subsequence(b"", b"abc"));
        assert!(is_subsequence(b"", b""));
        assert!(!is_subsequence(b"a", b""));
        assert!(is_subsequence(b"abc", b"abc"));
    }

    #[test]
    fn merge() {
        assert_eq!(merge_sorted(&[1, 3, 5], &[2, 4, 6, 8]), [1, 2, 3, 4, 5, 6, 8]);
        assert_eq!(merge_sorted(&[], &[1]), [1]);
        assert_eq!(merge_sorted(&[], &[]), Vec::<i32>::new());
        assert_eq!(merge_sorted(&[1, 1], &[1]), [1, 1, 1]);
    }
}
