//! # ex01 — Panic or Result? (★ warmup)
//!
//! **Goal:** for each function, decide whether a failure is an *expected
//! outcome* (return `Option`/`Result`) or a *bug in the caller* (panic with a
//! clear message), then implement it.
//!
//! **Concepts:** recoverable vs unrecoverable errors, `Option` vs `Result`,
//! `str::get` for non-panicking slicing, `map_err`, documented preconditions.
//!
//! **Hints (progressive):**
//! 1. Empty input to `average` is perfectly normal data -> `None`.
//! 2. `&s[..n]` panics on a non-char-boundary; `s.get(..n)` returns `Option`.
//! 3. For `parse_port`, `str::parse::<u16>()` already rejects > 65535; wrap
//!    its error with `map_err(|e| format!(...))`. Port 0 is invalid too.
//! 4. `percent` documents a precondition; violating it is a bug -> `panic!`/`assert!`.
//!
//! **Run:** `cargo test -p m04-exercises ex01`

/// Arithmetic mean, or `None` for an empty slice.
///
/// Empty input is *data*, not a bug, so it is modelled in the return type.
pub fn average(xs: &[f64]) -> Option<f64> {
    // Why: dividing by zero would give NaN silently — the type system makes the
    // caller handle "no data" explicitly instead.
    if xs.is_empty() {
        return None;
    }
    Some(xs.iter().sum::<f64>() / xs.len() as f64)
}

/// Return the first `n` **bytes** of `s` if `n` falls on a char boundary and is
/// within bounds; otherwise `None`.
pub fn take_prefix(s: &str, n: usize) -> Option<&str> {
    // Why: `&s[..n]` would panic on out-of-range or mid-codepoint indices.
    // `str::get` is the non-panicking twin of indexing (same for slices).
    s.get(..n)
}

/// Parse a TCP port in `1..=65535`. Surrounding whitespace is allowed.
///
/// # Errors
/// Returns a human-readable message `"invalid port '<input>': <reason>"`, where
/// `<reason>` is the `ParseIntError` message, or `"port 0 is reserved"`.
pub fn parse_port(s: &str) -> Result<u16, String> {
    let trimmed = s.trim();
    // Why `map_err` + `?`: keep the original message (it's useful), add context
    // (which input failed). `String` errors are fine for a warmup; ex03+ build
    // proper error types that callers can match on.
    let port: u16 = trimmed
        .parse()
        .map_err(|e| format!("invalid port '{trimmed}': {e}"))?;
    if port == 0 {
        return Err(format!("invalid port '{trimmed}': port 0 is reserved"));
    }
    Ok(port)
}

/// Integer percentage `part * 100 / whole`, rounded down.
///
/// # Panics
/// Panics if `whole == 0` or `part > whole`: these are contract violations by
/// the caller (a bug), not runtime conditions to recover from.
/// The message is `"percent: part ({part}) > whole ({whole})"` or
/// `"percent: whole must be non-zero"`.
pub fn percent(part: u32, whole: u32) -> u32 {
    // Why `assert!` (not `debug_assert!`): violating this would silently give
    // nonsense results in release builds, and the check costs one compare.
    assert!(whole != 0, "percent: whole must be non-zero");
    assert!(part <= whole, "percent: part ({part}) > whole ({whole})");
    // Widen to u64 so `part * 100` can never overflow.
    (u64::from(part) * 100 / u64::from(whole)) as u32
}

/// Look up a required setting in an *already validated* list of pairs.
///
/// `settings` is produced by our own validated loader, which guarantees that
/// `"mode"` is present. If it is missing, that's a bug in *our* code, so we use
/// `expect` with a message explaining the broken invariant.
pub fn mode<'a>(settings: &[(&'a str, &'a str)]) -> &'a str {
    // Why `expect` over `unwrap`: the message states the *invariant* that was
    // violated ("loader guarantees ..."), which is what you need in a crash log.
    settings
        .iter()
        .find(|(k, _)| *k == "mode")
        .map(|(_, v)| *v)
        .expect("validated settings always contain 'mode' (loader invariant)")
}

// Alternative approaches:
// * `average` could return `Result<f64, EmptyInput>` if callers need to
//   distinguish *why* there is no value; `Option` is right when there's only
//   one reason.
// * `percent` could offer a `checked_percent(..) -> Option<u32>` twin, like
//   std's `checked_div`. Offering both (panicking + checked) is idiomatic.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn average_of_values() {
        assert_eq!(average(&[1.0, 2.0, 3.0, 4.0]), Some(2.5));
        assert_eq!(average(&[-5.0]), Some(-5.0));
    }

    #[test]
    fn average_of_empty_is_none() {
        assert_eq!(average(&[]), None);
    }

    #[test]
    fn take_prefix_ascii() {
        assert_eq!(take_prefix("hello", 0), Some(""));
        assert_eq!(take_prefix("hello", 3), Some("hel"));
        assert_eq!(take_prefix("hello", 5), Some("hello"));
    }

    #[test]
    fn take_prefix_out_of_bounds_is_none() {
        assert_eq!(take_prefix("hello", 6), None);
        assert_eq!(take_prefix("", 1), None);
    }

    #[test]
    fn take_prefix_respects_char_boundaries() {
        // 'é' is 2 bytes in UTF-8
        assert_eq!(take_prefix("héllo", 1), Some("h"));
        assert_eq!(take_prefix("héllo", 2), None);
        assert_eq!(take_prefix("héllo", 3), Some("hé"));
    }

    #[test]
    fn parse_port_valid() {
        assert_eq!(parse_port("8080"), Ok(8080));
        assert_eq!(parse_port("  443\n"), Ok(443));
        assert_eq!(parse_port("65535"), Ok(65535));
        assert_eq!(parse_port("1"), Ok(1));
    }

    #[test]
    fn parse_port_rejects_garbage_with_context() {
        assert_eq!(
            parse_port("http"),
            Err("invalid port 'http': invalid digit found in string".to_string())
        );
        assert_eq!(
            parse_port(""),
            Err("invalid port '': cannot parse integer from empty string".to_string())
        );
    }

    #[test]
    fn parse_port_rejects_out_of_range() {
        assert_eq!(
            parse_port("65536"),
            Err("invalid port '65536': number too large to fit in target type".to_string())
        );
        assert_eq!(
            parse_port("-1"),
            Err("invalid port '-1': invalid digit found in string".to_string())
        );
    }

    #[test]
    fn parse_port_rejects_zero() {
        assert_eq!(
            parse_port("0"),
            Err("invalid port '0': port 0 is reserved".to_string())
        );
    }

    #[test]
    fn percent_values() {
        assert_eq!(percent(1, 4), 25);
        assert_eq!(percent(1, 3), 33);
        assert_eq!(percent(0, 7), 0);
        assert_eq!(percent(7, 7), 100);
        assert_eq!(percent(u32::MAX, u32::MAX), 100);
    }

    #[test]
    #[should_panic(expected = "percent: part (5) > whole (3)")]
    fn percent_panics_when_part_exceeds_whole() {
        percent(5, 3);
    }

    #[test]
    #[should_panic(expected = "whole must be non-zero")]
    fn percent_panics_on_zero_whole() {
        percent(0, 0);
    }

    #[test]
    fn mode_found() {
        assert_eq!(mode(&[("a", "1"), ("mode", "fast")]), "fast");
    }

    #[test]
    #[should_panic(expected = "loader invariant")]
    fn mode_missing_is_a_bug() {
        mode(&[("a", "1")]);
    }
}
