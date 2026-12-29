//! # Exercise 13 — Overflow-proof math (★★★)
//!
//! **Goal:** implement factorial, exponentiation by squaring, binomial coefficients and averages
//! so that they return `None` (or stay exact) instead of overflowing — the way you must write
//! arithmetic on untrusted input (sizes from a file header, lengths from the network, ...).
//!
//! **Concepts:** `checked_*` chains with `?`, exponentiation by squaring, widening to `u128`
//! for exact intermediates, `div_euclid`, rounding direction of signed division.
//!
//! **Hints (progressive):**
//! 1. `factorial`: fold with `checked_mul`. 20! is the largest that fits in u64.
//! 2. `pow`: while `exp > 0`: if the low bit is set multiply `acc` by `base`; square `base`;
//!    shift `exp`. Careful: squaring `base` on the *last* iteration can overflow even though
//!    the answer fits — only square when more bits remain.
//! 3. `binomial`: use `C(n, k) = C(n, k-1) * (n-k+1) / k` with `k = min(k, n-k)`; each
//!    intermediate is an exact integer. Do the multiply in u128 so it can't overflow before
//!    the divide.
//! 4. `floor_avg` of two i64: widen to i128, then use `div_euclid(2)` (rounds toward -∞),
//!    whereas `/` rounds toward zero.
//!
//! **Run:** `cargo test -p m01-exercises ex13`

/// `n!` or `None` if it overflows `u64`.
pub fn factorial(n: u32) -> Option<u64> {
    let mut acc: u64 = 1;
    for k in 2..=u64::from(n) {
        acc = acc.checked_mul(k)?;
    }
    Some(acc)
}

/// `base^exp` by squaring (O(log exp) multiplies), `None` on overflow. `pow(0, 0) == Some(1)`.
/// Don't call `checked_pow` (but do compare against it in your own experiments).
pub fn pow(mut base: u64, mut exp: u32) -> Option<u64> {
    let mut acc: u64 = 1;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = acc.checked_mul(base)?;
        }
        exp >>= 1;
        if exp > 0 {
            // Only square if we will use it — otherwise pow(2^32, 1) would fail spuriously.
            base = base.checked_mul(base)?;
        }
    }
    Some(acc)
}

/// Binomial coefficient C(n, k), `None` if the *result* doesn't fit in `u64`. `C(n, k) = 0` for k > n.
pub fn binomial(n: u64, k: u64) -> Option<u64> {
    if k > n {
        return Some(0);
    }
    let k = k.min(n - k); // symmetry: fewer iterations, smaller intermediates
    let mut acc: u128 = 1;
    for i in 1..=k {
        // acc = C(n, i-1); acc * (n - i + 1) is divisible by i. Since acc ≤ u64::MAX (checked
        // below) and (n-i+1) ≤ u64::MAX, the product is < 2^128: the multiply cannot overflow.
        acc = acc * u128::from(n - i + 1) / u128::from(i);
        if acc > u128::from(u64::MAX) {
            return None; // C(n, i) only grows with i up to k ≤ n/2, so the result won't fit
        }
    }
    u64::try_from(acc).ok()
}

/// Floor of the average of two i64s, exact for all inputs (e.g. `floor_avg(-3, 0) == -2`).
pub fn floor_avg(a: i64, b: i64) -> i64 {
    // i128 can hold any sum of two i64s. div_euclid by a positive divisor rounds toward -∞.
    let avg = (i128::from(a) + i128::from(b)).div_euclid(2);
    // The floor average of two i64s is always within i64 range, so this cannot fail.
    i64::try_from(avg).unwrap_or_else(|_| unreachable!("average of two i64 fits in i64"))
    // Alternative without widening: `(a >> 1) + (b >> 1) + (a & b & 1)` — arithmetic shift
    // floors for negatives. `i64::midpoint` exists too, but it rounds toward
    // zero (`(-3i64).midpoint(0) == -1`), not toward negative infinity — read the docs carefully for every rounding function.
}

/// Sum of the array, or `None` if any partial sum overflows `i32`.
/// Note: a partial-sum overflow that would "come back" (e.g. [MAX, 1, -1]) still counts as overflow.
pub fn checked_sum<const N: usize>(values: [i32; N]) -> Option<i32> {
    let mut sum: i32 = 0;
    for v in values {
        sum = sum.checked_add(v)?;
    }
    Some(sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex13_factorial() {
        assert_eq!(factorial(0), Some(1));
        assert_eq!(factorial(1), Some(1));
        assert_eq!(factorial(5), Some(120));
        assert_eq!(factorial(20), Some(2_432_902_008_176_640_000));
        assert_eq!(factorial(21), None);
        assert_eq!(
            factorial(u32::MAX),
            None,
            "must exit early, not loop 4 billion times"
        );
    }

    #[test]
    fn ex13_pow_matches_checked_pow() {
        for base in [0u64, 1, 2, 3, 10, 255, 65_536, 1 << 32, u64::MAX] {
            for exp in [0u32, 1, 2, 3, 7, 16, 31, 32, 63, 64, 65, 1000] {
                assert_eq!(pow(base, exp), base.checked_pow(exp), "{base}^{exp}");
            }
        }
    }

    #[test]
    fn ex13_pow_no_spurious_overflow() {
        assert_eq!(pow(1 << 32, 1), Some(1 << 32));
        assert_eq!(pow(3, 40), Some(12_157_665_459_056_928_801));
    }

    #[test]
    fn ex13_binomial_small() {
        assert_eq!(binomial(0, 0), Some(1));
        assert_eq!(binomial(5, 0), Some(1));
        assert_eq!(binomial(5, 2), Some(10));
        assert_eq!(binomial(5, 5), Some(1));
        assert_eq!(binomial(5, 6), Some(0));
        assert_eq!(binomial(52, 5), Some(2_598_960));
    }

    #[test]
    fn ex13_binomial_large() {
        assert_eq!(binomial(67, 33), Some(14_226_520_737_620_288_370));
        assert_eq!(binomial(68, 34), None);
        assert_eq!(binomial(u64::MAX, 1), Some(u64::MAX));
        assert_eq!(binomial(u64::MAX, u64::MAX - 1), Some(u64::MAX), "symmetry");
        assert_eq!(binomial(u64::MAX, 2), None);
    }

    #[test]
    fn ex13_floor_avg() {
        assert_eq!(floor_avg(2, 4), 3);
        assert_eq!(floor_avg(3, 4), 3);
        assert_eq!(floor_avg(-3, 0), -2, "floor, not truncation");
        assert_eq!(floor_avg(-4, 1), -2);
        assert_eq!(floor_avg(i64::MAX, i64::MAX), i64::MAX);
        assert_eq!(floor_avg(i64::MIN, i64::MIN), i64::MIN);
        assert_eq!(floor_avg(i64::MIN, i64::MAX), -1);
    }

    #[test]
    fn ex13_checked_sum() {
        assert_eq!(checked_sum([]), Some(0));
        assert_eq!(checked_sum([1, 2, 3]), Some(6));
        assert_eq!(checked_sum([i32::MAX, 1]), None);
        assert_eq!(checked_sum([i32::MAX, 1, -1]), None);
        assert_eq!(checked_sum([i32::MIN, -1]), None);
        assert_eq!(checked_sum([i32::MAX, i32::MIN]), Some(-1));
    }
}
