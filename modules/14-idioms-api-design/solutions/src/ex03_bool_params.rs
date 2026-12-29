//! # ex03 — Kill the boolean parameters
//!
//! **Difficulty:** ★★ (refactor-to-idiomatic)
//!
//! **Goal:** the original API was
//!
//! ```text
//! fn format_name(first: &str, last: &str, reverse: bool, upper: bool) -> String
//! format_name("Ada", "Lovelace", true, false)   // which bool is which?
//!
//! fn run_with_retry(retry: bool, max_attempts: u32, op: ...)   // what does (false, 5) mean?
//! ```
//!
//! Replace the bools with enums so every call site reads like prose, and so illegal combinations
//! (like "don't retry, but up to 5 times") cannot even be written.
//!
//! **Concepts:** two-variant enums instead of `bool` (clippy `fn_params_excessive_bools`,
//! pedantic), enums carrying data, `#[derive(Default)]` with `#[default]`, `FnMut` callbacks.
//!
//! **Hints (progressive):**
//! 1. `NameStyle` bundles the two choices; derive `Default` and mark the default variants with
//!    `#[default]`.
//! 2. In `format_name`, build the string for the chosen `Order` first, then apply the `Case`.
//! 3. `run_with_retry`: compute the total number of attempts from the policy (`Never` = 1,
//!    `Times(n)` = 1 + n), then loop calling `op(attempt)` starting at attempt 0; return the first
//!    `Ok`, or the *last* `Err`.
//!
//! **Run:** `cargo test -p m14-exercises ex03`

/// Which name comes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    /// "Ada Lovelace"
    #[default]
    FirstLast,
    /// "Lovelace, Ada"
    LastFirst,
}

/// Letter case of the output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Case {
    #[default]
    Preserve,
    Upper,
}

/// Grouping options in a struct gives one place to add a third option later without breaking
/// every caller (with `..Default::default()` at call sites).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NameStyle {
    pub order: Order,
    pub case: Case,
}

pub fn format_name(first: &str, last: &str, style: NameStyle) -> String {
    let joined = match style.order {
        Order::FirstLast => format!("{first} {last}"),
        Order::LastFirst => format!("{last}, {first}"),
    };
    match style.case {
        Case::Preserve => joined,
        Case::Upper => joined.to_uppercase(),
    }
}

/// The data lives *inside* the variant that needs it: there is no "retries count" when retrying
/// is off. Compare `(bool, u32)`, which has 2 * 2^32 states of which ~half are nonsense.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryPolicy {
    Never,
    /// Retry up to `n` additional times after the first failure.
    Times(u32),
}

impl RetryPolicy {
    fn total_attempts(self) -> u32 {
        match self {
            RetryPolicy::Never => 1,
            RetryPolicy::Times(n) => n.saturating_add(1),
        }
    }
}

/// Call `op(attempt)` (attempt = 0, 1, 2, ...) until it succeeds or attempts run out.
/// Returns the first `Ok` or the last `Err`.
pub fn run_with_retry<T, E>(
    policy: RetryPolicy,
    mut op: impl FnMut(u32) -> Result<T, E>,
) -> Result<T, E> {
    let last = policy.total_attempts() - 1;
    let mut attempt = 0;
    loop {
        match op(attempt) {
            Ok(v) => return Ok(v),
            Err(e) if attempt == last => return Err(e),
            Err(_) => attempt += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_style_is_first_last_preserve() {
        assert_eq!(
            format_name("Ada", "Lovelace", NameStyle::default()),
            "Ada Lovelace"
        );
    }

    #[test]
    fn last_first_upper() {
        let style = NameStyle {
            order: Order::LastFirst,
            case: Case::Upper,
        };
        assert_eq!(format_name("Ada", "Lovelace", style), "LOVELACE, ADA");
    }

    #[test]
    fn struct_update_syntax_reads_well() {
        let style = NameStyle {
            case: Case::Upper,
            ..Default::default()
        };
        assert_eq!(format_name("grace", "hopper", style), "GRACE HOPPER");
        let style = NameStyle {
            order: Order::LastFirst,
            ..Default::default()
        };
        assert_eq!(format_name("grace", "hopper", style), "hopper, grace");
    }

    #[test]
    fn never_calls_once() {
        let mut calls = 0;
        let r: Result<(), &str> = run_with_retry(RetryPolicy::Never, |_| {
            calls += 1;
            Err("boom")
        });
        assert_eq!(r, Err("boom"));
        assert_eq!(calls, 1);
    }

    #[test]
    fn times_n_calls_n_plus_one_and_returns_last_error() {
        let mut seen = Vec::new();
        let r: Result<(), u32> = run_with_retry(RetryPolicy::Times(3), |attempt| {
            seen.push(attempt);
            Err(attempt)
        });
        assert_eq!(seen, [0, 1, 2, 3]);
        assert_eq!(r, Err(3));
    }

    #[test]
    fn stops_at_first_success() {
        let mut calls = 0;
        let r: Result<&str, ()> = run_with_retry(RetryPolicy::Times(10), |attempt| {
            calls += 1;
            if attempt == 2 { Ok("done") } else { Err(()) }
        });
        assert_eq!(r, Ok("done"));
        assert_eq!(calls, 3);
    }

    #[test]
    fn times_zero_is_same_as_never() {
        let mut calls = 0;
        let _ = run_with_retry::<(), ()>(RetryPolicy::Times(0), |_| {
            calls += 1;
            Err(())
        });
        assert_eq!(calls, 1);
    }
}
