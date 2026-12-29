//! # ex08 — Writing tests: every shape of `#[test]`  (★★)
//!
//! **Goal:** implement three small functions, then STUDY the test module below:
//! it demonstrates `assert!`, `assert_eq!`, custom failure messages,
//! `#[should_panic(expected = ...)]`, tests returning `Result`, and `#[ignore]`.
//! Afterwards, add at least three tests of your own in the `tests` module
//! (e.g. leap years 2400 and 1800, `percent_of(5, 10)`, `parse_positive("+3")`).
//!
//! **Concepts:** `#[cfg(test)]`, `#[test]`, `use super::*`, `assert!` with messages,
//! `should_panic`, `Result`-returning tests, `#[ignore]`, `-- --ignored`.
//!
//! **Hints:**
//! 1. Leap year: divisible by 4, except centuries, except multiples of 400.
//! 2. `assert!(cond, "message")` panics with your message if `cond` is false.
//! 3. `part * 100` can overflow a `u32` — widen with `u64::from(part)` first.
//! 4. `s.trim().parse::<u32>()` returns `Result<u32, ParseIntError>`;
//!    `.map_err(|e| format!(...))` converts the error to `String`, then `?`.
//!
//! **Run:** `cargo test -p m00-exercises ex08`
//! (and `cargo test -p m00-exercises ex08 -- --include-ignored` to run the ignored one too)

/// Gregorian leap-year rule.
pub fn is_leap_year(year: u32) -> bool {
    todo!()
}

/// Integer percentage `part * 100 / total`, rounded down. Must not overflow.
///
/// # Panics
/// Panics with a message containing `"total must be non-zero"` when `total == 0`.
pub fn percent_of(part: u32, total: u32) -> u32 {
    todo!()
}

/// Parses a strictly positive integer (surrounding whitespace allowed).
/// Errors: `"must be positive"` for 0; a message starting with `"not a number"`
/// for anything that isn't a `u32`.
pub fn parse_positive(s: &str) -> Result<u32, String> {
    todo!()
}

#[cfg(test)]
mod tests {
    // `use super::*` brings the parent module's items into scope.
    use super::*;

    #[test]
    fn ordinary_leap_years() {
        assert!(is_leap_year(2024));
        assert!(is_leap_year(1996));
    }

    #[test]
    fn ordinary_common_years() {
        assert!(!is_leap_year(2023));
        assert!(!is_leap_year(2025));
    }

    #[test]
    fn centuries_are_not_leap_unless_div_400() {
        // A custom message is printed when the assertion fails.
        assert!(
            !is_leap_year(1900),
            "1900 is a century not divisible by 400"
        );
        assert!(!is_leap_year(2100));
        assert!(is_leap_year(2000), "2000 is divisible by 400");
        assert!(is_leap_year(1600));
    }

    #[test]
    fn year_zero_is_leap() {
        assert!(is_leap_year(0));
    }

    #[test]
    fn percent_of_rounds_down() {
        assert_eq!(percent_of(1, 3), 33);
        assert_eq!(percent_of(2, 3), 66);
        assert_eq!(percent_of(3, 3), 100);
        assert_eq!(percent_of(0, 7), 0);
    }

    #[test]
    fn percent_of_large_values_do_not_overflow() {
        assert_eq!(percent_of(u32::MAX, u32::MAX), 100);
        assert_eq!(percent_of(u32::MAX / 2, u32::MAX), 49);
    }

    #[test]
    #[should_panic(expected = "total must be non-zero")]
    fn percent_of_zero_total_panics_with_message() {
        percent_of(1, 0);
    }

    // A test can return Result; `?` then fails the test on Err.
    #[test]
    fn parse_positive_ok() -> Result<(), String> {
        assert_eq!(parse_positive("42")?, 42);
        assert_eq!(parse_positive("  7 ")?, 7);
        Ok(())
    }

    #[test]
    fn parse_positive_rejects_zero() {
        assert_eq!(parse_positive("0"), Err("must be positive".to_string()));
    }

    #[test]
    fn parse_positive_rejects_garbage() {
        let err = parse_positive("abc").unwrap_err();
        assert!(err.starts_with("not a number"), "got: {err}");
        assert!(parse_positive("-5").is_err());
        assert!(parse_positive("").is_err());
    }

    #[test]
    #[ignore = "slow: run with `cargo test -p m00-exercises ex08 -- --ignored`"]
    fn leap_years_in_four_centuries_exhaustive() {
        let count = (0..400).filter(|&y| is_leap_year(y)).count();
        assert_eq!(count, 97);
    }
}
