//! Provided helper (not an exercise): a tiny std-only micro-benchmark harness used by the
//! `#[ignore]`d `bench_*` tests in every exercise. You build your own, better one in ex01.
//!
//! Run all benchmarks (always in release mode, debug numbers are meaningless):
//! `cargo test --release -p m13-exercises -- --ignored --nocapture bench`

use std::hint::black_box;
use std::time::{Duration, Instant};

/// Runs `f` a few times to warm caches/branch predictors/CPU frequency, then times `samples`
/// individual runs and prints the median and min. Returns the median.
///
/// `black_box` around the *result* stops the optimizer from deleting the work as dead code.
/// Callers should also `black_box` their *inputs* so the work cannot be constant-folded.
pub fn bench<R>(name: &str, samples: u32, mut f: impl FnMut() -> R) -> Duration {
    let samples = samples.max(1);
    for _ in 0..samples.div_ceil(10) {
        black_box(f());
    }
    let mut times = Vec::with_capacity(samples as usize);
    for _ in 0..samples {
        let start = Instant::now();
        black_box(f());
        times.push(start.elapsed());
    }
    times.sort_unstable();
    let median = times[times.len() / 2];
    println!(
        "{name:<36} median {:>12}  min {:>12}  ({samples} samples)",
        format!("{median:.2?}"),
        format!("{:.2?}", times[0]),
    );
    median
}

/// Deterministic pseudo-random numbers (64-bit LCG, Knuth's MMIX constants) so tests and
/// benchmarks need no `rand` crate and are reproducible.
pub struct Lcg(pub u64);

impl Lcg {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        // The high bits of an LCG are much better than the low bits.
        self.0 >> 16
    }

    /// Uniform-ish in `0..n` (n > 0). Slight modulo bias is irrelevant for test data.
    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }
}
