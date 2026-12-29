//! # ex06 — Word frequency and top-k (entry API, sorting, BinaryHeap + Reverse)
//!
//! **Difficulty:** ★★
//!
//! **Goal:** the canonical "count things" program, done idiomatically and efficiently, plus two
//! top-k strategies: sort everything (O(n log n)) and a bounded min-heap (O(n log k)).
//!
//! **Concepts:** `entry(k).or_insert(0)` / `or_default()`, splitting text, `sort_unstable_by`
//! with a compound key, `BinaryHeap` is a **max**-heap, `std::cmp::Reverse` turns it into a
//! min-heap, tuple ordering is lexicographic.
//!
//! **Rules:** words are maximal runs of ASCII alphanumeric chars or `'`, lowercased.
//! Ranking: higher count first; ties broken by word ascending (alphabetical).
//!
//! **Hints (progressive):**
//! 1. `text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '\''))` then skip empty pieces.
//! 2. `*map.entry(word).or_default() += 1;` — one hash lookup per word.
//! 3. For sorting by (count desc, word asc): `sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)))`.
//! 4. Heap version: keep a heap of at most `k` items whose *top* is the *worst* kept item. With
//!    `BinaryHeap<(Reverse<usize>, String)>` the max is (lowest count, alphabetically-last word):
//!    exactly the worst. Push each candidate; if `len > k`, `pop()`.
//!
//! **Run:** `cargo test -p m05-exercises ex06`

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// Count lowercase words.
pub fn word_frequencies(text: &str) -> HashMap<String, usize> {
    let mut freq = HashMap::new();
    for word in text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '\''))
        .filter(|w| !w.is_empty())
    {
        // to_ascii_lowercase allocates one String per occurrence. A faster version would look up
        // by &str first and only allocate for new words (`get_mut`, then `insert` on miss), or use
        // the raw-entry API from hashbrown.
        *freq.entry(word.to_ascii_lowercase()).or_default() += 1;
    }
    freq
}

/// Top `k` words by count (desc), ties alphabetical (asc). Sort-everything version.
pub fn top_k_sorted(text: &str, k: usize) -> Vec<(String, usize)> {
    let mut all: Vec<(String, usize)> = word_frequencies(text).into_iter().collect();
    // Unstable is fine: the key (count, word) is unique, so there are no "equal" elements whose
    // relative order could change.
    all.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    all.truncate(k);
    all
}

/// Same result, but with a bounded heap: O(n log k) time and O(k) extra space for the ranking.
pub fn top_k_heap(text: &str, k: usize) -> Vec<(String, usize)> {
    if k == 0 {
        return Vec::new();
    }
    // Max-heap ordered by (Reverse(count), word): the top is the lowest count, and among equal
    // counts the alphabetically greatest word -> precisely the item we'd evict first.
    let mut heap: BinaryHeap<(Reverse<usize>, String)> = BinaryHeap::with_capacity(k + 1);
    for (word, count) in word_frequencies(text) {
        heap.push((Reverse(count), word));
        if heap.len() > k {
            heap.pop();
        }
    }
    // into_sorted_vec is ascending by Ord: (Reverse(high count), ...) sorts first. That is exactly
    // our desired output order.
    heap.into_sorted_vec()
        .into_iter()
        .map(|(Reverse(c), w)| (w, c))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "The cat and the hat. The CAT sat; a hat? And the bat... don't, don't!";

    #[test]
    fn frequencies_basic() {
        let f = word_frequencies(TEXT);
        assert_eq!(f["the"], 4);
        assert_eq!(f["cat"], 2);
        assert_eq!(f["hat"], 2);
        assert_eq!(f["and"], 2);
        assert_eq!(f["don't"], 2);
        assert_eq!(f["a"], 1);
        assert_eq!(f.get("dog"), None);
        assert_eq!(f.values().sum::<usize>(), 15);
    }

    #[test]
    fn frequencies_empty() {
        assert!(word_frequencies("").is_empty());
        assert!(word_frequencies("  ...  !!! ").is_empty());
    }

    fn expected_top4() -> Vec<(String, usize)> {
        vec![
            ("the".to_string(), 4),
            ("and".to_string(), 2),
            ("cat".to_string(), 2),
            ("don't".to_string(), 2),
        ]
    }

    #[test]
    fn top_k_sorted_ties_alphabetical() {
        assert_eq!(top_k_sorted(TEXT, 4), expected_top4());
    }

    #[test]
    fn top_k_heap_matches_sorted() {
        assert_eq!(top_k_heap(TEXT, 4), expected_top4());
        for k in 0..12 {
            assert_eq!(top_k_heap(TEXT, k), top_k_sorted(TEXT, k), "k = {k}");
        }
    }

    #[test]
    fn top_k_larger_than_vocab() {
        let v = top_k_sorted("b a b", 10);
        assert_eq!(v, vec![("b".to_string(), 2), ("a".to_string(), 1)]);
        assert_eq!(top_k_heap("b a b", 10), v);
    }

    #[test]
    fn top_k_zero_and_empty() {
        assert!(top_k_sorted(TEXT, 0).is_empty());
        assert!(top_k_heap(TEXT, 0).is_empty());
        assert!(top_k_heap("", 3).is_empty());
    }
}
