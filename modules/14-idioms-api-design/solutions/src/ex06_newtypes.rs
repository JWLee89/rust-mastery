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
        match self {
            PortError::Zero => f.write_str("port must be between 1 and 65535, got 0"),
            // Don't repeat the source's message in Display; expose it via `source()` instead.
            PortError::Invalid(_) => f.write_str("port is not a number in 1..=65535"),
        }
    }
}

impl Error for PortError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            PortError::Zero => None,
            PortError::Invalid(e) => Some(e),
        }
    }
}

impl Port {
    pub fn new(n: u16) -> Result<Self, PortError> {
        NonZeroU16::new(n).map(Port).ok_or(PortError::Zero)
    }

    pub const fn get(self) -> u16 {
        self.0.get()
    }

    /// Ports below 1024 need privileges on Unix.
    pub const fn is_privileged(self) -> bool {
        self.get() < 1024
    }
}

impl TryFrom<u16> for Port {
    type Error = PortError;
    fn try_from(n: u16) -> Result<Self, Self::Error> {
        Port::new(n)
    }
}

impl From<Port> for u16 {
    fn from(p: Port) -> u16 {
        p.get()
    }
}

impl FromStr for Port {
    type Err = PortError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let n: u16 = s.trim().parse().map_err(PortError::Invalid)?;
        Port::new(n)
    }
}

impl fmt::Display for Port {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.get(), f)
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
        let msg = match self {
            EmailError::Whitespace => "email must not contain whitespace",
            EmailError::MissingAt => "email is missing '@'",
            EmailError::MultipleAt => "email contains more than one '@'",
            EmailError::EmptyLocal => "email has an empty local part",
            EmailError::LocalTooLong => "email local part is longer than 64 bytes",
            EmailError::InvalidDomain => "email domain is invalid",
        };
        f.write_str(msg)
    }
}

impl Error for EmailError {}

impl Email {
    /// Takes `impl Into<String>` so an owned String is reused as the storage (no copy).
    pub fn parse(input: impl Into<String>) -> Result<Self, EmailError> {
        let mut raw = input.into();
        if raw.chars().any(char::is_whitespace) {
            return Err(EmailError::Whitespace);
        }
        let at = raw.find('@').ok_or(EmailError::MissingAt)?;
        if raw[at + 1..].contains('@') {
            return Err(EmailError::MultipleAt);
        }
        if at == 0 {
            return Err(EmailError::EmptyLocal);
        }
        if at > 64 {
            return Err(EmailError::LocalTooLong);
        }
        let domain = &raw[at + 1..];
        let labels_ok = domain.split('.').all(|l| !l.is_empty());
        if !labels_ok || domain.split('.').count() < 2 {
            return Err(EmailError::InvalidDomain);
        }
        // Normalize in place: ASCII lowercase never changes byte length, so `at` stays valid.
        raw[at + 1..].make_ascii_lowercase();
        Ok(Email { raw, at })
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }

    pub fn local_part(&self) -> &str {
        &self.raw[..self.at]
    }

    pub fn domain(&self) -> &str {
        &self.raw[self.at + 1..]
    }

    pub fn into_inner(self) -> String {
        self.raw
    }
}

impl FromStr for Email {
    type Err = EmailError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Email::parse(s)
    }
}

impl TryFrom<String> for Email {
    type Error = EmailError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Email::parse(s)
    }
}

impl TryFrom<&str> for Email {
    type Error = EmailError;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        Email::parse(s)
    }
}

impl AsRef<str> for Email {
    fn as_ref(&self) -> &str {
        &self.raw
    }
}

impl fmt::Display for Email {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

/// Downstream code takes the *proof*, not a string. No re-validation, no error path.
pub fn listen_addr(host: &str, port: Port) -> String {
    format!("{host}:{port}")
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
