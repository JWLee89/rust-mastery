//! # ex08 — `Default`, struct update syntax, and config layering
//!
//! **Difficulty:** ★★
//!
//! **Goal:** a server configuration with sensible defaults that callers override field by field:
//!
//! ```text
//! let cfg = ServerConfig { port: 9000, ..ServerConfig::default() };
//! ```
//!
//! Then build configs from `KEY=VALUE` pairs (as you'd get from env vars), layered on top of the
//! defaults, with a typed error for bad input.
//!
//! **Defaults:** host `"127.0.0.1"`, port `8080`, workers `4`, keep-alive `Some(75 s)`, log level
//! `Info`.
//!
//! **Keys for `from_pairs`:** `HOST`, `PORT` (u16, not 0), `WORKERS` (usize >= 1),
//! `KEEP_ALIVE_SECS` (u64; `0` means `None`), `LOG_LEVEL` (case-insensitive name). Keys are
//! case-sensitive; an unknown key is an error (typos in config should fail loudly).
//!
//! **Concepts:** manual `impl Default` vs `#[derive(Default)]` with `#[default]` on an enum
//! variant, `..Default::default()`, `Option<Duration>` for "may be disabled", generic
//! `IntoIterator<Item = (K, V)>` inputs, `#[non_exhaustive]` on config structs (see README).
//!
//! **Hints (progressive):**
//! 1. `LogLevel` can derive `Default` with `#[default] Info`; `ServerConfig` needs a manual impl
//!    because its defaults aren't the field types' defaults.
//! 2. `from_pairs`: start from `ServerConfig::default()` and `match key.as_ref()`.
//! 3. A small helper `fn parse_num<T: FromStr>(key, value) -> Result<T, ConfigError>` avoids
//!    repeating the error mapping.
//!
//! **Run:** `cargo test -p m14-exercises ex08`

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum LogLevel {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

impl FromStr for LogLevel {
    type Err = ConfigError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // `eq_ignore_ascii_case` compares without allocating a lowercased copy.
        const ALL: [(&str, LogLevel); 5] = [
            ("error", LogLevel::Error),
            ("warn", LogLevel::Warn),
            ("info", LogLevel::Info),
            ("debug", LogLevel::Debug),
            ("trace", LogLevel::Trace),
        ];
        ALL.iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(s))
            .map(|&(_, level)| level)
            .ok_or_else(|| ConfigError::InvalidValue {
                key: "LOG_LEVEL".into(),
                value: s.into(),
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub workers: usize,
    /// `None` = keep-alive disabled. Better than a magic `0`.
    pub keep_alive: Option<Duration>,
    pub log_level: LogLevel,
}

impl Default for ServerConfig {
    fn default() -> Self {
        ServerConfig {
            host: "127.0.0.1".into(),
            port: 8080,
            workers: 4,
            keep_alive: Some(Duration::from_secs(75)),
            log_level: LogLevel::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    UnknownKey(String),
    InvalidValue { key: String, value: String },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::UnknownKey(k) => write!(f, "unknown config key {k:?}"),
            ConfigError::InvalidValue { key, value } => {
                write!(f, "invalid value {value:?} for {key}")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

/// A development preset: struct update syntax keeps it to the two fields that differ.
pub fn dev_config() -> ServerConfig {
    ServerConfig {
        workers: 1,
        log_level: LogLevel::Debug,
        ..Default::default()
    }
}

fn parse_num<T: FromStr>(key: &str, value: &str) -> Result<T, ConfigError> {
    value.trim().parse().map_err(|_| ConfigError::InvalidValue {
        key: key.into(),
        value: value.into(),
    })
}

fn invalid(key: &str, value: &str) -> ConfigError {
    ConfigError::InvalidValue {
        key: key.into(),
        value: value.into(),
    }
}

/// Layer `KEY=VALUE` overrides on top of the defaults. Later pairs win.
pub fn from_pairs<I, K, V>(pairs: I) -> Result<ServerConfig, ConfigError>
where
    I: IntoIterator<Item = (K, V)>,
    K: AsRef<str>,
    V: AsRef<str>,
{
    let mut cfg = ServerConfig::default();
    for (key, value) in pairs {
        let (key, value) = (key.as_ref(), value.as_ref());
        match key {
            "HOST" => cfg.host = value.to_owned(),
            "PORT" => {
                cfg.port = parse_num(key, value)?;
                if cfg.port == 0 {
                    return Err(invalid(key, value));
                }
            }
            "WORKERS" => {
                cfg.workers = parse_num(key, value)?;
                if cfg.workers == 0 {
                    return Err(invalid(key, value));
                }
            }
            "KEEP_ALIVE_SECS" => {
                let secs: u64 = parse_num(key, value)?;
                // `then` / `then_some` turns a bool into an Option: 0 -> None.
                cfg.keep_alive = (secs > 0).then(|| Duration::from_secs(secs));
            }
            "LOG_LEVEL" => cfg.log_level = value.parse()?,
            other => return Err(ConfigError::UnknownKey(other.to_owned())),
        }
    }
    Ok(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults() {
        let c = ServerConfig::default();
        assert_eq!(c.host, "127.0.0.1");
        assert_eq!(c.port, 8080);
        assert_eq!(c.workers, 4);
        assert_eq!(c.keep_alive, Some(Duration::from_secs(75)));
        assert_eq!(c.log_level, LogLevel::Info);
        assert_eq!(LogLevel::default(), LogLevel::Info);
    }

    #[test]
    fn struct_update_and_dev_preset() {
        let c = ServerConfig {
            port: 9000,
            ..ServerConfig::default()
        };
        assert_eq!(c.port, 9000);
        assert_eq!(c.workers, 4);
        let d = dev_config();
        assert_eq!((d.workers, d.log_level), (1, LogLevel::Debug));
        assert_eq!(d.port, 8080);
    }

    #[test]
    fn from_pairs_empty_is_default() {
        let none: [(&str, &str); 0] = [];
        assert_eq!(from_pairs(none), Ok(ServerConfig::default()));
    }

    #[test]
    fn from_pairs_overrides_and_later_wins() {
        let c = from_pairs([
            ("HOST", "0.0.0.0"),
            ("PORT", "80"),
            ("WORKERS", "16"),
            ("LOG_LEVEL", "TRACE"),
            ("PORT", " 443 "),
        ])
        .unwrap();
        assert_eq!(c.host, "0.0.0.0");
        assert_eq!(c.port, 443);
        assert_eq!(c.workers, 16);
        assert_eq!(c.log_level, LogLevel::Trace);
    }

    #[test]
    fn from_pairs_accepts_owned_strings() {
        let pairs = vec![(String::from("KEEP_ALIVE_SECS"), String::from("0"))];
        assert_eq!(from_pairs(pairs).unwrap().keep_alive, None);
        let c = from_pairs([("KEEP_ALIVE_SECS", "5")]).unwrap();
        assert_eq!(c.keep_alive, Some(Duration::from_secs(5)));
    }

    #[test]
    fn from_pairs_errors() {
        let bad = |k: &str, v: &str| ConfigError::InvalidValue {
            key: k.into(),
            value: v.into(),
        };
        assert_eq!(from_pairs([("PORT", "0")]), Err(bad("PORT", "0")));
        assert_eq!(from_pairs([("PORT", "70000")]), Err(bad("PORT", "70000")));
        assert_eq!(from_pairs([("WORKERS", "0")]), Err(bad("WORKERS", "0")));
        assert_eq!(from_pairs([("WORKERS", "-2")]), Err(bad("WORKERS", "-2")));
        assert_eq!(
            from_pairs([("LOG_LEVEL", "loud")]),
            Err(bad("LOG_LEVEL", "loud"))
        );
        assert_eq!(
            from_pairs([("port", "80")]),
            Err(ConfigError::UnknownKey("port".into()))
        );
        assert_eq!(
            ConfigError::UnknownKey("X".into()).to_string(),
            "unknown config key \"X\""
        );
        assert_eq!(bad("PORT", "0").to_string(), "invalid value \"0\" for PORT");
    }

    #[test]
    fn log_levels_are_ordered_by_verbosity() {
        assert!(LogLevel::Error < LogLevel::Warn);
        assert!(LogLevel::Debug < LogLevel::Trace);
    }
}
