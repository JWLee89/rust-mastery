//! # ex08 — Parse integers from bytes, without allocating
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** Real-world text inputs (logs, puzzle data, CSVs) are mostly numbers in ASCII. `str::parse` is fine, but the
//! typical pipeline around it (`lines()` → `split` → `trim` → `to_string` → `parse` → `collect`)
//! does UTF-8 work and often allocates per line. Write a byte-level integer parser with
//! `checked_*` overflow handling, then a zero-allocation iterator that pulls every (signed)
//! integer out of arbitrary text — a helper you will reuse constantly.
//!
//! **Concepts:** working on `&[u8]`, `b'0'..=b'9'`, `u8::is_ascii_digit`, `checked_mul` /
//! `checked_add`, accumulating negatives to reach `i64::MIN`, writing an `Iterator` that borrows
//! its input (`Ints<'a>`), zero heap allocation.
//!
//! **Hints (progressive):**
//! 1. `parse_u64`: empty → `None`. For each byte: not a digit → `None`; otherwise
//!    `acc = acc.checked_mul(10)?.checked_add(u64::from(b - b'0'))?`.
//! 2. `parse_i64`: strip an optional `+`/`-`. Accumulate **negatively** for `-` input
//!    (`acc * 10 - d`): `i64::MIN` has no positive counterpart, so `-9223372036854775808` would
//!    otherwise overflow before you could negate it.
//! 3. `Ints`: keep `bytes: &'a [u8]` and `pos: usize`. In `next`, skip forward to the next digit;
//!    the number is negative if the byte right before it is `-`. Then consume digits.
//! 4. `sum_lines`: `ints(input).sum()` is a valid answer, if lines contain one number each.
//!
//! **Run:** `cargo test -p m13-exercises ex08`
//! **Bench:** `cargo test --release -p m13-exercises ex08 -- --ignored --nocapture`

/// Provided: the "typical" allocating version: one `String` per line.
pub fn sum_lines_naive(input: &str) -> i64 {
    input
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .map(|l| l.parse::<i64>().unwrap())
        .sum()
}

/// Parse an unsigned decimal integer. Only ASCII digits are allowed (no sign, no spaces).
/// Returns `None` for empty input, any non-digit byte, or overflow.
pub fn parse_u64(s: &[u8]) -> Option<u64> {
    if s.is_empty() {
        return None;
    }
    let mut acc: u64 = 0;
    for &b in s {
        // `wrapping_sub` + one comparison checks "is a digit" and computes its value at once:
        // bytes below b'0' wrap around to large numbers and fail the `< 10` test.
        let d = b.wrapping_sub(b'0');
        if d >= 10 {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add(u64::from(d))?;
    }
    Some(acc)
}

/// Parse a signed decimal integer with an optional leading `+` or `-`.
/// Returns `None` for empty input, a lone sign, any other byte, or overflow.
pub fn parse_i64(s: &[u8]) -> Option<i64> {
    let (neg, digits) = match s {
        [b'-', rest @ ..] => (true, rest),
        [b'+', rest @ ..] => (false, rest),
        _ => (false, s),
    };
    if digits.is_empty() {
        return None;
    }
    let mut acc: i64 = 0;
    for &b in digits {
        let d = b.wrapping_sub(b'0');
        if d >= 10 {
            return None;
        }
        let d = i64::from(d);
        // Negative accumulation: the range of i64 is asymmetric (MIN = -MAX - 1).
        acc = if neg {
            acc.checked_mul(10)?.checked_sub(d)?
        } else {
            acc.checked_mul(10)?.checked_add(d)?
        };
    }
    Some(acc)
}

/// Iterator over every integer embedded in `bytes`. A `-` immediately before a digit makes the
/// number negative (so `"3-4"` yields `3, -4` and `"x=-12"` yields `-12`). Numbers are assumed to
/// fit in an `i64`. Never allocates.
#[derive(Debug, Clone)]
pub struct Ints<'a> {
    bytes: &'a [u8],
    pos: usize,
}

/// Convenience constructor: `ints(b"x=1, y=-2")` yields `1, -2`.
pub fn ints(bytes: &[u8]) -> Ints<'_> {
    Ints { bytes, pos: 0 }
}

impl Iterator for Ints<'_> {
    type Item = i64;

    fn next(&mut self) -> Option<i64> {
        let bytes = self.bytes;
        // Skip to the next digit. `position` on the remaining slice: no indexing, no checks.
        let start = self.pos + bytes[self.pos..].iter().position(u8::is_ascii_digit)?;
        let neg = start > 0 && bytes[start - 1] == b'-';
        let mut end = start;
        let mut acc: i64 = 0;
        // `get` + `while let` keeps the loop panic-free and bounds-check-light.
        while let Some(&b) = bytes.get(end) {
            if !b.is_ascii_digit() {
                break;
            }
            // Wrapping: the spec says numbers fit; we avoid a panic path in the hot loop.
            acc = acc.wrapping_mul(10).wrapping_add(i64::from(b - b'0'));
            end += 1;
        }
        self.pos = end;
        Some(if neg { acc.wrapping_neg() } else { acc })
    }
}

/// Same result as [`sum_lines_naive`] for inputs with one integer per line (blank lines and
/// surrounding whitespace allowed), working on raw bytes with zero allocations.
pub fn sum_lines(input: &[u8]) -> i64 {
    ints(input).sum()
}

// Alternative approaches:
// - SWAR ("SIMD within a register"): load 8 digit bytes as one u64 and combine them with three
//   multiply/shift steps. That is what the fastest parsers (e.g. in `atoi_simd`) do.
// - When the format is rigid (e.g. "Button A: X+94, Y+34"), parsing by fixed offsets beats a
//   general scanner. Measure before getting clever: often I/O or the algorithm dominates.
// - The `memchr` crate finds delimiters with SIMD; `bstr` gives `&[u8]` string utilities.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alloc_counter::count_allocs;

    #[test]
    fn parse_u64_basics() {
        assert_eq!(parse_u64(b"0"), Some(0));
        assert_eq!(parse_u64(b"42"), Some(42));
        assert_eq!(parse_u64(b"007"), Some(7));
        assert_eq!(parse_u64(b"18446744073709551615"), Some(u64::MAX));
    }

    #[test]
    fn parse_u64_rejects() {
        assert_eq!(parse_u64(b""), None);
        assert_eq!(parse_u64(b"18446744073709551616"), None, "overflow");
        assert_eq!(parse_u64(b"99999999999999999999999"), None, "overflow");
        assert_eq!(parse_u64(b"-1"), None);
        assert_eq!(parse_u64(b"+1"), None);
        assert_eq!(parse_u64(b"1 "), None);
        assert_eq!(parse_u64(b"1a"), None);
        assert_eq!(parse_u64(b"/"), None, "byte just below '0'");
        assert_eq!(parse_u64(b":"), None, "byte just above '9'");
    }

    #[test]
    fn parse_i64_basics() {
        assert_eq!(parse_i64(b"-17"), Some(-17));
        assert_eq!(parse_i64(b"+17"), Some(17));
        assert_eq!(parse_i64(b"17"), Some(17));
        assert_eq!(parse_i64(b"-0"), Some(0));
        assert_eq!(parse_i64(b"9223372036854775807"), Some(i64::MAX));
        assert_eq!(parse_i64(b"-9223372036854775808"), Some(i64::MIN));
    }

    #[test]
    fn parse_i64_rejects() {
        for bad in [&b""[..], b"-", b"+", b"--1", b"9223372036854775808", b"-9223372036854775809", b"1-"] {
            assert_eq!(parse_i64(bad), None, "{:?}", std::str::from_utf8(bad));
        }
    }

    #[test]
    fn parse_agrees_with_std_on_many_values() {
        let mut rng = crate::bench_util::Lcg(99);
        for _ in 0..10_000 {
            let v = rng.next_u64() as i64 >> (rng.below(60) as u32);
            let v = if rng.below(2) == 0 { v } else { -v };
            let s = v.to_string();
            assert_eq!(parse_i64(s.as_bytes()), s.parse().ok(), "{s}");
            let u = v.unsigned_abs().to_string();
            assert_eq!(parse_u64(u.as_bytes()), u.parse().ok(), "{u}");
        }
    }

    #[test]
    fn ints_extracts_everything() {
        let got: Vec<i64> = ints(b"Button A: X+94, Y-34\np=0,4 v=3,-3  3-4 x").collect();
        assert_eq!(got, vec![94, -34, 0, 4, 3, -3, 3, -4]);
        assert_eq!(ints(b"").count(), 0);
        assert_eq!(ints(b"no numbers - here").count(), 0);
        assert_eq!(ints(b"-").count(), 0);
        assert_eq!(ints(b"12345").collect::<Vec<_>>(), vec![12345]);
        assert_eq!(ints(b"-5").collect::<Vec<_>>(), vec![-5]);
    }

    #[test]
    fn ints_is_restartable_and_cloneable() {
        let it = ints(b"1 2 3");
        let a: i64 = it.clone().sum();
        let b: Vec<i64> = it.collect();
        assert_eq!(a, 6);
        assert_eq!(b, vec![1, 2, 3]);
    }

    #[test]
    fn sum_lines_matches_naive() {
        let input = "  12\n-7\n\n100  \n-9223372036854775807\n0\n";
        assert_eq!(sum_lines(input.as_bytes()), sum_lines_naive(input));
    }

    #[test]
    fn zero_allocations() {
        let input = "123\n-456\n789\n".repeat(1_000);
        let (s, allocs) = count_allocs(|| {
            sum_lines(input.as_bytes()) + ints(input.as_bytes()).filter(|&x| x < 0).count() as i64
        });
        assert_eq!(s, (123 - 456 + 789) * 1_000 + 1_000);
        assert_eq!(allocs, 0);
        let (_, naive) = count_allocs(|| sum_lines_naive(&input));
        assert!(naive >= 3_000);
    }

    #[test]
    #[ignore]
    fn bench_parse() {
        use crate::bench_util::{Lcg, bench};
        use std::fmt::Write as _;
        use std::hint::black_box;
        let mut rng = Lcg(1);
        let mut input = String::new();
        for _ in 0..200_000 {
            writeln!(input, "{}", rng.below(2_000_000) as i64 - 1_000_000).unwrap();
        }
        bench("ex08 sum_lines_naive", 30, || sum_lines_naive(black_box(&input)));
        bench("ex08 lines+str::parse (no alloc)", 30, || {
            black_box(&input).lines().map(|l| l.parse::<i64>().unwrap()).sum::<i64>()
        });
        bench("ex08 sum_lines (bytes)", 30, || sum_lines(black_box(input.as_bytes())));
    }
}
