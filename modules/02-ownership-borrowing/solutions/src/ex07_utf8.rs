//! # ex07 — UTF-8 without tears ★★
//!
//! **Goal:** internalize that a `String` is a `Vec<u8>` holding valid UTF-8, that
//! `len()` is bytes, and that every slice boundary must fall on a char boundary.
//! Implement each function without ever panicking on non-ASCII input.
//!
//! **Concepts:** `len` vs `chars().count()`, `char_indices`, `is_char_boundary`,
//! `char::len_utf8`, byte vs char offsets, `String::truncate` panics on non-boundaries,
//! `from_utf8` validation.
//!
//! **Hints:**
//! 1. `truncate_chars`: `s.char_indices().nth(n)` gives the byte offset of char `n`
//!    — slice up to it (or return `s` if there is no such char).
//! 2. `truncate_bytes_safe`: walk back from `max` while `!s.is_char_boundary(i)`.
//!    (std has `str::floor_char_boundary`; implement it yourself here.)
//! 3. `capitalize`: split off the first char with `chars()` then `as_str()` for the rest.
//!
//! Run: `cargo test -p m02-exercises ex07`

/// `(bytes, chars)` of `s`.
pub fn byte_and_char_len(s: &str) -> (usize, usize) {
    // `len` is O(1) (stored in the fat pointer). `chars().count()` is O(n): it must
    // decode the UTF-8 to know where chars begin.
    (s.len(), s.chars().count())
}

/// The first `n` chars of `s` (all of `s` if it has fewer), as a borrowed slice.
pub fn truncate_chars(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((byte_idx, _)) => &s[..byte_idx],
        None => s,
    }
}

/// The longest prefix of `s` that is at most `max` bytes AND ends on a char boundary.
/// Useful for fitting text into fixed-size byte buffers (DB columns, packets).
pub fn truncate_bytes_safe(s: &str, max: usize) -> &str {
    if max >= s.len() {
        return s;
    }
    let mut i = max;
    // Index 0 is always a boundary, so this terminates. At most 3 steps back,
    // since a UTF-8 char is at most 4 bytes.
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    &s[..i]
}

/// Byte offset at which the `n`th char starts, if it exists.
pub fn byte_offset_of_char(s: &str, n: usize) -> Option<usize> {
    s.char_indices().nth(n).map(|(i, _)| i)
}

/// Upper-case the first char (full Unicode mapping), leave the rest untouched.
pub fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => {
            // `chars.as_str()` is the *remaining* unconsumed slice — zero-copy.
            let rest = chars.as_str();
            let mut out = String::with_capacity(s.len());
            out.extend(first.to_uppercase()); // 'ß' -> "SS": may be several chars
            out.push_str(rest);
            out
        }
    }
}

/// Validate raw bytes as UTF-8 and count the chars that need more than one byte.
/// Returns `None` if the bytes are not valid UTF-8.
pub fn count_multibyte_chars(bytes: &[u8]) -> Option<usize> {
    // `from_utf8` validates once and gives back a `&str` borrowing `bytes` (no copy).
    let s = std::str::from_utf8(bytes).ok()?;
    Some(s.chars().filter(|c| c.len_utf8() > 1).count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths() {
        assert_eq!(byte_and_char_len("hello"), (5, 5));
        assert_eq!(byte_and_char_len("héllo"), (6, 5));
        assert_eq!(byte_and_char_len("日本"), (6, 2));
        assert_eq!(byte_and_char_len("🦀"), (4, 1));
        assert_eq!(byte_and_char_len(""), (0, 0));
    }

    #[test]
    fn truncate_by_chars() {
        assert_eq!(truncate_chars("héllo", 2), "hé");
        assert_eq!(truncate_chars("héllo", 0), "");
        assert_eq!(truncate_chars("héllo", 99), "héllo");
        assert_eq!(truncate_chars("🦀🦀🦀", 2), "🦀🦀");
    }

    #[test]
    fn truncate_by_bytes_never_splits_a_char() {
        assert_eq!(truncate_bytes_safe("héllo", 2), "h"); // byte 2 is inside 'é'
        assert_eq!(truncate_bytes_safe("héllo", 3), "hé");
        assert_eq!(truncate_bytes_safe("🦀x", 3), "");
        assert_eq!(truncate_bytes_safe("🦀x", 4), "🦀");
        assert_eq!(truncate_bytes_safe("abc", 10), "abc");
        assert_eq!(truncate_bytes_safe("", 0), "");
    }

    #[test]
    fn offsets() {
        let s = "aé日🦀z";
        assert_eq!(byte_offset_of_char(s, 0), Some(0));
        assert_eq!(byte_offset_of_char(s, 1), Some(1));
        assert_eq!(byte_offset_of_char(s, 2), Some(3));
        assert_eq!(byte_offset_of_char(s, 3), Some(6));
        assert_eq!(byte_offset_of_char(s, 4), Some(10));
        assert_eq!(byte_offset_of_char(s, 5), None);
    }

    #[test]
    fn capitalize_unicode() {
        assert_eq!(capitalize("hello"), "Hello");
        assert_eq!(capitalize("élan"), "Élan");
        assert_eq!(capitalize("ßtraße"), "SStraße");
        assert_eq!(capitalize(""), "");
        assert_eq!(capitalize("1abc"), "1abc");
    }

    #[test]
    fn multibyte_counting_and_validation() {
        assert_eq!(count_multibyte_chars("héllo 🦀".as_bytes()), Some(2));
        assert_eq!(count_multibyte_chars(b"plain"), Some(0));
        assert_eq!(count_multibyte_chars(&[0xC3]), None); // truncated sequence
        assert_eq!(count_multibyte_chars(&[0xFF, 0x41]), None);
    }
}
