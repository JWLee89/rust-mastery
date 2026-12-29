//! # ex14 — Branch prediction: sorted vs random data, and branchless code
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** the famous Stack Overflow question "why is processing a sorted array faster than an
//! unsorted one?" in Rust. A data-dependent `if` costs ~nothing when the predictor guesses right
//! and ~15-20 cycles when it guesses wrong; on random data it guesses wrong half the time.
//! Rewrite branchy loops so the condition becomes *arithmetic* (a mask or a 0/1 multiply), which
//! has a fixed cost and lets the loop vectorize. Then benchmark sorted vs shuffled input.
//!
//! **Concepts:** branch misprediction, `bool as u64` / `u64::from(bool)`, masks with
//! `0u64.wrapping_sub(cond as u64)`, `min`/`max`/`clamp` compile to `csel`, filtering by
//! "write always, advance conditionally" (branchless compaction).
//!
//! **Hints (progressive):**
//! 1. `sum_at_least`: `u64::from(x) * u64::from(x >= t)`: multiply by 0 or 1, no jump.
//! 2. `count_byte`: `.filter(..).count()` is already branchless after optimization, but write it
//!    as a sum of `usize::from(b == needle)` to make that explicit.
//! 3. `clamp_all`: `*x = (*x).clamp(lo, hi)` per element; check `lo <= hi` once, up front.
//! 4. `compact_below`: write `xs[i]` to `out[len]` *unconditionally*, then
//!    `len += usize::from(xs[i] < t)`. The output buffer needs `xs.len()` slots of scratch.
//!
//! **Run:** `cargo test -p m13-exercises ex14`
//! **Bench:** `cargo test --release -p m13-exercises ex14 -- --ignored --nocapture`

/// Provided: branchy version. (LLVM may or may not turn this into a select by itself; that is
/// exactly why you measure.)
pub fn sum_at_least_branchy(xs: &[u8], t: u8) -> u64 {
    let mut sum = 0u64;
    for &x in xs {
        if x >= t {
            sum += u64::from(x);
        }
    }
    sum
}

/// Sum of elements `>= t`, with no data-dependent branch.
pub fn sum_at_least(xs: &[u8], t: u8) -> u64 {
    // The comparison produces 0 or 1; multiplying is a fixed-cost data dependency, not a jump.
    xs.iter().map(|&x| u64::from(x) * u64::from(x >= t)).sum()
}

/// Number of occurrences of `needle`.
pub fn count_byte(haystack: &[u8], needle: u8) -> usize {
    // Vectorizes into 16-byte compares on NEON; `memchr::memchr_iter(..).count()` is the
    // crate-level equivalent when you need it even faster.
    haystack.iter().map(|&b| usize::from(b == needle)).sum()
}

/// Clamp every element into `[lo, hi]`. Panics if `lo > hi` (like `Ord::clamp`).
pub fn clamp_all(xs: &mut [i32], lo: i32, hi: i32) {
    // Check once outside the loop, so the loop body has no panic path.
    assert!(lo <= hi, "clamp_all: lo > hi");
    for x in xs {
        // `max` then `min` = two `csel`s, or one SIMD `smax`/`smin` pair per 4 lanes.
        *x = (*x).max(lo).min(hi);
    }
}

/// Copy the elements `< t` of `xs` to the front of `out` (in order) and return how many there
/// are. `out` is resized to at least `xs.len()`; its contents after the returned count are
/// unspecified. Branchless: every element is written, only the cursor advance is conditional.
pub fn compact_below(xs: &[u32], t: u32, out: &mut Vec<u32>) -> usize {
    if out.len() < xs.len() {
        out.resize(xs.len(), 0);
    }
    let out = &mut out[..xs.len()]; // slicing up front: the compiler knows len <= xs.len()
    let mut len = 0;
    for &x in xs {
        // `len < xs.len()` always holds here (len only grows once per element), but the
        // compiler cannot prove it, so this index keeps a (perfectly predicted) bounds check.
        out[len] = x;
        len += usize::from(x < t);
    }
    len
}

// Alternative approaches:
// - Sort first if you will scan many times: sorted data makes the branchy version fast too (the
//   predictor sees "no, no, no, ..., yes, yes, yes"). Sorting costs O(n log n) once.
// - `core::hint::select_unpredictable(cond, a, b)` (stable since 1.88) asks for a cmov/csel when
//   you want a select but the expression is too complex for the optimizer to convert.
// - Profile-guided optimization (PGO) teaches LLVM which branches are hot/biased.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench_util::Lcg;

    fn random_bytes(n: usize, seed: u64) -> Vec<u8> {
        let mut rng = Lcg(seed);
        (0..n).map(|_| rng.below(256) as u8).collect()
    }

    #[test]
    fn sum_at_least_matches_branchy() {
        let xs = random_bytes(10_001, 1);
        for t in [0, 1, 127, 128, 200, 255] {
            assert_eq!(sum_at_least(&xs, t), sum_at_least_branchy(&xs, t), "t = {t}");
        }
        assert_eq!(sum_at_least(&[], 0), 0);
        assert_eq!(sum_at_least(&[255; 4], 255), 1020);
        assert_eq!(sum_at_least(&[254; 4], 255), 0);
    }

    #[test]
    fn count_byte_works() {
        assert_eq!(count_byte(b"hello world", b'o'), 2);
        assert_eq!(count_byte(b"", b'o'), 0);
        assert_eq!(count_byte(b"\n\n\n", b'\n'), 3);
        let xs = random_bytes(5_000, 2);
        assert_eq!(count_byte(&xs, 42), xs.iter().filter(|&&b| b == 42).count());
    }

    #[test]
    fn clamp_all_works() {
        let mut v = vec![-10, 0, 5, 10, 99, i32::MIN, i32::MAX];
        clamp_all(&mut v, 0, 10);
        assert_eq!(v, vec![0, 0, 5, 10, 10, 0, 10]);
        let mut e: Vec<i32> = vec![];
        clamp_all(&mut e, 1, 1);
        assert!(e.is_empty());
        let mut one = vec![3, 4, 5];
        clamp_all(&mut one, 4, 4);
        assert_eq!(one, vec![4, 4, 4]);
    }

    #[test]
    #[should_panic(expected = "lo > hi")]
    fn clamp_all_rejects_bad_range() {
        clamp_all(&mut [1], 5, 4);
    }

    #[test]
    fn compact_below_works() {
        let mut out = Vec::new();
        let n = compact_below(&[5, 1, 9, 2, 2, 7, 0], 3, &mut out);
        assert_eq!(&out[..n], &[1, 2, 2, 0]);
        assert_eq!(compact_below(&[], 3, &mut out), 0);
        assert_eq!(compact_below(&[4, 5], 3, &mut out), 0);
        let n = compact_below(&[1, 2], 3, &mut out);
        assert_eq!(&out[..n], &[1, 2]);
    }

    #[test]
    fn compact_below_matches_filter() {
        let mut rng = Lcg(3);
        let xs: Vec<u32> = (0..3_000).map(|_| rng.below(1_000) as u32).collect();
        let mut out = vec![0; 10]; // too small on purpose: must be grown
        for t in [0, 1, 500, 999, 1_000, u32::MAX] {
            let n = compact_below(&xs, t, &mut out);
            let want: Vec<u32> = xs.iter().copied().filter(|&x| x < t).collect();
            assert_eq!(&out[..n], &want[..], "t = {t}");
        }
    }

    #[test]
    #[ignore]
    fn bench_branches() {
        use crate::bench_util::bench;
        use std::hint::black_box;
        let random = random_bytes(1 << 20, 9);
        let mut sorted = random.clone();
        sorted.sort_unstable();
        bench("ex14 branchy, random", 30, || sum_at_least_branchy(black_box(&random), 128));
        bench("ex14 branchy, sorted", 30, || sum_at_least_branchy(black_box(&sorted), 128));
        bench("ex14 branchless, random", 30, || sum_at_least(black_box(&random), 128));
        bench("ex14 branchless, sorted", 30, || sum_at_least(black_box(&sorted), 128));
        let xs: Vec<u32> = random.iter().map(|&b| u32::from(b)).collect();
        let mut out = Vec::new();
        bench("ex14 filter+collect", 30, || {
            black_box(&xs).iter().copied().filter(|&x| x < 128).collect::<Vec<_>>().len()
        });
        bench("ex14 compact_below", 30, || compact_below(black_box(&xs), 128, &mut out));
    }
}
