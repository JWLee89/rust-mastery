//! # Exercise 10 — `let-else`, `if let`, `while let` and let chains (★★)
//!
//! **Goal:** write "happy path on the left margin" code. Use `let ... else` to
//! bail out early, `while let` to loop while a pattern matches, and edition
//! 2024 *let chains* (`if let A = x && cond && let B = y { .. }`) to combine
//! several refutable patterns and boolean conditions without nesting.
//!
//! **Concepts:** `let PAT = EXPR else { diverge };`, `if let`, `while let`,
//! let chains in `if` and `while`, `Peekable::peek`, `str::split_once`,
//! `str::strip_prefix`, `eq_ignore_ascii_case`.
//!
//! **Rules:** implement each function *without* `match` and without nesting
//! one `if let` inside another. Every function has a one-line spec above it.
//!
//! **Hints (progressive):**
//! 1. In a function returning `Option`, `let Some(x) = e else { return None };`
//!    is just `let x = e?;` (clippy: `question_mark`). Save let-else for
//!    else-branches that do something different: `return Err(..)`, `continue`.
//! 2. `while let Some(Some(x)) = stack.pop() { .. }` stops at the first `None`
//!    *and* when the stack is empty — the nested pattern handles both.
//! 3. A let chain: `if let Some(age) = u.age && age >= 18 && let Some(e) = &u.email { .. }`.
//!    Bindings from earlier `let`s are in scope for later conditions.
//! 4. `while let Some(&d) = it.peek() && d.is_ascii_digit() { .. }` — let chains
//!    work in `while` too.
//! 5. `u8::from_str_radix("+f", 16)` is `Ok(15)` — validate digits yourself.
//!
//! **Run:** `cargo test -p m03-exercises ex10`

/// Parse `"key = value"` (spaces around both parts are trimmed). Return `None`
/// if there is no `=` or the key is empty after trimming. The value may be empty.
pub fn parse_kv(line: &str) -> Option<(&str, &str)> {
    todo!()
}

/// Parse `"WIDTHxHEIGHT"` (e.g. `"1920x1080"`) into `(w, h)`, both > 0.
/// Errors (exact strings): `"missing 'x'"`, `"bad width: <w>"`,
/// `"bad height: <h>"`, `"zero size"`.
pub fn parse_dimensions(s: &str) -> Result<(u32, u32), String> {
    todo!()
}

/// Pop from the end of `stack`, summing values, until you pop a `None` (which
/// is consumed) or the stack is empty. Return the sum.
pub fn sum_until_none(stack: &mut Vec<Option<i32>>) -> i32 {
    todo!()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub name: String,
    pub age: Option<u32>,
    pub email: Option<String>,
}

/// The user's email, but only if the age is known and >= 18 and the email
/// contains an `@`.
pub fn adult_email(user: &User) -> Option<&str> {
    todo!()
}

/// Split a string into maximal runs of ASCII digits and runs of non-digits.
/// `"ab12c"` -> `["ab", "12", "c"]`. Empty input -> empty vec.
pub fn split_runs(s: &str) -> Vec<String> {
    todo!()
}

/// Find the value of HTTP-style header `name` (case-insensitive) in `lines`
/// like `"Content-Type: text/html"`. Lines without `:` are skipped. The value
/// is trimmed. First match wins.
///
/// (The `'a` says the returned `&str` borrows from the strings in `lines`, not
/// from `name`; Module 07 covers lifetime annotations in depth.)
pub fn header_value<'a>(lines: &[&'a str], name: &str) -> Option<&'a str> {
    todo!()
}

/// Parse `"#rrggbb"` (lowercase or uppercase hex) into `(r, g, b)`.
/// Anything else (missing `#`, wrong length, bad hex) -> `None`.
pub fn parse_hex_color(s: &str) -> Option<(u8, u8, u8)> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_kv_happy_and_trimmed() {
        assert_eq!(parse_kv("name=ferris"), Some(("name", "ferris")));
        assert_eq!(parse_kv("  a  =  b c "), Some(("a", "b c")));
        assert_eq!(parse_kv("empty="), Some(("empty", "")));
        // only the first '=' splits
        assert_eq!(parse_kv("eq=a=b"), Some(("eq", "a=b")));
    }

    #[test]
    fn parse_kv_rejects() {
        assert_eq!(parse_kv("no equals"), None);
        assert_eq!(parse_kv("   = value"), None);
        assert_eq!(parse_kv(""), None);
    }

    #[test]
    fn parse_dimensions_ok() {
        assert_eq!(parse_dimensions("1920x1080"), Ok((1920, 1080)));
        assert_eq!(parse_dimensions("1x1"), Ok((1, 1)));
    }

    #[test]
    fn parse_dimensions_errors() {
        assert_eq!(parse_dimensions("1920"), Err("missing 'x'".to_string()));
        assert_eq!(parse_dimensions("ax2"), Err("bad width: a".to_string()));
        assert_eq!(parse_dimensions("2x"), Err("bad height: ".to_string()));
        assert_eq!(parse_dimensions("-1x2"), Err("bad width: -1".to_string()));
        assert_eq!(parse_dimensions("0x5"), Err("zero size".to_string()));
        assert_eq!(parse_dimensions("2x3x4"), Err("bad height: 3x4".to_string()));
    }

    #[test]
    fn sum_until_none_stops_and_consumes_none() {
        let mut s = vec![Some(100), None, Some(1), Some(2)];
        assert_eq!(sum_until_none(&mut s), 3);
        assert_eq!(s, vec![Some(100)]); // the None was popped
        assert_eq!(sum_until_none(&mut s), 100);
        assert!(s.is_empty());
        assert_eq!(sum_until_none(&mut s), 0);
    }

    fn user(age: Option<u32>, email: Option<&str>) -> User {
        User {
            name: "u".into(),
            age,
            email: email.map(String::from),
        }
    }

    #[test]
    fn adult_email_all_conditions() {
        assert_eq!(adult_email(&user(Some(18), Some("a@b"))), Some("a@b"));
        assert_eq!(adult_email(&user(Some(40), Some("x@y.z"))), Some("x@y.z"));
        assert_eq!(adult_email(&user(Some(17), Some("a@b"))), None);
        assert_eq!(adult_email(&user(None, Some("a@b"))), None);
        assert_eq!(adult_email(&user(Some(30), None)), None);
        assert_eq!(adult_email(&user(Some(30), Some("nope"))), None);
    }

    #[test]
    fn split_runs_cases() {
        assert_eq!(split_runs("ab12c"), vec!["ab", "12", "c"]);
        assert_eq!(split_runs("2024-12-27"), vec!["2024", "-", "12", "-", "27"]);
        assert_eq!(split_runs("x"), vec!["x"]);
        assert_eq!(split_runs("007"), vec!["007"]);
        assert_eq!(split_runs("héllo42"), vec!["héllo", "42"]);
        assert!(split_runs("").is_empty());
    }

    #[test]
    fn header_value_cases() {
        let lines = [
            "GET / HTTP/1.1",
            "Host: example.com",
            "content-type:  text/html ",
            "Content-Type: ignored/second",
        ];
        assert_eq!(header_value(&lines, "Content-Type"), Some("text/html"));
        assert_eq!(header_value(&lines, "HOST"), Some("example.com"));
        assert_eq!(header_value(&lines, "Accept"), None);
        assert_eq!(header_value(&[], "Host"), None);
    }

    #[test]
    fn hex_color_cases() {
        assert_eq!(parse_hex_color("#ff8000"), Some((255, 128, 0)));
        assert_eq!(parse_hex_color("#00FFaa"), Some((0, 255, 170)));
        assert_eq!(parse_hex_color("ff8000"), None);
        assert_eq!(parse_hex_color("#ff800"), None);
        assert_eq!(parse_hex_color("#gg0000"), None);
        assert_eq!(parse_hex_color("#ééé"), None); // 6 bytes, not ASCII: no panic
        assert_eq!(parse_hex_color("#+f+f+f"), None);
    }
}
