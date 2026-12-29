//! # ex08 — Build `anyhow`'s `.context()` with std only (★★★)
//!
//! **Goal:** implement an extension trait that adds `.context(..)` and
//! `.with_context(|| ..)` to every `Result<T, E: Error>` *and* to `Option<T>`,
//! producing a `ContextError` that keeps the original error as its `source()`.
//!
//! **Concepts:** extension traits, blanket impls, `impl Into<Box<dyn Error>>`,
//! laziness with `FnOnce`, application-level error reporting.
//!
//! **Requirements:**
//! * `ContextError`'s `Display` is **only** the context message; the cause is
//!   reachable via `source()` (`None` for the `Option` case).
//! * Context can be layered: `.context("a")` on a `Result<_, ContextError>`
//!   wraps again (works automatically through the blanket impl — why?).
//! * `render(&err)` joins the whole chain with `": "`.
//!
//! **Hints:**
//! 1. `impl<T, E> Context<T> for Result<T, E> where E: Error + Send + Sync + 'static`.
//! 2. `with_context` takes `F: FnOnce() -> C` so `format!` only runs on error.
//! 3. For `render`, reuse the `successors` trick from ex05.
//!
//! **Run:** `cargo test -p m04-exercises ex08`

use std::collections::HashMap;
use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub struct ContextError {
    context: String,
    source: Option<Box<dyn Error + Send + Sync + 'static>>,
}

impl ContextError {
    /// A context error with no underlying cause (like `anyhow!("msg")`).
    pub fn msg(context: impl fmt::Display) -> Self {
        ContextError {
            context: context.to_string(),
            source: None,
        }
    }
}

impl fmt::Display for ContextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.context)
    }
}

impl Error for ContextError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|e| e as &(dyn Error + 'static))
    }
}

/// Extension trait: attach human context to failures.
pub trait Context<T> {
    /// # Errors
    /// Wraps the failure in a [`ContextError`] carrying `context`.
    fn context<C: fmt::Display>(self, context: C) -> Result<T, ContextError>;

    /// Like [`Context::context`], but the message is computed lazily.
    ///
    /// # Errors
    /// Wraps the failure in a [`ContextError`].
    fn with_context<C, F>(self, f: F) -> Result<T, ContextError>
    where
        C: fmt::Display,
        F: FnOnce() -> C;
}

impl<T, E> Context<T> for Result<T, E>
where
    E: Error + Send + Sync + 'static,
{
    fn context<C: fmt::Display>(self, context: C) -> Result<T, ContextError> {
        // Why not `self.with_context(|| context)`: that would work too; this
        // spelled-out form shows that `context.to_string()` only runs on Err.
        self.map_err(|e| ContextError {
            context: context.to_string(),
            source: Some(Box::new(e)),
        })
    }

    fn with_context<C, F>(self, f: F) -> Result<T, ContextError>
    where
        C: fmt::Display,
        F: FnOnce() -> C,
    {
        self.map_err(|e| ContextError {
            context: f().to_string(),
            source: Some(Box::new(e)),
        })
    }
}

impl<T> Context<T> for Option<T> {
    fn context<C: fmt::Display>(self, context: C) -> Result<T, ContextError> {
        self.ok_or_else(|| ContextError::msg(context))
    }

    fn with_context<C, F>(self, f: F) -> Result<T, ContextError>
    where
        C: fmt::Display,
        F: FnOnce() -> C,
    {
        self.ok_or_else(|| ContextError::msg(f()))
    }
}

/// Render an error and all of its causes on one line: `"a: b: c"`.
pub fn render(err: &(dyn Error + 'static)) -> String {
    let mut out = String::new();
    for (i, e) in std::iter::successors(Some(err), |&e| e.source()).enumerate() {
        if i > 0 {
            out.push_str(": ");
        }
        // `write!` into a String can't fail; `to_string` + push would allocate
        // a temporary per level.
        use std::fmt::Write as _;
        let _ = write!(out, "{e}");
    }
    out
}

/// Read `PORT` from an env-like map and parse it.
///
/// # Errors
/// * `"PORT is not set"` (no source) when missing
/// * `"PORT=\"<value>\" is not a valid port"` with the `ParseIntError` as source
pub fn load_port(env: &HashMap<&str, &str>) -> Result<u16, ContextError> {
    let raw = env.get("PORT").context("PORT is not set")?;
    raw.parse::<u16>()
        .with_context(|| format!("PORT={raw:?} is not a valid port"))
}

/// Load the port, then add an outer layer of context.
///
/// # Errors
/// `"failed to start server"` wrapping [`load_port`]'s error.
pub fn start_server(env: &HashMap<&str, &str>) -> Result<u16, ContextError> {
    // `ContextError: Error + Send + Sync + 'static`, so the blanket impl for
    // `Result<T, E>` applies to it too — context layers stack for free.
    load_port(env).context("failed to start server")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn env(pairs: &[(&'static str, &'static str)]) -> HashMap<&'static str, &'static str> {
        pairs.iter().copied().collect()
    }

    #[test]
    fn load_port_ok() {
        assert_eq!(load_port(&env(&[("PORT", "8080")])).unwrap(), 8080);
    }

    #[test]
    fn load_port_missing_has_no_source() {
        let err = load_port(&env(&[])).unwrap_err();
        assert_eq!(err.to_string(), "PORT is not set");
        assert!(err.source().is_none());
    }

    #[test]
    fn load_port_invalid_keeps_parse_error_as_source() {
        let err = load_port(&env(&[("PORT", "http")])).unwrap_err();
        assert_eq!(err.to_string(), "PORT=\"http\" is not a valid port");
        let src = err.source().unwrap();
        assert!(src.is::<std::num::ParseIntError>());
        assert_eq!(src.to_string(), "invalid digit found in string");
    }

    #[test]
    fn layered_context_renders_whole_chain() {
        let err = start_server(&env(&[("PORT", "99999")])).unwrap_err();
        assert_eq!(err.to_string(), "failed to start server");
        assert_eq!(
            render(&err),
            "failed to start server: PORT=\"99999\" is not a valid port: \
             number too large to fit in target type"
        );
    }

    #[test]
    fn with_context_is_lazy() {
        let calls = Cell::new(0);
        let ok: Result<i32, std::num::ParseIntError> = Ok(1);
        let v = ok
            .with_context(|| {
                calls.set(calls.get() + 1);
                "never built"
            })
            .unwrap();
        assert_eq!(v, 1);
        assert_eq!(calls.get(), 0, "closure must not run on Ok");

        let none: Option<i32> = None;
        let err = none
            .with_context(|| {
                calls.set(calls.get() + 1);
                format!("built {} time", 1)
            })
            .unwrap_err();
        assert_eq!(calls.get(), 1);
        assert_eq!(err.to_string(), "built 1 time");
    }

    #[test]
    fn option_some_passes_through() {
        assert_eq!(Some(5).context("unused").unwrap(), 5);
    }

    #[test]
    fn works_with_io_errors() {
        let r: Result<(), std::io::Error> = Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "no such file",
        ));
        let err = r.context("reading config.toml").unwrap_err();
        assert_eq!(render(&err), "reading config.toml: no such file");
    }

    #[test]
    fn msg_constructor() {
        let e = ContextError::msg(format_args!("x = {}", 3));
        assert_eq!(render(&e), "x = 3");
    }
}
