//! # ex02 — the three elision rules (predict + implement)
//!
//! **Difficulty:** ★
//!
//! **Goal:** (A) predict what the compiler infers for eight signatures; (B) implement functions
//! whose elided signatures are already correct, plus one where elision gives the WRONG answer.
//!
//! The rules (Rust Reference, "Lifetime elision"):
//! 1. Each elided lifetime in the *inputs* becomes a distinct lifetime parameter.
//! 2. If there is exactly ONE input lifetime (elided or not), it is assigned to all elided
//!    output lifetimes.
//! 3. If there are multiple input lifetimes but one of them is `&self` / `&mut self`, the lifetime
//!    of `self` is assigned to all elided output lifetimes.
//!
//! Otherwise an elided output lifetime is an error (E0106).
//!
//! **Part A signatures** (answer in `elision_answers`, in this order):
//! ```text
//! 1. fn f(x: &str) -> &str
//! 2. fn f(x: &str, y: &str) -> &str
//! 3. fn f(&self, y: &str) -> &str                       (inside impl S)
//! 4. fn f() -> &str
//! 5. fn f(x: &str, n: usize) -> (&str, &str)
//! 6. fn f(x: &mut Vec<u8>, y: &u8) -> &u8
//! 7. fn f<'a>(x: &'a str, y: &str) -> &str
//! 8. fn f(&self) -> &str                                (inside impl<'a> S<'a>, S holds &'a str)
//! ```
//!
//! **Hints:**
//! 1. Count input lifetimes FIRST (named + elided). `usize` has none.
//! 2. Rule 2 applies to *all* output positions, including both halves of a tuple.
//! 3. Rule 3 picks `&self`'s lifetime — not the struct's `'a`. That is sometimes too short!
//!
//! **Run:** `cargo test -p m07-exercises ex02`

/// Where does an elided output lifetime come from?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elided {
    /// Rule 2: the single input lifetime.
    FromTheOnlyInput,
    /// Rule 3: the lifetime of `&self` / `&mut self`.
    FromSelf,
    /// No rule applies: error[E0106] missing lifetime specifier.
    CompileError,
}

/// Part A: one answer per signature listed in the module docs.
pub fn elision_answers() -> [Elided; 8] {
    use Elided::*;
    [
        FromTheOnlyInput, // 1: one input lifetime
        CompileError,     // 2: two input lifetimes, no self
        FromSelf,         // 3: rule 3
        CompileError,     // 4: zero inputs -> nothing to borrow from (compiler suggests 'static)
        FromTheOnlyInput, // 5: `usize` has no lifetime; rule 2 fills BOTH tuple elements
        CompileError,     // 6: two input lifetimes (the &mut and the &)
        CompileError,     // 7: 'a plus one fresh elided lifetime = two inputs
        FromSelf,         // 8: &self's lifetime, which is SHORTER than or equal to 'a
    ]
}

/// Part B1: returns the first whitespace-separated word (or "" if none).
/// Elided signature = `fn first_word<'a>(s: &'a str) -> &'a str` (rule 2).
pub fn first_word(s: &str) -> &str {
    s.split_whitespace().next().unwrap_or("")
}

/// Part B2: splits `"key=value"` at the FIRST `=`; with no `=`, returns `(s, "")`.
/// Both outputs borrow from `s` (rule 2 applies to every elided output).
pub fn split_key_value(s: &str) -> (&str, &str) {
    s.split_once('=').unwrap_or((s, ""))
}

/// A view over some borrowed configuration text.
pub struct Settings<'a> {
    pub name: Option<&'a str>,
}

impl<'a> Settings<'a> {
    /// Part B3: elided -> tied to `&self` (rule 3). Correct here, but more restrictive than
    /// necessary: the data actually lives for `'a`.
    pub fn name_elided(&self) -> &str {
        self.name.unwrap_or("anonymous")
    }

    /// Part B4: tie the output to `'a`, not to `&self`, so the result can outlive the `Settings`.
    pub fn name_long(&self) -> &'a str {
        // `&'static str` coerces to `&'a str` (covariance; see ex12).
        self.name.unwrap_or("anonymous")
    }

    /// Part B5: rule 3 would tie the output to `&self`, which makes it IMPOSSIBLE to return
    /// `default`. The explicit signature says: the result is valid for `'r`, where `default`
    /// lives for `'r` and the stored data (`'a`) outlives `'r` (`'a: 'r`).
    pub fn name_or<'r>(&self, default: &'r str) -> &'r str
    where
        'a: 'r,
    {
        self.name.unwrap_or(default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predict_the_elision() {
        use Elided::*;
        assert_eq!(
            elision_answers(),
            [
                FromTheOnlyInput,
                CompileError,
                FromSelf,
                CompileError,
                FromTheOnlyInput,
                CompileError,
                CompileError,
                FromSelf
            ]
        );
    }

    #[test]
    fn first_word_cases() {
        assert_eq!(first_word("hello world"), "hello");
        assert_eq!(first_word("   padded  start"), "padded");
        assert_eq!(first_word(""), "");
        assert_eq!(first_word("   "), "");
        assert_eq!(first_word("single"), "single");
    }

    #[test]
    fn split_key_value_cases() {
        assert_eq!(split_key_value("a=b"), ("a", "b"));
        assert_eq!(split_key_value("a=b=c"), ("a", "b=c"));
        assert_eq!(split_key_value("novalue"), ("novalue", ""));
        assert_eq!(split_key_value("=v"), ("", "v"));
    }

    #[test]
    fn split_outputs_point_into_input() {
        let s = String::from("k=v");
        let (k, v) = split_key_value(&s);
        assert_eq!(k.as_ptr(), s.as_ptr());
        assert_eq!(v.as_ptr(), s[2..].as_ptr());
    }

    #[test]
    fn settings_name_variants() {
        let s = Settings { name: Some("srv") };
        assert_eq!(s.name_elided(), "srv");
        assert_eq!(Settings { name: None }.name_elided(), "anonymous");
    }

    #[test]
    fn name_long_outlives_the_settings_value() {
        let text = String::from("primary");
        let name;
        {
            let s = Settings { name: Some(&text) };
            name = s.name_long(); // would NOT compile with `name_elided`
        }
        assert_eq!(name, "primary");
    }

    #[test]
    fn name_or_returns_default_when_missing() {
        let default = String::from("fallback");
        let s = Settings { name: None };
        assert_eq!(s.name_or(&default), "fallback");
        let s2 = Settings { name: Some("set") };
        assert_eq!(s2.name_or(&default), "set");
    }
}
