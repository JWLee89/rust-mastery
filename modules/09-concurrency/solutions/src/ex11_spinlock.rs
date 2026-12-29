//! # ex11 — a spinlock with Acquire/Release and a guard type (solution)
//!
//! **Difficulty:** ★★★
//!
//! **Concepts:** `UnsafeCell` (the only legal way to mutate through `&`), `unsafe impl Sync`,
//! Acquire on lock / Release on unlock (the happens-before edge that makes the protected
//! data visible), RAII guards with `Deref`/`DerefMut`/`Drop`, test-and-test-and-set,
//! `std::hint::spin_loop`. (*Rust Atomics and Locks*, ch. 4.)
//!
//! **Run:** `cargo test -p m09-solutions ex11`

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
        Self {
            locked: AtomicBool::new(false),
            value: UnsafeCell::new(value),
        }
    }

    /// Spins until the lock is acquired.
    pub fn lock(&self) -> SpinGuard<'_, T> {
        // Test-and-test-and-set: try the expensive RMW (swap needs the cache line in
        // exclusive state), and while that fails, spin on a plain LOAD, which can be served
        // from a shared cache line without ping-ponging it between cores.
        while self.locked.swap(true, Ordering::Acquire) {
            while self.locked.load(Ordering::Relaxed) {
                // Tells the CPU we're spinning (x86 `pause`, aarch64 `isb`/`yield`): saves
                // power and helps the other hyperthread.
                std::hint::spin_loop();
            }
        }
        // Acquire pairs with the Release in SpinGuard::drop: everything the previous holder
        // wrote to `value` happens-before our reads/writes below.
        SpinGuard { lock: self }
    }

    /// Acquires the lock only if it is free right now.
    pub fn try_lock(&self) -> Option<SpinGuard<'_, T>> {
        self.locked
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| SpinGuard { lock: self })
    }

    /// `&mut self` proves no guard exists, so no locking is needed.
    pub fn get_mut(&mut self) -> &mut T {
        self.value.get_mut()
    }

    pub fn into_inner(self) -> T {
        self.value.into_inner()
    }
}

/// Proof that the lock is held. Its lifetime ties it to the lock.
pub struct SpinGuard<'a, T> {
    lock: &'a SpinLock<T>,
}

// Note: SpinGuard is Send if T: Sync (it only holds `&SpinLock<T>`). Unlike std's
// MutexGuard, nothing about an atomic flag requires unlocking on the same thread.

impl<T> Deref for SpinGuard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: the existence of this guard means we hold the lock, so no other thread
        // has a reference into `value`.
        unsafe { &*self.lock.value.get() }
    }
}

impl<T> DerefMut for SpinGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: as above, and `&mut self` means this guard hands out only one `&mut T`.
        unsafe { &mut *self.lock.value.get() }
    }
}

impl<T> Drop for SpinGuard<'_, T> {
    fn drop(&mut self) {
        // Release: publishes all our writes to `value` to the next thread that acquires.
        self.lock.locked.store(false, Ordering::Release);
    }
}

// Alternative approaches:
// - Spinlocks burn CPU while waiting and suffer badly if the holder is descheduled.
//   In user space prefer `std::sync::Mutex` (it spins briefly, then sleeps via the OS).
// - Wrong orderings: with Relaxed instead of Acquire/Release the counter test below can
//   lose increments on weakly ordered CPUs (ARM), because the data writes are not ordered
//   with the flag. x86 hides this (TSO), which is why such bugs ship.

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
