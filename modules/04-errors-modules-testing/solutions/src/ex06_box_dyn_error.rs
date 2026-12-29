//! # ex06 — `Box<dyn Error + Send + Sync>` (★★)
//!
//! **Goal:** use a type-erased error for quick application code, create errors
//! from strings, recover concrete types with `downcast_ref`, and send errors
//! across threads.
//!
//! **Concepts:** `Box<dyn Error + Send + Sync + 'static>`, `From<&str>` /
//! `From<String>` for boxed errors, `?` auto-boxing, `downcast_ref`, `Send`.
//!
//! **Hints:**
//! 1. `?` works on *any* `E: Error + Send + Sync + 'static` because std has
//!    `impl<E: Error + Send + Sync + 'a> From<E> for Box<dyn Error + Send + Sync + 'a>`.
//! 2. `Err("text".into())` and `Err(format!(..).into())` build boxed errors.
//! 3. Errors created from strings are a *private* std type — you can't
//!    downcast to them. If callers need to detect a case, give it a real type
//!    (`DivideByZero` here).
//! 4. `collect::<Result<Vec<_>, _>>()` stops at the first error.
//!
//! **Run:** `cargo test -p m04-exercises ex06`

use std::error::Error;
use std::fmt;
use std::num::ParseIntError;
use std::thread;

/// The conventional alias. `Send + Sync` so it can cross threads / live in
/// `Arc`; `'static` (implied for `Box<dyn Trait>`) so it can be downcast.
pub type BoxError = Box<dyn Error + Send + Sync + 'static>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DivideByZero;

impl fmt::Display for DivideByZero {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("division by zero")
    }
}

impl Error for DivideByZero {}

/// Parse two integers and return `a / b`.
///
/// # Errors
/// * a `ParseIntError` (boxed) if either fails to parse
/// * `DivideByZero` (boxed) if `b == 0`
/// * a string error `"overflow: {a} / {b}"` for `i64::MIN / -1`
pub fn parse_and_divide(a: &str, b: &str) -> Result<i64, BoxError> {
    let a: i64 = a.trim().parse()?; // ParseIntError -> BoxError via From
    let b: i64 = b.trim().parse()?;
    if b == 0 {
        return Err(Box::new(DivideByZero));
    }
    // `checked_div` handles the one overflow case (MIN / -1).
    a.checked_div(b)
        .ok_or_else(|| format!("overflow: {a} / {b}").into())
}

/// Classify a boxed error: `"parse"`, `"divide-by-zero"`, or `"other"`.
pub fn classify(err: &BoxError) -> &'static str {
    // `is::<T>()` / `downcast_ref::<T>()` compare `TypeId`s — a cheap check,
    // but it's runtime type inspection: prefer enums when callers routinely
    // need to branch on the error kind.
    if err.is::<ParseIntError>() {
        "parse"
    } else if err.is::<DivideByZero>() {
        "divide-by-zero"
    } else {
        "other"
    }
}

/// Divide every pair; stop at the first error.
///
/// # Errors
/// The first error from [`parse_and_divide`].
pub fn divide_all(pairs: &[(&str, &str)]) -> Result<Vec<i64>, BoxError> {
    pairs.iter().map(|(a, b)| parse_and_divide(a, b)).collect()
}

/// Run [`parse_and_divide`] on a background thread and return its result.
/// This only compiles because `BoxError: Send`.
///
/// # Panics
/// If the worker thread panics (propagated as a panic — it's a bug).
pub fn divide_in_background(a: String, b: String) -> Result<i64, BoxError> {
    let handle = thread::spawn(move || parse_and_divide(&a, &b));
    // `join()` returns Err only if the thread panicked; re-panicking keeps
    // "bugs are panics" consistent.
    handle.join().expect("worker thread panicked")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn divides() {
        assert_eq!(parse_and_divide("10", "3").unwrap(), 3);
        assert_eq!(parse_and_divide(" -9 ", "3").unwrap(), -3);
    }

    #[test]
    fn parse_error_is_boxed_parse_int_error() {
        let err = parse_and_divide("ten", "3").unwrap_err();
        assert_eq!(err.to_string(), "invalid digit found in string");
        assert!(err.downcast_ref::<ParseIntError>().is_some());
        assert_eq!(classify(&err), "parse");
    }

    #[test]
    fn divide_by_zero_has_a_real_type() {
        let err = parse_and_divide("1", "0").unwrap_err();
        assert_eq!(err.to_string(), "division by zero");
        assert_eq!(err.downcast_ref::<DivideByZero>(), Some(&DivideByZero));
        assert_eq!(classify(&err), "divide-by-zero");
    }

    #[test]
    fn overflow_is_a_string_error() {
        let err = parse_and_divide(&i64::MIN.to_string(), "-1").unwrap_err();
        assert_eq!(err.to_string(), "overflow: -9223372036854775808 / -1");
        assert_eq!(classify(&err), "other");
    }

    #[test]
    fn owned_downcast() {
        let err = parse_and_divide("1", "0").unwrap_err();
        // `Box<dyn Error + Send + Sync>::downcast` gives back ownership.
        let concrete: Box<DivideByZero> = err.downcast().unwrap();
        assert_eq!(*concrete, DivideByZero);
    }

    #[test]
    fn divide_all_ok() {
        assert_eq!(divide_all(&[("10", "2"), ("9", "3")]).unwrap(), vec![5, 3]);
        assert_eq!(divide_all(&[]).unwrap(), Vec::<i64>::new());
    }

    #[test]
    fn divide_all_stops_at_first_error() {
        let err = divide_all(&[("10", "2"), ("1", "0"), ("x", "1")]).unwrap_err();
        assert_eq!(classify(&err), "divide-by-zero");
    }

    #[test]
    fn background_thread() {
        assert_eq!(divide_in_background("8".into(), "2".into()).unwrap(), 4);
        let err = divide_in_background("8".into(), "zero".into()).unwrap_err();
        assert_eq!(classify(&err), "parse");
    }

    #[test]
    fn box_error_is_send_sync_and_two_words() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<BoxError>();
        // fat pointer: data ptr + vtable ptr
        assert_eq!(
            std::mem::size_of::<BoxError>(),
            2 * std::mem::size_of::<usize>()
        );
    }
}
