//! Solution: ex06 — Predict the output (format mini-language).
//!
//! The rules behind the answers:
//! - Default alignment: strings/chars LEFT, numbers RIGHT.
//! - Centering puts the extra padding char on the RIGHT.
//! - For floats, `{}` (Display) prints the shortest string that round-trips,
//!   so `1.0` displays as `1`, while `{:?}` (Debug) always shows the `.0`.
//! - Precision on a string (`{:.3}`) truncates it.
//! - `{{` / `}}` escape braces.

pub fn a01() -> &'static str {
    "    ab|" // format!("{:>6}|", "ab")
}
pub fn a02() -> &'static str {
    "ab    |" // format!("{:<6}|", "ab")
}
pub fn a03() -> &'static str {
    "  ab   |" // format!("{:^7}|", "ab") — 5 pad chars: 2 left, 3 right
}
pub fn a04() -> &'static str {
    "0012.35" // format!("{:07.2}", 12.34567) — width 7 INCLUDES the '.' and decimals
}
pub fn a05() -> &'static str {
    "\"hi\"" // format!("{:?}", "hi") — Debug quotes and escapes strings
}
pub fn a06() -> &'static str {
    "1" // format!("{}", 1.0_f64)
}
pub fn a07() -> &'static str {
    "1.0" // format!("{:?}", 1.0_f64)
}
pub fn a08() -> &'static str {
    "+5" // format!("{:+}", 5)
}
pub fn a09() -> &'static str {
    "a-a-b" // format!("{0}-{0}-{1}", "a", "b")
}
pub fn a10() -> &'static str {
    "abc" // format!("{:.3}", "abcdef")
}
pub fn a11() -> &'static str {
    "0.30000000000000004" // format!("{}", 0.1 + 0.2) — IEEE-754, not a Rust quirk
}
pub fn a12() -> &'static str {
    "1.2345e3" // format!("{:e}", 1234.5)
}
pub fn a13() -> &'static str {
    "{x}" // format!("{{{}}}", "x")
}
pub fn a14() -> &'static str {
    "   42|ab   |" // format!("{:5}|{:5}|", 42, "ab")
}
pub fn a15() -> &'static str {
    "'c' \"q\\\"t\"" // format!("{:?} {:?}", 'c', "q\"t")
}
pub fn a16() -> &'static str {
    "[1, 2] (1, \"x\")" // format!("{:?} {:?}", [1, 2], (1, "x"))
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
