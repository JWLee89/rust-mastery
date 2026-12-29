//! # ex07 — `join2` and `join_all`: concurrency without threads
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** implement `join2(a, b)`, a future that polls BOTH children each time it is polled
//! and completes with `(a_out, b_out)` once both are done; then `join_all(vec)` for N futures,
//! returning outputs in input order. Children must never be polled again after they complete.
//!
//! ```text
//!   Join2 { a: MaybeDone<A>, b: MaybeDone<B> }
//!   poll ─► a Pending?  poll it  ─┐
//!           b Pending?  poll it  ─┤  both Done? ─► take outputs ─► Ready((oa, ob))
//!                                 └─ otherwise  ─► Pending (children registered the waker)
//! ```
//!
//! **Concepts:** concurrency (interleaving on ONE thread) vs parallelism, sharing one `Context`
//! with several children, "MaybeDone" bookkeeping, `Unpin` bounds as a simple alternative to
//! unsafe pin projection, why a manual `impl Unpin` is sound.
//!
//! **Hints (progressive):**
//! 1. `enum MaybeDone<F: Future> { Pending(F), Done(F::Output), Taken }` (provided).
//! 2. Requiring `A: Future + Unpin` lets you call `Pin::new(&mut fut).poll(cx)`. Callers with
//!    `!Unpin` futures (async blocks) wrap them: `join2(Box::pin(a), pin!(b))`.
//! 3. `Join2` contains `A::Output`, which might be `!Unpin`; we never pin outputs, so write
//!    `impl<A: Future + Unpin, B: Future + Unpin> Unpin for Join2<A, B> {}`.
//! 4. `std::mem::replace(slot, MaybeDone::Taken)` moves an output out of a `&mut MaybeDone`.
//!
//! **Run:** `cargo test -p m10-exercises ex07`

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

/// Bookkeeping for one child future (provided).
#[derive(Debug)]
pub enum MaybeDone<F: Future> {
    Pending(F),
    Done(F::Output),
    Taken,
}

impl<F: Future + Unpin> MaybeDone<F> {
    /// Polls the child if still pending. Returns `true` if the output is now available.
    fn poll_child(&mut self, cx: &mut Context<'_>) -> bool {
        match self {
            MaybeDone::Pending(fut) => match Pin::new(fut).poll(cx) {
                Poll::Ready(out) => {
                    *self = MaybeDone::Done(out);
                    true
                }
                Poll::Pending => false,
            },
            MaybeDone::Done(_) => true,
            MaybeDone::Taken => panic!("join polled after completion"),
        }
    }

    fn take(&mut self) -> F::Output {
        match std::mem::replace(self, MaybeDone::Taken) {
            MaybeDone::Done(out) => out,
            _ => unreachable!("take() called before the child completed"),
        }
    }
}

/// Future returned by [`join2`].
pub struct Join2<A: Future, B: Future> {
    a: MaybeDone<A>,
    b: MaybeDone<B>,
}

// SOUND: we only ever pin `A` and `B` through `Pin::new`, which requires them to be `Unpin`;
// outputs are never pinned. So moving a `Join2` never moves anything that is pinned.
impl<A: Future + Unpin, B: Future + Unpin> Unpin for Join2<A, B> {}

/// Runs `a` and `b` concurrently; completes with both outputs.
pub fn join2<A, B>(a: A, b: B) -> Join2<A, B>
where
    A: Future + Unpin,
    B: Future + Unpin,
{
    Join2 {
        a: MaybeDone::Pending(a),
        b: MaybeDone::Pending(b),
    }
}

impl<A, B> Future for Join2<A, B>
where
    A: Future + Unpin,
    B: Future + Unpin,
{
    type Output = (A::Output, B::Output);

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        // Poll BOTH even if `a` is still pending: each child must get a chance to register the
        // waker, otherwise `b` might never be woken. (Note: no `&&` short-circuit here!)
        let a_done = this.a.poll_child(cx);
        let b_done = this.b.poll_child(cx);
        if a_done && b_done {
            Poll::Ready((this.a.take(), this.b.take()))
        } else {
            Poll::Pending
        }
    }
}

/// Future returned by [`join_all`].
pub struct JoinAll<F: Future> {
    children: Vec<MaybeDone<F>>,
}

impl<F: Future + Unpin> Unpin for JoinAll<F> {}

/// Runs all futures concurrently; outputs are in the same order as the input.
pub fn join_all<F: Future + Unpin>(futures: Vec<F>) -> JoinAll<F> {
    JoinAll {
        children: futures.into_iter().map(MaybeDone::Pending).collect(),
    }
}

impl<F: Future + Unpin> Future for JoinAll<F> {
    type Output = Vec<F::Output>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        let mut all_done = true;
        for child in &mut this.children {
            // `&=` (not `&&=`, which doesn't exist) keeps polling every child.
            all_done &= child.poll_child(cx);
        }
        if all_done {
            Poll::Ready(this.children.iter_mut().map(MaybeDone::take).collect())
        } else {
            Poll::Pending
        }
    }
}

// Performance note: this `JoinAll` re-polls EVERY pending child on every wake-up: O(n) per
// wake, O(n^2) overall for n children that finish one by one. `futures::stream::FuturesUnordered`
// gives each child its own waker so only the woken ones are polled.

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::pin;
    use std::task::Waker;

    /// Ready after `n` Pendings; panics if polled after completion.
    struct Strict {
        n: u32,
        value: u32,
        done: bool,
    }
    fn strict(n: u32, value: u32) -> Strict {
        Strict {
            n,
            value,
            done: false,
        }
    }
    impl Future for Strict {
        type Output = u32;
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
            assert!(!self.done, "child polled after completion");
            if self.n == 0 {
                self.done = true;
                Poll::Ready(self.value)
            } else {
                self.n -= 1;
                cx.waker().wake_by_ref();
                Poll::Pending
            }
        }
    }

    fn drive<F: Future>(fut: F) -> (F::Output, usize) {
        let mut fut = pin!(fut);
        let mut cx = Context::from_waker(Waker::noop());
        let mut polls = 0;
        loop {
            polls += 1;
            if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
                return (v, polls);
            }
        }
    }

    #[test]
    fn both_ready_immediately() {
        assert_eq!(drive(join2(strict(0, 1), strict(0, 2))), ((1, 2), 1));
    }

    #[test]
    fn runs_concurrently_not_sequentially() {
        // Sequential would take 3 + 5 + 2 polls; concurrent takes max(3, 5) + 1.
        let ((a, b), polls) = drive(join2(strict(3, 10), strict(5, 20)));
        assert_eq!((a, b), (10, 20));
        assert_eq!(polls, 6);
    }

    #[test]
    fn never_polls_a_finished_child_again() {
        // `strict` panics if polled after completion; the faster child finishes first.
        let ((a, b), _) = drive(join2(strict(0, 1), strict(10, 2)));
        assert_eq!((a, b), (1, 2));
    }

    #[test]
    fn works_with_async_blocks_via_box_pin_and_pin_macro() {
        let a = Box::pin(async { strict(2, 3).await * 2 });
        let b = pin!(async { String::from("hi") });
        let ((x, s), _) = drive(join2(a, b));
        assert_eq!(x, 6);
        assert_eq!(s, "hi");
    }

    #[test]
    fn join2_is_awaitable_inside_async() {
        let fut = async {
            let (a, b) = join2(strict(1, 4), strict(2, 5)).await;
            a + b
        };
        assert_eq!(drive(fut).0, 9);
    }

    #[test]
    #[should_panic(expected = "after completion")]
    fn polling_join2_after_completion_panics() {
        let mut j = join2(strict(0, 1), strict(0, 2));
        let mut cx = Context::from_waker(Waker::noop());
        let _ = Pin::new(&mut j).poll(&mut cx);
        let _ = Pin::new(&mut j).poll(&mut cx);
    }

    #[test]
    fn join_all_preserves_input_order() {
        let futs = vec![strict(5, 0), strict(0, 1), strict(3, 2), strict(1, 3)];
        let (out, polls) = drive(join_all(futs));
        assert_eq!(out, vec![0, 1, 2, 3]);
        assert_eq!(polls, 6);
    }

    #[test]
    fn join_all_empty_is_ready_immediately() {
        let (out, polls) = drive(join_all(Vec::<Strict>::new()));
        assert!(out.is_empty());
        assert_eq!(polls, 1);
    }

    #[test]
    fn join_all_with_boxed_dyn_futures() {
        let futs: Vec<Pin<Box<dyn Future<Output = u32>>>> = vec![
            Box::pin(async { 1 }),
            Box::pin(strict(2, 2)),
            Box::pin(async { strict(1, 3).await }),
        ];
        assert_eq!(drive(join_all(futs)).0, vec![1, 2, 3]);
    }
}
