// FIXED. The `Timer` holds `&mut Stats` until it is dropped, so while it lives, nobody else may
// read `stats` (E0502). That's exactly the exclusivity that makes the guard sound. End the guard's
// life first. Both fixes record the sample; the difference is *what* gets measured and *when*:
//
// * inner scope: the timer covers only the work; the sample is pushed at the closing `}`, so
//   `count()` afterwards includes it.
// * explicit `drop(guard)` before `count()`: same effect, more visible in code review.
//
// Moving `drop(guard)` to after `count()` (the original) is impossible, and that's good: reading
// `count()` mid-measurement would have returned a stale number.

use std::time::Instant;

#[derive(Debug, Default)]
pub struct Stats {
    pub samples: Vec<u128>,
}

pub struct Timer<'a> {
    stats: &'a mut Stats,
    start: Instant,
}

impl Stats {
    pub fn time(&mut self) -> Timer<'_> {
        Timer {
            stats: self,
            start: Instant::now(),
        }
    }
    pub fn count(&self) -> usize {
        self.samples.len()
    }
}

impl Drop for Timer<'_> {
    fn drop(&mut self) {
        self.stats.samples.push(self.start.elapsed().as_nanos());
    }
}

pub fn run(stats: &mut Stats) -> usize {
    {
        let _guard = stats.time();
        let work: u64 = (0..1000).sum();
        assert!(work > 0);
    } // _guard dropped: sample recorded, &mut borrow released
    stats.count()
}

pub fn run_explicit(stats: &mut Stats) -> usize {
    let guard = stats.time();
    let work: u64 = (0..1000).sum();
    assert!(work > 0);
    drop(guard);
    stats.count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_is_recorded_before_count() {
        let mut s = Stats::default();
        assert_eq!(run(&mut s), 1);
        assert_eq!(run_explicit(&mut s), 2);
    }
}
