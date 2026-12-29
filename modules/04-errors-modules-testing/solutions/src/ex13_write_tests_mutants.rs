//! # ex13 — Write tests that catch bugs: mutation testing by hand (★★★)
//!
//! **Goal:** the code is *given*: a correct `parse_duration` plus six subtly
//! broken "mutants". Your job is to write a test suite — inside the function
//! `verify` — strong enough to **pass** the correct implementation and
//! **fail** every mutant. This is what mutation-testing tools such as
//! `cargo-mutants` automate: a test suite is only as good as the bugs it catches.
//!
//! **Spec of `parse_duration`:** `"1h30m15s"` -> `5415` seconds.
//! * Components are `<digits><unit>` with unit `h`, `m`, or `s`.
//! * Each unit at most once, in the order h, m, s; at least one component.
//! * Every number must be followed by a unit.
//! * The result must fit in `u64`, otherwise `DurationError::Overflow`.
//! * Errors: `Empty`, `MissingUnit`, `UnknownUnit(char)`, `RepeatedOrOutOfOrder(char)`,
//!   `MissingNumber(char)`, `Overflow`.
//!
//! **Your task:** implement `verify(f)`. Run `f` on a list of
//! `(input, expected)` cases; return `Err(description)` on the first mismatch.
//! Don't look at the mutants' source first — think about which inputs a
//! careless implementer would get wrong (boundaries! error paths! ordering!),
//! *then* check which mutants survive and add cases.
//!
//! **Hints:**
//! 1. A table: `let cases: &[(&str, Result<u64, DurationError>)] = &[ ... ];`
//! 2. Test every error variant at least once, and every unit's multiplier.
//! 3. Boundaries: `u64::MAX` seconds is fine; one more is `Overflow`.
//!
//! **Run:** `cargo test -p m04-exercises ex13`

use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurationError {
    Empty,
    MissingUnit,
    UnknownUnit(char),
    RepeatedOrOutOfOrder(char),
    MissingNumber(char),
    Overflow,
}

impl fmt::Display for DurationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DurationError::Empty => f.write_str("empty duration"),
            DurationError::MissingUnit => f.write_str("number without a unit"),
            DurationError::UnknownUnit(c) => write!(f, "unknown unit '{c}'"),
            DurationError::RepeatedOrOutOfOrder(c) => {
                write!(f, "unit '{c}' repeated or out of order")
            }
            DurationError::MissingNumber(c) => write!(f, "unit '{c}' without a number"),
            DurationError::Overflow => f.write_str("duration too large"),
        }
    }
}

impl Error for DurationError {}

pub type ParseFn = fn(&str) -> Result<u64, DurationError>;

// ----------------------------------------------------------------------------
// GIVEN CODE (identical in exercises and solutions). Do not modify.
// ----------------------------------------------------------------------------

/// Which bug (if any) to inject. Private: only the public wrappers below
/// are visible.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Bug {
    None,
    A,
    B,
    C,
    D,
    E,
    F,
}

fn parse_impl(s: &str, bug: Bug) -> Result<u64, DurationError> {
    if s.is_empty() {
        return if bug == Bug::A {
            Ok(0)
        } else {
            Err(DurationError::Empty)
        };
    }
    let mut total: u64 = 0;
    let mut number: Option<u64> = None;
    let mut last_rank = 0u8; // 0 = nothing yet, 1 = h, 2 = m, 3 = s
    for c in s.chars() {
        if let Some(d) = c.to_digit(10) {
            let n = number.unwrap_or(0);
            let n = if bug == Bug::D {
                n.wrapping_mul(10).wrapping_add(u64::from(d))
            } else {
                n.checked_mul(10)
                    .and_then(|n| n.checked_add(u64::from(d)))
                    .ok_or(DurationError::Overflow)?
            };
            number = Some(n);
            continue;
        }
        let (rank, mult) = match c {
            'h' => (1, if bug == Bug::B { 360 } else { 3600 }),
            'm' => (2, 60),
            's' => (3, 1),
            other => return Err(DurationError::UnknownUnit(other)),
        };
        let out_of_order = match bug {
            Bug::C => rank < last_rank, // allows repeats
            Bug::E => false,            // allows any order
            _ => rank <= last_rank,
        };
        if out_of_order {
            return Err(DurationError::RepeatedOrOutOfOrder(c));
        }
        last_rank = rank;
        let n = number.take().ok_or(DurationError::MissingNumber(c))?;
        let add = if bug == Bug::D {
            n.wrapping_mul(mult)
        } else {
            n.checked_mul(mult).ok_or(DurationError::Overflow)?
        };
        total = if bug == Bug::D {
            total.wrapping_add(add)
        } else {
            total.checked_add(add).ok_or(DurationError::Overflow)?
        };
    }
    match number {
        Some(n) if bug == Bug::F => total.checked_add(n).ok_or(DurationError::Overflow),
        Some(_) => Err(DurationError::MissingUnit),
        None => Ok(total),
    }
}

/// The correct implementation.
///
/// # Errors
/// See the module docs.
pub fn parse_duration(s: &str) -> Result<u64, DurationError> {
    parse_impl(s, Bug::None)
}

/// Mutant A. (Find its bug with your tests!)
///
/// # Errors
/// Like `parse_duration`, mostly.
pub fn mutant_a(s: &str) -> Result<u64, DurationError> {
    parse_impl(s, Bug::A)
}
/// Mutant B.
///
/// # Errors
/// Like `parse_duration`, mostly.
pub fn mutant_b(s: &str) -> Result<u64, DurationError> {
    parse_impl(s, Bug::B)
}
/// Mutant C.
///
/// # Errors
/// Like `parse_duration`, mostly.
pub fn mutant_c(s: &str) -> Result<u64, DurationError> {
    parse_impl(s, Bug::C)
}
/// Mutant D.
///
/// # Errors
/// Like `parse_duration`, mostly.
pub fn mutant_d(s: &str) -> Result<u64, DurationError> {
    parse_impl(s, Bug::D)
}
/// Mutant E.
///
/// # Errors
/// Like `parse_duration`, mostly.
pub fn mutant_e(s: &str) -> Result<u64, DurationError> {
    parse_impl(s, Bug::E)
}
/// Mutant F.
///
/// # Errors
/// Like `parse_duration`, mostly.
pub fn mutant_f(s: &str) -> Result<u64, DurationError> {
    parse_impl(s, Bug::F)
}

// ----------------------------------------------------------------------------
// YOUR CODE
// ----------------------------------------------------------------------------

/// Run a table of test cases against `f`.
///
/// # Errors
/// A description of the first failing case, e.g.
/// `"input \"1h\": expected Ok(3600), got Ok(360)"`.
pub fn verify(f: ParseFn) -> Result<(), String> {
    use DurationError::*;
    // Table-driven testing: each row is one behaviour from the spec. The
    // comments name the mutant each row kills, but the rows were chosen from
    // the *spec* (every unit, every error, boundaries), not from the mutants.
    let cases: &[(&str, Result<u64, DurationError>)] = &[
        // happy paths, every unit's multiplier
        ("1h30m15s", Ok(5415)),
        ("2h", Ok(7200)), // B (wrong hour multiplier)
        ("45m", Ok(2700)),
        ("7s", Ok(7)),
        ("1h1s", Ok(3601)),
        ("0s", Ok(0)),
        ("007m", Ok(420)),
        // error variants
        ("", Err(Empty)),         // A (empty accepted)
        ("10", Err(MissingUnit)), // F (trailing number accepted)
        ("1h30", Err(MissingUnit)),
        ("5d", Err(UnknownUnit('d'))),
        ("1h 2m", Err(UnknownUnit(' '))),
        ("h", Err(MissingNumber('h'))),
        ("1hm", Err(MissingNumber('m'))),
        ("1m1m", Err(RepeatedOrOutOfOrder('m'))), // C (repeats allowed)
        ("1s1h", Err(RepeatedOrOutOfOrder('h'))), // C and E (order ignored)
        // overflow boundaries
        ("18446744073709551615s", Ok(u64::MAX)),
        ("18446744073709551616s", Err(Overflow)), // D (wrapping arithmetic)
        ("5124095576030432h", Err(Overflow)),     // D: n fits, n*3600 doesn't
        ("5124095576030431h15s", Ok(u64::MAX)),   // largest exact fit
        ("5124095576030431h16s", Err(Overflow)),  // final add overflows
    ];
    for (input, expected) in cases {
        let got = f(input);
        if got != *expected {
            return Err(format!(
                "input {input:?}: expected {expected:?}, got {got:?}"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_accepts_correct_implementation() {
        assert_eq!(verify(parse_duration), Ok(()));
    }

    #[test]
    fn verify_kills_mutant_a() {
        assert!(verify(mutant_a).is_err(), "mutant A survived");
    }

    #[test]
    fn verify_kills_mutant_b() {
        assert!(verify(mutant_b).is_err(), "mutant B survived");
    }

    #[test]
    fn verify_kills_mutant_c() {
        assert!(verify(mutant_c).is_err(), "mutant C survived");
    }

    #[test]
    fn verify_kills_mutant_d() {
        assert!(verify(mutant_d).is_err(), "mutant D survived");
    }

    #[test]
    fn verify_kills_mutant_e() {
        assert!(verify(mutant_e).is_err(), "mutant E survived");
    }

    #[test]
    fn verify_kills_mutant_f() {
        assert!(verify(mutant_f).is_err(), "mutant F survived");
    }

    #[test]
    fn verify_reports_a_useful_message() {
        // A deliberately wrong implementation: always Ok(0).
        fn always_zero(_: &str) -> Result<u64, DurationError> {
            Ok(0)
        }
        let msg = verify(always_zero).unwrap_err();
        assert!(msg.contains("expected"), "message should explain: {msg}");
        assert!(msg.contains("got"), "message should explain: {msg}");
    }

    #[test]
    fn verify_rejects_stub_that_always_errors() {
        fn always_empty(_: &str) -> Result<u64, DurationError> {
            Err(DurationError::Empty)
        }
        assert!(verify(always_empty).is_err());
    }
}
