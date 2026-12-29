//! # ex18 — Ordered maps: BTreeMap/BTreeSet range queries
//!
//! **Difficulty:** ★★
//!
//! **Goal:** use ordered collections for what hash maps cannot do: range queries, predecessor /
//! successor lookups, min/max, and sorted iteration for free.
//!
//! **Concepts:** `BTreeMap::range` with any `RangeBounds` (`a..b`, `..=b`, `a..`),
//! `next_back()` on a range for "largest key <= x", `first_key_value`/`last_key_value`,
//! `entry().or_default()`, `BTreeSet` for sorted unique values, `split_off`.
//!
//! **Hints (progressive):**
//! 1. Store `BTreeMap<u64, Vec<String>>` (timestamp -> messages at that timestamp).
//! 2. `between(lo, hi)`: `self.events.range(lo..=hi).flat_map(|(_, msgs)| msgs.iter().map(String::as_str))`.
//! 3. `latest_at_or_before(t)`: `self.events.range(..=t).next_back()` — O(log n).
//! 4. `next_after(t)`: `range((Excluded(t), Unbounded))` or `range(t + 1..)` (watch overflow).
//! 5. `drain_before(t)`: `split_off(&t)` returns everything `>= t`; swap the halves.
//!
//! **Run:** `cargo test -p m05-exercises ex18`

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound::{Excluded, Unbounded};

#[derive(Debug, Default)]
pub struct EventLog {
    events: BTreeMap<u64, Vec<String>>,
}

impl EventLog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record `msg` at time `t` (several messages may share a timestamp; keep insertion order).
    pub fn record(&mut self, t: u64, msg: &str) {
        self.events.entry(t).or_default().push(msg.to_string());
    }

    /// All messages with `lo <= t <= hi`, in time order (then insertion order).
    pub fn between(&self, lo: u64, hi: u64) -> Vec<&str> {
        if lo > hi {
            return Vec::new(); // BTreeMap::range panics if start > end
        }
        self.events
            .range(lo..=hi)
            .flat_map(|(_, msgs)| msgs.iter().map(String::as_str))
            .collect()
    }

    /// The last message recorded at the greatest timestamp `<= t`.
    pub fn latest_at_or_before(&self, t: u64) -> Option<(u64, &str)> {
        // range(..=t) is a DoubleEndedIterator: next_back gives the predecessor in O(log n).
        self.events
            .range(..=t)
            .next_back()
            .and_then(|(&ts, msgs)| msgs.last().map(|m| (ts, m.as_str())))
    }

    /// The smallest timestamp strictly greater than `t`.
    pub fn next_after(&self, t: u64) -> Option<u64> {
        // Excluded bound avoids the `t + 1` overflow at u64::MAX.
        self.events
            .range((Excluded(t), Unbounded))
            .next()
            .map(|(&k, _)| k)
    }

    /// (earliest timestamp, latest timestamp)
    pub fn span(&self) -> Option<(u64, u64)> {
        let (&first, _) = self.events.first_key_value()?;
        let (&last, _) = self.events.last_key_value()?;
        Some((first, last))
    }

    /// Remove and return all events strictly before `t`, as (timestamp, message) pairs.
    pub fn drain_before(&mut self, t: u64) -> Vec<(u64, String)> {
        // split_off(&t) leaves keys < t in self.events and returns keys >= t.
        let keep = self.events.split_off(&t);
        let old = std::mem::replace(&mut self.events, keep);
        old.into_iter()
            .flat_map(|(ts, msgs)| msgs.into_iter().map(move |m| (ts, m)))
            .collect()
    }
}

/// Sorted, de-duplicated, case-folded vocabulary. BTreeSet gives order + uniqueness at once.
pub fn vocabulary(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(str::to_lowercase)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Count of values in `[lo, hi)` for a sorted set.
pub fn count_in_range(set: &BTreeSet<i32>, lo: i32, hi: i32) -> usize {
    if lo >= hi {
        return 0;
    }
    // Note: `count()` on a range is O(k) in the number of elements in range. BTreeMap does not
    // store subtree sizes, so there is no O(log n) rank query in std.
    set.range(lo..hi).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> EventLog {
        let mut log = EventLog::new();
        log.record(30, "c");
        log.record(10, "a");
        log.record(20, "b1");
        log.record(20, "b2");
        log.record(50, "e");
        log
    }

    #[test]
    fn between_inclusive_ordered() {
        let log = sample();
        assert_eq!(log.between(10, 30), vec!["a", "b1", "b2", "c"]);
        assert_eq!(log.between(11, 29), vec!["b1", "b2"]);
        assert_eq!(log.between(0, 5), Vec::<&str>::new());
        assert_eq!(log.between(0, u64::MAX).len(), 5);
    }

    #[test]
    fn between_inverted_range_is_empty_not_panic() {
        assert!(sample().between(30, 10).is_empty());
    }

    #[test]
    fn latest_at_or_before() {
        let log = sample();
        assert_eq!(log.latest_at_or_before(25), Some((20, "b2")));
        assert_eq!(log.latest_at_or_before(30), Some((30, "c")));
        assert_eq!(log.latest_at_or_before(9), None);
        assert_eq!(log.latest_at_or_before(u64::MAX), Some((50, "e")));
    }

    #[test]
    fn next_after_cases() {
        let log = sample();
        assert_eq!(log.next_after(0), Some(10));
        assert_eq!(log.next_after(20), Some(30));
        assert_eq!(log.next_after(50), None);
        assert_eq!(log.next_after(u64::MAX), None);
    }

    #[test]
    fn span_cases() {
        assert_eq!(sample().span(), Some((10, 50)));
        assert_eq!(EventLog::new().span(), None);
    }

    #[test]
    fn drain_before_splits() {
        let mut log = sample();
        let old = log.drain_before(30);
        assert_eq!(
            old,
            vec![(10, "a".to_string()), (20, "b1".to_string()), (20, "b2".to_string())]
        );
        assert_eq!(log.span(), Some((30, 50)));
        assert!(log.drain_before(0).is_empty());
    }

    #[test]
    fn vocabulary_sorted_unique() {
        assert_eq!(vocabulary("b a B c a"), vec!["a", "b", "c"]);
        assert!(vocabulary("   ").is_empty());
    }

    #[test]
    fn count_in_range_cases() {
        let s: BTreeSet<i32> = [1, 3, 5, 7, 9].into_iter().collect();
        assert_eq!(count_in_range(&s, 3, 8), 3);
        assert_eq!(count_in_range(&s, 0, 100), 5);
        assert_eq!(count_in_range(&s, 4, 5), 0);
        assert_eq!(count_in_range(&s, 5, 5), 0);
        assert_eq!(count_in_range(&s, 9, 1), 0);
    }
}
