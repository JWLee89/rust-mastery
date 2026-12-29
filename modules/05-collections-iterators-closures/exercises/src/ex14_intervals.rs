//! # ex14 — Interval merging (sort + single sweep)
//!
//! **Difficulty:** ★★
//!
//! **Goal:** the classic "sort, then sweep while merging into the last output element" pattern.
//! It appears everywhere: calendars, memory allocators, IP ranges, genome ranges.
//!
//! **Concepts:** `sort_unstable_by_key`, `last_mut()` to edit the output in place, consuming
//! iterators, closed intervals `[start, end]`, building a result with `Vec::with_capacity`.
//!
//! **Rules:** intervals are closed `(start, end)` with `start <= end`. Intervals that touch
//! (`(1, 3)` and `(3, 5)`) merge. Output sorted by start, non-overlapping.
//!
//! **Hints (progressive):**
//! 1. Sort by start. Then for each interval, compare with `out.last_mut()`.
//! 2. `match out.last_mut() { Some(last) if start <= last.1 => last.1 = last.1.max(end), _ => out.push(..) }`
//! 3. `insert_interval`: push the new one and re-merge (O(n log n)) is fine; the O(n) version
//!    exploits that the input is already sorted — try it as a stretch.
//! 4. `total_covered` = sum of lengths of the *merged* intervals (`end - start + 1` for closed).
//!
//! **Run:** `cargo test -p m05-exercises ex14`

/// Merge overlapping/touching closed intervals.
pub fn merge(mut intervals: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    todo!()
}

/// Insert `new` into an already merged, sorted list and return the merged result.
/// Aim for O(n) (the input is already sorted and disjoint).
pub fn insert_interval(sorted: &[(i64, i64)], new: (i64, i64)) -> Vec<(i64, i64)> {
    todo!()
}

/// Total number of integer points covered by the union of the intervals.
pub fn total_covered(intervals: Vec<(i64, i64)>) -> i64 {
    todo!()
}

/// Gaps (closed) between merged intervals within the overall span.
/// `[(1, 3), (6, 7), (9, 10)]` -> `[(4, 5), (8, 8)]`.
pub fn gaps(intervals: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_classic() {
        assert_eq!(
            merge(vec![(1, 3), (2, 6), (8, 10), (15, 18)]),
            vec![(1, 6), (8, 10), (15, 18)]
        );
    }

    #[test]
    fn merge_unsorted_nested_touching() {
        assert_eq!(merge(vec![(5, 6), (1, 10), (2, 3)]), vec![(1, 10)]);
        assert_eq!(merge(vec![(3, 5), (1, 3)]), vec![(1, 5)]);
        assert_eq!(merge(vec![(1, 2), (4, 5)]), vec![(1, 2), (4, 5)]);
    }

    #[test]
    fn merge_edge() {
        assert_eq!(merge(vec![]), vec![]);
        assert_eq!(merge(vec![(7, 7)]), vec![(7, 7)]);
        assert_eq!(merge(vec![(1, 1), (1, 1)]), vec![(1, 1)]);
        assert_eq!(merge(vec![(-5, -1), (-3, 2)]), vec![(-5, 2)]);
    }

    #[test]
    fn insert_middle_overlap() {
        let s = [(1, 2), (3, 5), (6, 7), (8, 10), (12, 16)];
        assert_eq!(insert_interval(&s, (4, 8)), vec![(1, 2), (3, 10), (12, 16)]);
    }

    #[test]
    fn insert_no_overlap_positions() {
        assert_eq!(insert_interval(&[(5, 6)], (1, 2)), vec![(1, 2), (5, 6)]);
        assert_eq!(insert_interval(&[(5, 6)], (8, 9)), vec![(5, 6), (8, 9)]);
        assert_eq!(insert_interval(&[], (1, 2)), vec![(1, 2)]);
    }

    #[test]
    fn insert_touching_and_covering() {
        assert_eq!(insert_interval(&[(1, 3), (7, 9)], (3, 7)), vec![(1, 9)]);
        assert_eq!(insert_interval(&[(2, 3), (5, 6)], (0, 10)), vec![(0, 10)]);
    }

    #[test]
    fn insert_matches_merge() {
        let base = merge(vec![(0, 2), (5, 9), (12, 12), (20, 25)]);
        for new in [(-3, -1), (1, 4), (3, 4), (10, 11), (9, 12), (13, 19), (26, 30), (-10, 40)] {
            let mut all = base.clone();
            all.push(new);
            assert_eq!(insert_interval(&base, new), merge(all), "inserting {new:?}");
        }
    }

    #[test]
    fn total_covered_counts_union() {
        assert_eq!(total_covered(vec![(1, 3), (2, 5)]), 5);
        assert_eq!(total_covered(vec![(1, 1), (3, 3)]), 2);
        assert_eq!(total_covered(vec![]), 0);
    }

    #[test]
    fn gaps_between() {
        assert_eq!(gaps(vec![(9, 10), (1, 3), (6, 7)]), vec![(4, 5), (8, 8)]);
        assert_eq!(gaps(vec![(1, 3), (2, 8)]), vec![]);
        assert_eq!(gaps(vec![]), vec![]);
    }
}
