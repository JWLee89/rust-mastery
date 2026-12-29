//! # ex05 — Reverse words: allocating once, and fully in place ★★
//!
//! **Goal:** two versions of the same task with different ownership trade-offs.
//!
//! * `reverse_words(&str) -> String`: allocate **exactly one** String of the right
//!   capacity (the test checks capacity), words separated by single spaces.
//! * `reverse_words_in_place(&mut [u8])`: ASCII only, zero allocations. Classic trick:
//!   reverse the whole buffer, then reverse each word back.
//!   `b"the sky is blue"` -> `b"blue is sky the"`. Spaces are preserved exactly
//!   where they fall after the whole-buffer reversal.
//!
//! **Concepts:** `String::with_capacity`, `push_str`, `&mut [u8]` sub-slicing,
//! `slice::reverse`, why in-place byte reversal is only valid for ASCII (reversing
//! the bytes of a multi-byte UTF-8 char produces invalid UTF-8).
//!
//! **Hints:**
//! 1. The exact output length is `sum(word lengths) + (words - 1)`; compute it with a
//!    first pass, or accept `s.len()` as an upper bound — the test only requires
//!    `capacity() >= len()` *and* no more than `s.len()`.
//! 2. For in-place: walk with an index `start`; whenever you hit a space or the end,
//!    `buf[start..i].reverse()`.
//!
//! Run: `cargo test -p m02-exercises ex05`

/// Words of `s` (split on ASCII whitespace) in reverse order, joined by one space.
pub fn reverse_words(s: &str) -> String {
    // Upper bound on the output size: the input length. One allocation, no regrowth.
    let mut out = String::with_capacity(s.len());
    for (i, w) in s.split_ascii_whitespace().rev().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
    // Alternative: `s.split_ascii_whitespace().rev().collect::<Vec<_>>().join(" ")`
    // is shorter but allocates a temporary Vec<&str> plus the String.
}

/// Reverse the order of space-separated words in an ASCII byte buffer, in place.
pub fn reverse_words_in_place(buf: &mut [u8]) {
    buf.reverse();
    let mut start = 0;
    for i in 0..=buf.len() {
        if i == buf.len() || buf[i] == b' ' {
            // `buf[start..i]` is a reborrowed `&mut [u8]` window; reversing it
            // touches only that word.
            buf[start..i].reverse();
            start = i + 1;
        }
    }
    // Alternative: `for word in buf.split_mut(|&b| b == b' ') { word.reverse(); }`
    // — `split_mut` hands out disjoint `&mut [u8]` pieces safely.
}

/// Reverse the characters of each word but keep word order: `"hello world"` -> `"olleh dlrow"`.
/// Must work for any UTF-8 (reverse `char`s, not bytes). Whitespace is preserved as-is.
pub fn reverse_each_word(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut word_start = None;
    for (i, c) in s.char_indices() {
        if c.is_whitespace() {
            if let Some(ws) = word_start.take() {
                out.extend(s[ws..i].chars().rev());
            }
            out.push(c);
        } else if word_start.is_none() {
            word_start = Some(i);
        }
    }
    if let Some(ws) = word_start {
        out.extend(s[ws..].chars().rev());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverse_words_basic() {
        assert_eq!(reverse_words("the sky is blue"), "blue is sky the");
        assert_eq!(reverse_words("  hello   world  "), "world hello");
        assert_eq!(reverse_words("one"), "one");
        assert_eq!(reverse_words(""), "");
        assert_eq!(reverse_words("γειά σου κόσμε"), "κόσμε σου γειά");
    }

    #[test]
    fn reverse_words_allocates_sensibly() {
        let input = "a bb ccc dddd";
        let out = reverse_words(input);
        assert!(out.capacity() >= out.len());
        assert!(out.capacity() <= input.len(), "allocate once, at most input len");
    }

    #[test]
    fn in_place_ascii() {
        let mut b = *b"the sky is blue";
        reverse_words_in_place(&mut b);
        assert_eq!(&b, b"blue is sky the");

        let mut single = *b"word";
        reverse_words_in_place(&mut single);
        assert_eq!(&single, b"word");

        let mut empty: [u8; 0] = [];
        reverse_words_in_place(&mut empty);

        let mut spaced = *b"ab  cd ";
        reverse_words_in_place(&mut spaced);
        assert_eq!(&spaced, b" cd  ab");
    }

    #[test]
    fn in_place_on_vec_slice() {
        let mut v = b"x hello world y".to_vec();
        reverse_words_in_place(&mut v[2..13]);
        assert_eq!(v, b"x world hello y");
    }

    #[test]
    fn each_word_reversed_unicode_safe() {
        assert_eq!(reverse_each_word("hello world"), "olleh dlrow");
        assert_eq!(reverse_each_word("  héllo\tñu "), "  olléh\tuñ ");
        assert_eq!(reverse_each_word(""), "");
        assert_eq!(reverse_each_word("a"), "a");
    }
}
