//! # ex07 — `dbg!`: the debugging macro that returns its argument  (★★)
//!
//! **Goal:** use `dbg!` effectively and know its semantics precisely.
//!
//! **Concepts:** `dbg!` returns its argument, prints to a specific stream,
//! moves non-`Copy` values, multi-argument form, release-build behaviour.
//!
//! **Hints:**
//! 1. You can wrap any sub-expression: `v.iter().map(|&x| dbg!(x * x)).sum()`.
//! 2. `dbg!(s)` moves `s`. What can you pass instead?
//! 3. Run the tests with `-- --nocapture` and look at where/how the output appears:
//!    `cargo test -p m00-exercises ex07 -- --nocapture`
//! 4. Read the docs: `std::dbg` (rustup doc --std, then search "dbg").
//!
//! **Run:** `cargo test -p m00-exercises ex07`

/// Where `dbg!` writes.
#[derive(Debug, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

/// Returns the sum of squares of `v`. Wrap each square in `dbg!` so you can see
/// them when running with `--nocapture`.
pub fn sum_of_squares(v: &[i32]) -> i32 {
    todo!()
}

/// Logs `s` with `dbg!` and returns `(s, s.len())`.
pub fn log_and_keep(s: String) -> (String, usize) {
    todo!()
}

/// Predict: what value does the expression `dbg!(1, "a")` evaluate to?
pub fn dbg_pair_value() -> (i32, &'static str) {
    todo!()
}

/// Predict: which stream does `dbg!` print to?
pub fn dbg_stream() -> Stream {
    todo!()
}

/// Predict: does `dbg!` still print in a `--release` build?
pub fn dbg_prints_in_release() -> bool {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sum_of_squares_basic() {
        assert_eq!(sum_of_squares(&[1, 2, 3]), 14);
    }

    #[test]
    fn sum_of_squares_negatives_and_empty() {
        assert_eq!(sum_of_squares(&[-3, 4]), 25);
        assert_eq!(sum_of_squares(&[]), 0);
    }

    #[test]
    fn log_and_keep_returns_input() {
        let (s, n) = log_and_keep("héllo".to_string());
        assert_eq!(s, "héllo");
        // len() is in BYTES (UTF-8): 'é' takes 2 bytes.
        assert_eq!(n, 6);
    }

    #[test]
    fn dbg_pair_value_matches() {
        let actual = dbg!(1, "a");
        assert_eq!(dbg_pair_value(), actual);
    }

    #[test]
    fn dbg_stream_is_correct() {
        assert_eq!(dbg_stream(), Stream::Stderr);
    }

    #[test]
    fn dbg_release_behaviour() {
        assert!(dbg_prints_in_release());
    }
}
