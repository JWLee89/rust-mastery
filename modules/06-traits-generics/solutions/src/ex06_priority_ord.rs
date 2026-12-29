//! # ex06 — Implement `Ord` for a custom priority (and drive a `BinaryHeap`)
//!
//! **Difficulty:** ★★
//!
//! **Goal:** A job scheduler pops the job with the **highest priority**; among equal priorities
//! the job submitted **first** (lowest `seq`) wins (FIFO). `BinaryHeap` is a max-heap, so encode
//! "pops first" as "compares greatest".
//!
//! **Concepts:** `PartialEq`/`Eq`/`PartialOrd`/`Ord` and their consistency laws, why
//! `#[derive(PartialOrd, Ord)]` (lexicographic by field order) is wrong here, `Ordering::then`,
//! `.reverse()`, `std::cmp::Reverse`, implementing `PartialOrd` in terms of `Ord`.
//!
//! **Hints (progressive):**
//! 1. Implement `Ord::cmp` and make `partial_cmp` return `Some(self.cmp(other))`
//!    (clippy: `non_canonical_partial_ord_impl`).
//! 2. `self.priority.cmp(&other.priority).then_with(|| other.seq.cmp(&self.seq))`: note the
//!    swapped operands for seq: lower seq = "greater".
//! 3. `Eq` must agree with `Ord`: `a == b` iff `a.cmp(b) == Equal`. If `cmp` ignores `name`, then
//!    `==` must ignore it too, so derive is wrong for `PartialEq` as well.
//!
//! **Run:** `cargo test -p m06-exercises ex06`

use std::cmp::Ordering;
use std::collections::BinaryHeap;

#[derive(Debug, Clone)]
pub struct Job {
    pub name: String,
    pub priority: u8,
    /// Submission order; assigned by the scheduler.
    pub seq: u64,
}

// Equality defined by the same key as ordering: (priority, seq). `name` is payload.
impl PartialEq for Job {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Job {}

impl Ord for Job {
    fn cmp(&self, other: &Self) -> Ordering {
        self.priority
            .cmp(&other.priority)
            // Reversed on purpose: smaller seq (older) must compare *greater* so the max-heap pops it first.
            .then_with(|| other.seq.cmp(&self.seq))
    }
}

impl PartialOrd for Job {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        // Canonical form: delegate to Ord so the two can never disagree.
        Some(self.cmp(other))
    }
}

#[derive(Debug, Default)]
pub struct Scheduler {
    heap: BinaryHeap<Job>,
    next_seq: u64,
}

impl Scheduler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn submit(&mut self, name: impl Into<String>, priority: u8) {
        let job = Job { name: name.into(), priority, seq: self.next_seq };
        self.next_seq += 1;
        self.heap.push(job); // O(log n)
    }

    /// Pop the next job's name.
    pub fn next_job(&mut self) -> Option<String> {
        self.heap.pop().map(|j| j.name)
    }

    pub fn peek_name(&self) -> Option<&str> {
        self.heap.peek().map(|j| j.name.as_str())
    }

    pub fn len(&self) -> usize {
        self.heap.len()
    }

    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    /// Drain all jobs in pop order.
    pub fn drain_ordered(&mut self) -> Vec<String> {
        // `into_sorted_vec` is ascending; we want descending (pop order), so reverse.
        let heap = std::mem::take(&mut self.heap);
        heap.into_sorted_vec().into_iter().rev().map(|j| j.name).collect()
    }
}

/// Return the `k` smallest values in ascending order using a `BinaryHeap` that never holds more
/// than `k + 1` elements (O(n log k) time, O(k) memory).
pub fn k_smallest(values: &[i64], k: usize) -> Vec<i64> {
    if k == 0 {
        return Vec::new();
    }
    // Keep a MAX-heap of the k smallest seen so far; evict the largest when over capacity.
    let mut heap = BinaryHeap::with_capacity(k + 1);
    for &v in values {
        heap.push(v);
        if heap.len() > k {
            heap.pop();
        }
    }
    let mut out = heap.into_vec();
    out.sort_unstable();
    out
    // Alternative approach: `BinaryHeap<Reverse<i64>>` of all values then pop k times: O(n + k log n)
    // time but O(n) memory. The bounded max-heap above is O(n log k) time, O(k) memory.
}

/// The `Reverse` wrapper itself: return values popped from a min-heap built with `Reverse`.
pub fn ascending_via_reverse(values: &[i64]) -> Vec<i64> {
    use std::cmp::Reverse;
    let mut heap: BinaryHeap<Reverse<i64>> = values.iter().copied().map(Reverse).collect();
    let mut out = Vec::with_capacity(values.len());
    while let Some(Reverse(v)) = heap.pop() {
        out.push(v);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(name: &str, priority: u8, seq: u64) -> Job {
        Job { name: name.to_string(), priority, seq }
    }

    #[test]
    fn higher_priority_is_greater() {
        assert!(job("a", 5, 10) > job("b", 1, 0));
    }

    #[test]
    fn same_priority_older_is_greater() {
        assert!(job("old", 3, 1) > job("new", 3, 2));
        assert_eq!(job("x", 3, 1).cmp(&job("y", 3, 1)), Ordering::Equal);
    }

    #[test]
    fn eq_consistent_with_ord_ignores_name() {
        assert_eq!(job("x", 3, 1), job("y", 3, 1));
        assert_ne!(job("x", 3, 1), job("x", 3, 2));
        assert_eq!(job("a", 1, 1).partial_cmp(&job("b", 2, 0)), Some(Ordering::Less));
    }

    #[test]
    fn scheduler_pops_priority_then_fifo() {
        let mut s = Scheduler::new();
        s.submit("low", 1);
        s.submit("high-1", 9);
        s.submit("mid", 5);
        s.submit("high-2", 9);
        assert_eq!(s.len(), 4);
        assert_eq!(s.peek_name(), Some("high-1"));
        assert_eq!(s.next_job().as_deref(), Some("high-1"));
        assert_eq!(s.next_job().as_deref(), Some("high-2"));
        assert_eq!(s.next_job().as_deref(), Some("mid"));
        assert_eq!(s.next_job().as_deref(), Some("low"));
        assert_eq!(s.next_job(), None);
        assert!(s.is_empty());
    }

    #[test]
    fn drain_ordered_matches_pop_order() {
        let mut s = Scheduler::new();
        for (n, p) in [("a", 2), ("b", 2), ("c", 7), ("d", 0), ("e", 7)] {
            s.submit(n, p);
        }
        assert_eq!(s.drain_ordered(), ["c", "e", "a", "b", "d"]);
        assert!(s.is_empty());
    }

    #[test]
    fn sorting_jobs_uses_ord() {
        let mut v = [job("a", 1, 0), job("b", 3, 1), job("c", 3, 0)];
        v.sort(); // ascending: least urgent first
        let names: Vec<&str> = v.iter().map(|j| j.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "c"]);
    }

    #[test]
    fn k_smallest_bounded_heap() {
        assert_eq!(k_smallest(&[9, 4, 7, 1, 8, 2], 3), [1, 2, 4]);
        assert_eq!(k_smallest(&[5, 5, 5], 2), [5, 5]);
        assert_eq!(k_smallest(&[3, 1], 10), [1, 3]);
        assert_eq!(k_smallest(&[3, 1], 0), Vec::<i64>::new());
        assert_eq!(k_smallest(&[], 3), Vec::<i64>::new());
    }

    #[test]
    fn reverse_makes_min_heap() {
        assert_eq!(ascending_via_reverse(&[3, -1, 2, 2]), [-1, 2, 2, 3]);
        assert_eq!(ascending_via_reverse(&[]), Vec::<i64>::new());
    }
}
