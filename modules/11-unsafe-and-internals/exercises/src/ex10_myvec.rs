//! # ex10: `MyVec<T>` (Rustonomicon style, with `RawVec`) ★★★
//!
//! **Goal:** implement the most important type in std yourself. `RawVec<T>` owns the
//! *allocation* (pointer + capacity, growth, freeing); `MyVec<T>` owns the *elements*
//! (length, push/pop/insert/remove, dropping elements). Splitting the two keeps each
//! unsafe invariant small.
//!
//! ```text
//!   MyVec<T> (24 bytes on the stack)        heap (cap * size_of::<T>() bytes)
//!   +-----------------------------+        +----+----+----+----+----+----+
//!   | buf.ptr  ---------------------------> | e0 | e1 | e2 | ?? | ?? | ?? |
//!   | buf.cap = 6                 |        +----+----+----+----+----+----+
//!   | len     = 3                 |         \__ initialized _/\_ uninit __/
//!   +-----------------------------+
//! ```
//!
//! **Concepts:** amortized doubling, `Layout::array`, `alloc`/`realloc`/`dealloc`,
//! `isize::MAX` allocation limit, `ptr::copy` for overlapping shifts, ZSTs
//! (`cap = usize::MAX`, never allocate), `Deref<Target = [T]>`, `Drop` order.
//!
//! **Hints (progressive):**
//! 1. `RawVec::new()`: `ptr = NonNull::dangling()`, `cap = 0`, or `cap = usize::MAX` if
//!    `size_of::<T>() == 0` (a ZST vec never needs to grow).
//! 2. `grow()`: new_cap = if cap == 0 { 4 } else { 2 * cap }. Compute
//!    `Layout::array::<T>(new_cap)` (it fails if the size would exceed `isize::MAX`).
//!    First allocation: `alloc`; later: `realloc(old_ptr, old_layout, new_layout.size())`.
//! 3. `push`: if `len == cap` grow; then `ptr.add(len).write(value)`; `len += 1`.
//!    `pop`: `len -= 1` *first*, then `ptr.add(len).read()`.
//! 4. `insert(i, v)`: `ptr::copy(p.add(i), p.add(i + 1), len - i)` (memmove), then write.
//!    `remove(i)`: read element `i`, then `ptr::copy(p.add(i + 1), p.add(i), len - i - 1)`.
//! 5. `Drop for MyVec`: drop the elements (`ptr::drop_in_place` on the initialized slice).
//!    `Drop for RawVec`: free the memory. Rust runs `MyVec::drop` and then drops its
//!    fields, so the order comes out right automatically.
//!
//! Fields are `pub(crate)` because ex11 (`IntoIter`) takes a `MyVec` apart.
//!
//! Run: `cargo test -p m11-exercises ex10`

use std::alloc::{self, Layout};
use std::marker::PhantomData;
use std::mem::size_of;
use std::ops::{Deref, DerefMut};
use std::ptr::{self, NonNull};
use std::slice;

/// Owns a buffer of `cap` (possibly uninitialized) `T` slots. Knows nothing about `len`.
pub struct RawVec<T> {
    pub(crate) ptr: NonNull<T>,
    pub(crate) cap: usize,
    _owns: PhantomData<T>,
}

// SAFETY: RawVec uniquely owns its buffer (like Box<[T]>), so thread-safety follows T's.
unsafe impl<T: Send> Send for RawVec<T> {}
// SAFETY: RawVec exposes no interior mutability; sharing it shares only `&T` access.
unsafe impl<T: Sync> Sync for RawVec<T> {}

impl<T> RawVec<T> {
    const IS_ZST: bool = size_of::<T>() == 0;

    pub fn new() -> Self {
        todo!()
    }

    pub fn with_capacity(cap: usize) -> Self {
        todo!()
    }

    /// Double the capacity (or start at 4).
    pub fn grow(&mut self) {
        todo!()
    }

    fn grow_to(&mut self, new_cap: usize) {
        todo!()
    }
}

impl<T> Default for RawVec<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for RawVec<T> {
    fn drop(&mut self) {
        // TODO: implement. (Left empty instead of todo!(): a panic inside Drop
        // while a failing test unwinds would abort the whole test binary.)
    }
}

pub struct MyVec<T> {
    pub(crate) buf: RawVec<T>,
    pub(crate) len: usize,
}

impl<T> MyVec<T> {
    pub fn new() -> Self {
        todo!()
    }

    pub fn with_capacity(cap: usize) -> Self {
        todo!()
    }

    pub fn len(&self) -> usize {
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        todo!()
    }

    pub fn capacity(&self) -> usize {
        todo!()
    }

    fn ptr(&self) -> *mut T {
        todo!()
    }

    pub fn push(&mut self, value: T) {
        todo!()
    }

    pub fn pop(&mut self) -> Option<T> {
        todo!()
    }

    /// Insert at `index`, shifting everything after it right. Panics if `index > len`.
    pub fn insert(&mut self, index: usize, value: T) {
        todo!()
    }

    /// Remove and return the element at `index`, shifting the tail left. Panics if out of bounds.
    pub fn remove(&mut self, index: usize) -> T {
        todo!()
    }

    /// Drop all elements, keep the allocation.
    pub fn clear(&mut self) {
        todo!()
    }
}

impl<T> Default for MyVec<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Deref for MyVec<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        todo!()
    }
}

impl<T> DerefMut for MyVec<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        todo!()
    }
}

impl<T> Drop for MyVec<T> {
    fn drop(&mut self) {
        // TODO: implement. (Left empty instead of todo!(): a panic inside Drop
        // while a failing test unwinds would abort the whole test binary.)
    }
}

impl<T: Clone> Clone for MyVec<T> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<T> FromIterator<T> for MyVec<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        todo!()
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for MyVec<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[derive(Debug)]
    struct Tracked<'a>(&'a Cell<usize>, i32);
    impl Drop for Tracked<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn new_is_empty_and_does_not_allocate() {
        let v: MyVec<u32> = MyVec::new();
        assert_eq!(v.len(), 0);
        assert_eq!(v.capacity(), 0);
        assert!(v.is_empty());
        assert_eq!(&*v, &[] as &[u32]);
    }

    #[test]
    fn push_pop_and_growth() {
        let mut v = MyVec::new();
        for i in 0..100 {
            v.push(i);
            assert!(v.capacity() >= v.len());
        }
        assert_eq!(v.len(), 100);
        assert_eq!(v[0], 0);
        assert_eq!(v[99], 99);
        for i in (0..100).rev() {
            assert_eq!(v.pop(), Some(i));
        }
        assert_eq!(v.pop(), None);
    }

    #[test]
    fn growth_is_geometric() {
        let mut v = MyVec::new();
        let mut caps = vec![];
        for i in 0..20u8 {
            v.push(i);
            if caps.last() != Some(&v.capacity()) {
                caps.push(v.capacity());
            }
        }
        assert_eq!(caps, [4, 8, 16, 32]);
    }

    #[test]
    fn with_capacity_preallocates() {
        let mut v = MyVec::with_capacity(10);
        assert_eq!(v.capacity(), 10);
        for i in 0..10 {
            v.push(i);
        }
        assert_eq!(v.capacity(), 10);
    }

    #[test]
    fn insert_and_remove() {
        let mut v: MyVec<i32> = [1, 2, 4].into_iter().collect();
        v.insert(2, 3);
        assert_eq!(&*v, [1, 2, 3, 4]);
        v.insert(0, 0);
        v.insert(5, 5);
        assert_eq!(&*v, [0, 1, 2, 3, 4, 5]);
        assert_eq!(v.remove(0), 0);
        assert_eq!(v.remove(4), 5);
        assert_eq!(v.remove(1), 2);
        assert_eq!(&*v, [1, 3, 4]);
    }

    #[test]
    #[should_panic]
    fn insert_out_of_bounds_panics() {
        let mut v: MyVec<i32> = MyVec::new();
        v.insert(1, 0);
    }

    #[test]
    #[should_panic]
    fn remove_out_of_bounds_panics() {
        let mut v: MyVec<i32> = [1].into_iter().collect();
        v.remove(1);
    }

    #[test]
    fn deref_gives_all_slice_methods() {
        let mut v: MyVec<i32> = [3, 1, 2].into_iter().collect();
        v.sort();
        assert_eq!(&*v, [1, 2, 3]);
        assert!(v.contains(&2));
        assert_eq!(v.iter().sum::<i32>(), 6);
        v[0] = 10;
        assert_eq!(v.first(), Some(&10));
    }

    #[test]
    fn drops_every_element_once() {
        let drops = Cell::new(0);
        {
            let mut v = MyVec::new();
            for i in 0..10 {
                v.push(Tracked(&drops, i));
            }
            let popped = v.pop().unwrap();
            assert_eq!(popped.1, 9);
            drop(popped);
            assert_eq!(drops.get(), 1);
            let removed = v.remove(0);
            drop(removed);
            assert_eq!(drops.get(), 2);
        }
        assert_eq!(drops.get(), 10);
    }

    #[test]
    fn clear_drops_and_keeps_capacity() {
        let drops = Cell::new(0);
        let mut v = MyVec::new();
        for i in 0..5 {
            v.push(Tracked(&drops, i));
        }
        let cap = v.capacity();
        v.clear();
        assert_eq!(drops.get(), 5);
        assert!(v.is_empty());
        assert_eq!(v.capacity(), cap);
        v.push(Tracked(&drops, 99));
        drop(v);
        assert_eq!(drops.get(), 6);
    }

    #[test]
    fn strings_work() {
        let mut v = MyVec::new();
        v.push(String::from("hello"));
        v.push(String::from("world"));
        v[1].push('!');
        assert_eq!(v.join(" "), "hello world!");
        let c = v.clone();
        assert_eq!(format!("{c:?}"), r#"["hello", "world!"]"#);
    }

    #[test]
    fn zero_sized_types() {
        let mut v = MyVec::new();
        assert_eq!(v.capacity(), usize::MAX);
        for _ in 0..1000 {
            v.push(());
        }
        assert_eq!(v.len(), 1000);
        v.insert(500, ());
        v.remove(0);
        assert_eq!(v.pop(), Some(()));
        assert_eq!(v.len(), 999);
    }

    #[test]
    fn zst_with_drop_is_dropped() {
        struct Z<'a>(&'a Cell<usize>);
        impl Drop for Z<'_> {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }
        let drops = Cell::new(0);
        let mut v = MyVec::new();
        for _ in 0..7 {
            v.push(Z(&drops));
        }
        drop(v);
        assert_eq!(drops.get(), 7);
    }
}
