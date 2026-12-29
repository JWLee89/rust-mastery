//! # ex04 — Trie with weighted autocomplete
//!
//! **Difficulty:** ★★
//!
//! **Goal:** a prefix tree storing words with a weight (e.g. search frequency).
//! `autocomplete(prefix, k)` returns the `k` best completions: highest weight first, ties
//! broken alphabetically. This is the core of every search box.
//!
//! ```text
//!   insert "car"(5) "cat"(3) "cart"(9)
//!
//!   root ─c─> • ─a─> • ─r─> [car:5] ─t─> [cart:9]
//!                      └t─> [cat:3]
//!
//!   autocomplete("ca", 2) = ["cart", "car"]
//! ```
//!
//! **Concepts:** arena of nodes linked by index, `BTreeMap<char, usize>` children for
//! deterministic order (vs `HashMap` / `[usize; 26]` trade-offs), DFS with an explicit stack
//! and a reusable `String` buffer, sorting by a compound key with `cmp::Reverse`.
//!
//! **Hints (progressive):**
//! 1. Write `fn find(&self, prefix) -> Option<usize>` that walks from the root.
//! 2. Collect all `(weight, word)` under the prefix node with a DFS, then sort by
//!    `(Reverse(weight), word)` and truncate to `k`.
//! 3. For a recursive DFS, push a char onto a shared `String` before descending and `pop()` it
//!    afterwards: one buffer, no per-node allocation.
//!
//! **Run:** `cargo test -p m15-exercises ex04`

use std::cmp::Reverse;
use std::collections::BTreeMap;

#[derive(Debug, Default)]
struct Node {
    children: BTreeMap<char, usize>,
    /// `Some(weight)` if a word ends here.
    weight: Option<u64>,
    /// Number of words in this subtree (including this node). Makes `count_prefix` O(len).
    words_below: usize,
}

#[derive(Debug)]
pub struct Trie {
    nodes: Vec<Node>,
}

impl Default for Trie {
    fn default() -> Self {
        Self::new()
    }
}

impl Trie {
    pub fn new() -> Self {
        todo!()
    }

    fn find(&self, prefix: &str) -> Option<usize> {
        todo!()
    }

    /// Inserts `word`, adding `weight` to its existing weight if already present.
    pub fn insert(&mut self, word: &str, weight: u64) {
        todo!()
    }

    pub fn contains(&self, word: &str) -> bool {
        todo!()
    }

    pub fn weight(&self, word: &str) -> Option<u64> {
        todo!()
    }

    pub fn starts_with(&self, prefix: &str) -> bool {
        todo!()
    }

    /// How many stored words start with `prefix` (the empty prefix counts all words).
    pub fn count_prefix(&self, prefix: &str) -> usize {
        todo!()
    }

    pub fn len(&self) -> usize {
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// Top-`k` completions of `prefix` by weight desc, then alphabetically.
    pub fn autocomplete(&self, prefix: &str, k: usize) -> Vec<String> {
        todo!()
    }

    fn collect(&self, i: usize, buf: &mut String, out: &mut Vec<(u64, String)>) {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Trie {
        let mut t = Trie::new();
        for (w, n) in [("car", 5), ("cat", 3), ("cart", 9), ("dog", 1), ("care", 5)] {
            t.insert(w, n);
        }
        t
    }

    #[test]
    fn empty_trie() {
        let t = Trie::new();
        assert!(t.is_empty());
        assert!(!t.contains(""));
        assert!(!t.starts_with("a"));
        assert_eq!(t.autocomplete("", 5), Vec::<String>::new());
    }

    #[test]
    fn contains_vs_prefix() {
        let t = sample();
        assert!(t.contains("car"));
        assert!(!t.contains("ca"), "a prefix is not a word");
        assert!(t.starts_with("ca"));
        assert!(!t.starts_with("cb"));
        assert!(!t.contains("cartoon"));
    }

    #[test]
    fn counts() {
        let t = sample();
        assert_eq!(t.len(), 5);
        assert_eq!(t.count_prefix(""), 5);
        assert_eq!(t.count_prefix("ca"), 4);
        assert_eq!(t.count_prefix("car"), 3);
        assert_eq!(t.count_prefix("x"), 0);
    }

    #[test]
    fn reinsert_adds_weight_not_count() {
        let mut t = sample();
        t.insert("dog", 10);
        assert_eq!(t.weight("dog"), Some(11));
        assert_eq!(t.len(), 5);
        assert_eq!(t.count_prefix("d"), 1);
    }

    #[test]
    fn autocomplete_orders_by_weight_then_alpha() {
        let t = sample();
        assert_eq!(t.autocomplete("ca", 10), vec!["cart", "car", "care", "cat"]);
        assert_eq!(t.autocomplete("ca", 2), vec!["cart", "car"]);
        assert_eq!(t.autocomplete("car", 10), vec!["cart", "car", "care"]);
        assert_eq!(t.autocomplete("ca", 0), Vec::<String>::new());
    }

    #[test]
    fn autocomplete_missing_prefix() {
        assert_eq!(sample().autocomplete("zebra", 3), Vec::<String>::new());
    }

    #[test]
    fn prefix_that_is_itself_a_word_is_included() {
        let t = sample();
        assert!(t.autocomplete("cart", 5) == vec!["cart"]);
    }

    #[test]
    fn unicode_words() {
        let mut t = Trie::new();
        t.insert("café", 2);
        t.insert("cafe", 2);
        t.insert("日本", 1);
        t.insert("日本語", 4);
        assert_eq!(t.autocomplete("caf", 5), vec!["cafe", "café"]);
        assert_eq!(t.autocomplete("日", 5), vec!["日本語", "日本"]);
    }

    #[test]
    fn empty_string_word() {
        let mut t = Trie::new();
        t.insert("", 7);
        assert!(t.contains(""));
        assert_eq!(t.len(), 1);
        assert_eq!(t.autocomplete("", 1), vec![""]);
    }
}
