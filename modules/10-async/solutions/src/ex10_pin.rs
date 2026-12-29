//! # ex10 — Pin and Unpin in practice
//!
//! **Difficulty:** ★★
//!
//! **Goal:** get fluent with the three everyday ways to obtain a `Pin<&mut F>` for polling:
//! `Pin::new` (only for `Unpin`), `pin!` (stack, `!Unpin` OK, can't escape the scope), and
//! `Box::pin` (heap, `!Unpin` OK, can be stored/returned). Plus one predict-the-answer function
//! about which types are `Unpin`.
//!
//! **Concepts:** `Unpin` auto trait, `PhantomPinned`, `Pin<Box<T>>: Unpin` for any `T`,
//! `Pin::as_mut` reborrowing, type-erased `Pin<Box<dyn Future>>`.
//!
//! **Hints (progressive):**
//! 1. `unpin_answers`: for each type, ask "does it (transitively) contain `PhantomPinned` or a
//!    compiler-generated async state machine?" A `Pin<Box<..>>` is just a pointer: moving the
//!    box doesn't move the pointee, so it is always `Unpin`.
//! 2. `run_pinned`: `let mut fut = pin!(fut);` then loop `fut.as_mut().poll(&mut cx)`.
//! 3. `boxed`: `Box::pin(fut)` coerces to `Pin<Box<dyn Future<Output = T>>>` (unsized coercion).
//! 4. `poll_all_once`: iterate with `iter_mut()`; each element is a `Pin<Box<dyn ..>>`; call
//!    `.as_mut().poll(cx)`.
//!
//! **Run:** `cargo test -p m10-exercises ex10`

use std::future::Future;
use std::marker::PhantomPinned;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

/// A type that opts out of `Unpin`.
pub struct Pinned {
    pub data: u32,
    _pin: PhantomPinned,
}

/// Which of these types implement `Unpin`? Return, in order:
/// `[u64, String, Pinned, <the type of an `async {}` block>, Pin<Box<Pinned>>, Box<Pinned>]`.
pub fn unpin_answers() -> [bool; 6] {
    // u64, String: plain data → Unpin. `Pinned`: PhantomPinned → !Unpin.
    // async block: the compiler makes every async state machine !Unpin (it MAY be
    // self-referential). `Pin<Box<_>>` and `Box<_>` are pointers: `Box<T>: Unpin` for all T.
    [true, true, false, false, true, true]
}

/// Drives any future (even `!Unpin`) to completion by pinning it on the stack, busy-polling with
/// a no-op waker. Returns the output and the number of polls.
pub fn run_pinned<F: Future>(fut: F) -> (F::Output, u32) {
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    let mut polls = 0;
    loop {
        polls += 1;
        if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
            return (out, polls);
        }
    }
}

/// Type-erases a future onto the heap so differently-typed futures can live in one `Vec`.
pub fn boxed<F>(fut: F) -> Pin<Box<dyn Future<Output = F::Output>>>
where
    F: Future + 'static,
{
    Box::pin(fut)
}

/// Polls each future once; returns the outputs of those that completed, in order, and
/// REMOVES them from the vector (pending ones stay for later).
pub fn poll_all_once<T>(futs: &mut Vec<Pin<Box<dyn Future<Output = T>>>>) -> Vec<T> {
    let mut cx = Context::from_waker(Waker::noop());
    let mut done = Vec::new();
    futs.retain_mut(|f| match f.as_mut().poll(&mut cx) {
        Poll::Ready(v) => {
            done.push(v);
            false
        }
        Poll::Pending => true,
    });
    done
}

impl Pinned {
    pub fn new(data: u32) -> Self {
        Pinned {
            data,
            _pin: PhantomPinned,
        }
    }

    /// Reading through a `Pin<&Self>` is always fine: pinning restricts MOVING, not reading.
    pub fn read(self: Pin<&Self>) -> u32 {
        self.data
    }

    /// Mutating a non-structural field of a `!Unpin` type through `Pin<&mut Self>` needs
    /// `get_unchecked_mut` (unsafe, Module 11) — or a field type designed for it, such as `Cell`.
    /// Here we just return a doubled copy instead of mutating.
    pub fn doubled(self: Pin<&mut Self>) -> u32 {
        self.data * 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The expected answers are computed by the compiler, not spelled out, so reading this test
    // doesn't give the quiz away. Trick ("autoref specialization"): an inherent method wins over
    // a trait method of the same name, but the inherent impl only exists when `T: Unpin`;
    // otherwise method resolution falls back to the trait's default, which returns `false`.
    // The field only carries the type `T`; it is never read.
    struct Probe<'a, T>(#[allow(dead_code)] &'a T);
    trait NotUnpinFallback {
        fn is_unpin(&self) -> bool {
            false
        }
    }
    impl<T> NotUnpinFallback for Probe<'_, T> {}
    impl<T: Unpin> Probe<'_, T> {
        fn is_unpin(&self) -> bool {
            true
        }
    }

    #[test]
    fn unpin_quiz() {
        let (a, b, c, d) = (0u64, String::new(), Pinned::new(0), async {});
        let (e, f) = (Box::pin(Pinned::new(0)), Box::new(Pinned::new(0)));
        let truth = [
            Probe(&a).is_unpin(),
            Probe(&b).is_unpin(),
            Probe(&c).is_unpin(),
            Probe(&d).is_unpin(),
            Probe(&e).is_unpin(),
            Probe(&f).is_unpin(),
        ];
        assert_eq!(unpin_answers(), truth);
    }

    #[test]
    fn run_pinned_drives_async_block() {
        let fut = async {
            let mut total = 0;
            for i in 1..=3 {
                total += std::future::ready(i).await;
            }
            total
        };
        assert_eq!(run_pinned(fut), (6, 1));
    }

    #[test]
    fn run_pinned_counts_pending_polls() {
        struct TwoPendings(u8);
        impl Future for TwoPendings {
            type Output = &'static str;
            fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
                if self.0 == 2 {
                    Poll::Ready("ok")
                } else {
                    self.0 += 1;
                    cx.waker().wake_by_ref();
                    Poll::Pending
                }
            }
        }
        assert_eq!(run_pinned(TwoPendings(0)), ("ok", 3));
    }

    #[test]
    fn boxed_futures_of_different_types_in_one_vec() {
        let mut v: Vec<Pin<Box<dyn Future<Output = String>>>> = vec![
            boxed(async { "a".to_string() }),
            boxed(std::future::ready("b".to_string())),
            boxed(std::future::pending()),
        ];
        let done = poll_all_once(&mut v);
        assert_eq!(done, ["a", "b"]);
        assert_eq!(v.len(), 1, "the pending future stays");
        assert!(poll_all_once(&mut v).is_empty());
        assert_eq!(v.len(), 1);
    }

    #[test]
    fn pinned_methods() {
        let p = pin!(Pinned::new(21));
        assert_eq!(p.as_ref().read(), 21);
        let mut b = Box::pin(Pinned::new(5));
        assert_eq!(b.as_mut().doubled(), 10);
        assert_eq!(b.as_ref().read(), 5);
    }
}
