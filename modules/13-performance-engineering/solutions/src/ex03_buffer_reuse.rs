//! # ex03 — Reuse buffers instead of reallocating
//!
//! **Difficulty:** ★★
//!
//! **Goal:** the cheapest allocation is the one you never make. Hoist buffers out of loops and
//! `clear()` them (which keeps their capacity), let callers pass in an output buffer, and format
//! into a reusable `String` with `write!` instead of `format!`.
//!
//! **Concepts:** `Vec::clear` vs a fresh `Vec::new`, out-parameters (`&mut Vec<T>`),
//! `std::fmt::Write` for `String`, returning `&str` borrowed from `&mut self`, counting
//! allocations in tests.
//!
//! **Hints (progressive):**
//! 1. `line_medians`: one `Vec<i64>` *outside* the line loop. Per line: `clear()`, `extend` with
//!    the parsed numbers, `sort_unstable()`, push the middle element into `out`.
//! 2. `out` belongs to the caller: `clear()` it first, never replace it with a new Vec.
//! 3. `LineFormatter::format`: `self.buf.clear()`, then `write!(self.buf, ...)` (needs
//!    `use std::fmt::Write`). `write!` into a `String` cannot fail, so `.unwrap()` is OK here
//!    (or `let _ =`). Return `&self.buf`.
//! 4. `split_into`: same idea for a `Vec<&'a str>` whose items borrow from the *input* (the
//!    lifetime `'a` ties them together), not from a temporary.
//!
//! **Run:** `cargo test -p m13-exercises ex03`

use std::fmt::Write as _;

/// Provided: the allocating version. One fresh Vec per line.
pub fn line_medians_naive(input: &str) -> Vec<i64> {
    let mut out = Vec::new();
    for line in input.lines() {
        let mut nums: Vec<i64> = line
            .split_whitespace()
            .map(|t| t.parse().unwrap())
            .collect();
        if nums.is_empty() {
            continue;
        }
        nums.sort();
        out.push(nums[nums.len() / 2]);
    }
    out
}

/// For each non-empty line of whitespace-separated integers, push its median (the element at
/// index `len / 2` after sorting) into `out`. `out` is cleared first. Must not allocate per line.
pub fn line_medians(input: &str, out: &mut Vec<i64>) {
    out.clear();
    // One scratch buffer reused for every line. After the longest line it never grows again.
    let mut nums: Vec<i64> = Vec::new();
    for line in input.lines() {
        nums.clear();
        nums.extend(line.split_whitespace().map(|t| t.parse::<i64>().unwrap()));
        if nums.is_empty() {
            continue;
        }
        // We only need the middle element: select_nth_unstable is O(n) vs sort's O(n log n).
        let mid = nums.len() / 2;
        let (_, median, _) = nums.select_nth_unstable(mid);
        out.push(*median);
    }
}

/// Formats records into one reusable buffer.
#[derive(Debug, Default)]
pub struct LineFormatter {
    buf: String,
}

impl LineFormatter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `"#<id>: (<x>, <y>)"` with x and y to 2 decimal places, e.g. `"#7: (1.50, -2.00)"`.
    /// After the first few calls this must not allocate.
    pub fn format(&mut self, id: u32, x: f64, y: f64) -> &str {
        self.buf.clear();
        // `format!` would build a brand-new String every call. `write!` appends into ours.
        // Writing to a String is infallible; the Result exists because fmt::Write is generic.
        write!(self.buf, "#{id}: ({x:.2}, {y:.2})").expect("writing to a String cannot fail");
        &self.buf
    }
}

/// Split `line` on ASCII whitespace into `out` (cleared first). The pieces borrow from `line`,
/// so `out` can be reused across many lines of the same input without allocating.
pub fn split_into<'a>(line: &'a str, out: &mut Vec<&'a str>) {
    out.clear();
    out.extend(line.split_ascii_whitespace());
}

// Alternative approaches:
// - Return `impl Iterator<Item = i64>` and let the caller decide whether to collect at all.
// - For `split_into` across lines with *different* lifetimes, see broken/b01: you cannot keep a
//   `Vec<&str>` alive across owners that die each iteration; reuse `Vec<Range<usize>>` instead
//   or keep the whole input alive.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alloc_counter::count_allocs;

    #[test]
    fn medians_basic() {
        let mut out = Vec::new();
        line_medians("3 1 2\n\n10 40 20 30\n-5\n", &mut out);
        assert_eq!(out, vec![2, 30, -5]);
        assert_eq!(out, line_medians_naive("3 1 2\n\n10 40 20 30\n-5\n"));
    }

    #[test]
    fn medians_clears_out_first() {
        let mut out = vec![99, 98, 97];
        line_medians("1 2 3", &mut out);
        assert_eq!(out, vec![2]);
        line_medians("", &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn medians_allocation_budget_is_independent_of_line_count() {
        let input = "5 3 9 1 7\n".repeat(1_000);
        let mut out = Vec::with_capacity(1_000);
        let ((), allocs) = count_allocs(|| line_medians(&input, &mut out));
        assert_eq!(out.len(), 1_000);
        assert!(out.iter().all(|&m| m == 5));
        // The scratch Vec may grow a couple of times on the first line; that is all.
        assert!(allocs <= 3, "allocated {allocs} times for 1000 lines");
        let (_, naive_allocs) = count_allocs(|| line_medians_naive(&input));
        assert!(naive_allocs >= 1_000);
    }

    #[test]
    fn formatter_output() {
        let mut f = LineFormatter::new();
        assert_eq!(f.format(7, 1.5, -2.0), "#7: (1.50, -2.00)");
        assert_eq!(f.format(12345, 0.004, 9.87654), "#12345: (0.00, 9.88)");
    }

    #[test]
    fn formatter_reuses_its_buffer() {
        let mut f = LineFormatter::new();
        f.format(1, 100.0, 100.0); // warm up: buffer grows once
        let ((), allocs) = count_allocs(|| {
            for i in 0..1_000 {
                let s = f.format(i % 10, 1.0, 2.0);
                assert!(s.starts_with('#'));
            }
        });
        assert_eq!(allocs, 0);
    }

    #[test]
    fn split_into_reuses_vec() {
        let input = "a bb ccc\n  dd   e\n\nx";
        let mut words = Vec::new();
        let mut all = Vec::new();
        for line in input.lines() {
            split_into(line, &mut words);
            all.push(words.len());
        }
        assert_eq!(all, vec![3, 2, 0, 1]);
        split_into("  p  q ", &mut words);
        assert_eq!(words, vec!["p", "q"]);
    }

    #[test]
    fn split_into_no_alloc_after_warmup() {
        let mut words = Vec::with_capacity(8);
        let ((), allocs) = count_allocs(|| {
            for _ in 0..100 {
                split_into("one two three four", &mut words);
            }
        });
        assert_eq!(allocs, 0);
        assert_eq!(words.len(), 4);
    }

    #[test]
    #[ignore]
    fn bench_buffer_reuse() {
        use crate::bench_util::bench;
        use std::hint::black_box;
        let input = "17 3 99 42 8 15 23 4 16 1 2 3\n".repeat(20_000);
        bench("ex03 line_medians_naive", 30, || line_medians_naive(black_box(&input)));
        let mut out = Vec::new();
        bench("ex03 line_medians (reused)", 30, || {
            line_medians(black_box(&input), &mut out);
            out.len()
        });
        let mut f = LineFormatter::new();
        bench("ex03 format! x10k", 30, || {
            (0..10_000).map(|i| format!("#{i}: ({:.2}, {:.2})", 1.0, 2.0).len()).sum::<usize>()
        });
        bench("ex03 LineFormatter x10k", 30, || {
            (0..10_000).map(|i| f.format(i, 1.0, 2.0).len()).sum::<usize>()
        });
    }
}
