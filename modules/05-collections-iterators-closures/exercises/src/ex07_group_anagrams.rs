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

/// Are `a` and `b` anagrams?
pub fn is_anagram(a: &str, b: &str) -> bool {
    todo!()
}

/// Group anagrams; see module docs for the required output order.
pub fn group_anagrams<'a>(words: &[&'a str]) -> Vec<Vec<&'a str>> {
    todo!()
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
