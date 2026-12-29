//! # Exercise 06 — Floating point without tears (★★)
//!
//! **Goal:** handle IEEE 754 doubles correctly: never compare with `==` after arithmetic,
//! account for NaN, and sort floats with `total_cmp`.
//!
//! **Concepts:** `f64::EPSILON`, relative vs absolute tolerance, `is_nan`, `PartialOrd` vs `Ord`,
//! `f64::total_cmp`, `sort_by`, `f64::max` ignoring NaN, `to_bits`.
//!
//! **Hints (progressive):**
//! 1. `approx_eq`: `(a - b).abs() <= abs_tol.max(rel_tol * a.abs().max(b.abs()))`.
//! 2. `[f64]::sort()` does not exist (f64 is not `Ord`). Use `v.sort_by(|a, b| a.total_cmp(b))`
//!    or `v.sort_by(f64::total_cmp)`.
//! 3. IEEE 754 double: 1 sign bit, 11 exponent bits (bias 1023), 52 fraction bits.
//!    Use `x.to_bits()` and shifts/masks to pull them apart.
//!
//! **Run:** `cargo test -p m01-exercises ex06`

/// Are `a` and `b` equal within a combined absolute/relative tolerance?
/// NaN is never approximately equal to anything. Infinities equal only themselves.
pub fn approx_eq(a: f64, b: f64, abs_tol: f64, rel_tol: f64) -> bool {
    if a == b {
        // Handles exact equality, including inf == inf and 0.0 == -0.0, cheaply.
        return true;
    }
    if !a.is_finite() || !b.is_finite() {
        // NaN, or an infinity vs. something different: (inf - inf) would be NaN anyway.
        return false;
    }
    let diff = (a - b).abs();
    // Absolute tolerance matters near zero, relative tolerance for large magnitudes.
    diff <= abs_tol.max(rel_tol * a.abs().max(b.abs()))
}

/// Largest non-NaN value, or `None` if there is none.
pub fn max_ignoring_nan(values: &[f64]) -> Option<f64> {
    let mut best: Option<f64> = None;
    for &v in values {
        if v.is_nan() {
            continue;
        }
        best = Some(match best {
            Some(b) => b.max(v),
            None => v,
        });
    }
    best
    // Note: `f64::max` already returns the non-NaN operand if exactly one is NaN, so
    // `values.iter().copied().fold(f64::NAN, f64::max)` is a neat one-liner — but it returns
    // NaN (not None) for an all-NaN input.
}

/// Sort in place in IEEE 754 *total order*:
/// -NaN < -inf < negative numbers < -0.0 < +0.0 < positive numbers < +inf < +NaN.
pub fn sort_total(values: &mut [f64]) {
    // `sort_unstable_by` is fine (and slightly faster, no allocation) since equal floats
    // under total_cmp have identical bits, so stability is unobservable.
    values.sort_unstable_by(f64::total_cmp);
}

/// Decompose a double into (sign bit, unbiased exponent, 52-bit fraction).
/// For normal numbers the unbiased exponent is `raw_exponent - 1023`.
/// Example: `1.0 -> (0, 0, 0)`, `-2.0 -> (1, 1, 0)`, `0.75 -> (0, -1, 1 << 51)`.
/// (Only tested on normal numbers.)
pub fn decompose(x: f64) -> (u8, i32, u64) {
    let bits = x.to_bits();
    let sign = (bits >> 63) as u8; // a single bit: truncation to u8 is intentional and safe
    let raw_exp = ((bits >> 52) & 0x7ff) as i32; // 11 bits always fit in i32
    let fraction = bits & ((1u64 << 52) - 1);
    (sign, raw_exp - 1023, fraction)
}

/// Mean of the values, or `None` for an empty input.
pub fn mean(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sum = 0.0;
    for &v in values {
        sum += v;
    }
    // `usize as f64` is lossy only above 2^53 elements — not a practical concern here.
    Some(sum / values.len() as f64)
    // Perf/precision note: for long inputs, naive summation accumulates rounding error;
    // Kahan (compensated) summation or pairwise summation is more accurate.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex06_approx_eq_classic() {
        assert_ne!(0.1 + 0.2, 0.3, "the reason this exercise exists");
        assert!(approx_eq(0.1 + 0.2, 0.3, 1e-12, 1e-9));
        assert!(
            approx_eq(1e20, 1e20 + 1e5, 0.0, 1e-9),
            "relative tolerance for big numbers"
        );
        assert!(!approx_eq(1e-20, 2e-20, 0.0, 1e-9));
        assert!(
            approx_eq(1e-20, 2e-20, 1e-12, 0.0),
            "absolute tolerance near zero"
        );
        assert!(approx_eq(0.0, -0.0, 0.0, 0.0));
    }

    #[test]
    fn ex06_approx_eq_specials() {
        assert!(!approx_eq(f64::NAN, f64::NAN, 1.0, 1.0));
        assert!(approx_eq(f64::INFINITY, f64::INFINITY, 0.0, 0.0));
        assert!(!approx_eq(f64::INFINITY, f64::NEG_INFINITY, 1.0, 1.0));
        assert!(!approx_eq(f64::INFINITY, 1e308, 1.0, 1.0));
    }

    #[test]
    fn ex06_max_ignoring_nan() {
        assert_eq!(max_ignoring_nan(&[]), None);
        assert_eq!(max_ignoring_nan(&[f64::NAN, f64::NAN]), None);
        assert_eq!(max_ignoring_nan(&[1.0, f64::NAN, 3.0, 2.0]), Some(3.0));
        assert_eq!(max_ignoring_nan(&[f64::NAN, -5.0]), Some(-5.0));
        assert_eq!(
            max_ignoring_nan(&[f64::NEG_INFINITY]),
            Some(f64::NEG_INFINITY)
        );
    }

    #[test]
    fn ex06_sort_total_order() {
        let mut v = [
            3.0,
            -0.0,
            f64::NAN,
            0.0,
            f64::NEG_INFINITY,
            -1.5,
            f64::INFINITY,
        ];
        sort_total(&mut v);
        assert_eq!(v[0], f64::NEG_INFINITY);
        assert_eq!(v[1], -1.5);
        assert!(
            v[2] == 0.0 && v[2].is_sign_negative(),
            "-0.0 sorts before +0.0"
        );
        assert!(v[3] == 0.0 && v[3].is_sign_positive());
        assert_eq!(v[4], 3.0);
        assert_eq!(v[5], f64::INFINITY);
        assert!(v[6].is_nan(), "positive NaN sorts last");
    }

    #[test]
    fn ex06_decompose() {
        assert_eq!(decompose(1.0), (0, 0, 0));
        assert_eq!(decompose(-2.0), (1, 1, 0));
        assert_eq!(decompose(0.75), (0, -1, 1 << 51));
        assert_eq!(decompose(1.5), (0, 0, 1 << 51));
        assert_eq!(decompose(1024.0), (0, 10, 0));
        assert_eq!(decompose(f64::MAX), (0, 1023, (1 << 52) - 1));
    }

    #[test]
    fn ex06_mean() {
        assert_eq!(mean(&[]), None);
        assert_eq!(mean(&[2.0]), Some(2.0));
        assert_eq!(mean(&[1.0, 2.0, 3.0, 4.0]), Some(2.5));
        assert!(
            mean(&[1.0, f64::NAN]).unwrap().is_nan(),
            "NaN is contagious"
        );
    }
}
