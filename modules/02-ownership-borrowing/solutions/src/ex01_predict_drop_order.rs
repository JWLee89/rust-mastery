//! # ex01 — Predict the drop order ★
//!
//! **Goal:** build an exact mental model of *when* values are destroyed.
//! Each `run_*` function below executes a small scenario and returns a log
//! of events (drops and explicit `mark`s). Your job: fill in each
//! `predict_*` function with the log you expect — **without running it first**.
//! Write your prediction, then run the test, then explain any miss to yourself.
//!
//! **Concepts:** scope-based destruction, reverse declaration order, shadowing
//! (does NOT drop), reassignment (drops the old value immediately), `let _ =`
//! vs `let _x =`, moves into functions, struct field drop order, temporaries,
//! drop flags for conditional moves, `std::mem::replace`.
//!
//! **Hints (progressive):**
//! 1. Locals are dropped in *reverse* order of declaration at the end of their scope.
//! 2. `let _ = expr;` does not bind — a fresh temporary is dropped at the end of the statement.
//! 3. Struct fields drop in *declaration* order (top to bottom), regardless of the
//!    order you wrote them in the struct literal.
//! 4. A moved-from variable is not dropped at scope end — the new owner is responsible.
//!
//! Run: `cargo test -p m02-exercises ex01`
//!
//! (The `Log` type uses `RefCell`, which is taught in module 08. You only need to
//! know that `log.borrow_mut().push(..)` appends to a shared list.)

use std::cell::RefCell;

pub type Log = RefCell<Vec<&'static str>>;

/// A value that records its own destruction in a shared log.
pub struct Noisy<'a> {
    name: &'static str,
    log: &'a Log,
}

impl<'a> Noisy<'a> {
    pub fn new(name: &'static str, log: &'a Log) -> Self {
        Noisy { name, log }
    }
    pub fn name_len(&self) -> usize {
        self.name.len()
    }
}

impl Drop for Noisy<'_> {
    fn drop(&mut self) {
        self.log.borrow_mut().push(self.name);
    }
}

fn mark(log: &Log, event: &'static str) {
    log.borrow_mut().push(event);
}

fn consume(_n: Noisy<'_>) {
    // `_n` is owned by this function; it is dropped when the function returns.
}

// ---------------------------------------------------------------- scenarios

pub fn run_locals() -> Vec<&'static str> {
    let log = Log::default();
    {
        let _a = Noisy::new("a", &log);
        let _b = Noisy::new("b", &log);
        let _c = Noisy::new("c", &log);
        mark(&log, "end of scope");
    }
    log.into_inner()
}

pub fn run_shadowing() -> Vec<&'static str> {
    let log = Log::default();
    {
        let x = Noisy::new("x1", &log);
        let _ = x.name_len();
        let x = Noisy::new("x2", &log);
        let _ = x.name_len();
        mark(&log, "shadowed");
    }
    log.into_inner()
}

pub fn run_move_into_fn() -> Vec<&'static str> {
    let log = Log::default();
    {
        let a = Noisy::new("a", &log);
        let _b = Noisy::new("b", &log);
        consume(a);
        mark(&log, "after consume");
    }
    log.into_inner()
}

pub fn run_reassign() -> Vec<&'static str> {
    let log = Log::default();
    {
        let mut slot = Noisy::new("first", &log);
        let _ = slot.name_len();
        slot = Noisy::new("second", &log);
        mark(&log, "reassigned");
        let _ = slot.name_len();
    }
    log.into_inner()
}

pub fn run_underscore() -> Vec<&'static str> {
    let log = Log::default();
    {
        let _ = Noisy::new("underscore", &log);
        let _kept = Noisy::new("kept", &log);
        mark(&log, "end of scope");
    }
    log.into_inner()
}

pub struct Pair<'a> {
    pub first: Noisy<'a>,
    pub second: Noisy<'a>,
}

pub fn run_struct_fields() -> Vec<&'static str> {
    let log = Log::default();
    {
        // Note the literal lists `second` before `first`.
        let _p = Pair {
            second: Noisy::new("second", &log),
            first: Noisy::new("first", &log),
        };
        mark(&log, "built");
    }
    log.into_inner()
}

pub fn run_mem_replace() -> Vec<&'static str> {
    let log = Log::default();
    {
        let mut slot = Noisy::new("old", &log);
        let old = std::mem::replace(&mut slot, Noisy::new("new", &log));
        mark(&log, "replaced");
        drop(old);
        mark(&log, "dropped old");
        let _ = slot.name_len();
    }
    log.into_inner()
}

pub fn run_temporary() -> Vec<&'static str> {
    let log = Log::default();
    {
        let len = Noisy::new("temp", &log).name_len();
        mark(&log, "after statement");
        assert_eq!(len, 4);
    }
    log.into_inner()
}

pub fn run_vec() -> Vec<&'static str> {
    let log = Log::default();
    {
        let mut v = vec![
            Noisy::new("v0", &log),
            Noisy::new("v1", &log),
            Noisy::new("v2", &log),
        ];
        v.remove(1);
        mark(&log, "removed");
    }
    log.into_inner()
}

pub fn run_conditional_move(flag: bool) -> Vec<&'static str> {
    let log = Log::default();
    {
        let a = Noisy::new("a", &log);
        let _b = Noisy::new("b", &log);
        if flag {
            consume(a);
        }
        mark(&log, "end of scope");
    }
    log.into_inner()
}

// -------------------------------------------------------------- predictions
// Locals drop in reverse declaration order, after everything else in the scope.
pub fn predict_locals() -> Vec<&'static str> {
    vec!["end of scope", "c", "b", "a"]
}

// Shadowing introduces a *new* binding; the old one is still alive (just
// unnameable) until the end of the scope. So nothing drops at the shadow point.
pub fn predict_shadowing() -> Vec<&'static str> {
    vec!["shadowed", "x2", "x1"]
}

// `a` moved into `consume` and died when `consume` returned. Its drop flag is
// cleared, so it is NOT dropped again at scope end.
pub fn predict_move_into_fn() -> Vec<&'static str> {
    vec!["a", "after consume", "b"]
}

// Assigning to an initialized place drops the previous value first.
pub fn predict_reassign() -> Vec<&'static str> {
    vec!["first", "reassigned", "second"]
}

// `let _ = <temporary>` never binds, so the temporary dies at the `;`.
pub fn predict_underscore() -> Vec<&'static str> {
    vec!["underscore", "end of scope", "kept"]
}

// Fields drop in declaration order (first, second), not literal order.
pub fn predict_struct_fields() -> Vec<&'static str> {
    vec!["built", "first", "second"]
}

// `mem::replace` drops nothing: it hands the old value back to you.
pub fn predict_mem_replace() -> Vec<&'static str> {
    vec!["replaced", "old", "dropped old", "new"]
}

// Temporaries live until the end of the enclosing statement.
pub fn predict_temporary() -> Vec<&'static str> {
    vec!["temp", "after statement"]
}

// `remove` returns the element; discarding it drops it immediately. Vec drops
// its remaining elements front to back.
pub fn predict_vec() -> Vec<&'static str> {
    vec!["v1", "removed", "v0", "v2"]
}

// Conditional move => runtime drop flag decides whether `a` drops at scope end.
pub fn predict_conditional_move(flag: bool) -> Vec<&'static str> {
    if flag {
        vec!["a", "end of scope", "b"]
    } else {
        vec!["end of scope", "b", "a"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locals_drop_in_reverse() {
        assert_eq!(run_locals(), predict_locals());
    }
    #[test]
    fn shadowing_does_not_drop() {
        assert_eq!(run_shadowing(), predict_shadowing());
    }
    #[test]
    fn moved_value_dropped_by_new_owner() {
        assert_eq!(run_move_into_fn(), predict_move_into_fn());
    }
    #[test]
    fn reassignment_drops_old_value() {
        assert_eq!(run_reassign(), predict_reassign());
    }
    #[test]
    fn underscore_pattern_drops_immediately() {
        assert_eq!(run_underscore(), predict_underscore());
    }
    #[test]
    fn struct_fields_drop_in_declaration_order() {
        assert_eq!(run_struct_fields(), predict_struct_fields());
    }
    #[test]
    fn mem_replace_returns_old_value() {
        assert_eq!(run_mem_replace(), predict_mem_replace());
    }
    #[test]
    fn temporaries_die_at_end_of_statement() {
        assert_eq!(run_temporary(), predict_temporary());
    }
    #[test]
    fn vec_remove_and_vec_drop() {
        assert_eq!(run_vec(), predict_vec());
    }
    #[test]
    fn conditional_move_uses_drop_flag() {
        assert_eq!(run_conditional_move(true), predict_conditional_move(true));
        assert_eq!(run_conditional_move(false), predict_conditional_move(false));
    }
}
