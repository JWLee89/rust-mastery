//! # ex10 — Binary search vs linear scan (and branchless binary search)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** Big-O says binary search wins. The CPU says: for small arrays, a linear scan that
//! the compiler vectorizes, with no unpredictable branches, is often faster. Implement four
//! `lower_bound`s (index of the first element `>= x` in a sorted slice), verify they agree with
//! `partition_point`, and benchmark them at sizes 8, 64, 1024 and 1M to find the crossover on
//! *your* machine.
//!
//! **Concepts:** branch misprediction (~15-20 cycles each on modern cores), data-dependent
//! branches vs conditional moves, counting instead of searching, `partition_point`, hybrid
//! algorithms.
//!
//! **Hints (progressive):**
//! 1. `lower_bound_linear`: in a sorted slice, the answer is the *number* of elements `< x`.
//!    `xs.iter().filter(|&&v| v < x).count()` has no early exit and no unpredictable branch;
//!    LLVM vectorizes it into compare + subtract.
//! 2. `lower_bound_binary`: classic half-open `[lo, hi)` loop; `mid = lo + (hi - lo) / 2`.
//! 3. `lower_bound_branchless`: keep `base` and `len`. While `len > 1`: `half = len / 2`;
//!    `if xs[base + half - 1] < x { base += half }` — or better
//!    `std::hint::select_unpredictable(cond, base + half, base)` so it becomes a `csel`/`cmov`;
//!    `len -= half`. Finish with one comparison. The loop count depends only on `len`, never on
//!    the data, so there is nothing for the branch predictor to get wrong.
//! 4. `lower_bound_hybrid`: binary-search down to a window of ≤ 32 elements, then linear-count.
//!
//! **Run:** `cargo test -p m13-exercises ex10`
//! **Bench:** `cargo test --release -p m13-exercises ex10 -- --ignored --nocapture`

/// Linear "search" by counting. O(n), but branch-free and SIMD-friendly.
pub fn lower_bound_linear(xs: &[u32], x: u32) -> usize {
    // Valid only because `xs` is sorted: every element < x comes before every element >= x.
    xs.iter().filter(|&&v| v < x).count()
}

/// Classic binary search. O(log n), one hard-to-predict branch per step.
pub fn lower_bound_binary(xs: &[u32], x: u32) -> usize {
    let (mut lo, mut hi) = (0, xs.len());
    while lo < hi {
        // `lo + (hi - lo) / 2` never overflows (the famous Java bug was `(lo + hi) / 2`).
        let mid = lo + (hi - lo) / 2;
        if xs[mid] < x {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Branchless binary search: the number of iterations depends only on `xs.len()`.
pub fn lower_bound_branchless(xs: &[u32], x: u32) -> usize {
    if xs.is_empty() {
        return 0;
    }
    let mut base = 0;
    let mut len = xs.len();
    while len > 1 {
        let half = len / 2;
        // Invariant: the answer is in [base, base + len]. We want a select, not a jump:
        // `select_unpredictable` (stable since 1.88) tells LLVM the condition is a coin flip so
        // it should emit `csel` (aarch64) / `cmov` (x86). A plain `if` usually gets the same
        // code here, but the hint makes the intent explicit and robust.
        base = std::hint::select_unpredictable(xs[base + half - 1] < x, base + half, base);
        len -= half;
    }
    // One element left at `base`; the answer is base or base + 1.
    base + usize::from(xs[base] < x)
}

/// Binary search until the window is small, then count linearly.
pub fn lower_bound_hybrid(xs: &[u32], x: u32) -> usize {
    const WINDOW: usize = 32;
    let (mut lo, mut hi) = (0, xs.len());
    while hi - lo > WINDOW {
        let mid = lo + (hi - lo) / 2;
        if xs[mid] < x {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo + lower_bound_linear(&xs[lo..hi], x)
}

// Alternative approaches:
// - `xs.partition_point(|&v| v < x)` is std's answer, and use it in real code: current std
//   implements `binary_search_by` with the same base/len loop as `lower_bound_branchless`,
//   using `core::hint::select_unpredictable` to ask for a conditional move.
// - Eytzinger layout (store the implicit BFS order of the search tree) makes binary search
//   cache-friendly and prefetchable for huge arrays.
// - For tiny *fixed* tables (e.g. 8 thresholds), `xs.iter().map(|&v| (v < x) as usize).sum()`
//   on a `[u32; 8]` compiles to two SIMD compares and a horizontal add.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench_util::Lcg;

    type Lb = fn(&[u32], u32) -> usize;
    const ALL: [(&str, Lb); 4] = [
        ("linear", lower_bound_linear),
        ("binary", lower_bound_binary),
        ("branchless", lower_bound_branchless),
        ("hybrid", lower_bound_hybrid),
    ];

    #[test]
    fn empty_slice() {
        for (name, f) in ALL {
            assert_eq!(f(&[], 5), 0, "{name}");
        }
    }

    #[test]
    fn small_hand_checked() {
        let xs = [1, 3, 3, 3, 7, 9];
        let cases = [(0, 0), (1, 0), (2, 1), (3, 1), (4, 4), (7, 4), (8, 5), (9, 5), (10, 6)];
        for (name, f) in ALL {
            for (x, want) in cases {
                assert_eq!(f(&xs, x), want, "{name}: x={x}");
            }
        }
    }

    #[test]
    fn extremes() {
        let xs = [0, 0, u32::MAX];
        for (name, f) in ALL {
            assert_eq!(f(&xs, 0), 0, "{name}");
            assert_eq!(f(&xs, 1), 2, "{name}");
            assert_eq!(f(&xs, u32::MAX), 2, "{name}");
        }
    }

    #[test]
    fn agree_with_partition_point_on_random_sorted_inputs() {
        let mut rng = Lcg(5);
        for len in 0..=100 {
            let mut xs: Vec<u32> = (0..len).map(|_| rng.below(50) as u32).collect();
            xs.sort_unstable();
            for x in 0..=51 {
                let want = xs.partition_point(|&v| v < x);
                for (name, f) in ALL {
                    assert_eq!(f(&xs, x), want, "{name}: len={len} x={x}");
                }
            }
        }
    }

    #[test]
    fn large_input() {
        let xs: Vec<u32> = (0..100_000).map(|i| i * 2).collect();
        for (name, f) in ALL {
            assert_eq!(f(&xs, 0), 0, "{name}");
            assert_eq!(f(&xs, 12_345), 6_173, "{name}");
            assert_eq!(f(&xs, 12_346), 6_173, "{name}");
            assert_eq!(f(&xs, 1_000_000), 100_000, "{name}");
        }
    }

    #[test]
    #[ignore]
    fn bench_search() {
        use crate::bench_util::bench;
        use std::hint::black_box;
        for n in [8usize, 64, 1024, 1 << 20] {
            let xs: Vec<u32> = (0..n as u32).map(|i| i * 3).collect();
            let mut rng = Lcg(3);
            let queries: Vec<u32> = (0..1_000).map(|_| rng.below(3 * n as u64) as u32).collect();
            for (name, f) in ALL {
                if name == "linear" && n > 1024 {
                    continue; // 1000 * 1M comparisons: you get the point
                }
                bench(&format!("ex10 {name:<10} n={n}"), 30, || {
                    queries.iter().map(|&q| f(black_box(&xs), q)).sum::<usize>()
                });
            }
        }
    }
}
