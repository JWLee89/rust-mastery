//! # ex17 — Parse-and-convert: the core of a CLI tool  (★★★★)
//!
//! **Goal:** write a small, robust parser with precise error reporting. This is
//! the heart of the module project (`project.md`): the CLI just reads lines and
//! calls this function.
//!
//! **Spec:** input is a number followed by a unit letter `C`, `F` or `K`
//! (case-insensitive), with optional whitespace anywhere around/between them.
//! - `C` → convert to Fahrenheit, `F` → Celsius, `K` → Celsius.
//! - Output: value with exactly 1 decimal + output unit, e.g. `"212.0F"`.
//! - Errors, checked in this order:
//!   1. empty/whitespace-only → `Empty`
//!   2. last char is an ASCII digit or `.` → `MissingUnit`
//!   3. the number part (trimmed) does not parse as a *finite* `f64` → `BadNumber(number_part)`
//!   4. unit (uppercased) not C/F/K → `UnknownUnit(uppercased_unit)`
//!   5. below absolute zero (−273.15 °C, −459.67 °F, 0 K) → `BelowAbsoluteZero`
//! - Must never panic, even for non-ASCII input like `"100°"`.
//!
//! Also implement `Display` for `ConvertError` (exact strings are in the tests).
//!
//! **Concepts:** `trim`, `chars().next_back()`, `char::len_utf8`, string slicing by
//! byte index, `str::parse::<f64>`, `f64::is_finite`, `let ... else`, `match` on chars,
//! `Result`, `?`, `Option::filter`/`ok_or_else`.
//!
//! **Hints:**
//! 1. `let Some(unit) = line.chars().next_back() else { return Err(ConvertError::Empty) };`
//! 2. Number part: `line[..line.len() - unit.len_utf8()].trim()`. Why not `line.len() - 1`?
//! 3. `"inf".parse::<f64>()` is `Ok(inf)`! Check `is_finite()`.
//! 4. `match unit.to_ascii_uppercase() { 'C' => ..., 'F' => ..., 'K' => ..., other => ... }`
//!    returning `(minimum, converted_value, output_unit)`.
//!
//! **Run:** `cargo test -p m00-exercises ex17`

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum ConvertError {
    Empty,
    MissingUnit,
    UnknownUnit(char),
    BadNumber(String),
    BelowAbsoluteZero,
}

impl fmt::Display for ConvertError {
    /// Messages:
    /// - `Empty` → `empty input`
    /// - `MissingUnit` → `missing unit (expected C, F or K)`
    /// - `UnknownUnit(c)` → `unknown unit 'X' (expected C, F or K)` (char in Debug form)
    /// - `BadNumber(s)` → `not a finite number: "abc"` (string in Debug form)
    /// - `BelowAbsoluteZero` → `temperature below absolute zero`
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// Converts one line like `"100C"` into `"212.0F"`. See module docs for the full spec.
pub fn convert_line(line: &str) -> Result<String, ConvertError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn celsius_to_fahrenheit() {
        assert_eq!(convert_line("100C"), Ok("212.0F".to_string()));
        assert_eq!(convert_line("0c"), Ok("32.0F".to_string()));
        assert_eq!(convert_line("-40C"), Ok("-40.0F".to_string()));
    }

    #[test]
    fn fahrenheit_to_celsius() {
        assert_eq!(convert_line("212F"), Ok("100.0C".to_string()));
        assert_eq!(convert_line("98.6 f"), Ok("37.0C".to_string()));
    }

    #[test]
    fn kelvin_to_celsius() {
        assert_eq!(convert_line("273.15K"), Ok("0.0C".to_string()));
        assert_eq!(convert_line("300 k"), Ok("26.9C".to_string()));
    }

    #[test]
    fn whitespace_is_tolerated() {
        assert_eq!(convert_line("   37.5   C  "), Ok("99.5F".to_string()));
        assert_eq!(convert_line("\t-10C\n"), Ok("14.0F".to_string()));
    }

    #[test]
    fn empty_input() {
        assert_eq!(convert_line(""), Err(ConvertError::Empty));
        assert_eq!(convert_line("   "), Err(ConvertError::Empty));
    }

    #[test]
    fn missing_unit() {
        assert_eq!(convert_line("100"), Err(ConvertError::MissingUnit));
        assert_eq!(convert_line("3."), Err(ConvertError::MissingUnit));
    }

    #[test]
    fn unknown_unit_is_reported_uppercased() {
        assert_eq!(convert_line("100X"), Err(ConvertError::UnknownUnit('X')));
        assert_eq!(convert_line("100r"), Err(ConvertError::UnknownUnit('R')));
    }

    #[test]
    fn non_ascii_unit_does_not_panic() {
        assert_eq!(convert_line("100°"), Err(ConvertError::UnknownUnit('°')));
    }

    #[test]
    fn bad_numbers() {
        assert_eq!(
            convert_line("abcC"),
            Err(ConvertError::BadNumber("abc".to_string()))
        );
        assert_eq!(
            convert_line("C"),
            Err(ConvertError::BadNumber(String::new()))
        );
        assert_eq!(
            convert_line("1.2.3F"),
            Err(ConvertError::BadNumber("1.2.3".to_string()))
        );
    }

    #[test]
    fn infinity_and_nan_are_rejected() {
        assert_eq!(
            convert_line("infC"),
            Err(ConvertError::BadNumber("inf".to_string()))
        );
        assert_eq!(
            convert_line("NaN F"),
            Err(ConvertError::BadNumber("NaN".to_string()))
        );
    }

    #[test]
    fn below_absolute_zero() {
        assert_eq!(convert_line("-300C"), Err(ConvertError::BelowAbsoluteZero));
        assert_eq!(convert_line("-500F"), Err(ConvertError::BelowAbsoluteZero));
        assert_eq!(convert_line("-1K"), Err(ConvertError::BelowAbsoluteZero));
    }

    #[test]
    fn exactly_absolute_zero_is_ok() {
        assert_eq!(convert_line("0K"), Ok("-273.1C".to_string()));
        assert!(convert_line("-273.15C").is_ok());
    }

    #[test]
    fn error_messages_are_human_readable() {
        assert_eq!(ConvertError::Empty.to_string(), "empty input");
        assert_eq!(
            ConvertError::UnknownUnit('X').to_string(),
            "unknown unit 'X' (expected C, F or K)"
        );
    }
}
