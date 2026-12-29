//! # Exercise 12 — Arbitrary base conversion (★★★)
//!
//! **Goal:** convert integers to and from any base in `2..=36`, including signed values and the
//! nasty `i64::MIN` edge case, with every overflow handled.
//!
//! **Concepts:** `char::from_digit`/`to_digit`, `checked_mul`/`checked_add`, `unsigned_abs`,
//! building a string in reverse, `RangeInclusive::contains`, `u64` ↔ `i64` without `as`.
//!
//! **Hints (progressive):**
//! 1. Producing digits with `% base` yields them least-significant first. Collect into a
//!    small `[u8; 64]` buffer from the end, or push to a `String` and reverse.
//! 2. `-i64::MIN` overflows! `i64::MIN.unsigned_abs()` gives `9223372036854775808u64` safely.
//! 3. When parsing a negative number, the magnitude can be one larger than `i64::MAX`.
//!    Parse the magnitude into `u64`, then convert: `0u64 - mag` doesn't work, but
//!    `0i64.checked_sub_unsigned(mag)` does exactly the right thing.
//!
//! **Run:** `cargo test -p m01-exercises ex12`

/// Is `base` supported? (2..=36)
pub fn valid_base(base: u32) -> bool {
    todo!()
}

/// Render `n` in `base` using lowercase digits. `None` for an invalid base.
/// `to_base(255, 16) == Some("ff")`, `to_base(0, 2) == Some("0")`.
pub fn to_base(mut n: u64, base: u32) -> Option<String> {
    todo!()
}

/// Render a signed number. `to_base_signed(-255, 16) == Some("-ff")`.
pub fn to_base_signed(n: i64, base: u32) -> Option<String> {
    todo!()
}

/// Parse an unsigned number in `base` (case-insensitive digits, no sign, no whitespace,
/// at least one digit). `None` on invalid base, invalid digit, empty input or overflow.
pub fn from_base(s: &str, base: u32) -> Option<u64> {
    todo!()
}

/// Parse an optionally negative number (`-` prefix only; `+` is invalid) into an `i64`.
/// Must accept `i64::MIN` in every base.
pub fn from_base_signed(s: &str, base: u32) -> Option<i64> {
    todo!()
}

/// Convert a digit string from one base to another, e.g. `convert("ff", 16, 2) == Some("11111111")`.
pub fn convert(s: &str, from: u32, to: u32) -> Option<String> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex12_valid_base() {
        assert!(!valid_base(0));
        assert!(!valid_base(1));
        assert!(valid_base(2));
        assert!(valid_base(36));
        assert!(!valid_base(37));
    }

    #[test]
    fn ex12_to_base() {
        assert_eq!(to_base(0, 2).as_deref(), Some("0"));
        assert_eq!(to_base(255, 16).as_deref(), Some("ff"));
        assert_eq!(to_base(255, 2).as_deref(), Some("11111111"));
        assert_eq!(to_base(35, 36).as_deref(), Some("z"));
        assert_eq!(to_base(36, 36).as_deref(), Some("10"));
        assert_eq!(
            to_base(u64::MAX, 2).as_deref(),
            Some("1".repeat(64).as_str())
        );
        assert_eq!(to_base(u64::MAX, 36).as_deref(), Some("3w5e11264sgsf"));
        assert_eq!(to_base(10, 1), None);
        assert_eq!(to_base(10, 37), None);
    }

    #[test]
    fn ex12_to_base_signed() {
        assert_eq!(to_base_signed(-255, 16).as_deref(), Some("-ff"));
        assert_eq!(to_base_signed(0, 10).as_deref(), Some("0"));
        assert_eq!(
            to_base_signed(i64::MAX, 16).as_deref(),
            Some("7fffffffffffffff")
        );
        assert_eq!(
            to_base_signed(i64::MIN, 16).as_deref(),
            Some("-8000000000000000")
        );
        assert_eq!(
            to_base_signed(i64::MIN, 10).as_deref(),
            Some("-9223372036854775808")
        );
    }

    #[test]
    fn ex12_from_base() {
        assert_eq!(from_base("ff", 16), Some(255));
        assert_eq!(from_base("FF", 16), Some(255));
        assert_eq!(from_base("z", 36), Some(35));
        assert_eq!(from_base("3w5e11264sgsf", 36), Some(u64::MAX));
        assert_eq!(from_base("3w5e11264sgsg", 36), None, "u64::MAX + 1");
        assert_eq!(from_base("", 10), None);
        assert_eq!(from_base("12", 2), None);
        assert_eq!(from_base("-1", 10), None);
        assert_eq!(from_base("1", 37), None);
    }

    #[test]
    fn ex12_from_base_signed() {
        assert_eq!(from_base_signed("-ff", 16), Some(-255));
        assert_eq!(from_base_signed("7fffffffffffffff", 16), Some(i64::MAX));
        assert_eq!(from_base_signed("8000000000000000", 16), None);
        assert_eq!(from_base_signed("-8000000000000000", 16), Some(i64::MIN));
        assert_eq!(from_base_signed("-8000000000000001", 16), None);
        assert_eq!(from_base_signed("-", 10), None);
        assert_eq!(from_base_signed("+5", 10), None);
        assert_eq!(from_base_signed("-0", 10), Some(0));
    }

    #[test]
    fn ex12_roundtrip_all_bases() {
        let samples = [
            0i64,
            1,
            -1,
            42,
            -42,
            1_000_000_007,
            i64::MAX,
            i64::MIN,
            i64::MIN + 1,
        ];
        for base in 2..=36 {
            for &n in &samples {
                let s = to_base_signed(n, base).unwrap();
                assert_eq!(
                    from_base_signed(&s, base),
                    Some(n),
                    "n={n} base={base} s={s}"
                );
            }
        }
    }

    #[test]
    fn ex12_convert() {
        assert_eq!(convert("ff", 16, 2).as_deref(), Some("11111111"));
        assert_eq!(convert("777", 8, 10).as_deref(), Some("511"));
        assert_eq!(convert("zz", 36, 16).as_deref(), Some("50f"));
        assert_eq!(convert("xyz", 10, 2), None);
    }
}
