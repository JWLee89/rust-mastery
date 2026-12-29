//! # ex04 — `Arc<Mutex<T>>`, guard scope, and poisoning
//!
//! **Difficulty:** ★★
//!
//! **Concepts:** `Arc::clone`, `Mutex::lock`, `MutexGuard` as RAII, keeping critical
//! sections short, `Arc::into_inner` + `Mutex::into_inner`, poisoning, `PoisonError::into_inner`,
//! `Mutex::clear_poison`.
//!
//! **Hints (read one at a time, only when stuck):**
//! 1. Clone the `Arc` BEFORE the `move` closure: `let c = Arc::clone(&counter);`.
//! 2. Keep critical sections short: lock, mutate, let the guard drop (end the block) before doing anything slow.
//! 3. A poisoned lock returns `Err(PoisonError)`; `PoisonError::into_inner` hands you the guard anyway. `Mutex::clear_poison` resets the flag.
//!
//! **Run:** `cargo test -p m09-exercises ex04`

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

/// Spawns `threads` threads with `thread::spawn` (NOT scoped: practice `Arc`). Each one
/// increments a shared counter `per_thread` times. Returns the final count.
pub fn concurrent_increment(threads: usize, per_thread: usize) -> usize {
    todo!()
}

/// Each of `threads` threads pushes its index into a shared `Vec`. Returns the indices sorted.
pub fn push_from_threads(threads: usize) -> Vec<usize> {
    todo!()
}

/// Spawns a thread that locks `m`, pushes `99`, and then panics WHILE HOLDING the guard.
/// Joins the thread (which reports the panic) and returns. Afterwards `m` is poisoned.
pub fn poison(m: &Arc<Mutex<Vec<i32>>>) {
    todo!()
}

/// Locks `m`, ignoring poisoning: returns the guard either way.
pub fn lock_recovering<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    todo!()
}

/// Recovers a possibly poisoned `m`: restores the invariant (here: "the Vec is empty")
/// and clears the poison flag so later `lock().unwrap()` calls succeed again.
pub fn reset(m: &Mutex<Vec<i32>>) {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn increments_are_not_lost() {
        assert_eq!(concurrent_increment(8, 1000), 8000);
        assert_eq!(concurrent_increment(1, 5), 5);
        assert_eq!(concurrent_increment(0, 5), 0);
    }

    #[test]
    fn every_thread_pushes_once() {
        assert_eq!(push_from_threads(16), (0..16).collect::<Vec<_>>());
        assert!(push_from_threads(0).is_empty());
    }

    #[test]
    fn poison_then_recover() {
        let m = Arc::new(Mutex::new(vec![1, 2]));
        assert!(!m.is_poisoned());
        poison(&m);
        assert!(m.is_poisoned());
        assert!(m.lock().is_err(), "plain lock reports poisoning");
        // The data written before the panic is still there.
        assert_eq!(*lock_recovering(&m), vec![1, 2, 99]);
        // Still poisoned: lock_recovering does not clear the flag.
        assert!(m.is_poisoned());
        reset(&m);
        assert!(!m.is_poisoned());
        assert!(m.lock().unwrap().is_empty());
    }

    #[test]
    fn lock_recovering_on_healthy_mutex() {
        let m = Mutex::new(5);
        *lock_recovering(&m) += 1;
        assert_eq!(*m.lock().unwrap(), 6);
    }
}
