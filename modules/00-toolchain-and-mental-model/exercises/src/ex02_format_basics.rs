//! # ex02 — `format!` fundamentals  (★ warmup)
//!
//! **Goal:** get fluent with the format mini-language you will use every day:
//! inline args, zero padding, runtime widths, precision.
//!
//! **Concepts:** `format!`, `{name}` inline capture, `{:02}`, `{:>width$}`, `{:.1}`,
//! integer division/remainder, `slice::join`.
//!
//! **Hints:**
//! 1. `format!("{x}")` captures the local `x`; you cannot write `{a + b}`.
//! 2. Zero-pad to 2 digits: `{:02}`.
//! 3. Runtime width: `format!("{s:>width$}")` where `width: usize` is in scope.
//! 4. Precision: `{:.1}`. Compute `ratio * 100.0` into a local first.
//! 5. `["a","b"].join(", ")`.
//!
//! **Run:** `cargo test -p m00-exercises ex02`

/// Returns `"Name: <name>, Age: <age>"`.
pub fn greeting_line(name: &str, age: u32) -> String {
    format!("Name: {name}, Age: {age}")
}

/// Formats integer cents as dollars: `1234 -> "$12.34"`, `5 -> "$0.05"`.
pub fn price_tag(cents: u64) -> String {
    let dollars = cents as f64 / 100.0;
    format!("${:.2}", dollars)
}

/// Right-aligns `s` in a field `width` wide. Longer strings are NOT truncated.
pub fn right_align(s: &str, width: usize) -> String {
    format!("{s:>width$}")
}

/// Formats a ratio as a percentage with one decimal: `0.123 -> "12.3%"`.
pub fn percent(ratio: f64) -> String {
    format!("{:.1}%", ratio * 100.0)
}

/// Joins words with `", "`.
pub fn join_words(words: &[&str]) -> String {
    words.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greeting_line_basic() {
        assert_eq!(greeting_line("Ada", 36), "Name: Ada, Age: 36");
    }

    #[test]
    fn greeting_line_zero_age() {
        assert_eq!(greeting_line("Baby", 0), "Name: Baby, Age: 0");
    }

    #[test]
    fn price_tag_pads_cents() {
        assert_eq!(price_tag(1234), "$12.34");
        assert_eq!(price_tag(5), "$0.05");
        assert_eq!(price_tag(100), "$1.00");
        assert_eq!(price_tag(0), "$0.00");
    }

    #[test]
    fn price_tag_large() {
        assert_eq!(price_tag(123_456_789), "$1234567.89");
    }

    #[test]
    fn right_align_pads_left() {
        assert_eq!(right_align("ab", 5), "   ab");
    }

    #[test]
    fn right_align_never_truncates() {
        assert_eq!(right_align("abcdef", 3), "abcdef");
        assert_eq!(right_align("", 2), "  ");
    }

    #[test]
    fn percent_rounds_to_one_decimal() {
        assert_eq!(percent(0.123), "12.3%");
        assert_eq!(percent(1.0), "100.0%");
        assert_eq!(percent(0.0), "0.0%");
        assert_eq!(percent(0.5678), "56.8%");
    }

    #[test]
    fn join_words_cases() {
        assert_eq!(join_words(&["a", "b", "c"]), "a, b, c");
        assert_eq!(join_words(&["solo"]), "solo");
        assert_eq!(join_words(&[]), "");
    }
}
