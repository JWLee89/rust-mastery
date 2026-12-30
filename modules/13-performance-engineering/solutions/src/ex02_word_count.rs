//! # ex02 — Optimize a naive word counter
//!
//! **Difficulty:** ★★
//!
//! **Goal:** `word_count_naive` is correct but allocates like crazy: a `String` per word for the
//! filtered characters, *another* `String` from `to_lowercase`, a clone for the map key, and it
//! iterates `char`s (UTF-8 decoding) even though the input is ASCII. Write `word_count_fast` with
//! **identical output**, performing at most one allocation per *distinct* word (plus the map and
//! the result Vec). Then write `top_k` without sorting the whole list.
//!
//! **Spec (both versions):** the input is ASCII. Split on ASCII whitespace; from each token keep
//! only ASCII alphanumeric bytes, lowercased; skip tokens that become empty. Output is sorted by
//! count descending, then word ascending.
//!
//! **Concepts:** working on `&[u8]` instead of `char`s, a reusable scratch buffer, looking up a
//! `HashMap<Vec<u8>, _>` with a borrowed `&[u8]` key (`Borrow`), allocating keys only on first
//! sight, `sort_unstable_by`, `select_nth_unstable_by`.
//!
//! **Hints (progressive):**
//! 1. `text.as_bytes().split(u8::is_ascii_whitespace)` gives you `&[u8]` tokens (some empty).
//! 2. Keep one `Vec<u8>` scratch buffer outside the loop. For each token: `clear()` it, then push
//!    `b.to_ascii_lowercase()` for every `b` that `is_ascii_alphanumeric()`.
//! 3. `HashMap<Vec<u8>, usize>::get_mut(&scratch[..])` works because `Vec<u8>: Borrow<[u8]>`.
//!    Only on a miss do you `insert(scratch.clone(), 1)`; that is the one allocation per new word.
//! 4. Convert keys back with `String::from_utf8(k)`: it reuses the Vec's buffer (no copy).
//! 5. `top_k`: `select_nth_unstable_by(k - 1, cmp)` partitions in O(n) so the first `k` elements
//!    are the best `k` (unordered); then sort just those `k`.
//!
//! **Run:** `cargo test -p m13-exercises ex02`
//! **Bench:** `cargo test --release -p m13-exercises ex02 -- --ignored --nocapture`

use std::cmp::Ordering;
use std::collections::HashMap;

/// Ordering used by both versions: count descending, then word ascending.
fn by_count_then_word(a: &(String, usize), b: &(String, usize)) -> Ordering {
    b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0))
}

/// Provided: the slow, obviously-correct reference implementation.
pub fn word_count_naive(text: &str) -> Vec<(String, usize)> {
    let mut map: HashMap<String, usize> = HashMap::new();
    for word in text.split_whitespace() {
        let cleaned: String = word
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_lowercase();
        if cleaned.is_empty() {
            continue;
        }
        *map.entry(cleaned.clone()).or_insert(0) += 1;
    }
    let mut v: Vec<(String, usize)> = map.into_iter().collect();
    v.sort_by(by_count_then_word);
    v
}

/// Same output as [`word_count_naive`], without per-word allocations.
pub fn word_count_fast(text: &str) -> Vec<(String, usize)> {
    let mut v = count_unsorted(text);
    // Unstable sort is fine: keys are unique, so there are no "equal" elements to reorder,
    // and it avoids the merge sort's temporary buffer.
    v.sort_unstable_by(by_count_then_word);
    v
}

/// The `k` most frequent words in the same order as the full sorted list would give.
/// `k` larger than the number of words returns all of them.
pub fn top_k(text: &str, k: usize) -> Vec<(String, usize)> {
    if k == 0 {
        return Vec::new();
    }
    let mut v = count_unsorted(text);
    if k < v.len() {
        // O(n) partition (introselect): afterwards v[..k] holds the k best, unordered.
        v.select_nth_unstable_by(k - 1, by_count_then_word);
        v.truncate(k);
    }
    v.sort_unstable_by(by_count_then_word); // O(k log k) instead of O(n log n)
    v
}

/// Shared core: count words, one allocation per *distinct* word.
fn count_unsorted(text: &str) -> Vec<(String, usize)> {
    let mut map: HashMap<Vec<u8>, usize> = HashMap::new();
    // One scratch buffer for the whole input: grows to the longest word once, then is reused.
    let mut scratch: Vec<u8> = Vec::with_capacity(32);
    for token in text.as_bytes().split(u8::is_ascii_whitespace) {
        scratch.clear(); // keeps the capacity: no allocation
        scratch.extend(
            token
                .iter()
                .filter(|b| b.is_ascii_alphanumeric())
                .map(u8::to_ascii_lowercase),
        );
        if scratch.is_empty() {
            continue;
        }
        // `entry(scratch.clone())` would allocate on *every* word, even repeats. Look up by
        // borrowed slice first (Vec<u8>: Borrow<[u8]>); allocate an owned key only when new.
        if let Some(c) = map.get_mut(scratch.as_slice()) {
            *c += 1;
        } else {
            map.insert(scratch.clone(), 1);
        }
    }
    map.into_iter()
        // Every byte is ASCII alphanumeric, so this never fails, and it reuses the buffer.
        .map(|(k, c)| (String::from_utf8(k).expect("ASCII is valid UTF-8"), c))
        .collect()
}

// Alternative approaches:
// - If words never need cleaning (e.g. trusted input split on spaces), key the map by `&str`
//   slices borrowed from the input: zero allocations per word, even for new words.
// - A faster hasher (ex15, FxHash/ahash) is the next easy win: SipHash dominates the profile
//   once the allocations are gone.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alloc_counter::count_allocs;

    fn owned(v: &[(&str, usize)]) -> Vec<(String, usize)> {
        v.iter().map(|&(w, c)| (w.to_string(), c)).collect()
    }

    const SAMPLE: &str = "The cat and the hat. THE end!\n  cat? Cat-astrophe; don't\tstop 42 42";

    #[test]
    fn naive_reference_output() {
        assert_eq!(
            word_count_naive(SAMPLE),
            owned(&[
                ("the", 3),
                ("42", 2),
                ("cat", 2),
                ("and", 1),
                ("catastrophe", 1),
                ("dont", 1),
                ("end", 1),
                ("hat", 1),
                ("stop", 1),
            ])
        );
    }

    #[test]
    fn fast_matches_naive_on_sample() {
        assert_eq!(word_count_fast(SAMPLE), word_count_naive(SAMPLE));
    }

    #[test]
    fn empty_and_punctuation_only() {
        assert!(word_count_fast("").is_empty());
        assert!(word_count_fast("   \n\t ").is_empty());
        assert!(word_count_fast("!!! ... ---").is_empty());
    }

    #[test]
    fn fast_matches_naive_on_generated_text() {
        let words = ["alpha", "Beta", "gamma!", "DELTA", "e", "f00", "(x)", "--", "Zeta."];
        let mut rng = crate::bench_util::Lcg(7);
        let mut text = String::new();
        for i in 0..2_000 {
            text.push_str(words[rng.below(words.len() as u64) as usize]);
            text.push(if i % 13 == 0 { '\n' } else { ' ' });
        }
        assert_eq!(word_count_fast(&text), word_count_naive(&text));
    }

    #[test]
    fn fast_allocates_per_distinct_word_not_per_word() {
        // 3 distinct words repeated 3,000 times.
        let text = "apple banana cherry ".repeat(1_000);
        let (v, allocs) = count_allocs(|| word_count_fast(&text));
        assert_eq!(v.len(), 3);
        // Naive needs > 6,000 allocations here. A budget of 20 leaves room for the map's
        // table, its growth, scratch and the result Vec.
        assert!(allocs <= 20, "too many allocations: {allocs}");
    }

    #[test]
    fn top_k_matches_prefix_of_full_sort() {
        let full = word_count_naive(SAMPLE);
        for k in 0..=full.len() + 2 {
            assert_eq!(top_k(SAMPLE, k), full[..k.min(full.len())].to_vec(), "k = {k}");
        }
    }

    #[test]
    #[ignore]
    fn bench_word_count() {
        use crate::bench_util::bench;
        use std::hint::black_box;
        let base = "It was the best of times, it was the worst of times; it was the age of \
                    wisdom, it was the age of foolishness! ";
        let text = base.repeat(5_000);
        bench("ex02 word_count_naive", 30, || word_count_naive(black_box(&text)));
        bench("ex02 word_count_fast", 30, || word_count_fast(black_box(&text)));
        bench("ex02 top_k(5)", 30, || top_k(black_box(&text), 5));
    }
}
