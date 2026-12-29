// Make it compile: an RAII guard holds `&mut` to its parent for as long as the guard lives.
//
// Run: rustc --edition 2024 --crate-type lib broken/b06_guard_borrow.rs
// Expected error: E0502 "cannot borrow `*stats` as immutable because it is also borrowed as mutable"
//
// The guard design is fine (it's how `MutexGuard`, `RefMut`, `Drain` work). Fix the *caller*: end
// the guard's life before reading, either with an inner scope or `drop(guard)`. Then answer: which
// fix still records the timing of the work, and when exactly is it recorded?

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
        Timer { stats: self, start: Instant::now() }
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
    let guard = stats.time();
    let work: u64 = (0..1000).sum();
    assert!(work > 0);
    let n = stats.count();
    drop(guard);
    n
}
