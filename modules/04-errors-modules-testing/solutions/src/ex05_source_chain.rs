//! # ex05 — Walking `source()` chains (★★)
//!
//! **Goal:** wire up a three-level error chain
//! `StartupError -> ConfigError -> ReadError -> io::Error`, then write generic
//! helpers that walk *any* `dyn Error` chain.
//!
//! **Concepts:** `Error::source`, `&(dyn Error + 'static)`,
//! `std::iter::successors`, `downcast_ref`, why `'static` is needed to downcast.
//!
//! **Hints:**
//! 1. `source()` returns `Option<&(dyn Error + 'static)>`; for a field
//!    `source: T` return `Some(&self.source)` — it coerces to the trait object.
//! 2. `std::iter::successors(Some(err), |&e| e.source())` yields the error and
//!    all its causes, top to bottom.
//! 3. `find_cause::<T>` = walk the chain and `find_map(|e| e.downcast_ref::<T>())`.
//!
//! **Run:** `cargo test -p m04-exercises ex05`

use std::error::Error;
use std::fmt;
use std::io;

/// Lowest level we own: reading a file failed.
#[derive(Debug)]
pub struct ReadError {
    pub path: String,
    pub source: io::Error,
}

/// Middle level: loading configuration failed.
#[derive(Debug)]
pub enum ConfigError {
    Read(ReadError),
    Invalid { reason: String },
}

/// Top level: a service could not start.
#[derive(Debug)]
pub struct StartupError {
    pub service: String,
    pub source: ConfigError,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "could not read '{}'", self.path)
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Read(_) => f.write_str("failed to load configuration"),
            ConfigError::Invalid { reason } => write!(f, "invalid configuration: {reason}"),
        }
    }
}

impl fmt::Display for StartupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "service '{}' failed to start", self.service)
    }
}

impl Error for ReadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        // `&io::Error` unsize-coerces to `&(dyn Error + 'static)` because
        // `io::Error: Error + 'static` (it owns all its data).
        Some(&self.source)
    }
}

impl Error for ConfigError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ConfigError::Read(e) => Some(e),
            ConfigError::Invalid { .. } => None,
        }
    }
}

impl Error for StartupError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

/// Iterator over `err` and all of its causes (top first).
///
/// Why `'static`: `downcast_ref` is only defined on `dyn Error + 'static`
/// (it relies on `TypeId`, which requires `'static` types).
pub fn chain<'a>(
    err: &'a (dyn Error + 'static),
) -> impl Iterator<Item = &'a (dyn Error + 'static)> {
    // `successors` is the idiomatic way to follow a linked list of `Option`s.
    // The closure receives `&&'a dyn Error`; the `|&e|` pattern copies out the
    // inner `&'a` reference, so `source()` borrows for `'a` instead of for the
    // short-lived outer reference (`|e| e.source()` fails to compile).
    std::iter::successors(Some(err), |&e| e.source())
}

/// Messages of `err` and all of its causes, top first.
pub fn messages(err: &(dyn Error + 'static)) -> Vec<String> {
    chain(err).map(ToString::to_string).collect()
}

/// The deepest error in the chain (the *root cause*). Never fails: an error
/// without a source is its own root cause.
pub fn root_cause<'a>(err: &'a (dyn Error + 'static)) -> &'a (dyn Error + 'static) {
    // `last()` on a non-empty iterator is always `Some`; fall back to `err`
    // rather than unwrapping, to keep this function panic-free.
    chain(err).last().unwrap_or(err)
}

/// The first error in the chain whose concrete type is `T`.
pub fn find_cause<'a, T: Error + 'static>(err: &'a (dyn Error + 'static)) -> Option<&'a T> {
    chain(err).find_map(|e| e.downcast_ref::<T>())
}

/// One-line rendering: `"top: middle: root"`.
pub fn one_line(err: &(dyn Error + 'static)) -> String {
    messages(err).join(": ")
}

/// Build the full example chain (used by tests and handy for experiments).
pub fn example_error() -> StartupError {
    StartupError {
        service: "api".into(),
        source: ConfigError::Read(ReadError {
            path: "/etc/app.toml".into(),
            source: io::Error::new(io::ErrorKind::NotFound, "no such file"),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_are_wired() {
        let e = example_error();
        let config = e.source().expect("StartupError has a source");
        assert_eq!(config.to_string(), "failed to load configuration");
        let read = config.source().expect("ConfigError::Read has a source");
        assert_eq!(read.to_string(), "could not read '/etc/app.toml'");
        let io = read.source().expect("ReadError has a source");
        assert_eq!(io.to_string(), "no such file");
        assert!(io.source().is_none());
    }

    #[test]
    fn invalid_config_has_no_source() {
        let e = ConfigError::Invalid {
            reason: "port missing".into(),
        };
        assert!(e.source().is_none());
        assert_eq!(e.to_string(), "invalid configuration: port missing");
    }

    #[test]
    fn messages_top_to_bottom() {
        let e = example_error();
        assert_eq!(
            messages(&e),
            vec![
                "service 'api' failed to start",
                "failed to load configuration",
                "could not read '/etc/app.toml'",
                "no such file",
            ]
        );
    }

    #[test]
    fn chain_length() {
        assert_eq!(chain(&example_error()).count(), 4);
        let leaf = io::Error::other("leaf");
        assert_eq!(chain(&leaf).count(), 1);
    }

    #[test]
    fn root_cause_is_io_error() {
        let e = example_error();
        let root = root_cause(&e);
        assert_eq!(root.to_string(), "no such file");
        let io = root.downcast_ref::<io::Error>().unwrap();
        assert_eq!(io.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn root_cause_of_leaf_is_itself() {
        let e = ConfigError::Invalid { reason: "x".into() };
        assert_eq!(root_cause(&e).to_string(), "invalid configuration: x");
    }

    #[test]
    fn find_cause_by_type() {
        let e = example_error();
        let read = find_cause::<ReadError>(&e).expect("ReadError in chain");
        assert_eq!(read.path, "/etc/app.toml");
        assert!(find_cause::<io::Error>(&e).is_some());
        assert!(find_cause::<StartupError>(&e).is_some());
        assert!(find_cause::<std::num::ParseIntError>(&e).is_none());
    }

    #[test]
    fn one_line_rendering() {
        assert_eq!(
            one_line(&example_error()),
            "service 'api' failed to start: failed to load configuration: \
             could not read '/etc/app.toml': no such file"
        );
    }

    #[test]
    fn works_through_box_dyn_error() {
        let boxed: Box<dyn Error + Send + Sync> = Box::new(example_error());
        // `&*boxed` reborrows the trait object: &(dyn Error + Send + Sync)
        // which coerces to &(dyn Error + 'static).
        assert_eq!(messages(&*boxed).len(), 4);
    }
}
