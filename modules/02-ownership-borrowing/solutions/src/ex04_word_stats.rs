//! # ex04 — Word statistics without allocating ★★
//!
//! **Goal:** compute statistics over text using only borrowed slices. None of these
//! functions needs a `String`, a `Vec`, or a `HashMap`. If you reach for
//! `to_lowercase()`, stop: it allocates. Use `eq_ignore_ascii_case` instead.
//!
//! A *word* is a maximal run of ASCII alphanumeric characters or `'`
//! (so `"don't"` is one word, `"well-known"` is two). Everything else separates words.
//!
//! **Concepts:** iterator adapters over `&str` (`split`, `filter`), borrowing slices
//! out of the input, comparing without allocating, returning `Option<&str>`.
//!
//! **Hints:**
//! 1. `s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '\'')).filter(|w| !w.is_empty())`
//!    yields exactly the words. Put it in a helper `fn words(s: &str) -> impl Iterator<Item = &str>`.
//! 2. `Iterator::max_by_key` returns the *last* maximum on ties; the spec asks for the *first*.
//!    Use `reduce` or a manual loop with a strict `>` comparison.
//!
//! Run: `cargo test -p m02-exercises ex04`

/// Iterator over the words of `s`. Each item borrows from `s`.
fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '\''))
        .filter(|w| !w.is_empty())
}

/// Number of words.
pub fn word_count(s: &str) -> usize {
    words(s).count()
}

/// The longest word (by bytes); on ties, the first one. `None` if no words.
pub fn longest_word(s: &str) -> Option<&str> {
    // `reduce` with a strict `>` only replaces the accumulator on a strictly longer
    // word, so the earliest maximum wins. (`max_by_key` would return the last.)
    words(s).reduce(|best, w| if w.len() > best.len() { w } else { best })
}

/// How many words equal `target`, ignoring ASCII case. No allocation.
pub fn count_occurrences(s: &str, target: &str) -> usize {
    words(s).filter(|w| w.eq_ignore_ascii_case(target)).count()
}

/// Average word length in bytes, or `None` if there are no words.
pub fn average_word_len(s: &str) -> Option<f64> {
    // One pass, folding (count, total) together: avoids iterating twice.
    let (n, total) = words(s).fold((0usize, 0usize), |(n, t), w| (n + 1, t + w.len()));
    // `then_some` evaluates its argument eagerly; that is fine here because float
    // division by zero yields NaN instead of panicking, and the value is discarded.
    // (With integer division you would need the lazy `then(|| ...)`.)
    (n > 0).then_some(total as f64 / n as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "The cat sat. The CAT didn't sit; the well-known cat ran!";

    #[test]
    fn counts_words() {
        assert_eq!(word_count(TEXT), 12);
        assert_eq!(word_count(""), 0);
        assert_eq!(word_count("  ...!!  "), 0);
        assert_eq!(word_count("one"), 1);
    }

    #[test]
    fn longest_prefers_first_on_ties() {
        assert_eq!(longest_word("ab cd ef"), Some("ab"));
        assert_eq!(longest_word(TEXT), Some("didn't"));
        assert_eq!(longest_word("--"), None);
    }

    #[test]
    fn longest_borrows_from_input() {
        let owned = String::from("short loooong mid");
        let w = longest_word(&owned).unwrap();
        let range = owned.as_bytes().as_ptr_range();
        assert!(range.contains(&w.as_ptr()));
    }

    #[test]
    fn occurrences_ignore_case() {
        assert_eq!(count_occurrences(TEXT, "the"), 3);
        assert_eq!(count_occurrences(TEXT, "CAT"), 3);
        assert_eq!(count_occurrences(TEXT, "dog"), 0);
        assert_eq!(count_occurrences(TEXT, "known"), 1);
    }

    #[test]
    fn average_len() {
        assert_eq!(average_word_len(""), None);
        assert_eq!(average_word_len("ab abcd"), Some(3.0));
        let avg = average_word_len("a bb ccc").unwrap();
        assert!((avg - 2.0).abs() < 1e-12);
    }
}
