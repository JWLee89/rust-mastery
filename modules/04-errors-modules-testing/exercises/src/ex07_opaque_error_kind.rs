//! # ex07 — An opaque error struct with `kind()` (★★★)
//!
//! **Goal:** design a library error the way `std::io::Error` does it: an
//! *opaque* struct (private fields, free to evolve) plus a public,
//! `#[non_exhaustive]` `ErrorKind` enum callers can match on. Keep the error
//! **one pointer wide** so `Result<T, StoreError>` stays small on the hot path.
//!
//! **Concepts:** opaque errors, `#[non_exhaustive]`, builder-style
//! constructors, optional boxed source, `size_of` of `Result`, boxing the
//! cold path, `FromStr` with bounds on `T::Err`.
//!
//! **Requirements:**
//! * `size_of::<StoreError>() == size_of::<usize>()` (hint: `Box<Inner>`).
//! * `Display`: the kind's message, plus ` (key `k`)` if a key is attached.
//!   Kind messages: `not found`, `permission denied`, `invalid input`, `other error`.
//! * `source()` returns the attached source error, if any.
//! * `Store::get` -> `NotFound` (with key); `Store::set` -> `PermissionDenied`
//!   when read-only, `InvalidInput` for an empty key (no key attached);
//!   `Store::get_parsed` -> `NotFound`, or `InvalidInput` with key + source.
//!
//! **Hints:**
//! 1. `struct StoreError { inner: Box<Inner> }` where `Inner` holds kind, key, source.
//! 2. `with_key(self, ..) -> Self` and `with_source(self, ..) -> Self` mutate
//!    `self.inner` and return `self`.
//! 3. In `source()`, `self.inner.source.as_deref()` gives
//!    `Option<&(dyn Error + Send + Sync)>`; map it to `&(dyn Error + 'static)`
//!    (a coercion: `.map(|e| e as &(dyn Error + 'static))`).
//!
//! **Run:** `cargo test -p m04-exercises ex07`

use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::str::FromStr;

/// What category of failure occurred. `#[non_exhaustive]` means downstream
/// crates must include a `_ =>` arm, so adding a kind is not a breaking change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    NotFound,
    PermissionDenied,
    InvalidInput,
    Other,
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

#[derive(Debug)]
struct Inner {
    kind: ErrorKind,
    key: Option<String>,
    source: Option<Box<dyn Error + Send + Sync>>,
}

/// The store's error type. Fields are private: we can add context later
/// without breaking anyone.
#[derive(Debug)]
pub struct StoreError {
    // Why Box: errors are the *cold* path. Boxing keeps `StoreError` 8 bytes,
    // so `Result<&str, StoreError>` is 16 bytes instead of ~64. Every function
    // returning `Result<_, StoreError>` moves less data on success.
    inner: Box<Inner>,
}

impl StoreError {
    pub fn new(kind: ErrorKind) -> Self {
        todo!()
    }

    /// Attach the key involved (builder style: consumes and returns `self`).
    #[must_use]
    pub fn with_key(mut self, key: impl Into<String>) -> Self {
        todo!()
    }

    /// Attach an underlying cause.
    #[must_use]
    pub fn with_source(mut self, source: impl Into<Box<dyn Error + Send + Sync>>) -> Self {
        todo!()
    }

    pub fn kind(&self) -> ErrorKind {
        todo!()
    }

    pub fn key(&self) -> Option<&str> {
        todo!()
    }
}

impl From<ErrorKind> for StoreError {
    fn from(kind: ErrorKind) -> Self {
        todo!()
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        todo!()
    }
}

#[derive(Debug, Default)]
pub struct Store {
    map: HashMap<String, String>,
    read_only: bool,
}

impl Store {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn read_only(mut self) -> Self {
        self.read_only = true;
        self
    }

    /// # Errors
    /// `NotFound` with the key attached.
    pub fn get(&self, key: &str) -> Result<&str, StoreError> {
        todo!()
    }

    /// # Errors
    /// `PermissionDenied` (with key) if read-only; `InvalidInput` if `key` is empty.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
        todo!()
    }

    /// Get and parse a value.
    ///
    /// # Errors
    /// `NotFound`, or `InvalidInput` with key and the parse error as source.
    pub fn get_parsed<T>(&self, key: &str) -> Result<T, StoreError>
    where
        T: FromStr,
        T::Err: Error + Send + Sync + 'static,
    {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn error_is_one_pointer_wide() {
        assert_eq!(size_of::<StoreError>(), size_of::<usize>());
        // niche optimization: Box is non-null, so Result<(), StoreError> needs
        // no extra tag.
        assert_eq!(size_of::<Result<(), StoreError>>(), size_of::<usize>());
    }

    #[test]
    fn get_existing() {
        let mut s = Store::new();
        s.set("name", "ferris").unwrap();
        assert_eq!(s.get("name").unwrap(), "ferris");
    }

    #[test]
    fn get_missing_is_not_found_with_key() {
        let s = Store::new();
        let err = s.get("nope").unwrap_err();
        assert_eq!(err.kind(), ErrorKind::NotFound);
        assert_eq!(err.key(), Some("nope"));
        assert_eq!(err.to_string(), "not found (key `nope`)");
        assert!(err.source().is_none());
    }

    #[test]
    fn read_only_store_rejects_writes() {
        let mut s = Store::new().read_only();
        let err = s.set("k", "v").unwrap_err();
        assert_eq!(err.kind(), ErrorKind::PermissionDenied);
        assert_eq!(err.to_string(), "permission denied (key `k`)");
    }

    #[test]
    fn empty_key_is_invalid_input_without_key() {
        let mut s = Store::new();
        let err = s.set("", "v").unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert_eq!(err.key(), None);
        assert_eq!(err.to_string(), "invalid input");
    }

    #[test]
    fn get_parsed_ok() {
        let mut s = Store::new();
        s.set("port", "8080").unwrap();
        s.set("ratio", "0.5").unwrap();
        assert_eq!(s.get_parsed::<u16>("port").unwrap(), 8080);
        assert_eq!(s.get_parsed::<f32>("ratio").unwrap(), 0.5);
    }

    #[test]
    fn get_parsed_wraps_source() {
        let mut s = Store::new();
        s.set("port", "eighty").unwrap();
        let err = s.get_parsed::<u16>("port").unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert_eq!(err.to_string(), "invalid input (key `port`)");
        let src = err.source().expect("parse error attached");
        assert_eq!(src.to_string(), "invalid digit found in string");
        assert!(src.is::<std::num::ParseIntError>());
    }

    #[test]
    fn get_parsed_missing() {
        let s = Store::new();
        let err = s.get_parsed::<u16>("port").unwrap_err();
        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[test]
    fn with_source_accepts_strings() {
        let err = StoreError::new(ErrorKind::Other).with_source("disk on fire");
        assert_eq!(err.to_string(), "other error");
        assert_eq!(err.source().unwrap().to_string(), "disk on fire");
    }

    #[test]
    fn kind_display() {
        assert_eq!(ErrorKind::NotFound.to_string(), "not found");
        assert_eq!(ErrorKind::PermissionDenied.to_string(), "permission denied");
        assert_eq!(ErrorKind::InvalidInput.to_string(), "invalid input");
        assert_eq!(ErrorKind::Other.to_string(), "other error");
    }

    #[test]
    fn from_kind() {
        let e: StoreError = ErrorKind::Other.into();
        assert_eq!(e.kind(), ErrorKind::Other);
        fn assert_traits<T: Error + Send + Sync + 'static>() {}
        assert_traits::<StoreError>();
    }
}
