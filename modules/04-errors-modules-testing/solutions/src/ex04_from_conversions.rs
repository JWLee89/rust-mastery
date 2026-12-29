//! # ex04 — Error conversion with `From` (★★)
//!
//! **Goal:** build an application error enum that wraps several std error
//! types, implement `From` for each so that `?` converts automatically, and
//! expose the wrapped error through `source()`.
//!
//! Input format (one reading): `sensor=<u32>;value=<f64>` as raw **bytes**,
//! e.g. `b"sensor=42;value=-3.5"`. Fields must appear in that order.
//!
//! **Concepts:** `impl From<E> for AppError`, `?` calling `From::from`,
//! `source()` returning the inner error, `io::Read`, `str::from_utf8`.
//!
//! **Display messages** (exact) — note they do **not** include the inner
//! message; that's what `source()` is for (see ex05/ex16):
//! * `I/O error while reading input`
//! * `input is not valid UTF-8`
//! * `invalid sensor id`
//! * `invalid sensor value`
//! * `missing field '{name}'`
//!
//! **Hints:**
//! 1. Once the four `From` impls exist, the parse function should contain
//!    *no* `map_err` for those error types — just `?`.
//! 2. `split_once(';')`, then `strip_prefix("sensor=")` / `strip_prefix("value=")`.
//! 3. `source()` must return `Some(inner)` for wrapping variants, `None` for `Missing`.
//!
//! **Run:** `cargo test -p m04-exercises ex04`

use std::error::Error;
use std::fmt;
use std::io::{self, Read};
use std::num::{ParseFloatError, ParseIntError};
use std::str::Utf8Error;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    pub sensor: u32,
    pub value: f64,
}

#[derive(Debug)]
pub enum AppError {
    Io(io::Error),
    Utf8(Utf8Error),
    SensorId(ParseIntError),
    Value(ParseFloatError),
    Missing(&'static str),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Io(_) => f.write_str("I/O error while reading input"),
            AppError::Utf8(_) => f.write_str("input is not valid UTF-8"),
            AppError::SensorId(_) => f.write_str("invalid sensor id"),
            AppError::Value(_) => f.write_str("invalid sensor value"),
            AppError::Missing(name) => write!(f, "missing field '{name}'"),
        }
    }
}

impl Error for AppError {
    // Why: either *display* the inner error OR *return it from source()*,
    // never both — otherwise reporters print the same message twice.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            AppError::Io(e) => Some(e),
            AppError::Utf8(e) => Some(e),
            AppError::SensorId(e) => Some(e),
            AppError::Value(e) => Some(e),
            AppError::Missing(_) => None,
        }
    }
}

// One `From` per wrapped type. This is exactly what `thiserror`'s `#[from]`
// attribute generates. Note: two variants wrapping the *same* type (e.g. two
// `ParseIntError` fields) can't both have `From` impls — then you use
// `map_err` to pick the variant, as with any context-dependent error.
impl From<io::Error> for AppError {
    fn from(e: io::Error) -> Self {
        AppError::Io(e)
    }
}

impl From<Utf8Error> for AppError {
    fn from(e: Utf8Error) -> Self {
        AppError::Utf8(e)
    }
}

impl From<ParseIntError> for AppError {
    fn from(e: ParseIntError) -> Self {
        AppError::SensorId(e)
    }
}

impl From<ParseFloatError> for AppError {
    fn from(e: ParseFloatError) -> Self {
        AppError::Value(e)
    }
}

/// Parse one reading from raw bytes.
///
/// # Errors
/// `Utf8`, `Missing("sensor")`, `Missing("value")`, `SensorId`, or `Value`.
pub fn parse_reading(bytes: &[u8]) -> Result<Reading, AppError> {
    // Each `?` below calls a different `From` impl, picked by the error type.
    let text = std::str::from_utf8(bytes)?;
    let text = text.trim();
    let (sensor_part, value_part) = text.split_once(';').ok_or(AppError::Missing("value"))?;
    let sensor = sensor_part
        .strip_prefix("sensor=")
        .ok_or(AppError::Missing("sensor"))?;
    let value = value_part
        .strip_prefix("value=")
        .ok_or(AppError::Missing("value"))?;
    Ok(Reading {
        sensor: sensor.parse()?, // ParseIntError -> AppError::SensorId
        value: value.parse()?,   // ParseFloatError -> AppError::Value
    })
}

/// Read *all* bytes from `reader`, then parse them as one reading.
///
/// # Errors
/// `AppError::Io` if reading fails, otherwise as [`parse_reading`].
pub fn read_reading<R: Read>(mut reader: R) -> Result<Reading, AppError> {
    let mut buf = Vec::new();
    reader.read_to_end(&mut buf)?; // io::Error -> AppError::Io
    parse_reading(&buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FailingReader;
    impl Read for FailingReader {
        fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::new(
                io::ErrorKind::ConnectionReset,
                "peer hung up",
            ))
        }
    }

    #[test]
    fn parses_valid_reading() {
        let r = parse_reading(b"sensor=42;value=-3.5").unwrap();
        assert_eq!(
            r,
            Reading {
                sensor: 42,
                value: -3.5
            }
        );
        let r = parse_reading(b"  sensor=0;value=1e3\n").unwrap();
        assert_eq!(
            r,
            Reading {
                sensor: 0,
                value: 1000.0
            }
        );
    }

    #[test]
    fn invalid_utf8() {
        let err = parse_reading(&[b's', 0xff, 0xfe]).unwrap_err();
        assert!(matches!(err, AppError::Utf8(_)));
        assert_eq!(err.to_string(), "input is not valid UTF-8");
        assert!(err.source().unwrap().is::<Utf8Error>());
    }

    #[test]
    fn bad_sensor_id_wraps_parse_int_error() {
        let err = parse_reading(b"sensor=-1;value=2").unwrap_err();
        assert!(matches!(err, AppError::SensorId(_)));
        assert_eq!(err.to_string(), "invalid sensor id");
        let src = err.source().expect("must expose the cause");
        assert_eq!(src.to_string(), "invalid digit found in string");
        assert!(src.downcast_ref::<ParseIntError>().is_some());
    }

    #[test]
    fn bad_value_wraps_parse_float_error() {
        let err = parse_reading(b"sensor=1;value=hot").unwrap_err();
        assert!(matches!(err, AppError::Value(_)));
        assert_eq!(err.to_string(), "invalid sensor value");
        assert_eq!(err.source().unwrap().to_string(), "invalid float literal");
    }

    #[test]
    fn missing_fields() {
        let err = parse_reading(b"sensor=1").unwrap_err();
        assert!(matches!(err, AppError::Missing("value")));
        assert_eq!(err.to_string(), "missing field 'value'");
        assert!(err.source().is_none());

        let err = parse_reading(b"id=1;value=2").unwrap_err();
        assert!(matches!(err, AppError::Missing("sensor")));

        let err = parse_reading(b"sensor=1;val=2").unwrap_err();
        assert!(matches!(err, AppError::Missing("value")));
    }

    #[test]
    fn read_reading_from_slice() {
        let input: &[u8] = b"sensor=7;value=0.25";
        assert_eq!(
            read_reading(input).unwrap(),
            Reading {
                sensor: 7,
                value: 0.25
            }
        );
    }

    #[test]
    fn read_reading_io_error_is_wrapped() {
        let err = read_reading(FailingReader).unwrap_err();
        assert!(matches!(err, AppError::Io(_)));
        assert_eq!(err.to_string(), "I/O error while reading input");
        let io_err = err.source().unwrap().downcast_ref::<io::Error>().unwrap();
        assert_eq!(io_err.kind(), io::ErrorKind::ConnectionReset);
    }

    #[test]
    fn question_mark_uses_from() {
        // If this compiles, the From impls exist.
        fn via_q() -> Result<u32, AppError> {
            Ok("12".parse::<u32>()?)
        }
        assert_eq!(via_q().unwrap(), 12);
        let e: AppError = io::Error::other("x").into();
        assert!(matches!(e, AppError::Io(_)));
    }
}
