//! # ex04 — zero-copy `Tokenizer<'a>` implementing `Iterator<Item = &'a str>`
//!
//! **Difficulty:** ★★
//!
//! **Goal:** a tiny lexer that never allocates: every token is a sub-slice of the source.
//!
//! Token rules (apply in this order after skipping ASCII whitespace):
//! 1. identifier: `[A-Za-z_][A-Za-z0-9_]*`
//! 2. number: `[0-9]+`
//! 3. string literal: `"` up to and including the next `"` (no escapes). Unterminated -> rest of input.
//! 4. two-char operators: `==`, `!=`, `<=`, `>=`, `->`
//! 5. anything else: exactly one `char` (may be multi-byte UTF-8, e.g. `π`).
//!
//! **Concepts:** struct holding `&'a str`, `Iterator` with `type Item = &'a str`, why the item
//! lifetime is `'a` and not the `&mut self` lifetime, `FusedIterator`, byte vs char indexing.
//!
//! **Hints:**
//! 1. Keep `src: &'a str` and a byte offset `pos`. `&self.src[self.pos..]` has type `&'a str`
//!    because `self.src` is a *shared* reference (you can re-borrow through it for its full `'a`).
//! 2. Work on `as_bytes()` for ASCII classification; only slice `&str` at char boundaries.
//!    All ASCII bytes are char boundaries; for rule 5 use `chars().next()?.len_utf8()`.
//! 3. `remaining()` returns the not-yet-consumed input (whitespace included).
//!
//! **Run:** `cargo test -p m07-exercises ex04`

use std::iter::FusedIterator;

const TWO_CHAR_OPS: [&str; 5] = ["==", "!=", "<=", ">=", "->"];

#[derive(Debug, Clone)]
pub struct Tokenizer<'a> {
    src: &'a str,
    /// Byte offset of the next unread byte. Invariant: always on a char boundary.
    pos: usize,
}

impl<'a> Tokenizer<'a> {
    pub fn new(src: &'a str) -> Self {
        Tokenizer { src, pos: 0 }
    }

    /// The unconsumed input. Tied to `'a`, so it may outlive the tokenizer.
    pub fn remaining(&self) -> &'a str {
        &self.src[self.pos..]
    }
}

impl<'a> Iterator for Tokenizer<'a> {
    // The item borrows the SOURCE (`'a`), not the tokenizer. That is what lets callers
    // `collect()` tokens and keep them after the tokenizer is gone.
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        let rest = self.remaining();
        let trimmed = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
        self.pos += rest.len() - trimmed.len();

        let bytes = trimmed.as_bytes();
        let first = *bytes.first()?; // `?` on Option: end of input -> None
        let len = match first {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                1 + bytes[1..]
                    .iter()
                    .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
                    .count()
            }
            b'0'..=b'9' => bytes.iter().take_while(|b| b.is_ascii_digit()).count(),
            b'"' => match trimmed[1..].find('"') {
                Some(i) => i + 2, // opening quote + contents + closing quote
                None => trimmed.len(),
            },
            _ if TWO_CHAR_OPS.iter().any(|op| trimmed.starts_with(op)) => 2,
            // Non-ASCII or other punctuation: one full char, never split a UTF-8 sequence.
            _ => trimmed.chars().next()?.len_utf8(),
        };

        self.pos += len;
        Some(&trimmed[..len])
    }
}

// Once `next` returns None it keeps returning None (pos stays at the end), so we may promise it.
impl FusedIterator for Tokenizer<'_> {}

// Alternative approaches:
// - Track `rest: &'a str` instead of `pos` and shrink it (`self.rest = &self.rest[len..]`).
//   Equivalent; `pos` makes error reporting with byte offsets easy.
// - Yield `(Span, Kind)` instead of `&str` for a real lexer (see project.md).

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(s: &str) -> Vec<&str> {
        Tokenizer::new(s).collect()
    }

    #[test]
    fn simple_statement() {
        assert_eq!(toks("let x = 42;"), ["let", "x", "=", "42", ";"]);
    }

    #[test]
    fn identifiers_with_digits_and_underscores() {
        assert_eq!(toks("_a1 b_2c 3d"), ["_a1", "b_2c", "3", "d"]);
    }

    #[test]
    fn two_char_operators() {
        assert_eq!(
            toks("a==b!=c<=d>=e->f"),
            ["a", "==", "b", "!=", "c", "<=", "d", ">=", "e", "->", "f"]
        );
        assert_eq!(toks("= = < >"), ["=", "=", "<", ">"]);
    }

    #[test]
    fn string_literals() {
        assert_eq!(
            toks(r#"print("hi there")"#),
            ["print", "(", "\"hi there\"", ")"]
        );
        assert_eq!(toks(r#"x = "unterminated"#), ["x", "=", "\"unterminated"]);
        assert_eq!(toks(r#""""#), ["\"\""]);
    }

    #[test]
    fn unicode_is_one_char_token() {
        assert_eq!(toks("π * r²"), ["π", "*", "r", "²"]);
    }

    #[test]
    fn whitespace_only_and_empty() {
        assert!(toks("").is_empty());
        assert!(toks(" \t\n  ").is_empty());
    }

    #[test]
    fn fused_after_end() {
        let mut t = Tokenizer::new("a");
        assert_eq!(t.next(), Some("a"));
        assert_eq!(t.next(), None);
        assert_eq!(t.next(), None);
    }

    #[test]
    fn remaining_tracks_progress() {
        let mut t = Tokenizer::new("fn main ( )");
        t.next();
        assert_eq!(t.remaining(), " main ( )");
        t.next();
        t.next();
        t.next();
        assert_eq!(t.remaining(), "");
    }

    #[test]
    fn tokens_outlive_the_tokenizer_and_are_zero_copy() {
        let src = String::from("alpha + beta");
        let collected: Vec<&str>;
        {
            let t = Tokenizer::new(&src);
            collected = t.collect();
        }
        assert_eq!(collected, ["alpha", "+", "beta"]);
        let range = src.as_ptr() as usize..src.as_ptr() as usize + src.len();
        for tok in collected {
            assert!(
                range.contains(&(tok.as_ptr() as usize)),
                "token {tok:?} was copied"
            );
        }
    }
}
