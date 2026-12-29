//! # ex11 — a spinlock with Acquire/Release and a guard type
//!
//! **Difficulty:** ★★★
//!
//! **Concepts:** `UnsafeCell` (the only legal way to mutate through `&`), `unsafe impl Sync`,
//! Acquire on lock / Release on unlock (the happens-before edge that makes the protected
//! data visible), RAII guards with `Deref`/`DerefMut`/`Drop`, test-and-test-and-set,
//! `std::hint::spin_loop`. (*Rust Atomics and Locks*, ch. 4.)
//!
//! **Hints (read one at a time, only when stuck):**
//! 1. Lock: `while self.locked.swap(true, Acquire) { while self.locked.load(Relaxed) { std::hint::spin_loop() } }` (test-and-test-and-set).
//! 2. Unlock happens in the guard's `Drop`: `store(false, Release)`. Release/Acquire is what makes the protected data visible to the next owner.
//! 3. `unsafe impl<T: Send> Sync for SpinLock<T> {}`: the lock only ever gives one thread access at a time, like `Mutex`.
//!
//! **Run:** `cargo test -p m09-exercises ex11`

use std::cell::UnsafeCell;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, Ordering};

pub struct SpinLock<T> {
    locked: AtomicBool,
    value: UnsafeCell<T>,
}

// SAFETY: `UnsafeCell<T>` is !Sync, which makes SpinLock<T> !Sync automatically. We opt
// back in because the lock guarantees that at most one thread at a time can access `value`
// (that is exactly "moving T between threads", so `T: Send` is the right bound, the same as
// for std's Mutex). `Send` is still derived automatically (UnsafeCell<T>: Send if T: Send).
unsafe impl<T: Send> Sync for SpinLock<T> {}

impl<T> SpinLock<T> {
    pub const fn new(value: T) -> Self {
        todo!()
    }

    /// Spins until the lock is acquired.
    pub fn lock(&self) -> SpinGuard<'_, T> {
        todo!()
    }

    /// Acquires the lock only if it is free right now.
    pub fn try_lock(&self) -> Option<SpinGuard<'_, T>> {
        todo!()
    }

    /// `&mut self` proves no guard exists, so no locking is needed.
    pub fn get_mut(&mut self) -> &mut T {
        todo!()
    }

    pub fn into_inner(self) -> T {
        todo!()
    }
}

/// Proof that the lock is held. Its lifetime ties it to the lock.
pub struct SpinGuard<'a, T> {
    lock: &'a SpinLock<T>,
}

impl<T> Deref for SpinGuard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        todo!()
    }
}

impl<T> DerefMut for SpinGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        todo!()
    }
}

impl<T> Drop for SpinGuard<'_, T> {
    fn drop(&mut self) {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::thread;

    fn assert_sync<T: Sync>() {}

    #[test]
    fn is_sync_for_send_types() {
        assert_sync::<SpinLock<Vec<i32>>>();
        assert_sync::<SpinLock<Cell<i32>>>(); // like Mutex<Cell<_>>
    }

    #[test]
    fn basic_lock_unlock() {
        let l = SpinLock::new(5);
        {
            let mut g = l.lock();
            *g += 1;
        }
        assert_eq!(*l.lock(), 6);
    }

    #[test]
    fn try_lock_fails_while_held() {
        let l = SpinLock::new(());
        let g = l.lock();
        assert!(l.try_lock().is_none());
        drop(g);
        assert!(l.try_lock().is_some());
    }

    #[test]
    fn guard_drop_unlocks_even_after_temporary_use() {
        let l = SpinLock::new(vec![1]);
        l.lock().push(2); // temporary guard dropped at `;`
        l.lock().push(3);
        assert_eq!(l.into_inner(), vec![1, 2, 3]);
    }

    #[test]
    fn get_mut_without_locking() {
        let mut l = SpinLock::new(String::from("a"));
        l.get_mut().push('b');
        assert_eq!(*l.lock(), "ab");
    }

    #[test]
    fn no_lost_updates_under_contention() {
        let l = SpinLock::new(0u64);
        thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    for _ in 0..20_000 {
                        *l.lock() += 1;
                    }
                });
            }
        });
        assert_eq!(l.into_inner(), 160_000);
    }

    #[test]
    fn protects_non_atomic_compound_data() {
        // Invariant: both halves always equal. Readers must never see them differ.
        let l = SpinLock::new((0u64, 0u64));
        thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    for _ in 0..10_000 {
                        let mut g = l.lock();
                        g.0 += 1;
                        g.1 += 1;
                    }
                });
            }
            for _ in 0..4 {
                s.spawn(|| {
                    for _ in 0..10_000 {
                        let g = l.lock();
                        assert_eq!(g.0, g.1);
                    }
                });
            }
        });
        assert_eq!(l.into_inner(), (40_000, 40_000));
    }
}
