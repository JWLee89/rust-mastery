//! # ex06 — Predict the output: the format mini-language  (★★)
//!
//! **Goal:** build an exact mental model of `format!`. For each function, write the
//! string you PREDICT the given `format!` call produces. **Do not run code or read
//! the tests first** — commit to an answer, then run the tests and study every miss.
//!
//! **Concepts:** alignment `< ^ >`, default alignment per type, width, fill, zero
//! padding, precision on floats and strings, `+`, positional args, `{:e}`, `{{ }}`,
//! Display vs Debug for floats/strings/chars/collections.
//!
//! **Hints:**
//! 1. Strings align left by default, numbers right.
//! 2. When centering doesn't divide evenly, the extra space goes on one side — which?
//! 3. `{}` on `1.0_f64` vs `{:?}` on `1.0_f64` differ.
//! 4. Precision on a string truncates.
//!
//! **Run:** `cargo test -p m00-exercises ex06`

/// Predict: `format!("{:>6}|", "ab")`
pub fn a01() -> &'static str {
    todo!()
}

/// Predict: `format!("{:<6}|", "ab")`
pub fn a02() -> &'static str {
    todo!()
}

/// Predict: `format!("{:^7}|", "ab")`
pub fn a03() -> &'static str {
    todo!()
}

/// Predict: `format!("{:07.2}", 12.34567)`
pub fn a04() -> &'static str {
    todo!()
}

/// Predict: `format!("{:?}", "hi")`
pub fn a05() -> &'static str {
    todo!()
}

/// Predict: `format!("{}", 1.0_f64)`
pub fn a06() -> &'static str {
    todo!()
}

/// Predict: `format!("{:?}", 1.0_f64)`
pub fn a07() -> &'static str {
    todo!()
}

/// Predict: `format!("{:+}", 5)`
pub fn a08() -> &'static str {
    todo!()
}

/// Predict: `format!("{0}-{0}-{1}", "a", "b")`
pub fn a09() -> &'static str {
    todo!()
}

/// Predict: `format!("{:.3}", "abcdef")`
pub fn a10() -> &'static str {
    todo!()
}

/// Predict: `format!("{}", 0.1 + 0.2)`
pub fn a11() -> &'static str {
    todo!()
}

/// Predict: `format!("{:e}", 1234.5)`
pub fn a12() -> &'static str {
    todo!()
}

/// Predict: `format!("{{{}}}", "x")`
pub fn a13() -> &'static str {
    todo!()
}

/// Predict: `format!("{:5}|{:5}|", 42, "ab")`
pub fn a14() -> &'static str {
    todo!()
}

/// Predict: `format!("{:?} {:?}", 'c', "q\"t")`
pub fn a15() -> &'static str {
    todo!()
}

/// Predict: `format!("{:?} {:?}", [1, 2], (1, "x"))`
pub fn a16() -> &'static str {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a01_right_align() {
        assert_eq!(a01(), format!("{:>6}|", "ab"));
    }
    #[test]
    fn a02_left_align() {
        assert_eq!(a02(), format!("{:<6}|", "ab"));
    }
    #[test]
    fn a03_center() {
        assert_eq!(a03(), format!("{:^7}|", "ab"));
    }
    #[test]
    fn a04_zero_pad_precision() {
        assert_eq!(a04(), format!("{:07.2}", 12.34567));
    }
    #[test]
    fn a05_debug_str() {
        assert_eq!(a05(), format!("{:?}", "hi"));
    }
    #[test]
    fn a06_display_float() {
        assert_eq!(a06(), format!("{}", 1.0_f64));
    }
    #[test]
    fn a07_debug_float() {
        assert_eq!(a07(), format!("{:?}", 1.0_f64));
    }
    #[test]
    fn a08_sign() {
        assert_eq!(a08(), format!("{:+}", 5));
    }
    #[test]
    fn a09_positional() {
        assert_eq!(a09(), format!("{0}-{0}-{1}", "a", "b"));
    }
    #[test]
    fn a10_string_precision_truncates() {
        assert_eq!(a10(), format!("{:.3}", "abcdef"));
    }
    #[test]
    fn a11_float_sum() {
        assert_eq!(a11(), format!("{}", 0.1 + 0.2));
    }
    #[test]
    fn a12_scientific() {
        assert_eq!(a12(), format!("{:e}", 1234.5));
    }
    #[test]
    fn a13_escaped_braces() {
        assert_eq!(a13(), format!("{{{}}}", "x"));
    }
    #[test]
    fn a14_default_alignment() {
        assert_eq!(a14(), format!("{:5}|{:5}|", 42, "ab"));
    }
    #[test]
    fn a15_debug_escapes() {
        assert_eq!(a15(), format!("{:?} {:?}", 'c', "q\"t"));
    }
    #[test]
    fn a16_debug_collections() {
        assert_eq!(a16(), format!("{:?} {:?}", [1, 2], (1, "x")));
    }
}
