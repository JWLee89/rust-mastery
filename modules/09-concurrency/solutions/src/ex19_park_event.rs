//! # ex19 — a one-waiter event with `thread::park` and Release/Acquire (solution)
//!
//! **Difficulty:** ★★★
//!
//! **Concepts:** `thread::park` / `Thread::unpark` (the unpark "token" means an unpark that
//! happens BEFORE park is not lost), spurious wakeups (park may return for no reason, so
//! always re-check in a loop), the message-passing pattern: write data (Relaxed), then
//! store a flag with `Release`; reader loads the flag with `Acquire`, then reads the data.
//! (*Rust Atomics and Locks*, ch. 1 "Thread parking" and ch. 3 "Release and Acquire".)
//!
//! **Run:** `cargo test -p m09-solutions ex19`

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

/// A one-shot event that ONE specific thread (the creator) waits on.
#[derive(Debug)]
pub struct Event {
    set: AtomicBool,
    waiter: Thread,
}

impl Event {
    /// Creates an unset event whose waiter is the calling thread.
    pub fn new_for_current_thread() -> Self {
        Self {
            set: AtomicBool::new(false),
            waiter: thread::current(),
        }
    }

    /// Sets the event and wakes the waiter. Everything the calling thread wrote before
    /// `set()` is visible to the waiter after its `wait()` returns.
    pub fn set(&self) {
        // Release: publishes all earlier writes of this thread together with `true`.
        self.set.store(true, Ordering::Release);
        // Unpark AFTER the store: if the waiter wakes and re-checks, it must see `true`.
        // If it isn't parked yet, the token makes its next park() return immediately.
        self.waiter.unpark();
    }

    pub fn is_set(&self) -> bool {
        self.set.load(Ordering::Acquire)
    }

    /// Blocks until the event is set. Must be called from the waiter thread.
    pub fn wait(&self) {
        debug_assert_eq!(thread::current().id(), self.waiter.id(), "wrong thread");
        // Loop: park can wake spuriously, or because of a stale token from an unrelated
        // unpark. The flag, not the wakeup, is the source of truth.
        while !self.set.load(Ordering::Acquire) {
            thread::park();
        }
    }

    /// Like `wait`, but gives up after `timeout`. Returns whether the event was set.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if self.set.load(Ordering::Acquire) {
                return true;
            }
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            // park_timeout can also return early: recompute the remaining time.
            thread::park_timeout(deadline - now);
        }
    }
}

/// Message passing through plain atomics: a scoped worker stores each `values[i]` into
/// `slots[i]` with `Relaxed`, then sets an `Event`. The caller waits, then reads the slots
/// with `Relaxed` and returns them. Correct ONLY because of the Release/Acquire pair in
/// `Event`: it creates a happens-before edge from the worker's writes to our reads.
pub fn publish_via_event(values: &[u64]) -> Vec<u64> {
    let slots: Vec<AtomicU64> = values.iter().map(|_| AtomicU64::new(0)).collect();
    let event = Event::new_for_current_thread();
    thread::scope(|s| {
        s.spawn(|| {
            for (slot, &v) in slots.iter().zip(values) {
                slot.store(v, Ordering::Relaxed);
            }
            event.set();
        });
        event.wait();
        // After wait(): Acquire load saw the Release store => all slot writes visible.
        slots.iter().map(|s| s.load(Ordering::Relaxed)).collect()
    })
}

// Alternative approaches:
// - `std::sync::Barrier`, a Mutex<bool> + Condvar, or an mpsc channel give the same
//   guarantee with less subtlety; park/unpark is the primitive those are built from
//   (std's Mutex/Condvar use futexes / os_unfair_lock directly, but the idea is the same).
// - Supporting MANY waiters needs a waiter list (Mutex<Vec<Thread>>) or a futex-like
//   primitive: that's a Condvar.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_returns_after_set_from_other_thread() {
        let ev = Event::new_for_current_thread();
        thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(Duration::from_millis(20));
                ev.set();
            });
            assert!(ev.wait_timeout(Duration::from_secs(5)));
        });
        assert!(ev.is_set());
    }

    #[test]
    fn set_before_wait_is_not_lost() {
        let ev = Event::new_for_current_thread();
        thread::scope(|s| {
            s.spawn(|| ev.set()).join().unwrap();
        });
        // The flag (and the unpark token) are already there: returns immediately.
        ev.wait();
        assert!(ev.is_set());
    }

    #[test]
    fn spurious_unpark_does_not_end_wait() {
        let ev = Event::new_for_current_thread();
        // Leave a stale token: the first park() inside wait_timeout returns at once.
        thread::current().unpark();
        let start = Instant::now();
        assert!(!ev.wait_timeout(Duration::from_millis(50)));
        assert!(
            start.elapsed() >= Duration::from_millis(50),
            "returned early"
        );
    }

    #[test]
    fn timeout_when_never_set() {
        let ev = Event::new_for_current_thread();
        assert!(!ev.wait_timeout(Duration::from_millis(10)));
        assert!(!ev.is_set());
    }

    #[test]
    fn plain_wait_blocks_until_set() {
        let ev = Event::new_for_current_thread();
        let start = Instant::now();
        thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(Duration::from_millis(30));
                ev.set();
            });
            ev.wait();
        });
        assert!(start.elapsed() >= Duration::from_millis(30));
    }

    #[test]
    fn publish_small_and_large() {
        assert_eq!(publish_via_event(&[]), Vec::<u64>::new());
        assert_eq!(publish_via_event(&[1, 2, 3]), vec![1, 2, 3]);
        let big: Vec<u64> = (1..=10_000).collect();
        for _ in 0..20 {
            assert_eq!(publish_via_event(&big), big);
        }
    }

    #[test]
    fn event_is_sync() {
        fn assert_sync<T: Sync + Send>() {}
        assert_sync::<Event>();
    }
}
