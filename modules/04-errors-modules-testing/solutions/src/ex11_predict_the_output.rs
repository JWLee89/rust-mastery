//! # ex11 — Predict the output (★★)
//!
//! **Goal:** build accurate mental models of std's error messages, `?`
//! short-circuiting, and error sizes. For each `qNN` function, read the
//! snippet in its doc comment, **predict** the answer on paper, then return
//! it. Each test computes the real value and compares.
//!
//! Don't run the snippet first — the point is to find out where your mental
//! model is wrong. Write down every miss in your notes.
//!
//! **Run:** `cargo test -p m04-exercises ex11`

/// What does this print?
/// ```text
/// println!("{}", "12a".parse::<u8>().unwrap_err());
/// ```
pub fn q01() -> &'static str {
    "invalid digit found in string"
}

/// What does this print?
/// ```text
/// println!("{}", "256".parse::<u8>().unwrap_err());
/// ```
pub fn q02() -> &'static str {
    "number too large to fit in target type"
}

/// What does this print? (Careful: `u32`, a minus sign.)
/// ```text
/// println!("{:?}", "-1".parse::<u32>().unwrap_err());
/// ```
pub fn q03() -> &'static str {
    // Unsigned types don't accept a sign at all, so it's not "too small".
    "ParseIntError { kind: InvalidDigit }"
}

/// What does this print? (`i8`, below the minimum.)
/// ```text
/// println!("{}", "-129".parse::<i8>().unwrap_err());
/// ```
pub fn q04() -> &'static str {
    "number too small to fit in target type"
}

/// How many times does the closure passed to `map` run?
/// ```text
/// let mut calls = 0;
/// let r: Result<Vec<i32>, _> = ["1", "2", "x", "4", "y"]
///     .iter()
///     .map(|s| { calls += 1; s.parse::<i32>() })
///     .collect();
/// ```
pub fn q05() -> usize {
    // `collect` into `Result` stops pulling items at the first `Err`.
    3
}

/// `size_of::<Result<u32, Box<dyn std::error::Error>>>()` on a 64-bit target?
pub fn q06() -> usize {
    // Box<dyn Error> is 16 bytes (data ptr + vtable ptr) and its data pointer
    // is non-null, so the `Ok` case hides in the null niche: no extra tag.
    16
}

/// `size_of::<std::io::Error>()` on a 64-bit target?
pub fn q07() -> usize {
    // std bit-packs io::Error's representation into one tagged pointer.
    8
}

/// What is `v`?
/// ```text
/// fn f(x: Option<i32>) -> Option<i32> { let y = x?; Some(y * 2) }
/// let v = [f(Some(1)), f(None), f(Some(5))];
/// ```
pub fn q08() -> [Option<i32>; 3] {
    [Some(2), None, Some(10)]
}

/// `fn main() -> Result<(), E>` returns `Err(e)`. Which formatting trait does
/// the runtime use to print `e`? Answer `"Display"` or `"Debug"`.
pub fn q09() -> &'static str {
    // The `Termination` impl prints `Error: {e:?}` to stderr and exits with 1.
    // That's why application error types often implement Debug by delegating
    // to a pretty report (see ex16).
    "Debug"
}

/// What does this evaluate to? (`Result<i32, ParseIntError>: Sum`.)
/// ```text
/// let r: Result<i32, _> = ["1", "2", "3"].iter().map(|s| s.parse::<i32>()).sum();
/// r.map(|n| n * 10)
/// ```
pub fn q10() -> Result<i32, std::num::ParseIntError> {
    Ok(60)
}

/// What does this print?
/// ```text
/// let e: Box<dyn std::error::Error> = "boom".into();
/// println!("{e} / {e:?}");
/// ```
pub fn q11() -> &'static str {
    // The private std wrapper's Debug delegates to `str`'s Debug: quoted.
    "boom / \"boom\""
}

/// What does this print?
/// ```text
/// println!("{}", "".parse::<f64>().unwrap_err());
/// ```
pub fn q12() -> &'static str {
    "cannot parse float from empty string"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;
    use std::mem::size_of;

    #[test]
    fn q01_display_invalid_digit() {
        assert_eq!(q01(), "12a".parse::<u8>().unwrap_err().to_string());
    }

    #[test]
    fn q02_display_overflow() {
        assert_eq!(q02(), "256".parse::<u8>().unwrap_err().to_string());
    }

    #[test]
    fn q03_debug_negative_unsigned() {
        assert_eq!(q03(), format!("{:?}", "-1".parse::<u32>().unwrap_err()));
    }

    #[test]
    fn q04_display_underflow() {
        assert_eq!(q04(), "-129".parse::<i8>().unwrap_err().to_string());
    }

    #[test]
    fn q05_collect_short_circuits() {
        let mut calls = 0;
        let r: Result<Vec<i32>, _> = ["1", "2", "x", "4", "y"]
            .iter()
            .map(|s| {
                calls += 1;
                s.parse::<i32>()
            })
            .collect();
        assert!(r.is_err());
        assert_eq!(q05(), calls);
    }

    #[test]
    fn q06_size_of_result_box_dyn_error() {
        assert_eq!(q06(), size_of::<Result<u32, Box<dyn Error>>>());
    }

    #[test]
    fn q07_size_of_io_error() {
        assert_eq!(q07(), size_of::<std::io::Error>());
    }

    #[test]
    fn q08_question_mark_on_option() {
        fn f(x: Option<i32>) -> Option<i32> {
            let y = x?;
            Some(y * 2)
        }
        assert_eq!(q08(), [f(Some(1)), f(None), f(Some(5))]);
    }

    #[test]
    fn q09_termination_uses_debug() {
        // Not directly observable from a unit test; the README shows the
        // real program output. This test pins the expected answer.
        assert_eq!(q09().to_lowercase(), "debug");
    }

    #[test]
    fn q10_result_sum() {
        let r: Result<i32, _> = ["1", "2", "3"].iter().map(|s| s.parse::<i32>()).sum();
        assert_eq!(q10(), r.map(|n| n * 10));
    }

    #[test]
    fn q11_string_error_display_vs_debug() {
        let e: Box<dyn Error> = "boom".into();
        assert_eq!(q11(), format!("{e} / {e:?}"));
    }

    #[test]
    fn q12_float_empty() {
        assert_eq!(q12(), "".parse::<f64>().unwrap_err().to_string());
    }
}
