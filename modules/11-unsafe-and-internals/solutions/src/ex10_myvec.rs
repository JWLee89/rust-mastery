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
        RawVec {
            ptr: NonNull::dangling(),
            cap: if Self::IS_ZST { usize::MAX } else { 0 },
            _owns: PhantomData,
        }
    }

    pub fn with_capacity(cap: usize) -> Self {
        let mut rv = Self::new();
        if !Self::IS_ZST && cap > 0 {
            rv.grow_to(cap);
        }
        rv
    }

    /// Double the capacity (or start at 4).
    pub fn grow(&mut self) {
        // A ZST vec has cap == usize::MAX, so `len == cap` can only mean len overflowed.
        assert!(!Self::IS_ZST, "capacity overflow");
        let new_cap = if self.cap == 0 { 4 } else { 2 * self.cap };
        self.grow_to(new_cap);
    }

    fn grow_to(&mut self, new_cap: usize) {
        debug_assert!(new_cap > self.cap);
        // `Layout::array` errors if `new_cap * size_of::<T>()` overflows or exceeds
        // isize::MAX: allocations bigger than that are UB for pointer offsets.
        let new_layout = Layout::array::<T>(new_cap).expect("capacity overflow");
        let new_ptr = if self.cap == 0 {
            // SAFETY: new_cap > 0 and T is not a ZST, so the layout has nonzero size.
            unsafe { alloc::alloc(new_layout) }
        } else {
            let old_layout = Layout::array::<T>(self.cap).expect("valid by construction");
            // SAFETY: `ptr` was allocated by us with `old_layout`; new size is nonzero
            // and was validated by `Layout::array` above.
            unsafe { alloc::realloc(self.ptr.as_ptr().cast(), old_layout, new_layout.size()) }
        };
        // On failure (null), the old block is untouched; we abort like std does.
        self.ptr = NonNull::new(new_ptr.cast::<T>())
            .unwrap_or_else(|| alloc::handle_alloc_error(new_layout));
        self.cap = new_cap;
    }
}

impl<T> Default for RawVec<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for RawVec<T> {
    fn drop(&mut self) {
        if !Self::IS_ZST && self.cap != 0 {
            let layout = Layout::array::<T>(self.cap).expect("valid by construction");
            // SAFETY: allocated by `grow_to` with this exact layout. Elements (if any)
            // were already dropped by the owner (MyVec / IntoIter).
            unsafe { alloc::dealloc(self.ptr.as_ptr().cast(), layout) };
        }
    }
}

pub struct MyVec<T> {
    pub(crate) buf: RawVec<T>,
    pub(crate) len: usize,
}

impl<T> MyVec<T> {
    pub fn new() -> Self {
        MyVec {
            buf: RawVec::new(),
            len: 0,
        }
    }

    pub fn with_capacity(cap: usize) -> Self {
        MyVec {
            buf: RawVec::with_capacity(cap),
            len: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn capacity(&self) -> usize {
        self.buf.cap
    }

    fn ptr(&self) -> *mut T {
        self.buf.ptr.as_ptr()
    }

    pub fn push(&mut self, value: T) {
        if self.len == self.buf.cap {
            self.buf.grow();
        }
        // SAFETY: len < cap now, so slot `len` is inside the allocation and uninit.
        // (For ZSTs every "slot" is the dangling pointer, and a ZST write is a no-op.)
        unsafe { self.ptr().add(self.len).write(value) };
        // Increment *after* the write: if anything above panicked, len stays honest.
        self.len += 1;
    }

    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        // SAFETY: slot `len` (the old last element) is initialized; after decrementing
        // `len` it's logically outside the vec, so reading it out moves ownership to us.
        Some(unsafe { self.ptr().add(self.len).read() })
    }

    /// Insert at `index`, shifting everything after it right. Panics if `index > len`.
    pub fn insert(&mut self, index: usize, value: T) {
        assert!(index <= self.len, "insertion index (is {index}) should be <= len (is {})", self.len);
        if self.len == self.buf.cap {
            self.buf.grow();
        }
        // SAFETY: capacity > len, so `[index+1, len+1)` fits. `ptr::copy` is memmove:
        // source and destination overlap, which `copy_nonoverlapping` would forbid.
        unsafe {
            let p = self.ptr().add(index);
            ptr::copy(p, p.add(1), self.len - index);
            p.write(value);
        }
        self.len += 1;
    }

    /// Remove and return the element at `index`, shifting the tail left. Panics if out of bounds.
    pub fn remove(&mut self, index: usize) -> T {
        assert!(index < self.len, "removal index (is {index}) should be < len (is {})", self.len);
        // SAFETY: index < len, so slot `index` is initialized; we move it out, then close
        // the gap by moving `len - index - 1` initialized elements down by one.
        unsafe {
            self.len -= 1;
            let p = self.ptr().add(index);
            let out = p.read();
            ptr::copy(p.add(1), p, self.len - index);
            out
        }
    }

    /// Drop all elements, keep the allocation.
    pub fn clear(&mut self) {
        let elems: *mut [T] = &mut **self;
        // Set len first: if an element's Drop panics, we'd rather leak the rest than
        // let the vec think dropped elements are still alive.
        self.len = 0;
        // SAFETY: `elems` covered exactly the initialized elements; they're no longer
        // reachable through `self` (len = 0), so each is dropped exactly once.
        unsafe { ptr::drop_in_place(elems) };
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
        // SAFETY: the first `len` slots are initialized; the pointer is non-null and
        // aligned even when len == 0 (dangling), which `from_raw_parts` allows.
        unsafe { slice::from_raw_parts(self.ptr(), self.len) }
    }
}

impl<T> DerefMut for MyVec<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        // SAFETY: as above, plus `&mut self` guarantees uniqueness.
        unsafe { slice::from_raw_parts_mut(self.ptr(), self.len) }
    }
}

impl<T> Drop for MyVec<T> {
    fn drop(&mut self) {
        // Drop elements. The `buf: RawVec<T>` field is dropped right after this
        // function returns, which frees the memory.
        // SAFETY: the slice covers exactly the initialized elements, dropped once.
        unsafe { ptr::drop_in_place(&mut **self as *mut [T]) };
        // Alternative from the Rustonomicon: `while self.pop().is_some() {}`. It's simpler
        // but moves every element out first, which is slower for big T.
    }
}

impl<T: Clone> Clone for MyVec<T> {
    fn clone(&self) -> Self {
        // Push one by one: if `T::clone` panics midway, `out` is a valid MyVec holding
        // the clones made so far, and its Drop cleans them up. Panic safety for free.
        let mut out = MyVec::with_capacity(self.len);
        for x in self.iter() {
            out.push(x.clone());
        }
        out
    }
}

impl<T> FromIterator<T> for MyVec<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let iter = iter.into_iter();
        let mut v = MyVec::with_capacity(iter.size_hint().0); // lower bound: never over-reserve
        for x in iter {
            v.push(x);
        }
        v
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
