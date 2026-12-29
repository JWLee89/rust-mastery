//! # ex05 — a key-value config parser that returns borrowed slices (and borrowed errors)
//!
//! **Difficulty:** ★★
//!
//! **Goal:** parse a simple config format into `Config<'a>` without copying any text. Errors also
//! borrow from the input (`ParseError<'a>`), so they can show the offending line for free.
//!
//! Format, line by line (lines numbered from 1):
//! - surrounding whitespace is ignored; empty lines and lines starting with `#` are skipped;
//! - otherwise the line must contain `=`; split at the FIRST `=` and trim both sides;
//! - an empty key is an error; a key seen twice is an error;
//! - a value wrapped in double quotes (`"..."`, length >= 2) has the quotes stripped (no escapes).
//!
//! **Concepts:** `Result<Config<'_>, ParseError<'_>>`, error types with lifetimes, methods that
//! return `'a` data, returning a borrowing iterator.
//!
//! **Hints:**
//! 1. `input.lines().enumerate()` gives `(index, &'a str)`; line number = index + 1.
//! 2. `str::split_once('=')`, `str::strip_prefix` / `strip_suffix`.
//! 3. Duplicate detection: a linear scan of `entries` is fine for small configs; a
//!    `HashSet<&'a str>` also works — the keys are borrowed too!
//! 4. `get(&self, key: &str) -> Option<&'a str>` — `key` is unrelated to the output.
//!
//! **Run:** `cargo test -p m07-exercises ex05`

use std::collections::HashSet;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError<'a> {
    /// A non-comment line without `=`. `line` is the trimmed line.
    MissingEquals { line_no: usize, line: &'a str },
    /// `= value` with nothing before the `=`.
    EmptyKey { line_no: usize },
    /// The same key appeared on two lines.
    DuplicateKey { line_no: usize, key: &'a str },
}

impl fmt::Display for ParseError<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::MissingEquals { line_no, line } => {
                write!(f, "line {line_no}: expected `key = value`, got {line:?}")
            }
            ParseError::EmptyKey { line_no } => write!(f, "line {line_no}: empty key"),
            ParseError::DuplicateKey { line_no, key } => {
                write!(f, "line {line_no}: duplicate key {key:?}")
            }
        }
    }
}

// `Error` requires `Debug + Display`; no `'static` needed for the impl itself. (Note: you can't
// box a ParseError<'a> into `Box<dyn Error + 'static>` unless 'a = 'static — see ex09.)
impl std::error::Error for ParseError<'_> {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config<'a> {
    entries: Vec<(&'a str, &'a str)>,
}

impl<'a> Config<'a> {
    pub fn get(&self, key: &str) -> Option<&'a str> {
        // `.find` returns `Option<&(&'a str, &'a str)>`; the inner `&'a str`s are Copy.
        self.entries
            .iter()
            .find(|(k, _)| *k == key)
            .map(|&(_, v)| v)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Entries in file order. The iterator borrows `self` (it walks the Vec), the items borrow
    /// the input text. Edition 2024 captures both lifetimes automatically.
    pub fn iter(&self) -> impl Iterator<Item = (&'a str, &'a str)> {
        self.entries.iter().copied()
    }
}

pub fn parse(input: &str) -> Result<Config<'_>, ParseError<'_>> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new(); // HashSet<&str>: borrowed keys, no allocation per key

    for (idx, raw) in input.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(ParseError::MissingEquals { line_no, line });
        };
        let (key, value) = (key.trim(), value.trim());
        if key.is_empty() {
            return Err(ParseError::EmptyKey { line_no });
        }
        if !seen.insert(key) {
            return Err(ParseError::DuplicateKey { line_no, key });
        }
        let value = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .unwrap_or(value);
        entries.push((key, value));
    }
    Ok(Config { entries })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
# server config
host = example.com
port=8080

  name = \"my server\"
empty =
path = a=b
";

    #[test]
    fn parses_sample() {
        let c = parse(SAMPLE).unwrap();
        assert_eq!(c.len(), 5);
        assert_eq!(c.get("host"), Some("example.com"));
        assert_eq!(c.get("port"), Some("8080"));
        assert_eq!(c.get("name"), Some("my server"));
        assert_eq!(c.get("empty"), Some(""));
        assert_eq!(c.get("path"), Some("a=b"), "split at the FIRST '='");
        assert_eq!(c.get("missing"), None);
    }

    #[test]
    fn iter_preserves_order() {
        let c = parse("b=1\na=2").unwrap();
        assert_eq!(c.iter().collect::<Vec<_>>(), [("b", "1"), ("a", "2")]);
    }

    #[test]
    fn empty_input_is_ok() {
        let c = parse("").unwrap();
        assert!(c.is_empty());
        assert!(parse("# only comments\n\n   \n").unwrap().is_empty());
    }

    #[test]
    fn lone_quote_is_not_stripped() {
        let c = parse("q = \"").unwrap();
        assert_eq!(c.get("q"), Some("\""));
        let c = parse("q = \"\"").unwrap();
        assert_eq!(c.get("q"), Some(""));
    }

    #[test]
    fn missing_equals_error_borrows_line() {
        let err = parse("a=1\n  oops here  \n").unwrap_err();
        assert_eq!(
            err,
            ParseError::MissingEquals {
                line_no: 2,
                line: "oops here"
            }
        );
        assert_eq!(
            err.to_string(),
            "line 2: expected `key = value`, got \"oops here\""
        );
    }

    #[test]
    fn empty_key_error() {
        assert_eq!(
            parse("\n = v").unwrap_err(),
            ParseError::EmptyKey { line_no: 2 }
        );
    }

    #[test]
    fn duplicate_key_error() {
        assert_eq!(
            parse("a=1\nb=2\n a = 3").unwrap_err(),
            ParseError::DuplicateKey {
                line_no: 3,
                key: "a"
            }
        );
    }

    #[test]
    fn values_outlive_config_and_lookup_key() {
        let text = String::from("user = ferris");
        let v;
        {
            let cfg = parse(&text).unwrap();
            let key = String::from("user");
            v = cfg.get(&key);
        }
        assert_eq!(v, Some("ferris"));
        assert_eq!(v.unwrap().as_ptr(), text[7..].as_ptr(), "zero-copy");
    }
}
