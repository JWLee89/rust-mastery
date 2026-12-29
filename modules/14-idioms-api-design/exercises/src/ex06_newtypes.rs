//! # ex06 — Parse, don't validate: `Port` and `Email`
//!
//! **Difficulty:** ★★
//!
//! **Goal:** build two newtypes whose *existence* proves validity. Once you hold a `Port`, it is
//! in `1..=65535`; once you hold an `Email`, it has passed the checks below. Functions downstream
//! take `Port`/`&Email` and never re-check.
//!
//! **Rules for `Email`** (deliberately simplified, not RFC 5322), checked in this order:
//! 1. contains any whitespace -> `EmailError::Whitespace`
//! 2. no `@` -> `MissingAt`; more than one `@` -> `MultipleAt`
//! 3. local part (before `@`) empty -> `EmptyLocal`; longer than 64 bytes -> `LocalTooLong`
//! 4. domain must have at least two non-empty dot-separated labels (`a.b`), else `InvalidDomain`
//!
//! The domain is lower-cased when stored (normalization happens at the boundary, once).
//!
//! **Concepts:** private fields + smart constructor, `TryFrom`/`FromStr`, `NonZeroU16` niche
//! (`Option<Port>` is still 2 bytes), storing a precomputed index so accessors are free,
//! `AsRef<str>`/`Display`, error enums wrapping a source error.
//!
//! **Hints (progressive):**
//! 1. `Port(NonZeroU16)`; `NonZeroU16::new(n).ok_or(PortError::Zero)`.
//! 2. `FromStr for Port`: `s.parse::<u16>().map_err(PortError::Invalid)?` then `Port::new`.
//! 3. `Email { raw: String, at: usize }`: keep the byte index of `@` so `local_part()` and
//!    `domain()` are just slices.
//! 4. `s.matches('@').count()` or `s.split('@')` help with rule 2. `domain.split('.')` with
//!    `.all(|l| !l.is_empty())` and a count >= 2 for rule 4.
//!
//! **Run:** `cargo test -p m14-exercises ex06`

use std::error::Error;
use std::fmt;
use std::num::{NonZeroU16, ParseIntError};
use std::str::FromStr;

// ---------------------------------------------------------------- Port

/// A TCP/UDP port in `1..=65535`. The field is private: the only way in is through validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Port(NonZeroU16);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortError {
    Zero,
    /// Not a number, or out of `u16` range. Keeps the std error as the `source()`.
    Invalid(ParseIntError),
}

impl fmt::Display for PortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl Error for PortError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        todo!()
    }
}

impl Port {
    pub fn new(n: u16) -> Result<Self, PortError> {
        todo!()
    }

    pub const fn get(self) -> u16 {
        todo!()
    }

    /// Ports below 1024 need privileges on Unix.
    pub const fn is_privileged(self) -> bool {
        todo!()
    }
}

impl TryFrom<u16> for Port {
    type Error = PortError;
    fn try_from(n: u16) -> Result<Self, Self::Error> {
        todo!()
    }
}

impl From<Port> for u16 {
    fn from(p: Port) -> u16 {
        todo!()
    }
}

impl FromStr for Port {
    type Err = PortError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}

impl fmt::Display for Port {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

// ---------------------------------------------------------------- Email

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Email {
    raw: String,
    /// Byte index of the single '@'. Invariant: `raw.as_bytes()[at] == b'@'`.
    at: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailError {
    Whitespace,
    MissingAt,
    MultipleAt,
    EmptyLocal,
    LocalTooLong,
    InvalidDomain,
}

impl fmt::Display for EmailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl Error for EmailError {}

impl Email {
    /// Takes `impl Into<String>` so an owned String is reused as the storage (no copy).
    pub fn parse(input: impl Into<String>) -> Result<Self, EmailError> {
        todo!()
    }

    pub fn as_str(&self) -> &str {
        todo!()
    }

    pub fn local_part(&self) -> &str {
        todo!()
    }

    pub fn domain(&self) -> &str {
        todo!()
    }

    pub fn into_inner(self) -> String {
        todo!()
    }
}

impl FromStr for Email {
    type Err = EmailError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}

impl TryFrom<String> for Email {
    type Error = EmailError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        todo!()
    }
}

impl TryFrom<&str> for Email {
    type Error = EmailError;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        todo!()
    }
}

impl AsRef<str> for Email {
    fn as_ref(&self) -> &str {
        todo!()
    }
}

impl fmt::Display for Email {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// Downstream code takes the *proof*, not a string. No re-validation, no error path.
pub fn listen_addr(host: &str, port: Port) -> String {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn port_valid_range() {
        assert_eq!(Port::new(1).unwrap().get(), 1);
        assert_eq!(Port::new(65535).unwrap().get(), 65535);
        assert_eq!(Port::new(0), Err(PortError::Zero));
        assert_eq!(Port::try_from(8080).map(u16::from), Ok(8080));
    }

    #[test]
    fn port_from_str() {
        assert_eq!("443".parse::<Port>().unwrap().get(), 443);
        assert_eq!(" 22 ".parse::<Port>().unwrap().get(), 22);
        assert_eq!("0".parse::<Port>(), Err(PortError::Zero));
        assert!(matches!(
            "65536".parse::<Port>(),
            Err(PortError::Invalid(_))
        ));
        assert!(matches!("-1".parse::<Port>(), Err(PortError::Invalid(_))));
        assert!(matches!("http".parse::<Port>(), Err(PortError::Invalid(_))));
    }

    #[test]
    fn port_error_has_source() {
        let e = "abc".parse::<Port>().unwrap_err();
        assert!(e.source().is_some());
        assert!(PortError::Zero.source().is_none());
        assert_eq!(e.to_string(), "port is not a number in 1..=65535");
    }

    #[test]
    fn port_privileged_and_display() {
        assert!(Port::new(80).unwrap().is_privileged());
        assert!(!Port::new(1024).unwrap().is_privileged());
        assert_eq!(
            listen_addr("0.0.0.0", Port::new(8080).unwrap()),
            "0.0.0.0:8080"
        );
        assert_eq!(format!("{:>6}", Port::new(80).unwrap()), "    80");
    }

    #[test]
    fn port_niche_makes_option_free() {
        assert_eq!(size_of::<Port>(), 2);
        assert_eq!(size_of::<Option<Port>>(), 2);
    }

    #[test]
    fn email_accepts_and_normalizes_domain() {
        let e = Email::parse("Ada.Lovelace@Example.COM").unwrap();
        assert_eq!(e.as_str(), "Ada.Lovelace@example.com");
        assert_eq!(e.local_part(), "Ada.Lovelace");
        assert_eq!(e.domain(), "example.com");
        assert_eq!(e.to_string(), "Ada.Lovelace@example.com");
        assert_eq!(e.as_ref(), "Ada.Lovelace@example.com");
    }

    #[test]
    fn email_reuses_owned_buffer() {
        let s = String::from("me@x.io");
        let ptr = s.as_ptr();
        let e = Email::try_from(s).unwrap();
        let inner = e.into_inner();
        assert_eq!(inner.as_ptr(), ptr);
    }

    #[test]
    fn email_errors_in_documented_order() {
        let long_local = format!("{}@x.io", "a".repeat(65));
        let ok_local = format!("{}@x.io", "a".repeat(64));
        let cases: &[(&str, EmailError)] = &[
            ("a b@x.io", EmailError::Whitespace),
            ("a@b@c.io", EmailError::MultipleAt),
            ("plainaddress", EmailError::MissingAt),
            ("", EmailError::MissingAt),
            ("@x.io", EmailError::EmptyLocal),
            (&long_local, EmailError::LocalTooLong),
            ("a@localhost", EmailError::InvalidDomain),
            ("a@.io", EmailError::InvalidDomain),
            ("a@x.", EmailError::InvalidDomain),
            ("a@x..io", EmailError::InvalidDomain),
            ("a@", EmailError::InvalidDomain),
            ("\t@x.io", EmailError::Whitespace),
        ];
        for (input, want) in cases {
            assert_eq!(
                Email::parse(*input).as_ref().err(),
                Some(want),
                "input {input:?}"
            );
        }
        assert!(Email::parse(ok_local).is_ok());
    }

    #[test]
    fn email_parse_via_traits() {
        let e: Email = "x@y.z".parse().unwrap();
        let f = Email::try_from("x@Y.Z").unwrap();
        assert_eq!(e, f, "normalization makes these equal");
        assert_eq!("bad".parse::<Email>(), Err(EmailError::MissingAt));
    }
}
