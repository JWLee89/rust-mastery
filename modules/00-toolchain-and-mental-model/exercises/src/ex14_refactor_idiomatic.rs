//! # ex14 — Refactor to idiomatic Rust (listen to clippy)  (★★★)
//!
//! **Goal:** below is working-but-unidiomatic code. Reimplement each function
//! idiomatically with the *improved signatures* given (`&str` instead of
//! `&String`, `&[f64]` instead of `&Vec<f64>`), preserving behavior exactly.
//! Then answer: which clippy lints fire on the original? (Paste it into a scratch
//! crate and run `cargo clippy` to check yourself — after guessing.)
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
//! **Concepts:** `&str`/`&[T]` parameters (deref coercion), iterator adapters,
//! `matches!`, `is_empty`, tail expressions, `push` vs `push_str`, clippy lint names.
//!
//! **Hints:**
//! 1. `s.chars().filter(|c| matches!(c, 'a' | 'e' | ...)).count()`.
//! 2. `let sum: f64 = v.iter().sum();`
//! 3. `str::to_uppercase` exists and is more correct than per-char uppercasing.
//! 4. There are six distinct lints. Lint names are snake_case without the `clippy::` prefix.
//!
//! **Run:** `cargo test -p m00-exercises ex14`

/// Lowercase ASCII vowel count (same semantics as the original).
pub fn count_vowels(s: &str) -> usize {
    todo!()
}

/// Arithmetic mean, `None` for an empty slice.
pub fn average(v: &[f64]) -> Option<f64> {
    todo!()
}

/// Uppercase + `"!"`.
pub fn shout(s: &str) -> String {
    todo!()
}

/// The clippy lints that fire on the original code (any order).
pub fn lints_that_fire() -> Vec<&'static str> {
    todo!()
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
