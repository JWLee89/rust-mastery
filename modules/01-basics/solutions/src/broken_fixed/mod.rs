//! Fixed versions of every file in `modules/01-basics/broken/`, compiled and tested so the
//! fixes are guaranteed to be correct. Try each broken file yourself before reading these.

/// b01 — E0384. The binding must be `mut` because we *mutate* it across loop iterations.
/// Shadowing (`let total = total + i;`) inside the loop body would create a new binding that
/// dies at the end of each iteration, so the outer `total` would stay 0.
pub mod b01_immutable {
    pub fn sum_to(n: u32) -> u32 {
        let mut total = 0;
        for i in 1..=n {
            total += i;
        }
        total
        // Idiomatic alternative once you know iterators (module 05): `(1..=n).sum()`.
    }
}

/// b02 — E0308. Both arms must be `u64`; the `if` is the value, so no temp binding is needed
/// (clippy::let_and_return flags `let pct = ...; pct`).
pub mod b02_if_branch_types {
    pub fn discount_percent(total_cents: u64) -> u64 {
        if total_cents >= 10_000 { 10 } else { 0 }
    }
}

/// b03 — E0308. The `;` turned the tail expression into a statement, so the block's value
/// became `()`, which doesn't match the declared `u32`.
pub mod b03_trailing_semicolon {
    pub fn area(width: u32, height: u32) -> u32 {
        width * height
    }
}

/// b04 — E0308/E0277. Widen the smaller operand with `From`, which only exists for lossless
/// conversions. `header_len as u64` also works but would silently keep compiling (and
/// truncating) if the types later changed.
pub mod b04_mixed_integers {
    pub fn total_bytes(header_len: u32, body_len: u64) -> u64 {
        u64::from(header_len) + body_len
    }
}

/// b05 — E0571. `while` may run zero times, so it has no value to produce; only `loop`
/// (which ends only via `break`) can `break` with a value. Also fixed: `p *= 2` would overflow
/// for n > 2^63, so we stop at the largest power of two.
pub mod b05_while_break_value {
    pub fn next_pow2(n: u64) -> u64 {
        let mut p: u64 = 1;
        loop {
            if p >= n {
                break p;
            }
            match p.checked_mul(2) {
                Some(next) => p = next,
                None => break p, // saturate at 2^63
            }
        }
        // std has this built in: `n.next_power_of_two()` (panics in debug on overflow) and
        // `n.checked_next_power_of_two()`.
    }
}

/// b06 — E0604. Use the checked conversion. `char::from_u32` returns `Option<char>`.
pub mod b06_char_cast {
    pub fn code_point_to_char(cp: u32) -> char {
        char::from_u32(cp).unwrap_or('?')
    }
}

/// b07 — E0015. Mark the function `const fn` so it can run at compile time. A `const fn` can
/// still be called at runtime with runtime arguments, so this costs nothing.
pub mod b07_const_needs_const_fn {
    const fn kib(n: usize) -> usize {
        n * 1024
    }

    pub const BUFFER_SIZE: usize = kib(64);
    pub static ZEROES: [u8; BUFFER_SIZE] = [0; BUFFER_SIZE];
}

/// b08 — E0004. Cover 101..=255 with a range pattern so the "invalid" case is explicit.
pub mod b08_non_exhaustive {
    pub fn grade(score: u8) -> char {
        match score {
            90..=100 => 'A',
            80..=89 => 'B',
            70..=79 => 'C',
            0..=69 => 'F',
            101..=u8::MAX => '?',
        }
    }
}

/// b09 — E0381. The compiler doesn't evaluate conditions, so after `if .. else if ..` without a
/// final `else` it must assume `label` may be unassigned. (Note `n % 2` is -1 for negative odd
/// numbers, so the original was also *logically* wrong.) An `if`/`else` expression is always
/// initialized on every path.
pub mod b09_maybe_uninit {
    pub fn parity_label(n: i64) -> &'static str {
        let label = if n % 2 == 0 { "even" } else { "odd" };
        label.trim() // (trim is a no-op here; it only avoids clippy::let_and_return in this demo)
    }
}

/// b10 — E0277. Do the signed arithmetic with checked ops, then convert to `usize` with
/// `try_from`, which rejects negative values instead of wrapping them to huge numbers.
/// `arr.get(i)` returns `None` when out of bounds — no manual length check needed.
pub mod b10_usize_index {
    pub fn get_relative(arr: [i32; 5], base: usize, offset: i64) -> Option<i32> {
        let base = i64::try_from(base).ok()?;
        let idx = usize::try_from(base.checked_add(offset)?).ok()?;
        arr.get(idx).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_b01() {
        assert_eq!(b01_immutable::sum_to(0), 0);
        assert_eq!(b01_immutable::sum_to(10), 55);
    }

    #[test]
    fn fixed_b02() {
        assert_eq!(b02_if_branch_types::discount_percent(9_999), 0);
        assert_eq!(b02_if_branch_types::discount_percent(10_000), 10);
    }

    #[test]
    fn fixed_b03() {
        assert_eq!(b03_trailing_semicolon::area(3, 4), 12);
    }

    #[test]
    fn fixed_b04() {
        assert_eq!(b04_mixed_integers::total_bytes(u32::MAX, 1), 4_294_967_296);
    }

    #[test]
    fn fixed_b05() {
        use b05_while_break_value::next_pow2;
        assert_eq!(next_pow2(0), 1);
        assert_eq!(next_pow2(1), 1);
        assert_eq!(next_pow2(5), 8);
        assert_eq!(next_pow2(1024), 1024);
        assert_eq!(next_pow2(u64::MAX), 1 << 63);
    }

    #[test]
    fn fixed_b06() {
        assert_eq!(b06_char_cast::code_point_to_char(0x41), 'A');
        assert_eq!(b06_char_cast::code_point_to_char(0xD800), '?');
    }

    #[test]
    fn fixed_b07() {
        assert_eq!(b07_const_needs_const_fn::BUFFER_SIZE, 65_536);
        assert_eq!(b07_const_needs_const_fn::ZEROES.len(), 65_536);
    }

    #[test]
    fn fixed_b08() {
        use b08_non_exhaustive::grade;
        assert_eq!(grade(100), 'A');
        assert_eq!(grade(85), 'B');
        assert_eq!(grade(70), 'C');
        assert_eq!(grade(0), 'F');
        assert_eq!(grade(101), '?');
    }

    #[test]
    fn fixed_b09() {
        use b09_maybe_uninit::parity_label;
        assert_eq!(parity_label(4), "even");
        assert_eq!(parity_label(7), "odd");
        assert_eq!(parity_label(-7), "odd");
    }

    #[test]
    fn fixed_b10() {
        use b10_usize_index::get_relative;
        let a = [10, 20, 30, 40, 50];
        assert_eq!(get_relative(a, 2, -2), Some(10));
        assert_eq!(get_relative(a, 2, 2), Some(50));
        assert_eq!(get_relative(a, 2, -3), None);
        assert_eq!(get_relative(a, 2, 3), None);
        assert_eq!(get_relative(a, usize::MAX, 0), None);
        assert_eq!(get_relative(a, 0, i64::MAX), None);
    }
}
