//! # ex07 — Group anagrams (choosing a good HashMap key)
//!
//! **Difficulty:** ★★
//!
//! **Goal:** group words that are anagrams of each other. The whole trick is designing a key
//! that is equal for anagrams and different otherwise.
//!
//! **Concepts:** canonical keys (sorted bytes vs. letter-count arrays), arrays as `Hash` keys,
//! `entry().or_default().push()`, `into_values()`, deterministic output from unordered maps.
//!
//! **Rules:** inputs are lowercase ASCII `a..=z` words. Output: each group sorted
//! alphabetically, and groups sorted by their first word.
//!
//! **Hints (progressive):**
//! 1. Key option A: the word's bytes, sorted (`Vec<u8>`). O(L log L) per word.
//! 2. Key option B: `[u8; 26]` letter counts. O(L) per word, no heap allocation for the key,
//!    and arrays implement `Hash + Eq`.
//! 3. HashMap iteration order is unspecified (and randomized per process!) — sort before
//!    returning.
//!
//! **Run:** `cargo test -p m05-exercises ex07`

use std::collections::HashMap;

/// Letter-count signature. `[u8; 26]` is Copy, Hash, Eq and lives inline in the map's table:
/// no per-key heap allocation (a sorted `Vec<u8>`/`String` key would allocate per word).
/// u8 counts are enough for words up to 255 repeats of one letter, which is fine for this
/// exercise; use u16/u32 for arbitrary input.
fn signature(word: &str) -> [u8; 26] {
    let mut counts = [0u8; 26];
    for b in word.bytes() {
        counts[(b - b'a') as usize] += 1;
    }
    counts
}

/// Are `a` and `b` anagrams?
pub fn is_anagram(a: &str, b: &str) -> bool {
    a.len() == b.len() && signature(a) == signature(b)
}

/// Group anagrams; see module docs for the required output order.
pub fn group_anagrams<'a>(words: &[&'a str]) -> Vec<Vec<&'a str>> {
    let mut groups: HashMap<[u8; 26], Vec<&'a str>> = HashMap::new();
    for &w in words {
        groups.entry(signature(w)).or_default().push(w);
    }
    // into_values consumes the map and moves the Vecs out: no cloning.
    let mut out: Vec<Vec<&str>> = groups
        .into_values()
        .map(|mut g| {
            g.sort_unstable();
            g
        })
        .collect();
    // Groups are non-empty by construction, so g[0] is safe.
    out.sort_unstable_by_key(|g| g[0]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_anagram_cases() {
        assert!(is_anagram("listen", "silent"));
        assert!(is_anagram("", ""));
        assert!(!is_anagram("rat", "car"));
        assert!(!is_anagram("aab", "abb"));
        assert!(!is_anagram("ab", "abc"));
    }

    #[test]
    fn group_classic() {
        let g = group_anagrams(&["eat", "tea", "tan", "ate", "nat", "bat"]);
        assert_eq!(
            g,
            vec![vec!["ate", "eat", "tea"], vec!["bat"], vec!["nat", "tan"]]
        );
    }

    #[test]
    fn group_with_duplicates_and_empty_word() {
        let g = group_anagrams(&["ab", "", "ba", "ab", ""]);
        assert_eq!(g, vec![vec!["", ""], vec!["ab", "ab", "ba"]]);
    }

    #[test]
    fn group_empty_input() {
        assert!(group_anagrams(&[]).is_empty());
    }

    #[test]
    fn group_same_letters_different_counts_are_separate() {
        let g = group_anagrams(&["aab", "abb", "bab", "aba"]);
        assert_eq!(g, vec![vec!["aab", "aba"], vec!["abb", "bab"]]);
    }
}
