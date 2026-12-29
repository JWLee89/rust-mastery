//! # ex14 — Table-driven tests (and a hand-rolled property test)
//!
//! **Difficulty:** ★★
//!
//! **Goal:** implement a human-friendly duration parser and formatter. The point of this exercise
//! is the **test style**: read the tests first. Each test is a table of `(input, expected)` rows
//! looped over with a message naming the failing row, so adding a case is one line. A final test
//! checks a *property* (`parse(format(d)) == d`) over thousands of pseudo-random durations, which
//! is what `proptest` automates (see README).
//!
//! **Format:** one or more `<digits><unit>` groups with no spaces, units `h`, `m`, `s`, `ms`, each
//! unit at most once and in strictly decreasing order (`1h30m` ok, `30m1h` and `1m1m` not).
//!
//! **Errors:**
//! * `""` -> `Empty`
//! * a group that starts with a unit instead of digits (`"h"`, `"ms5s"`) -> `MissingNumber`
//! * digits with no unit after them (`"10"`, `"1h30"`) -> `MissingUnit`
//! * any other unit text (`"5d"`, `"5 s"`, `"5sec"`) -> `UnknownUnit(text)` where `text` is the
//!   maximal run of non-digit characters at that position (`"d"`, `" s"`, `"sec"`)
//! * unit repeated or out of order -> `OutOfOrder`
//! * the total doesn't fit in a `u64` of milliseconds -> `Overflow`
//!
//! **Formatting:** the canonical form uses the largest units first and omits zero parts:
//! 5400 s -> `"1h30m"`, 1.5 s -> `"1s500ms"`, zero -> `"0s"`. Sub-millisecond parts are truncated.
//!
//! **Concepts:** table-driven tests, descriptive assertion messages, round-trip properties, a tiny
//! deterministic PRNG for reproducible "random" tests, `checked_mul`/`checked_add`.
//!
//! **Hints (progressive):**
//! 1. Work on bytes: take a run of ASCII digits, then a run of non-digits; that's one group.
//! 2. Map unit text to `(rank, millis_per_unit)`: h=(3, 3_600_000), m=(2, 60_000), s=(1, 1000),
//!    ms=(0, 1). Track the previous rank; the next must be strictly smaller.
//! 3. Parse the digits as `u64` (a digit run too long for u64 is also `Overflow`).
//!
//! **Run:** `cargo test -p m14-exercises ex14`

use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DurationError {
    Empty,
    MissingNumber,
    MissingUnit,
    UnknownUnit(String),
    OutOfOrder,
    Overflow,
}

const UNITS: [(&str, u8, u64); 4] = [
    ("h", 3, 3_600_000),
    ("m", 2, 60_000),
    ("s", 1, 1_000),
    ("ms", 0, 1),
];

pub fn parse_duration(s: &str) -> Result<Duration, DurationError> {
    if s.is_empty() {
        return Err(DurationError::Empty);
    }
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut total: u64 = 0;
    let mut prev_rank: Option<u8> = None;

    while i < bytes.len() {
        let num_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        let digits = &s[num_start..i];
        let unit_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_digit() {
            i += 1;
        }
        // Digit/non-digit boundaries are ASCII positions, so these slices are on char boundaries.
        let unit = &s[unit_start..i];

        if digits.is_empty() {
            return Err(DurationError::MissingNumber);
        }
        if unit.is_empty() {
            return Err(DurationError::MissingUnit);
        }
        let &(_, rank, per_unit) = UNITS
            .iter()
            .find(|(name, _, _)| *name == unit)
            .ok_or_else(|| DurationError::UnknownUnit(unit.to_owned()))?;
        if prev_rank.is_some_and(|p| rank >= p) {
            return Err(DurationError::OutOfOrder);
        }
        prev_rank = Some(rank);

        let n: u64 = digits.parse().map_err(|_| DurationError::Overflow)?;
        total = n
            .checked_mul(per_unit)
            .and_then(|ms| total.checked_add(ms))
            .ok_or(DurationError::Overflow)?;
    }
    Ok(Duration::from_millis(total))
}

pub fn format_duration(d: Duration) -> String {
    let mut ms = d.as_millis();
    if ms == 0 {
        return "0s".to_owned();
    }
    let mut out = String::new();
    for (name, _, per_unit) in UNITS {
        let per_unit = u128::from(per_unit);
        let n = ms / per_unit;
        if n > 0 {
            // `write!` to a String can't fail; `push_str(&n.to_string())` would allocate twice.
            use std::fmt::Write;
            let _ = write!(out, "{n}{name}");
            ms %= per_unit;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn parse_valid_table() {
        let cases: &[(&str, Duration)] = &[
            ("0s", ms(0)),
            ("1h", ms(3_600_000)),
            ("90s", ms(90_000)),
            ("250ms", ms(250)),
            ("1h30m", ms(5_400_000)),
            ("2m3s", ms(123_000)),
            ("1h1m1s1ms", ms(3_661_001)),
            ("1s500ms", ms(1_500)),
            ("0h0m0s0ms", ms(0)),
            ("007s", ms(7_000)),
            ("5124095576030h1551615ms", ms(u64::MAX)),
        ];
        for (input, want) in cases {
            assert_eq!(parse_duration(input), Ok(*want), "input {input:?}");
        }
    }

    #[test]
    fn parse_error_table() {
        use DurationError::*;
        let cases: &[(&str, DurationError)] = &[
            ("", Empty),
            ("h", MissingNumber),
            ("ms5s", MissingNumber),
            ("1hm", UnknownUnit("hm".into())),
            ("10", MissingUnit),
            ("1h30", MissingUnit),
            ("5d", UnknownUnit("d".into())),
            ("5 s", UnknownUnit(" s".into())),
            ("5sec", UnknownUnit("sec".into())),
            ("1h-5m", UnknownUnit("h-".into())),
            ("30m1h", OutOfOrder),
            ("1m1m", OutOfOrder),
            ("1ms1s", OutOfOrder),
            ("99999999999999999999s", Overflow),
            ("18446744073709551615h", Overflow),
            ("5124095576030h1h", OutOfOrder),
            ("5124095576031h", Overflow),
            ("5124095576030h1551616ms", Overflow),
        ];
        for (input, want) in cases {
            assert_eq!(parse_duration(input).as_ref(), Err(want), "input {input:?}");
        }
    }

    #[test]
    fn format_table() {
        let cases: &[(Duration, &str)] = &[
            (ms(0), "0s"),
            (ms(1), "1ms"),
            (ms(1_000), "1s"),
            (ms(1_500), "1s500ms"),
            (ms(60_000), "1m"),
            (ms(5_400_000), "1h30m"),
            (ms(3_601_000), "1h1s"),
            (ms(90_000_000), "25h"),
            (Duration::from_micros(1_999), "1ms"),
            (Duration::from_nanos(999_999), "0s"),
        ];
        for (input, want) in cases {
            assert_eq!(format_duration(*input), *want, "input {input:?}");
        }
    }

    /// xorshift64*: deterministic, so a failure is reproducible from the printed seed.
    fn xorshift(state: &mut u64) -> u64 {
        *state ^= *state >> 12;
        *state ^= *state << 25;
        *state ^= *state >> 27;
        state.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    #[test]
    fn property_format_then_parse_roundtrips() {
        let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
        for _ in 0..5_000 {
            // Mix magnitudes so every unit combination shows up.
            let r = xorshift(&mut seed);
            let max = [1_000, 3_600_000, 86_400_000 * 365, u64::MAX / 2][(r % 4) as usize];
            let d = ms(xorshift(&mut seed) % max);
            let text = format_duration(d);
            assert_eq!(
                parse_duration(&text),
                Ok(d),
                "seed state {seed}, text {text:?}"
            );
        }
    }

    #[test]
    fn property_parse_then_format_is_canonical() {
        // Non-canonical inputs normalize: "90s" -> "1m30s", and re-parsing gives the same value.
        for input in ["90s", "120m", "1000ms", "0h5s", "61m"] {
            let d = parse_duration(input).unwrap();
            let canon = format_duration(d);
            assert_eq!(
                parse_duration(&canon),
                Ok(d),
                "input {input:?} -> {canon:?}"
            );
            assert_eq!(format_duration(parse_duration(&canon).unwrap()), canon);
        }
    }
}
