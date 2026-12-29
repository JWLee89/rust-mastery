//! # ex15 — Collatz, and driving `cargo test` filters  (★★)
//!
//! **Goal:** implement two functions, then practice running *subsets* of tests.
//! The tests are grouped in nested modules (`basics`, `edge_cases`, `slow`), so
//! their full paths look like `ex15_test_filters::tests::edge_cases::zero_is_none`.
//!
//! Try every one of these and predict how many tests run before you press enter:
//! ```text
//! cargo test -p m00-exercises ex15                       # substring filter
//! cargo test -p m00-exercises ex15::tests::edge_cases    # one module
//! cargo test -p m00-exercises zero_is_none               # one test by name
//! cargo test -p m00-exercises ex15 -- --list             # list, don't run
//! cargo test -p m00-exercises ex15 -- --ignored          # only ignored tests
//! cargo test -p m00-exercises ex15 --release -- --include-ignored  # all, optimized
//! cargo test -p m00-exercises -- --exact ex15_test_filters::tests::basics::small_numbers
//! cargo test -p m00-exercises ex15 -- --skip basics      # exclude a substring
//! ```
//!
//! **Concepts:** Collatz (n even → n/2, n odd → 3n+1), `while`, `mut` params,
//! `Option` returns, test name filters, `--ignored`, `--exact`, `--skip`, `--list`.
//!
//! **Hints:**
//! 1. Count iterations of a `while n != 1` loop.
//! 2. `longest_under`: track the best `(n, steps)`; replace only when strictly greater.
//! 3. `Option::is_none_or` (stable since 1.82) is handy: `best.is_none_or(|(_, s)| steps > s)`.
//!
//! **Run:** `cargo test -p m00-exercises ex15`

/// Number of Collatz steps to reach 1. `None` for 0 (it never reaches 1).
pub fn collatz_steps(n: u64) -> Option<u32> {
    todo!()
}

/// The `n` in `1..limit` with the most steps (smallest `n` on ties), with its step count.
/// `None` if the range `1..limit` is empty.
pub fn longest_under(limit: u64) -> Option<(u64, u32)> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    mod basics {
        use super::*;

        #[test]
        fn one_takes_zero_steps() {
            assert_eq!(collatz_steps(1), Some(0));
        }

        #[test]
        fn small_numbers() {
            assert_eq!(collatz_steps(2), Some(1));
            assert_eq!(collatz_steps(3), Some(7));
            assert_eq!(collatz_steps(6), Some(8));
            assert_eq!(collatz_steps(27), Some(111));
        }

        #[test]
        fn longest_under_ten() {
            assert_eq!(longest_under(10), Some((9, 19)));
        }
    }

    mod edge_cases {
        use super::*;

        #[test]
        fn zero_is_none() {
            assert_eq!(collatz_steps(0), None);
        }

        #[test]
        fn empty_ranges() {
            assert_eq!(longest_under(0), None);
            assert_eq!(longest_under(1), None);
            assert_eq!(longest_under(2), Some((1, 0)));
        }

        #[test]
        fn power_of_two_halves_straight_down() {
            assert_eq!(collatz_steps(1 << 40), Some(40));
        }
    }

    mod slow {
        use super::*;

        #[test]
        #[ignore = "slow in debug builds; run with -- --ignored (try --release too)"]
        fn longest_under_one_million() {
            assert_eq!(longest_under(1_000_000), Some((837_799, 524)));
        }
    }
}
