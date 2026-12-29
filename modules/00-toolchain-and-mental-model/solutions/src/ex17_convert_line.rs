//! Solution: ex17 — Parse-and-convert: the core of a CLI tool.
//!
//! Alternative approaches: implement `std::str::FromStr` for a `Temperature`
//! type and `Display` for the result (modules 03/06) — then `line.parse::<Temperature>()`
//! reads beautifully. A hand-rolled parser like this one is what that impl would contain.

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
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConvertError::Empty => write!(f, "empty input"),
            ConvertError::MissingUnit => write!(f, "missing unit (expected C, F or K)"),
            ConvertError::UnknownUnit(c) => write!(f, "unknown unit {c:?} (expected C, F or K)"),
            ConvertError::BadNumber(s) => write!(f, "not a finite number: {s:?}"),
            ConvertError::BelowAbsoluteZero => write!(f, "temperature below absolute zero"),
        }
    }
}

/// "100C" -> "212.0F", "212 f" -> "100.0C", "0K" -> "-273.1C" etc.
pub fn convert_line(line: &str) -> Result<String, ConvertError> {
    let line = line.trim();
    // `chars().next_back()` gets the last *char* (not byte) — safe for any UTF-8.
    let Some(unit) = line.chars().next_back() else {
        return Err(ConvertError::Empty);
    };
    if unit.is_ascii_digit() || unit == '.' {
        return Err(ConvertError::MissingUnit);
    }
    // Slice off the unit using its UTF-8 length, so a non-ASCII unit like '°'
    // doesn't cause a "byte index is not a char boundary" panic.
    let number_part = line[..line.len() - unit.len_utf8()].trim();
    let value: f64 = number_part
        .parse()
        .ok()
        // "inf" and "NaN" parse successfully as f64 — reject them explicitly.
        .filter(|v: &f64| v.is_finite())
        .ok_or_else(|| ConvertError::BadNumber(number_part.to_string()))?;

    let (min, converted, out_unit) = match unit.to_ascii_uppercase() {
        'C' => (-273.15, value * 9.0 / 5.0 + 32.0, 'F'),
        'F' => (-459.67, (value - 32.0) * 5.0 / 9.0, 'C'),
        'K' => (0.0, value - 273.15, 'C'),
        other => return Err(ConvertError::UnknownUnit(other)),
    };
    if value < min {
        return Err(ConvertError::BelowAbsoluteZero);
    }
    Ok(format!("{converted:.1}{out_unit}"))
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
