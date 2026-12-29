//! # ex15: Slice iterators from raw pointers: `PhantomData`, variance, auto traits ★★★
//!
//! **Goal:** rebuild `std::slice::Iter` and `IterMut`. They hold *raw pointers*, not
//! references, so the compiler knows nothing about the lifetime `'a` or what they point
//! to. `PhantomData` puts that information back: which lifetime is borrowed, whether
//! access is shared or unique, and therefore which variance and auto traits apply.
//!
//! ```text
//!   Iter<'a, T> { ptr: NonNull<T>, len: usize, _marker: PhantomData<&'a T> }
//!                                                       ^^^^^^^^^^^^^^^^^^^^
//!     "acts like a &'a T": covariant in 'a and T, Send iff T: Sync, Sync iff T: Sync
//!   IterMut<'a, T> { ..., _marker: PhantomData<&'a mut T> }
//!     "acts like a &'a mut T": covariant in 'a, INVARIANT in T, Send iff T: Send
//! ```
//!
//! **Concepts:** `PhantomData<&'a T>` vs `PhantomData<&'a mut T>`, variance, `NonNull`
//! is `!Send`/`!Sync` (so you must add the impls by hand), yielding `&'a mut T` from
//! `&mut self` (only sound because each element is handed out once).
//!
//! **Hints (progressive):**
//! 1. `next`: if `len == 0` return None; else take `ptr`, advance `ptr` by one, decrement
//!    `len`, and return `&*old_ptr` with lifetime `'a` (not tied to `&mut self`).
//! 2. `next_back`: the element at `ptr.add(len - 1)`, then decrement `len`.
//! 3. For ZSTs, `ptr.add(1)` is the same address. That's fine here because we count with
//!    `len`. (std stores an `end` pointer instead and special-cases ZSTs.)
//! 4. `unsafe impl<T: Sync> Send for Iter<'_, T>` mirrors `&T: Send <=> T: Sync`.
//!
//! Run: `cargo test -p m11-exercises ex15`

use std::marker::PhantomData;
use std::ptr::NonNull;

pub struct Iter<'a, T> {
    ptr: NonNull<T>,
    len: usize,
    _marker: PhantomData<&'a T>,
}

pub struct IterMut<'a, T> {
    ptr: NonNull<T>,
    len: usize,
    _marker: PhantomData<&'a mut T>,
}

// Auto traits: NonNull makes both !Send + !Sync. Restore exactly what the references
// they imitate would have.
// SAFETY: an Iter is a bag of `&'a T`s; `&T: Send` iff `T: Sync`.
unsafe impl<T: Sync> Send for Iter<'_, T> {}
// SAFETY: `&Iter` only lets you look at `&T`s too.
unsafe impl<T: Sync> Sync for Iter<'_, T> {}
// SAFETY: an IterMut is a bag of `&'a mut T`s; `&mut T: Send` iff `T: Send`.
unsafe impl<T: Send> Send for IterMut<'_, T> {}
// SAFETY: `&IterMut` gives no access to elements at all (next needs &mut), but std uses
// `T: Sync` to match `&&mut T`; we follow std.
unsafe impl<T: Sync> Sync for IterMut<'_, T> {}

pub fn iter<T>(s: &[T]) -> Iter<'_, T> {
    Iter {
        // `NonNull::from(&[T])` gives a `NonNull<[T]>`; `.cast()` points at element 0.
        // Even for an empty slice this is non-null and aligned.
        ptr: NonNull::from(s).cast(),
        len: s.len(),
        _marker: PhantomData,
    }
}

pub fn iter_mut<T>(s: &mut [T]) -> IterMut<'_, T> {
    let len = s.len(); // read before `s` is moved into NonNull::from
    IterMut {
        // From `&mut`, so the pointer carries write permission.
        ptr: NonNull::from(s).cast(),
        len,
        _marker: PhantomData,
    }
}

impl<'a, T> Iter<'a, T> {
    /// Remaining elements as a slice with the *original* lifetime.
    pub fn as_slice(&self) -> &'a [T] {
        // SAFETY: `[ptr, ptr + len)` is the unvisited part of the original `&'a [T]`.
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<&'a T> {
        if self.len == 0 {
            return None;
        }
        let cur = self.ptr;
        // SAFETY: len >= 1 so `cur` is in bounds; `add(1)` is at most one past the end.
        // The returned reference is valid for 'a because it points into the `&'a [T]`.
        unsafe {
            self.ptr = cur.add(1);
            self.len -= 1;
            Some(cur.as_ref())
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.len, Some(self.len))
    }
}

impl<T> DoubleEndedIterator for Iter<'_, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        // SAFETY: the old last element `ptr + len` is in bounds.
        Some(unsafe { self.ptr.add(self.len).as_ref() })
    }
}

impl<T> ExactSizeIterator for Iter<'_, T> {}

// `Iter` is Clone even when T isn't: it's just a pair of numbers plus a shared borrow.
// (`#[derive(Clone)]` would wrongly require `T: Clone`.)
impl<T> Clone for Iter<'_, T> {
    fn clone(&self) -> Self {
        Iter {
            ptr: self.ptr,
            len: self.len,
            _marker: PhantomData,
        }
    }
}

impl<'a, T> Iterator for IterMut<'a, T> {
    type Item = &'a mut T;

    fn next(&mut self) -> Option<&'a mut T> {
        if self.len == 0 {
            return None;
        }
        let mut cur = self.ptr;
        // SAFETY: in bounds as for Iter. Each element is yielded at most once (the
        // pointer only moves forward and `len` shrinks), so the `&'a mut T`s handed out
        // never alias each other, even though they all outlive `&mut self`.
        unsafe {
            self.ptr = cur.add(1);
            self.len -= 1;
            Some(cur.as_mut())
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.len, Some(self.len))
    }
}

impl<T> DoubleEndedIterator for IterMut<'_, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        // SAFETY: element `len` is in bounds and leaves the unvisited range right now,
        // so it can't be handed out twice.
        Some(unsafe { self.ptr.add(self.len).as_mut() })
    }
}

impl<T> ExactSizeIterator for IterMut<'_, T> {}

// Alternative approaches: a *fully safe* IterMut exists: store `&'a mut [T]` and use
// `mem::take(&mut self.slice).split_first_mut()`. It compiles to nearly the same code.
// std uses raw pointers because it's the base layer and needs the very last bit of speed.

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send<T: Send>() {}
    fn assert_sync<T: Sync>() {}

    #[test]
    fn iterates_forward_and_back() {
        let v = [1, 2, 3, 4];
        let collected: Vec<&i32> = iter(&v).collect();
        assert_eq!(collected, [&1, &2, &3, &4]);
        let rev: Vec<i32> = iter(&v).rev().copied().collect();
        assert_eq!(rev, [4, 3, 2, 1]);
        let mut it = iter(&v);
        assert_eq!(it.next(), Some(&1));
        assert_eq!(it.next_back(), Some(&4));
        assert_eq!(it.len(), 2);
        assert_eq!(it.as_slice(), [2, 3]);
        assert_eq!(it.next_back(), Some(&3));
        assert_eq!(it.next(), Some(&2));
        assert_eq!(it.next(), None);
        assert_eq!(it.next_back(), None);
    }

    #[test]
    fn empty_and_zst() {
        let e: [u8; 0] = [];
        assert_eq!(iter(&e).next(), None);
        let units = [(), (), ()];
        assert_eq!(iter(&units).count(), 3);
        let mut u2 = [(), ()];
        assert_eq!(iter_mut(&mut u2).rev().count(), 2);
    }

    #[test]
    fn items_outlive_the_iterator() {
        let v = vec![String::from("a"), String::from("b")];
        let first: &String = {
            let mut it = iter(&v);
            it.next().unwrap()
        }; // iterator dropped; the &'a String is still fine
        assert_eq!(first, "a");
    }

    #[test]
    fn iter_mut_modifies_and_refs_coexist() {
        let mut v = [1, 2, 3];
        let mut it = iter_mut(&mut v);
        let a = it.next().unwrap();
        let c = it.next_back().unwrap();
        let b = it.next().unwrap();
        // all three &mut alive at once: sound because they're disjoint
        std::mem::swap(a, c);
        *b *= 10;
        assert!(it.next().is_none());
        assert_eq!(v, [3, 20, 1]);
    }

    #[test]
    fn clone_does_not_need_t_clone() {
        struct NotClone(u8);
        let v = [NotClone(1), NotClone(2)];
        let it = iter(&v);
        let it2 = it.clone();
        assert_eq!(it.map(|x| x.0).sum::<u8>(), 3);
        assert_eq!(it2.count(), 2);
    }

    // Compiles only if Iter is covariant in 'a (and in T).
    fn shorten<'short, 'long: 'short>(it: Iter<'long, &'long str>) -> Iter<'short, &'short str> {
        it
    }

    // IterMut must be covariant in 'a (but NOT in T: that would be unsound, as with &mut).
    fn shorten_mut<'short, 'long: 'short, T>(it: IterMut<'long, T>) -> IterMut<'short, T> {
        it
    }

    #[test]
    fn variance_compiles() {
        let words = ["x", "y"];
        assert_eq!(shorten(iter(&words)).count(), 2);
        let mut nums = [1];
        assert_eq!(shorten_mut(iter_mut(&mut nums)).count(), 1);
    }

    #[test]
    fn auto_traits_match_references() {
        assert_send::<Iter<'_, i32>>();
        assert_sync::<Iter<'_, i32>>();
        assert_send::<IterMut<'_, String>>();
        // Iter over a Cell (Send but !Sync): &Cell isn't Send, so Iter<Cell> mustn't be.
        // `assert_send::<Iter<'_, std::cell::Cell<u8>>>()` would fail to compile.
        assert_send::<IterMut<'_, std::cell::Cell<u8>>>(); // &mut Cell IS Send
    }

    #[test]
    fn works_across_threads() {
        let v: Vec<u64> = (1..=100).collect();
        let (left, right) = v.split_at(50);
        let (a, b) = std::thread::scope(|s| {
            let ha = s.spawn(|| iter(left).sum::<u64>());
            let hb = s.spawn(|| iter(right).sum::<u64>());
            (ha.join().unwrap(), hb.join().unwrap())
        });
        assert_eq!(a + b, 5050);
    }
}
