//! # ex04 — Rewrite loops as iterator chains
//!
//! **Difficulty:** ★★
//!
//! **Goal:** each `*_loop` function below is a correct, imperative reference implementation.
//! Implement the matching `*_iter` function as a **single iterator expression** (no `for`,
//! `while`, `loop`, or `let mut`). Tests check both agree.
//!
//! **Concepts:** `filter`/`map`/`sum`, `find`, `flat_map`, `zip`, `scan`, `position`,
//! `max_by_key` vs `min_by_key` tie-breaking, `rev`, `chars`, `lines`.
//!
//! **Hints (progressive):**
//! 1. Read the loop and name its *shape*: "transform then total" = `map` + `sum`;
//!    "first match" = `find`/`position`; "running state" = `scan`; "pairs" = `zip`.
//! 2. `index_of_first_max`: `max_by_key` returns the *last* max on ties. Either reverse the
//!    iterator, or use `min_by_key` with `std::cmp::Reverse`.
//! 3. `nonempty_trimmed_lines`: `lines()` + `map(str::trim)` + `filter`.
//!
//! **Run:** `cargo test -p m05-exercises ex04`

use std::cmp::Reverse;

pub fn sum_sq_odds_loop(v: &[i64]) -> i64 {
    let mut total = 0;
    for &x in v {
        if x % 2 != 0 {
            total += x * x;
        }
    }
    total
}

pub fn sum_sq_odds_iter(v: &[i64]) -> i64 {
    v.iter().filter(|&&x| x % 2 != 0).map(|&x| x * x).sum()
}

// The "before" version is deliberately un-idiomatic; clippy would (rightly) flag it.
#[allow(clippy::needless_lifetimes, clippy::manual_find)]
pub fn first_long_word_loop<'a>(text: &'a str, min_len: usize) -> Option<&'a str> {
    for w in text.split_whitespace() {
        if w.len() >= min_len {
            return Some(w);
        }
    }
    None
}

pub fn first_long_word_iter(text: &str, min_len: usize) -> Option<&str> {
    text.split_whitespace().find(|w| w.len() >= min_len)
}

pub fn count_vowels_loop(s: &str) -> usize {
    let mut n = 0;
    for c in s.chars() {
        let c = c.to_ascii_lowercase();
        if c == 'a' || c == 'e' || c == 'i' || c == 'o' || c == 'u' {
            n += 1;
        }
    }
    n
}

pub fn count_vowels_iter(s: &str) -> usize {
    // `matches!` makes the set-membership test read like the spec.
    s.chars()
        .filter(|c| matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u'))
        .count()
}

pub fn dot_product_loop(a: &[i32], b: &[i32]) -> i32 {
    let mut sum = 0;
    let n = a.len().min(b.len());
    for i in 0..n {
        sum += a[i] * b[i];
    }
    sum
}

pub fn dot_product_iter(a: &[i32], b: &[i32]) -> i32 {
    // zip both stops at the shorter slice AND removes the bounds checks the indexed loop has.
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

pub fn running_max_loop(v: &[i32]) -> Vec<i32> {
    let mut out = Vec::new();
    let mut best = i32::MIN;
    for &x in v {
        if x > best {
            best = x;
        }
        out.push(best);
    }
    out
}

pub fn running_max_iter(v: &[i32]) -> Vec<i32> {
    v.iter()
        .scan(i32::MIN, |best, &x| {
            *best = (*best).max(x);
            Some(*best)
        })
        .collect()
}

pub fn index_of_first_max_loop(v: &[i32]) -> Option<usize> {
    let mut best: Option<(usize, i32)> = None;
    for (i, &x) in v.iter().enumerate() {
        match best {
            Some((_, b)) if x <= b => {}
            _ => best = Some((i, x)),
        }
    }
    best.map(|(i, _)| i)
}

pub fn index_of_first_max_iter(v: &[i32]) -> Option<usize> {
    // min_by_key returns the FIRST minimum; minimizing Reverse(x) == maximizing x.
    // Alternative: v.iter().enumerate().rev().max_by_key(|&(_, &x)| x).map(|(i, _)| i)
    v.iter()
        .enumerate()
        .min_by_key(|&(_, &x)| Reverse(x))
        .map(|(i, _)| i)
}

pub fn nonempty_trimmed_lines_loop(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if !t.is_empty() {
            out.push(t.to_string());
        }
    }
    out
}

pub fn nonempty_trimmed_lines_iter(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim) // a path to a method works anywhere a closure is expected
        .filter(|t| !t.is_empty())
        .map(String::from)
        .collect()
}

pub fn all_chars_flat_loop(words: &[&str]) -> String {
    let mut out = String::new();
    for w in words {
        for c in w.chars().rev() {
            out.push(c);
        }
    }
    out
}

pub fn all_chars_flat_iter(words: &[&str]) -> String {
    // flat_map: each word becomes an iterator of chars; String: FromIterator<char>.
    words.iter().flat_map(|w| w.chars().rev()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sum_sq_odds_agree() {
        for v in [vec![], vec![1, 2, 3, 4, 5], vec![-3, -2, 7], vec![2, 4]] {
            assert_eq!(sum_sq_odds_iter(&v), sum_sq_odds_loop(&v), "input {v:?}");
        }
        assert_eq!(sum_sq_odds_iter(&[1, 2, 3]), 10);
    }

    #[test]
    fn first_long_word_agree() {
        let texts = ["the quick brown fox", "a bb ccc", "", "   spaced   out   words  "];
        for t in texts {
            for n in 0..7 {
                assert_eq!(first_long_word_iter(t, n), first_long_word_loop(t, n), "{t:?} {n}");
            }
        }
        assert_eq!(first_long_word_iter("a bb ccc dddd", 3), Some("ccc"));
    }

    #[test]
    fn count_vowels_agree() {
        for s in ["", "Hello World", "AEIOU aeiou", "rhythm", "héllo"] {
            assert_eq!(count_vowels_iter(s), count_vowels_loop(s), "{s:?}");
        }
        assert_eq!(count_vowels_iter("Programming in Rust"), 5);
    }

    #[test]
    fn dot_product_agree() {
        let cases: [(&[i32], &[i32]); 4] = [
            (&[1, 2, 3], &[4, 5, 6]),
            (&[1, 2], &[3]),
            (&[], &[1]),
            (&[-1, 2, -3, 4], &[1, 1, 1, 1]),
        ];
        for (a, b) in cases {
            assert_eq!(dot_product_iter(a, b), dot_product_loop(a, b));
        }
        assert_eq!(dot_product_iter(&[1, 2, 3], &[4, 5, 6]), 32);
    }

    #[test]
    fn running_max_agree() {
        for v in [vec![], vec![3, 1, 4, 1, 5, 9, 2, 6], vec![-5, -7, -1], vec![i32::MIN]] {
            assert_eq!(running_max_iter(&v), running_max_loop(&v), "{v:?}");
        }
        assert_eq!(running_max_iter(&[2, 1, 3]), vec![2, 2, 3]);
    }

    #[test]
    fn index_of_first_max_agree() {
        for v in [vec![], vec![1], vec![3, 1, 3, 2], vec![1, 2, 3, 3], vec![-1, -1]] {
            assert_eq!(index_of_first_max_iter(&v), index_of_first_max_loop(&v), "{v:?}");
        }
        assert_eq!(index_of_first_max_iter(&[5, 9, 2, 9]), Some(1));
    }

    #[test]
    fn nonempty_trimmed_lines_agree() {
        let t = "  first \n\n\t second\n   \nthird";
        assert_eq!(nonempty_trimmed_lines_iter(t), nonempty_trimmed_lines_loop(t));
        assert_eq!(nonempty_trimmed_lines_iter(t), vec!["first", "second", "third"]);
        assert!(nonempty_trimmed_lines_iter("").is_empty());
    }

    #[test]
    fn all_chars_flat_agree() {
        let w = ["abc", "", "de"];
        assert_eq!(all_chars_flat_iter(&w), all_chars_flat_loop(&w));
        assert_eq!(all_chars_flat_iter(&w), "cbaed");
    }
}
