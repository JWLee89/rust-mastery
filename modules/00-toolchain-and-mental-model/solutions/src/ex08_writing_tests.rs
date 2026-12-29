//! Solution: ex08 — Writing tests: every shape of `#[test]`.
//!
//! Alternative approaches: `is_leap_year` can be one boolean expression
//! (`y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)`); the `match` below trades
//! brevity for a layout that mirrors the rule as people say it.

/// Gregorian leap-year rule: divisible by 4, except centuries, except every 400 years.
pub fn is_leap_year(year: u32) -> bool {
    match (year % 4, year % 100, year % 400) {
        (_, _, 0) => true,
        (_, 0, _) => false,
        (0, _, _) => true,
        _ => false,
    }
}

/// Integer percentage `part * 100 / total`, rounded down.
///
/// # Panics
/// Panics with `"total must be non-zero"` when `total == 0`.
pub fn percent_of(part: u32, total: u32) -> u32 {
    // `assert!` with a message documents the precondition AND enforces it.
    // Without it, integer division by zero would still panic, but with the less
    // helpful "attempt to divide by zero".
    assert!(total != 0, "total must be non-zero");
    // Widen to u64 so `part * 100` cannot overflow for large `part`.
    (u64::from(part) * 100 / u64::from(total)) as u32
}

/// Parses a strictly positive integer, with a human-readable error.
pub fn parse_positive(s: &str) -> Result<u32, String> {
    // `map_err` converts the std error type into our String error;
    // `?` returns early on Err (module 04 goes deep on this).
    let n: u32 = s
        .trim()
        .parse()
        .map_err(|e| format!("not a number: {s:?} ({e})"))?;
    if n == 0 {
        return Err("must be positive".to_string());
    }
    Ok(n)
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
