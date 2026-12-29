//! # ex08 — Conversions: `From`/`Into`, `TryFrom`/`TryInto`, and `?` error conversion
//!
//! **Difficulty:** ★★
//!
//! **Goal:** Implement infallible conversions between temperature units with `From`, a validated
//! `Percent` with `TryFrom<i32>` (and `TryFrom<f64>`), and an application error type that `?`
//! converts into automatically via `From`.
//!
//! **Concepts:** implement `From`, get `Into` for free (blanket impl), `TryFrom` with an associated
//! `Error`, `TryInto` for free, `?` calling `From::from` on the error, accepting `impl Into<T>`
//! in APIs, generic params on traits (`From<T>`: many impls per type) vs associated types.
//!
//! **Hints (progressive):**
//! 1. Never implement `Into` directly (clippy: `from_over_into`): implement `From` and the blanket
//!    `impl<T, U: From<T>> Into<U> for T` gives you `Into`.
//! 2. `TryFrom<f64>` must reject NaN: `!(0.0..=100.0).contains(&v)` is true for NaN, which is what
//!    you want.
//! 3. `parse_percent` chains two fallible steps. With `impl From<ParseIntError> for AppError` and
//!    `impl From<PercentError> for AppError`, both can use `?`.
//!
//! **Run:** `cargo test -p m06-exercises ex08`

use std::num::ParseIntError;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Celsius(pub f64);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fahrenheit(pub f64);

impl From<Celsius> for Fahrenheit {
    fn from(c: Celsius) -> Self {
        Fahrenheit(c.0 * 9.0 / 5.0 + 32.0)
    }
}

impl From<Fahrenheit> for Celsius {
    fn from(f: Fahrenheit) -> Self {
        Celsius((f.0 - 32.0) * 5.0 / 9.0)
    }
}

/// Accept anything convertible to `Celsius` (including `Celsius` itself, via the reflexive
/// `impl<T> From<T> for T`). Returns `true` if water boils (>= 100 °C) at sea level.
pub fn boils(t: impl Into<Celsius>) -> bool {
    t.into().0 >= 100.0
}

/// An integer percentage in `0..=100`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Percent(u8);

impl Percent {
    pub fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PercentError {
    OutOfRange(i64),
    NotFinite,
}

impl std::fmt::Display for PercentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OutOfRange(v) => write!(f, "{v} is not in 0..=100"),
            Self::NotFinite => f.write_str("value is not a finite number"),
        }
    }
}
impl std::error::Error for PercentError {}

impl TryFrom<i32> for Percent {
    type Error = PercentError;
    fn try_from(v: i32) -> Result<Self, Self::Error> {
        // `u8::try_from` handles negatives and >255; the extra check handles 101..=255.
        match u8::try_from(v) {
            Ok(p) if p <= 100 => Ok(Percent(p)),
            _ => Err(PercentError::OutOfRange(v.into())),
        }
    }
}

impl TryFrom<f64> for Percent {
    type Error = PercentError;
    /// Rounds to the nearest integer. NaN/inf -> `NotFinite`; out of range -> `OutOfRange(rounded)`.
    fn try_from(v: f64) -> Result<Self, Self::Error> {
        if !v.is_finite() {
            return Err(PercentError::NotFinite);
        }
        let r = v.round();
        if (0.0..=100.0).contains(&r) {
            // In range, so the `as` cast cannot truncate or saturate.
            Ok(Percent(r as u8))
        } else {
            // `as i64` saturates for huge values, which is fine for an error report.
            Err(PercentError::OutOfRange(r as i64))
        }
    }
}

impl From<Percent> for f64 {
    /// `Percent(50)` -> `0.5`
    fn from(p: Percent) -> f64 {
        f64::from(p.0) / 100.0
    }
}

/// The application-level error: one variant per underlying failure.
#[derive(Debug, PartialEq)]
pub enum AppError {
    Parse(ParseIntError),
    Range(PercentError),
}

impl From<ParseIntError> for AppError {
    fn from(e: ParseIntError) -> Self {
        AppError::Parse(e)
    }
}

impl From<PercentError> for AppError {
    fn from(e: PercentError) -> Self {
        AppError::Range(e)
    }
}

/// `" 42 "` -> `Ok(Percent(42))`. `?` desugars (roughly) to
/// `match x { Ok(v) => v, Err(e) => return Err(From::from(e)) }`.
pub fn parse_percent(s: &str) -> Result<Percent, AppError> {
    let n: i32 = s.trim().parse()?;
    let p = Percent::try_from(n)?;
    Ok(p)
}

/// Use `TryInto` (available because we implemented `TryFrom`) to convert a batch, stopping at the
/// first error. `collect` into `Result<Vec<_>, _>` short-circuits.
pub fn all_percents(values: &[i32]) -> Result<Vec<Percent>, PercentError> {
    values.iter().map(|&v| v.try_into()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn from_and_into_between_units() {
        assert_eq!(Fahrenheit::from(Celsius(100.0)), Fahrenheit(212.0));
        let c: Celsius = Fahrenheit(32.0).into();
        assert!(close(c.0, 0.0));
        let back: Celsius = Fahrenheit::from(Celsius(37.0)).into();
        assert!(close(back.0, 37.0));
    }

    #[test]
    fn impl_into_param_accepts_both_units() {
        assert!(boils(Celsius(100.0)));
        assert!(!boils(Celsius(99.9)));
        assert!(boils(Fahrenheit(213.0)));
        assert!(!boils(Fahrenheit(200.0)));
    }

    #[test]
    fn try_from_i32() {
        assert_eq!(Percent::try_from(0).map(Percent::get), Ok(0));
        assert_eq!(Percent::try_from(100).map(Percent::get), Ok(100));
        assert_eq!(Percent::try_from(101), Err(PercentError::OutOfRange(101)));
        assert_eq!(Percent::try_from(-1), Err(PercentError::OutOfRange(-1)));
        assert_eq!(Percent::try_from(256), Err(PercentError::OutOfRange(256)));
        let p: Result<Percent, _> = 42.try_into();
        assert_eq!(p.map(Percent::get), Ok(42));
    }

    #[test]
    fn try_from_f64() {
        assert_eq!(Percent::try_from(49.6).map(Percent::get), Ok(50));
        assert_eq!(Percent::try_from(-0.4).map(Percent::get), Ok(0));
        assert_eq!(Percent::try_from(100.6), Err(PercentError::OutOfRange(101)));
        assert_eq!(Percent::try_from(f64::NAN), Err(PercentError::NotFinite));
        assert_eq!(Percent::try_from(f64::INFINITY), Err(PercentError::NotFinite));
    }

    #[test]
    fn percent_into_f64() {
        let p = Percent::try_from(25).unwrap();
        let f: f64 = p.into();
        assert!(close(f, 0.25));
    }

    #[test]
    fn question_mark_converts_errors() {
        assert_eq!(parse_percent(" 42 ").map(Percent::get), Ok(42));
        assert!(matches!(parse_percent("abc"), Err(AppError::Parse(_))));
        assert_eq!(parse_percent("150"), Err(AppError::Range(PercentError::OutOfRange(150))));
    }

    #[test]
    fn collect_short_circuits() {
        let ok = all_percents(&[1, 2, 3]).unwrap();
        assert_eq!(ok.iter().map(|p| p.get()).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(all_percents(&[1, 200, -5]), Err(PercentError::OutOfRange(200)));
        assert_eq!(all_percents(&[]), Ok(vec![]));
    }

    #[test]
    fn error_display() {
        assert_eq!(PercentError::OutOfRange(-3).to_string(), "-3 is not in 0..=100");
        assert_eq!(PercentError::NotFinite.to_string(), "value is not a finite number");
    }
}
