//! # ex06 — bounded channels: pipelines and backpressure
//!
//! **Difficulty:** ★★
//!
//! **Concepts:** `mpsc::sync_channel(cap)`, blocking `send` when the buffer is full,
//! rendezvous channels (`cap == 0`), `try_send` and `TrySendError::{Full, Disconnected}`,
//! multi-stage pipelines where shutdown cascades by dropping senders.
//!
//! **Hints (read one at a time, only when stuck):**
//! 1. `mpsc::sync_channel(cap)` blocks `send` while `cap` messages are buffered; `cap == 0` is a rendezvous.
//! 2. Each stage owns its `Receiver` and the next stage's `Sender`; when a stage finishes it drops its `Sender`, cascading shutdown.
//! 3. `try_send` returns `Err(TrySendError::Full(item))` or `Err(TrySendError::Disconnected(item))` and gives the item back.
//!
//! **Run:** `cargo test -p m09-exercises ex06`

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, TrySendError};
use std::thread;
use std::time::Duration;

/// Three-stage pipeline connected by `sync_channel(capacity)`:
///
/// ```text
/// [producer] --i64--> [squarer] --i64--> [caller: sum]
/// ```
///
/// Stage 1 sends every input; stage 2 squares each value and forwards it; the calling
/// thread sums what arrives. Returns the sum of squares.
pub fn sum_of_squares_pipeline(inputs: Vec<i64>, capacity: usize) -> i64 {
    todo!()
}

/// Demonstrates backpressure. Creates `sync_channel(capacity)`, spawns a producer that tries
/// to send 1000 items and bumps an `AtomicUsize` after each `send` RETURNS, while nobody
/// receives. After sleeping `wait`, reads the counter (that value is returned), then drains
/// the channel so the producer can finish.
///
/// Expected: exactly `capacity` (the producer is blocked on send number `capacity + 1`).
pub fn sends_before_blocking(capacity: usize, wait: Duration) -> usize {
    todo!()
}

/// With a `sync_channel(capacity)` whose receiver is alive but never reads, `try_send`
/// every item in order. Returns `(accepted, rejected)`: items that fit and items that came
/// back in `TrySendError::Full(item)`.
pub fn try_send_all(capacity: usize, items: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipeline_sums_squares() {
        let inputs: Vec<i64> = (1..=100).collect();
        let expected: i64 = inputs.iter().map(|x| x * x).sum();
        for cap in [0, 1, 4, 64] {
            assert_eq!(sum_of_squares_pipeline(inputs.clone(), cap), expected);
        }
    }

    #[test]
    fn pipeline_empty() {
        assert_eq!(sum_of_squares_pipeline(vec![], 2), 0);
    }

    #[test]
    fn backpressure_limits_producer() {
        for cap in [0, 1, 4, 16] {
            assert_eq!(
                sends_before_blocking(cap, Duration::from_millis(100)),
                cap,
                "capacity {cap}"
            );
        }
    }

    #[test]
    fn try_send_reports_full() {
        assert_eq!(try_send_all(2, vec![1, 2, 3, 4]), (vec![1, 2], vec![3, 4]));
        assert_eq!(try_send_all(0, vec![1, 2]), (vec![], vec![1, 2]));
        assert_eq!(try_send_all(5, vec![7]), (vec![7], vec![]));
    }
}
