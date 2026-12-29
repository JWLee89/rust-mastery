//! Solution: ex14 — Refactor to idiomatic Rust (listen to clippy).
//!
//! The original code:
//!
//! ```text
//! pub fn count_vowels(s: &String) -> usize {
//!     let mut count = 0;
//!     let chars: Vec<char> = s.chars().collect();
//!     for i in 0..chars.len() {
//!         if chars[i] == 'a' || chars[i] == 'e' || chars[i] == 'i' || chars[i] == 'o' || chars[i] == 'u' {
//!             count = count + 1;
//!         }
//!     }
//!     return count;
//! }
//!
//! pub fn average(v: &Vec<f64>) -> Option<f64> {
//!     if v.len() == 0 {
//!         return None;
//!     }
//!     let mut sum = 0.0;
//!     for i in 0..v.len() {
//!         sum += v[i];
//!     }
//!     return Some(sum / v.len() as f64);
//! }
//!
//! pub fn shout(s: &String) -> String {
//!     let mut out = String::new();
//!     for c in s.chars() {
//!         out.push_str(&c.to_uppercase().to_string());
//!     }
//!     out.push_str("!");
//!     return out;
//! }
//! ```
//!
//! Note `count_vowels` only counts lowercase ASCII vowels — we preserve that
//! behavior exactly; a refactor must not change semantics.

/// Lowercase ASCII vowel count.
pub fn count_vowels(s: &str) -> usize {
    // No intermediate Vec<char> (saves an allocation of 4 bytes per char);
    // `matches!` replaces the chain of `||`.
    s.chars()
        .filter(|c| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u'))
        .count()
}

/// Arithmetic mean, `None` for an empty slice.
pub fn average(v: &[f64]) -> Option<f64> {
    // Early return for the special case is idiomatic; the final expression is
    // the return value (no `return` keyword — clippy::needless_return).
    if v.is_empty() {
        return None;
    }
    let sum: f64 = v.iter().sum();
    Some(sum / v.len() as f64)
}

/// Uppercase + "!".
pub fn shout(s: &str) -> String {
    // `str::to_uppercase` handles the full Unicode case mapping
    // (e.g. 'ß' -> "SS") and allocates once instead of once per char.
    let mut out = s.to_uppercase();
    out.push('!'); // clippy::single_char_add_str: push a char, not a 1-char &str
    out
}

/// The clippy lints that fire on the original code (sorted alphabetically).
pub fn lints_that_fire() -> Vec<&'static str> {
    vec![
        "assign_op_pattern",   // count = count + 1  -> count += 1
        "len_zero",            // v.len() == 0       -> v.is_empty()
        "needless_range_loop", // for i in 0..v.len() { v[i] } -> for x in v
        "needless_return",     // return x;          -> x
        "ptr_arg",             // &String / &Vec<T>  -> &str / &[T]
        "single_char_add_str", // push_str("!")      -> push('!')
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_vowels_basic() {
        assert_eq!(count_vowels("hello world"), 3);
        assert_eq!(count_vowels("rhythm"), 0);
        assert_eq!(count_vowels(""), 0);
        assert_eq!(count_vowels("aeiou"), 5);
    }

    #[test]
    fn count_vowels_is_lowercase_ascii_only() {
        // Preserves the original semantics: uppercase and accented vowels don't count.
        assert_eq!(count_vowels("AEIOU"), 0);
        assert_eq!(count_vowels("café"), 1);
    }

    #[test]
    fn count_vowels_accepts_string_ref() {
        let s = String::from("banana");
        assert_eq!(count_vowels(&s), 3);
    }

    #[test]
    fn average_cases() {
        assert_eq!(average(&[]), None);
        assert_eq!(average(&[2.0]), Some(2.0));
        assert_eq!(average(&[1.0, 2.0, 3.0, 4.0]), Some(2.5));
    }

    #[test]
    fn average_accepts_vec_and_array() {
        let v = vec![10.0, 20.0];
        assert_eq!(average(&v), Some(15.0));
        let a = [0.5, 1.5];
        assert_eq!(average(&a), Some(1.0));
    }

    #[test]
    fn shout_cases() {
        assert_eq!(shout("hi"), "HI!");
        assert_eq!(shout(""), "!");
        assert_eq!(shout("straße"), "STRASSE!");
    }

    #[test]
    fn lints_identified() {
        let mut got = lints_that_fire();
        got.sort_unstable();
        assert_eq!(
            got,
            [
                "assign_op_pattern",
                "len_zero",
                "needless_range_loop",
                "needless_return",
                "ptr_arg",
                "single_char_add_str",
            ]
        );
    }
}
