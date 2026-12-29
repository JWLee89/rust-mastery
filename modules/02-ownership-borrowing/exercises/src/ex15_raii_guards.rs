//! # ex15 — RAII guards with `Drop` ★★★
//!
//! **Goal:** implement three scope guards whose `Drop` impl undoes a change — the same
//! pattern as `MutexGuard`, `File`, `Vec` (frees its buffer) and database transactions.
//! The guards hold a `&'a mut` borrow, so *while the guard lives, nobody else can touch
//! the guarded value* — the borrow checker enforces the protocol for you.
//!
//! 1. `Restore<'a>` — temporarily replace a `String`, put the original back on drop.
//! 2. `Depth<'a>` — increment a counter on creation, decrement on drop; `nest()` creates
//!    a child guard by **reborrowing** the parent's `&mut usize`.
//! 3. `Transaction<'a>` — push into a `Vec<i32>`; on drop, roll back unless `commit(self)`
//!    was called (taking `self` by value makes "use after commit" impossible).
//!
//! **Concepts:** `impl Drop`, drop at scope end vs explicit `drop(guard)`, `&mut *x`
//! reborrows with a shorter lifetime, `mem::swap` inside `drop(&mut self)` (you only get
//! `&mut self` in `drop`, so you cannot move fields out without `take`/`swap`), consuming
//! methods as state transitions. The `'a` on the struct says "this guard must not outlive
//! the thing it borrows" (lifetimes in depth: module 07).
//!
//! **Hints:**
//! 1. `Restore::new`: `mem::replace(slot, temp)` returns the original — store it.
//!    In `drop`: `mem::swap(self.slot, &mut self.saved)`.
//! 2. `Depth::nest(&mut self) -> Depth<'_>`: `Depth::enter(&mut *self.counter)`.
//!    While the child lives, the parent is mutably borrowed and cannot be used.
//! 3. `Transaction`: store `original_len` and a `committed: bool`. `commit(mut self)`
//!    sets the flag; `drop` still runs right after, and checks it.
//!
//! Run: `cargo test -p m02-exercises ex15`

use std::mem;

pub struct Restore<'a> {
    slot: &'a mut String,
    saved: String,
}

impl<'a> Restore<'a> {
    /// Put `temp` into `slot`, remembering the original value.
    pub fn new(slot: &'a mut String, temp: String) -> Self {
        todo!()
    }
    /// The temporary value currently in the slot.
    pub fn current(&self) -> &str {
        todo!()
    }
    /// Change the temporary value (the original is still restored on drop).
    pub fn set(&mut self, s: &str) {
        todo!()
    }
}

impl Drop for Restore<'_> {
    fn drop(&mut self) {
        todo!()
    }
}

pub struct Depth<'a> {
    counter: &'a mut usize,
}

impl<'a> Depth<'a> {
    pub fn enter(counter: &'a mut usize) -> Self {
        todo!()
    }
    pub fn level(&self) -> usize {
        todo!()
    }
    /// A nested guard. `&mut *self.counter` is a *reborrow*: a new, shorter-lived
    /// `&mut usize` derived from ours. Our own `counter` is frozen until it ends.
    pub fn nest(&mut self) -> Depth<'_> {
        todo!()
    }
}

impl Drop for Depth<'_> {
    fn drop(&mut self) {
        todo!()
    }
}

pub struct Transaction<'a> {
    log: &'a mut Vec<i32>,
    original_len: usize,
    committed: bool,
}

impl<'a> Transaction<'a> {
    pub fn begin(log: &'a mut Vec<i32>) -> Self {
        todo!()
    }
    pub fn push(&mut self, x: i32) {
        todo!()
    }
    /// Values pushed so far in this transaction.
    pub fn pending(&self) -> &[i32] {
        todo!()
    }
    /// Keep the changes. Consumes the transaction: calling `push` afterwards is a
    /// compile error (use of moved value), not a runtime bug.
    pub fn commit(mut self) {
        todo!()
    }
}

impl Drop for Transaction<'_> {
    fn drop(&mut self) {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_puts_original_back_at_scope_end() {
        let mut mode = String::from("normal");
        {
            let mut g = Restore::new(&mut mode, "debug".into());
            assert_eq!(g.current(), "debug");
            g.set("trace");
            assert_eq!(g.current(), "trace");
            // `mode` can't be read here: it's mutably borrowed by `g`.
        }
        assert_eq!(mode, "normal");
    }

    #[test]
    fn restore_explicit_drop() {
        let mut s = String::from("a");
        let g = Restore::new(&mut s, "b".into());
        drop(g);
        assert_eq!(s, "a");
    }

    #[test]
    fn restore_guards_on_different_slots_are_independent() {
        let mut s = String::from("0");
        {
            let mut outer = Restore::new(&mut s, "1".into());
            {
                let mut inner_slot = String::from("x");
                let inner = Restore::new(&mut inner_slot, "y".into());
                assert_eq!(inner.current(), "y");
                outer.set("2");
            }
            assert_eq!(outer.current(), "2");
        }
        assert_eq!(s, "0");
    }

    #[test]
    fn depth_counts_nesting() {
        let mut depth = 0;
        {
            let mut d1 = Depth::enter(&mut depth);
            assert_eq!(d1.level(), 1);
            {
                let mut d2 = d1.nest();
                assert_eq!(d2.level(), 2);
                {
                    let d3 = d2.nest();
                    assert_eq!(d3.level(), 3);
                }
                assert_eq!(d2.level(), 2);
            }
            assert_eq!(d1.level(), 1);
        }
        assert_eq!(depth, 0);
    }

    #[test]
    fn transaction_rolls_back_by_default() {
        let mut log = vec![1, 2];
        {
            let mut tx = Transaction::begin(&mut log);
            tx.push(3);
            tx.push(4);
            assert_eq!(tx.pending(), &[3, 4]);
        }
        assert_eq!(log, [1, 2]);
    }

    #[test]
    fn transaction_commit_keeps_changes() {
        let mut log = vec![1];
        let mut tx = Transaction::begin(&mut log);
        tx.push(2);
        tx.commit();
        assert_eq!(log, [1, 2]);
    }

    #[test]
    fn transaction_rolls_back_on_panic() {
        let mut log = vec![0];
        let mut reached_panic = false;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut tx = Transaction::begin(&mut log);
            tx.push(99);
            assert_eq!(tx.pending(), [99]);
            reached_panic = true;
            panic!("boom"); // unwinding runs Drop
        }));
        assert!(result.is_err());
        assert!(reached_panic, "the closure panicked before the deliberate panic");
        assert_eq!(log, [0]);
    }
}
