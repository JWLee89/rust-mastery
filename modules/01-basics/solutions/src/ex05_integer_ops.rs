//! # Exercise 05 — The overflow toolbox: wrapping, checked, saturating, overflowing (★★)
//!
//! **Goal:** pick the right arithmetic family for each job. In debug builds plain `+` panics
//! on overflow; in release it silently wraps. Production code that can overflow should say
//! explicitly which behavior it wants.
//!
//! **Concepts:** `wrapping_*`, `checked_*`, `saturating_*`, `overflowing_*`, `abs` overflow at
//! `MIN`, `unsigned_abs`, `abs_diff`, carries.
//!
//! **Hints (progressive):**
//! 1. Hash functions *want* wrap-around: `wrapping_mul`.
//! 2. Health bars / volume knobs want clamping: `saturating_sub` / `saturating_add`.
//! 3. "Did it fit?" questions want `checked_*` which returns `Option`.
//! 4. Multi-word addition wants the carry bit: `overflowing_add` returns `(value, carried)`.
//!
//! **Run:** `cargo test -p m01-exercises ex05`

/// 32-bit FNV-1a hash of `bytes`.
/// offset basis = 0x811c9dc5, prime = 0x01000193; for each byte: `h ^= byte; h *= prime`
/// (the multiply must wrap modulo 2^32).
pub fn fnv1a_32(bytes: &[u8]) -> u32 {
    const OFFSET_BASIS: u32 = 0x811c_9dc5;
    const PRIME: u32 = 0x0100_0193;
    let mut h = OFFSET_BASIS;
    for &b in bytes {
        // `u32::from(b)` is a lossless widening — prefer it over `b as u32` (clippy::cast_lossless).
        h ^= u32::from(b);
        // Wrapping is the *specification* here, not an accident — say so in code.
        h = h.wrapping_mul(PRIME);
    }
    h
}

/// Apply `damage` to `hp`, never going below 0, then `heal`, never exceeding `max_hp`.
pub fn apply_damage_then_heal(hp: u16, damage: u16, heal: u16, max_hp: u16) -> u16 {
    // saturating_* clamps at the type's bounds; `.min(max_hp)` clamps at our own bound.
    hp.saturating_sub(damage).saturating_add(heal).min(max_hp)
}

/// Sum of all bytes as a `u8`, or `None` if the sum ever exceeds 255.
pub fn checked_byte_sum(bytes: &[u8]) -> Option<u8> {
    let mut sum: u8 = 0;
    for &b in bytes {
        sum = sum.checked_add(b)?;
    }
    Some(sum)
}

/// Add two 128-bit numbers represented as `[lo, hi]` 64-bit limbs (little-endian limb order).
/// Returns the sum limbs and whether the whole 128-bit addition overflowed.
pub fn add_u128_limbs(a: [u64; 2], b: [u64; 2]) -> ([u64; 2], bool) {
    // This is exactly how bignum libraries (and CPUs, via the carry flag) add multi-word values.
    let (lo, carry_lo) = a[0].overflowing_add(b[0]);
    let (hi, carry1) = a[1].overflowing_add(b[1]);
    // `u64::from(bool)` is 0 or 1. (`carry_lo as u64` also works and is never lossy, but
    // `From` documents "this cannot lose information" and is what clippy::cast_lossless wants.)
    let (hi, carry2) = hi.overflowing_add(u64::from(carry_lo));
    // Only one of carry1/carry2 can be true (the max of hi+hi+1 fits in 65 bits).
    ([lo, hi], carry1 || carry2)
}

/// Absolute value of an `i32` as an `i32`, or `None` when it is not representable (`i32::MIN`).
pub fn abs_checked(x: i32) -> Option<i32> {
    // `x.abs()` would panic in debug and return i32::MIN in release for x == i32::MIN!
    x.checked_abs()
}

/// Distance between two signed values as an unsigned number. Must not overflow for any inputs.
/// `distance(i32::MIN, i32::MAX) == u32::MAX`.
pub fn distance(a: i32, b: i32) -> u32 {
    // `(a - b).abs()` overflows for extreme inputs. abs_diff returns the unsigned type,
    // which always has room for the true distance.
    a.abs_diff(b)
}

/// Average of two u32 values rounded down, without overflow.
pub fn average(a: u32, b: u32) -> u32 {
    // `(a + b) / 2` overflows when a + b > u32::MAX. `midpoint` (stable since 1.85) is exact.
    a.midpoint(b)
    // Alternative classic trick: `(a & b) + ((a ^ b) >> 1)`.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex05_fnv1a_known_vectors() {
        assert_eq!(fnv1a_32(b""), 0x811c_9dc5);
        assert_eq!(fnv1a_32(b"a"), 0xe40c_292c);
        assert_eq!(fnv1a_32(b"foobar"), 0xbf9c_f968);
    }

    #[test]
    fn ex05_damage_and_heal() {
        assert_eq!(apply_damage_then_heal(100, 30, 10, 100), 80);
        assert_eq!(
            apply_damage_then_heal(10, 30, 5, 100),
            5,
            "hp clamps at 0 before healing"
        );
        assert_eq!(
            apply_damage_then_heal(90, 0, 50, 100),
            100,
            "heal clamps at max_hp"
        );
        assert_eq!(
            apply_damage_then_heal(u16::MAX, 0, u16::MAX, u16::MAX),
            u16::MAX
        );
    }

    #[test]
    fn ex05_checked_byte_sum() {
        assert_eq!(checked_byte_sum(&[]), Some(0));
        assert_eq!(checked_byte_sum(&[100, 100, 55]), Some(255));
        assert_eq!(checked_byte_sum(&[100, 100, 56]), None);
        assert_eq!(checked_byte_sum(&[255, 1, 0]), None);
    }

    #[test]
    fn ex05_add_u128_limbs_matches_u128() {
        let cases: [(u128, u128); 5] = [
            (0, 0),
            (u64::MAX as u128, 1),
            (u128::MAX, 1),
            (u128::MAX, u128::MAX),
            (
                0x1234_5678_9abc_def0_1111_2222_3333_4444,
                0xffff_0000_ffff_0000_eeee_dddd_cccc_bbbb,
            ),
        ];
        for (x, y) in cases {
            let split = |v: u128| [v as u64, (v >> 64) as u64];
            let (expected, overflow) = x.overflowing_add(y);
            assert_eq!(
                add_u128_limbs(split(x), split(y)),
                (split(expected), overflow),
                "{x} + {y}"
            );
        }
    }

    #[test]
    fn ex05_abs_checked() {
        assert_eq!(abs_checked(-5), Some(5));
        assert_eq!(abs_checked(5), Some(5));
        assert_eq!(abs_checked(0), Some(0));
        assert_eq!(abs_checked(i32::MAX), Some(i32::MAX));
        assert_eq!(abs_checked(i32::MIN + 1), Some(i32::MAX));
        assert_eq!(abs_checked(i32::MIN), None);
    }

    #[test]
    fn ex05_distance() {
        assert_eq!(distance(3, 10), 7);
        assert_eq!(distance(10, 3), 7);
        assert_eq!(distance(-5, 5), 10);
        assert_eq!(distance(i32::MIN, i32::MAX), u32::MAX);
        assert_eq!(distance(i32::MAX, i32::MIN), u32::MAX);
    }

    #[test]
    fn ex05_average_no_overflow() {
        assert_eq!(average(2, 4), 3);
        assert_eq!(average(3, 4), 3);
        assert_eq!(average(u32::MAX, u32::MAX), u32::MAX);
        assert_eq!(average(u32::MAX, u32::MAX - 1), u32::MAX - 1);
        assert_eq!(average(0, u32::MAX), u32::MAX / 2);
    }
}
