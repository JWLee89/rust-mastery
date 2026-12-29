//! # ex11 — Integer overflow: debug vs release  (★★)
//!
//! **Goal:** see with your own eyes that the same code behaves differently under
//! the `dev` and `release` profiles, and learn the explicit-intent APIs that make
//! overflow behavior profile-independent.
//!
//! **Concepts:** Cargo profiles, `overflow-checks`, `cfg(debug_assertions)`,
//! `checked_add` / `wrapping_add` / `saturating_add`, `?` on `Option`, `fold`.
//!
//! **Hints:**
//! 1. `plain_add` is literally `a + b` — the point is observing it.
//! 2. `total = total.checked_add(x)?;` inside a loop.
//! 3. `xs.iter().fold(0u8, |acc, &x| acc.wrapping_add(x))`.
//! 4. Run both: `cargo test -p m00-exercises ex11` and
//!    `cargo test -p m00-exercises ex11 --release` — different tests run!
//!
//! **Run:** `cargo test -p m00-exercises ex11`

/// Returns `a + b` using the plain `+` operator (nothing else!).
pub fn plain_add(a: u8, b: u8) -> u8 {
    todo!()
}

/// Sum of `xs`, or `None` if the running total ever overflows `u8`.
pub fn checked_total(xs: &[u8]) -> Option<u8> {
    todo!()
}

/// Sum of `xs` modulo 256.
pub fn wrapping_total(xs: &[u8]) -> u8 {
    todo!()
}

/// Sum of `xs` clamped to `u8::MAX`.
pub fn saturating_total(xs: &[u8]) -> u8 {
    todo!()
}

/// Predict: `(dev_opt_level, release_opt_level)` of Cargo's default profiles.
pub fn default_opt_levels() -> (u8, u8) {
    todo!()
}

/// Predict: does the default `release` profile check for integer overflow?
pub fn release_has_overflow_checks() -> bool {
    todo!()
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
