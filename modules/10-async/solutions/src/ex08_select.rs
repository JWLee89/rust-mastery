//! # ex08 — `select2` and `race`: first one wins, the loser is cancelled (or handed back)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** `select2(a, b)` polls `a` then `b` (left-biased) and completes as soon as EITHER is
//! ready. It hands the *unfinished* future back to the caller, who decides whether to keep
//! driving it or drop it. `race(a, b)` is the convenience wrapper that drops the loser.
//!
//! **Concepts:** select semantics, bias/fairness, cancellation = `drop`, why returning the loser
//! matters (e.g. "keep the in-flight request, but also handle a timeout"), `Option::take` to move
//! out of `&mut self` once.
//!
//! **Hints (progressive):**
//! 1. Store `inner: Option<(A, B)>`. On completion, `take()` it so the futures can be moved out.
//! 2. Poll `a` first. If it's ready, return `Either::Left((out, b))`.
//! 3. `race` can be an `async fn` that awaits `select2` and lets the loser fall out of scope.
//!    The loser's `Drop` runs right there: that IS cancellation in Rust.
//!
//! **Run:** `cargo test -p m10-exercises ex08`

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

/// One of two values.
#[derive(Debug, PartialEq, Eq)]
pub enum Either<L, R> {
    Left(L),
    Right(R),
}

/// Future returned by [`select2`].
#[derive(Debug)]
pub struct Select2<A, B> {
    inner: Option<(A, B)>,
}

/// Waits for the first of `a` and `b`; returns its output plus the other, unfinished future.
/// If both are ready on the same poll, `a` wins (left bias).
pub fn select2<A, B>(a: A, b: B) -> Select2<A, B>
where
    A: Future + Unpin,
    B: Future + Unpin,
{
    Select2 {
        inner: Some((a, b)),
    }
}

impl<A, B> Future for Select2<A, B>
where
    A: Future + Unpin,
    B: Future + Unpin,
{
    type Output = Either<(A::Output, B), (A, B::Output)>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        // `Select2<A, B>` is `Unpin` because `A` and `B` are, so `self.inner` is reachable.
        let (a, b) = self
            .inner
            .as_mut()
            .expect("select2 polled after completion");
        if let Poll::Ready(out) = Pin::new(a).poll(cx) {
            let (_, b) = self.inner.take().unwrap();
            return Poll::Ready(Either::Left((out, b)));
        }
        if let Poll::Ready(out) = Pin::new(b).poll(cx) {
            let (a, _) = self.inner.take().unwrap();
            return Poll::Ready(Either::Right((a, out)));
        }
        Poll::Pending
    }
}

/// Like `select2`, but drops (cancels) the loser and returns only the winner's output.
pub async fn race<A, B>(a: A, b: B) -> Either<A::Output, B::Output>
where
    A: Future + Unpin,
    B: Future + Unpin,
{
    match select2(a, b).await {
        // `_loser` is dropped at the end of the arm: its destructor runs NOW.
        Either::Left((out, _loser)) => Either::Left(out),
        Either::Right((_loser, out)) => Either::Right(out),
    }
}

// Alternative approaches: always-left bias can starve `b` inside a loop if `a` is frequently
// ready. tokio's `select!` picks a random starting branch by default (`biased;` opts out).

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::pin::pin;
    use std::rc::Rc;
    use std::task::Waker;

    struct After {
        n: u32,
        value: &'static str,
        dropped: Rc<Cell<bool>>,
    }
    fn after(n: u32, value: &'static str) -> (After, Rc<Cell<bool>>) {
        let dropped = Rc::new(Cell::new(false));
        (
            After {
                n,
                value,
                dropped: dropped.clone(),
            },
            dropped,
        )
    }
    impl Future for After {
        type Output = &'static str;
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            if self.n == 0 {
                Poll::Ready(self.value)
            } else {
                self.n -= 1;
                cx.waker().wake_by_ref();
                Poll::Pending
            }
        }
    }
    impl Drop for After {
        fn drop(&mut self) {
            self.dropped.set(true);
        }
    }

    fn drive<F: Future>(fut: F) -> F::Output {
        let mut fut = pin!(fut);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }

    #[test]
    fn faster_right_wins_and_left_is_returned() {
        let (slow, _) = after(5, "slow");
        let (fast, _) = after(1, "fast");
        match drive(select2(slow, fast)) {
            Either::Right((rest, out)) => {
                assert_eq!(out, "fast");
                // The loser is still alive and can be resumed where it left off.
                assert_eq!(drive(rest), "slow");
            }
            Either::Left(_) => panic!("left should not win"),
        }
    }

    #[test]
    fn faster_left_wins() {
        let (a, _) = after(0, "a");
        let (b, _) = after(3, "b");
        assert!(matches!(drive(select2(a, b)), Either::Left(("a", _))));
    }

    #[test]
    fn tie_goes_left() {
        let (a, _) = after(2, "a");
        let (b, _) = after(2, "b");
        assert!(matches!(drive(select2(a, b)), Either::Left(("a", _))));
    }

    #[test]
    fn loser_is_partially_progressed() {
        let (a, _) = after(10, "a");
        let (b, _) = after(3, "b");
        if let Either::Right((rest, _)) = drive(select2(a, b)) {
            // `a` was polled 4 times alongside `b` (3 Pending + the winning poll).
            assert_eq!(rest.n, 6);
        } else {
            panic!("b should win");
        }
    }

    #[test]
    fn race_drops_the_loser_immediately() {
        let (a, a_dropped) = after(1, "a");
        let (b, b_dropped) = after(100, "b");
        assert_eq!(drive(race(a, b)), Either::Left("a"));
        assert!(a_dropped.get());
        assert!(b_dropped.get(), "the loser must be cancelled (dropped)");
    }

    #[test]
    fn select_with_never_acts_like_identity() {
        let (a, _) = after(3, "a");
        let out = drive(race(a, std::future::pending::<()>()));
        assert_eq!(out, Either::Left("a"));
    }

    #[test]
    fn race_async_blocks_via_box_pin() {
        let a = Box::pin(async {
            let (x, _) = after(4, "x");
            x.await
        });
        let b = Box::pin(async { 7 });
        assert_eq!(drive(race(a, b)), Either::Right(7));
    }
}
