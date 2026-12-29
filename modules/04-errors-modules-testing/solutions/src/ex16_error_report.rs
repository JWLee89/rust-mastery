//! # ex16 — A std-only `anyhow`: the application `Report` type (★★★★)
//!
//! **Goal:** build the error type an *application* (not a library) returns
//! from `main`: it accepts any error via `?`, keeps the full cause chain,
//! supports downcasting, and prints a helpful multi-line report when `main`
//! returns `Err`.
//!
//! **Concepts:** why `anyhow::Error` deliberately does **not** implement
//! `std::error::Error` (coherence: the blanket `impl<E: Error> From<E> for
//! Report` would overlap with the reflexive `impl<T> From<T> for T`),
//! `Debug` used by `main`'s `Termination` impl, `{:#}` alternate formatting,
//! `ExitCode`, writing reports to any `io::Write` (testable stderr).
//!
//! **Formats** (exact):
//! * `{}`  -> only the top-level message: `service 'api' failed to start`
//! * `{:#}` -> the whole chain on one line, joined by `": "`
//! * `{:?}` -> the multi-line report below. With no causes, just the message
//!   (no `Caused by:` section). Every cause line is `"    {i}: {msg}"`.
//!
//! ```text
//! service 'api' failed to start
//!
//! Caused by:
//!     0: failed to load configuration
//!     1: could not read '/etc/app.toml'
//!     2: no such file
//! ```
//!
//! **Hints:**
//! 1. `pub struct Report(Box<dyn Error + Send + Sync + 'static>)`.
//! 2. `impl<E> From<E> for Report where E: Error + Send + Sync + 'static`.
//!    Try adding `impl Error for Report {}` afterwards and read the error (E0119).
//! 3. `Report::msg` needs *some* error type to box. A private
//!    `struct Message(String)` implementing `Error` works (or `String::into()`).
//! 4. `f.alternate()` tells you whether `{:#}` was used.
//! 5. In `run`, use `writeln!(stderr, "Error: {report:?}")` and ignore write
//!    failures (`let _ =`): if stderr is gone there's nobody to tell.
//!
//! **Run:** `cargo test -p m04-exercises ex16`

use std::error::Error;
use std::fmt;
use std::io::Write;
use std::process::ExitCode;

/// A type-erased, chain-preserving application error.
pub struct Report(Box<dyn Error + Send + Sync + 'static>);

/// The error type behind [`Report::msg`]. Private: callers can't (and
/// shouldn't) downcast to it.
#[derive(Debug)]
struct Message(String);

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for Message {}

/// Adds a context message on top of an existing report.
#[derive(Debug)]
struct Wrapped {
    context: String,
    source: Box<dyn Error + Send + Sync + 'static>,
}

impl fmt::Display for Wrapped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.context)
    }
}

impl Error for Wrapped {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&*self.source)
    }
}

impl Report {
    /// A report from a plain message (like `anyhow!("...")`).
    pub fn msg(message: impl fmt::Display) -> Report {
        Report(Box::new(Message(message.to_string())))
    }

    /// Wrap this report with an outer context message (like
    /// `anyhow::Error::context`). The old top becomes the first cause.
    #[must_use]
    pub fn wrap(self, context: impl fmt::Display) -> Report {
        Report(Box::new(Wrapped {
            context: context.to_string(),
            source: self.0,
        }))
    }

    /// The error and all of its causes, top first.
    pub fn chain(&self) -> impl Iterator<Item = &(dyn Error + 'static)> {
        // Deref the box to `&(dyn Error + Send + Sync)`, then upcast away the
        // auto traits so it fits `successors`' item type.
        let top: &(dyn Error + 'static) = &*self.0;
        std::iter::successors(Some(top), |&e| e.source())
    }

    /// The innermost cause.
    pub fn root_cause(&self) -> &(dyn Error + 'static) {
        // `chain()` always yields at least the top error.
        let top: &(dyn Error + 'static) = &*self.0;
        self.chain().last().unwrap_or(top)
    }

    /// The first error in the chain of concrete type `T`.
    pub fn downcast_ref<T: Error + 'static>(&self) -> Option<&T> {
        self.chain().find_map(|e| e.downcast_ref::<T>())
    }
}

// The key line. Because `Report` does NOT implement `Error`, this blanket impl
// does not overlap with core's `impl<T> From<T> for T`.
impl<E> From<E> for Report
where
    E: Error + Send + Sync + 'static,
{
    fn from(error: E) -> Self {
        Report(Box::new(error))
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            for (i, e) in self.chain().enumerate() {
                if i > 0 {
                    f.write_str(": ")?;
                }
                write!(f, "{e}")?;
            }
            Ok(())
        } else {
            write!(f, "{}", self.0)
        }
    }
}

impl fmt::Debug for Report {
    /// The human-readable report. `fn main() -> Result<(), Report>` prints
    /// `Error: {report:?}`, so Debug is what end users see.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)?;
        let mut causes = self.chain().skip(1).enumerate().peekable();
        if causes.peek().is_some() {
            f.write_str("\n\nCaused by:")?;
            for (i, cause) in causes {
                write!(f, "\n    {i}: {cause}")?;
            }
        }
        Ok(())
    }
}

/// Run an application body, print any error report to `stderr`, and turn the
/// outcome into a process exit code (0 on success, 1 on error).
///
/// This is the testable core of a `main` like:
///
/// ```text
/// fn main() -> ExitCode {
///     run(app, &mut std::io::stderr())
/// }
/// ```
pub fn run<F>(app: F, stderr: &mut impl Write) -> ExitCode
where
    F: FnOnce() -> Result<(), Report>,
{
    match app() {
        Ok(()) => ExitCode::SUCCESS,
        Err(report) => {
            // Nothing sensible to do if writing to stderr fails.
            let _ = writeln!(stderr, "Error: {report:?}");
            ExitCode::FAILURE
        }
    }
}

// ----------------------------------------------------------------------------
// A tiny "application" using Report — this is what application code looks
// like with anyhow: `?` everywhere, context where it helps the user.
// ----------------------------------------------------------------------------

#[derive(Debug, PartialEq, Eq)]
pub struct Settings {
    pub threads: u8,
    pub name: String,
}

/// Parse `"threads=<u8>,name=<non-empty>"`.
///
/// # Errors
/// * `"expected 'threads=..,name=..'"` (message) for a bad shape
/// * a `ParseIntError` (via `?`) wrapped as `"invalid thread count '<v>'"`
/// * `"name must not be empty"` (message)
pub fn parse_settings(s: &str) -> Result<Settings, Report> {
    let (threads, name) = s
        .split_once(',')
        .and_then(|(t, n)| Some((t.strip_prefix("threads=")?, n.strip_prefix("name=")?)))
        .ok_or_else(|| Report::msg("expected 'threads=..,name=..'"))?;
    // Plain `?` would convert ParseIntError -> Report via the blanket From,
    // but the user also needs to know *which* value was bad: convert, then
    // wrap with context, inside `map_err` (only runs on the error path).
    let threads: u8 = threads
        .parse()
        .map_err(|e| Report::from(e).wrap(format!("invalid thread count '{threads}'")))?;
    if name.is_empty() {
        return Err(Report::msg("name must not be empty"));
    }
    Ok(Settings {
        threads,
        name: name.to_owned(),
    })
}

// Alternative approaches:
// * `anyhow` stores the error behind a *thin* pointer (one word) with the
//   vtable inside the allocation, so `Result<T, anyhow::Error>` is smaller than
//   with a fat `Box<dyn Error>`. It also captures a `Backtrace` when
//   `RUST_BACKTRACE`/`RUST_LIB_BACKTRACE` is set.
// * `eyre`/`color-eyre` are anyhow forks with pluggable, colorful report
//   handlers — the `Debug` impl is the hook.

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    #[derive(Debug)]
    struct Low;
    impl fmt::Display for Low {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("low-level failure")
        }
    }
    impl Error for Low {}

    fn three_levels() -> Report {
        let io = io::Error::new(io::ErrorKind::NotFound, "no such file");
        Report::from(io)
            .wrap("could not read '/etc/app.toml'")
            .wrap("service 'api' failed to start")
    }

    #[test]
    fn question_mark_converts_any_error() {
        fn f() -> Result<u8, Report> {
            Ok("300".parse::<u8>()?)
        }
        let r = f().unwrap_err();
        assert_eq!(r.to_string(), "number too large to fit in target type");
    }

    #[test]
    fn display_is_top_only() {
        assert_eq!(three_levels().to_string(), "service 'api' failed to start");
    }

    #[test]
    fn alternate_display_is_one_line_chain() {
        assert_eq!(
            format!("{:#}", three_levels()),
            "service 'api' failed to start: could not read '/etc/app.toml': no such file"
        );
        assert_eq!(format!("{:#}", Report::msg("alone")), "alone");
    }

    #[test]
    fn debug_is_multiline_report() {
        let expected = "service 'api' failed to start\n\
                        \n\
                        Caused by:\n    \
                        0: could not read '/etc/app.toml'\n    \
                        1: no such file";
        assert_eq!(format!("{:?}", three_levels()), expected);
    }

    #[test]
    fn debug_without_causes_has_no_section() {
        assert_eq!(format!("{:?}", Report::msg("plain")), "plain");
        assert_eq!(format!("{:?}", Report::from(Low)), "low-level failure");
    }

    #[test]
    fn chain_and_root_cause() {
        let r = three_levels();
        let msgs: Vec<String> = r.chain().map(|e| e.to_string()).collect();
        assert_eq!(msgs.len(), 3);
        assert_eq!(r.root_cause().to_string(), "no such file");
        let single = Report::from(Low);
        assert_eq!(single.root_cause().to_string(), "low-level failure");
    }

    #[test]
    fn downcast_finds_concrete_types_anywhere_in_chain() {
        let r = three_levels();
        let io = r.downcast_ref::<io::Error>().expect("io::Error in chain");
        assert_eq!(io.kind(), io::ErrorKind::NotFound);
        assert!(r.downcast_ref::<Low>().is_none());
        assert!(
            Report::from(Low)
                .wrap("ctx")
                .downcast_ref::<Low>()
                .is_some()
        );
    }

    #[test]
    fn run_success_writes_nothing() {
        let mut err = Vec::new();
        let code = run(|| Ok(()), &mut err);
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(err.is_empty());
    }

    #[test]
    fn run_failure_prints_report() {
        let mut err = Vec::new();
        let code = run(|| Err(three_levels()), &mut err);
        assert_eq!(code, ExitCode::FAILURE);
        let text = String::from_utf8(err).unwrap();
        assert!(text.starts_with("Error: service 'api' failed to start\n\nCaused by:\n"));
        assert!(text.ends_with("    1: no such file\n"));
    }

    #[test]
    fn report_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Report>();
    }

    #[test]
    fn settings_ok() {
        assert_eq!(
            parse_settings("threads=8,name=web").unwrap(),
            Settings {
                threads: 8,
                name: "web".into()
            }
        );
    }

    #[test]
    fn settings_errors() {
        let e = parse_settings("threads=8;name=web").unwrap_err();
        assert_eq!(e.to_string(), "expected 'threads=..,name=..'");

        let e = parse_settings("threads=999,name=web").unwrap_err();
        assert_eq!(
            format!("{e:#}"),
            "invalid thread count '999': number too large to fit in target type"
        );
        assert!(e.downcast_ref::<std::num::ParseIntError>().is_some());

        let e = parse_settings("threads=1,name=").unwrap_err();
        assert_eq!(format!("{e:?}"), "name must not be empty");
    }
}
