//! # ex03 — A custom error enum with `Display` + `Error` (★★)
//!
//! **Goal:** parse CSS-style hex colors (`#RRGGBB` or `#RGB`) via `FromStr`,
//! returning a precise, matchable error enum.
//!
//! **Concepts:** error enums, `impl Display`, `impl std::error::Error`,
//! `FromStr` with an associated `Err` type, `char_indices`, error message
//! conventions (lowercase, no trailing period).
//!
//! **Rules (checked in this order):**
//! 1. empty string -> `ColorError::Empty`
//! 2. no leading `#` -> `ColorError::MissingHash`
//! 3. number of **chars** after `#` not 3 or 6 -> `ColorError::BadLength(n)`
//! 4. first non-hex-digit char -> `ColorError::InvalidHex { position, ch }`,
//!    where `position` is the **byte** offset in the *original* string
//! 5. `#RGB` expands each digit: `#f80` == `#ff8800`
//!
//! **Display messages** (exact):
//! * `empty color string`
//! * `color must start with '#'`
//! * `expected 3 or 6 hex digits, found {n}`
//! * `invalid hex digit '{ch}' at byte {position}`
//!
//! **Hints:**
//! 1. `char::to_digit(16)` returns `Option<u32>`.
//! 2. Validate all chars first with `char_indices()` (offset +1 for the `#`),
//!    then convert with `u8::from_str_radix(&s[i..i+2], 16)` or digit math.
//!
//! **Run:** `cargo test -p m04-exercises ex03`

use std::error::Error;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// Everything that can go wrong parsing an [`Rgb`].
///
/// Why an enum: callers can `match` on the variant (e.g. highlight the bad
/// character in an editor using `position`), which a `String` can't offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorError {
    Empty,
    MissingHash,
    BadLength(usize),
    InvalidHex { position: usize, ch: char },
}

impl fmt::Display for ColorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

// All methods of `Error` have defaults; a leaf error (no underlying cause)
// needs an empty impl. `Debug + Display` are supertraits, so they must exist.
impl Error for ColorError {}

impl FromStr for Rgb {
    type Err = ColorError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}

impl fmt::Display for Rgb {
    /// Always formats as lowercase `#rrggbb`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_six_digit() {
        assert_eq!("#ff8800".parse::<Rgb>(), Ok(Rgb(255, 136, 0)));
        assert_eq!("#000000".parse::<Rgb>(), Ok(Rgb(0, 0, 0)));
        assert_eq!("#A1b2C3".parse::<Rgb>(), Ok(Rgb(0xa1, 0xb2, 0xc3)));
    }

    #[test]
    fn parses_three_digit_shorthand() {
        assert_eq!("#f80".parse::<Rgb>(), Ok(Rgb(255, 136, 0)));
        assert_eq!("#FFF".parse::<Rgb>(), Ok(Rgb(255, 255, 255)));
        assert_eq!("#000".parse::<Rgb>(), Ok(Rgb(0, 0, 0)));
    }

    #[test]
    fn display_roundtrip() {
        let c: Rgb = "#ABC".parse().unwrap();
        assert_eq!(c.to_string(), "#aabbcc");
        assert_eq!(c.to_string().parse::<Rgb>(), Ok(c));
    }

    #[test]
    fn empty() {
        assert_eq!("".parse::<Rgb>(), Err(ColorError::Empty));
    }

    #[test]
    fn missing_hash() {
        assert_eq!("ff8800".parse::<Rgb>(), Err(ColorError::MissingHash));
        assert_eq!(" #fff".parse::<Rgb>(), Err(ColorError::MissingHash));
    }

    #[test]
    fn bad_length_counts_chars_not_bytes() {
        assert_eq!("#".parse::<Rgb>(), Err(ColorError::BadLength(0)));
        assert_eq!("#ff88".parse::<Rgb>(), Err(ColorError::BadLength(4)));
        assert_eq!("#ff88001".parse::<Rgb>(), Err(ColorError::BadLength(7)));
        // 'é' is 2 bytes but one char
        assert_eq!("#éé".parse::<Rgb>(), Err(ColorError::BadLength(2)));
    }

    #[test]
    fn length_is_checked_before_digits() {
        assert_eq!("#zz".parse::<Rgb>(), Err(ColorError::BadLength(2)));
    }

    #[test]
    fn invalid_hex_reports_byte_position() {
        assert_eq!(
            "#12x456".parse::<Rgb>(),
            Err(ColorError::InvalidHex {
                position: 3,
                ch: 'x'
            })
        );
        assert_eq!(
            "#g00".parse::<Rgb>(),
            Err(ColorError::InvalidHex {
                position: 1,
                ch: 'g'
            })
        );
        // byte offsets account for multi-byte chars before the bad one
        assert_eq!(
            "#aéb".parse::<Rgb>(),
            Err(ColorError::InvalidHex {
                position: 2,
                ch: 'é'
            })
        );
    }

    #[test]
    fn display_messages() {
        assert_eq!(ColorError::Empty.to_string(), "empty color string");
        assert_eq!(
            ColorError::MissingHash.to_string(),
            "color must start with '#'"
        );
        assert_eq!(
            ColorError::BadLength(4).to_string(),
            "expected 3 or 6 hex digits, found 4"
        );
        assert_eq!(
            ColorError::InvalidHex {
                position: 3,
                ch: 'x'
            }
            .to_string(),
            "invalid hex digit 'x' at byte 3"
        );
    }

    #[test]
    fn is_a_std_error() {
        fn assert_error<E: Error + Send + Sync + 'static>() {}
        assert_error::<ColorError>();
        let boxed: Box<dyn Error> = Box::new(ColorError::Empty);
        assert!(boxed.source().is_none());
    }
}
