//! # Exercise 04 — GCD, LCM and friends (★ warmup)
//!
//! **Goal:** implement Euclid's algorithm iteratively and recursively, then build on it while
//! guarding against overflow.
//!
//! **Concepts:** `while` loops, tuple assignment `(a, b) = (b, a % b)` (destructuring
//! assignment), recursion, `checked_mul`, iterating arrays with `for x in arr`.
//!
//! **Hints (progressive):**
//! 1. gcd(a, 0) = a; gcd(a, b) = gcd(b, a mod b).
//! 2. lcm(a, b) = a / gcd(a, b) * b — divide *first* so the intermediate stays small, and
//!    still use `checked_mul` for the final multiply.
//! 3. gcd of many numbers: fold left starting from 0 (gcd(0, x) = x).
//!
//! **Run:** `cargo test -p m01-exercises ex04`

/// Iterative Euclid. `gcd(0, 0) == 0` by convention.
pub fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        // Destructuring assignment (stable since 1.59): no temporary variable needed.
        (a, b) = (b, a % b);
    }
    a
}

/// Recursive Euclid — same results as `gcd`.
pub fn gcd_recursive(a: u64, b: u64) -> u64 {
    // The `if` is the function's tail expression; each branch is a value.
    // Rust does NOT guarantee tail-call elimination, but Euclid recurses only O(log n) deep,
    // so stack depth is not a concern here.
    if b == 0 { a } else { gcd_recursive(b, a % b) }
}

/// Least common multiple, `None` on overflow. `lcm(0, x) == Some(0)`.
pub fn lcm(a: u64, b: u64) -> Option<u64> {
    if a == 0 || b == 0 {
        return Some(0);
    }
    // a / gcd is exact (gcd divides a), and dividing first keeps the product as small as
    // possible — the multiply can still overflow, so it is checked.
    (a / gcd(a, b)).checked_mul(b)
}

/// GCD of all numbers in the array (0 for an empty array).
pub fn gcd_all<const N: usize>(nums: [u64; N]) -> u64 {
    // `<const N: usize>` makes this work for arrays of any length (const generics are previewed
    // here and covered in modules 06 and 12). Arrays implement IntoIterator by value.
    let mut acc = 0;
    for x in nums {
        acc = gcd(acc, x);
    }
    acc
    // Alternative: `nums.into_iter().fold(0, gcd)` — iterators arrive in module 05.
}

/// Are `a` and `b` coprime (gcd == 1)?
pub fn coprime(a: u64, b: u64) -> bool {
    gcd(a, b) == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex04_gcd_basic() {
        assert_eq!(gcd(0, 0), 0);
        assert_eq!(gcd(0, 5), 5);
        assert_eq!(gcd(5, 0), 5);
        assert_eq!(gcd(12, 18), 6);
        assert_eq!(gcd(18, 12), 6);
        assert_eq!(gcd(17, 13), 1);
        assert_eq!(gcd(u64::MAX, u64::MAX), u64::MAX);
        // Consecutive Fibonacci numbers are the worst case for Euclid.
        assert_eq!(
            gcd(12_200_160_415_121_876_738, 7_540_113_804_746_346_429),
            1
        );
    }

    #[test]
    fn ex04_gcd_recursive_matches_iterative() {
        for a in 0..60 {
            for b in 0..60 {
                assert_eq!(gcd_recursive(a, b), gcd(a, b), "a={a} b={b}");
            }
        }
    }

    #[test]
    fn ex04_lcm() {
        assert_eq!(lcm(0, 7), Some(0));
        assert_eq!(lcm(4, 6), Some(12));
        assert_eq!(lcm(21, 6), Some(42));
        assert_eq!(lcm(u64::MAX, 1), Some(u64::MAX));
        assert_eq!(lcm(u64::MAX, 2), None);
        assert_eq!(
            lcm(1 << 32, 1 << 32),
            Some(1 << 32),
            "must divide before multiplying"
        );
    }

    #[test]
    fn ex04_gcd_all() {
        assert_eq!(gcd_all([]), 0);
        assert_eq!(gcd_all([42]), 42);
        assert_eq!(gcd_all([12, 18, 24]), 6);
        assert_eq!(gcd_all([7, 11, 13, 17]), 1);
    }

    #[test]
    fn ex04_coprime() {
        assert!(coprime(8, 15));
        assert!(!coprime(8, 12));
        assert!(coprime(1, 0));
        assert!(!coprime(0, 0));
    }
}
