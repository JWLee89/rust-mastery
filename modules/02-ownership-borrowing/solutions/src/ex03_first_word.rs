//! # ex03 — First word, nth word, last word (zero-copy) ★
//!
//! **Goal:** return `&str` slices that point *into* the input — no allocation.
//! The tests verify that every returned slice lies inside the original string's
//! memory (pointer arithmetic), so returning a freshly allocated `String` would fail.
//!
//! Words are separated by ASCII whitespace (space, tab, newline). Leading and
//! trailing whitespace must be ignored.
//!
//! **Concepts:** `&str` as `(ptr, len)`, sub-slicing with byte ranges, why returning
//! a borrow ties the result to the input (lifetime elision: one input reference =>
//! output borrows from it), `split_ascii_whitespace`, `trim`, `rsplit`.
//!
//! **Hints:**
//! 1. For `first_word`, do it once by hand with `as_bytes().iter().position(..)`,
//!    then appreciate `split_ascii_whitespace().next()`.
//! 2. Slicing `&s[a..b]` is O(1): it just builds a new (ptr, len) pair.
//! 3. `last_word`: `split_ascii_whitespace().next_back()` works because the iterator
//!    is double-ended.
//!
//! Run: `cargo test -p m02-exercises ex03`

/// The first word, or `""` if there is none.
pub fn first_word(s: &str) -> &str {
    // Manual version to show what happens: skip leading whitespace, then find
    // the end of the word. Byte-wise scanning is safe for UTF-8 here because
    // ASCII whitespace bytes (< 0x80) never appear inside a multi-byte char.
    let bytes = s.as_bytes();
    let start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let end = bytes[start..]
        .iter()
        .position(|b| b.is_ascii_whitespace())
        .map_or(bytes.len(), |i| start + i);
    &s[start..end]
}

/// The `n`th word (0-based), if it exists.
pub fn nth_word(s: &str, n: usize) -> Option<&str> {
    // The iterator yields sub-slices of `s`; `nth` consumes lazily, no Vec built.
    s.split_ascii_whitespace().nth(n)
}

/// The last word, or `None` if there is none.
pub fn last_word(s: &str) -> Option<&str> {
    s.split_ascii_whitespace().next_back()
}

/// Split into `(first_word, rest)` where `rest` has leading whitespace trimmed.
/// Like a tiny command parser: `"git  commit -m x"` -> `("git", "commit -m x")`.
pub fn split_command(s: &str) -> (&str, &str) {
    let s = s.trim_start();
    // `split_once` with a closure pattern finds the first whitespace char.
    match s.split_once(|c: char| c.is_ascii_whitespace()) {
        Some((head, tail)) => (head, tail.trim_start()),
        None => (s, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// True if `inner` is located inside `outer`'s bytes (zero-copy check).
    fn points_into(outer: &str, inner: &str) -> bool {
        let o = outer.as_bytes().as_ptr_range();
        let i = inner.as_bytes().as_ptr_range();
        o.start <= i.start && i.end <= o.end
    }

    #[test]
    fn first_word_basic() {
        let s = String::from("hello world");
        let w = first_word(&s);
        assert_eq!(w, "hello");
        assert!(points_into(&s, w));
    }

    #[test]
    fn first_word_edge_cases() {
        assert_eq!(first_word(""), "");
        assert_eq!(first_word("   "), "");
        assert_eq!(first_word("single"), "single");
        assert_eq!(first_word("  \t padded  words "), "padded");
        assert_eq!(first_word("héllo wörld"), "héllo");
    }

    #[test]
    fn nth_word_cases() {
        let s = "the quick  brown\tfox";
        assert_eq!(nth_word(s, 0), Some("the"));
        assert_eq!(nth_word(s, 2), Some("brown"));
        assert_eq!(nth_word(s, 3), Some("fox"));
        assert_eq!(nth_word(s, 4), None);
        assert!(points_into(s, nth_word(s, 1).unwrap()));
        assert_eq!(nth_word("", 0), None);
    }

    #[test]
    fn last_word_cases() {
        assert_eq!(last_word("one two three  "), Some("three"));
        assert_eq!(last_word("solo"), Some("solo"));
        assert_eq!(last_word(" \n "), None);
    }

    #[test]
    fn split_command_cases() {
        let s = "  git   commit -m  msg";
        let (cmd, rest) = split_command(s);
        assert_eq!((cmd, rest), ("git", "commit -m  msg"));
        assert!(points_into(s, cmd) && points_into(s, rest));
        assert_eq!(split_command("ls"), ("ls", ""));
        assert_eq!(split_command(""), ("", ""));
        assert_eq!(split_command("echo\thi"), ("echo", "hi"));
    }
}
