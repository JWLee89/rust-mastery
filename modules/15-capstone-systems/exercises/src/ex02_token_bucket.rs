//! # ex02 — Token-bucket rate limiter (with an injected clock)
//!
//! **Difficulty:** ★★
//!
//! **Goal:** implement the classic token bucket: a bucket holds up to `capacity` tokens and is
//! refilled continuously at `refill_per_sec` tokens/second. A request costing `n` tokens is
//! allowed iff the bucket has at least `n` tokens, which are then removed. Then build a keyed
//! limiter (one bucket per client id) on top.
//!
//! **Concepts:** lazy refill (compute on access instead of a background timer), fixed-point
//! arithmetic to stay exact with integers, *injecting time* so the logic is deterministic and
//! testable, monotonic clocks, `HashMap::entry`.
//!
//! **Design rule taught here:** never call `Instant::now()` inside core logic. Take `now` as a
//! parameter; the thin outer layer reads the clock. Your tests become instant and exact.
//!
//! **Hints (progressive):**
//! 1. Store tokens in *milli-tokens* (`u64`). Refill per elapsed ms = `refill_per_sec`
//!    milli-tokens, because `refill_per_sec / 1000` tokens/ms × 1000 milli/token.
//! 2. `refill(now)`: `elapsed = now.saturating_sub(last)`; add `elapsed * rate`; clamp to
//!    `capacity * 1000`; set `last = max(last, now)` (clocks can appear to go backwards).
//! 3. `time_until(n)`: missing milli-tokens divided by rate, rounded **up** (`div_ceil`).
//!
//! **Run:** `cargo test -p m15-exercises ex02`

use std::collections::HashMap;

const MILLI: u64 = 1000;

#[derive(Debug, Clone)]
pub struct TokenBucket {
    capacity: u64,
    refill_per_sec: u64,
    /// Current tokens × 1000. Integers keep the arithmetic exact and `Eq`-comparable;
    /// `f64` tokens drift and make tests flaky.
    milli_tokens: u64,
    last_ms: u64,
}

impl TokenBucket {
    /// A new bucket starts **full** (common choice: allows an initial burst).
    pub fn new(capacity: u64, refill_per_sec: u64, now_ms: u64) -> Self {
        todo!()
    }

    fn refill(&mut self, now_ms: u64) {
        todo!()
    }

    /// Whole tokens available at `now_ms`.
    pub fn available(&mut self, now_ms: u64) -> u64 {
        todo!()
    }

    /// Takes `n` tokens if available. All-or-nothing: a failed attempt consumes nothing.
    pub fn try_acquire(&mut self, n: u64, now_ms: u64) -> bool {
        todo!()
    }

    /// Milliseconds until `n` tokens will be available (0 if available now).
    /// `None` if it can never happen (`n > capacity`, or no refill and not enough tokens).
    /// This is what an HTTP server puts in a `Retry-After` header.
    pub fn time_until(&mut self, n: u64, now_ms: u64) -> Option<u64> {
        todo!()
    }
}

/// One bucket per key (client id, IP, API token...). Buckets are created lazily, full.
#[derive(Debug)]
pub struct KeyedLimiter {
    capacity: u64,
    refill_per_sec: u64,
    buckets: HashMap<String, TokenBucket>,
}

impl KeyedLimiter {
    pub fn new(capacity: u64, refill_per_sec: u64) -> Self {
        todo!()
    }

    pub fn try_acquire(&mut self, key: &str, n: u64, now_ms: u64) -> bool {
        todo!()
    }

    /// Removes buckets that have been idle long enough to be full again: they carry no state
    /// a fresh bucket would not. Without this, memory grows with the number of distinct keys.
    pub fn evict_idle(&mut self, now_ms: u64) {
        todo!()
    }

    pub fn tracked_keys(&self) -> usize {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_full_and_drains() {
        let mut b = TokenBucket::new(3, 1, 0);
        assert_eq!(b.available(0), 3);
        assert!(b.try_acquire(1, 0));
        assert!(b.try_acquire(2, 0));
        assert!(!b.try_acquire(1, 0));
        assert_eq!(b.available(0), 0);
    }

    #[test]
    fn failed_acquire_consumes_nothing() {
        let mut b = TokenBucket::new(5, 1, 0);
        assert!(b.try_acquire(3, 0));
        assert!(!b.try_acquire(3, 0));
        assert_eq!(b.available(0), 2);
    }

    #[test]
    fn refills_over_time_exactly() {
        let mut b = TokenBucket::new(10, 2, 0); // 2 tokens/s = 1 token per 500 ms
        assert!(b.try_acquire(10, 0));
        assert_eq!(b.available(499), 0);
        assert_eq!(b.available(500), 1);
        assert_eq!(b.available(2_500), 5);
    }

    #[test]
    fn refill_is_capped_at_capacity() {
        let mut b = TokenBucket::new(4, 100, 0);
        assert!(b.try_acquire(4, 0));
        assert_eq!(b.available(1_000_000), 4);
    }

    #[test]
    fn clock_going_backwards_is_harmless() {
        let mut b = TokenBucket::new(2, 1, 10_000);
        assert!(b.try_acquire(2, 10_000));
        assert_eq!(b.available(5_000), 0);
        // Time "returns"; refill continues from the latest seen time, not double-counted.
        assert_eq!(b.available(11_000), 1);
    }

    #[test]
    fn fractional_refill_accumulates() {
        let mut b = TokenBucket::new(1, 3, 0); // a token every 333.33 ms
        assert!(b.try_acquire(1, 0));
        assert!(!b.try_acquire(1, 333));
        assert!(b.try_acquire(1, 334)); // 334 * 3 = 1002 milli-tokens
    }

    #[test]
    fn time_until_rounds_up() {
        let mut b = TokenBucket::new(10, 3, 0);
        assert!(b.try_acquire(10, 0));
        assert_eq!(b.time_until(1, 0), Some(334));
        assert_eq!(b.time_until(0, 0), Some(0));
        assert_eq!(b.time_until(11, 0), None);
        assert!(b.try_acquire(1, 334));
    }

    #[test]
    fn time_until_with_zero_rate() {
        let mut b = TokenBucket::new(2, 0, 0);
        assert_eq!(b.time_until(2, 0), Some(0));
        assert!(b.try_acquire(2, 0));
        assert_eq!(b.time_until(1, 1_000_000), None);
    }

    #[test]
    fn keyed_limiter_isolates_keys() {
        let mut l = KeyedLimiter::new(2, 1);
        assert!(l.try_acquire("alice", 1, 0));
        assert!(l.try_acquire("alice", 1, 0));
        assert!(!l.try_acquire("alice", 1, 0));
        assert!(l.try_acquire("bob", 2, 0));
        assert!(l.try_acquire("alice", 1, 1_000));
        assert_eq!(l.tracked_keys(), 2);
    }

    #[test]
    fn keyed_limiter_evicts_full_buckets() {
        let mut l = KeyedLimiter::new(2, 1);
        l.try_acquire("a", 2, 0);
        l.try_acquire("b", 1, 0);
        l.evict_idle(1_000); // a has 1, b has 2 (full) -> b evicted
        assert_eq!(l.tracked_keys(), 1);
        l.evict_idle(5_000);
        assert_eq!(l.tracked_keys(), 0);
    }
}
