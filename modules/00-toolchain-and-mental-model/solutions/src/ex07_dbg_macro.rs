//! Solution: ex07 — `dbg!`: the debugging macro that returns its argument.
//!
//! Key facts:
//! - `dbg!(expr)` prints `[file:line:col] expr = {:#?}` to **stderr** and returns `expr`
//!   by value (it *moves* non-Copy values — pass `&x` to keep ownership).
//! - `dbg!(a, b)` returns the tuple `(a, b)`; `dbg!()` just prints the location.
//! - It is NOT compiled out in release builds (unlike `debug_assert!`), so never
//!   commit it: enable `clippy::dbg_macro` (restriction group) in CI to catch strays.

/// Where `dbg!` writes.
#[derive(Debug, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

/// Sum of squares, instrumented with `dbg!` on each square.
pub fn sum_of_squares(v: &[i32]) -> i32 {
    // Because dbg! returns its argument, it can wrap any sub-expression
    // without restructuring code. Remove it before committing.
    v.iter().map(|&x| dbg!(x * x)).sum()
}

/// Logs `s` with `dbg!` and still returns it along with its length.
pub fn log_and_keep(s: String) -> (String, usize) {
    // `dbg!(s)` would MOVE `s` into the macro (and back out as its return value);
    // borrowing with `&s` keeps it simple.
    dbg!(&s);
    let n = s.len();
    (s, n)
}

/// What does `dbg!(1, "a")` evaluate to?
pub fn dbg_pair_value() -> (i32, &'static str) {
    (1, "a")
}

/// Which stream does `dbg!` print to?
pub fn dbg_stream() -> Stream {
    // stderr: so it doesn't corrupt program output piped to another program.
    Stream::Stderr
}

/// Does `dbg!` still print in a `--release` build?
pub fn dbg_prints_in_release() -> bool {
    true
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
