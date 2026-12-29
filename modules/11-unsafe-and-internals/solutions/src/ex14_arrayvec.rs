//! # ex14: `ArrayVec<T, N>`: a fixed-capacity vector on the stack ★★★
//!
//! **Goal:** a `Vec`-like type with no heap allocation: `N` slots of
//! `MaybeUninit<T>` inline, plus a length. Only `[0, len)` is initialized. This is
//! what `arrayvec::ArrayVec` and `heapless::Vec` do, and the building block of small-vector
//! optimizations (`smallvec`).
//!
//! ```text
//!   ArrayVec<String, 4>  (all inline: 8 + 4*24 = 104 bytes)
//!   +-----+---------+---------+---------+---------+
//!   | len | slot 0  | slot 1  | slot 2  | slot 3  |
//!   |  2  | "ab"    | "cd"    | uninit  | uninit  |
//!   +-----+---------+---------+---------+---------+
//! ```
//!
//! **Concepts:** `[MaybeUninit<T>; N]` with `[const { MaybeUninit::uninit() }; N]`,
//! `const fn new`, `MaybeUninit::write` / `assume_init_read`, slices of the initialized
//! prefix, `ptr::copy` for shifting, `Drop` of only the initialized prefix, returning the
//! rejected value on overflow (`Result<(), T>`), panic safety in `Clone`.
//!
//! **Hints (progressive):**
//! 1. `as_slice`: `slice::from_raw_parts(self.data.as_ptr().cast::<T>(), self.len)`.
//!    `MaybeUninit<T>` has the same layout as `T`.
//! 2. `try_push` gives the value back in `Err(value)` when full, so the caller keeps it.
//! 3. `insert`/`remove` are the same `ptr::copy` dance as `MyVec` (ex10), on an inline buffer.
//! 4. `truncate(n)`: set `len = n` *before* dropping the tail, so a panicking destructor
//!    can't cause a double drop later.
//! 5. `Clone`: push clones one at a time into a new `ArrayVec`. If a clone panics, the
//!    partial result is a valid `ArrayVec` whose `Drop` cleans up.
//!
//! Run: `cargo test -p m11-exercises ex14`

use std::fmt;
use std::mem::MaybeUninit;
use std::ops::{Deref, DerefMut};
use std::ptr;
use std::slice;

pub struct ArrayVec<T, const N: usize> {
    len: usize,
    data: [MaybeUninit<T>; N],
}

impl<T, const N: usize> ArrayVec<T, N> {
    /// `const fn`, so `static`/`const` ArrayVecs are possible.
    pub const fn new() -> Self {
        ArrayVec {
            len: 0,
            // A const block makes the repeat expression legal for non-Copy T.
            data: [const { MaybeUninit::uninit() }; N],
        }
    }

    pub const fn capacity(&self) -> usize {
        N
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn is_full(&self) -> bool {
        self.len == N
    }

    /// Push, or hand the value back if full.
    pub fn try_push(&mut self, value: T) -> Result<(), T> {
        if self.len == N {
            return Err(value);
        }
        self.data[self.len].write(value); // bounds-checked index, no unsafe needed
        self.len += 1;
        Ok(())
    }

    /// Push, panicking if full (like indexing out of bounds).
    pub fn push(&mut self, value: T) {
        if self.try_push(value).is_err() {
            panic!("ArrayVec capacity ({N}) exceeded");
        }
    }

    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        // SAFETY: slot `len` was the last initialized element and is now outside the
        // initialized prefix, so moving it out leaves no one else owning it.
        Some(unsafe { self.data[self.len].assume_init_read() })
    }

    /// Insert at `index`, shifting the tail right. Panics if `index > len` or if full.
    pub fn insert(&mut self, index: usize, value: T) {
        assert!(index <= self.len, "index {index} out of bounds (len {})", self.len);
        assert!(self.len < N, "ArrayVec capacity ({N}) exceeded");
        // SAFETY: len < N, so `[index + 1, len + 1)` fits inside the array. `ptr::copy`
        // handles the overlap. Then slot `index` is logically uninit and gets written.
        unsafe {
            let p = self.data.as_mut_ptr().cast::<T>().add(index);
            ptr::copy(p, p.add(1), self.len - index);
            p.write(value);
        }
        self.len += 1;
    }

    /// Remove and return the element at `index`, shifting the tail left.
    pub fn remove(&mut self, index: usize) -> T {
        assert!(index < self.len, "index {index} out of bounds (len {})", self.len);
        // SAFETY: slot `index` is initialized; move it out and close the gap.
        unsafe {
            let p = self.data.as_mut_ptr().cast::<T>().add(index);
            let out = p.read();
            ptr::copy(p.add(1), p, self.len - index - 1);
            self.len -= 1;
            out
        }
    }

    /// O(1) removal: the last element takes `index`'s place.
    pub fn swap_remove(&mut self, index: usize) -> T {
        assert!(index < self.len, "index {index} out of bounds (len {})", self.len);
        let last = self.len - 1;
        self.as_mut_slice().swap(index, last); // safe: reuses the slice view
        self.pop().expect("len >= 1")
    }

    /// Drop elements past `new_len` (no-op if `new_len >= len`).
    pub fn truncate(&mut self, new_len: usize) {
        if new_len >= self.len {
            return;
        }
        let tail: *mut [T] = &mut self.as_mut_slice()[new_len..];
        self.len = new_len; // first: never leave dropped elements inside `len`
        // SAFETY: `tail` covers initialized elements no longer reachable through `self`.
        unsafe { ptr::drop_in_place(tail) };
    }

    pub fn clear(&mut self) {
        self.truncate(0);
    }

    pub fn as_slice(&self) -> &[T] {
        // SAFETY: the first `len` slots are initialized; MaybeUninit<T> is layout-compatible
        // with T. A zero-length slice from a valid (array) pointer is fine.
        unsafe { slice::from_raw_parts(self.data.as_ptr().cast::<T>(), self.len) }
    }

    pub fn as_mut_slice(&mut self) -> &mut [T] {
        // SAFETY: as above, plus unique access.
        unsafe { slice::from_raw_parts_mut(self.data.as_mut_ptr().cast::<T>(), self.len) }
    }
}

impl<T, const N: usize> Default for ArrayVec<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, const N: usize> Deref for ArrayVec<T, N> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T, const N: usize> DerefMut for ArrayVec<T, N> {
    fn deref_mut(&mut self) -> &mut [T] {
        self.as_mut_slice()
    }
}

impl<T, const N: usize> Drop for ArrayVec<T, N> {
    fn drop(&mut self) {
        self.clear();
        // Note: `[MaybeUninit<T>; N]` never drops its contents itself, so without this
        // impl every element would leak.
    }
}

impl<T: Clone, const N: usize> Clone for ArrayVec<T, N> {
    fn clone(&self) -> Self {
        let mut out = ArrayVec::new();
        for x in self.iter() {
            out.push(x.clone()); // if this panics, `out` drops the clones made so far
        }
        out
    }
}

impl<T: fmt::Debug, const N: usize> fmt::Debug for ArrayVec<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<T: PartialEq, const N: usize> PartialEq for ArrayVec<T, N> {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

// Alternative approaches: `len` could be a smaller integer (`u8`/`u16`, as `arrayvec`
// lets you choose) to shrink the header; `heapless::Vec` does exactly this.

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    struct Tracked<'a>(&'a Cell<usize>);
    impl Drop for Tracked<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn const_new_and_empty() {
        const EMPTY: ArrayVec<u32, 8> = ArrayVec::new();
        let v = EMPTY;
        assert!(v.is_empty());
        assert_eq!(v.capacity(), 8);
        assert_eq!(v.as_slice(), &[] as &[u32]);
    }

    #[test]
    fn push_pop_until_full() {
        let mut v: ArrayVec<i32, 3> = ArrayVec::new();
        assert_eq!(v.try_push(1), Ok(()));
        v.push(2);
        v.push(3);
        assert!(v.is_full());
        assert_eq!(v.try_push(4), Err(4), "value handed back");
        assert_eq!(*v, [1, 2, 3]);
        assert_eq!(v.pop(), Some(3));
        assert_eq!(v.pop(), Some(2));
        assert_eq!(v.pop(), Some(1));
        assert_eq!(v.pop(), None);
    }

    #[test]
    #[should_panic(expected = "capacity")]
    fn push_when_full_panics() {
        let mut v: ArrayVec<u8, 1> = ArrayVec::new();
        v.push(1);
        v.push(2);
    }

    #[test]
    fn zero_capacity() {
        let mut v: ArrayVec<String, 0> = ArrayVec::new();
        assert!(v.is_full());
        assert_eq!(v.try_push("x".into()), Err("x".into()));
    }

    #[test]
    fn insert_remove_swap_remove() {
        let mut v: ArrayVec<char, 5> = ArrayVec::new();
        v.push('a');
        v.push('c');
        v.insert(1, 'b');
        v.insert(3, 'd');
        v.insert(0, '_');
        assert_eq!(*v, ['_', 'a', 'b', 'c', 'd']);
        assert_eq!(v.remove(0), '_');
        assert_eq!(v.swap_remove(0), 'a');
        assert_eq!(*v, ['d', 'b', 'c']);
        assert_eq!(v.remove(2), 'c');
        assert_eq!(*v, ['d', 'b']);
    }

    #[test]
    #[should_panic]
    fn insert_out_of_bounds_panics() {
        let mut v: ArrayVec<u8, 4> = ArrayVec::new();
        v.insert(1, 0);
    }

    #[test]
    #[should_panic]
    fn insert_when_full_panics() {
        let mut v: ArrayVec<u8, 1> = ArrayVec::new();
        v.push(0);
        v.insert(0, 1);
    }

    #[test]
    fn slice_methods_via_deref() {
        let mut v: ArrayVec<i32, 8> = ArrayVec::new();
        for x in [5, 3, 9, 1] {
            v.push(x);
        }
        v.sort_unstable();
        assert_eq!(*v, [1, 3, 5, 9]);
        assert_eq!(v.iter().sum::<i32>(), 18);
        assert_eq!(v.binary_search(&5), Ok(2));
    }

    #[test]
    fn drops_only_initialized_elements_once() {
        let drops = Cell::new(0);
        {
            let mut v: ArrayVec<Tracked<'_>, 10> = ArrayVec::new();
            for _ in 0..4 {
                v.push(Tracked(&drops));
            }
            drop(v.pop());
            assert_eq!(drops.get(), 1);
        }
        assert_eq!(drops.get(), 4);
    }

    #[test]
    fn truncate_and_clear() {
        let drops = Cell::new(0);
        let mut v: ArrayVec<Tracked<'_>, 5> = ArrayVec::new();
        for _ in 0..5 {
            v.push(Tracked(&drops));
        }
        v.truncate(10);
        assert_eq!(v.len(), 5);
        v.truncate(2);
        assert_eq!((v.len(), drops.get()), (2, 3));
        v.clear();
        assert_eq!((v.len(), drops.get()), (0, 5));
        drop(v);
        assert_eq!(drops.get(), 5);
    }

    #[test]
    fn clone_and_eq_and_debug() {
        let mut v: ArrayVec<String, 3> = ArrayVec::new();
        v.push("a".into());
        v.push("b".into());
        let w = v.clone();
        assert_eq!(v, w);
        assert_eq!(format!("{w:?}"), r#"["a", "b"]"#);
    }

    #[derive(Debug)]
    struct PanicOnClone<'a>(u8, &'a Cell<usize>);
    impl Clone for PanicOnClone<'_> {
        fn clone(&self) -> Self {
            if self.0 == 2 {
                panic!("clone failed");
            }
            PanicOnClone(self.0, self.1)
        }
    }
    impl Drop for PanicOnClone<'_> {
        fn drop(&mut self) {
            self.1.set(self.1.get() + 1);
        }
    }

    #[test]
    fn clone_panic_drops_partial_clones() {
        let drops = Cell::new(0);
        let mut v: ArrayVec<PanicOnClone<'_>, 4> = ArrayVec::new();
        for i in 0..4 {
            v.push(PanicOnClone(i, &drops));
        }
        let r = catch_unwind(AssertUnwindSafe(|| v.clone()));
        assert!(r.is_err());
        assert_eq!(drops.get(), 2, "the two clones made before the panic were dropped");
        drop(v);
        assert_eq!(drops.get(), 6);
    }

    #[test]
    fn lives_on_the_stack() {
        assert_eq!(
            size_of::<ArrayVec<u64, 4>>(),
            size_of::<usize>() + 4 * size_of::<u64>()
        );
    }
}
