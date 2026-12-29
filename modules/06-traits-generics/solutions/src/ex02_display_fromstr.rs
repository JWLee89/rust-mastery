//! # ex02 — `Display` and `FromStr` for a color type (round-trip)
//!
//! **Difficulty:** ★★
//!
//! **Goal:** Make `Rgb` print as `#rrggbb` (lowercase hex) and parse from `#rrggbb`, `rrggbb`
//! or the short form `#rgb` (each nibble doubled: `#f0a` == `#ff00aa`). Parsing errors are a
//! proper error enum that itself implements `Display` and `std::error::Error`.
//!
//! **Concepts:** `fmt::Display`, `Formatter` flags (`{:>10}` must work via `f.pad`), `FromStr`
//! (which powers `str::parse`), associated type `Err`, `ToString` via the blanket impl,
//! `std::error::Error`.
//!
//! **Hints (progressive):**
//! 1. `u8::from_str_radix(s, 16)` parses hex. Validate characters yourself first: `from_str_radix`
//!    accepts a leading `+`, which you must reject.
//! 2. `s.strip_prefix('#').unwrap_or(s)` removes an optional `#`.
//! 3. For padding/alignment support, build the string then call `f.pad(&s)`; a plain `write!`
//!    ignores width/alignment flags.
//! 4. You never implement `ToString` yourself: `impl<T: Display + ?Sized> ToString for T` exists.
//!
//! **Run:** `cargo test -p m06-exercises ex02`

use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseRgbError {
    /// Wrong number of hex digits (after stripping `#`). Holds the length found.
    BadLength(usize),
    /// A non-hex character. Holds the first offending char.
    BadChar(char),
}

impl fmt::Display for ParseRgbError {
    /// Messages: `"expected 3 or 6 hex digits, got N"` and `"invalid hex digit 'c'"`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadLength(n) => write!(f, "expected 3 or 6 hex digits, got {n}"),
            Self::BadChar(c) => write!(f, "invalid hex digit '{c}'"),
        }
    }
}

// `Error` has only provided methods; `Debug + Display` are its supertraits.
impl std::error::Error for ParseRgbError {}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Format into a small String, then `pad` so `{:>10}` / `{:<10}` / `{:^10}` are honored.
        // (If you don't care about width flags, `write!(f, "#{:02x}{:02x}{:02x}", ..)` is enough
        // and avoids the allocation.)
        let s = format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b);
        f.pad(&s)
    }
}

impl FromStr for Rgb {
    type Err = ParseRgbError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let hex = s.strip_prefix('#').unwrap_or(s);
        // Validate characters first: gives a precise error and rejects `+`, which
        // `from_str_radix` would otherwise accept.
        if let Some(c) = hex.chars().find(|c| !c.is_ascii_hexdigit()) {
            return Err(ParseRgbError::BadChar(c));
        }
        // All chars are ASCII now, so byte length == char count and slicing by bytes is safe.
        let byte = |i: usize, w: usize| -> u8 {
            let v = u8::from_str_radix(&hex[i..i + w], 16).expect("validated hex");
            if w == 1 { v * 17 } else { v } // 0xf -> 0xff (17 * 15 = 255)
        };
        match hex.len() {
            6 => Ok(Rgb { r: byte(0, 2), g: byte(2, 2), b: byte(4, 2) }),
            3 => Ok(Rgb { r: byte(0, 1), g: byte(1, 1), b: byte(2, 1) }),
            n => Err(ParseRgbError::BadLength(n)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_lowercase_hex_zero_padded() {
        assert_eq!(Rgb { r: 255, g: 0, b: 10 }.to_string(), "#ff000a");
        assert_eq!(Rgb::default().to_string(), "#000000");
    }

    #[test]
    fn display_honors_width_and_alignment() {
        let c = Rgb { r: 1, g: 2, b: 3 };
        assert_eq!(format!("{c:>10}"), "   #010203");
        assert_eq!(format!("{c:<9}|"), "#010203  |");
        assert_eq!(format!("{c:^11}"), "  #010203  ");
    }

    #[test]
    fn parse_long_forms() {
        assert_eq!("#ff8000".parse::<Rgb>(), Ok(Rgb { r: 255, g: 128, b: 0 }));
        assert_eq!("FF8000".parse::<Rgb>(), Ok(Rgb { r: 255, g: 128, b: 0 }));
    }

    #[test]
    fn parse_short_form_doubles_nibbles() {
        assert_eq!("#f0a".parse::<Rgb>(), Ok(Rgb { r: 0xff, g: 0x00, b: 0xaa }));
        assert_eq!("fff".parse::<Rgb>(), Ok(Rgb { r: 255, g: 255, b: 255 }));
    }

    #[test]
    fn parse_errors() {
        assert_eq!("#ff00".parse::<Rgb>(), Err(ParseRgbError::BadLength(4)));
        assert_eq!("".parse::<Rgb>(), Err(ParseRgbError::BadLength(0)));
        assert_eq!("#".parse::<Rgb>(), Err(ParseRgbError::BadLength(0)));
        assert_eq!("#gg0000".parse::<Rgb>(), Err(ParseRgbError::BadChar('g')));
        assert_eq!("+f0000".parse::<Rgb>(), Err(ParseRgbError::BadChar('+')));
        assert_eq!("#ff00é0".parse::<Rgb>(), Err(ParseRgbError::BadChar('é')));
    }

    #[test]
    fn error_messages_and_error_trait() {
        assert_eq!(ParseRgbError::BadLength(4).to_string(), "expected 3 or 6 hex digits, got 4");
        assert_eq!(ParseRgbError::BadChar('z').to_string(), "invalid hex digit 'z'");
        // Must be usable as a `Box<dyn Error>` (requires `impl Error`).
        let e: Box<dyn std::error::Error> = Box::new(ParseRgbError::BadChar('z'));
        assert_eq!(e.to_string(), "invalid hex digit 'z'");
    }

    #[test]
    fn round_trip_all_greys() {
        for v in 0..=255u8 {
            let c = Rgb { r: v, g: v.wrapping_mul(3), b: 255 - v };
            assert_eq!(c.to_string().parse::<Rgb>(), Ok(c));
        }
    }
}
