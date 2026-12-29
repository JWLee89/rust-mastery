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
    // In a function returning Option, `let Some(x) = e else { return None };`
    // is exactly `let x = e?;` — clippy::question_mark flags the long form.
    // Use let-else when the else branch does something *else* (see below).
    let (key, value) = line.split_once('=')?;
    let key = key.trim();
    if key.is_empty() {
        return None;
    }
    Some((key, value.trim()))
    // Alternative: `line.split_once('=').map(|(k, v)| (k.trim(), v.trim())).filter(|(k, _)| !k.is_empty())`
    // — fine too; pick whichever reads better to your team.
}

/// Parse `"WIDTHxHEIGHT"` (e.g. `"1920x1080"`) into `(w, h)`, both > 0.
/// Errors (exact strings): `"missing 'x'"`, `"bad width: <w>"`,
/// `"bad height: <h>"`, `"zero size"`.
pub fn parse_dimensions(s: &str) -> Result<(u32, u32), String> {
    // let-else shines when the else branch builds a *specific* error. The
    // bindings (`w`, `h`) land in the enclosing scope: no rightward drift.
    let Some((w, h)) = s.split_once('x') else {
        return Err("missing 'x'".to_string());
    };
    // Any refutable pattern works, including `Ok(..)`. Shadowing `w` with
    // the parsed number is idiomatic.
    let Ok(w) = w.parse::<u32>() else {
        return Err(format!("bad width: {w}"));
    };
    let Ok(h) = h.parse::<u32>() else {
        return Err(format!("bad height: {h}"));
    };
    if w == 0 || h == 0 {
        return Err("zero size".to_string());
    }
    Ok((w, h))
}

/// Pop from the end of `stack`, summing values, until you pop a `None` (which
/// is consumed) or the stack is empty. Return the sum.
pub fn sum_until_none(stack: &mut Vec<Option<i32>>) -> i32 {
    let mut sum = 0;
    // `pop()` returns Option<Option<i32>>: the outer layer is "was there an
    // element", the inner is the element itself. One nested pattern covers both.
    while let Some(Some(x)) = stack.pop() {
        sum += x;
    }
    sum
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
    // Let chain (stable since 1.88, edition 2024 only). Each `let` may refer to
    // bindings made by earlier links; evaluation short-circuits left to right.
    if let Some(age) = user.age
        && age >= 18
        && let Some(email) = &user.email
        && email.contains('@')
    {
        Some(email)
    } else {
        None
    }
    // Alternative with combinators (see ex11):
    // user.age.filter(|&a| a >= 18).and(user.email.as_deref()).filter(|e| e.contains('@'))
}

/// Split a string into maximal runs of ASCII digits and runs of non-digits.
/// `"ab12c"` -> `["ab", "12", "c"]`. Empty input -> empty vec.
pub fn split_runs(s: &str) -> Vec<String> {
    let mut runs = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        let digit = c.is_ascii_digit();
        let mut run = String::from(c);
        // A let chain in `while`: keep going while there IS a next char AND it
        // belongs to the same class. `peek` doesn't consume, so the first
        // char of the next run is still there for the outer loop.
        while let Some(&d) = chars.peek()
            && d.is_ascii_digit() == digit
        {
            run.push(d);
            chars.next();
        }
        runs.push(run);
    }
    runs
}

/// Find the value of HTTP-style header `name` (case-insensitive) in `lines`
/// like `"Content-Type: text/html"`. Lines without `:` are skipped. The value
/// is trimmed. First match wins.
///
/// (The `'a` says the returned `&str` borrows from the strings in `lines`, not
/// from `name`; Module 07 covers lifetime annotations in depth.)
pub fn header_value<'a>(lines: &[&'a str], name: &str) -> Option<&'a str> {
    for line in lines {
        // let-else with `continue`: `else` just has to diverge (type `!`).
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case(name) {
            return Some(value.trim());
        }
    }
    None
}

/// Parse `"#rrggbb"` (lowercase or uppercase hex) into `(r, g, b)`.
/// Anything else (missing `#`, wrong length, bad hex) -> `None`.
pub fn parse_hex_color(s: &str) -> Option<(u8, u8, u8)> {
    let hex = s.strip_prefix('#')?;
    // `str::len` is bytes. Requiring all-hex-digit bytes (a) makes slicing by
    // byte index below safe (no panic on multi-byte chars) and (b) rejects a
    // sneaky `+`, which `from_str_radix` would otherwise accept as a sign!
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    // `?` on Option: early-return None on the first bad component.
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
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
