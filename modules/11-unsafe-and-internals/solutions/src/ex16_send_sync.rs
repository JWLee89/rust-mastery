//! # ex16: Implementing `Send` and `Sync` by hand ★★★★
//!
//! **Goal:** write two `unsafe impl Send/Sync` that are actually sound, and be able to
//! argue *why*. `Send`/`Sync` are promises the compiler cannot check; getting them wrong
//! is UB that no test will reliably catch.
//!
//! Part A: `par_chunks_mut`: process disjoint chunks of a slice on several threads by
//! smuggling a raw pointer across threads (what rayon does internally).
//!
//! Part B: `ThreadBound<T>`: a wrapper that is `Send + Sync` for **any** `T` (even
//! `Rc`!) because it only gives access to `T` on the thread that created it (like the
//! `fragile` crate).
//!
//! **Concepts:** auto traits, why raw pointers are `!Send`, `unsafe impl Send` for a
//! newtype, edition 2021+ *disjoint closure captures* (a closure using `p.0` captures
//! only the field `p.0`, the bare raw pointer, which is `!Send`!), `ThreadId`
//! (never reused), leaking instead of dropping on the wrong thread.
//!
//! **Hints (progressive):**
//! 1. `struct SendPtr<T>(*mut T); unsafe impl<T: Send> Send for SendPtr<T> {}`. It also
//!    needs to be `Copy` (implement `Clone`/`Copy` by hand: derive would add `T: Copy`).
//! 2. Inside the spawned closure, call a method (`p.get()`) instead of writing `p.0`, so
//!    the closure captures the whole `SendPtr` and not just its `!Send` field.
//! 3. `ThreadBound`: store `owner: ThreadId` and `value: ManuallyDrop<T>`. Every accessor
//!    compares `thread::current().id()` with `owner`.
//! 4. `Drop` on a foreign thread must not run `T::drop` (dropping an `Rc` clone off-thread
//!    races with the owner thread). Leaking is safe, so leak.
//!
//! Run: `cargo test -p m11-exercises ex16`

use std::mem::ManuallyDrop;
use std::thread::{self, ThreadId};

// ---------------------------------------------------------------- Part A

/// A raw pointer we promise to use only for disjoint, properly synchronized access.
struct SendPtr<T>(*mut T);

// Manual Clone/Copy: `#[derive]` would require `T: Copy`, but copying a pointer never
// copies the pointee.
impl<T> Clone for SendPtr<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for SendPtr<T> {}

// SAFETY: sending the pointer to another thread is like sending `&mut [T]` pieces to it,
// which requires `T: Send`. Callers (below) guarantee each thread touches a disjoint range
// and that all threads finish before the borrow ends (thread::scope joins them).
unsafe impl<T: Send> Send for SendPtr<T> {}

impl<T> SendPtr<T> {
    /// Taking `self` by value makes closures capture the whole (Send) wrapper.
    fn get(self) -> *mut T {
        self.0
    }
}

/// Call `f(chunk_index, chunk)` for each `chunk_size`-sized chunk of `data`, one scoped
/// thread per chunk. The last chunk may be shorter. Panics if `chunk_size == 0`.
pub fn par_chunks_mut<T, F>(data: &mut [T], chunk_size: usize, f: F)
where
    T: Send,
    F: Fn(usize, &mut [T]) + Sync,
{
    assert!(chunk_size > 0, "chunk_size must be nonzero");
    let len = data.len();
    let base = SendPtr(data.as_mut_ptr());
    let f = &f; // share the closure (F: Sync makes &F: Send)
    thread::scope(|s| {
        for (idx, start) in (0..len).step_by(chunk_size).enumerate() {
            let n = chunk_size.min(len - start);
            s.spawn(move || {
                // `base.get()`, NOT `base.0`: with disjoint captures, `base.0` would make
                // the closure capture a bare `*mut T`, which is !Send: E0277.
                let p = base.get();
                // SAFETY: chunks `[start, start + n)` are in bounds and pairwise disjoint,
                // so each thread gets a unique `&mut [T]`. `thread::scope` joins every
                // thread before returning, so no chunk outlives the `&mut [T]` borrow.
                let chunk = unsafe { std::slice::from_raw_parts_mut(p.add(start), n) };
                f(idx, chunk);
            });
        }
    });
    // Alternative approaches: this exact function is safe to write without any unsafe:
    //   thread::scope(|s| for (i, c) in data.chunks_mut(chunk_size).enumerate() {
    //       s.spawn(move || f(i, c)); });
    // `chunks_mut` already proves disjointness. Prefer it. The raw-pointer version is what
    // you need when the split pattern isn't expressible with std's splitting methods
    // (strided access, tiles of a 2-D matrix, ...).
}

// ---------------------------------------------------------------- Part B

/// Holds a `T` that may only be touched on the thread that created the wrapper.
pub struct ThreadBound<T> {
    owner: ThreadId,
    value: ManuallyDrop<T>,
}

// SAFETY: the only ways to reach the `T` (get, get_mut, into_inner, Drop) check that the
// current thread is `owner`. ThreadIds are unique for the life of the process and never
// reused, so no two threads can both pass the check. Therefore the T is only ever used on
// one thread, which is exactly what a `!Send`/`!Sync` T needs.
unsafe impl<T> Send for ThreadBound<T> {}
// SAFETY: same argument: shared access from other threads gets `None`.
unsafe impl<T> Sync for ThreadBound<T> {}

impl<T> ThreadBound<T> {
    pub fn new(value: T) -> Self {
        ThreadBound {
            owner: thread::current().id(),
            value: ManuallyDrop::new(value),
        }
    }

    pub fn is_owner(&self) -> bool {
        thread::current().id() == self.owner
    }

    pub fn get(&self) -> Option<&T> {
        self.is_owner().then_some(&*self.value)
    }

    pub fn get_mut(&mut self) -> Option<&mut T> {
        if self.is_owner() {
            Some(&mut self.value)
        } else {
            None
        }
    }

    /// Unwrap on the owner thread; hand the wrapper back elsewhere.
    pub fn into_inner(self) -> Result<T, Self> {
        if !self.is_owner() {
            return Err(self);
        }
        let mut this = ManuallyDrop::new(self); // skip our Drop
        // SAFETY: `value` is initialized and, since `this` is ManuallyDrop, never touched again.
        Ok(unsafe { ManuallyDrop::take(&mut this.value) })
    }
}

impl<T> Drop for ThreadBound<T> {
    fn drop(&mut self) {
        if self.is_owner() {
            // SAFETY: drop runs once; nothing uses `value` afterwards.
            unsafe { ManuallyDrop::drop(&mut self.value) };
        }
        // Foreign thread: leak. Running T::drop here could race with the owner thread (an
        // Rc clone decrementing a non-atomic count). `fragile::Fragile` panics instead;
        // panicking in Drop risks aborts during unwinding, so leaking is the gentler choice.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn par_chunks_processes_every_element_once() {
        let mut v: Vec<u64> = (0..103).collect();
        par_chunks_mut(&mut v, 10, |_, chunk| {
            for x in chunk {
                *x *= 2;
            }
        });
        assert_eq!(v, (0..103).map(|x| x * 2).collect::<Vec<_>>());
    }

    #[test]
    fn par_chunks_passes_indices_and_short_last_chunk() {
        let mut v = vec![0usize; 7];
        par_chunks_mut(&mut v, 3, |i, chunk| chunk.fill(i * 100 + chunk.len()));
        assert_eq!(v, [3, 3, 3, 103, 103, 103, 201]);
    }

    #[test]
    fn par_chunks_empty_and_big_chunk() {
        let mut e: Vec<i32> = vec![];
        par_chunks_mut(&mut e, 4, |_, _| panic!("no chunks for an empty slice"));
        let mut v = vec![1, 2, 3];
        par_chunks_mut(&mut v, 100, |i, c| {
            assert_eq!(i, 0);
            c.reverse();
        });
        assert_eq!(v, [3, 2, 1]);
    }

    #[test]
    #[should_panic(expected = "nonzero")]
    fn par_chunks_zero_size_panics() {
        par_chunks_mut(&mut [1], 0, |_, _| {});
    }

    #[test]
    fn thread_bound_is_send_sync_even_for_rc() {
        assert_send_sync::<ThreadBound<Rc<u8>>>();
        assert_send_sync::<ThreadBound<std::cell::Cell<u8>>>();
    }

    #[test]
    fn owner_thread_has_access() {
        let mut tb = ThreadBound::new(Rc::new(5));
        assert!(tb.is_owner());
        assert_eq!(**tb.get().unwrap(), 5);
        *tb.get_mut().unwrap() = Rc::new(6);
        assert_eq!(*tb.into_inner().ok().unwrap(), 6);
    }

    #[test]
    fn other_threads_get_none_through_shared_ref() {
        let tb = ThreadBound::new(Rc::new(String::from("local")));
        thread::scope(|s| {
            s.spawn(|| {
                assert!(!tb.is_owner());
                assert!(tb.get().is_none());
            });
        });
        assert_eq!(tb.get().unwrap().as_str(), "local");
    }

    #[test]
    fn moved_to_other_thread_and_back() {
        let tb = ThreadBound::new(vec![1, 2, 3]);
        let tb = thread::spawn(move || {
            let mut tb = tb;
            assert!(tb.get_mut().is_none());
            match tb.into_inner() {
                Ok(_) => panic!("must not unwrap on a foreign thread"),
                Err(tb) => tb, // send it back
            }
        })
        .join()
        .unwrap();
        assert_eq!(tb.into_inner().ok().unwrap(), [1, 2, 3]);
    }

    #[test]
    #[cfg_attr(miri, ignore)] // intentionally leaks, which Miri reports as an error
    fn dropping_on_foreign_thread_leaks_instead_of_racing() {
        let rc = Rc::new(());
        let tb = ThreadBound::new(Rc::clone(&rc));
        thread::spawn(move || drop(tb)).join().unwrap();
        assert_eq!(Rc::strong_count(&rc), 2, "the clone was leaked, not dropped");
    }

    #[test]
    fn dropping_on_owner_thread_drops() {
        let rc = Rc::new(());
        let tb = ThreadBound::new(Rc::clone(&rc));
        drop(tb);
        assert_eq!(Rc::strong_count(&rc), 1);
    }
}
