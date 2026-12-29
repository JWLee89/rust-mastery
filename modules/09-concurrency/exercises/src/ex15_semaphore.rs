//! # ex15 — a counting semaphore with RAII permits
//!
//! **Difficulty:** ★★★
//!
//! **Concepts:** counting semaphores (limit concurrency to N), `Mutex<usize>` + `Condvar`,
//! RAII permits that release on drop (even on panic), `wait_while`, `mem::forget` caveat.
//!
//! **Hints (read one at a time, only when stuck):**
//! 1. State: `Mutex<usize>` (free permits) and one `Condvar`.
//! 2. `acquire`: `wait_while(guard, |n| *n == 0)`, then decrement and return a `Permit` borrowing the semaphore.
//! 3. `impl Drop for Permit`: increment and `notify_one`. Tolerate poisoning in `Drop` (it may run during a panic).
//!
//! **Run:** `cargo test -p m09-exercises ex15`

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
        todo!()
    }

    /// Blocks until a permit is available, then takes it.
    pub fn acquire(&self) -> Permit<'_> {
        todo!()
    }

    /// Takes a permit if one is available right now.
    pub fn try_acquire(&self) -> Option<Permit<'_>> {
        todo!()
    }

    /// Currently available permits (a snapshot; may be stale immediately).
    pub fn available(&self) -> usize {
        todo!()
    }

    fn release(&self) {
        todo!()
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        todo!()
    }
}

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
