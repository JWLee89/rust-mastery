//! # Exercise 03 — Digit arithmetic (★ warmup)
//!
//! **Goal:** fluency with `%` and `/` on unsigned integers, `while` loops, and choosing a
//! wide enough integer type for intermediate results.
//!
//! **Concepts:** integer division truncates, `% 10` extracts the last digit, `u64` vs `u32`,
//! overflow when reversing digits, early-return vs expression style.
//!
//! **Hints (progressive):**
//! 1. Loop `while n > 0 { let d = n % 10; n /= 10; ... }`. Treat `0` specially where needed.
//! 2. Reversing `4_000_000_009u32` does not fit in `u32` — use `checked_mul`/`checked_add`.
//! 3. The digital root has an O(1) formula: `1 + (n - 1) % 9` for `n > 0`.
//!
//! **Run:** `cargo test -p m01-exercises ex03`

/// Sum of decimal digits. `digit_sum(1234) == 10`, `digit_sum(0) == 0`.
pub fn digit_sum(mut n: u64) -> u64 {
    // Taking `n` by value with `mut` in the parameter list is idiomatic: the caller's value is
    // copied (u64 is Copy) and we are free to consume our copy.
    let mut sum = 0;
    while n > 0 {
        sum += n % 10;
        n /= 10;
    }
    sum
}

/// Number of decimal digits. `digit_count(0) == 1`, `digit_count(10) == 2`.
pub fn digit_count(n: u64) -> u32 {
    // `checked_ilog10` returns None for 0, which is exactly the special case we need.
    // ilog10 compiles to a handful of instructions — far cheaper than a division loop.
    match n.checked_ilog10() {
        Some(log) => log + 1,
        None => 1,
    }
    // Alternative: a `loop { n /= 10; count += 1; if n == 0 { break count; } }`.
}

/// Reverse the decimal digits; `None` if the result does not fit in `u32`.
/// `reverse_digits(1200) == Some(21)`, `reverse_digits(4_000_000_009) == None`.
pub fn reverse_digits(mut n: u32) -> Option<u32> {
    let mut rev: u32 = 0;
    while n > 0 {
        // `?` on Option: if checked_* returns None, return None from the function immediately.
        // (Option and `?` are covered fully in module 03; here it is the cleanest early-exit.)
        rev = rev.checked_mul(10)?.checked_add(n % 10)?;
        n /= 10;
    }
    Some(rev)
}

/// Is `n` a palindrome in base 10? Negative numbers are never palindromes.
pub fn is_palindrome(n: i64) -> bool {
    if n < 0 {
        return false; // early return reads best for a guard clause
    }
    // Compare against the reversed number computed in u128 so it can never overflow
    // (i64::MAX reversed has 19 digits, which does not fit in i64 but fits easily in u128).
    let original = n as u128; // non-negative i64 -> u128 is lossless
    let mut m = original;
    let mut rev: u128 = 0;
    while m > 0 {
        rev = rev * 10 + m % 10;
        m /= 10;
    }
    rev == original
}

/// Repeatedly sum digits until one digit remains. `digital_root(9875) == 2` (9+8+7+5=29 → 11 → 2).
pub fn digital_root(n: u64) -> u64 {
    // Math: n ≡ digit_sum(n) (mod 9), so the root is n mod 9 mapped onto 1..=9 (and 0 for 0).
    if n == 0 { 0 } else { 1 + (n - 1) % 9 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex03_digit_sum() {
        assert_eq!(digit_sum(0), 0);
        assert_eq!(digit_sum(7), 7);
        assert_eq!(digit_sum(1234), 10);
        assert_eq!(digit_sum(u64::MAX), 87);
    }

    #[test]
    fn ex03_digit_count() {
        assert_eq!(digit_count(0), 1);
        assert_eq!(digit_count(9), 1);
        assert_eq!(digit_count(10), 2);
        assert_eq!(digit_count(99_999), 5);
        assert_eq!(digit_count(100_000), 6);
        assert_eq!(digit_count(u64::MAX), 20);
    }

    #[test]
    fn ex03_reverse_digits() {
        assert_eq!(reverse_digits(0), Some(0));
        assert_eq!(reverse_digits(123), Some(321));
        assert_eq!(reverse_digits(1200), Some(21));
        assert_eq!(reverse_digits(1_000_000_002), Some(2_000_000_001));
        assert_eq!(
            reverse_digits(1_999_999_999),
            None,
            "9_999_999_991 > u32::MAX"
        );
        assert_eq!(reverse_digits(4_000_000_009), None);
        assert_eq!(reverse_digits(u32::MAX), None);
    }

    #[test]
    fn ex03_is_palindrome() {
        assert!(is_palindrome(0));
        assert!(is_palindrome(7));
        assert!(is_palindrome(121));
        assert!(is_palindrome(1_234_554_321));
        assert!(!is_palindrome(10));
        assert!(!is_palindrome(-121));
        assert!(!is_palindrome(i64::MAX));
    }

    #[test]
    fn ex03_digital_root() {
        assert_eq!(digital_root(0), 0);
        assert_eq!(digital_root(9), 9);
        assert_eq!(digital_root(10), 1);
        assert_eq!(digital_root(9875), 2);
        assert_eq!(digital_root(u64::MAX), 6);
    }
}
