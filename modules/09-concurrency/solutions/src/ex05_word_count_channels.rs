//! # ex05 — map-reduce word count over threads and an mpsc channel (solution)
//!
//! **Difficulty:** ★★
//!
//! **Concepts:** `mpsc::channel`, cloning `Sender`s (multi-producer), dropping the last
//! `Sender` to end the receiver's `for` loop, map (per-thread partial counts) / reduce
//! (merge into one map), `HashMap::entry`.
//!
//! **Run:** `cargo test -p m09-solutions ex05`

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
    let lines: Vec<&str> = text.lines().collect();
    let per_worker = lines.len().div_ceil(n_workers.max(1)).max(1);
    let (tx, rx) = mpsc::channel::<HashMap<String, usize>>();

    thread::scope(|s| {
        for group in lines.chunks(per_worker) {
            // Multi-producer: every worker owns a Sender clone.
            let tx = tx.clone();
            s.spawn(move || {
                let mut partial = HashMap::new();
                for line in group {
                    for w in words(line) {
                        *partial.entry(w).or_insert(0) += 1;
                    }
                }
                // Sending moves the whole map: one pointer-sized handoff, no copying of
                // the entries. `send` only fails if the receiver is gone.
                tx.send(partial).expect("receiver alive");
            });
        }
        // CRUCIAL: drop the original Sender. The receiver's iterator ends only when ALL
        // senders are dropped; if we kept this one alive the `for` below would block forever.
        drop(tx);

        // Reduce while workers are still running: partials are merged as they arrive.
        let mut total = HashMap::new();
        for partial in rx {
            for (word, n) in partial {
                *total.entry(word).or_insert(0) += n;
            }
        }
        total
    })
}

/// The `k` most frequent words, sorted by count descending, ties broken alphabetically.
pub fn top_k(counts: &HashMap<String, usize>, k: usize) -> Vec<(String, usize)> {
    let mut v: Vec<(String, usize)> = counts.iter().map(|(w, &n)| (w.clone(), n)).collect();
    // Sort key: (-count, word). `Reverse` would also work; this is explicit.
    v.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v.truncate(k);
    v
}

// Alternative approaches:
// - Skip the channel: return each partial from the scoped thread and `join` them all
//   (ex02 style). Channels shine when results should be consumed AS they arrive, or when
//   producers are not known up front.
// - Merge into the largest partial instead of a fresh map to save rehashing.
// - rayon: `lines.par_iter().fold(HashMap::new, ...).reduce(HashMap::new, merge)`.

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
