//! # ex12 — Binary search that returns a slice ★★★
//!
//! **Goal:** implement `lower_bound`, `upper_bound`, and `equal_range` by hand on a
//! sorted slice, where `equal_range` returns the **sub-slice** of all elements equal
//! to the key — a borrowed view, no copying. Don't use `binary_search`/`partition_point`
//! in your implementation (the tests compare against them).
//!
//! ```text
//!   xs = [1 2 2 2 5 7]     key = 2
//!           ^     ^
//!     lower_bound=1  upper_bound=4      equal_range = &xs[1..4] = [2 2 2]
//! ```
//!
//! **Concepts:** half-open intervals `[lo, hi)` (no off-by-one, no underflow),
//! `lo + (hi - lo) / 2` vs `(lo + hi) / 2`, returning `&[T]` with the same lifetime as
//! the input (elision), generic `T: Ord`.
//!
//! **Hints:**
//! 1. Invariant for lower_bound: everything in `xs[..lo]` is `< key`, everything in
//!    `xs[hi..]` is `>= key`. Loop while `lo < hi`.
//! 2. upper_bound is identical with `<=` instead of `<`.
//! 3. A generic `partition_point_by(xs, pred)` lets you write both as one-liners.
//!
//! Run: `cargo test -p m02-exercises ex12`

/// First index `i` such that `pred(&xs[i])` is false, given `pred` is true on a prefix.
fn partition_point_by<T>(xs: &[T], pred: impl Fn(&T) -> bool) -> usize {
    let (mut lo, mut hi) = (0, xs.len());
    while lo < hi {
        // `(lo + hi) / 2` can't overflow for slices in practice (len <= isize::MAX),
        // but this form is the habit to keep for general integer ranges.
        let mid = lo + (hi - lo) / 2;
        if pred(&xs[mid]) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// First index whose element is `>= key` (or `xs.len()`).
pub fn lower_bound<T: Ord>(xs: &[T], key: &T) -> usize {
    partition_point_by(xs, |x| x < key)
}

/// First index whose element is `> key` (or `xs.len()`).
pub fn upper_bound<T: Ord>(xs: &[T], key: &T) -> usize {
    partition_point_by(xs, |x| x <= key)
}

/// The sub-slice of all elements equal to `key` (possibly empty).
pub fn equal_range<'a, T: Ord>(xs: &'a [T], key: &T) -> &'a [T] {
    // The explicit `'a` says: the result borrows from `xs`, not from `key`.
    // (With two reference inputs, elision can't decide for us — module 07 goes deep.)
    let lo = lower_bound(xs, key);
    // Search only the remainder for the upper bound: fewer comparisons.
    let hi = lo + upper_bound(&xs[lo..], key);
    &xs[lo..hi]
}

/// Number of elements in the inclusive value range `[low, high]`. O(log n).
pub fn count_in_range<T: Ord>(xs: &[T], low: &T, high: &T) -> usize {
    if low > high {
        return 0;
    }
    upper_bound(xs, high) - lower_bound(xs, low)
}

#[cfg(test)]
mod tests {
    use super::*;

    const XS: [i32; 6] = [1, 2, 2, 2, 5, 7];

    #[test]
    fn bounds_basic() {
        assert_eq!(lower_bound(&XS, &2), 1);
        assert_eq!(upper_bound(&XS, &2), 4);
        assert_eq!(lower_bound(&XS, &0), 0);
        assert_eq!(upper_bound(&XS, &9), 6);
        assert_eq!(lower_bound(&XS, &3), 4);
        assert_eq!(upper_bound(&XS, &3), 4);
        assert_eq!(lower_bound::<i32>(&[], &1), 0);
    }

    #[test]
    fn bounds_match_partition_point() {
        let xs = [0, 0, 1, 3, 3, 3, 4, 8, 8, 9];
        for key in -1..=10 {
            assert_eq!(lower_bound(&xs, &key), xs.partition_point(|x| *x < key));
            assert_eq!(upper_bound(&xs, &key), xs.partition_point(|x| *x <= key));
        }
    }

    #[test]
    fn equal_range_returns_subslice() {
        let r = equal_range(&XS, &2);
        assert_eq!(r, &[2, 2, 2]);
        assert_eq!(r.as_ptr(), XS[1..].as_ptr(), "must borrow from input");
        assert!(equal_range(&XS, &3).is_empty());
        assert_eq!(equal_range(&XS, &7), &[7]);
        assert_eq!(equal_range(&XS, &1), &[1]);
    }

    #[test]
    fn equal_range_strings() {
        let words = ["apple", "fig", "fig", "kiwi"].map(String::from);
        let key = String::from("fig");
        let r = equal_range(&words, &key);
        drop(key); // result borrows `words`, not `key`: still usable
        assert_eq!(r.len(), 2);
    }

    #[test]
    fn range_counts() {
        assert_eq!(count_in_range(&XS, &2, &5), 4);
        assert_eq!(count_in_range(&XS, &3, &4), 0);
        assert_eq!(count_in_range(&XS, &-10, &10), 6);
        assert_eq!(count_in_range(&XS, &5, &2), 0);
    }
}
