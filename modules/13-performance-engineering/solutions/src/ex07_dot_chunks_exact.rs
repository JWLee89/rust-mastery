//! # ex07 — Bounds-check-free dot products with `chunks_exact`
//!
//! **Difficulty:** ★★
//!
//! **Goal:** write dot products the optimizer can turn into SIMD. Three ideas:
//! 1. Prove lengths up front (`assert_eq!` or re-slicing) so indexing needs no per-iteration
//!    bounds check.
//! 2. Use `chunks_exact(N)`: every chunk has *exactly* N elements, known at compile time, so the
//!    inner loop has no checks and fully unrolls; the leftover goes in `remainder()`.
//! 3. Use N independent accumulators. Floating-point addition is not associative, so LLVM will
//!    **not** reorder `sum += a*b` into parallel lanes for you; with N separate accumulators
//!    *you* chose the reordering, and it can vectorize them.
//!
//! **Concepts:** bounds-check elimination, `zip`, `chunks_exact` + `remainder`, `as_chunks`
//! (arrays instead of slices), multiple
//! accumulators, float non-associativity, integer widening (`i32` products into `i64`).
//!
//! **Hints (progressive):**
//! 1. `dot_iter`: `a.iter().zip(b).map(|(x, y)| x * y).sum()`.
//! 2. `dot_chunks`: `let (ca, cb) = (a.chunks_exact(8), b.chunks_exact(8));` keep both iterators
//!    in variables so you can call `.remainder()` *after* the loop: iterate with `ca.clone()` or
//!    `zip(&mut ..)`… or grab the remainders before the loop. (broken/b02 shows the trap.)
//! 3. Inside the loop: `for i in 0..8 { acc[i] += x[i] * y[i]; }` — `x: &[f32]` of length 8 is
//!    known to the optimizer here, so the checks vanish. Converting with
//!    `<&[f32; 8]>::try_from(x).unwrap()` makes it explicit.
//! 4. Finish: `acc.iter().sum::<f32>() + remainder dot`.
//! 5. `dot_i32`: `let (chunks, rest) = a.as_chunks::<4>();` gives `&[[i32; 4]]` and the tail.
//!    Widen with `i64::from(x)` *before* multiplying.
//!
//! **Run:** `cargo test -p m13-exercises ex07`
//! **Bench:** `cargo test --release -p m13-exercises ex07 -- --ignored --nocapture`, then try
//! `RUSTFLAGS="-C target-cpu=native"` and compare.

/// Provided: the C-style version. Bounds checks on `b[i]` (and maybe `a[i]`) every iteration,
/// and a single serial accumulator.
#[allow(clippy::needless_range_loop)] // intentionally naive
pub fn dot_indexed(a: &[f32], b: &[f32]) -> f32 {
    let mut sum = 0.0;
    for i in 0..a.len() {
        sum += a[i] * b[i];
    }
    sum
}

/// Iterator version. Panics if lengths differ.
pub fn dot_iter(a: &[f32], b: &[f32]) -> f32 {
    // zip silently stops at the shorter input; a length mismatch is a caller bug, so say so.
    assert_eq!(a.len(), b.len(), "dot product of slices with different lengths");
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// 8 independent accumulators over `chunks_exact(8)`. Panics if lengths differ.
// Recent clippy suggests `as_chunks::<8>()` for a *constant* chunk size (see `dot_i32`). We keep
// `chunks_exact` here on purpose: it is the classic, still-everywhere pattern you must be able
// to read, and it also works when the size is only known at runtime.
#[allow(clippy::chunks_exact_to_as_chunks)]
pub fn dot_chunks(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len(), "dot product of slices with different lengths");
    let ca = a.chunks_exact(8);
    let cb = b.chunks_exact(8);
    // Take the tails *before* the iterators are consumed by the loop.
    let tail: f32 = ca.remainder().iter().zip(cb.remainder()).map(|(x, y)| x * y).sum();
    let mut acc = [0.0f32; 8];
    for (x, y) in ca.zip(cb) {
        // x and y have length exactly 8: the compiler knows i < 8 <= len, no bounds checks.
        // This loop becomes two 4-wide (NEON) or one 8-wide (AVX) multiply-add.
        for i in 0..8 {
            acc[i] += x[i] * y[i];
        }
    }
    acc.iter().sum::<f32>() + tail
}

/// Exact integer dot product: widen each product to i64 so it cannot overflow for realistic
/// lengths. Use `as_chunks::<4>()` with 4 accumulators. Panics if lengths differ.
pub fn dot_i32(a: &[i32], b: &[i32]) -> i64 {
    assert_eq!(a.len(), b.len(), "dot product of slices with different lengths");
    // `as_chunks` (stable since 1.88) splits into `&[[i32; 4]]` + remainder `&[i32]`. The chunk
    // length is in the *type*, so there is nothing left for the optimizer to prove.
    let (ca, ra) = a.as_chunks::<4>();
    let (cb, rb) = b.as_chunks::<4>();
    let tail: i64 = ra
        .iter()
        .zip(rb)
        .map(|(&x, &y)| i64::from(x) * i64::from(y))
        .sum();
    let mut acc = [0i64; 4];
    for (x, y) in ca.iter().zip(cb) {
        for i in 0..4 {
            acc[i] += i64::from(x[i]) * i64::from(y[i]);
        }
    }
    acc.iter().sum::<i64>() + tail
}

/// Sum of bytes, the memory-bandwidth way: read u8 (1 byte each, 16 per NEON register) and
/// accumulate in u64 at the end. Must give the exact sum for any length.
pub fn sum_bytes(data: &[u8]) -> u64 {
    // Sum each 4096-byte chunk in u32 (at most 4096 * 255 < 2^32, so it cannot overflow),
    // then widen once per chunk. The narrow inner accumulator packs 4 lanes per 128-bit NEON
    // register instead of 2 for u64, and the widening cost is amortised over 4096 bytes.
    data.chunks(4096)
        .map(|c| u64::from(c.iter().map(|&b| u32::from(b)).sum::<u32>()))
        .sum()
}

// Alternative approaches:
// - `std::simd::f32x8` (nightly `portable_simd`) states the vector width explicitly.
// - `core::arch::aarch64::vfmaq_f32` / `x86_64::_mm256_fmadd_ps` intrinsics: fastest, `unsafe`,
//   one target only (gate with `#[cfg(target_arch)]` / `is_x86_feature_detected!`).
// - `f32::mul_add` for fused multiply-add: only fast with `-C target-cpu=native` (or a target
//   feature) that has FMA; otherwise it calls a slow libm routine.

#[cfg(test)]
mod tests {
    use super::*;

    fn vecs(n: usize) -> (Vec<f32>, Vec<f32>) {
        let a = (0..n).map(|i| (i % 17) as f32 * 0.25 - 2.0).collect();
        let b = (0..n).map(|i| (i % 11) as f32 * 0.5 - 1.0).collect();
        (a, b)
    }

    fn close(x: f32, y: f32) -> bool {
        (x - y).abs() <= 1e-3 * (1.0 + x.abs().max(y.abs()))
    }

    #[test]
    fn small_exact_cases() {
        assert_eq!(dot_iter(&[], &[]), 0.0);
        assert_eq!(dot_chunks(&[], &[]), 0.0);
        assert_eq!(dot_iter(&[1.0, 2.0, 3.0], &[4.0, 5.0, 6.0]), 32.0);
        assert_eq!(dot_chunks(&[1.0, 2.0, 3.0], &[4.0, 5.0, 6.0]), 32.0);
    }

    #[test]
    fn every_tail_length_is_handled() {
        // 0..=40 covers: no full chunk, exact multiples of 8, and every remainder size.
        for n in 0..=40 {
            let (a, b) = vecs(n);
            let want = dot_indexed(&a, &b);
            assert!(close(dot_iter(&a, &b), want), "dot_iter n={n}");
            assert!(close(dot_chunks(&a, &b), want), "dot_chunks n={n}");
        }
    }

    #[test]
    fn large_input_agrees_within_float_tolerance() {
        let (a, b) = vecs(100_003);
        let want = dot_indexed(&a, &b);
        // Different summation order => slightly different rounding. Never compare floats
        // from differently-ordered reductions with ==.
        assert!(close(dot_chunks(&a, &b), want));
    }

    #[test]
    #[should_panic(expected = "different lengths")]
    fn chunks_panics_on_mismatch() {
        dot_chunks(&[1.0, 2.0], &[1.0]);
    }

    #[test]
    #[should_panic(expected = "different lengths")]
    fn iter_panics_on_mismatch() {
        dot_iter(&[1.0], &[]);
    }

    #[test]
    fn integer_dot_is_exact_and_widened() {
        for n in 0..=13 {
            let a: Vec<i32> = (0..n).map(|i| i * 3 - 7).collect();
            let b: Vec<i32> = (0..n).map(|i| 5 - i * i).collect();
            let want: i64 = a.iter().zip(&b).map(|(&x, &y)| i64::from(x) * i64::from(y)).sum();
            assert_eq!(dot_i32(&a, &b), want, "n={n}");
        }
        // i32::MAX * i32::MAX overflows i32 by far, but not i64. (Alternating signs keep the
        // *sum* inside i64 too: 6 * MAX² would not fit.)
        let m = i32::MAX;
        let a = [m; 6];
        let b = [m, -m, m, -m, m, 1];
        let m64 = i64::from(m);
        assert_eq!(dot_i32(&a, &b), m64 * m64 + m64);
    }

    #[test]
    #[should_panic(expected = "different lengths")]
    fn i32_panics_on_mismatch() {
        dot_i32(&[1, 2, 3], &[1, 2]);
    }

    #[test]
    fn sum_bytes_exact() {
        assert_eq!(sum_bytes(&[]), 0);
        assert_eq!(sum_bytes(&[1, 2, 3]), 6);
        let all = vec![255u8; 1_000_003];
        assert_eq!(sum_bytes(&all), 255 * 1_000_003);
    }

    #[test]
    #[ignore]
    fn bench_dot() {
        use crate::bench_util::bench;
        use std::hint::black_box;
        let (a, b) = vecs(1 << 20);
        bench("ex07 dot_indexed (1M f32)", 50, || dot_indexed(black_box(&a), black_box(&b)));
        bench("ex07 dot_iter", 50, || dot_iter(black_box(&a), black_box(&b)));
        bench("ex07 dot_chunks (8 acc)", 50, || dot_chunks(black_box(&a), black_box(&b)));
        let bytes = vec![7u8; 1 << 24];
        bench("ex07 sum_bytes (16 MiB)", 30, || sum_bytes(black_box(&bytes)));
    }
}
