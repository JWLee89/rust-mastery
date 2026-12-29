//! # ex11: `IntoIter` for `MyVec<T>` ★★★
//!
//! **Goal:** implement by-value iteration: take the buffer away from the `MyVec`
//! (without running `MyVec::drop`), hand out elements from both ends, and drop whatever
//! the user didn't consume. Requires ex10.
//!
//! ```text
//!   IntoIter { buf, start, end }
//!   +----+----+----+----+----+----+
//!   | XX | XX | e2 | e3 | e4 | ?? |     XX = already moved out (logically uninit)
//!   +----+----+----+----+----+----+     ?? = never initialized (spare capacity)
//!             ^start         ^end       only [start, end) is owned and initialized
//! ```
//!
//! **Concepts:** moving out of a type that implements `Drop` (you can't destructure it, so
//! use `ManuallyDrop` + `ptr::read` of the field), `Iterator` + `DoubleEndedIterator` +
//! `ExactSizeIterator`, accurate `size_hint`, dropping the remainder, ZST-safe indexing.
//!
//! **Hints (progressive):**
//! 1. `let v = ManuallyDrop::new(vec); let buf = unsafe { ptr::read(&v.buf) };`
//!    Now `buf` owns the allocation and `v` will never drop anything.
//! 2. Track `start`/`end` as indices (the Rustonomicon uses pointers, and then needs
//!    special cases for ZSTs because `p.add(1) == p` for them; indices avoid that).
//! 3. `Drop for IntoIter`: drop the remaining `[start, end)` elements in place
//!    (`slice::from_raw_parts_mut` + `drop_in_place`). `buf`'s own Drop frees memory.
//!
//! Run: `cargo test -p m11-exercises ex11`

use crate::ex10_myvec::{MyVec, RawVec};
use std::mem::ManuallyDrop;
use std::ptr;

pub struct IntoIter<T> {
    buf: RawVec<T>,
    start: usize,
    end: usize,
}

impl<T> IntoIterator for MyVec<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;

    fn into_iter(self) -> IntoIter<T> {
        let len = self.len;
        let this = ManuallyDrop::new(self);
        // SAFETY: we bitwise-move `buf` out of a value whose destructor will never run
        // (ManuallyDrop), so the allocation ends up with exactly one owner: the iterator.
        let buf = unsafe { ptr::read(&this.buf) };
        IntoIter { buf, start: 0, end: len }
    }
}

impl<T> IntoIter<T> {
    /// The elements not yet yielded, as a slice (like `std::vec::IntoIter::as_slice`).
    pub fn as_slice(&self) -> &[T] {
        // SAFETY: `[start, end)` are initialized and owned by us.
        unsafe { std::slice::from_raw_parts(self.buf.ptr.as_ptr().add(self.start), self.end - self.start) }
    }
}

impl<T> Iterator for IntoIter<T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        if self.start == self.end {
            return None;
        }
        // SAFETY: start < end, so slot `start` is initialized and still owned. After
        // `start += 1` it's outside the owned range, so the read moves it out exactly once.
        let item = unsafe { self.buf.ptr.as_ptr().add(self.start).read() };
        self.start += 1;
        Some(item)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.end - self.start;
        (n, Some(n)) // exact: lets `collect` allocate once
    }
}

impl<T> DoubleEndedIterator for IntoIter<T> {
    fn next_back(&mut self) -> Option<T> {
        if self.start == self.end {
            return None;
        }
        self.end -= 1;
        // SAFETY: the old `end - 1` slot is initialized and now outside the owned range.
        Some(unsafe { self.buf.ptr.as_ptr().add(self.end).read() })
    }
}

// The default `len()` uses size_hint, which we made exact.
impl<T> ExactSizeIterator for IntoIter<T> {}

impl<T> Drop for IntoIter<T> {
    fn drop(&mut self) {
        // SAFETY: `[start, end)` is exactly the set of elements still owned; each is
        // dropped once. The pointer comes from `buf.ptr`, which has write provenance.
        // `buf` (a field) is dropped right after this and frees the memory.
        unsafe {
            let base = self.buf.ptr.as_ptr().add(self.start);
            ptr::drop_in_place(ptr::slice_from_raw_parts_mut(base, self.end - self.start));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn myvec<T>(items: impl IntoIterator<Item = T>) -> MyVec<T> {
        let mut v = MyVec::new();
        for x in items {
            v.push(x);
        }
        v
    }

    #[test]
    fn forward_iteration_moves_values() {
        let v = myvec(["a", "b", "c"].map(String::from));
        let out: Vec<String> = v.into_iter().collect();
        assert_eq!(out, ["a", "b", "c"]);
    }

    #[test]
    fn for_loop_works() {
        let mut total = 0;
        for x in myvec(1..=4) {
            total += x;
        }
        assert_eq!(total, 10);
    }

    #[test]
    fn double_ended_and_exact_size() {
        let mut it = myvec(1..=5).into_iter();
        assert_eq!(it.len(), 5);
        assert_eq!(it.next(), Some(1));
        assert_eq!(it.next_back(), Some(5));
        assert_eq!(it.as_slice(), [2, 3, 4]);
        assert_eq!(it.len(), 3);
        assert_eq!(it.next_back(), Some(4));
        assert_eq!(it.next(), Some(2));
        assert_eq!(it.next(), Some(3));
        assert_eq!(it.next(), None);
        assert_eq!(it.next_back(), None);
        assert_eq!(it.len(), 0);
    }

    #[test]
    fn rev_works() {
        let out: Vec<i32> = myvec(1..=3).into_iter().rev().collect();
        assert_eq!(out, [3, 2, 1]);
    }

    #[test]
    fn empty_vec() {
        let mut it = MyVec::<String>::new().into_iter();
        assert_eq!(it.next(), None);
        assert_eq!(it.size_hint(), (0, Some(0)));
    }

    struct Tracked<'a>(&'a Cell<usize>);
    impl Drop for Tracked<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn partially_consumed_iterator_drops_the_rest() {
        let drops = Cell::new(0);
        let v = myvec((0..6).map(|_| Tracked(&drops)));
        let mut it = v.into_iter();
        drop(it.next());
        drop(it.next_back());
        assert_eq!(drops.get(), 2);
        drop(it);
        assert_eq!(drops.get(), 6, "4 remaining elements dropped by IntoIter::drop");
    }

    #[test]
    fn into_iter_does_not_drop_moved_out_items() {
        let drops = Cell::new(0);
        let v = myvec((0..3).map(|_| Tracked(&drops)));
        let kept: Vec<Tracked<'_>> = v.into_iter().collect();
        assert_eq!(drops.get(), 0);
        drop(kept);
        assert_eq!(drops.get(), 3);
    }

    #[test]
    fn zst_iteration() {
        let v = myvec(std::iter::repeat_n((), 10));
        let mut it = v.into_iter();
        assert_eq!(it.len(), 10);
        assert_eq!(it.next_back(), Some(()));
        assert_eq!(it.count(), 9);
    }
}
