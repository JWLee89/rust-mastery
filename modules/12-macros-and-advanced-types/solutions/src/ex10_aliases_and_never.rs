//! # ex10 — Type aliases, the never type `!`, `Infallible`, and newtypes for the orphan rule
//!
//! **Difficulty:** ★★
//!
//! **Goal:** small functions that each exercise one "advanced type" idea:
//!
//! * `Result<T, E = ParseError>`: a crate-local alias with a **default** error type (the
//!   `std::io::Result<T>` pattern). `parse_u8` returns `Result<u8>` and parses decimal digits by
//!   hand: empty -> `Empty`, non-digit -> `BadDigit(c)`, > 255 -> `Overflow`.
//! * `sum_valid`: sums the lines that parse, skipping the others with `let ... else { continue }`.
//!   (`continue` has type `!`, which coerces to anything: that's why `let-else` type-checks.)
//! * `fatal(msg) -> !` panics with `"fatal: {msg}"`; `digit_or_fatal` uses it in a `match` arm.
//! * `unwrap_infallible`: extract `T` from `Result<T, Infallible>` **without** `unwrap` or panics:
//!   an empty `match` on the uninhabited error proves the `Err` arm can't happen.
//! * `predict_sizes()`: predict `size_of` for three types involving uninhabited types.
//! * `CommaList`: a newtype around `Vec<String>` that implements `Display` as `a, b, c`. You may
//!   not `impl Display for Vec<String>` (orphan rule, E0117); the newtype is the standard fix.
//! * `Callback`: a type alias for `Box<dyn Fn(&str) -> usize + Send + Sync>`; `make_callbacks`
//!   returns `[len, count of words, count of uppercase chars]` as callbacks.
//!
//! **Concepts:** aliases are *not* new types (just names), default type parameters in aliases,
//! `!` as the type of `panic!`/`continue`/`loop {}`/`return`, coercion from `!`, uninhabited
//! types and layout optimization, `std::convert::Infallible`, orphan rule + newtype.
//!
//! **Hints (progressive):**
//! 1. `pub type Result<T, E = ParseError> = std::result::Result<T, E>;`
//! 2. `parse_u8`: accumulate in a `u32` (or use `checked_mul`/`checked_add` on `u8`).
//! 3. `match r { Ok(t) => t, Err(never) => match never {} }`. (Since Rust 1.82 you can even write
//!    `let Ok(t) = r;`: patterns on uninhabited variants may be omitted.)
//! 4. A `Result<T, E>` where `E` is uninhabited needs no tag: the compiler knows `Err` can't exist.
//!
//! **Run:** `cargo test -p m12-exercises ex10`

use std::convert::Infallible;
use std::fmt;

/// Errors from `parse_u8`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    BadDigit(char),
    Overflow,
}

/// Crate-local `Result` with a default error type. `Result<u8>` means
/// `std::result::Result<u8, ParseError>`; `Result<u8, String>` still works.
pub type Result<T, E = ParseError> = std::result::Result<T, E>;

/// Parses a decimal `u8` by hand (no `str::parse`).
pub fn parse_u8(s: &str) -> Result<u8> {
    if s.is_empty() {
        return Err(ParseError::Empty);
    }
    let mut acc: u8 = 0;
    for c in s.chars() {
        let d = c.to_digit(10).ok_or(ParseError::BadDigit(c))? as u8;
        // checked arithmetic: overflow is a domain error here, not a bug, so we report it.
        acc = acc
            .checked_mul(10)
            .and_then(|a| a.checked_add(d))
            .ok_or(ParseError::Overflow)?;
    }
    Ok(acc)
}

/// Sums every line that parses as a `u8`; skips the rest.
pub fn sum_valid(lines: &[&str]) -> u32 {
    let mut total = 0u32;
    for line in lines {
        // The `else` block must diverge (have type `!`): `continue`, `return`, `break`, `panic!`.
        let Ok(n) = parse_u8(line) else { continue };
        total += u32::from(n);
    }
    total
}

/// Never returns. The return type `!` lets callers use it in any expression position.
pub fn fatal(msg: &str) -> ! {
    panic!("fatal: {msg}")
}

/// The first char as a digit, or `fatal("no digit")`.
pub fn digit_or_fatal(s: &str) -> u32 {
    match s.chars().next().and_then(|c| c.to_digit(10)) {
        Some(d) => d,
        // This arm has type `!`, which coerces to `u32`: both arms "agree".
        None => fatal("no digit"),
    }
}

/// Extracts the value from a `Result` that cannot fail. No `unwrap`, no panic path.
pub fn unwrap_infallible<T>(r: std::result::Result<T, Infallible>) -> T {
    match r {
        Ok(t) => t,
        // `Infallible` is an enum with zero variants: a `match` with zero arms is exhaustive.
        Err(never) => match never {},
    }
}

/// Predict, without running: `[size_of::<Result<u32, Infallible>>(),
/// size_of::<Option<Infallible>>(), size_of::<Result<(), Infallible>>()]`.
pub fn predict_sizes() -> [usize; 3] {
    // * Result<u32, Infallible>: the Err variant is uninhabited, so no discriminant is needed:
    //   it is laid out like a bare u32 -> 4.
    // * Option<Infallible>: only `None` is inhabited, a single-valued type -> 0 bytes.
    // * Result<(), Infallible>: only `Ok(())` is possible -> 0 bytes.
    [4, 0, 0]
}

/// A list displayed as `a, b, c`. Newtype because of the orphan rule.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommaList(pub Vec<String>);

impl fmt::Display for CommaList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Write piece by piece into the formatter: no intermediate `join` allocation.
        for (i, item) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            f.write_str(item)?;
        }
        Ok(())
    }
}

/// A long trait-object type deserves a name. An alias does not hide the type: callers can still
/// see and construct it, and `Callback` and the spelled-out type are interchangeable.
pub type Callback = Box<dyn Fn(&str) -> usize + Send + Sync>;

/// `[byte length, number of whitespace-separated words, number of uppercase chars]`.
pub fn make_callbacks() -> Vec<Callback> {
    vec![
        // `str::len` is a fn item; it coerces to the boxed trait object like a closure would.
        Box::new(str::len),
        Box::new(|s| s.split_whitespace().count()),
        Box::new(|s| s.chars().filter(|c| c.is_uppercase()).count()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ok() {
        assert_eq!(parse_u8("0"), Ok(0));
        assert_eq!(parse_u8("42"), Ok(42));
        assert_eq!(parse_u8("255"), Ok(255));
        assert_eq!(parse_u8("007"), Ok(7));
    }

    #[test]
    fn parse_errors() {
        assert_eq!(parse_u8(""), Err(ParseError::Empty));
        assert_eq!(parse_u8("12x"), Err(ParseError::BadDigit('x')));
        assert_eq!(parse_u8("-1"), Err(ParseError::BadDigit('-')));
        assert_eq!(parse_u8("256"), Err(ParseError::Overflow));
        assert_eq!(parse_u8("99999"), Err(ParseError::Overflow));
    }

    #[test]
    fn alias_default_can_be_overridden() {
        let r: Result<u8, String> = Err("custom".to_string());
        assert!(r.is_err());
        let s: std::result::Result<u8, ParseError> = parse_u8("1");
        let t: Result<u8> = s; // same type, just another name
        assert_eq!(t, Ok(1));
    }

    #[test]
    fn sum_skips_invalid() {
        assert_eq!(sum_valid(&["1", "x", "300", "20", "", "255"]), 276);
        assert_eq!(sum_valid(&[]), 0);
    }

    #[test]
    fn digit_or_fatal_ok() {
        assert_eq!(digit_or_fatal("7abc"), 7);
    }

    #[test]
    #[should_panic(expected = "fatal: no digit")]
    fn digit_or_fatal_panics() {
        digit_or_fatal("abc");
    }

    #[test]
    fn infallible_unwrap() {
        let r: std::result::Result<String, Infallible> = Ok("ok".into());
        assert_eq!(unwrap_infallible(r), "ok");
        // `String::from_str` is infallible: its `Err` type is `Infallible`.
        let parsed = "hi".parse::<String>();
        assert_eq!(unwrap_infallible(parsed), "hi");
    }

    #[test]
    fn sizes_prediction() {
        let actual = [
            std::mem::size_of::<std::result::Result<u32, Infallible>>(),
            std::mem::size_of::<Option<Infallible>>(),
            std::mem::size_of::<std::result::Result<(), Infallible>>(),
        ];
        assert_eq!(predict_sizes(), actual);
    }

    #[test]
    fn comma_list_display() {
        let l = CommaList(vec!["a".into(), "b".into(), "c".into()]);
        assert_eq!(l.to_string(), "a, b, c");
        assert_eq!(CommaList::default().to_string(), "");
        assert_eq!(CommaList(vec!["solo".into()]).to_string(), "solo");
    }

    #[test]
    fn callbacks() {
        let cbs = make_callbacks();
        let results: Vec<usize> = cbs.iter().map(|f| f("Hello Big World")).collect();
        assert_eq!(results, [15, 3, 3]);
        // Callbacks are Send + Sync: they can be shared across threads.
        fn assert_send_sync<T: Send + Sync>(_: &T) {}
        assert_send_sync(&cbs);
    }
}
