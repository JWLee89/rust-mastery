//! # ex09 — Config file parser with rich, line-numbered errors (★★★)
//!
//! **Goal:** parse an INI-style config file into a typed structure, reporting
//! *precise* errors (with line numbers) that a user can act on. This module is
//! also exercised by the integration tests in `tests/config_integration.rs`.
//!
//! ```text
//! # comment            ; also a comment
//! [server]
//! host = example.com
//! port = 8080
//! name = "my server"   <- surrounding double quotes are stripped
//! ```
//!
//! **Rules** (lines are numbered from 1; each line is trimmed first):
//! 1. Blank lines and lines starting with `#` or `;` are ignored.
//! 2. `[name]` starts a section. No closing `]` -> `UnclosedSection`. Name is
//!    trimmed; empty -> `EmptySectionName`. Repeating a header re-opens
//!    (merges into) that section.
//! 3. Anything else is `key = value`, split at the **first** `=`.
//!    Check in this order: no `=` -> `MissingEquals`; empty (trimmed) key ->
//!    `EmptyKey`; before any section -> `KeyOutsideSection`; value starts with
//!    `"` but doesn't end with a *second* `"` -> `UnterminatedQuote`.
//! 4. A key defined twice in the same section -> `DuplicateKey` (report both lines).
//! 5. No escapes, no inline comments (`a = b # c` has value `b # c`).
//!
//! **Display messages** (exact):
//! * `line {n}: {kind}` with kinds: `unclosed section header (missing ']')`,
//!   `empty section name`, `missing '=' in key-value pair`, `empty key`,
//!   `key-value pair outside of any section`, `unterminated quoted value`
//! * `line {n}: duplicate key '{key}' in section [{section}] (first defined on line {first})`
//! * `missing required key '{key}' in section [{section}]`
//! * `invalid value {value:?} for '{key}' in section [{section}]` (source = parse error)
//! * `LoadError`: `failed to read config file '{path}'` / `failed to parse config file '{path}'`
//!
//! **Hints:**
//! 1. Store `BTreeMap<String, BTreeMap<String, String>>` (sorted, deterministic).
//! 2. Track first-definition lines in a local `HashMap<(String, String), usize>`.
//! 3. `get_as` needs `T: FromStr, T::Err: Error + Send + Sync + 'static`.
//!
//! **Run:** `cargo test -p m04-exercises ex09` and `cargo test -p m04-exercises --test config_integration`

use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxErrorKind {
    UnclosedSection,
    EmptySectionName,
    MissingEquals,
    EmptyKey,
    KeyOutsideSection,
    UnterminatedQuote,
}

impl fmt::Display for SyntaxErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

#[derive(Debug)]
pub enum ConfigError {
    Syntax {
        line: usize,
        kind: SyntaxErrorKind,
    },
    DuplicateKey {
        line: usize,
        first_line: usize,
        section: String,
        key: String,
    },
    MissingKey {
        section: String,
        key: String,
    },
    InvalidValue {
        section: String,
        key: String,
        value: String,
        source: Box<dyn Error + Send + Sync>,
    },
}

impl ConfigError {
    /// The line the error refers to, if it's tied to a specific line.
    pub fn line(&self) -> Option<usize> {
        todo!()
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl Error for ConfigError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        todo!()
    }
}

/// Errors from [`Config::load_file`]: one level *above* `ConfigError`.
#[derive(Debug)]
pub enum LoadError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Parse {
        path: PathBuf,
        source: ConfigError,
    },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl Error for LoadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        todo!()
    }
}

/// A parsed configuration: section -> key -> value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    sections: BTreeMap<String, BTreeMap<String, String>>,
}

impl Config {
    /// Parse config text.
    ///
    /// # Errors
    /// The **first** `Syntax` or `DuplicateKey` error encountered.
    pub fn parse(text: &str) -> Result<Config, ConfigError> {
        todo!()
    }

    /// Read and parse a file.
    ///
    /// # Errors
    /// `LoadError::Io` or `LoadError::Parse`, each carrying the path.
    pub fn load_file(path: impl AsRef<Path>) -> Result<Config, LoadError> {
        todo!()
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        todo!()
    }

    /// # Errors
    /// `MissingKey` if absent.
    pub fn require(&self, section: &str, key: &str) -> Result<&str, ConfigError> {
        todo!()
    }

    /// Required key parsed as `T`.
    ///
    /// # Errors
    /// `MissingKey` or `InvalidValue` (with the parse error as source).
    pub fn get_as<T>(&self, section: &str, key: &str) -> Result<T, ConfigError>
    where
        T: FromStr,
        T::Err: Error + Send + Sync + 'static,
    {
        todo!()
    }

    /// Optional key parsed as `T`, falling back to `default` when absent.
    /// A present-but-invalid value is still an error (don't silently ignore typos!).
    ///
    /// # Errors
    /// `InvalidValue`.
    pub fn get_or<T>(&self, section: &str, key: &str, default: T) -> Result<T, ConfigError>
    where
        T: FromStr,
        T::Err: Error + Send + Sync + 'static,
    {
        todo!()
    }

    /// Section names in sorted order.
    pub fn sections(&self) -> impl Iterator<Item = &str> {
        // `todo!()` alone doesn't compile here: its type `!` is not an Iterator,
        // so `impl Iterator` can't be inferred. Replace both lines.
        todo!();
        #[allow(unreachable_code)]
        std::iter::empty()
    }
}

impl FromStr for Config {
    type Err = ConfigError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}

/// Strip one pair of surrounding double quotes. `None` if the quote is unterminated.
fn unquote(value: &str) -> Option<&str> {
    todo!()
}

fn parse_value<T>(section: &str, key: &str, raw: &str) -> Result<T, ConfigError>
where
    T: FromStr,
    T::Err: Error + Send + Sync + 'static,
{
    todo!()
}

/// Typed view of the `[server]` section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    /// Defaults to 4.
    pub workers: usize,
    /// Defaults to false.
    pub debug: bool,
}

impl ServerConfig {
    /// # Errors
    /// `MissingKey` for `host`/`port`; `InvalidValue` for any malformed value.
    pub fn from_config(cfg: &Config) -> Result<ServerConfig, ConfigError> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
# global comment
; another comment

[server]
host = example.com
port = 8080
name = \"my server\"

[database]
url = postgres://localhost/app
pool=16
";

    fn syntax_err(text: &str) -> (usize, SyntaxErrorKind) {
        match Config::parse(text) {
            Err(ConfigError::Syntax { line, kind }) => (line, kind),
            other => panic!("expected syntax error, got {other:?}"),
        }
    }

    #[test]
    fn parses_sample() {
        let cfg = Config::parse(SAMPLE).unwrap();
        assert_eq!(cfg.get("server", "host"), Some("example.com"));
        assert_eq!(cfg.get("server", "port"), Some("8080"));
        assert_eq!(cfg.get("server", "name"), Some("my server"));
        assert_eq!(cfg.get("database", "pool"), Some("16"));
        assert_eq!(cfg.get("database", "url"), Some("postgres://localhost/app"));
        assert_eq!(cfg.get("database", "nope"), None);
        assert_eq!(cfg.get("nope", "host"), None);
        assert_eq!(
            cfg.sections().collect::<Vec<_>>(),
            vec!["database", "server"]
        );
    }

    #[test]
    fn empty_input_is_empty_config() {
        let cfg = Config::parse("").unwrap();
        assert_eq!(cfg.sections().count(), 0);
        assert_eq!(cfg, Config::default());
    }

    #[test]
    fn value_split_at_first_equals_and_no_inline_comments() {
        let cfg = Config::parse("[a]\nexpr = x=1 # not a comment\n").unwrap();
        assert_eq!(cfg.get("a", "expr"), Some("x=1 # not a comment"));
    }

    #[test]
    fn empty_value_and_empty_quotes_allowed() {
        let cfg = Config::parse("[a]\nx =\ny = \"\"\n").unwrap();
        assert_eq!(cfg.get("a", "x"), Some(""));
        assert_eq!(cfg.get("a", "y"), Some(""));
    }

    #[test]
    fn repeated_section_merges() {
        let cfg = Config::parse("[a]\nx=1\n[b]\ny=2\n[a]\nz=3\n").unwrap();
        assert_eq!(cfg.get("a", "x"), Some("1"));
        assert_eq!(cfg.get("a", "z"), Some("3"));
    }

    #[test]
    fn section_name_is_trimmed() {
        let cfg = Config::parse("[  spaced  ]\nk=v").unwrap();
        assert_eq!(cfg.get("spaced", "k"), Some("v"));
    }

    #[test]
    fn syntax_errors_with_line_numbers() {
        assert_eq!(
            syntax_err("[server\nport=1"),
            (1, SyntaxErrorKind::UnclosedSection)
        );
        assert_eq!(
            syntax_err("\n\n[ ]"),
            (3, SyntaxErrorKind::EmptySectionName)
        );
        assert_eq!(
            syntax_err("[a]\njust words"),
            (2, SyntaxErrorKind::MissingEquals)
        );
        assert_eq!(syntax_err("[a]\n = value"), (2, SyntaxErrorKind::EmptyKey));
        assert_eq!(
            syntax_err("# c\nk = v"),
            (2, SyntaxErrorKind::KeyOutsideSection)
        );
        assert_eq!(
            syntax_err("[a]\nk = \"open"),
            (2, SyntaxErrorKind::UnterminatedQuote)
        );
        assert_eq!(
            syntax_err("[a]\nk = \""),
            (2, SyntaxErrorKind::UnterminatedQuote)
        );
    }

    #[test]
    fn check_order_missing_equals_before_outside_section() {
        assert_eq!(syntax_err("oops"), (1, SyntaxErrorKind::MissingEquals));
        assert_eq!(syntax_err("=v"), (1, SyntaxErrorKind::EmptyKey));
    }

    #[test]
    fn syntax_error_display() {
        let err = Config::parse("[a]\nnope").unwrap_err();
        assert_eq!(err.to_string(), "line 2: missing '=' in key-value pair");
        assert_eq!(err.line(), Some(2));
        assert!(err.source().is_none());
        let err = Config::parse("[a").unwrap_err();
        assert_eq!(
            err.to_string(),
            "line 1: unclosed section header (missing ']')"
        );
    }

    #[test]
    fn duplicate_key_reports_both_lines() {
        let err = Config::parse("[a]\nx=1\n\nx=2\n").unwrap_err();
        match &err {
            ConfigError::DuplicateKey {
                line,
                first_line,
                section,
                key,
            } => {
                assert_eq!((*line, *first_line), (4, 2));
                assert_eq!((section.as_str(), key.as_str()), ("a", "x"));
            }
            other => panic!("expected DuplicateKey, got {other:?}"),
        }
        assert_eq!(
            err.to_string(),
            "line 4: duplicate key 'x' in section [a] (first defined on line 2)"
        );
    }

    #[test]
    fn same_key_in_different_sections_is_fine() {
        assert!(Config::parse("[a]\nx=1\n[b]\nx=2").is_ok());
    }

    #[test]
    fn duplicate_across_reopened_section_is_detected() {
        let err = Config::parse("[a]\nx=1\n[b]\n[a]\nx=2").unwrap_err();
        assert!(matches!(
            err,
            ConfigError::DuplicateKey {
                line: 5,
                first_line: 2,
                ..
            }
        ));
    }

    #[test]
    fn require_and_missing_key() {
        let cfg = Config::parse(SAMPLE).unwrap();
        assert_eq!(cfg.require("server", "host").unwrap(), "example.com");
        let err = cfg.require("server", "tls").unwrap_err();
        assert!(
            matches!(&err, ConfigError::MissingKey { section, key } if section == "server" && key == "tls")
        );
        assert_eq!(
            err.to_string(),
            "missing required key 'tls' in section [server]"
        );
        assert_eq!(err.line(), None);
    }

    #[test]
    fn get_as_parses_and_wraps_errors() {
        let cfg = Config::parse("[s]\nport = 99999\npool = 8\n").unwrap();
        assert_eq!(cfg.get_as::<u32>("s", "pool").unwrap(), 8);
        let err = cfg.get_as::<u16>("s", "port").unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid value \"99999\" for 'port' in section [s]"
        );
        let src = err.source().expect("parse error as source");
        assert_eq!(src.to_string(), "number too large to fit in target type");
        assert!(src.is::<std::num::ParseIntError>());
    }

    #[test]
    fn get_or_defaults_only_when_absent() {
        let cfg = Config::parse("[s]\nworkers = many\n").unwrap();
        assert_eq!(cfg.get_or("s", "threads", 2usize).unwrap(), 2);
        assert!(cfg.get_or("s", "workers", 2usize).is_err());
    }

    #[test]
    fn server_config_full_and_defaults() {
        let cfg = Config::parse("[server]\nhost=h\nport=80\nworkers=16\ndebug=true").unwrap();
        assert_eq!(
            ServerConfig::from_config(&cfg).unwrap(),
            ServerConfig {
                host: "h".into(),
                port: 80,
                workers: 16,
                debug: true
            }
        );
        let cfg = Config::parse(SAMPLE).unwrap();
        assert_eq!(
            ServerConfig::from_config(&cfg).unwrap(),
            ServerConfig {
                host: "example.com".into(),
                port: 8080,
                workers: 4,
                debug: false
            }
        );
    }

    #[test]
    fn server_config_errors() {
        let cfg = Config::parse("[server]\nport=80").unwrap();
        assert!(matches!(
            ServerConfig::from_config(&cfg),
            Err(ConfigError::MissingKey { .. })
        ));
        let cfg = Config::parse("[server]\nhost=h\nport=80\ndebug=yes").unwrap();
        let err = ServerConfig::from_config(&cfg).unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid value \"yes\" for 'debug' in section [server]"
        );
        assert!(err.source().unwrap().is::<std::str::ParseBoolError>());
    }

    #[test]
    fn from_str_impl() {
        let cfg: Config = "[a]\nb=c".parse().unwrap();
        assert_eq!(cfg.get("a", "b"), Some("c"));
    }

    #[test]
    fn load_missing_file_is_io_error_with_path() {
        let err = Config::load_file("/definitely/not/here.ini").unwrap_err();
        assert!(matches!(err, LoadError::Io { .. }));
        assert_eq!(
            err.to_string(),
            "failed to read config file '/definitely/not/here.ini'"
        );
        let io = err
            .source()
            .unwrap()
            .downcast_ref::<std::io::Error>()
            .unwrap();
        assert_eq!(io.kind(), std::io::ErrorKind::NotFound);
    }
}
