//! # ex01 — Build a benchmark harness (and meet Amdahl)
//!
//! **Difficulty:** ★ (warmup)
//!
//! **Goal:** write the core of a micro-benchmark harness with nothing but `std`: warm up, take
//! many samples, summarise them robustly (min / median / mean / standard deviation), and decide
//! whether two measurements actually differ. Then encode Amdahl's law so you can predict the
//! *ceiling* of an optimization before you spend a day on it.
//!
//! **Concepts:** `std::time::Instant`, `std::hint::black_box`, warmup, why the median beats the
//! mean for timing data, variance/noise, Amdahl's law.
//!
//! **Hints (progressive):**
//! 1. `measure` must call `f` exactly `warmup + samples` times, but only *time* the last
//!    `samples` calls. Wrap the result of `f()` in `black_box` so the optimizer cannot delete it.
//! 2. `summarize`: sort first (`sort_unstable` is fine for `Duration`). For an even number of
//!    samples the median is the mean of the two middle elements.
//! 3. Do the variance arithmetic in `f64` nanoseconds (`d.as_nanos() as f64`). Use the
//!    *population* standard deviation (divide by `n`).
//! 4. Amdahl: if a fraction `p` of the runtime is sped up by a factor `s`, the new runtime is
//!    `(1 - p) + p / s` of the old one.
//!
//! **Run:** `cargo test -p m13-exercises ex01`

use std::hint::black_box;
use std::time::{Duration, Instant};

/// A robust summary of timing samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Summary {
    pub min: Duration,
    pub max: Duration,
    pub median: Duration,
    pub mean: Duration,
    /// Population standard deviation, in nanoseconds.
    pub stddev_ns: f64,
}

/// Call `f` `warmup` times without timing, then `samples` times, timing each call individually.
/// Returns the `samples` durations in the order they were taken.
pub fn measure<R>(warmup: u32, samples: u32, mut f: impl FnMut() -> R) -> Vec<Duration> {
    todo!()
}

/// Summarise samples. Sorts `samples` in place. Returns `None` if `samples` is empty.
pub fn summarize(samples: &mut [Duration]) -> Option<Summary> {
    todo!()
}

/// Speedup factor of `new` relative to `old`: `old / new`. 2.0 means "twice as fast".
pub fn speedup(old: Duration, new: Duration) -> f64 {
    todo!()
}

/// A deliberately simple noise rule: two results differ only if their medians are further apart
/// than twice the larger of the two standard deviations. (Criterion does real statistics:
/// bootstrap confidence intervals. This is the back-of-the-envelope version.)
pub fn differs(a: &Summary, b: &Summary) -> bool {
    todo!()
}

/// Amdahl's law: overall speedup when a fraction `p` (0..=1) of the runtime is made `s` times
/// faster.
pub fn amdahl_speedup(p: f64, s: f64) -> f64 {
    todo!()
}

/// The best possible overall speedup if the fraction `p` became infinitely fast.
/// Returns `f64::INFINITY` for `p == 1.0`.
pub fn amdahl_ceiling(p: f64) -> f64 {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ns(n: u64) -> Duration {
        Duration::from_nanos(n)
    }

    #[test]
    fn measure_calls_warmup_plus_samples_times() {
        let mut calls = 0u32;
        let v = measure(3, 7, || {
            calls += 1;
            calls
        });
        assert_eq!(calls, 10);
        assert_eq!(v.len(), 7);
    }

    #[test]
    fn measure_zero_samples() {
        let mut calls = 0;
        let v = measure(2, 0, || calls += 1);
        assert!(v.is_empty());
        assert_eq!(calls, 2);
    }

    #[test]
    fn measure_takes_real_time() {
        let v = measure(0, 3, || std::thread::sleep(Duration::from_millis(2)));
        assert!(v.iter().all(|d| *d >= Duration::from_millis(2)));
    }

    #[test]
    fn summarize_empty_is_none() {
        assert_eq!(summarize(&mut []), None);
    }

    #[test]
    fn summarize_odd() {
        let mut s = [ns(30), ns(10), ns(20)];
        let sum = summarize(&mut s).unwrap();
        assert_eq!(sum.min, ns(10));
        assert_eq!(sum.max, ns(30));
        assert_eq!(sum.median, ns(20));
        assert_eq!(sum.mean, ns(20));
        // population stddev of 10,20,30 = sqrt(200/3)
        assert!((sum.stddev_ns - (200.0f64 / 3.0).sqrt()).abs() < 1e-9);
    }

    #[test]
    fn summarize_even_median_is_midpoint() {
        let mut s = [ns(40), ns(10), ns(20), ns(30)];
        let sum = summarize(&mut s).unwrap();
        assert_eq!(sum.median, ns(25));
        assert_eq!(s, [ns(10), ns(20), ns(30), ns(40)], "should sort in place");
    }

    #[test]
    fn median_is_robust_to_an_outlier_but_mean_is_not() {
        // One run hit a context switch. This is why harnesses report the median.
        let mut s = [ns(100), ns(101), ns(99), ns(100), ns(10_000)];
        let sum = summarize(&mut s).unwrap();
        assert_eq!(sum.median, ns(100));
        assert!(sum.mean > ns(2_000));
    }

    #[test]
    fn constant_samples_have_zero_stddev() {
        let mut s = [ns(5); 8];
        assert_eq!(summarize(&mut s).unwrap().stddev_ns, 0.0);
    }

    #[test]
    fn speedup_ratio() {
        assert!((speedup(ns(1000), ns(250)) - 4.0).abs() < 1e-12);
        assert!((speedup(ns(100), ns(200)) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn differs_uses_noise() {
        let quiet_a = summarize(&mut [ns(100), ns(101), ns(99)]).unwrap();
        let quiet_b = summarize(&mut [ns(150), ns(151), ns(149)]).unwrap();
        assert!(differs(&quiet_a, &quiet_b));
        let noisy = summarize(&mut [ns(50), ns(150), ns(250)]).unwrap();
        assert!(!differs(&quiet_b, &noisy));
    }

    #[test]
    fn amdahl_examples() {
        // Make 50% of the program 2x faster: 1 / (0.5 + 0.25) = 1.333..
        assert!((amdahl_speedup(0.5, 2.0) - 4.0 / 3.0).abs() < 1e-12);
        // Make 10% of the program 100x faster: barely 11% overall.
        assert!((amdahl_speedup(0.1, 100.0) - 1.0 / 0.901).abs() < 1e-12);
        // Speeding up nothing changes nothing.
        assert_eq!(amdahl_speedup(0.0, 1000.0), 1.0);
    }

    #[test]
    fn amdahl_ceiling_examples() {
        assert!((amdahl_ceiling(0.9) - 10.0).abs() < 1e-9);
        assert!((amdahl_ceiling(0.5) - 2.0).abs() < 1e-12);
        assert_eq!(amdahl_ceiling(1.0), f64::INFINITY);
    }

    /// Not a real benchmark: demonstrates why black_box matters. Run with
    /// `cargo test --release -p m13-solutions ex01 -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn bench_black_box_demo() {
        let data: Vec<u64> = (0..100_000).collect();
        let mut with = measure(10, 50, || black_box(&data).iter().sum::<u64>());
        let mut without = measure(10, 50, || (0..100_000u64).sum::<u64>());
        let a = summarize(&mut with).unwrap();
        let b = summarize(&mut without).unwrap();
        println!("sum over black_boxed Vec: median {:?}", a.median);
        println!("sum of a constant range: median {:?} (likely folded to a constant)", b.median);
    }
}
