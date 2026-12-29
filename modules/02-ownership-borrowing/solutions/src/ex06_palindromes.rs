//! # ex06 — Palindromes on `char`s ★★
//!
//! **Goal:** palindrome checks that are correct for Unicode and allocate nothing
//! (except where noted), plus a "longest palindromic substring" that returns a
//! borrowed `&str` slice of the input.
//!
//! **Concepts:** `chars()` is a `DoubleEndedIterator` (walk from both ends at once),
//! why `s.as_bytes()` reversal breaks on `"é"`, `char_indices` to map chars back to
//! byte offsets for slicing, returning `&str` tied to the input.
//!
//! **Hints:**
//! 1. `is_palindrome`: `let mut it = s.chars().filter(..)`; loop on
//!    `(it.next(), it.next_back())` — both ends consume the *same* iterator, so they
//!    meet in the middle. Or compare `it.clone()` with `it.rev()` using `Iterator::eq`.
//! 2. `longest_palindrome`: collect `char_indices()` into a `Vec<(usize, char)>`
//!    (one allocation is fine here), expand around each center (odd and even), and
//!    convert the char-index window back to byte offsets to slice the original.
//!
//! Run: `cargo test -p m02-exercises ex06`

/// Exact palindrome check on chars (case-sensitive, every char counts).
pub fn is_exact_palindrome(s: &str) -> bool {
    // `Iterator::eq` compares element-wise and short-circuits. No allocation.
    s.chars().eq(s.chars().rev())
}

/// "Sentence" palindrome: ignore everything that is not alphanumeric, and ignore case.
/// `"A man, a plan, a canal: Panama"` is a palindrome.
pub fn is_palindrome(s: &str) -> bool {
    let mut it = s
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase); // to_lowercase can yield >1 char (e.g. 'İ')
    // Two cursors on ONE iterator: `next` eats from the front, `next_back` from the
    // back; when they meet, `next_back` returns None.
    loop {
        match (it.next(), it.next_back()) {
            (Some(a), Some(b)) if a != b => return false,
            (Some(_), Some(_)) => continue,
            _ => return true,
        }
    }
}

/// Longest palindromic substring (exact, by chars). On ties, the leftmost one.
/// Returns a slice of `s`. `""` for empty input.
pub fn longest_palindrome(s: &str) -> &str {
    // Map char positions to byte offsets once. We need random access by char index,
    // which `&str` cannot give in O(1) (UTF-8 is variable width).
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let n = chars.len();
    if n == 0 {
        return "";
    }
    // Expand outwards from [lo, hi] while ends match; return the final window.
    let expand = |mut lo: usize, mut hi: usize| -> (usize, usize) {
        // invariant: chars[lo..=hi] is a palindrome (or lo > hi for an empty even center)
        while lo > 0 && hi + 1 < n && chars[lo - 1].1 == chars[hi + 1].1 {
            lo -= 1;
            hi += 1;
        }
        (lo, hi)
    };
    let (mut best_lo, mut best_hi) = (0, 0);
    for i in 0..n {
        let odd = Some(expand(i, i));
        let even = (i + 1 < n && chars[i].1 == chars[i + 1].1).then(|| expand(i, i + 1));
        // A stack array of two Options: no per-iteration heap allocation.
        for (lo, hi) in [odd, even].into_iter().flatten() {
            if hi - lo > best_hi - best_lo {
                (best_lo, best_hi) = (lo, hi);
            }
        }
    }
    let start = chars[best_lo].0;
    let end = chars
        .get(best_hi + 1)
        .map_or(s.len(), |&(byte, _)| byte);
    &s[start..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_palindromes() {
        assert!(is_exact_palindrome(""));
        assert!(is_exact_palindrome("a"));
        assert!(is_exact_palindrome("racecar"));
        assert!(is_exact_palindrome("abba"));
        assert!(!is_exact_palindrome("abca"));
        assert!(!is_exact_palindrome("Abba"));
    }

    #[test]
    fn exact_palindrome_is_char_based_not_byte_based() {
        // As bytes, "éaé" is [C3 A9 61 C3 A9] which is NOT a byte palindrome.
        assert!(is_exact_palindrome("éaé"));
        assert!(is_exact_palindrome("日本日"));
        assert!(!is_exact_palindrome("日本"));
    }

    #[test]
    fn sentence_palindromes() {
        assert!(is_palindrome("A man, a plan, a canal: Panama"));
        assert!(is_palindrome("No 'x' in Nixon"));
        assert!(is_palindrome(""));
        assert!(is_palindrome("!!!"));
        assert!(!is_palindrome("race a car"));
        assert!(is_palindrome("Ésé"));
    }

    #[test]
    fn longest_palindrome_cases() {
        assert_eq!(longest_palindrome("babad"), "bab");
        assert_eq!(longest_palindrome("cbbd"), "bb");
        assert_eq!(longest_palindrome("a"), "a");
        assert_eq!(longest_palindrome(""), "");
        assert_eq!(longest_palindrome("abc"), "a");
        assert_eq!(longest_palindrome("forgeeksskeegfor"), "geeksskeeg");
        assert_eq!(longest_palindrome("xéaéy"), "éaé");
    }

    #[test]
    fn longest_palindrome_borrows_input() {
        let s = String::from("zzracecarzz!");
        let p = longest_palindrome(&s);
        assert_eq!(p, "zzracecarzz");
        assert_eq!(p.as_ptr(), s.as_ptr());
    }
}
