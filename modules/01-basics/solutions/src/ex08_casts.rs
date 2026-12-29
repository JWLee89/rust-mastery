//! # Exercise 08 — `as` vs `From`/`TryFrom` (★★)
//!
//! **Goal:** stop writing `as` for numeric conversions by reflex. `as` never fails — it silently
//! truncates, wraps, or saturates. `From` is for conversions that cannot lose information;
//! `TryFrom` is for conversions that might, and makes you handle the failure.
//!
//! **Concepts:** `u64::from(u32)`, `u8::try_from(i32)`, `usize::try_from`, `.ok()`, `clamp`,
//! float→int `as` saturation and NaN→0, `f64::round`.
//!
//! **Hints (progressive):**
//! 1. `T::try_from(x)` returns `Result<T, TryFromIntError>`; `.ok()` turns it into `Option<T>`.
//! 2. To saturate an i32 into a u8 without `as`: clamp to `0..=255` first, then `try_from`
//!    can't fail — or match on the `try_from` result.
//! 3. For floats: handle NaN explicitly, round, clamp, *then* cast — and document why the
//!    cast is safe.
//!
//! **Run:** `cargo test -p m01-exercises ex08`

/// Widen losslessly. Must not use `as`.
pub fn widen(x: u32) -> u64 {
    // `From` is implemented only for lossless conversions, so this line can never become a
    // silent bug if someone later changes `x` to u64 — it just keeps compiling correctly, and
    // if someone changes the return type to u16 it stops compiling. `x as u64` would not.
    u64::from(x)
}

/// Convert an `i64` to an `i32`, `None` if out of range. Must not use `as`.
pub fn narrow(x: i64) -> Option<i32> {
    i32::try_from(x).ok()
}

/// Convert an `i32` to a `u8`, clamping to `0..=255`. Must not use `as`.
pub fn saturate_to_u8(x: i32) -> u8 {
    // After clamping, try_from cannot fail. `unwrap_or(u8::MAX)` documents a fallback without
    // a panic path; the optimizer removes the check entirely.
    u8::try_from(x.clamp(0, 255)).unwrap_or(u8::MAX)
}

/// Interpret an `i64` as an index into a collection of length `len`.
/// Negative or out-of-range values give `None`.
pub fn to_index(i: i64, len: usize) -> Option<usize> {
    // `i as usize` for i = -1 would give 18446744073709551615 on a 64-bit target — a classic
    // source of "index out of bounds" panics far away from the real bug.
    let idx = usize::try_from(i).ok()?;
    if idx < len { Some(idx) } else { None }
}

/// Convert a percentage in `[0.0, 1.0]` to a byte in `0..=255` (rounding to nearest).
/// Values outside the range clamp; NaN maps to 0.
pub fn unit_to_byte(x: f64) -> u8 {
    if x.is_nan() {
        return 0;
    }
    let scaled = (x.clamp(0.0, 1.0) * 255.0).round();
    // SAFETY-OF-CAST: scaled is an integer-valued float in 0.0..=255.0, so `as u8` is exact.
    // (Float→int `as` saturates and maps NaN to 0 since Rust 1.45, so it is never UB, but
    // relying on that silently would hide bugs; we make the range explicit instead.)
    scaled as u8
}

/// Percentage `part / whole * 100`, rounded down, as a `u8` clamped to 100.
/// `whole == 0` gives `None`. Inputs can be up to `u64::MAX` — avoid overflow.
pub fn percent(part: u64, whole: u64) -> Option<u8> {
    if whole == 0 {
        return None;
    }
    // part * 100 can overflow u64, so widen to u128 first (lossless `From`).
    let p = u128::from(part) * 100 / u128::from(whole);
    // `min(100)` keeps it in u8 range, so try_from never fails; unwrap_or keeps it panic-free.
    Some(u8::try_from(p.min(100)).unwrap_or(100))
}

/// Provided (not an exercise): returns what raw `as` casts do. Read the tests to see the
/// surprising values — `as` between integers keeps the low bits (two's complement).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn what_as_does(x: i32) -> (u8, u32, i8) {
    (x as u8, x as u32, x as i8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex08_widen() {
        assert_eq!(widen(0), 0);
        assert_eq!(widen(u32::MAX), 4_294_967_295);
    }

    #[test]
    fn ex08_narrow() {
        assert_eq!(narrow(0), Some(0));
        assert_eq!(narrow(-5), Some(-5));
        assert_eq!(narrow(i64::from(i32::MAX)), Some(i32::MAX));
        assert_eq!(narrow(i64::from(i32::MAX) + 1), None);
        assert_eq!(narrow(i64::from(i32::MIN)), Some(i32::MIN));
        assert_eq!(narrow(i64::MIN), None);
    }

    #[test]
    fn ex08_saturate_to_u8() {
        assert_eq!(saturate_to_u8(-1), 0);
        assert_eq!(saturate_to_u8(0), 0);
        assert_eq!(saturate_to_u8(200), 200);
        assert_eq!(saturate_to_u8(255), 255);
        assert_eq!(saturate_to_u8(300), 255);
        assert_eq!(saturate_to_u8(i32::MIN), 0);
    }

    #[test]
    fn ex08_to_index() {
        assert_eq!(to_index(0, 3), Some(0));
        assert_eq!(to_index(2, 3), Some(2));
        assert_eq!(to_index(3, 3), None);
        assert_eq!(to_index(-1, 3), None);
        assert_eq!(to_index(i64::MIN, usize::MAX), None);
        assert_eq!(to_index(0, 0), None);
    }

    #[test]
    fn ex08_unit_to_byte() {
        assert_eq!(unit_to_byte(0.0), 0);
        assert_eq!(unit_to_byte(1.0), 255);
        assert_eq!(unit_to_byte(0.5), 128); // 127.5 rounds half away from zero
        assert_eq!(unit_to_byte(-3.0), 0);
        assert_eq!(unit_to_byte(7.0), 255);
        assert_eq!(unit_to_byte(f64::NAN), 0);
        assert_eq!(unit_to_byte(f64::INFINITY), 255);
    }

    #[test]
    fn ex08_percent() {
        assert_eq!(percent(1, 0), None);
        assert_eq!(percent(0, 7), Some(0));
        assert_eq!(percent(1, 3), Some(33));
        assert_eq!(percent(2, 3), Some(66));
        assert_eq!(percent(5, 5), Some(100));
        assert_eq!(percent(10, 5), Some(100), "clamped");
        assert_eq!(
            percent(u64::MAX, u64::MAX),
            Some(100),
            "no overflow in part * 100"
        );
        assert_eq!(percent(u64::MAX / 2, u64::MAX), Some(49));
    }

    #[test]
    fn ex08_what_as_does() {
        assert_eq!(what_as_does(300), (44, 300, 44));
        assert_eq!(what_as_does(-1), (255, u32::MAX, -1));
        assert_eq!(what_as_does(200), (200, 200, -56));
        assert_eq!(what_as_does(-129), (127, 4_294_967_167, 127));
    }
}
