//! # Exercise 11 — `Option` / `Result` combinators (★★)
//!
//! **Goal:** learn the combinator vocabulary by using each one exactly where it
//! fits. Each function names the combinator(s) the reference solution uses —
//! try to write every body as a single expression (or a couple of `?` lines).
//!
//! **Concepts:** `map`, `and_then`, `filter`, `ok`, `ok_or`, `ok_or_else`,
//! `map_err`, `unwrap_or`, `unwrap_or_else`, `unwrap_or_default`, `map_or`,
//! `as_ref`, `as_deref`, `as_mut`, `take`, `replace`, `zip`, `transpose`,
//! `is_some_and`, `?` on `Option` and `Result`.
//!
//! **Cheat sheet** (`T` = success type):
//!
//! | you have            | you want                 | use                          |
//! |---------------------|--------------------------|------------------------------|
//! | `Option<T>`         | `Option<U>` via `T -> U` | `map`                        |
//! | `Option<T>`         | via `T -> Option<U>`     | `and_then`                   |
//! | `Option<T>`         | `Result<T, E>`           | `ok_or(e)` / `ok_or_else`    |
//! | `Result<T, E>`      | `Option<T>`              | `ok()`                       |
//! | `&Option<String>`   | `Option<&str>`           | `as_deref()`                 |
//! | `Option<Result<..>>`| `Result<Option<..>>`     | `transpose()`                |
//! | `&mut Option<T>`    | `T`, leaving `None`      | `take()`                     |
//!
//! **Hints (progressive):**
//! 1. `ok_or` evaluates its argument eagerly; prefer `ok_or_else(|| ..)` when
//!    building the error allocates (clippy: `or_fun_call`, nursery).
//! 2. `opt.as_deref()` turns `&Option<String>` into `Option<&str>` without cloning.
//! 3. `a.zip(b)` is `Some((x, y))` only when both are `Some`.
//! 4. `s.map(str::parse::<i32>)` is `Option<Result<i32, _>>`; `.transpose()` flips it.
//!
//! **Run:** `cargo test -p m03-exercises ex11`

use std::num::ParseIntError;

/// A tiny environment: ordered `(key, value)` pairs, last write wins on `set`.
#[derive(Debug, Default, Clone)]
pub struct Env {
    vars: Vec<(String, String)>,
}

impl Env {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: &str, value: &str) {
        match self.vars.iter_mut().find(|(k, _)| k == key) {
            Some((_, v)) => *v = value.to_string(),
            None => self.vars.push((key.to_string(), value.to_string())),
        }
    }

    /// Given (no need to change): look up a variable.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.vars
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// [`str::parse`] then `ok` + `filter`: a strictly positive number, else `None`.
/// Surrounding whitespace is allowed.
pub fn parse_positive(s: &str) -> Option<u32> {
    // `.ok()` throws the error away — correct here because the caller only
    // wants "valid or not". When the caller needs *why*, keep the Result.
    s.trim().parse().ok().filter(|&n| n > 0)
}

/// `get` + `and_then` + `unwrap_or`: the `PORT` variable as `u16`, or 8080 when
/// unset *or* unparsable.
pub fn port_or_default(env: &Env) -> u16 {
    // `unwrap_or(8080)` is fine: the default is a cheap constant, so eager
    // evaluation costs nothing.
    env.get("PORT").and_then(|s| s.parse().ok()).unwrap_or(8080)
}

/// `ok_or` + `?` + `map_err`: the `PORT` variable as `u16`.
/// Errors: `"PORT not set"` or `"bad PORT: <value>"`.
pub fn port(env: &Env) -> Result<u16, String> {
    // ok_or_else: the error is a String (allocates), so build it lazily.
    let raw = env.get("PORT").ok_or_else(|| "PORT not set".to_string())?;
    raw.parse().map_err(|_| format!("bad PORT: {raw}"))
}

/// `as_deref` + `map_or`: length of the nickname, 0 if absent.
pub fn nickname_len(nick: &Option<String>) -> usize {
    // as_deref: &Option<String> -> Option<&str>. No clone, no move.
    nick.as_deref().map_or(0, str::len)
}

/// `map` + `unwrap_or_else`: the nickname if present, else `"First Last"`.
pub fn display_name(nick: Option<&str>, first: &str, last: &str) -> String {
    // unwrap_or_else: `format!` allocates, so only run it when needed.
    nick.map(str::to_string)
        .unwrap_or_else(|| format!("{first} {last}"))
}

/// `?` on `Option`: the first char of the first word, uppercased.
/// `None` for `None` input or input without any word.
pub fn initial(name: Option<&str>) -> Option<char> {
    // Each `?` returns None early. Reads like the happy path.
    let word = name?.split_whitespace().next()?;
    let c = word.chars().next()?;
    Some(c.to_ascii_uppercase())
}

/// `zip` + `map`: parse both as `i32`; `Some((a, b))` only if both parse.
pub fn parse_pair(a: &str, b: &str) -> Option<(i32, i32)> {
    a.parse().ok().zip(b.parse().ok())
}

/// `map` + `transpose`: absent -> `Ok(None)`, present and valid -> `Ok(Some(n))`,
/// present but invalid -> `Err(..)`. (Typical for optional config fields.)
pub fn parse_optional(s: Option<&str>) -> Result<Option<i32>, ParseIntError> {
    s.map(str::parse::<i32>).transpose()
}

/// `take` + `unwrap_or_default`: move the String out of the slot, leaving
/// `None` behind. Empty string if the slot was already empty.
pub fn take_message(slot: &mut Option<String>) -> String {
    // take() == std::mem::replace(slot, None): O(1), no clone.
    slot.take().unwrap_or_default()
}

/// `replace`: store `new`, returning what was there before.
pub fn swap_in(slot: &mut Option<u32>, new: u32) -> Option<u32> {
    slot.replace(new)
}

/// `as_mut` + `map`: append `suffix` to the string in the slot if there is one;
/// return whether something was modified.
pub fn append_if_some(slot: &mut Option<String>, suffix: &str) -> bool {
    // as_mut: &mut Option<String> -> Option<&mut String>.
    slot.as_mut().map(|s| s.push_str(suffix)).is_some()
    // Equally idiomatic: `if let Some(s) = slot { s.push_str(suffix); true } else { false }`
}

/// `is_some_and`: does the slot hold an even number?
pub fn holds_even(slot: Option<u32>) -> bool {
    slot.is_some_and(|n| n % 2 == 0)
}

/// `?` on `Result` in a loop: sum all numbers, failing on the first bad one.
pub fn sum_all(items: &[&str]) -> Result<i64, ParseIntError> {
    let mut total = 0i64;
    for s in items {
        total += s.trim().parse::<i64>()?;
    }
    Ok(total)
    // Module 05: `items.iter().map(|s| s.trim().parse::<i64>()).sum()` works
    // because `Result<i64, E>` implements `Sum` — it short-circuits too.
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> Env {
        let mut e = Env::new();
        for (k, v) in pairs {
            e.set(k, v);
        }
        e
    }

    #[test]
    fn parse_positive_cases() {
        assert_eq!(parse_positive("42"), Some(42));
        assert_eq!(parse_positive("  7 "), Some(7));
        assert_eq!(parse_positive("0"), None);
        assert_eq!(parse_positive("-3"), None);
        assert_eq!(parse_positive("abc"), None);
        assert_eq!(parse_positive(""), None);
    }

    #[test]
    fn port_or_default_cases() {
        assert_eq!(port_or_default(&env(&[("PORT", "3000")])), 3000);
        assert_eq!(port_or_default(&env(&[])), 8080);
        assert_eq!(port_or_default(&env(&[("PORT", "99999")])), 8080);
        assert_eq!(port_or_default(&env(&[("PORT", "x"), ("PORT", "1")])), 1);
    }

    #[test]
    fn port_errors_are_precise() {
        assert_eq!(port(&env(&[("PORT", "443")])), Ok(443));
        assert_eq!(port(&env(&[])), Err("PORT not set".to_string()));
        assert_eq!(port(&env(&[("PORT", "http")])), Err("bad PORT: http".to_string()));
        assert_eq!(port(&env(&[("PORT", "70000")])), Err("bad PORT: 70000".to_string()));
    }

    #[test]
    fn nickname_len_cases() {
        assert_eq!(nickname_len(&Some("Ferris".to_string())), 6);
        assert_eq!(nickname_len(&None), 0);
        assert_eq!(nickname_len(&Some(String::new())), 0);
    }

    #[test]
    fn display_name_cases() {
        assert_eq!(display_name(Some("Al"), "Alan", "Turing"), "Al");
        assert_eq!(display_name(None, "Alan", "Turing"), "Alan Turing");
    }

    #[test]
    fn initial_cases() {
        assert_eq!(initial(Some("grace hopper")), Some('G'));
        assert_eq!(initial(Some("   ada")), Some('A'));
        assert_eq!(initial(Some("   ")), None);
        assert_eq!(initial(Some("")), None);
        assert_eq!(initial(None), None);
        assert_eq!(initial(Some("élan")), Some('é')); // ASCII-only uppercasing
    }

    #[test]
    fn parse_pair_cases() {
        assert_eq!(parse_pair("1", "-2"), Some((1, -2)));
        assert_eq!(parse_pair("1", "x"), None);
        assert_eq!(parse_pair("x", "1"), None);
    }

    #[test]
    fn parse_optional_transposes() {
        assert_eq!(parse_optional(None), Ok(None));
        assert_eq!(parse_optional(Some("12")), Ok(Some(12)));
        assert!(parse_optional(Some("twelve")).is_err());
    }

    #[test]
    fn take_message_leaves_none() {
        let mut slot = Some("hi".to_string());
        assert_eq!(take_message(&mut slot), "hi");
        assert_eq!(slot, None);
        assert_eq!(take_message(&mut slot), "");
    }

    #[test]
    fn swap_in_returns_old() {
        let mut slot = None;
        assert_eq!(swap_in(&mut slot, 1), None);
        assert_eq!(swap_in(&mut slot, 2), Some(1));
        assert_eq!(slot, Some(2));
    }

    #[test]
    fn append_if_some_cases() {
        let mut s = Some("ab".to_string());
        assert!(append_if_some(&mut s, "cd"));
        assert_eq!(s.as_deref(), Some("abcd"));
        let mut n: Option<String> = None;
        assert!(!append_if_some(&mut n, "x"));
        assert_eq!(n, None);
    }

    #[test]
    fn holds_even_cases() {
        assert!(holds_even(Some(4)));
        assert!(holds_even(Some(0)));
        assert!(!holds_even(Some(3)));
        assert!(!holds_even(None));
    }

    #[test]
    fn sum_all_cases() {
        assert_eq!(sum_all(&["1", " 2", "-3 "]), Ok(0));
        assert_eq!(sum_all(&[]), Ok(0));
        assert!(sum_all(&["1", "two", "3"]).is_err());
    }
}
