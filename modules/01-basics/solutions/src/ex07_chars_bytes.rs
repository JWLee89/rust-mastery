//! # Exercise 07 — `char` vs `u8` (★★)
//!
//! **Goal:** understand that a `char` is a 4-byte Unicode scalar value, a `u8` is a byte, and a
//! byte literal `b'a'` is a `u8`. Know which conversions are free, which are checked, and which
//! do not exist.
//!
//! **Concepts:** `char::from_u32`, `char::from_digit`, `to_digit`, `is_ascii_*`, `u8 as char`
//! (the only integer→char `as` cast allowed), `char as u32`, `len_utf8`, UTF-8 encoding rules.
//!
//! **Hints (progressive):**
//! 1. For ASCII letters, work in `u8` space: `(b - b'a' + shift) % 26 + b'a'`.
//! 2. `c.to_digit(radix)` returns `Option<u32>`; `char::from_digit(d, radix)` goes back.
//! 3. UTF-8 length by code point: `< 0x80` → 1, `< 0x800` → 2, `< 0x10000` → 3, else 4.
//!
//! **Run:** `cargo test -p m01-exercises ex07`

/// Caesar-shift ASCII letters by `shift` (0..=25), preserving case. Anything else is unchanged.
/// `caesar('a', 3) == 'd'`, `caesar('Z', 1) == 'A'`, `caesar('é', 5) == 'é'`.
pub fn caesar(c: char, shift: u8) -> char {
    // `match` on char ranges reads like the spec. The `_` arm diverges with `return c`;
    // `return` has type `!`, which coerces to u8, so the match still type-checks.
    let base = match c {
        'a'..='z' => b'a',
        'A'..='Z' => b'A',
        _ => return c,
    };
    // `c as u8` is lossy in general (it truncates the code point!), but here we just proved c
    // is ASCII, so the value is < 128 and the cast is exact.
    let offset = (c as u8 - base + shift % 26) % 26;
    // `u8 as char` is always valid: every value 0..=255 is a Unicode scalar (U+0000..=U+00FF).
    (base + offset) as char
}

/// Value of a hexadecimal digit character (`'0'..='9'`, `'a'..='f'`, `'A'..='F'`).
pub fn hex_value(c: char) -> Option<u8> {
    // to_digit returns Option<u32>; map to u8. The value is < 16, so the cast cannot truncate.
    // (`u8::try_from(d).ok()` would also work, at the cost of a redundant check.)
    c.to_digit(16).map(|d| d as u8)
}

/// The two lowercase hex characters for a byte. `to_hex(0xAF) == ['a', 'f']`.
pub fn to_hex(byte: u8) -> [char; 2] {
    // A lookup table indexed by nibble is branch-free and is how real hex encoders work.
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    [
        DIGITS[usize::from(byte >> 4)] as char,
        DIGITS[usize::from(byte & 0x0f)] as char,
    ]
}

/// Number of bytes `c` occupies in UTF-8, computed from its code point (don't call `len_utf8`).
pub fn utf8_len(c: char) -> usize {
    match c as u32 {
        0..=0x7F => 1,
        0x80..=0x7FF => 2,
        0x800..=0xFFFF => 3,
        _ => 4,
    }
}

/// Build a char from a code point if it is a valid Unicode scalar value
/// (0..=0x10FFFF excluding the surrogate range 0xD800..=0xDFFF).
pub fn char_from_code_point(cp: u32) -> Option<char> {
    // This is the checked conversion. `char::try_from(cp).ok()` is equivalent.
    // There is no `cp as char` for u32 — that is a compile error (E0604) precisely because
    // not every u32 is a valid char.
    char::from_u32(cp)
}

/// Count vowels (a, e, i, o, u, either case) in ASCII text given as bytes.
pub fn count_ascii_vowels(text: &[u8]) -> usize {
    let mut n = 0;
    for &b in text {
        // `to_ascii_lowercase` on u8 is a branch-light bit trick; `matches!` is a match that
        // returns bool.
        if matches!(b.to_ascii_lowercase(), b'a' | b'e' | b'i' | b'o' | b'u') {
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex07_caesar_basic_and_wrap() {
        assert_eq!(caesar('a', 3), 'd');
        assert_eq!(caesar('x', 3), 'a');
        assert_eq!(caesar('Z', 1), 'A');
        assert_eq!(caesar('M', 0), 'M');
        assert_eq!(caesar('m', 25), 'l');
    }

    #[test]
    fn ex07_caesar_non_letters_unchanged() {
        assert_eq!(caesar('5', 3), '5');
        assert_eq!(caesar(' ', 3), ' ');
        assert_eq!(caesar('é', 5), 'é');
        assert_eq!(caesar('🦀', 5), '🦀');
    }

    #[test]
    fn ex07_hex_value() {
        assert_eq!(hex_value('0'), Some(0));
        assert_eq!(hex_value('9'), Some(9));
        assert_eq!(hex_value('a'), Some(10));
        assert_eq!(hex_value('F'), Some(15));
        assert_eq!(hex_value('g'), None);
        assert_eq!(hex_value('٣'), None, "non-ASCII digits are not hex digits");
    }

    #[test]
    fn ex07_to_hex() {
        assert_eq!(to_hex(0x00), ['0', '0']);
        assert_eq!(to_hex(0xaf), ['a', 'f']);
        assert_eq!(to_hex(0x7e), ['7', 'e']);
        assert_eq!(to_hex(0xff), ['f', 'f']);
    }

    #[test]
    fn ex07_utf8_len_matches_std() {
        for c in [
            'a',
            '\0',
            '\u{7f}',
            'é',
            '\u{7ff}',
            '\u{800}',
            '€',
            '\u{ffff}',
            '🦀',
            char::MAX,
        ] {
            assert_eq!(utf8_len(c), c.len_utf8(), "{c:?}");
        }
    }

    #[test]
    fn ex07_char_from_code_point() {
        assert_eq!(char_from_code_point(0x41), Some('A'));
        assert_eq!(char_from_code_point(0x1F980), Some('🦀'));
        assert_eq!(
            char_from_code_point(0xD800),
            None,
            "surrogates are not chars"
        );
        assert_eq!(char_from_code_point(0xDFFF), None);
        assert_eq!(char_from_code_point(0x10FFFF), Some(char::MAX));
        assert_eq!(char_from_code_point(0x110000), None);
    }

    #[test]
    fn ex07_count_ascii_vowels() {
        assert_eq!(count_ascii_vowels(b""), 0);
        assert_eq!(count_ascii_vowels(b"Rust"), 1);
        assert_eq!(count_ascii_vowels(b"AEIOU aeiou"), 10);
        assert_eq!(count_ascii_vowels(b"rhythm"), 0);
    }
}
