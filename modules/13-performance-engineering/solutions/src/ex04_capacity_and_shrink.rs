//! # ex04 — Pre-size, then shrink: `with_capacity`, `Box<str>`, `Box<[T]>`
//!
//! **Difficulty:** ★ (warmup)
//!
//! **Goal:** when you know (or can cheaply compute) the final size, allocate exactly once.
//! When a collection is finished growing, freeze it into `Box<[T]>` / `Box<str>` to drop the
//! capacity word (and any excess capacity). Also: predict the sizes of the handles themselves.
//!
//! **Concepts:** `Vec::with_capacity`, `String::with_capacity`, exact-size iterators and
//! `collect`, `extend_from_slice`, `into_boxed_slice` / `into_boxed_str`, fat pointers.
//!
//! **Hints (progressive):**
//! 1. `(0..n).map(..).collect()` already allocates exactly once: `Range` + `map` report an exact
//!    `size_hint`, and `collect` uses it. A filter would not (its lower bound is 0).
//! 2. `join_exact`: total = sum of part lengths + `sep.len() * (parts.len() - 1)`. Watch the
//!    empty slice (`saturating_sub`).
//! 3. `csv_line`: write each number with `write!` into one `String`; a decent estimate is
//!    `fields.len() * 4`. Do not build a `Vec<String>` just to `join` it.
//! 4. `handle_sizes`: a `String`/`Vec` is (ptr, cap, len); a `Box<str>`/`&str` is (ptr, len).
//!
//! **Run:** `cargo test -p m13-exercises ex04`

use std::fmt::Write as _;

/// `[0, 1, 4, 9, ...]`, `n` elements, exactly one allocation (none for `n == 0`).
pub fn squares(n: usize) -> Vec<u64> {
    // Exact size_hint -> collect allocates once with capacity == n.
    (0..n as u64).map(|i| i * i).collect()
}

/// Like `parts.join(sep)` but provably one allocation with `capacity() == len()`.
pub fn join_exact(parts: &[&str], sep: &str) -> String {
    let total = parts.iter().map(|p| p.len()).sum::<usize>()
        + sep.len() * parts.len().saturating_sub(1);
    let mut s = String::with_capacity(total);
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            s.push_str(sep);
        }
        s.push_str(p);
    }
    debug_assert_eq!(s.len(), total);
    s
    // Note: std's `[&str]::join` also pre-computes the size; the point is to know *how*.
}

/// Concatenate byte chunks with one allocation.
pub fn concat_all(chunks: &[Vec<u8>]) -> Vec<u8> {
    let total = chunks.iter().map(Vec::len).sum();
    let mut out = Vec::with_capacity(total);
    for c in chunks {
        // memcpy per chunk; never reallocates because capacity is already sufficient.
        out.extend_from_slice(c);
    }
    out
}

/// Provided: the allocation-heavy way (one String per field + the Vec + the join).
pub fn csv_line_naive(fields: &[u32]) -> String {
    fields
        .iter()
        .map(|f| f.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// `"1,22,333"`. Must not create a String per field.
pub fn csv_line(fields: &[u32]) -> String {
    // A guess, not an exact size; a couple of regrowths at worst, never one per field.
    let mut s = String::with_capacity(fields.len() * 4);
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        // Formats the integer straight into our buffer (no temporary String).
        write!(s, "{f}").expect("String write is infallible");
    }
    s
}

/// Freeze a finished list of names: each `String` (24 bytes + spare capacity) becomes a
/// `Box<str>` (16 bytes, exact), and the outer Vec becomes a `Box<[_]>`.
pub fn freeze(names: Vec<String>) -> Box<[Box<str>]> {
    // into_boxed_str / into_boxed_slice shrink-to-fit first (a realloc if cap > len).
    names.into_iter().map(String::into_boxed_str).collect()
}

/// Predict, then check: `[size_of::<String>(), size_of::<Box<str>>(), size_of::<&str>(),
/// size_of::<Box<[u64]>>(), size_of::<Option<Box<str>>>()]` on a 64-bit target.
pub fn handle_sizes() -> [usize; 5] {
    // String = Vec<u8> = (ptr, cap, len) = 24. Box<str>, &str, Box<[T]> = (ptr, len) = 16.
    // Option<Box<str>> is still 16: Box is non-null, so None uses the null niche.
    [24, 16, 16, 16, 16]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alloc_counter::count_allocs;
    use std::mem::size_of;

    #[test]
    fn squares_values_and_exact_capacity() {
        let (v, allocs) = count_allocs(|| squares(1_000));
        assert_eq!(allocs, 1);
        assert_eq!(v.len(), 1_000);
        assert_eq!(v.capacity(), 1_000);
        assert_eq!(&v[..5], &[0, 1, 4, 9, 16]);
        assert_eq!(v[999], 999 * 999);
    }

    #[test]
    fn squares_empty_does_not_allocate() {
        let (v, allocs) = count_allocs(|| squares(0));
        assert!(v.is_empty());
        assert_eq!(allocs, 0);
    }

    #[test]
    fn join_exact_matches_std_join() {
        let cases: [&[&str]; 5] = [&[], &["a"], &["a", "b"], &["", "", ""], &["hello", "world", "!"]];
        for parts in cases {
            for sep in ["", ",", " -- "] {
                let (s, allocs) = count_allocs(|| join_exact(parts, sep));
                assert_eq!(s, parts.join(sep));
                assert_eq!(s.capacity(), s.len(), "parts {parts:?} sep {sep:?}");
                assert!(allocs <= 1);
            }
        }
    }

    #[test]
    fn concat_all_one_allocation() {
        let chunks = vec![vec![1u8, 2], vec![], vec![3, 4, 5], vec![6]];
        let (v, allocs) = count_allocs(|| concat_all(&chunks));
        assert_eq!(v, vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(allocs, 1);
        assert!(concat_all(&[]).is_empty());
    }

    #[test]
    fn csv_line_output() {
        assert_eq!(csv_line(&[]), "");
        assert_eq!(csv_line(&[7]), "7");
        assert_eq!(csv_line(&[1, 22, 333, 0, u32::MAX]), "1,22,333,0,4294967295");
        let many: Vec<u32> = (0..500).collect();
        assert_eq!(csv_line(&many), csv_line_naive(&many));
    }

    #[test]
    fn csv_line_allocates_far_less_than_naive() {
        let many: Vec<u32> = (0..500).map(|i| i * 37).collect();
        let (_, fast) = count_allocs(|| csv_line(&many));
        let (_, naive) = count_allocs(|| csv_line_naive(&many));
        assert!(naive >= 500);
        assert!(fast <= 4, "csv_line allocated {fast} times");
    }

    #[test]
    fn freeze_keeps_contents() {
        let mut names = Vec::with_capacity(10);
        let mut s = String::with_capacity(64);
        s.push_str("ada");
        names.push(s);
        names.push("grace".to_string());
        let frozen = freeze(names);
        assert_eq!(frozen.len(), 2);
        assert_eq!(&*frozen[0], "ada");
        assert_eq!(&*frozen[1], "grace");
    }

    #[test]
    fn predicted_sizes_are_right() {
        assert_eq!(
            handle_sizes(),
            [
                size_of::<String>(),
                size_of::<Box<str>>(),
                size_of::<&str>(),
                size_of::<Box<[u64]>>(),
                size_of::<Option<Box<str>>>(),
            ]
        );
    }

    #[test]
    #[ignore]
    fn bench_csv() {
        use crate::bench_util::bench;
        use std::hint::black_box;
        let many: Vec<u32> = (0..100_000).collect();
        bench("ex04 csv_line_naive", 30, || csv_line_naive(black_box(&many)));
        bench("ex04 csv_line", 30, || csv_line(black_box(&many)));
    }
}
