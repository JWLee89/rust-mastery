//! # ex07 — phased computation with `Barrier`
//!
//! **Difficulty:** ★★
//!
//! **Concepts:** `std::sync::Barrier`, `BarrierWaitResult::is_leader`, barriers are
//! reusable (one `wait` per phase), double buffering so readers and writers never overlap.
//!
//! **Hints (read one at a time, only when stuck):**
//! 1. One `Barrier::new(n)` shared by reference from a `thread::scope`; call `wait()` once per phase. Barriers are reusable.
//! 2. Exactly one thread per `wait()` gets `is_leader() == true`.
//! 3. For the blur, read from one buffer and write to another, with a barrier between reading and swapping.
//!
//! **Run:** `cargo test -p m09-exercises ex07`

use std::sync::{Barrier, Mutex};
use std::thread;

/// Runs `n_threads` threads through `n_phases` phases. In each phase every thread appends
/// `(phase, thread_index)` to a shared log, then waits at a barrier so no thread starts
/// phase `p + 1` before all threads finished phase `p`. Returns the log.
pub fn run_phases(n_threads: usize, n_phases: usize) -> Vec<(usize, usize)> {
    todo!()
}

/// `n_threads` threads all wait once on a `Barrier::new(n_threads)`. Returns how many of
/// them were told they are the leader (`is_leader()`).
pub fn count_leaders(n_threads: usize) -> usize {
    todo!()
}

/// 1-D "blur" iterated `steps` times with one thread per cell (toy size!). Each step,
/// cell `i` becomes the average of itself and its neighbours (edges use only existing
/// neighbours), computed from the PREVIOUS step's values.
///
/// Uses two buffers and two barrier waits per step: every thread reads `cur`, writes its
/// own slot of `next`, waits, copies `next[i]` into `cur[i]`, waits again. `steps == 0`
/// returns the input unchanged.
pub fn blur(values: Vec<f64>, steps: usize) -> Vec<f64> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_never_interleave() {
        let (n_threads, n_phases) = (6, 25);
        let log = run_phases(n_threads, n_phases);
        assert_eq!(log.len(), n_threads * n_phases);
        // Phase numbers must be non-decreasing in log order.
        assert!(log.windows(2).all(|w| w[0].0 <= w[1].0), "{log:?}");
        // Each phase contains every thread exactly once.
        for (p, chunk) in log.chunks(n_threads).enumerate() {
            let mut threads: Vec<usize> = chunk
                .iter()
                .map(|&(ph, t)| {
                    assert_eq!(ph, p);
                    t
                })
                .collect();
            threads.sort_unstable();
            assert_eq!(threads, (0..n_threads).collect::<Vec<_>>());
        }
    }

    #[test]
    fn single_thread_phases() {
        assert_eq!(run_phases(1, 3), vec![(0, 0), (1, 0), (2, 0)]);
    }

    #[test]
    fn exactly_one_leader() {
        for n in [1, 2, 7, 16] {
            assert_eq!(count_leaders(n), 1, "n = {n}");
        }
    }

    #[test]
    fn blur_matches_sequential() {
        fn seq(mut v: Vec<f64>, steps: usize) -> Vec<f64> {
            let n = v.len();
            for _ in 0..steps {
                let old = v.clone();
                for (i, slot) in v.iter_mut().enumerate() {
                    let lo = i.saturating_sub(1);
                    let hi = (i + 1).min(n - 1);
                    *slot = old[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64;
                }
            }
            v
        }
        let input = vec![0.0, 0.0, 9.0, 0.0, 0.0, 3.0, 6.0];
        let got = blur(input.clone(), 5);
        let want = seq(input, 5);
        for (g, w) in got.iter().zip(&want) {
            assert!((g - w).abs() < 1e-12, "{got:?} vs {want:?}");
        }
    }

    #[test]
    fn blur_edge_cases() {
        assert!(blur(vec![], 3).is_empty());
        assert_eq!(blur(vec![4.0], 3), vec![4.0]);
        assert_eq!(blur(vec![1.0, 3.0], 0), vec![1.0, 3.0]);
    }
}
