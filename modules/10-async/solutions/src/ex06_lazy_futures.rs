//! # ex06 — Predict the output: futures are lazy, and dropping cancels
//!
//! **Difficulty:** ★ (predict-the-output)
//!
//! **Goal:** each `scenario_*` function below is provided and records events in a log.
//! WITHOUT running the tests first, fill in each `answer_*` function with the exact log you
//! expect. Then run the tests and explain every surprise to yourself.
//!
//! **Concepts:** an async fn body does not run until first polled; a future dropped before
//! being polled never runs at all; awaiting order (not creation order) decides execution order;
//! a plain `fn` returning `impl Future` can do eager work before building the future; dropping a
//! suspended future runs the destructors of its live locals (cancellation).
//!
//! **Hints:** read §3.3–3.4 of the README first. There is no trick beyond "nothing happens until
//! `poll`".
//!
//! **Run:** `cargo test -p m10-exercises ex06`

use std::cell::RefCell;
use std::future::Future;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

/// A shared, single-threaded event log.
pub type Log = RefCell<Vec<&'static str>>;

/// Busy-poll a future to completion (fine here: every future in this file self-wakes).
fn run<F: Future>(fut: F) -> F::Output {
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

/// Pending once (self-waking), then ready.
struct YieldOnce(bool);
impl Future for YieldOnce {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            Poll::Ready(())
        } else {
            self.0 = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

async fn step(log: &Log, name: &'static str) {
    log.borrow_mut().push(name);
}

/// Scenario 1: create a future, log, then run it.
pub fn scenario_lazy(log: &Log) {
    let fut = step(log, "inside");
    log.borrow_mut().push("created");
    run(fut);
    log.borrow_mut().push("after");
}

/// Scenario 2: create a future and drop it without polling.
pub fn scenario_dropped(log: &Log) {
    let fut = step(log, "inside");
    log.borrow_mut().push("created");
    drop(fut);
    log.borrow_mut().push("dropped");
}

/// Scenario 3: create `a` then `b`, but await `b` first.
pub fn scenario_await_order(log: &Log) {
    run(async {
        let a = step(log, "a");
        let b = step(log, "b");
        b.await;
        a.await;
    });
}

/// A plain fn returning a future: the body of the fn runs at call time.
fn eager_then_lazy(log: &Log) -> impl Future<Output = ()> + '_ {
    log.borrow_mut().push("eager");
    async move {
        log.borrow_mut().push("lazy");
    }
}

/// Scenario 4: call `eager_then_lazy`, log, then run.
pub fn scenario_eager_prefix(log: &Log) {
    let fut = eager_then_lazy(log);
    log.borrow_mut().push("called");
    run(fut);
}

/// Logs on drop.
struct Guard<'a>(&'a Log);
impl Drop for Guard<'_> {
    fn drop(&mut self) {
        self.0.borrow_mut().push("guard dropped");
    }
}

/// Scenario 5: poll a future once (it suspends mid-way), then drop it.
pub fn scenario_cancel(log: &Log) {
    let fut = async {
        let _g = Guard(log);
        log.borrow_mut().push("start");
        YieldOnce(false).await;
        log.borrow_mut().push("end");
    };
    let mut fut = Box::pin(fut);
    let mut cx = Context::from_waker(Waker::noop());
    let _ = fut.as_mut().poll(&mut cx);
    log.borrow_mut().push("polled once");
    drop(fut);
    log.borrow_mut().push("after drop");
}

/// Scenario 6: `join`-free sequential awaits inside an async block that is never awaited by
/// anyone but `run`; how many entries does the log have, and in what order?
pub fn scenario_nested(log: &Log) {
    let outer = async {
        log.borrow_mut().push("outer start");
        let inner = async {
            log.borrow_mut().push("inner");
        };
        log.borrow_mut().push("inner created");
        inner.await;
        log.borrow_mut().push("outer end");
    };
    log.borrow_mut().push("outer created");
    run(outer);
}

pub fn answer_lazy() -> Vec<&'static str> {
    // `step(..)` only captured its arguments; its body ran during `run`.
    vec!["created", "inside", "after"]
}

pub fn answer_dropped() -> Vec<&'static str> {
    // Never polled → body never ran. (rustc warns about unused futures: `unused_must_use`.)
    vec!["created", "dropped"]
}

pub fn answer_await_order() -> Vec<&'static str> {
    vec!["b", "a"]
}

pub fn answer_eager_prefix() -> Vec<&'static str> {
    // The plain-fn part ran immediately; only the `async move` block was deferred.
    vec!["eager", "called", "lazy"]
}

pub fn answer_cancel() -> Vec<&'static str> {
    // Dropping a suspended future drops its live locals (`_g`); "end" never happens.
    vec!["start", "polled once", "guard dropped", "after drop"]
}

pub fn answer_nested() -> Vec<&'static str> {
    vec!["outer created", "outer start", "inner created", "inner", "outer end"]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(scenario: fn(&Log), answer: Vec<&'static str>) {
        let log = Log::default();
        scenario(&log);
        assert_eq!(log.into_inner(), answer);
    }

    #[test]
    fn lazy() {
        check(scenario_lazy, answer_lazy());
    }

    #[test]
    fn dropped() {
        check(scenario_dropped, answer_dropped());
    }

    #[test]
    fn await_order() {
        check(scenario_await_order, answer_await_order());
    }

    #[test]
    fn eager_prefix() {
        check(scenario_eager_prefix, answer_eager_prefix());
    }

    #[test]
    fn cancel() {
        check(scenario_cancel, answer_cancel());
    }

    #[test]
    fn nested() {
        check(scenario_nested, answer_nested());
    }
}
