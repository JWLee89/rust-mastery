//! # ex17 — Build `Cell` and `RefCell` yourself on top of `UnsafeCell`
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** demystify interior mutability. `UnsafeCell<T>` is the *only* legal way in Rust to
//! mutate data reachable through a `&` reference. Every other cell type is a safe API around it.
//! Build `MyCell<T: Copy>` and `MyRefCell<T>` (with `MyRef`/`MyRefMut` guards and `try_*`
//! methods) and justify each `unsafe` block with a `// SAFETY:` comment.
//!
//! **Concepts:** `UnsafeCell::get() -> *mut T`; why `MyCell` must be `!Sync` (it is
//! automatically, because `UnsafeCell` is `!Sync`); the borrow-state counter
//! (`0` = free, `n > 0` = n readers, `-1` = one writer); RAII guards that restore state in
//! `Drop`; `Deref`/`DerefMut` on guards. This is module 11 material in miniature. Run it under
//! Miri for extra confidence (one-time setup: `rustup +nightly component add miri`), then
//! `cargo +nightly miri test -p m08-exercises ex17`.
//!
//! **Hints:**
//! 1. `MyCell::get`: `unsafe { *self.value.get() }` (copy out). `set`: `unsafe { *self.value.get() = v }`.
//!    Sound because no `&T` into the cell ever escapes and the type is `!Sync`.
//! 2. `MyRefCell { value: UnsafeCell<T>, state: Cell<isize> }`.
//! 3. `try_borrow`: if `state < 0` fail, else `state += 1` and return `MyRef { cell: self }`.
//!    `MyRef::drop`: `state -= 1`. `Deref for MyRef`: `unsafe { &*self.cell.value.get() }`.
//! 4. `try_borrow_mut`: only if `state == 0`; set to `-1`. `MyRefMut::drop` sets it back to `0`.
//! 5. `borrow` / `borrow_mut` are `try_*` + `expect("already ... borrowed")`.
//!
//! **Run:** `cargo test -p m08-exercises ex17`

use std::cell::{Cell, UnsafeCell};
use std::ops::{Deref, DerefMut};

// ---------------- MyCell ----------------

pub struct MyCell<T> {
    value: UnsafeCell<T>,
}

impl<T: Copy> MyCell<T> {
    pub fn new(value: T) -> Self {
        MyCell { value: UnsafeCell::new(value) }
    }

    pub fn get(&self) -> T {
        // SAFETY: `MyCell` is !Sync (UnsafeCell is !Sync), so no other thread can be writing.
        // We never hand out references into the cell, so no `&mut T` can exist right now.
        // Reading a `Copy` value through the raw pointer is therefore race- and alias-free.
        unsafe { *self.value.get() }
    }

    pub fn set(&self, value: T) {
        // SAFETY: same argument as `get`. No reference into the cell exists anywhere, so
        // overwriting the value can't invalidate anyone's borrow.
        unsafe { *self.value.get() = value }
    }
}

// ---------------- MyRefCell ----------------

pub struct MyRefCell<T> {
    value: UnsafeCell<T>,
    /// 0 = unborrowed, n > 0 = n shared borrows, -1 = exclusively borrowed.
    /// A plain `Cell` is enough: we're single-threaded by construction (!Sync).
    state: Cell<isize>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct BorrowError;

#[derive(Debug, PartialEq, Eq)]
pub struct BorrowMutError;

impl<T> MyRefCell<T> {
    pub fn new(value: T) -> Self {
        MyRefCell { value: UnsafeCell::new(value), state: Cell::new(0) }
    }

    pub fn try_borrow(&self) -> Result<MyRef<'_, T>, BorrowError> {
        let s = self.state.get();
        if s < 0 {
            return Err(BorrowError);
        }
        // (std also checks for overflow of the reader count; `isize::MAX` readers would need
        // `mem::forget`-ing guards in a loop. We panic in that case.)
        self.state.set(s.checked_add(1).expect("too many borrows"));
        Ok(MyRef { cell: self })
    }

    pub fn try_borrow_mut(&self) -> Result<MyRefMut<'_, T>, BorrowMutError> {
        if self.state.get() != 0 {
            return Err(BorrowMutError);
        }
        self.state.set(-1);
        Ok(MyRefMut { cell: self })
    }

    pub fn borrow(&self) -> MyRef<'_, T> {
        self.try_borrow().expect("already mutably borrowed")
    }

    pub fn borrow_mut(&self) -> MyRefMut<'_, T> {
        self.try_borrow_mut().expect("already borrowed")
    }

    /// With `&mut self` no runtime check is needed: the compiler already proved uniqueness.
    pub fn get_mut(&mut self) -> &mut T {
        self.value.get_mut()
    }

    pub fn into_inner(self) -> T {
        self.value.into_inner()
    }

    /// For tests: the raw borrow state.
    pub fn state(&self) -> isize {
        self.state.get()
    }
}

pub struct MyRef<'a, T> {
    cell: &'a MyRefCell<T>,
}

impl<T> Deref for MyRef<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: while this guard lives, `state > 0`, so `try_borrow_mut` refuses to create a
        // `&mut T`. Shared `&T`s may coexist. The returned reference is tied to `&self`,
        // so it can't outlive the guard.
        unsafe { &*self.cell.value.get() }
    }
}

impl<T> Drop for MyRef<'_, T> {
    fn drop(&mut self) {
        self.cell.state.set(self.cell.state.get() - 1);
    }
}

pub struct MyRefMut<'a, T> {
    cell: &'a MyRefCell<T>,
}

impl<T> Deref for MyRefMut<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: state == -1 while this guard lives, so no other guard (shared or unique)
        // exists. Handing out `&T` tied to `&self` can't conflict with `deref_mut`, because
        // the borrow checker won't let `&self` and `&mut self` of this guard overlap.
        unsafe { &*self.cell.value.get() }
    }
}

impl<T> DerefMut for MyRefMut<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: as above. We are the unique accessor, and the `&mut T` is tied to `&mut self`.
        unsafe { &mut *self.cell.value.get() }
    }
}

impl<T> Drop for MyRefMut<'_, T> {
    fn drop(&mut self) {
        self.cell.state.set(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn my_cell_get_set() {
        let c = MyCell::new(5);
        let r1 = &c;
        let r2 = &c;
        r1.set(10);
        assert_eq!(r2.get(), 10);
        r2.set(r1.get() + 1);
        assert_eq!(c.get(), 11);
    }

    #[test]
    fn many_readers() {
        let c = MyRefCell::new(vec![1, 2, 3]);
        let a = c.borrow();
        let b = c.borrow();
        assert_eq!(c.state(), 2);
        assert_eq!(a.len() + b.len(), 6);
        assert_eq!(c.try_borrow_mut().err(), Some(BorrowMutError));
        drop(a);
        drop(b);
        assert_eq!(c.state(), 0);
    }

    #[test]
    fn one_writer() {
        let c = MyRefCell::new(String::from("hi"));
        {
            let mut w = c.borrow_mut();
            assert_eq!(c.state(), -1);
            w.push_str(" there");
            assert!(c.try_borrow().is_err());
            assert!(c.try_borrow_mut().is_err());
        }
        assert_eq!(c.state(), 0);
        assert_eq!(&*c.borrow(), "hi there");
    }

    #[test]
    #[should_panic(expected = "already borrowed")]
    fn borrow_mut_while_reading_panics() {
        let c = MyRefCell::new(0);
        let _r = c.borrow();
        let _w = c.borrow_mut();
    }

    #[test]
    #[should_panic(expected = "already mutably borrowed")]
    fn borrow_while_writing_panics() {
        let c = MyRefCell::new(0);
        let _w = c.borrow_mut();
        let _r = c.borrow();
    }

    #[test]
    fn get_mut_and_into_inner() {
        let mut c = MyRefCell::new(1);
        *c.get_mut() += 1;
        *c.borrow_mut() *= 10;
        assert_eq!(c.into_inner(), 20);
    }

    #[test]
    fn guard_state_restored_after_panic() {
        let c = MyRefCell::new(0);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _w = c.borrow_mut();
            panic!("inside");
        }));
        assert!(r.is_err());
        assert_eq!(c.state(), 0, "MyRefMut::drop ran during unwinding");
        *c.borrow_mut() = 7;
        assert_eq!(*c.borrow(), 7);
    }

    #[test]
    fn same_size_as_std() {
        use std::mem::size_of;
        assert_eq!(size_of::<MyCell<u64>>(), size_of::<std::cell::Cell<u64>>());
        assert_eq!(size_of::<MyRefCell<u64>>(), size_of::<std::cell::RefCell<u64>>());
    }
}
