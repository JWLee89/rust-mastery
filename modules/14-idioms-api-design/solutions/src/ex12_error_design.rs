//! # ex12 — Designing a library error type
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** parse an application config file of `key = value` lines and report failures with an
//! error type that a *library* would be proud of:
//!
//! * one `#[non_exhaustive]` enum, so new variants can be added in a minor release;
//! * every variant carries the context a user needs (line number, key, path);
//! * `Display` describes *this* layer's failure only; the underlying cause is exposed via
//!   `Error::source()` (so error reporters can print the chain without duplicating text);
//! * `Send + Sync + 'static`, so it works with threads, `Box<dyn Error + Send + Sync>`, and
//!   `anyhow`-style handlers.
//!
//! **Format:** blank lines and lines starting with `#` (after trimming) are ignored. Other lines
//! must be `key = value` (spaces around key/value trimmed). Known keys: `name` (string, required,
//! non-empty), `port` (u16, required), `threads` (u32, default 1), `debug` (bool `true`/`false`,
//! default false). Line numbers are 1-based.
//!
//! **Errors (first one wins):**
//! * line without `=` -> `Syntax { line, kind: MissingEquals }`
//! * empty key -> `Syntax { line, kind: EmptyKey }`
//! * unknown key -> `Syntax { line, kind: UnknownKey(key) }`
//! * key seen twice -> `Syntax { line /* of the 2nd */, kind: DuplicateKey(key) }`
//! * a value that doesn't parse (or empty `name`) -> `InvalidValue { line, key, source }`
//! * after all lines: missing `name` or `port` -> `MissingKey("name")` / `MissingKey("port")`
//!   (check `name` first)
//! * `load_config` I/O failure -> `Io { path, source }`
//!
//! **Concepts:** `#[non_exhaustive]` on enums *and* on a nested `kind` enum, `source()` chains,
//! boxing heterogeneous sources (`Box<dyn Error + Send + Sync>`), `downcast_ref`, accessor
//! methods, static assertions of auto traits.
//!
//! **Hints (progressive):**
//! 1. `line.split_once('=')` gives `(key, value)`.
//! 2. Keep `Option<T>` locals for each key; `is_some()` before assigning -> duplicate.
//! 3. For `InvalidValue`, `value.parse::<u16>().map_err(|e| ConfigError::InvalidValue { line,
//!    key: key.into(), source: Box::new(e) })?`. An empty name has no std error; make a tiny
//!    `EmptyValue` error type (or use `"..".into()`: `&str` converts into `Box<dyn Error + ..>`).
//! 4. In `source()`, `Some(source.as_ref())` coerces `&(dyn Error + Send + Sync)` to
//!    `&(dyn Error + 'static)`.
//!
//! **Run:** `cargo test -p m14-exercises ex12`

use std::error::Error;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub name: String,
    pub port: u16,
    pub threads: u32,
    pub debug: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SyntaxErrorKind {
    MissingEquals,
    EmptyKey,
    UnknownKey(String),
    DuplicateKey(String),
}

#[derive(Debug)]
#[non_exhaustive]
pub enum ConfigError {
    Io {
        path: PathBuf,
        source: io::Error,
    },
    Syntax {
        line: usize,
        kind: SyntaxErrorKind,
    },
    InvalidValue {
        line: usize,
        key: String,
        source: Box<dyn Error + Send + Sync>,
    },
    MissingKey(&'static str),
}

impl ConfigError {
    /// Accessors let callers ask common questions without matching every variant (which, for a
    /// non_exhaustive enum in another crate, needs a `_` arm anyway).
    pub fn line(&self) -> Option<usize> {
        match self {
            ConfigError::Syntax { line, .. } | ConfigError::InvalidValue { line, .. } => {
                Some(*line)
            }
            ConfigError::Io { .. } | ConfigError::MissingKey(_) => None,
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Io { path, .. } => write!(f, "failed to read config {}", path.display()),
            ConfigError::Syntax { line, kind } => {
                write!(f, "line {line}: ")?;
                match kind {
                    SyntaxErrorKind::MissingEquals => f.write_str("expected `key = value`"),
                    SyntaxErrorKind::EmptyKey => f.write_str("empty key"),
                    SyntaxErrorKind::UnknownKey(k) => write!(f, "unknown key `{k}`"),
                    SyntaxErrorKind::DuplicateKey(k) => write!(f, "duplicate key `{k}`"),
                }
            }
            // Note: no "{source}" here. Reporters walk `source()` and would print it twice.
            ConfigError::InvalidValue { line, key, .. } => {
                write!(f, "line {line}: invalid value for `{key}`")
            }
            ConfigError::MissingKey(k) => write!(f, "missing required key `{k}`"),
        }
    }
}

impl Error for ConfigError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ConfigError::Io { source, .. } => Some(source),
            ConfigError::InvalidValue { source, .. } => Some(source.as_ref()),
            ConfigError::Syntax { .. } | ConfigError::MissingKey(_) => None,
        }
    }
}

/// A tiny dedicated error for "value must not be empty"; implementing `Error` lets it sit in the
/// same `source` slot as `ParseIntError`.
#[derive(Debug)]
struct EmptyValue;

impl fmt::Display for EmptyValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("value must not be empty")
    }
}

impl Error for EmptyValue {}

/// Parse any `FromStr` type whose error is a real `Error`, boxing the error so different value
/// types can share one `source` field.
fn parse_value<T>(value: &str) -> Result<T, Box<dyn Error + Send + Sync>>
where
    T: std::str::FromStr,
    T::Err: Error + Send + Sync + 'static,
{
    value.parse().map_err(|e: T::Err| e.into())
}

pub fn parse_config(text: &str) -> Result<AppConfig, ConfigError> {
    let mut name: Option<String> = None;
    let mut port: Option<u16> = None;
    let mut threads: Option<u32> = None;
    let mut debug: Option<bool> = None;

    for (idx, raw) in text.lines().enumerate() {
        let line = idx + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let syntax = |kind| ConfigError::Syntax { line, kind };
        let (key, value) = trimmed
            .split_once('=')
            .ok_or_else(|| syntax(SyntaxErrorKind::MissingEquals))?;
        let (key, value) = (key.trim(), value.trim());
        if key.is_empty() {
            return Err(syntax(SyntaxErrorKind::EmptyKey));
        }
        // Duplicate/unknown check first, so `port=1\nport=abc` reports the duplicate.
        let already_set = match key {
            "name" => name.is_some(),
            "port" => port.is_some(),
            "threads" => threads.is_some(),
            "debug" => debug.is_some(),
            other => return Err(syntax(SyntaxErrorKind::UnknownKey(other.into()))),
        };
        if already_set {
            return Err(syntax(SyntaxErrorKind::DuplicateKey(key.into())));
        }
        let invalid = |source| ConfigError::InvalidValue {
            line,
            key: key.to_owned(),
            source,
        };
        match key {
            "name" if value.is_empty() => return Err(invalid(Box::new(EmptyValue))),
            "name" => name = Some(value.to_owned()),
            "port" => port = Some(parse_value(value).map_err(invalid)?),
            "threads" => threads = Some(parse_value(value).map_err(invalid)?),
            "debug" => debug = Some(parse_value(value).map_err(invalid)?),
            _ => unreachable!("unknown keys were rejected above"),
        }
    }

    Ok(AppConfig {
        name: name.ok_or(ConfigError::MissingKey("name"))?,
        port: port.ok_or(ConfigError::MissingKey("port"))?,
        threads: threads.unwrap_or(1),
        debug: debug.unwrap_or(false),
    })
}

/// `impl AsRef<Path>` so callers can pass `&str`, `String`, `PathBuf`, `&Path`.
pub fn load_config(path: impl AsRef<Path>) -> Result<AppConfig, ConfigError> {
    let path = path.as_ref();
    let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    parse_config(&text)
}

/// Render an error and its whole `source()` chain, like `anyhow`'s `{:#}`: "a: b: c".
pub fn report(err: &dyn Error) -> String {
    let mut out = err.to_string();
    let mut cur = err.source();
    while let Some(e) = cur {
        out.push_str(": ");
        out.push_str(&e.to_string());
        cur = e.source();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::ParseIntError;
    use std::str::ParseBoolError;

    fn assert_send_sync_static<T: Send + Sync + 'static>() {}

    #[test]
    fn error_is_send_sync_static() {
        assert_send_sync_static::<ConfigError>();
    }

    #[test]
    fn parses_full_config_with_comments_and_spacing() {
        let text = "# app\n\nname = demo app \n  port=8080\nthreads = 8\ndebug = true\n";
        let cfg = parse_config(text).unwrap();
        assert_eq!(
            cfg,
            AppConfig {
                name: "demo app".into(),
                port: 8080,
                threads: 8,
                debug: true
            }
        );
    }

    #[test]
    fn defaults_for_optional_keys() {
        let cfg = parse_config("name=x\nport=1").unwrap();
        assert_eq!((cfg.threads, cfg.debug), (1, false));
    }

    #[test]
    fn syntax_errors_with_line_numbers() {
        let cases = [
            ("name=x\nport 80", 2, SyntaxErrorKind::MissingEquals),
            ("\n\n = 3", 3, SyntaxErrorKind::EmptyKey),
            (
                "colour = red",
                1,
                SyntaxErrorKind::UnknownKey("colour".into()),
            ),
            (
                "port=1\nname=a\nport=2",
                3,
                SyntaxErrorKind::DuplicateKey("port".into()),
            ),
            (
                "name=a\nname=b",
                2,
                SyntaxErrorKind::DuplicateKey("name".into()),
            ),
            (
                "port=1\nport=abc",
                2,
                SyntaxErrorKind::DuplicateKey("port".into()),
            ),
        ];
        for (text, want_line, want_kind) in cases {
            match parse_config(text) {
                Err(ConfigError::Syntax { line, kind }) => {
                    assert_eq!((line, &kind), (want_line, &want_kind), "text {text:?}");
                }
                other => panic!("text {text:?}: expected syntax error, got {other:?}"),
            }
        }
    }

    #[test]
    fn invalid_value_keeps_typed_source() {
        let err = parse_config("name=a\nport=99999").unwrap_err();
        assert_eq!(err.line(), Some(2));
        assert_eq!(err.to_string(), "line 2: invalid value for `port`");
        let src = err.source().expect("has a source");
        assert!(src.downcast_ref::<ParseIntError>().is_some());

        let err = parse_config("name=a\nport=1\ndebug=yes").unwrap_err();
        assert!(
            err.source()
                .unwrap()
                .downcast_ref::<ParseBoolError>()
                .is_some()
        );

        let err = parse_config("name =   \nport=1").unwrap_err();
        assert!(matches!(&err, ConfigError::InvalidValue { key, line: 1, .. } if key == "name"));
        assert_eq!(err.source().unwrap().to_string(), "value must not be empty");
    }

    #[test]
    fn missing_keys_name_first() {
        assert!(matches!(
            parse_config(""),
            Err(ConfigError::MissingKey("name"))
        ));
        assert!(matches!(
            parse_config("port=1"),
            Err(ConfigError::MissingKey("name"))
        ));
        assert!(matches!(
            parse_config("name=a"),
            Err(ConfigError::MissingKey("port"))
        ));
        assert_eq!(
            ConfigError::MissingKey("port").to_string(),
            "missing required key `port`"
        );
        assert_eq!(ConfigError::MissingKey("port").line(), None);
    }

    #[test]
    fn display_messages() {
        let e = parse_config("x").unwrap_err();
        assert_eq!(e.to_string(), "line 1: expected `key = value`");
        let e = parse_config("bogus=1").unwrap_err();
        assert_eq!(e.to_string(), "line 1: unknown key `bogus`");
        let e = parse_config("debug=true\ndebug=false").unwrap_err();
        assert_eq!(e.to_string(), "line 2: duplicate key `debug`");
    }

    #[test]
    fn io_error_has_path_and_source() {
        let err = load_config("/definitely/not/here/app.conf").unwrap_err();
        match &err {
            ConfigError::Io { path, source } => {
                assert_eq!(path, Path::new("/definitely/not/here/app.conf"));
                assert_eq!(source.kind(), io::ErrorKind::NotFound);
            }
            other => panic!("expected Io, got {other:?}"),
        }
        assert!(err.source().is_some());
        assert!(
            err.to_string()
                .starts_with("failed to read config /definitely/not/here")
        );
    }

    #[test]
    fn load_config_reads_file() {
        let dir = std::env::temp_dir().join(format!("m14-ex12-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("app.conf");
        std::fs::write(&path, "name=svc\nport=443\n").unwrap();
        let cfg = load_config(&path).unwrap();
        assert_eq!((cfg.name.as_str(), cfg.port), ("svc", 443));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn report_walks_the_chain() {
        let err = parse_config("name=a\nport=abc").unwrap_err();
        assert_eq!(
            report(&err),
            "line 2: invalid value for `port`: invalid digit found in string"
        );
    }
}
