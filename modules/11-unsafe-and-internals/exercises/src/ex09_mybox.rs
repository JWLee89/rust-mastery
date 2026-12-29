//! # ex09: `MyBox<T>` from scratch ★★
//!
//! **Goal:** build a heap-owning smart pointer with the raw allocator: allocate,
//! move a value in, hand out references, drop the value *then* free the memory,
//! and handle zero-sized types.
//!
//! **Concepts:** `Layout::new::<T>()`, `alloc`/`dealloc`, `ptr::write`, `drop_in_place`,
//! `NonNull<T>` (covariant, non-null so `Option<MyBox<T>>` is pointer-sized),
//! `PhantomData<T>` for drop check, `Deref`/`DerefMut`, `into_raw`/`from_raw`, `leak`.
//!
//! **Hints (progressive):**
//! 1. Store `ptr: NonNull<T>` and `_owns: PhantomData<T>`. `NonNull` is covariant in `T`
//!    like `Box`; `PhantomData<T>` tells drop check "dropping me may drop a `T`".
//! 2. ZST: `Layout::new::<T>().size() == 0` means *don't* call the allocator; use
//!    `NonNull::dangling()` and never deallocate.
//! 3. `Drop`: `ptr::drop_in_place(ptr)` first (runs `T`'s destructor), then `dealloc`.
//! 4. `into_inner(self)`: `ptr::read` the value out, free the memory, and make sure
//!    `MyBox::drop` does not run (`ManuallyDrop::new(self)` or `mem::forget`).
//!
//! Run: `cargo test -p m11-exercises ex09`

use std::alloc::{self, Layout};
use std::fmt;
use std::marker::PhantomData;
use std::mem::ManuallyDrop;
use std::ops::{Deref, DerefMut};
use std::ptr::{self, NonNull};

pub struct MyBox<T> {
    ptr: NonNull<T>,
    /// We own a `T`: needed so drop check knows `MyBox<T>`'s destructor drops a `T`.
    /// (Variance and auto traits already come out right from `NonNull<T>` and the
    /// manual `Send`/`Sync` impls below.)
    _owns: PhantomData<T>,
}

// `NonNull<T>` is !Send and !Sync to make you think. We own our `T` exclusively,
// exactly like `Box<T>`, so we're Send/Sync exactly when `T` is.
// SAFETY: sending a MyBox<T> sends the unique owner of a T; that's fine iff T: Send.
unsafe impl<T: Send> Send for MyBox<T> {}
// SAFETY: `&MyBox<T>` only gives out `&T`, so sharing it is fine iff T: Sync.
unsafe impl<T: Sync> Sync for MyBox<T> {}

impl<T> MyBox<T> {
    pub fn new(value: T) -> MyBox<T> {
        todo!()
    }

    /// Move the value back out and free the heap memory.
    pub fn into_inner(self) -> T {
        todo!()
    }

    /// Give up ownership: return the raw pointer. The caller must eventually call
    /// `from_raw` or the value leaks.
    pub fn into_raw(self) -> *mut T {
        todo!()
    }

    /// # Safety
    /// `raw` must come from [`MyBox::into_raw`] (for this same `T`) and must not have
    /// been passed to `from_raw` before.
    pub unsafe fn from_raw(raw: *mut T) -> MyBox<T> {
        todo!()
    }

    /// Leak the box and return a reference that lives as long as the caller wants.
    pub fn leak<'a>(self) -> &'a mut T
    where
        T: 'a,
    {
        todo!()
    }

    /// Deallocate without dropping the pointee.
    ///
    /// # Safety
    /// `ptr` must have been produced by `MyBox::<T>::new`, and the `T` must already be
    /// moved out or dropped.
    unsafe fn free(ptr: NonNull<T>) {
        todo!()
    }
}

impl<T> Deref for MyBox<T> {
    type Target = T;
    fn deref(&self) -> &T {
        todo!()
    }
}

impl<T> DerefMut for MyBox<T> {
    fn deref_mut(&mut self) -> &mut T {
        todo!()
    }
}

impl<T> Drop for MyBox<T> {
    fn drop(&mut self) {
        // TODO: implement. (Left empty instead of todo!(): a panic inside Drop
        // while a failing test unwinds would abort the whole test binary.)
    }
}

impl<T: Clone> Clone for MyBox<T> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<T: fmt::Debug> fmt::Debug for MyBox<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f) // forward, like Box does: prints the value, not the pointer
    }
}

impl<T: PartialEq> PartialEq for MyBox<T> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::mem::size_of;

    struct Tracked<'a>(&'a Cell<usize>, u32);
    impl Drop for Tracked<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn new_deref_deref_mut() {
        let mut b = MyBox::new(41);
        *b += 1;
        assert_eq!(*b, 42);
        let s = MyBox::new(String::from("hi"));
        assert_eq!(s.len(), 2); // auto-deref to String's methods
    }

    #[test]
    fn drops_value_exactly_once() {
        let drops = Cell::new(0);
        {
            let _b = MyBox::new(Tracked(&drops, 1));
        }
        assert_eq!(drops.get(), 1);
    }

    #[test]
    fn into_inner_does_not_drop() {
        let drops = Cell::new(0);
        let b = MyBox::new(Tracked(&drops, 7));
        let t = b.into_inner();
        assert_eq!(drops.get(), 0);
        assert_eq!(t.1, 7);
        drop(t);
        assert_eq!(drops.get(), 1);
    }

    #[test]
    fn raw_roundtrip() {
        let b = MyBox::new(vec![1, 2, 3]);
        let raw = b.into_raw();
        // SAFETY: `raw` came from `into_raw` and is used once.
        let back = unsafe { MyBox::from_raw(raw) };
        assert_eq!(*back, [1, 2, 3]);
    }

    #[test]
    fn leak_gives_long_lived_ref() {
        let r: &'static mut u64 = MyBox::new(5u64).leak();
        *r += 1;
        assert_eq!(*r, 6);
        // Reclaim it so leak checkers stay quiet.
        // SAFETY: `r` points at memory from `MyBox::new` that was never freed.
        drop(unsafe { MyBox::from_raw(r as *mut u64) });
    }

    #[test]
    fn zero_sized_types() {
        let drops = Cell::new(0);
        struct Zst<'a>(&'a Cell<usize>);
        impl Drop for Zst<'_> {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }
        let b = MyBox::new(Zst(&drops));
        drop(b);
        assert_eq!(drops.get(), 1);
        let u = MyBox::new(());
        let () = u.into_inner();
    }

    #[test]
    fn niche_and_size() {
        assert_eq!(size_of::<MyBox<u64>>(), size_of::<usize>());
        assert_eq!(size_of::<Option<MyBox<u64>>>(), size_of::<usize>());
    }

    #[test]
    fn clone_debug_eq() {
        let a = MyBox::new(String::from("x"));
        let b = a.clone();
        assert_eq!(a, b);
        assert_ne!(a.as_ptr(), b.as_ptr());
        assert_eq!(format!("{a:?}"), "\"x\"");
    }

    #[test]
    fn is_send_and_sync_when_t_is() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<MyBox<String>>();
        let b = MyBox::new(10);
        let h = std::thread::spawn(move || *b * 2);
        assert_eq!(h.join().unwrap(), 20);
    }
}
