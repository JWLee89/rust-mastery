//! # ex07 — `#[must_use]`: make ignoring a result a warning
//!
//! **Difficulty:** ★★
//!
//! **Goal:** implement an immutable `Version` whose `bump_*` methods return a new value, and a
//! `Transaction` that only takes effect when `commit`ted. Then put `#[must_use]` (with a
//! *message*) where forgetting the return value is almost certainly a bug:
//!
//! * on each `bump_*` method: `v.bump_minor();` alone silently does nothing;
//! * on the `Transaction` **type**: creating one and dropping it rolls everything back.
//!
//! The tests cannot see attributes, so check yourself: in a scratch test write
//! `v.bump_minor();` and `Transaction::begin(&mut log);` and confirm `cargo build` warns
//! `unused return value of ... that must be used` / `unused ... that must be used`.
//! `broken/b01_ignored_must_use.rs` shows the same lint escalated to an error.
//!
//! **Concepts:** `#[must_use]` on fns vs types, messages, clippy `double_must_use` (a bare
//! `#[must_use]` on a fn returning a `#[must_use]` type is redundant), clippy pedantic
//! `must_use_candidate` and `return_self_not_must_use`, `Result` is already `#[must_use]`,
//! RAII rollback by "do nothing until commit".
//!
//! **Hints (progressive):**
//! 1. `Version` is `Copy`; `bump_minor(self) -> Self` resets `patch` to 0.
//! 2. `Version::parse("1.2.3")`: `splitn(3, '.')`, parse each part, reject extra parts/empties.
//! 3. `Transaction` borrows the log mutably and buffers writes in its own `Vec`; `commit(self)`
//!    appends the buffer to the log (`Vec::append`) and returns how many entries were written.
//!    Dropping without committing just drops the buffer: that *is* the rollback.
//!
//! **Run:** `cargo test -p m14-exercises ex07`

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        todo!()
    }

    /// Returns `None` for anything that isn't exactly `MAJOR.MINOR.PATCH` with u32 parts.
    /// `Option` is not `#[must_use]` itself, so the attribute on the fn earns its keep.
    pub fn parse(s: &str) -> Option<Self> {
        todo!()
    }

    pub const fn bump_major(self) -> Self {
        todo!()
    }

    pub const fn bump_minor(self) -> Self {
        todo!()
    }

    pub const fn bump_patch(self) -> Self {
        todo!()
    }

    /// SemVer compatibility for caret requirements: same major (and for 0.x, same minor).
    pub const fn is_compatible_with(self, other: Version) -> bool {
        todo!()
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// TODO: decide where `#[must_use]` belongs on this type and its constructor.
#[derive(Debug)]
pub struct Transaction<'a> {
    log: &'a mut Vec<String>,
    pending: Vec<String>,
}

impl<'a> Transaction<'a> {
    pub fn begin(log: &'a mut Vec<String>) -> Self {
        todo!()
    }

    pub fn write(&mut self, entry: impl Into<String>) {
        todo!()
    }

    pub fn pending(&self) -> usize {
        todo!()
    }

    /// Consumes the transaction, so it can't be committed twice or written to afterwards.
    pub fn commit(mut self) -> usize {
        todo!()
    }

    /// Explicit rollback reads better than `drop(tx)` at call sites.
    pub fn rollback(self) {
        todo!()
    }
}

/// `Result` is `#[must_use]` already, so callers get a warning for `withdraw(..);` for free.
pub fn withdraw(balance: u64, amount: u64) -> Result<u64, String> {
    todo!()
}

#[cfg(test)]
mod tests {
    #![deny(unused_must_use)] // the tests themselves must not ignore anything
    use super::*;

    #[test]
    fn bumps_return_new_values() {
        let v = Version::new(1, 4, 2);
        assert_eq!(v.bump_patch(), Version::new(1, 4, 3));
        assert_eq!(v.bump_minor(), Version::new(1, 5, 0));
        assert_eq!(v.bump_major(), Version::new(2, 0, 0));
        assert_eq!(v, Version::new(1, 4, 2), "original unchanged");
    }

    #[test]
    fn parse_and_display() {
        assert_eq!(Version::parse("0.12.3"), Some(Version::new(0, 12, 3)));
        for bad in [
            "", "1", "1.2", "1.2.3.4", "1..3", "a.b.c", "1.2.-3", " 1.2.3",
        ] {
            assert_eq!(Version::parse(bad), None, "input {bad:?}");
        }
        assert_eq!(Version::new(10, 0, 1).to_string(), "10.0.1");
    }

    #[test]
    fn ordering_is_semver_ordering() {
        let mut vs = [
            Version::new(1, 10, 0),
            Version::new(1, 2, 0),
            Version::new(0, 9, 9),
        ];
        vs.sort();
        assert_eq!(vs[0], Version::new(0, 9, 9));
        assert_eq!(vs[2], Version::new(1, 10, 0));
    }

    #[test]
    fn caret_compatibility() {
        let v = Version::new(1, 2, 3);
        assert!(v.is_compatible_with(Version::new(1, 9, 0)));
        assert!(!v.is_compatible_with(Version::new(2, 0, 0)));
        let z = Version::new(0, 3, 1);
        assert!(z.is_compatible_with(Version::new(0, 3, 9)));
        assert!(!z.is_compatible_with(Version::new(0, 4, 0)));
    }

    #[test]
    fn commit_applies_writes() {
        let mut log = vec!["init".to_string()];
        let mut tx = Transaction::begin(&mut log);
        tx.write("a");
        tx.write(String::from("b"));
        assert_eq!(tx.pending(), 2);
        assert_eq!(tx.commit(), 2);
        assert_eq!(log, ["init", "a", "b"]);
    }

    #[test]
    fn drop_or_rollback_discards_writes() {
        let mut log = Vec::new();
        {
            let mut tx = Transaction::begin(&mut log);
            tx.write("lost");
        } // dropped here
        let mut tx = Transaction::begin(&mut log);
        tx.write("also lost");
        tx.rollback();
        assert!(log.is_empty());
    }

    #[test]
    fn withdraw_result() {
        assert_eq!(withdraw(10, 3), Ok(7));
        assert_eq!(
            withdraw(1, 3),
            Err("insufficient funds: balance 1, requested 3".to_string())
        );
    }
}
