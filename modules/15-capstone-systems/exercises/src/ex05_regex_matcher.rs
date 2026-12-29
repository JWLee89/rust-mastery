//! # ex05 — A tiny regex engine: `.` `*` `+` `?` `\` `^` `$`
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** compile a pattern into a list of `(Atom, Quantifier)` items, then match it with a
//! greedy backtracking matcher. Supports:
//!
//! | syntax | meaning |
//! |---|---|
//! | `c` | literal char |
//! | `.` | any single char |
//! | `\c` | the literal `c` (so `\.` is a dot, `\*` a star, `\\` a backslash) |
//! | `x*` `x+` `x?` | zero-or-more / one-or-more / zero-or-one of the preceding atom (greedy) |
//! | `^` (first char) / `$` (last char) | anchors, only meaningful for `find` |
//!
//! This is capstone 5 (the grep clone) in miniature, and a lesson in "parse, don't validate":
//! once a `Regex` exists it is known to be well-formed, so matching never has to re-check.
//!
//! **Concepts:** two-phase design (compile → execute), error enums with positions,
//! recursion with explicit indices into `&[char]`, greedy backtracking, mapping char indices
//! back to byte offsets for slicing a `&str`.
//!
//! **Hints (progressive):**
//! 1. `compile`: iterate `pattern.chars()` with a `Peekable`; after reading an atom, peek for
//!    a quantifier. A quantifier with no atom before it is an error.
//! 2. `match_here(items, text, ti) -> Option<usize>` returns the end index of a match of
//!    `items` starting at `ti`. For `x*`: count how many chars `x` can eat (`max`), then try
//!    `max, max-1, ..., 0` and recurse on the rest (greedy with backtracking).
//! 3. `find`: try every start position (only 0 if anchored with `^`), first success wins.
//!    Convert char indices to byte offsets with `char_indices`.
//!
//! **Run:** `cargo test -p m15-exercises ex05`

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Atom {
    Lit(char),
    Any,
}

impl Atom {
    fn matches(self, c: char) -> bool {
        todo!()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quant {
    One,
    ZeroOrMore,
    OneOrMore,
    ZeroOrOne,
}

impl Quant {
    fn bounds(self) -> (usize, usize) {
        todo!()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegexError {
    /// A quantifier (`*`, `+`, `?`) with nothing to repeat, at this char index.
    NothingToRepeat(usize),
    /// Pattern ends with a lone `\`.
    TrailingBackslash,
}

impl fmt::Display for RegexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegexError::NothingToRepeat(i) => write!(f, "quantifier at {i} has nothing to repeat"),
            RegexError::TrailingBackslash => f.write_str("pattern ends with a trailing backslash"),
        }
    }
}

impl std::error::Error for RegexError {}

#[derive(Debug, Clone)]
pub struct Regex {
    items: Vec<(Atom, Quant)>,
    anchored_start: bool,
    anchored_end: bool,
}

impl Regex {
    pub fn new(pattern: &str) -> Result<Self, RegexError> {
        todo!()
    }

    /// True if the **whole** text matches (anchors are implied).
    pub fn is_full_match(&self, text: &str) -> bool {
        todo!()
    }

    /// Leftmost match as a byte range `(start, end)` into `text`, honouring `^` and `$`.
    pub fn find(&self, text: &str) -> Option<(usize, usize)> {
        todo!()
    }

    pub fn is_match(&self, text: &str) -> bool {
        todo!()
    }
}

/// Tries to match `items` at `text[ti..]`. Returns the end index on success.
/// If `must_end`, the match must consume the text to the end.
fn match_here(items: &[(Atom, Quant)], text: &[char], ti: usize, must_end: bool) -> Option<usize> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full(p: &str, t: &str) -> bool {
        Regex::new(p).unwrap().is_full_match(t)
    }

    fn find(p: &str, t: &str) -> Option<(usize, usize)> {
        Regex::new(p).unwrap().find(t)
    }

    #[test]
    fn literals_and_dot() {
        assert!(full("abc", "abc"));
        assert!(!full("abc", "abcd"));
        assert!(!full("abc", "ab"));
        assert!(full("a.c", "axc"));
        assert!(!full("a.c", "ac"));
        assert!(full("", ""));
        assert!(!full("", "a"));
    }

    #[test]
    fn star() {
        assert!(full("a*", ""));
        assert!(full("a*", "aaaa"));
        assert!(full("ab*c", "ac"));
        assert!(full("ab*c", "abbbc"));
        assert!(full(".*", "anything at all"));
        assert!(full("a.*b", "a123b"));
        assert!(!full("a.*b", "a123"));
    }

    #[test]
    fn star_needs_backtracking() {
        // Greedy `.*` first eats "xbyb", then must give back chars so the final `b` matches.
        assert!(full("a.*b", "axbyb"));
        assert!(full("a*a", "aaa"));
        assert!(full("a*ab", "aab"));
    }

    #[test]
    fn plus_and_question() {
        assert!(!full("ab+c", "ac"));
        assert!(full("ab+c", "abbc"));
        assert!(full("colou?r", "color"));
        assert!(full("colou?r", "colour"));
        assert!(!full("colou?r", "colouur"));
    }

    #[test]
    fn escapes() {
        assert!(full(r"a\.b", "a.b"));
        assert!(!full(r"a\.b", "axb"));
        assert!(full(r"2\*3", "2*3"));
        assert!(full(r"\\", "\\"));
        assert!(full(r"a\**", "a***"));
    }

    #[test]
    fn compile_errors() {
        assert_eq!(
            Regex::new("*a").unwrap_err(),
            RegexError::NothingToRepeat(0)
        );
        assert_eq!(
            Regex::new("a**").unwrap_err(),
            RegexError::NothingToRepeat(2)
        );
        assert_eq!(
            Regex::new("ab\\").unwrap_err(),
            RegexError::TrailingBackslash
        );
        assert_eq!(
            RegexError::NothingToRepeat(3).to_string(),
            "quantifier at 3 has nothing to repeat"
        );
    }

    #[test]
    fn find_leftmost_byte_offsets() {
        assert_eq!(find("b+", "aabbbc"), Some((2, 5)));
        assert_eq!(find("x", "abc"), None);
        assert_eq!(find("", "abc"), Some((0, 0)));
        assert_eq!(find("c", "abc"), Some((2, 3)));
    }

    #[test]
    fn find_with_anchors() {
        assert_eq!(find("^ab", "abab"), Some((0, 2)));
        assert_eq!(find("^b", "abab"), None);
        assert_eq!(find("ab$", "abab"), Some((2, 4)));
        assert_eq!(find("^a.*b$", "axxb"), Some((0, 4)));
        assert_eq!(find("^$", ""), Some((0, 0)));
        assert_eq!(
            find("a$b", "a$b"),
            Some((0, 3)),
            "$ mid-pattern is a literal"
        );
    }

    #[test]
    fn find_handles_multibyte_text() {
        let text = "héllo wörld";
        let (s, e) = find("w.r", text).unwrap();
        assert_eq!(&text[s..e], "wör");
        let (s, e) = find("é+l", text).unwrap();
        assert_eq!(&text[s..e], "él");
    }

    #[test]
    fn is_match_is_unanchored() {
        let r = Regex::new("erro?r?").unwrap();
        assert!(r.is_match("an error occurred"));
        assert!(r.is_match("err"));
        let r = Regex::new("fo+").unwrap();
        assert!(r.is_match("xxfoooyy"));
        assert!(!r.is_match("f"));
    }
}
