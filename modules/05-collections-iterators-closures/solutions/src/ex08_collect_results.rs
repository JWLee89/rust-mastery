//! # ex08 — Collecting into Result/Option/HashMap; partition, unzip, try_fold
//!
//! **Difficulty:** ★★
//!
//! **Goal:** master the "consumer" half of the iterator API, especially `collect`'s superpower:
//! `FromIterator` is implemented for `Result<C, E>` and `Option<C>`, so an iterator of
//! `Result<T, E>` can be collected into `Result<Vec<T>, E>`, stopping at the first error.
//!
//! **Concepts:** `collect::<Result<Vec<_>, _>>()`, collecting into `HashMap`, `partition`,
//! `unzip` (into any `Default + Extend` pair, even `String`), `try_fold` with `checked_add`,
//! `position`, `map_err`, the `?` operator inside closures.
//!
//! **Hints (progressive):**
//! 1. `s.split(',').map(|p| p.trim().parse::<i64>()).collect()` — the return type drives it.
//! 2. `partition` needs a predicate over items; parse first into `Result`s, then partition with
//!    `Result::is_ok`, then unwrap each side.
//! 3. `try_fold(0i64, |acc, &x| acc.checked_add(x))` returns `None` on the first overflow.
//! 4. For `parse_kv`, map each line to `Result<(String, i32), String>` and collect into
//!    `Result<HashMap<_, _>, _>`.
//!
//! **Run:** `cargo test -p m05-exercises ex08`

use std::collections::HashMap;
use std::num::ParseIntError;

/// Parse comma-separated integers (whitespace around items allowed). Fail on the first bad one.
/// An empty input string is an error (`"".parse::<i64>()` fails) — that falls out naturally.
pub fn parse_all(s: &str) -> Result<Vec<i64>, ParseIntError> {
    // collect stops pulling at the first Err and returns it: no wasted work after the error.
    s.split(',').map(|p| p.trim().parse::<i64>()).collect()
}

/// Split items into (successfully parsed numbers, the raw trimmed strings that failed).
pub fn parse_report(s: &str) -> (Vec<i64>, Vec<String>) {
    let (ok, bad): (Vec<_>, Vec<_>) = s
        .split(',')
        .map(str::trim)
        .map(|p| p.parse::<i64>().map_err(|_| p.to_string()))
        .partition(Result::is_ok);
    // The unwraps cannot fail: partition already sorted them by variant.
    // Alternative without unwraps: a fold that pushes into two Vecs in a `match`.
    (
        ok.into_iter().map(Result::unwrap).collect(),
        bad.into_iter().map(Result::unwrap_err).collect(),
    )
}

/// Sum, or `None` on overflow.
pub fn checked_sum(v: &[i64]) -> Option<i64> {
    // try_fold short-circuits: after the first None, no more elements are visited.
    v.iter().try_fold(0i64, |acc, &x| acc.checked_add(x))
}

/// Split `[('a', 1), ('b', 2)]` into `("ab", vec![1, 2])`.
pub fn split_pairs(pairs: &[(char, u32)]) -> (String, Vec<u32>) {
    // unzip works for any (A, B) where A, B: Default + Extend. String: Extend<char>.
    pairs.iter().copied().unzip()
}

/// Index of the first negative number.
pub fn first_negative(v: &[i32]) -> Option<usize> {
    v.iter().position(|&x| x < 0)
}

/// Parse lines of `key=value` into a map. Blank lines are skipped. Errors are messages:
/// `"line N: missing '='"` or `"line N: bad value"` (N is 1-based).
/// Later duplicates overwrite earlier ones (that is what collecting into a HashMap does).
pub fn parse_kv(text: &str) -> Result<HashMap<String, i32>, String> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, line)| {
            let n = i + 1;
            let (k, v) = line
                .split_once('=')
                .ok_or_else(|| format!("line {n}: missing '='"))?; // `?` works inside closures that return Result
            let v = v
                .trim()
                .parse::<i32>()
                .map_err(|_| format!("line {n}: bad value"))?;
            Ok((k.trim().to_string(), v))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_all_ok() {
        assert_eq!(parse_all("1, 2,3 , -4"), Ok(vec![1, 2, 3, -4]));
        assert_eq!(parse_all("42"), Ok(vec![42]));
    }

    #[test]
    fn parse_all_err() {
        assert!(parse_all("1, x, 3").is_err());
        assert!(parse_all("").is_err());
        assert!(parse_all("1,,2").is_err());
    }

    #[test]
    fn parse_report_splits() {
        let (ok, bad) = parse_report("1, x, 3, 4.5 , -2");
        assert_eq!(ok, vec![1, 3, -2]);
        assert_eq!(bad, vec!["x".to_string(), "4.5".to_string()]);
    }

    #[test]
    fn parse_report_all_good_or_bad() {
        assert_eq!(parse_report("7"), (vec![7], vec![]));
        assert_eq!(parse_report("a,b"), (vec![], vec!["a".into(), "b".into()]));
    }

    #[test]
    fn checked_sum_cases() {
        assert_eq!(checked_sum(&[1, 2, 3]), Some(6));
        assert_eq!(checked_sum(&[]), Some(0));
        assert_eq!(checked_sum(&[i64::MAX, 1]), None);
        assert_eq!(checked_sum(&[i64::MAX, -1, 1]), Some(i64::MAX));
    }

    #[test]
    fn split_pairs_cases() {
        assert_eq!(split_pairs(&[('a', 1), ('b', 2)]), ("ab".to_string(), vec![1, 2]));
        assert_eq!(split_pairs(&[]), (String::new(), vec![]));
    }

    #[test]
    fn first_negative_cases() {
        assert_eq!(first_negative(&[3, 0, -1, -5]), Some(2));
        assert_eq!(first_negative(&[1, 2]), None);
        assert_eq!(first_negative(&[]), None);
    }

    #[test]
    fn parse_kv_ok() {
        let m = parse_kv("a=1\n\n b = -2 \nc=3\na=10").unwrap();
        assert_eq!(m.len(), 3);
        assert_eq!(m["a"], 10);
        assert_eq!(m["b"], -2);
        assert_eq!(m["c"], 3);
        assert!(parse_kv("").unwrap().is_empty());
    }

    #[test]
    fn parse_kv_errors_report_first_bad_line() {
        assert_eq!(parse_kv("a=1\nb2\nc=x"), Err("line 2: missing '='".to_string()));
        assert_eq!(parse_kv("a=1\n\nc=x"), Err("line 3: bad value".to_string()));
    }
}
