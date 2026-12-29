//! # ex15 — a counting semaphore with RAII permits (solution)
//!
//! **Difficulty:** ★★★
//!
//! **Concepts:** counting semaphores (limit concurrency to N), `Mutex<usize>` + `Condvar`,
//! RAII permits that release on drop (even on panic), `wait_while`, `mem::forget` caveat.
//!
//! **Run:** `cargo test -p m09-solutions ex15`

use std::sync::{Condvar, Mutex};

#[derive(Debug)]
pub struct Semaphore {
    permits: Mutex<usize>,
    available: Condvar,
}

/// Holding a `Permit` = holding one unit of the semaphore. Dropping it gives the unit back.
#[must_use = "dropping the permit immediately releases it"]
#[derive(Debug)]
pub struct Permit<'a> {
    sem: &'a Semaphore,
}

impl Semaphore {
    pub const fn new(permits: usize) -> Self {
        Self {
            permits: Mutex::new(permits),
            available: Condvar::new(),
        }
    }

    /// Blocks until a permit is available, then takes it.
    pub fn acquire(&self) -> Permit<'_> {
        let guard = self.permits.lock().unwrap();
        let mut n = self.available.wait_while(guard, |n| *n == 0).unwrap();
        *n -= 1;
        Permit { sem: self }
    }

    /// Takes a permit if one is available right now.
    pub fn try_acquire(&self) -> Option<Permit<'_>> {
        let mut n = self.permits.lock().unwrap();
        if *n == 0 {
            return None;
        }
        *n -= 1;
        Some(Permit { sem: self })
    }

    /// Currently available permits (a snapshot; may be stale immediately).
    pub fn available(&self) -> usize {
        *self.permits.lock().unwrap()
    }

    fn release(&self) {
        // Poison-tolerant: release runs from Drop, possibly during unwinding.
        *self
            .permits
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) += 1;
        // One unit freed => at most one waiter can proceed.
        self.available.notify_one();
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.sem.release();
    }
}

// Note: `std::mem::forget(permit)` leaks a unit forever. That's memory-safe (forget is safe),
// just a logic bug. Never let unsafe code rely on a destructor running.
//
// Alternative approaches:
// - `tokio::sync::Semaphore` for async; an `Arc<Semaphore>` + owned permit type when
//   permits must outlive the borrow (e.g. moved into spawned threads).
// - A bounded channel pre-filled with N tokens is a poor man's semaphore.

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::thread;
    use std::time::Duration;

    #[test]
    fn acquire_and_release() {
        let s = Semaphore::new(2);
        let a = s.acquire();
        let b = s.acquire();
        assert_eq!(s.available(), 0);
        assert!(s.try_acquire().is_none());
        drop(a);
        assert_eq!(s.available(), 1);
        let c = s.try_acquire();
        assert!(c.is_some());
        drop(b);
        drop(c);
        assert_eq!(s.available(), 2);
    }

    #[test]
    fn zero_permits() {
        let s = Semaphore::new(0);
        assert!(s.try_acquire().is_none());
    }

    #[test]
    fn limits_concurrency() {
        const LIMIT: usize = 3;
        let s = Semaphore::new(LIMIT);
        let inside = AtomicUsize::new(0);
        let max_seen = AtomicUsize::new(0);
        thread::scope(|sc| {
            for _ in 0..12 {
                sc.spawn(|| {
                    for _ in 0..5 {
                        let _p = s.acquire();
                        let now = inside.fetch_add(1, SeqCst) + 1;
                        max_seen.fetch_max(now, SeqCst);
                        assert!(now <= LIMIT, "{now} threads inside");
                        thread::sleep(Duration::from_millis(2));
                        inside.fetch_sub(1, SeqCst);
                    }
                });
            }
        });
        assert!(max_seen.load(SeqCst) <= LIMIT);
        assert!(
            max_seen.load(SeqCst) >= 2,
            "semaphore should allow parallelism"
        );
        assert_eq!(s.available(), LIMIT);
    }

    #[test]
    fn blocked_acquire_wakes_on_release() {
        let s = Semaphore::new(1);
        let p = s.acquire();
        let got = AtomicUsize::new(0);
        thread::scope(|sc| {
            sc.spawn(|| {
                let _p = s.acquire();
                got.store(1, SeqCst);
            });
            thread::sleep(Duration::from_millis(30));
            assert_eq!(got.load(SeqCst), 0);
            drop(p);
        });
        assert_eq!(got.load(SeqCst), 1);
    }

    #[test]
    fn permit_released_on_panic() {
        let s = Semaphore::new(1);
        let r = thread::scope(|sc| {
            sc.spawn(|| {
                let _p = s.acquire();
                panic!("worker failed");
            })
            .join()
        });
        assert!(r.is_err());
        assert_eq!(s.available(), 1, "Drop ran during unwinding");
    }
}
