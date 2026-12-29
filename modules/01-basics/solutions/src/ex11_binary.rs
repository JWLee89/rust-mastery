//! # Exercise 11 — Binary by hand: bits, shifts, masks (★★)
//!
//! **Goal:** convert to and from binary without `format!("{:b}")`/`from_str_radix`, and implement
//! the classic bit tricks. Then compare with the std one-liners (which compile to single CPU
//! instructions such as `popcnt`/`cnt`, `clz`, `rbit`).
//!
//! **Concepts:** `>>`, `<<`, `&`, `|`, `^`, `!` (bitwise NOT on integers), `n & (n - 1)`,
//! `checked_shl` vs `checked_mul`, building a `String` with `push`, iterating `bytes()`.
//!
//! **Hints (progressive):**
//! 1. To print binary, find the highest set bit (or loop 32 times and skip leading zeros).
//! 2. Parsing: `value = value * 2 + bit`. Detect overflow with `checked_mul(2)` — note that
//!    `checked_shl(1)` does NOT detect lost bits; it only fails if the shift amount ≥ 32!
//! 3. Kernighan: `n &= n - 1` clears the lowest set bit.
//!
//! **Run:** `cargo test -p m01-exercises ex11`

/// Binary representation without leading zeros. `to_binary(0) == "0"`, `to_binary(10) == "1010"`.
pub fn to_binary(n: u32) -> String {
    if n == 0 {
        return "0".to_string();
    }
    // Number of significant bits = 32 - leading zeros. Pre-size the String: one allocation.
    let width = u32::BITS - n.leading_zeros();
    let mut s = String::with_capacity(width as usize);
    for i in (0..width).rev() {
        // Test bit i: shift it down to position 0 and mask.
        s.push(if (n >> i) & 1 == 1 { '1' } else { '0' });
    }
    s
    // In production: `format!("{n:b}")`.
}

/// Parse a binary string (only '0' and '1', at least one digit). `None` for invalid input or
/// if the value does not fit in a `u32`. Leading zeros are allowed.
pub fn from_binary(s: &str) -> Option<u32> {
    if s.is_empty() {
        return None;
    }
    let mut value: u32 = 0;
    for b in s.bytes() {
        let bit = match b {
            b'0' => 0,
            b'1' => 1,
            _ => return None,
        };
        value = value.checked_mul(2)?.checked_add(bit)?;
    }
    Some(value)
    // In production: `u32::from_str_radix(s, 2).ok()` — but note it also accepts a leading '+'.
}

/// Count set bits with Kernighan's trick (don't call `count_ones`).
pub fn popcount(mut n: u64) -> u32 {
    let mut count = 0;
    while n != 0 {
        n &= n - 1; // clears the lowest set bit: loop runs once per set bit, not 64 times
        count += 1;
    }
    count
}

/// Is `n` a power of two? (0 is not.) Use a bit trick, not a loop or `is_power_of_two`.
pub fn is_power_of_two(n: u64) -> bool {
    // A power of two has exactly one set bit, so clearing the lowest set bit leaves 0.
    n != 0 && n & (n - 1) == 0
}

/// Set, clear and toggle bit `i` (0 = least significant) — return all three results.
/// `i` is always < 8 in tests.
pub fn bit_ops(byte: u8, i: u32) -> (u8, u8, u8) {
    let mask = 1u8 << i;
    // `!mask` is bitwise NOT on integers (there is no `~` operator in Rust).
    (byte | mask, byte & !mask, byte ^ mask)
}

/// Gray code of `n` and its inverse. Gray codes change by exactly one bit between consecutive
/// values. `gray(n) = n ^ (n >> 1)`.
pub fn gray(n: u32) -> u32 {
    n ^ (n >> 1)
}

/// Inverse of `gray`: XOR of all right-shifts of `g`.
pub fn gray_inverse(g: u32) -> u32 {
    let mut n = g;
    let mut shift = g >> 1;
    while shift != 0 {
        n ^= shift;
        shift >>= 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex11_to_binary() {
        assert_eq!(to_binary(0), "0");
        assert_eq!(to_binary(1), "1");
        assert_eq!(to_binary(10), "1010");
        assert_eq!(to_binary(255), "11111111");
        assert_eq!(to_binary(u32::MAX), "1".repeat(32));
        for n in [3u32, 64, 1000, 123_456_789, 1 << 31] {
            assert_eq!(to_binary(n), format!("{n:b}"));
        }
    }

    #[test]
    fn ex11_from_binary_valid() {
        assert_eq!(from_binary("0"), Some(0));
        assert_eq!(from_binary("1010"), Some(10));
        assert_eq!(from_binary("0000000011"), Some(3));
        assert_eq!(from_binary(&"1".repeat(32)), Some(u32::MAX));
    }

    #[test]
    fn ex11_from_binary_invalid() {
        assert_eq!(from_binary(""), None);
        assert_eq!(from_binary("102"), None);
        assert_eq!(from_binary("+101"), None);
        assert_eq!(from_binary(" 1"), None);
        assert_eq!(
            from_binary(&format!("1{}", "0".repeat(32))),
            None,
            "2^32 overflows"
        );
    }

    #[test]
    fn ex11_roundtrip() {
        for n in [0u32, 1, 2, 7, 8, 1023, 65_535, 0xDEAD_BEEF] {
            assert_eq!(from_binary(&to_binary(n)), Some(n));
        }
    }

    #[test]
    fn ex11_popcount() {
        assert_eq!(popcount(0), 0);
        assert_eq!(popcount(1), 1);
        assert_eq!(popcount(0b1011_0110), 5);
        assert_eq!(popcount(u64::MAX), 64);
        assert_eq!(popcount(0x8000_0000_0000_0001), 2);
    }

    #[test]
    fn ex11_is_power_of_two() {
        assert!(!is_power_of_two(0));
        assert!(is_power_of_two(1));
        assert!(is_power_of_two(1024));
        assert!(!is_power_of_two(1023));
        assert!(is_power_of_two(1 << 63));
        assert!(!is_power_of_two(u64::MAX));
    }

    #[test]
    fn ex11_bit_ops() {
        assert_eq!(
            bit_ops(0b0000_0000, 3),
            (0b0000_1000, 0b0000_0000, 0b0000_1000)
        );
        assert_eq!(
            bit_ops(0b1111_1111, 0),
            (0b1111_1111, 0b1111_1110, 0b1111_1110)
        );
        assert_eq!(
            bit_ops(0b1010_1010, 7),
            (0b1010_1010, 0b0010_1010, 0b0010_1010)
        );
    }

    #[test]
    fn ex11_gray_codes() {
        assert_eq!(gray(0), 0);
        assert_eq!(gray(1), 1);
        assert_eq!(gray(2), 3);
        assert_eq!(gray(3), 2);
        for n in 0..1000u32 {
            assert_eq!(
                (gray(n) ^ gray(n + 1)).count_ones(),
                1,
                "adjacent codes differ by 1 bit"
            );
            assert_eq!(gray_inverse(gray(n)), n);
        }
        assert_eq!(gray_inverse(gray(u32::MAX)), u32::MAX);
    }
}
