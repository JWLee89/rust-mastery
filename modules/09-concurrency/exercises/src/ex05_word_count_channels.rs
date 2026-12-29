//! # ex05 — map-reduce word count over threads and an mpsc channel
//!
//! **Difficulty:** ★★
//!
//! **Concepts:** `mpsc::channel`, cloning `Sender`s (multi-producer), dropping the last
//! `Sender` to end the receiver's `for` loop, map (per-thread partial counts) / reduce
//! (merge into one map), `HashMap::entry`.
//!
//! **Hints (read one at a time, only when stuck):**
//! 1. Each worker counts its own chunk into a local `HashMap` (no shared state), then sends the whole map once.
//! 2. Drop the original `Sender` after cloning it into the workers, or the receiver's `for` loop never ends.
//! 3. Reduce with `*total.entry(word).or_insert(0) += n`. For `top_k`, sort by count descending, then word ascending.
//!
//! **Run:** `cargo test -p m09-exercises ex05`

use std::collections::HashMap;
use std::sync::mpsc;
use std::thread;

/// Splits `text` into lowercase words: maximal runs of alphanumeric characters.
pub fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
}

/// Single-threaded reference implementation.
pub fn word_count_sequential(text: &str) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for w in words(text) {
        *counts.entry(w).or_insert(0) += 1;
    }
    counts
}

/// Parallel word count: split `text` into LINES, give each of up to `n_workers` workers a
/// contiguous group of lines, each worker counts its lines into its own `HashMap` (map) and
/// sends it over an mpsc channel; the calling thread merges the partials (reduce).
/// `n_workers == 0` is treated as 1.
pub fn word_count(text: &str, n_workers: usize) -> HashMap<String, usize> {
    todo!()
}

/// The `k` most frequent words, sorted by count descending, ties broken alphabetically.
pub fn top_k(counts: &HashMap<String, usize>, k: usize) -> Vec<(String, usize)> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> String {
        let base = "The quick brown fox jumps over the lazy dog.\n\
                    THE DOG barks; the fox runs!\n\
                    \n\
                    a b c a b a\n";
        base.repeat(50)
    }

    #[test]
    fn words_splits_and_lowercases() {
        let w: Vec<String> = words("Hello, world! hello--World 42x").collect();
        assert_eq!(w, ["hello", "world", "hello", "world", "42x"]);
    }

    #[test]
    fn parallel_matches_sequential() {
        let text = sample();
        let expected = word_count_sequential(&text);
        for n in [0, 1, 2, 3, 8, 1000] {
            assert_eq!(word_count(&text, n), expected, "n_workers = {n}");
        }
    }

    #[test]
    fn specific_counts() {
        let counts = word_count(&sample(), 4);
        assert_eq!(counts["the"], 4 * 50);
        assert_eq!(counts["a"], 3 * 50);
        assert_eq!(counts["dog"], 2 * 50);
        assert!(!counts.contains_key(""));
    }

    #[test]
    fn empty_text() {
        assert!(word_count("", 4).is_empty());
        assert!(word_count("\n\n  \n", 2).is_empty());
    }

    #[test]
    fn top_k_orders_by_count_then_word() {
        let counts = word_count("b a c b a b d d", 2);
        assert_eq!(
            top_k(&counts, 3),
            vec![
                ("b".to_string(), 3),
                ("a".to_string(), 2),
                ("d".to_string(), 2)
            ]
        );
        assert_eq!(top_k(&counts, 0), vec![]);
        assert_eq!(top_k(&counts, 100).len(), 4);
    }
}
