//! # ex18: `UnsafeCell`, `Cell` from scratch, and globals without `static mut` ★★★
//!
//! **Goal:** `UnsafeCell<T>` is the *only* legal way to mutate through a shared
//! reference. Build `MyCell<T>` on it, then build a thread-safe, lazily initialized
//! global (`MyOnceLock<T>`), the replacement for `static mut` patterns that edition
//! 2024 rejects (`static_mut_refs` is deny-by-default).
//!
//! ```text
//!   &MyCell<T> --> UnsafeCell<T> --.get()--> *mut T   (writing is OK: the compiler
//!                                                     won't assume &T means "frozen")
//!   MyOnceLock<T>: state: AtomicU8   UNINIT --CAS--> RUNNING --store(Release)--> READY
//!                  value: UnsafeCell<MaybeUninit<T>>
//! ```
//!
//! **Concepts:** `UnsafeCell::get`, why `Cell` never hands out `&T` (so no reference can
//! observe a write), `!Sync` from `UnsafeCell`, `unsafe impl Sync` with the right bounds
//! (`T: Send + Sync`), Acquire/Release publication, recovering from a panicking
//! initializer, `static` + atomics instead of `static mut`.
//!
//! **Hints (progressive):**
//! 1. `MyCell::set(&self, v)` = `self.replace(v);`. `replace` = `mem::replace(&mut
//!    *self.value.get(), v)`. That's sound because `MyCell` is `!Sync` (one thread) and
//!    no method ever returns a reference *into* the cell, so no `&T` can be alive while
//!    we write.
//! 2. `MyCell::get` needs `T: Copy`: copy the value out, never lend it.
//! 3. `MyOnceLock::get_or_init`: fast path `state.load(Acquire) == READY`. Otherwise
//!    `compare_exchange(UNINIT, RUNNING, Acquire, Acquire)`: the winner runs `f`, writes
//!    the value, then `store(READY, Release)`. Losers spin (`std::hint::spin_loop`) until READY.
//! 4. If `f` panics, a guard must reset the state to UNINIT or everyone else spins forever.
//! 5. Why `T: Send + Sync` for `Sync`? Other threads get `&T` (needs `Sync`), and the
//!    thread that runs `f` may not be the one that drops the lock (needs `Send`).
//!
//! Run: `cargo test -p m11-exercises ex18`

use std::cell::UnsafeCell;
use std::mem::{self, MaybeUninit};
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

// ---------------------------------------------------------------- MyCell

pub struct MyCell<T> {
    value: UnsafeCell<T>,
}

// No `unsafe impl Sync`: UnsafeCell<T> is !Sync, so MyCell<T> is !Sync automatically.
// Send is inherited (UnsafeCell<T>: Send iff T: Send), which is right: moving the cell
// moves the value.

impl<T> MyCell<T> {
    pub const fn new(value: T) -> Self {
        MyCell {
            value: UnsafeCell::new(value),
        }
    }

    pub fn replace(&self, value: T) -> T {
        // SAFETY: MyCell is !Sync, so only this thread can reach it. No method returns a
        // reference into the cell, so no `&T`/`&mut T` to the contents is alive while we
        // hold this temporary `&mut T` (it ends at the semicolon). Note `T::drop` can't
        // run in here: the old value is moved out, not dropped.
        unsafe { mem::replace(&mut *self.value.get(), value) }
    }

    pub fn set(&self, value: T) {
        // The old value is dropped *after* `replace` returns, i.e. after our &mut is gone.
        // That matters: the old value's Drop could call back into this very cell.
        drop(self.replace(value));
    }

    pub fn into_inner(self) -> T {
        self.value.into_inner()
    }

    /// `&mut self` proves uniqueness, so handing out `&mut T` is fine, no unsafe needed.
    pub fn get_mut(&mut self) -> &mut T {
        self.value.get_mut()
    }
}

impl<T: Copy> MyCell<T> {
    pub fn get(&self) -> T {
        // SAFETY: single-threaded (!Sync) and no outstanding &mut exists (see replace).
        unsafe { *self.value.get() }
    }
}

impl<T: Default> MyCell<T> {
    pub fn take(&self) -> T {
        self.replace(T::default())
    }
}

// ---------------------------------------------------------------- globals

/// A global counter. In edition 2024, `static mut HITS: u64` + `HITS += 1` needs
/// `unsafe` and is a data race if two threads do it; taking `&HITS` is a hard error
/// (`static_mut_refs`). An atomic is the zero-unsafe replacement.
static HITS: AtomicU64 = AtomicU64::new(0);

/// Increment and return the new count. Relaxed: we only need atomicity, not ordering
/// with respect to other memory.
pub fn hit() -> u64 {
    HITS.fetch_add(1, Ordering::Relaxed) + 1
}

// ---------------------------------------------------------------- MyOnceLock

const UNINIT: u8 = 0;
const RUNNING: u8 = 1;
const READY: u8 = 2;

pub struct MyOnceLock<T> {
    state: AtomicU8,
    value: UnsafeCell<MaybeUninit<T>>,
}

// SAFETY: the value is written exactly once, by the thread that wins the CAS, before the
// Release store of READY. Readers only create `&T` after an Acquire load sees READY, so
// the write happens-before every read. Shared `&T` across threads needs `T: Sync`; the
// value may be created on one thread and dropped on another, which needs `T: Send`.
unsafe impl<T: Send + Sync> Sync for MyOnceLock<T> {}
// Send is automatic (AtomicU8: Send, UnsafeCell<MaybeUninit<T>>: Send iff T: Send).

impl<T> MyOnceLock<T> {
    /// `const` so it can initialize a `static`.
    pub const fn new() -> Self {
        MyOnceLock {
            state: AtomicU8::new(UNINIT),
            value: UnsafeCell::new(MaybeUninit::uninit()),
        }
    }

    pub fn get(&self) -> Option<&T> {
        if self.state.load(Ordering::Acquire) == READY {
            // SAFETY: READY (seen with Acquire) means the value was fully written and
            // will never be written again while `self` is shared.
            Some(unsafe { (*self.value.get()).assume_init_ref() })
        } else {
            None
        }
    }

    pub fn get_or_init(&self, f: impl FnOnce() -> T) -> &T {
        if let Some(v) = self.get() {
            return v; // fast path: one Acquire load
        }
        let mut f = Some(f);
        loop {
            match self
                .state
                .compare_exchange(UNINIT, RUNNING, Ordering::Acquire, Ordering::Acquire)
            {
                Ok(_) => {
                    // We won: we're the only writer. Reset to UNINIT if `f` panics.
                    struct ResetOnPanic<'a>(&'a AtomicU8);
                    impl Drop for ResetOnPanic<'_> {
                        fn drop(&mut self) {
                            self.0.store(UNINIT, Ordering::Release);
                        }
                    }
                    let guard = ResetOnPanic(&self.state);
                    let value = (f.take().expect("only the winner calls f"))();
                    // SAFETY: state == RUNNING and only the CAS winner reaches here, so no
                    // other thread reads or writes `value` until we publish READY.
                    unsafe { (*self.value.get()).write(value) };
                    mem::forget(guard);
                    self.state.store(READY, Ordering::Release);
                    break;
                }
                Err(READY) => break,
                Err(_) => std::hint::spin_loop(), // RUNNING elsewhere (or just reset): retry
            }
        }
        self.get().expect("READY after the loop")
    }

    pub fn into_inner(mut self) -> Option<T> {
        if *self.state.get_mut() != READY {
            return None;
        }
        *self.state.get_mut() = UNINIT; // so our Drop won't drop the value again
        // SAFETY: READY means initialized; we own `self`, and the state reset prevents a
        // second drop.
        Some(unsafe { self.value.get_mut().assume_init_read() })
    }
}

impl<T> Default for MyOnceLock<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for MyOnceLock<T> {
    fn drop(&mut self) {
        if *self.state.get_mut() == READY {
            // SAFETY: initialized, and we have exclusive access.
            unsafe { self.value.get_mut().assume_init_drop() };
        }
    }
}

// Alternative approaches: in real code use `std::sync::OnceLock` / `LazyLock` (they park
// threads instead of spinning). For a global *mutable* value: `static X: Mutex<T> =
// Mutex::new(..)` (const since 1.63) or atomics. Nightly has `SyncUnsafeCell` for the rare
// case where you need a raw, unsynchronized global and will justify every access yourself.

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn cell_get_set_replace_take() {
        let c = MyCell::new(5);
        let r1 = &c;
        let r2 = &c; // many shared refs, all can mutate
        r1.set(6);
        assert_eq!(r2.get(), 6);
        assert_eq!(r2.replace(7), 6);
        assert_eq!(c.take(), 7);
        assert_eq!(c.get(), 0);
        assert_eq!(c.into_inner(), 0);
    }

    #[test]
    fn cell_with_non_copy() {
        let mut c = MyCell::new(String::from("a"));
        c.get_mut().push('b');
        let old = c.replace(String::from("z"));
        assert_eq!(old, "ab");
        c.set(String::from("y"));
        assert_eq!(c.take(), "y");
        assert_eq!(c.into_inner(), "");
    }

    #[test]
    fn cell_in_shared_struct() {
        struct Counter {
            n: MyCell<u32>,
        }
        let ctr = Counter { n: MyCell::new(0) };
        let bump = |c: &Counter| c.n.set(c.n.get() + 1);
        bump(&ctr);
        bump(&ctr);
        assert_eq!(ctr.n.get(), 2);
    }

    #[test]
    fn global_counter_from_many_threads() {
        let before = hit();
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    for _ in 0..1000 {
                        hit();
                    }
                });
            }
        });
        assert!(hit() >= before + 4001);
    }

    #[test]
    fn once_lock_initializes_once() {
        let lock = MyOnceLock::new();
        assert!(lock.get().is_none());
        assert_eq!(*lock.get_or_init(|| 42), 42);
        assert_eq!(*lock.get_or_init(|| unreachable!()), 42);
        assert_eq!(lock.get(), Some(&42));
        assert_eq!(lock.into_inner(), Some(42));
        assert_eq!(MyOnceLock::<u8>::new().into_inner(), None);
    }

    static CONFIG: MyOnceLock<String> = MyOnceLock::new();

    #[test]
    fn once_lock_as_static_raced_by_threads() {
        let calls = AtomicUsize::new(0);
        let results: Vec<&'static str> = std::thread::scope(|s| {
            let hs: Vec<_> = (0..8)
                .map(|i| {
                    let calls = &calls;
                    s.spawn(move || {
                        CONFIG
                            .get_or_init(|| {
                                calls.fetch_add(1, Ordering::Relaxed);
                                format!("from thread {i}")
                            })
                            .as_str()
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert_eq!(calls.load(Ordering::Relaxed), 1, "initializer ran exactly once");
        assert!(results.windows(2).all(|w| w[0] == w[1]), "everyone saw the same value");
    }

    #[test]
    fn once_lock_recovers_from_panicking_init() {
        let lock = MyOnceLock::new();
        let r = catch_unwind(AssertUnwindSafe(|| lock.get_or_init(|| panic!("init failed"))));
        assert!(r.is_err());
        assert!(lock.get().is_none());
        assert_eq!(*lock.get_or_init(|| 7), 7, "a later caller can still initialize");
    }

    #[test]
    fn once_lock_drops_value() {
        let rc = std::rc::Rc::new(());
        {
            let lock = MyOnceLock::new();
            lock.get_or_init(|| rc.clone());
            assert_eq!(std::rc::Rc::strong_count(&rc), 2);
        }
        assert_eq!(std::rc::Rc::strong_count(&rc), 1);
    }
}
