//! # ex03 — a struct that holds a reference: `Excerpt<'a>`
//!
//! **Difficulty:** ★★
//!
//! **Goal:** implement a read-only view over borrowed text. Every method that hands out pieces
//! of the text must return `&'a str` (tied to the TEXT), not `&str` (tied to `&self`).
//!
//! **Concepts:** structs with lifetime parameters, `impl<'a>`, returning `'a` vs elided `&self`
//! lifetime, an unrelated extra input (`word`) that must NOT constrain the result.
//!
//! **Hints:**
//! 1. Sentences end at `.`, `!` or `?`. Use `split(|c| matches!(c, '.' | '!' | '?'))`,
//!    `trim()` each piece, and drop empty pieces.
//! 2. `self.text` is a `&'a str`; it is `Copy`, so `self.text.split(..)` yields `&'a str`s
//!    even though you only have `&self`.
//! 3. `longest_sentence`: first one wins on ties.
//! 4. `first_sentence_containing(&self, word: &str) -> Option<&'a str>`: `word` gets its own
//!    elided lifetime, unrelated to the output.
//!
//! **Run:** `cargo test -p m07-exercises ex03`

/// A borrowed excerpt of a larger text. Size: one fat pointer = 16 bytes on 64-bit.
#[derive(Debug, Clone, Copy)]
pub struct Excerpt<'a> {
    text: &'a str,
}

impl<'a> Excerpt<'a> {
    pub fn new(text: &'a str) -> Self {
        Excerpt { text }
    }

    /// The whole text, valid for `'a` (may outlive this `Excerpt`).
    pub fn text(&self) -> &'a str {
        self.text
    }

    /// All non-empty, trimmed sentences, in order. Zero-copy: each item points into the text.
    pub fn sentences(&self) -> Vec<&'a str> {
        self.iter_sentences().collect()
    }

    /// The longest sentence (first wins on ties), or `None` if there are no sentences.
    pub fn longest_sentence(&self) -> Option<&'a str> {
        self.iter_sentences()
            .reduce(|best, s| if s.len() > best.len() { s } else { best })
    }

    /// The first sentence containing `word` as a substring.
    pub fn first_sentence_containing(&self, word: &str) -> Option<&'a str> {
        self.iter_sentences().find(|s| s.contains(word))
    }

    /// Private helper returning a lazy iterator. In edition 2024 `impl Trait` in return position
    /// captures all in-scope lifetimes (`'a` and the `&self` lifetime). Copying `self.text` out
    /// first means the iterator only *needs* `'a`, which is why the public methods can return
    /// `&'a str`. `+ use<'a>` documents (and enforces) that we do not borrow `self`.
    fn iter_sentences(&self) -> impl Iterator<Item = &'a str> + use<'a> {
        self.text
            .split(['.', '!', '?'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "Call me Ishmael. Some years ago, never mind how long precisely! Why? ";

    #[test]
    fn sentences_are_split_trimmed_and_non_empty() {
        let e = Excerpt::new(TEXT);
        assert_eq!(
            e.sentences(),
            vec![
                "Call me Ishmael",
                "Some years ago, never mind how long precisely",
                "Why"
            ]
        );
    }

    #[test]
    fn empty_and_punctuation_only() {
        assert!(Excerpt::new("").sentences().is_empty());
        assert!(Excerpt::new(" ...!?  ").sentences().is_empty());
        assert_eq!(
            Excerpt::new("no terminator").sentences(),
            vec!["no terminator"]
        );
    }

    #[test]
    fn longest_sentence_first_wins() {
        assert_eq!(Excerpt::new("ab. cd. e.").longest_sentence(), Some("ab"));
        assert_eq!(Excerpt::new("").longest_sentence(), None);
        assert_eq!(
            Excerpt::new(TEXT).longest_sentence(),
            Some("Some years ago, never mind how long precisely")
        );
    }

    #[test]
    fn results_outlive_the_excerpt_struct() {
        let owned = String::from("First one. Second one is longer.");
        let (all, longest, text);
        {
            let e = Excerpt::new(&owned);
            all = e.sentences();
            longest = e.longest_sentence();
            text = e.text();
        } // `e` dropped; data still borrowed from `owned`
        assert_eq!(all.len(), 2);
        assert_eq!(longest, Some("Second one is longer"));
        assert_eq!(text, owned.as_str());
    }

    #[test]
    fn search_word_may_die_before_the_result() {
        let e = Excerpt::new(TEXT);
        let found;
        {
            let word = String::from("years");
            found = e.first_sentence_containing(&word);
        }
        assert_eq!(found, Some("Some years ago, never mind how long precisely"));
        assert_eq!(e.first_sentence_containing("whale"), None);
    }

    #[test]
    fn zero_copy() {
        let owned = String::from("Hello. World.");
        let e = Excerpt::new(&owned);
        let s = e.sentences();
        assert_eq!(s[1].as_ptr(), owned[7..].as_ptr());
    }
}
