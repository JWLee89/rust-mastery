//! # ex05 — Hygiene, single evaluation and `$crate`
//!
//! **Difficulty:** ★★
//!
//! **Goal:** write four small macros that are *correct* in the ways naive macros are not, and
//! predict one hygiene outcome.
//!
//! * `square!(e)` — `e * e`, but `e` must be evaluated **exactly once** (`square!(next())` must
//!   call `next` once). The naive `$e * $e` evaluates it twice.
//! * `swap_vars!(a, b)` — swaps two *places* (variables, fields, `v[i]`... anything assignable).
//! * `my_assert_eq!(left, right)` and `my_assert_eq!(left, right, "fmt {}", args...)` — like
//!   `assert_eq!`: evaluates each side once, compares by reference (must not move its arguments!),
//!   and panics with
//!   `assertion failed: left == right\n  left: <Debug>\n right: <Debug>` (plus `: <message>` after
//!   `right` on its own line if a message is given; see the tests for the exact text).
//! * `checked_div!(a, b)` — exported with `#[macro_export]`; expands to a call of the helper
//!   function `checked_div_impl` **through `$crate`**, so it works from any module or crate
//!   without importing the helper.
//! * `predict_hygiene()` — return the value the snippet in its doc comment produces.
//!
//! **Concepts:** hygiene of local variables (mixed-site hygiene), single evaluation via
//! `match`, `$crate`, `#[doc(hidden)]` helpers, `tt` repetitions to forward format arguments.
//!
//! **Hints (progressive):**
//! 1. `match $e { v => v * v }` binds the value once. The macro's `v` can't clash with a caller's
//!    `v` thanks to hygiene. std's `assert_eq!` uses the same `match` trick:
//!    `match (&$left, &$right) { (l, r) => ... }`. Why `match` and not `let`? Temporaries in the
//!    scrutinee live until the end of the `match`, so `my_assert_eq!(s.as_str(), "x")`-style borrows
//!    of temporaries stay valid.
//! 2. `swap_vars!`: `::core::mem::swap(&mut $a, &mut $b)`. Which fragment? `expr` accepts places.
//! 3. Forward a format string + arguments with `$($arg:tt)+` and then `format_args!($($arg)+)`.
//! 4. `$crate` expands to the path of the crate that *defined* the macro (`crate` inside it,
//!    `::m12_exercises` outside), so `$crate::ex05_hygiene::checked_div_impl($a, $b)` always resolves.
//!
//! **Run:** `cargo test -p m12-exercises ex05`

/// Evaluates its argument once, then multiplies it by itself.
macro_rules! square {
    ($e:expr) => {
        // Bind once. A `let` inside a block would work too (`{ let v = $e; v * v }`); `match` is
        // the std convention because of temporary lifetime extension in the scrutinee.
        match $e {
            v => v * v,
        }
    };
}

/// Swaps two places.
macro_rules! swap_vars {
    ($a:expr, $b:expr) => {
        ::core::mem::swap(&mut $a, &mut $b)
    };
}

/// A re-implementation of `assert_eq!`.
macro_rules! my_assert_eq {
    ($left:expr, $right:expr $(,)?) => {
        // Compare through references so the arguments are not moved (assert_eq!(v, w) must not
        // consume `v`), and evaluate each side exactly once.
        match (&$left, &$right) {
            (l, r) => {
                if !(*l == *r) {
                    panic!("assertion failed: left == right\n  left: {:?}\n right: {:?}", l, r);
                }
            }
        }
    };
    ($left:expr, $right:expr, $($arg:tt)+) => {
        match (&$left, &$right) {
            (l, r) => {
                if !(*l == *r) {
                    // `format_args!` builds the message lazily without allocating a String.
                    panic!(
                        "assertion failed: left == right\n  left: {:?}\n right: {:?}\n{}",
                        l,
                        r,
                        format_args!($($arg)+)
                    );
                }
            }
        }
    };
}

/// Division that returns `None` on division by zero. Expands to a call through `$crate`.
#[macro_export]
macro_rules! checked_div {
    ($a:expr, $b:expr) => {
        $crate::ex05_hygiene_and_crate::checked_div_impl($a, $b)
    };
}

/// Implementation detail of `checked_div!`. It must be `pub` (the expansion lives in the
/// *caller's* crate), so we hide it from docs instead. This is the standard idiom: serde, tokio and
/// std's own macros expand to calls of public-but-hidden (or unstable) helpers the same way.
#[doc(hidden)]
pub fn checked_div_impl(a: i64, b: i64) -> Option<i64> {
    a.checked_div(b)
}

/// Predict the output **without running it**:
///
/// ```
/// macro_rules! with_a {
///     ($e:expr) => {{
///         let a = 10;
///         $e + a
///     }};
/// }
/// let a = 1;
/// let result = with_a!(a * 2);
/// # assert_eq!(result, 12);
/// ```
///
/// What is `result`?
pub fn predict_hygiene() -> i32 {
    // 12. The `a` inside `$e` was written at the call site, so it resolves to the caller's `a = 1`
    // (1 * 2 = 2). The `a` in `+ a` was written in the macro, so it is the macro's `a = 10`. Two
    // different variables that happen to share a spelling: 2 + 10 = 12. A C preprocessor would
    // give 10 * 2 + 10 = 30.
    12
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_basic() {
        let x: i32 = square!(7);
        let y: f64 = square!(1.5);
        assert_eq!(x, 49);
        assert_eq!(y, 2.25);
    }

    #[test]
    fn square_respects_precedence() {
        // The naive `$e * $e` would still be fine here because `expr` fragments are
        // parenthesized as a unit, unlike C macros. Know why.
        let n: i32 = square!(2 + 3);
        assert_eq!(n, 25);
    }

    #[test]
    fn square_evaluates_once() {
        let mut calls = 0;
        let mut next = || {
            calls += 1;
            calls * 3
        };
        let n: i32 = square!(next());
        assert_eq!(n, 9);
        assert_eq!(calls, 1);
    }

    #[test]
    fn square_does_not_capture_caller_names() {
        let v = 4;
        let n: i32 = square!(v + 1);
        assert_eq!(n, 25);
    }

    #[test]
    fn swap_places() {
        let mut a = String::from("a");
        let mut b = String::from("b");
        swap_vars!(a, b);
        assert_eq!((a.as_str(), b.as_str()), ("b", "a"));

        let mut pair = (1, 2);
        swap_vars!(pair.0, pair.1);
        assert_eq!(pair, (2, 1));
    }

    #[test]
    fn my_assert_eq_passes_and_does_not_move() {
        let v = vec![1, 2];
        let w = vec![1, 2];
        my_assert_eq!(v, w);
        my_assert_eq!(v, w, "with message {}", 1);
        assert_eq!(v.len() + w.len(), 4); // still usable
    }

    #[test]
    fn my_assert_eq_evaluates_once() {
        let mut n = 0;
        let mut bump = || {
            n += 1;
            n
        };
        my_assert_eq!(bump(), 1);
        drop(bump);
        assert_eq!(n, 1);
    }

    #[test]
    #[should_panic(expected = "assertion failed: left == right\n  left: 1\n right: 2")]
    fn my_assert_eq_message() {
        my_assert_eq!(1, 2);
    }

    #[test]
    #[should_panic(expected = " right: \"b\"\nlabels differ for id 7")]
    fn my_assert_eq_custom_message() {
        my_assert_eq!("a", "b", "labels differ for id {}", 7);
    }

    #[test]
    fn checked_div_via_crate_path() {
        mod elsewhere {
            pub fn go() -> (Option<i64>, Option<i64>) {
                (crate::checked_div!(10, 3), crate::checked_div!(1, 0))
            }
        }
        assert_eq!(elsewhere::go(), (Some(3), None));
    }

    #[test]
    fn hygiene_prediction() {
        assert_eq!(predict_hygiene(), 12);
    }
}
