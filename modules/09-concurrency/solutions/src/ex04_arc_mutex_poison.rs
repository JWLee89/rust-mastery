//! # ex04 — `Arc<Mutex<T>>`, guard scope, and poisoning (solution)
//!
//! **Difficulty:** ★★
//!
//! **Concepts:** `Arc::clone`, `Mutex::lock`, `MutexGuard` as RAII, keeping critical
//! sections short, `Arc::into_inner` + `Mutex::into_inner`, poisoning, `PoisonError::into_inner`,
//! `Mutex::clear_poison`.
//!
//! **Run:** `cargo test -p m09-solutions ex04`

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

/// Spawns `threads` threads with `thread::spawn` (NOT scoped: practice `Arc`). Each one
/// increments a shared counter `per_thread` times. Returns the final count.
pub fn concurrent_increment(threads: usize, per_thread: usize) -> usize {
    let counter = Arc::new(Mutex::new(0usize));
    let handles: Vec<_> = (0..threads)
        .map(|_| {
            // `Arc::clone(&x)` (rather than `x.clone()`) signals "cheap refcount bump" to
            // readers. Each thread needs its own owning handle because `spawn` needs 'static.
            let counter = Arc::clone(&counter);
            thread::spawn(move || {
                for _ in 0..per_thread {
                    // The guard is a temporary: dropped at the `;`, so the lock is held
                    // only for the increment.
                    *counter.lock().unwrap() += 1;
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    // All other clones were dropped when their threads finished, so we are the unique
    // owner: `Arc::into_inner` gives back the Mutex, `Mutex::into_inner` the value.
    // No lock needed for that: ownership proves exclusivity.
    Arc::into_inner(counter)
        .expect("all threads joined, so we hold the only Arc")
        .into_inner()
        .unwrap()
}

/// Each of `threads` threads pushes its index into a shared `Vec`. Returns the indices sorted.
pub fn push_from_threads(threads: usize) -> Vec<usize> {
    let shared = Arc::new(Mutex::new(Vec::with_capacity(threads)));
    let handles: Vec<_> = (0..threads)
        .map(|i| {
            let shared = Arc::clone(&shared);
            thread::spawn(move || shared.lock().unwrap().push(i))
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    let mut v = Arc::into_inner(shared).unwrap().into_inner().unwrap();
    v.sort_unstable();
    v
}

/// Spawns a thread that locks `m`, pushes `99`, and then panics WHILE HOLDING the guard.
/// Joins the thread (which reports the panic) and returns. Afterwards `m` is poisoned.
pub fn poison(m: &Arc<Mutex<Vec<i32>>>) {
    let m = Arc::clone(m);
    let result = thread::spawn(move || {
        let mut guard = m.lock().unwrap();
        guard.push(99);
        // Unwinding drops `guard`; MutexGuard::drop sees `thread::panicking()` and sets
        // the poison flag before unlocking.
        panic!("panic while holding the lock");
    })
    .join();
    assert!(result.is_err());
}

/// Locks `m`, ignoring poisoning: returns the guard either way.
pub fn lock_recovering<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // `PoisonError<Guard>` still contains the guard: the lock WAS acquired. Poison is
    // advisory: "someone panicked mid-update, the invariants may be broken".
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Recovers a possibly poisoned `m`: restores the invariant (here: "the Vec is empty")
/// and clears the poison flag so later `lock().unwrap()` calls succeed again.
pub fn reset(m: &Mutex<Vec<i32>>) {
    lock_recovering(m).clear();
    // Only clear the flag AFTER the data is repaired (and after the guard is dropped,
    // which happened at the `;` above).
    m.clear_poison();
}

// Alternative approaches:
// - Many codebases just `lock().unwrap()`: a panic elsewhere already means a bug, and
//   propagating it is reasonable. Recover only when you can re-establish the invariant.
// - `parking_lot::Mutex` has no poisoning at all (and its `Mutex<()>` is 1 byte).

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
