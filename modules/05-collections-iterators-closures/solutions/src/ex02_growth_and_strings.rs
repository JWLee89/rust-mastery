//! # ex02 — Watching Vec grow; building Strings efficiently
//!
//! **Difficulty:** ★ (warmup)
//!
//! **Goal:** observe amortized growth with your own eyes, then apply `with_capacity` /
//! `reserve` and efficient `String` building.
//!
//! **Concepts:** `len` vs `capacity`, reallocation, `Vec::with_capacity`, `String::with_capacity`,
//! `push_str`, `write!` into a `String`, `char` vs byte length.
//!
//! **Hints (progressive):**
//! 1. A reallocation happened whenever `capacity()` changes after a `push`.
//! 2. Pre-sizing with `Vec::with_capacity(n)` means pushing `n` items never reallocates.
//! 3. For `join_quoted`, compute the exact output length first, then `String::with_capacity`.
//! 4. `str::len()` is the length in **bytes** (UTF-8); `chars().count()` is the number of
//!    Unicode scalar values.
//!
//! **Run:** `cargo test -p m05-exercises ex02`

/// Push `n` items into a Vec<u64> (pre-sized to `n` if `presize`), and return how many times
/// the capacity changed (= how many (re)allocations happened).
pub fn count_reallocations(n: usize, presize: bool) -> usize {
    let mut v: Vec<u64> = if presize {
        Vec::with_capacity(n)
    } else {
        Vec::new()
    };
    let mut changes = 0;
    let mut cap = v.capacity();
    for i in 0..n as u64 {
        v.push(i);
        if v.capacity() != cap {
            changes += 1;
            cap = v.capacity();
        }
    }
    changes
}

/// Join words as `"a", "b", "c"` (each wrapped in double quotes, separated by `", "`).
/// The returned string must have been allocated exactly once (capacity computed up front).
pub fn join_quoted(words: &[&str]) -> String {
    if words.is_empty() {
        return String::new();
    }
    // Exact size: every word + 2 quotes, plus ", " between words.
    let needed: usize = words.iter().map(|w| w.len() + 2).sum::<usize>() + 2 * (words.len() - 1);
    let mut out = String::with_capacity(needed);
    for (i, w) in words.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push('"');
        out.push_str(w);
        out.push('"');
    }
    debug_assert_eq!(out.len(), needed);
    out
    // Alternative: words.iter().map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(", ")
    // is shorter but allocates one String per word plus a Vec.
}

/// Render a multiplication table row like `"3: 3 6 9 12"` for `n = 3, upto = 4`.
/// Use `write!` into a String instead of `format!` + concatenation.
pub fn table_row(n: u32, upto: u32) -> String {
    use std::fmt::Write; // brings `write!` support for String into scope
    let mut s = String::new();
    // write! to a String cannot fail; `unwrap` documents that we know it.
    write!(s, "{n}:").unwrap();
    for k in 1..=upto {
        write!(s, " {}", n * k).unwrap();
    }
    s
}

/// Return `(byte_len, char_count)` of a string.
pub fn lengths(s: &str) -> (usize, usize) {
    (s.len(), s.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presized_never_reallocates_after_creation() {
        assert_eq!(count_reallocations(1000, true), 0);
        assert_eq!(count_reallocations(0, true), 0);
    }

    #[test]
    fn growth_is_amortized_logarithmic() {
        assert_eq!(count_reallocations(0, false), 0);
        assert_eq!(count_reallocations(1, false), 1);
        // Doubling growth means ~log2(n) reallocations, not n.
        let r = count_reallocations(1_000_000, false);
        assert!((15..=25).contains(&r), "got {r} reallocations");
    }

    #[test]
    fn join_quoted_basic() {
        let s = join_quoted(&["a", "bc", "def"]);
        assert_eq!(s, r#""a", "bc", "def""#);
        assert_eq!(s.capacity(), s.len(), "should allocate exactly once with exact size");
    }

    #[test]
    fn join_quoted_edge() {
        assert_eq!(join_quoted(&[]), "");
        assert_eq!(join_quoted(&["x"]), "\"x\"");
        assert_eq!(join_quoted(&[""]), "\"\"");
    }

    #[test]
    fn table_row_basic() {
        assert_eq!(table_row(3, 4), "3: 3 6 9 12");
        assert_eq!(table_row(7, 0), "7:");
    }

    #[test]
    fn lengths_utf8() {
        assert_eq!(lengths("abc"), (3, 3));
        assert_eq!(lengths("héllo"), (6, 5));
        assert_eq!(lengths("🦀"), (4, 1));
        assert_eq!(lengths(""), (0, 0));
    }
}
