//! # ex10 — RAII guards: a scope timer and a generic scope guard
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** "do X when this scope ends, no matter how it ends" (normal exit, early `return`,
//! `?`, or a panic unwinding) is what `Drop` is for. Build:
//!
//! 1. `Recorder` + `TimerGuard`: `let _t = recorder.time("db_query");` records the elapsed time
//!    under that label when `_t` is dropped. `cancel()` disarms the guard.
//! 2. `ScopeGuard<F: FnOnce()>`: `let g = defer(|| cleanup());` runs the closure on drop unless
//!    `g.dismiss()` was called.
//!
//! **Why `Recorder` uses interior mutability:** several timers can be alive at once (nested
//! scopes), and each holds `&Recorder`. Shared references can't mutate, and `&mut` can't be
//! shared, so the recording `Vec` lives in a `RefCell`. This is the *legitimate* use of interior
//! mutability: a shared handle that logically appends (like a logger), single-threaded. (For
//! threads you'd use `Mutex<Vec<..>>`.)
//!
//! **Concepts:** `Drop`, drop order (reverse declaration order), `let _ = ...` vs `let _g = ...`
//! (the former drops **immediately**!), `mem::forget` skips `Drop`, unwinding runs `Drop`,
//! `Option::take` to move a value out of `&mut self` in `drop`, `#[must_use]` on guard
//! constructors.
//!
//! **Hints (progressive):**
//! 1. `TimerGuard<'a> { recorder: &'a Recorder, label: String, start: Instant, armed: bool }`.
//! 2. `cancel(mut self)`: set `armed = false`; then `self` is dropped at the end of `cancel`, and
//!    `drop` sees `armed == false`.
//! 3. `ScopeGuard` stores `Option<F>`; `drop` does `if let Some(f) = self.f.take() { f() }`.
//!    `dismiss(mut self)` sets it to `None`.
//! 4. Keep `RefCell` borrows short: `self.entries.borrow_mut().push(..)` in one statement.
//!
//! **Run:** `cargo test -p m14-exercises ex10`

use std::cell::RefCell;
use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub struct Recorder {
    entries: RefCell<Vec<(String, Duration)>>,
}

impl Recorder {
    pub fn new() -> Self {
        Self::default()
    }

    /// `&self`: many guards can borrow the recorder at the same time.
    #[must_use = "the timer stops when the guard is dropped; bind it with `let _t = ...`"]
    pub fn time(&self, label: impl Into<String>) -> TimerGuard<'_> {
        TimerGuard {
            recorder: self,
            label: label.into(),
            start: Instant::now(),
            armed: true,
        }
    }

    /// Labels in the order they were *recorded* (i.e. the order the guards were dropped).
    pub fn labels(&self) -> Vec<String> {
        self.entries
            .borrow()
            .iter()
            .map(|(l, _)| l.clone())
            .collect()
    }

    /// Duration of the first entry with this label.
    pub fn duration_of(&self, label: &str) -> Option<Duration> {
        self.entries
            .borrow()
            .iter()
            .find(|(l, _)| l == label)
            .map(|&(_, d)| d)
    }

    pub fn len(&self) -> usize {
        self.entries.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Debug)]
pub struct TimerGuard<'a> {
    recorder: &'a Recorder,
    label: String,
    start: Instant,
    armed: bool,
}

impl TimerGuard<'_> {
    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    /// Consume the guard without recording.
    pub fn cancel(mut self) {
        self.armed = false;
        // `self` is dropped here; `drop` sees `armed == false`.
    }
}

impl Drop for TimerGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            // `mem::take` moves the label out instead of cloning: `self` is about to die anyway.
            let label = std::mem::take(&mut self.label);
            self.recorder
                .entries
                .borrow_mut()
                .push((label, self.start.elapsed()));
        }
    }
}

/// Runs `f` when dropped, unless dismissed. (The `scopeguard` crate is the production version.)
#[must_use = "the closure runs when the guard is dropped; `let _ = defer(..)` runs it immediately"]
pub struct ScopeGuard<F: FnOnce()> {
    f: Option<F>,
}

pub fn defer<F: FnOnce()>(f: F) -> ScopeGuard<F> {
    ScopeGuard { f: Some(f) }
}

impl<F: FnOnce()> ScopeGuard<F> {
    pub fn dismiss(mut self) {
        self.f = None;
    }
}

impl<F: FnOnce()> Drop for ScopeGuard<F> {
    fn drop(&mut self) {
        // `drop` only gets `&mut self`, but calling an `FnOnce` needs ownership.
        // `Option::take` is the standard way to move out of `&mut`.
        if let Some(f) = self.f.take() {
            f();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[test]
    fn records_on_drop() {
        let rec = Recorder::new();
        {
            let t = rec.time("work");
            assert_eq!(t.label(), "work");
            std::thread::sleep(Duration::from_millis(5));
            assert!(t.elapsed() >= Duration::from_millis(5));
            assert!(rec.is_empty(), "nothing recorded while the guard is alive");
        }
        assert_eq!(rec.labels(), ["work"]);
        assert!(rec.duration_of("work").unwrap() >= Duration::from_millis(5));
        assert_eq!(rec.duration_of("nope"), None);
    }

    #[test]
    fn nested_guards_record_inner_first() {
        let rec = Recorder::new();
        {
            let _outer = rec.time(String::from("outer"));
            {
                let _inner = rec.time("inner");
            }
            let _second = rec.time("second");
            // Locals drop in reverse declaration order: _second, then _outer.
        }
        assert_eq!(rec.labels(), ["inner", "second", "outer"]);
    }

    #[test]
    fn cancel_does_not_record() {
        let rec = Recorder::new();
        let t = rec.time("cancelled");
        t.cancel();
        assert!(rec.is_empty());
    }

    #[test]
    fn underscore_pattern_drops_immediately() {
        let rec = Recorder::new();
        #[allow(let_underscore_drop)]
        let _ = rec.time("instant"); // `_` is not a binding: the guard drops right here
        assert_eq!(rec.len(), 1, "`let _ =` drops immediately");
    }

    #[test]
    fn forget_skips_drop() {
        let rec = Recorder::new();
        std::mem::forget(rec.time("leaked"));
        assert!(
            rec.is_empty(),
            "mem::forget never runs Drop: guards are not a safety guarantee"
        );
    }

    #[test]
    fn panic_unwinding_still_records() {
        let rec = Recorder::new();
        let result = catch_unwind(AssertUnwindSafe(|| {
            let _t = rec.time("panicky");
            panic!("boom");
        }));
        assert!(result.is_err());
        assert_eq!(rec.labels(), ["panicky"]);
    }

    #[test]
    fn early_return_still_records() {
        fn work(rec: &Recorder, fail: bool) -> Result<u32, String> {
            let _t = rec.time(if fail { "failed" } else { "ok" });
            if fail {
                return Err("nope".into());
            }
            Ok(1)
        }
        let rec = Recorder::new();
        assert!(work(&rec, true).is_err());
        assert!(work(&rec, false).is_ok());
        assert_eq!(rec.labels(), ["failed", "ok"]);
    }

    #[test]
    fn defer_runs_at_scope_end() {
        let log = RefCell::new(Vec::new());
        {
            let _a = defer(|| log.borrow_mut().push("a"));
            let _b = defer(|| log.borrow_mut().push("b"));
            log.borrow_mut().push("body");
        }
        assert_eq!(*log.borrow(), ["body", "b", "a"]);
    }

    #[test]
    fn dismiss_cancels() {
        let ran = Cell::new(false);
        let g = defer(|| ran.set(true));
        g.dismiss();
        assert!(!ran.get());
    }

    #[test]
    fn defer_runs_on_panic() {
        let ran = Cell::new(false);
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let _g = defer(|| ran.set(true));
            panic!("boom");
        }));
        assert!(ran.get());
    }

    #[test]
    fn defer_accepts_move_closures() {
        let counter = std::rc::Rc::new(Cell::new(0));
        let c = std::rc::Rc::clone(&counter);
        drop(defer(move || c.set(c.get() + 1)));
        assert_eq!(counter.get(), 1);
    }
}
