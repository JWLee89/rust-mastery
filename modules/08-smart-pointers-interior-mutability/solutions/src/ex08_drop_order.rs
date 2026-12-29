//! # ex08 — Drop order, `mem::drop`, `ManuallyDrop`, and a scope guard
//!
//! **Difficulty:** ★★
//!
//! **Goal:** predict exactly when destructors run, then build a `Defer` scope guard
//! (run a closure at scope exit unless it was cancelled), the RAII trick behind
//! `scopeguard`, lock guards and transaction rollbacks.
//!
//! **Concepts:** locals drop in *reverse* declaration order; struct fields, tuple elements
//! and `Vec` elements drop in *forward* order; a value moved away is not dropped at its old
//! scope; `mem::drop(x)` is just `fn drop<T>(_x: T) {}`; `ManuallyDrop<T>` suppresses the
//! destructor; `let _ = expr` drops a temporary immediately, `let _g = expr` keeps it.
//!
//! **Hints:**
//! 1. For each `predict_*` function, write the log you expect *before* running the tests.
//!    The matching `run_*` functions (already written) produce the real log.
//! 2. `Defer` holds `Option<F>`. `Drop::drop` does `if let Some(f) = self.f.take() { f() }`.
//!    `cancel(mut self)` sets `self.f = None` and lets `self` drop normally.
//!
//! **Run:** `cargo test -p m08-exercises ex08`

use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::rc::Rc;

pub type Log = Rc<RefCell<Vec<&'static str>>>;

/// Pushes its name into the shared log when dropped.
pub struct Noisy {
    name: &'static str,
    log: Log,
}

impl Noisy {
    pub fn new(name: &'static str, log: &Log) -> Self {
        Noisy { name, log: Rc::clone(log) }
    }
}

impl Drop for Noisy {
    fn drop(&mut self) {
        self.log.borrow_mut().push(self.name);
    }
}

pub struct Pair {
    pub first: Noisy,
    pub second: Noisy,
}

fn new_log() -> Log {
    Rc::new(RefCell::new(Vec::new()))
}

fn take_log(log: Log) -> Vec<&'static str> {
    log.borrow().clone()
}

// ---------- scenario 1: locals vs. fields vs. Vec elements ----------

pub fn run_basic() -> Vec<&'static str> {
    let log = new_log();
    {
        let _a = Noisy::new("a", &log);
        let _pair = Pair { first: Noisy::new("p.first", &log), second: Noisy::new("p.second", &log) };
        #[allow(clippy::useless_vec)] // we specifically want to show how a Vec drops its elements
        let _v = vec![Noisy::new("v0", &log), Noisy::new("v1", &log)];
        let _b = Noisy::new("b", &log);
    }
    take_log(log)
}

pub fn predict_basic() -> Vec<&'static str> {
    // Locals in reverse: b, then the Vec (elements front-to-back), then the pair (fields in
    // declaration order), then a.
    vec!["b", "v0", "v1", "p.first", "p.second", "a"]
}

// ---------- scenario 2: moves, mem::drop, `let _`, reassignment ----------

fn consume(_n: Noisy) {
    // `_n` is dropped at the end of this function.
}

pub fn run_moves() -> Vec<&'static str> {
    let log = new_log();
    {
        let a = Noisy::new("a", &log);
        let b = Noisy::new("b", &log);
        let _ = Noisy::new("underscore", &log); // `_` is not a binding: dropped right here
        let mut c = Noisy::new("c1", &log);
        consume(a); // dropped inside `consume`
        drop(b); // `mem::drop` (in the prelude) is the same thing
        c = Noisy::new("c2", &log); // the old value (c1) is dropped on assignment
        let _keep = c;
        log.borrow_mut().push("end of scope");
    }
    take_log(log)
}

pub fn predict_moves() -> Vec<&'static str> {
    vec!["underscore", "a", "b", "c1", "end of scope", "c2"]
}

// ---------- scenario 3: ManuallyDrop and Box ----------

pub fn run_manual() -> Vec<&'static str> {
    let log = new_log();
    {
        let _boxed = Box::new(Noisy::new("boxed", &log));
        let mut md = ManuallyDrop::new(Noisy::new("manual-dropped", &log));
        let _leaky = ManuallyDrop::new(Noisy::new("never", &log));
        let _x = Noisy::new("x", &log);
        // SAFETY: `md` is never used again after this call, and it is not dropped twice
        // (ManuallyDrop won't drop it automatically).
        unsafe { ManuallyDrop::drop(&mut md) };
    }
    take_log(log)
}

pub fn predict_manual() -> Vec<&'static str> {
    // md is dropped explicitly first. At scope end: x, then (leaky: nothing), then boxed.
    // "never" leaks: its destructor never runs, and its Rc<Log> clone leaks with it.
    vec!["manual-dropped", "x", "boxed"]
}

// ---------- scope guard ----------

/// Runs `f` when dropped, unless `cancel` was called.
pub struct Defer<F: FnOnce()> {
    f: Option<F>,
}

impl<F: FnOnce()> Defer<F> {
    pub fn new(f: F) -> Self {
        Defer { f: Some(f) }
    }

    /// Disarms the guard: `f` will never run.
    pub fn cancel(mut self) {
        // `Drop` types can't be destructured by move (E0509), so we empty the Option instead
        // and let `self` drop normally. Its `drop` then finds `None`.
        self.f = None;
    }
}

impl<F: FnOnce()> Drop for Defer<F> {
    fn drop(&mut self) {
        // `drop` gets `&mut self`, but `FnOnce` must be called by value: `Option::take`
        // moves it out and leaves `None`.
        if let Some(f) = self.f.take() {
            f();
        }
    }
}

/// Simulates a transaction: pushes "begin", arms a rollback guard, does the work, and cancels
/// the guard only if `fail` is false. Returns the log.
pub fn transaction(fail: bool) -> Vec<&'static str> {
    let log = new_log();
    {
        log.borrow_mut().push("begin");
        let l = Rc::clone(&log);
        let guard = Defer::new(move || l.borrow_mut().push("rollback"));
        log.borrow_mut().push("work");
        if !fail {
            guard.cancel();
            log.borrow_mut().push("commit");
        }
        // on failure, `guard` drops here and rolls back
    }
    take_log(log)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_order() {
        assert_eq!(predict_basic(), run_basic());
    }

    #[test]
    fn moves_order() {
        assert_eq!(predict_moves(), run_moves());
    }

    #[test]
    fn manual_order() {
        assert_eq!(predict_manual(), run_manual());
    }

    #[test]
    fn defer_runs_on_scope_exit() {
        let hit = std::cell::Cell::new(0);
        {
            let _g = Defer::new(|| hit.set(hit.get() + 1));
            assert_eq!(hit.get(), 0);
        }
        assert_eq!(hit.get(), 1);
    }

    #[test]
    fn defer_cancel() {
        let hit = std::cell::Cell::new(false);
        let g = Defer::new(|| hit.set(true));
        g.cancel();
        assert!(!hit.get());
    }

    #[test]
    fn defer_runs_during_panic_unwind() {
        let hit = std::cell::Cell::new(false);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _g = Defer::new(|| hit.set(true));
            panic!("boom");
        }));
        assert!(r.is_err());
        assert!(hit.get(), "destructors run while unwinding");
    }

    #[test]
    fn transaction_paths() {
        assert_eq!(transaction(false), ["begin", "work", "commit"]);
        assert_eq!(transaction(true), ["begin", "work", "rollback"]);
    }
}
