//! Solution: ex02 — `format!` fundamentals.
//!
//! Alternative approaches: `price_tag` could use `f64` and `{:.2}`, but money in
//! floating point is a classic bug source (0.1 + 0.2 != 0.3). Integer cents are exact.

/// "Name: Ada, Age: 36"
pub fn greeting_line(name: &str, age: u32) -> String {
    // Inline captured identifiers: only plain identifiers work inside `{}`,
    // not expressions like `{user.name}` — bind to a local first.
    format!("Name: {name}, Age: {age}")
}

/// 1234 -> "$12.34", 5 -> "$0.05"
pub fn price_tag(cents: u64) -> String {
    // `{:02}` = width 2, pad with zeros. Integer `/` and `%` are exact.
    format!("${}.{:02}", cents / 100, cents % 100)
}

/// Right-aligns `s` in a field of `width` characters (never truncates).
pub fn right_align(s: &str, width: usize) -> String {
    // `width$` takes the width from a variable (runtime width).
    format!("{s:>width$}")
}

/// 0.123 -> "12.3%"
pub fn percent(ratio: f64) -> String {
    // `{:.1}` rounds to one decimal place. The multiplication happens first,
    // because format args must be identifiers or positional expressions.
    let pct = ratio * 100.0;
    format!("{pct:.1}%")
}

/// ["a", "b", "c"] -> "a, b, c"
pub fn join_words(words: &[&str]) -> String {
    // `join` computes the exact output length first, so it allocates once.
    // A loop with `push_str` + "is this the last one?" logic is more error-prone.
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
