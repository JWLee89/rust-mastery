//! Solution: ex11 — Integer overflow: debug vs release.
//!
//! Facts:
//! - In the `dev` profile, `overflow-checks = true`: `a + b` that overflows panics
//!   with "attempt to add with overflow".
//! - In the `release` profile, overflow checks are OFF by default: the result
//!   wraps (two's complement). Overflow is never Undefined Behavior in Rust.
//! - If overflow is *expected*, say so explicitly with `wrapping_*`, `checked_*`,
//!   `saturating_*` or `overflowing_*` — then the behavior is identical in every profile.
//!
//! Alternative approaches: `checked_total` via `try_fold`:
//! `xs.iter().try_fold(0u8, |acc, &x| acc.checked_add(x))` — same thing, more compact.

/// Plain `+`. Panics on overflow in debug builds, wraps in release builds.
pub fn plain_add(a: u8, b: u8) -> u8 {
    a + b
}

/// Sum, or `None` if it overflows `u8` at any point.
pub fn checked_total(xs: &[u8]) -> Option<u8> {
    let mut total: u8 = 0;
    for &x in xs {
        // `?` on Option: return None early if checked_add returned None.
        total = total.checked_add(x)?;
    }
    Some(total)
}

/// Sum modulo 256 (what release builds do silently with plain `+`).
pub fn wrapping_total(xs: &[u8]) -> u8 {
    xs.iter().fold(0u8, |acc, &x| acc.wrapping_add(x))
}

/// Sum clamped at `u8::MAX`.
pub fn saturating_total(xs: &[u8]) -> u8 {
    xs.iter().fold(0u8, |acc, &x| acc.saturating_add(x))
}

/// Predict: the `opt-level` of Cargo's built-in `dev` and `release` profiles.
pub fn default_opt_levels() -> (u8, u8) {
    (0, 3)
}

/// Predict: are overflow checks on in the default `release` profile?
pub fn release_has_overflow_checks() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hint::black_box;

    #[test]
    fn plain_add_no_overflow() {
        assert_eq!(plain_add(200, 55), 255);
    }

    // This test only exists in debug builds (`cargo test`), not with `--release`.
    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "attempt to add with overflow")]
    fn plain_add_overflow_panics_in_debug() {
        // black_box hides the constants from the optimizer/lints so the
        // overflow genuinely happens at runtime.
        plain_add(black_box(250), black_box(10));
    }

    // Run `cargo test -p m00-exercises ex11 --release` to see this one run instead.
    #[test]
    #[cfg(not(debug_assertions))]
    fn plain_add_overflow_wraps_in_release() {
        assert_eq!(plain_add(black_box(250), black_box(10)), 4);
    }

    #[test]
    fn checked_total_cases() {
        assert_eq!(checked_total(&[100, 100, 55]), Some(255));
        assert_eq!(checked_total(&[100, 100, 56]), None);
        assert_eq!(checked_total(&[]), Some(0));
        assert_eq!(checked_total(&[255, 1, 0]), None);
    }

    #[test]
    fn wrapping_total_cases() {
        assert_eq!(wrapping_total(&[250, 10]), 4);
        assert_eq!(wrapping_total(&[255, 255]), 254);
        assert_eq!(wrapping_total(&[]), 0);
    }

    #[test]
    fn saturating_total_cases() {
        assert_eq!(saturating_total(&[250, 10]), 255);
        assert_eq!(saturating_total(&[1, 2, 3]), 6);
        assert_eq!(saturating_total(&[]), 0);
    }

    #[test]
    fn profile_facts() {
        assert_eq!(default_opt_levels(), (0, 3));
        assert!(!release_has_overflow_checks());
    }
}
