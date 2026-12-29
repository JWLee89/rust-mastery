//! # ex15 — `Stream`: the async iterator, from scratch
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** define a minimal `Stream` trait (the shape of `futures::Stream` and of std's
//! still-unstable `AsyncIterator`), implement a few streams and adapters, and a `next()` future
//! so that `while let Some(x) = s.next().await { .. }` works.
//!
//! ```text
//!   Iterator::next(&mut self)                      -> Option<Item>
//!   Future::poll(Pin<&mut Self>, cx)               -> Poll<Output>
//!   Stream::poll_next(Pin<&mut Self>, cx)          -> Poll<Option<Item>>
//!            Ready(Some(x)) = an item   Ready(None) = finished   Pending = not yet (wake arranged)
//! ```
//!
//! **Concepts:** `poll_next`, "Pending implies a wake was arranged" (again), a borrowing future
//! (`Next<'a, S>` holds `&'a mut S`), extension traits with a blanket impl (`StreamExt`),
//! adapter structs that wrap another stream (`Map<S, F>`), `Unpin` bounds instead of pin
//! projection.
//!
//! **Hints (progressive):**
//! 1. `Ticks`: fields `next`, `end`, `ready` (bool). Alternate: Pending (self-wake) before every
//!    item, like a socket that receives one message per I/O event.
//! 2. `Iter<I>`: always `Ready(self.iter.next())`. `Iter` is `Unpin` if `I` is; add `I: Unpin`.
//! 3. `Next::poll`: `Pin::new(&mut *self.stream).poll_next(cx)`; that requires `S: Unpin`.
//! 4. `Map::poll_next`: poll the inner stream and `.map(|opt| opt.map(&mut self.f))`. Because
//!    `Poll` and `Option` both have `map`, this is one line.
//! 5. `collect`: `let mut out = Vec::new(); while let Some(x) = s.next().await { out.push(x) }`.
//!
//! **Run:** `cargo test -p m10-exercises ex15`

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

/// An asynchronous sequence of values.
pub trait Stream {
    type Item;

    /// `Ready(Some(item))`, `Ready(None)` when exhausted, or `Pending` (after arranging a wake).
    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>>;
}

/// Convenience methods for every `Stream` (blanket impl below), like `futures::StreamExt`.
pub trait StreamExt: Stream {
    /// Future resolving to the next item.
    fn next(&mut self) -> Next<'_, Self>
    where
        Self: Unpin,
    {
        Next { stream: self }
    }

    /// Lazily transforms every item.
    fn map<B, F>(self, f: F) -> Map<Self, F>
    where
        Self: Sized,
        F: FnMut(Self::Item) -> B,
    {
        Map { stream: self, f }
    }
}

// Every Stream gets StreamExt for free. `?Sized` so `dyn Stream` gets it too.
impl<S: Stream + ?Sized> StreamExt for S {}

/// Future returned by [`StreamExt::next`].
pub struct Next<'a, S: ?Sized> {
    stream: &'a mut S,
}

impl<S: Stream + Unpin + ?Sized> Future for Next<'_, S> {
    type Output = Option<S::Item>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        // `Next` holds `&mut S`, which is always Unpin, so `self.stream` is reachable; `S: Unpin`
        // makes `Pin::new` on the stream legal.
        Pin::new(&mut *self.stream).poll_next(cx)
    }
}

/// Yields `start..end`, returning `Pending` (self-woken) before every item.
#[derive(Debug)]
pub struct Ticks {
    next: u32,
    end: u32,
    ready: bool,
}

/// Creates a [`Ticks`] stream.
pub fn ticks(start: u32, end: u32) -> Ticks {
    Ticks {
        next: start,
        end,
        ready: false,
    }
}

impl Stream for Ticks {
    type Item = u32;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<u32>> {
        if self.next >= self.end {
            // Exhausted streams keep returning `Ready(None)` here (a "fused" stream). The general
            // contract only promises that polling after `None` doesn't cause UB.
            return Poll::Ready(None);
        }
        if !self.ready {
            self.ready = true;
            cx.waker().wake_by_ref();
            return Poll::Pending;
        }
        self.ready = false;
        let item = self.next;
        self.next += 1;
        Poll::Ready(Some(item))
    }
}

/// Adapts any iterator into an always-ready stream (`futures::stream::iter`).
#[derive(Debug)]
pub struct Iter<I> {
    iter: I,
}

/// Creates an [`Iter`] stream.
pub fn iter<I: IntoIterator>(items: I) -> Iter<I::IntoIter> {
    Iter {
        iter: items.into_iter(),
    }
}

impl<I: Iterator + Unpin> Stream for Iter<I> {
    type Item = I::Item;

    fn poll_next(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Option<I::Item>> {
        // Never Pending, so no waker bookkeeping is needed.
        Poll::Ready(self.iter.next())
    }
}

/// Stream adapter returned by [`StreamExt::map`].
pub struct Map<S, F> {
    stream: S,
    f: F,
}

// `Map` is Unpin when `S` is (closures are Unpin unless they capture something !Unpin; we add
// `F: Unpin` too). With these bounds no unsafe pin projection is needed.
impl<S, F, B> Stream for Map<S, F>
where
    S: Stream + Unpin,
    F: FnMut(S::Item) -> B + Unpin,
{
    type Item = B;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<B>> {
        let this = &mut *self;
        // Poll::map then Option::map: Pending stays Pending, None stays None.
        Pin::new(&mut this.stream)
            .poll_next(cx)
            .map(|opt| opt.map(&mut this.f))
    }
}

/// Drains a stream into a `Vec`.
pub async fn collect<S: Stream + Unpin>(mut s: S) -> Vec<S::Item> {
    let mut out = Vec::new();
    // The async equivalent of `for x in iter`. (A `for await` loop is not stable Rust.)
    while let Some(x) = s.next().await {
        out.push(x);
    }
    out
}

/// Sums the first `n` items of a stream (stops early: the rest is never produced).
pub async fn sum_first<S: Stream<Item = u32> + Unpin>(s: &mut S, n: usize) -> u32 {
    let mut total = 0;
    for _ in 0..n {
        match s.next().await {
            Some(x) => total += x,
            None => break,
        }
    }
    total
}

// Alternative approaches: `std::iter::from_fn`'s async cousin is `futures::stream::poll_fn`
// (wrap a `FnMut(&mut Context) -> Poll<Option<T>>`), and `async-stream`'s `stream!` macro lets
// you write `yield` inside an async block. Native `gen`/async generators are still unstable.

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::pin;
    use std::task::Waker;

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
    fn ticks_pends_before_each_item_then_ends() {
        let mut t = ticks(5, 7);
        let mut cx = Context::from_waker(Waker::noop());
        let mut p = || Pin::new(&mut t).poll_next(&mut cx);
        assert_eq!(p(), Poll::Pending);
        assert_eq!(p(), Poll::Ready(Some(5)));
        assert_eq!(p(), Poll::Pending);
        assert_eq!(p(), Poll::Ready(Some(6)));
        assert_eq!(p(), Poll::Ready(None));
        assert_eq!(p(), Poll::Ready(None), "fused: stays finished");
    }

    #[test]
    fn empty_ticks_is_immediately_done() {
        let (v, polls) = drive(collect(ticks(3, 3)));
        assert!(v.is_empty());
        assert_eq!(polls, 1);
    }

    #[test]
    fn collect_ticks() {
        let (v, polls) = drive(collect(ticks(0, 4)));
        assert_eq!(v, vec![0, 1, 2, 3]);
        assert_eq!(polls, 5, "one Pending per item, plus the final poll");
    }

    #[test]
    fn iter_stream_is_always_ready() {
        let (v, polls) = drive(collect(iter(vec!["a", "b", "c"])));
        assert_eq!(v, ["a", "b", "c"]);
        assert_eq!(polls, 1);
    }

    #[test]
    fn next_returns_items_one_by_one() {
        let mut s = iter(1..=2);
        assert_eq!(drive(s.next()).0, Some(1));
        assert_eq!(drive(s.next()).0, Some(2));
        assert_eq!(drive(s.next()).0, None);
    }

    #[test]
    fn map_adapter_transforms_and_preserves_pending() {
        let s = ticks(1, 4).map(|x| x * 10);
        let (v, polls) = drive(collect(s));
        assert_eq!(v, vec![10, 20, 30]);
        assert_eq!(polls, 4);
    }

    #[test]
    fn map_closure_can_be_stateful() {
        let mut seen = 0;
        let s = iter(["x", "y", "z"]).map(move |s| {
            seen += 1;
            format!("{seen}:{s}")
        });
        assert_eq!(drive(collect(s)).0, ["1:x", "2:y", "3:z"]);
    }

    #[test]
    fn chained_maps() {
        let s = iter(0..5u32).map(|x| x + 1).map(|x| x * x);
        assert_eq!(drive(collect(s)).0, vec![1, 4, 9, 16, 25]);
    }

    #[test]
    fn sum_first_stops_early_and_stream_resumes() {
        let mut t = ticks(1, 100);
        assert_eq!(drive(sum_first(&mut t, 3)).0, 6);
        // The stream is still usable: it continues where it left off.
        assert_eq!(drive(t.next()).0, Some(4));
    }

    #[test]
    fn sum_first_handles_short_streams() {
        let mut t = ticks(1, 3);
        assert_eq!(drive(sum_first(&mut t, 10)).0, 3);
    }

    #[test]
    fn works_with_boxed_dyn_stream() {
        let mut s: Pin<Box<dyn Stream<Item = u32>>> = Box::pin(ticks(0, 2));
        // `Pin<Box<..>>` is Unpin, but it isn't itself a Stream; poll through `as_mut()`.
        let mut cx = Context::from_waker(Waker::noop());
        let mut got = Vec::new();
        loop {
            match s.as_mut().poll_next(&mut cx) {
                Poll::Ready(Some(x)) => got.push(x),
                Poll::Ready(None) => break,
                Poll::Pending => {}
            }
        }
        assert_eq!(got, vec![0, 1]);
    }
}
