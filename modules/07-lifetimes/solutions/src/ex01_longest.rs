//! # ex01 — longest / shortest: your first lifetime annotations
//!
//! **Difficulty:** ★ (warmup)
//!
//! **Goal:** implement four tiny functions whose *signatures* are the lesson. Read each signature
//! aloud: "the returned reference is valid for at most the region `'a` that both inputs share".
//!
//! **Concepts:** named lifetime parameters, relating inputs to outputs, ties/ordering rules,
//! an output that is tied to only ONE of two inputs.
//!
//! **Hints (progressive):**
//! 1. Compare lengths with `.len()` (bytes). On a tie, return the FIRST argument.
//! 2. `longest_of` over a slice: `iter().copied().reduce(...)` keeps the first maximum on ties
//!    (`max_by_key` keeps the LAST one — check the docs!).
//! 3. In `pick_first`, `b` has its own anonymous lifetime, so the caller may drop `b` early.
//!
//! **Run:** `cargo test -p m07-exercises ex01`

/// Returns the longer of `a` and `b` (by byte length). Ties return `a`.
///
/// Both inputs share `'a`, so the caller can only use the result while BOTH are alive:
/// the compiler picks `'a` = the intersection of the two borrows.
pub fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if b.len() > a.len() { b } else { a }
}

/// Returns the shorter of `a` and `b`. Ties return `a`.
pub fn shortest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if b.len() < a.len() { b } else { a }
}

/// Returns the longest string in `items` (first one wins on ties), or `None` if empty.
///
/// Note the two DIFFERENT regions: the slice itself is borrowed for an anonymous lifetime,
/// but the strings inside live for `'a`. The result is tied to `'a` only, so the caller may
/// drop the `Vec<&str>` and keep the answer.
pub fn longest_of<'a>(items: &[&'a str]) -> Option<&'a str> {
    // `reduce` keeps `best` unless strictly longer -> first max wins. `copied()` turns
    // `&&'a str` into `&'a str` (cheap: a 16-byte fat pointer copy).
    items
        .iter()
        .copied()
        .reduce(|best, s| if s.len() > best.len() { s } else { best })
}

/// Always returns `a`. `b` is only inspected (here: ignored), so it gets its own lifetime.
///
/// If you wrote `<'a>(a: &'a str, b: &'a str)` the function would still compile, but callers
/// would be *over-constrained*: they could not drop `b` while using the result.
pub fn pick_first<'a>(a: &'a str, _b: &str) -> &'a str {
    a
}

// Alternative approaches:
// - `longest_of` could be `items.iter().max_by_key(|s| s.len()).copied()` but that returns the
//   LAST maximal element on ties — a classic off-by-semantics bug.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longest_basic_and_tie() {
        assert_eq!(longest("hello", "hi"), "hello");
        assert_eq!(longest("hi", "hello"), "hello");
        assert_eq!(
            longest("abc", "xyz"),
            "abc",
            "ties return the first argument"
        );
        assert_eq!(longest("", ""), "");
    }

    #[test]
    fn shortest_basic_and_tie() {
        assert_eq!(shortest("hello", "hi"), "hi");
        assert_eq!(shortest("hi", "hello"), "hi");
        assert_eq!(shortest("abc", "xyz"), "abc");
        assert_eq!(shortest("", "x"), "");
    }

    #[test]
    fn length_is_bytes_not_chars() {
        // "é" is 2 bytes in UTF-8, "ab" is 2 bytes too -> tie -> first.
        assert_eq!(longest("é", "ab"), "é");
        assert_eq!(longest("ab", "é"), "ab");
    }

    #[test]
    fn result_points_into_the_input() {
        let a = String::from("abcdef");
        let b = String::from("xy");
        let r = longest(&a, &b);
        assert_eq!(r.as_ptr(), a.as_ptr(), "no copy: same address as the input");
    }

    #[test]
    fn longest_of_cases() {
        assert_eq!(longest_of(&[]), None);
        assert_eq!(longest_of(&["one"]), Some("one"));
        assert_eq!(longest_of(&["aa", "bbb", "ccc", "d"]), Some("bbb"));
    }

    #[test]
    fn longest_of_result_outlives_the_slice() {
        let text = String::from("alpha beta gamma delta");
        let best;
        {
            let words: Vec<&str> = text.split(' ').collect();
            best = longest_of(&words);
        } // `words` (the Vec) is dropped here, the strings in `text` are not
        assert_eq!(best, Some("alpha"));
    }

    #[test]
    fn pick_first_lets_b_die_early() {
        let a = String::from("keep me");
        let r;
        {
            let b = String::from("temporary");
            r = pick_first(&a, &b);
        }
        assert_eq!(r, "keep me");
    }
}
