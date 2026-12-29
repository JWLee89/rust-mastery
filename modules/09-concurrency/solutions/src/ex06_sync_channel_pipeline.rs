//! # ex06 — bounded channels: pipelines and backpressure (solution)
//!
//! **Difficulty:** ★★
//!
//! **Concepts:** `mpsc::sync_channel(cap)`, blocking `send` when the buffer is full,
//! rendezvous channels (`cap == 0`), `try_send` and `TrySendError::{Full, Disconnected}`,
//! multi-stage pipelines where shutdown cascades by dropping senders.
//!
//! **Run:** `cargo test -p m09-solutions ex06`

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
    let (tx1, rx1) = mpsc::sync_channel::<i64>(capacity);
    let (tx2, rx2) = mpsc::sync_channel::<i64>(capacity);
    thread::scope(|s| {
        // `move` so each stage OWNS its endpoints: when a stage's closure returns, its
        // Sender is dropped, which ends the next stage's `for` loop. Shutdown cascades
        // down the pipeline with zero extra signalling.
        s.spawn(move || {
            for x in inputs {
                tx1.send(x).expect("squarer alive");
            }
        });
        s.spawn(move || {
            for x in rx1 {
                tx2.send(x * x).expect("summer alive");
            }
        });
        rx2.iter().sum()
    })
}

/// Demonstrates backpressure. Creates `sync_channel(capacity)`, spawns a producer that tries
/// to send 1000 items and bumps an `AtomicUsize` after each `send` RETURNS, while nobody
/// receives. After sleeping `wait`, reads the counter (that value is returned), then drains
/// the channel so the producer can finish.
///
/// Expected: exactly `capacity` (the producer is blocked on send number `capacity + 1`).
pub fn sends_before_blocking(capacity: usize, wait: Duration) -> usize {
    let (tx, rx) = mpsc::sync_channel::<usize>(capacity);
    let sent = AtomicUsize::new(0);
    thread::scope(|s| {
        s.spawn(|| {
            for i in 0..1000 {
                tx.send(i).unwrap();
                // Relaxed is enough: we only need the counter's own value, not to
                // synchronize any other memory through it.
                sent.fetch_add(1, Ordering::Relaxed);
            }
        });
        thread::sleep(wait);
        let observed = sent.load(Ordering::Relaxed);
        // Unblock the producer: receive everything. The loop ends when the producer's
        // closure returns... but the closure only BORROWS `tx` (no `move`), so the
        // Sender is not dropped then. Count instead of waiting for disconnection.
        for _ in 0..1000 {
            rx.recv().unwrap();
        }
        observed
    })
}

/// With a `sync_channel(capacity)` whose receiver is alive but never reads, `try_send`
/// every item in order. Returns `(accepted, rejected)`: items that fit and items that came
/// back in `TrySendError::Full(item)`.
pub fn try_send_all(capacity: usize, items: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
    let (tx, _rx) = mpsc::sync_channel(capacity); // `_rx` (not `_`) keeps the receiver alive!
    let mut accepted = Vec::new();
    let mut rejected = Vec::new();
    for item in items {
        match tx.try_send(item) {
            Ok(()) => accepted.push(item),
            // Both error variants hand the value back: nothing is lost.
            Err(TrySendError::Full(item)) => rejected.push(item),
            Err(TrySendError::Disconnected(_)) => unreachable!("receiver is alive"),
        }
    }
    (accepted, rejected)
}

// Alternative approaches:
// - An unbounded `mpsc::channel` never blocks the sender: if the consumer is slower, memory
//   grows without limit. Bounded channels turn "out of memory later" into "slow down now".
// - crossbeam-channel / flume offer select!, MPMC, and similar bounded semantics.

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
