//! # ex05 — `RefCell<T>`: memoization behind `&self`, and the runtime borrow flag
//!
//! **Difficulty:** ★★
//!
//! **Goal:** build a memoizing calculator whose public methods take `&self` and which caches
//! results in a `RefCell<HashMap<..>>`. Avoid the classic re-entrancy panic (holding a
//! `borrow_mut()` across a recursive call). Then explore `try_borrow*` and `Ref::map`.
//!
//! **Concepts:** `RefCell::borrow`/`borrow_mut` return guards (`Ref`/`RefMut`) that
//! update a borrow counter on creation and drop. Breaking the rules panics with
//! `RefCell already borrowed` (a `borrow_mut` failed) / `RefCell already mutably borrowed`
//! (a `borrow` failed). The `try_*` variants return `BorrowMutError` / `BorrowError` instead.
//! Keep guard scopes tiny. Use `Ref::map` to project a guard onto a field.
//!
//! **Hints:**
//! 1. `fib(n)`: first `if let Some(&v) = self.cache.borrow().get(&n) { return v; }`.
//!    In edition 2024 the temporary `Ref` in an `if let` scrutinee is dropped before the
//!    `else` block. It certainly is gone after the `if let` statement.
//! 2. Compute recursively *without holding any guard*, then `self.cache.borrow_mut().insert(n, v)`.
//! 3. `computations` counts real (non-cached) evaluations: a `Cell<u64>`.
//! 4. `borrow_report`: call `try_borrow()` / `try_borrow_mut()` while holding a guard, and
//!    record `.is_ok()`.
//! 5. `label(&self) -> Ref<'_, str>`: `Ref::map(self.label.borrow(), |s| s.as_str())`.
//!
//! **Run:** `cargo test -p m08-exercises ex05`

use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;

#[derive(Debug, Default)]
pub struct Memo {
    cache: RefCell<HashMap<u64, u64>>,
    computations: Cell<u64>,
    label: RefCell<String>,
}

impl Memo {
    pub fn new(label: &str) -> Self {
        Memo { label: RefCell::new(label.to_string()), ..Default::default() }
    }

    /// Fibonacci with memoization: fib(0)=0, fib(1)=1. Wrapping add for large n.
    /// Must take `&self` and must compute each `n` at most once over the Memo's lifetime.
    pub fn fib(&self, n: u64) -> u64 {
        // Short-lived shared borrow: the `Ref` temporary dies at the end of this statement.
        if let Some(&v) = self.cache.borrow().get(&n) {
            return v;
        }
        // NO guard is alive here. If we had written
        //     let mut cache = self.cache.borrow_mut();
        // above and then recursed, the inner call's `borrow()` would panic:
        // "RefCell already mutably borrowed".
        self.computations.set(self.computations.get() + 1);
        let v = if n < 2 { n } else { self.fib(n - 1).wrapping_add(self.fib(n - 2)) };
        self.cache.borrow_mut().insert(n, v);
        v
    }

    /// Number of non-cached evaluations performed so far.
    pub fn computations(&self) -> u64 {
        self.computations.get()
    }

    pub fn cached_len(&self) -> usize {
        self.cache.borrow().len()
    }

    /// Clears the cache through `&self`.
    pub fn clear(&self) {
        self.cache.borrow_mut().clear();
    }

    /// Borrow a field *through* the guard without cloning: the returned `Ref<str>` keeps the
    /// RefCell's shared-borrow count up until it is dropped.
    pub fn label(&self) -> Ref<'_, str> {
        Ref::map(self.label.borrow(), String::as_str)
    }

    pub fn rename(&self, new: &str) {
        let mut l = self.label.borrow_mut();
        l.clear();
        l.push_str(new);
    }

    /// Like `rename`, but returns `false` instead of panicking if the label is currently borrowed.
    pub fn try_rename(&self, new: &str) -> bool {
        match self.label.try_borrow_mut() {
            Ok(mut l) => {
                l.clear();
                l.push_str(new);
                true
            }
            Err(_) => false,
        }
    }
}

/// Returns `[a, b, c, d]`:
/// - a: can we `try_borrow` while one shared `Ref` is alive?
/// - b: can we `try_borrow_mut` while one shared `Ref` is alive?
/// - c: can we `try_borrow` while a `RefMut` is alive?
/// - d: can we `try_borrow_mut` after every guard has been dropped?
pub fn borrow_report(cell: &RefCell<i32>) -> [bool; 4] {
    let a;
    let b;
    {
        let _r = cell.borrow();
        a = cell.try_borrow().is_ok(); // many readers: OK
        b = cell.try_borrow_mut().is_ok(); // writer while reading: refused
    }
    let c;
    {
        let _w = cell.borrow_mut();
        c = cell.try_borrow().is_ok(); // reader while writing: refused
    }
    let d = cell.try_borrow_mut().is_ok(); // all guards gone: OK
    [a, b, c, d]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[test]
    fn fib_values() {
        let m = Memo::new("fib");
        let got: Vec<u64> = (0..10).map(|n| m.fib(n)).collect();
        assert_eq!(got, [0, 1, 1, 2, 3, 5, 8, 13, 21, 34]);
        assert_eq!(m.fib(90), 2_880_067_194_370_816_120);
    }

    #[test]
    fn each_n_computed_once() {
        let m = Memo::new("fib");
        m.fib(50);
        assert_eq!(m.computations(), 51); // n = 0..=50, each exactly once
        assert_eq!(m.cached_len(), 51);
        m.fib(50);
        m.fib(20);
        assert_eq!(m.computations(), 51);
    }

    #[test]
    fn clear_through_shared_ref() {
        let m = Memo::new("fib");
        m.fib(10);
        m.clear();
        assert_eq!(m.cached_len(), 0);
        m.fib(3);
        assert_eq!(m.computations(), 11 + 4);
    }

    #[test]
    fn label_guard_blocks_rename() {
        let m = Memo::new("old");
        {
            let l = m.label();
            assert_eq!(&*l, "old");
            assert!(!m.try_rename("new"), "rename must fail while a Ref is alive");
        }
        assert!(m.try_rename("new"));
        assert_eq!(&*m.label(), "new");
    }

    #[test]
    fn rename_while_borrowed_panics() {
        let m = Memo::new("x");
        let r = catch_unwind(AssertUnwindSafe(|| {
            let _l = m.label();
            m.rename("boom");
        }));
        assert!(r.is_err());
        // After the panic unwound, the guard was dropped: the cell is usable again.
        m.rename("ok");
        assert_eq!(&*m.label(), "ok");
    }

    #[test]
    fn report() {
        let c = RefCell::new(0);
        assert_eq!(borrow_report(&c), [true, false, false, true]);
    }
}
