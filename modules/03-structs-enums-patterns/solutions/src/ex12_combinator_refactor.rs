//! # Exercise 12 — Refactor: match ladders -> combinators and `?` (★★)
//!
//! **Goal:** each `legacy_*` function below works but is a staircase of nested
//! `match`es. Write the non-legacy version with the same behaviour using
//! combinators and/or `?` — **no `match`, no `if let`** in your versions. The
//! tests run both versions on the same inputs.
//!
//! **Concepts:** spotting the shape of a match ladder and naming it:
//! `Some(x) => Some(f(x)), None => None` is `map`; `Some(x) => f(x), None => None`
//! is `and_then`; `None => return None` is `?`; `Some(x) if p(x) => Some(x)`
//! is `filter`; `Some(x) => f(x), None => default` is `map_or`.
//! Clippy catches several of these: `manual_map`, `question_mark`,
//! `manual_filter`, `manual_unwrap_or`, `option_map_or_none`, `manual_ok_or`.
//!
//! **Hints (progressive):**
//! 1. `user_city`: `find_user(..)?` then `.address.as_ref()?` then `.city.as_deref()`.
//! 2. `discount_percent`: `code.and_then(|c| c.strip_prefix("SAVE"))`.
//! 3. `parse_age`: `s.trim().parse::<u8>().map_err(..)` then `.and_then(..)`
//!    or a `?` followed by an `if`.
//! 4. `total_weight`: a `for` loop with `total += w?;` is perfectly idiomatic.
//!
//! **Run:** `cargo test -p m03-exercises ex12`

#[derive(Debug, Clone, PartialEq)]
pub struct Address {
    pub street: String,
    pub city: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Customer {
    pub id: u32,
    pub address: Option<Address>,
}

pub fn find_user(db: &[Customer], id: u32) -> Option<&Customer> {
    db.iter().find(|c| c.id == id)
}

/// Given helper (you may call it): a multi-way decision on string *values*
/// is exactly what `match` is for, so it stays a `match`.
pub fn parse_flag(s: &str) -> Result<bool, String> {
    match s {
        "1" | "true" | "yes" => Ok(true),
        "0" | "false" | "no" => Ok(false),
        other => Err(format!("invalid flag: {other}")),
    }
}

// ------------------------------------------------------------------ legacy
// (The `allow`s silence exactly the lints that would have told the original
// author to write the combinator version.)

#[allow(clippy::manual_map, clippy::question_mark)]
pub fn legacy_user_city(db: &[Customer], id: u32) -> Option<&str> {
    match find_user(db, id) {
        Some(c) => match &c.address {
            Some(a) => match &a.city {
                Some(city) => Some(city.as_str()),
                None => None,
            },
            None => None,
        },
        None => None,
    }
}

pub fn legacy_discount_percent(code: Option<&str>) -> u32 {
    match code {
        Some(c) => match c.strip_prefix("SAVE") {
            Some(n) => match n.parse::<u32>() {
                Ok(p) if p <= 50 => p,
                _ => 0,
            },
            None => 0,
        },
        None => 0,
    }
}

pub fn legacy_parse_age(s: &str) -> Result<u8, String> {
    match s.trim().parse::<u8>() {
        Ok(n) => {
            if n > 150 {
                Err(format!("unrealistic age: {n}"))
            } else {
                Ok(n)
            }
        }
        Err(e) => Err(format!("not an age: {e}")),
    }
}

#[allow(clippy::question_mark)]
pub fn legacy_total_weight(items: &[(&str, Option<u32>)]) -> Option<u32> {
    let mut total = 0;
    for (_, w) in items {
        match w {
            Some(w) => total += w,
            None => return None,
        }
    }
    Some(total)
}

pub fn legacy_env_flag(v: Option<&str>) -> Result<bool, String> {
    match v {
        None => Ok(false),
        Some(s) => match s {
            "1" | "true" | "yes" => Ok(true),
            "0" | "false" | "no" => Ok(false),
            other => Err(format!("invalid flag: {other}")),
        },
    }
}

#[allow(clippy::manual_map)]
pub fn legacy_shout_first(words: &[&str]) -> Option<String> {
    match words.first() {
        Some(w) => {
            if w.is_empty() {
                None
            } else {
                Some(w.to_uppercase())
            }
        }
        None => None,
    }
}

// ------------------------------------------------------------- refactored

pub fn user_city(db: &[Customer], id: u32) -> Option<&str> {
    // Three `?`s mirror the three levels of nesting, but stay flat.
    find_user(db, id)?.address.as_ref()?.city.as_deref()
    // Pure-combinator form:
    // find_user(db, id).and_then(|c| c.address.as_ref()).and_then(|a| a.city.as_deref())
}

pub fn discount_percent(code: Option<&str>) -> u32 {
    code.and_then(|c| c.strip_prefix("SAVE"))
        .and_then(|n| n.parse::<u32>().ok())
        .filter(|&p| p <= 50)
        .unwrap_or(0)
}

pub fn parse_age(s: &str) -> Result<u8, String> {
    // `?` propagates the formatted parse error; then a plain `if` for the
    // business rule. (Note: n > 150 is reachable since u8 goes to 255.)
    let n = s
        .trim()
        .parse::<u8>()
        .map_err(|e| format!("not an age: {e}"))?;
    if n > 150 {
        return Err(format!("unrealistic age: {n}"));
    }
    Ok(n)
}

pub fn total_weight(items: &[(&str, Option<u32>)]) -> Option<u32> {
    let mut total = 0;
    for (_, w) in items {
        total += (*w)?; // `?` on Option<u32> (Copy): bail with None on a gap
    }
    Some(total)
    // Module 05: `items.iter().map(|(_, w)| *w).sum()` — Option<u32>: Sum.
}

pub fn env_flag(v: Option<&str>) -> Result<bool, String> {
    // Only the Option plumbing becomes a combinator; the value decision stays
    // a match in `parse_flag`. Don't force combinators where `match` is clearer.
    v.map_or(Ok(false), parse_flag)
}

pub fn shout_first(words: &[&str]) -> Option<String> {
    words
        .first()
        .filter(|w| !w.is_empty())
        .map(|w| w.to_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Vec<Customer> {
        vec![
            Customer {
                id: 1,
                address: Some(Address {
                    street: "1 Main".into(),
                    city: Some("Oslo".into()),
                }),
            },
            Customer {
                id: 2,
                address: Some(Address {
                    street: "2 Side".into(),
                    city: None,
                }),
            },
            Customer {
                id: 3,
                address: None,
            },
        ]
    }

    #[test]
    fn user_city_matches_legacy() {
        let db = db();
        for id in 0..=4 {
            assert_eq!(user_city(&db, id), legacy_user_city(&db, id), "id {id}");
        }
        assert_eq!(user_city(&db, 1), Some("Oslo"));
        assert_eq!(user_city(&db, 2), None);
    }

    #[test]
    fn discount_matches_legacy() {
        let cases = [
            None,
            Some("SAVE10"),
            Some("SAVE50"),
            Some("SAVE51"),
            Some("SAVE"),
            Some("SAVEx"),
            Some("save10"),
            Some("10"),
        ];
        for c in cases {
            assert_eq!(discount_percent(c), legacy_discount_percent(c), "{c:?}");
        }
        assert_eq!(discount_percent(Some("SAVE25")), 25);
    }

    #[test]
    fn parse_age_matches_legacy() {
        for s in ["0", " 42 ", "150", "151", "255", "256", "-1", "abc", ""] {
            assert_eq!(parse_age(s), legacy_parse_age(s), "{s:?}");
        }
        assert_eq!(parse_age("151"), Err("unrealistic age: 151".to_string()));
    }

    #[test]
    fn total_weight_matches_legacy() {
        let full = [("a", Some(1)), ("b", Some(2))];
        let gap = [("a", Some(1)), ("b", None), ("c", Some(3))];
        assert_eq!(total_weight(&full), Some(3));
        assert_eq!(total_weight(&gap), legacy_total_weight(&gap));
        assert_eq!(total_weight(&[]), Some(0));
    }

    #[test]
    fn env_flag_matches_legacy() {
        let cases = [None, Some("1"), Some("yes"), Some("0"), Some("no"), Some("maybe")];
        for c in cases {
            assert_eq!(env_flag(c), legacy_env_flag(c), "{c:?}");
        }
    }

    #[test]
    fn shout_first_matches_legacy() {
        let cases: [&[&str]; 4] = [&[], &[""], &["hi", "there"], &["", "x"]];
        for c in cases {
            assert_eq!(shout_first(c), legacy_shout_first(c), "{c:?}");
        }
        assert_eq!(shout_first(&["hi"]).as_deref(), Some("HI"));
    }
}
