//! # ex14 — Documentation and doc tests: a semver `Version` (★★)
//!
//! **Goal:** implement a small, *well-documented* semantic-version type. The
//! `# Examples` sections below are **doc tests**: `cargo test` compiles and
//! runs every fenced Rust block in a `///` comment as its own little program
//! that links against this crate as an *external* user would.
//!
//! **Concepts:** `///` vs `//!`, the standard doc sections (`# Examples`,
//! `# Errors`, `# Panics`), intra-doc links (`` [`Version::parse`] ``),
//! hidden doc-test lines (`# `), `?` in doc tests, `should_panic` and
//! `compile_fail` doc-test attributes, derive(`Ord`) and field order, Cargo's
//! caret (`^`) compatibility rules.
//!
//! **Parsing rules** for `"MAJOR.MINOR.PATCH"` (checked in this order):
//! 1. empty string -> `VersionError::Empty`
//! 2. not exactly 3 `.`-separated parts -> `WrongPartCount(n)`
//! 3. for each part, left to right: empty or any non-ASCII-digit char ->
//!    `NotNumeric { part }`; more than one digit and starts with `0` ->
//!    `LeadingZero { part }`; doesn't fit `u64` -> `TooLarge { part, source }`.
//!
//! **Hints:**
//! 1. `s.split('.').count()` first, then parse — no `Vec` needed.
//! 2. Why check digits yourself? `"+1".parse::<u64>()` is `Ok(1)`!
//! 3. `#[derive(PartialOrd, Ord)]` compares fields *in declaration order* —
//!    exactly semver precedence for `major, minor, patch`.
//! 4. Caret rules: `^1.2.3` = `>=1.2.3, <2.0.0`; `^0.2.3` = `>=0.2.3, <0.3.0`;
//!    `^0.0.3` = `>=0.0.3, <0.0.4`. The left-most non-zero part must match.
//!
//! **Extra task (not auto-checked):** `Version::bump` has a one-line doc. Give
//! it a full doc comment with an `# Examples` doc test, then run
//! `cargo doc -p m04-exercises --open` and admire the result.
//!
//! **Run:** `cargo test -p m04-exercises ex14` (unit *and* doc tests) or only
//! the doc tests: `cargo test -p m04-exercises --doc`

use std::error::Error;
use std::fmt;
use std::num::ParseIntError;
use std::str::FromStr;

/// One of the three numeric components of a [`Version`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Major,
    Minor,
    Patch,
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Part::Major => "major",
            Part::Minor => "minor",
            Part::Patch => "patch",
        })
    }
}

/// Why parsing a [`Version`] failed. Returned by [`Version::parse`] and by
/// `str::parse::<Version>()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionError {
    Empty,
    WrongPartCount(usize),
    NotNumeric { part: Part },
    LeadingZero { part: Part },
    TooLarge { part: Part, source: ParseIntError },
}

impl fmt::Display for VersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VersionError::Empty => f.write_str("empty version string"),
            VersionError::WrongPartCount(n) => write!(
                f,
                "expected 3 dot-separated parts (major.minor.patch), found {n}"
            ),
            VersionError::NotNumeric { part } => {
                write!(
                    f,
                    "{part} version must be a non-empty string of ASCII digits"
                )
            }
            VersionError::LeadingZero { part } => {
                write!(f, "{part} version must not have leading zeros")
            }
            // The ParseIntError is exposed via `source()`, not repeated here.
            VersionError::TooLarge { part, .. } => write!(f, "{part} version does not fit in u64"),
        }
    }
}

impl Error for VersionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            VersionError::TooLarge { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// A semantic version `MAJOR.MINOR.PATCH` (no pre-release or build metadata).
///
/// Versions are ordered by precedence:
///
/// ```
/// use m04_solutions::ex14_doc_tests::Version;
///
/// assert!(Version::new(1, 2, 3) < Version::new(1, 10, 0));
/// assert!(Version::new(0, 9, 9) < Version::new(1, 0, 0));
/// ```
///
/// Fields are private, so every `Version` in existence went through a
/// constructor. This does **not** compile outside the crate:
///
/// ```compile_fail
/// use m04_solutions::ex14_doc_tests::Version;
///
/// let v = Version { major: 1, minor: 0, patch: 0 }; // error[E0451]: private fields
/// ```
// Field order matters: derived `Ord` is lexicographic in declaration order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
}

impl Version {
    /// Create a version from its parts. `const`, so it works in constants:
    ///
    /// ```
    /// use m04_solutions::ex14_doc_tests::Version;
    ///
    /// const MSRV: Version = Version::new(1, 85, 0);
    /// assert_eq!(MSRV.to_string(), "1.85.0");
    /// ```
    pub const fn new(major: u64, minor: u64, patch: u64) -> Version {
        Version {
            major,
            minor,
            patch,
        }
    }

    pub const fn major(&self) -> u64 {
        self.major
    }

    pub const fn minor(&self) -> u64 {
        self.minor
    }

    pub const fn patch(&self) -> u64 {
        self.patch
    }

    /// Parse `"MAJOR.MINOR.PATCH"`. Same as `s.parse::<Version>()`.
    ///
    /// # Errors
    ///
    /// Returns a [`VersionError`] describing the *first* problem found; see the
    /// module docs for the order of checks.
    ///
    /// # Examples
    ///
    /// Doc tests can use `?` if the block ends with an `Ok` whose error type is
    /// spelled out (the turbofish is needed for inference):
    ///
    /// ```
    /// use m04_solutions::ex14_doc_tests::Version;
    ///
    /// let v = Version::parse("1.4.2")?;
    /// assert_eq!((v.major(), v.minor(), v.patch()), (1, 4, 2));
    /// # Ok::<(), m04_solutions::ex14_doc_tests::VersionError>(())
    /// ```
    ///
    /// Lines starting with `# ` are compiled but hidden from the rendered docs,
    /// which is handy for boilerplate like a `main` that returns `Result`:
    ///
    /// ```
    /// # use std::error::Error;
    /// # fn main() -> Result<(), Box<dyn Error>> {
    /// use m04_solutions::ex14_doc_tests::{Part, Version, VersionError};
    ///
    /// let err = Version::parse("1.02.3").unwrap_err();
    /// assert_eq!(err, VersionError::LeadingZero { part: Part::Minor });
    /// assert_eq!(err.to_string(), "minor version must not have leading zeros");
    /// # Ok(())
    /// # }
    /// ```
    pub fn parse(s: &str) -> Result<Version, VersionError> {
        if s.is_empty() {
            return Err(VersionError::Empty);
        }
        // `count()` walks the string once without allocating; it lets us report
        // the exact number of parts the user wrote.
        let count = s.split('.').count();
        if count != 3 {
            return Err(VersionError::WrongPartCount(count));
        }
        let mut nums = [0u64; 3];
        let parts = [Part::Major, Part::Minor, Part::Patch];
        for ((text, part), slot) in s.split('.').zip(parts).zip(&mut nums) {
            *slot = parse_part(text, part)?;
        }
        let [major, minor, patch] = nums;
        Ok(Version {
            major,
            minor,
            patch,
        })
    }

    /// Return the next version after a change of the given kind.
    #[must_use = "bump returns a new Version; it does not modify self"]
    pub fn bump(self, part: Part) -> Version {
        // Saturating: a u64 version component will never realistically
        // overflow, and a panic in a version bump would be absurd.
        match part {
            Part::Major => Version::new(self.major.saturating_add(1), 0, 0),
            Part::Minor => Version::new(self.major, self.minor.saturating_add(1), 0),
            Part::Patch => Version::new(self.major, self.minor, self.patch.saturating_add(1)),
        }
    }

    /// Does `candidate` satisfy the Cargo requirement `^self` (which is what a
    /// plain `dep = "1.2.3"` in `Cargo.toml` means)?
    ///
    /// The left-most **non-zero** component must match exactly, and
    /// `candidate >= self`:
    ///
    /// ```
    /// use m04_solutions::ex14_doc_tests::Version;
    ///
    /// let req = Version::new(1, 2, 3);
    /// assert!(req.caret_matches(Version::new(1, 9, 0)));
    /// assert!(!req.caret_matches(Version::new(2, 0, 0))); // major bump = breaking
    /// assert!(!req.caret_matches(Version::new(1, 2, 2))); // older than required
    ///
    /// // In 0.x, the *minor* number is the breaking-change number:
    /// let req = Version::new(0, 2, 3);
    /// assert!(req.caret_matches(Version::new(0, 2, 9)));
    /// assert!(!req.caret_matches(Version::new(0, 3, 0)));
    /// ```
    pub fn caret_matches(&self, candidate: Version) -> bool {
        if candidate < *self {
            return false;
        }
        if self.major > 0 {
            candidate.major == self.major
        } else if self.minor > 0 {
            candidate.major == 0 && candidate.minor == self.minor
        } else {
            candidate.major == 0 && candidate.minor == 0 && candidate.patch == self.patch
        }
    }

    /// Parse a version written as a literal in the source code, where an
    /// invalid string is a *programmer bug*, not a runtime condition.
    ///
    /// # Panics
    ///
    /// Panics with `invalid version literal "<s>": <error>` if `s` is not a
    /// valid version. A doc test can *expect* a panic with `should_panic`:
    ///
    /// ```should_panic
    /// use m04_solutions::ex14_doc_tests::Version;
    ///
    /// let v = Version::from_literal("1.2"); // only two parts -> panic
    /// ```
    #[track_caller]
    pub fn from_literal(s: &str) -> Version {
        // `unwrap_or_else(|e| panic!(..))` instead of `expect`: the message
        // needs to include runtime data (`s` and the error).
        Version::parse(s).unwrap_or_else(|e| panic!("invalid version literal {s:?}: {e}"))
    }

    /// The version as a `[major, minor, patch]` array.
    pub const fn to_array(self) -> [u64; 3] {
        [self.major, self.minor, self.patch]
    }
}

fn parse_part(text: &str, part: Part) -> Result<u64, VersionError> {
    // `is_empty()` must be checked explicitly: `all` on an empty iterator is true.
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(VersionError::NotNumeric { part });
    }
    if text.len() > 1 && text.starts_with('0') {
        return Err(VersionError::LeadingZero { part });
    }
    // Only overflow can fail now; keep the std error as the source.
    text.parse()
        .map_err(|source| VersionError::TooLarge { part, source })
}

impl FromStr for Version {
    type Err = VersionError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Version::parse(s)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

// Alternative approaches:
// * The `semver` crate is what Cargo itself uses: it adds pre-release
//   (`1.0.0-alpha.1`) and build metadata, and full `VersionReq` parsing.
// * `parse` could collect into a `Vec<&str>` and match on its length — simpler
//   to read, but it allocates on every call.

#[cfg(test)]
mod tests {
    use super::*;

    fn v(major: u64, minor: u64, patch: u64) -> Version {
        Version::new(major, minor, patch)
    }

    #[test]
    fn parse_valid() {
        assert_eq!(Version::parse("1.2.3"), Ok(v(1, 2, 3)));
        assert_eq!(Version::parse("0.0.0"), Ok(v(0, 0, 0)));
        assert_eq!(Version::parse("10.20.30"), Ok(v(10, 20, 30)));
        assert_eq!("4.5.6".parse::<Version>(), Ok(v(4, 5, 6)));
        let max = format!("{0}.{0}.{0}", u64::MAX);
        assert_eq!(Version::parse(&max), Ok(v(u64::MAX, u64::MAX, u64::MAX)));
    }

    #[test]
    fn parse_shape_errors() {
        assert_eq!(Version::parse(""), Err(VersionError::Empty));
        assert_eq!(Version::parse("1.2"), Err(VersionError::WrongPartCount(2)));
        assert_eq!(Version::parse("1"), Err(VersionError::WrongPartCount(1)));
        assert_eq!(
            Version::parse("1.2.3.4"),
            Err(VersionError::WrongPartCount(4))
        );
        assert_eq!(Version::parse("..."), Err(VersionError::WrongPartCount(4)));
    }

    #[test]
    fn parse_part_errors_in_order() {
        use Part::*;
        assert_eq!(
            Version::parse("a.2.3"),
            Err(VersionError::NotNumeric { part: Major })
        );
        assert_eq!(
            Version::parse("1..3"),
            Err(VersionError::NotNumeric { part: Minor })
        );
        assert_eq!(
            Version::parse("1.2.+3"),
            Err(VersionError::NotNumeric { part: Patch })
        );
        assert_eq!(
            Version::parse(" 1.2.3"),
            Err(VersionError::NotNumeric { part: Major })
        );
        assert_eq!(
            Version::parse("1.2.3-beta"),
            Err(VersionError::NotNumeric { part: Patch })
        );
        assert_eq!(
            Version::parse("01.2.3"),
            Err(VersionError::LeadingZero { part: Major })
        );
        assert_eq!(
            Version::parse("1.2.00"),
            Err(VersionError::LeadingZero { part: Patch })
        );
        // the first bad part wins
        assert_eq!(
            Version::parse("01.x.3"),
            Err(VersionError::LeadingZero { part: Major })
        );
    }

    #[test]
    fn parse_too_large_keeps_source() {
        let err = Version::parse("1.18446744073709551616.0").unwrap_err();
        assert!(matches!(
            err,
            VersionError::TooLarge {
                part: Part::Minor,
                ..
            }
        ));
        assert_eq!(err.to_string(), "minor version does not fit in u64");
        let source = err.source().expect("TooLarge must have a source");
        assert_eq!(source.to_string(), "number too large to fit in target type");
    }

    #[test]
    fn error_messages() {
        assert_eq!(VersionError::Empty.to_string(), "empty version string");
        assert_eq!(
            VersionError::WrongPartCount(2).to_string(),
            "expected 3 dot-separated parts (major.minor.patch), found 2"
        );
        assert_eq!(
            VersionError::NotNumeric { part: Part::Patch }.to_string(),
            "patch version must be a non-empty string of ASCII digits"
        );
        assert!(VersionError::Empty.source().is_none());
    }

    #[test]
    fn display_roundtrip() {
        for s in ["0.0.0", "1.2.3", "100.0.7"] {
            assert_eq!(Version::parse(s).unwrap().to_string(), s);
        }
    }

    #[test]
    fn ordering_is_semver_precedence() {
        let mut vs = vec![v(1, 10, 0), v(1, 2, 3), v(0, 9, 9), v(1, 2, 10), v(2, 0, 0)];
        vs.sort();
        assert_eq!(
            vs,
            vec![v(0, 9, 9), v(1, 2, 3), v(1, 2, 10), v(1, 10, 0), v(2, 0, 0)]
        );
    }

    #[test]
    fn bump_resets_lower_parts() {
        assert_eq!(v(1, 2, 3).bump(Part::Patch), v(1, 2, 4));
        assert_eq!(v(1, 2, 3).bump(Part::Minor), v(1, 3, 0));
        assert_eq!(v(1, 2, 3).bump(Part::Major), v(2, 0, 0));
        assert_eq!(v(0, 0, u64::MAX).bump(Part::Patch), v(0, 0, u64::MAX));
    }

    #[test]
    fn caret_major_nonzero() {
        let req = v(1, 2, 3);
        assert!(req.caret_matches(v(1, 2, 3)));
        assert!(req.caret_matches(v(1, 2, 4)));
        assert!(req.caret_matches(v(1, 99, 0)));
        assert!(!req.caret_matches(v(1, 2, 2)));
        assert!(!req.caret_matches(v(1, 1, 9)));
        assert!(!req.caret_matches(v(2, 0, 0)));
        assert!(!req.caret_matches(v(0, 9, 9)));
    }

    #[test]
    fn caret_zero_major() {
        let req = v(0, 2, 3);
        assert!(req.caret_matches(v(0, 2, 3)));
        assert!(req.caret_matches(v(0, 2, 100)));
        assert!(!req.caret_matches(v(0, 3, 0)));
        assert!(!req.caret_matches(v(1, 2, 3)));
        assert!(!req.caret_matches(v(0, 2, 2)));
    }

    #[test]
    fn caret_zero_zero() {
        let req = v(0, 0, 3);
        assert!(req.caret_matches(v(0, 0, 3)));
        assert!(!req.caret_matches(v(0, 0, 4)));
        assert!(!req.caret_matches(v(0, 1, 3)));
        assert!(!req.caret_matches(v(0, 0, 2)));
    }

    #[test]
    fn from_literal_ok() {
        assert_eq!(Version::from_literal("3.1.4"), v(3, 1, 4));
    }

    #[test]
    #[should_panic(expected = "invalid version literal \"1.x.0\": minor version must be")]
    fn from_literal_panics_with_context() {
        let _ = Version::from_literal("1.x.0");
    }

    #[test]
    fn accessors_and_array() {
        let x = v(7, 8, 9);
        assert_eq!((x.major(), x.minor(), x.patch()), (7, 8, 9));
        assert_eq!(x.to_array(), [7, 8, 9]);
        assert_eq!(Version::default(), v(0, 0, 0));
    }
}
