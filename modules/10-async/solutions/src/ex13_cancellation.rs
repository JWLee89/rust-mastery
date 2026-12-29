//! # ex13 — Cancellation by drop, timeouts, and cancellation safety
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** two parts.
//!
//! 1. `with_budget(fut, n)`: a deterministic stand-in for `tokio::time::timeout`. It polls `fut`
//!    at most `n` times; if `fut` is still pending, the wrapper completes with `Err(Elapsed)` and
//!    the inner future is DROPPED (cancelled) at that moment.
//! 2. `FrameReader::read_n`: read exactly `n` bytes from a chunked source in a *cancel-safe* way.
//!    The provided `read_n_unsafe` keeps partial progress in a local `Vec` inside the future, so
//!    cancelling it mid-way loses the bytes it had already pulled from the source. Your version
//!    must keep partial progress in `self`, so a retry after a timeout loses nothing.
//!
//! ```text
//!   source chunks:  [a b] [c d] [e f]
//!   read_n_unsafe(4) with budget 2:  pulls [a b] into a LOCAL buf, times out → buf dropped
//!   retry read_n_unsafe(4):          returns [c d e f]   ← a, b are gone forever (bug)
//!   FrameReader::read_n(4), budget 2: pulls [a b] into self.buf, times out → bytes kept
//!   retry:                           returns [a b c d]   ← correct
//! ```
//!
//! **Concepts:** cancellation = `drop` at an `.await` point, "which state lives where",
//! cancellation safety (tokio docs list it per method), `std::future::poll_fn`, `pin!` inside an
//! `async fn`.
//!
//! **Hints (progressive):**
//! 1. `with_budget`: `let mut fut = pin!(fut);` then `poll_fn(|cx| ...).await` with a counter.
//! 2. `read_n`: loop { if `self.buf.len() >= n` → split off the first `n` bytes and return them;
//!    else await the next chunk and `extend` `self.buf`; `None` chunk = EOF → return `None` }.
//!    Each `.await` is a potential cancellation point: before it, everything you need must
//!    already be in `self`.
//! 3. `Vec::drain(..n).collect()` or `split_off` + `mem::replace` both work for taking a prefix.
//!
//! **Run:** `cargo test -p m10-exercises ex13`

use std::collections::VecDeque;
use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::task::{Context, Poll};

/// Returned when the budget runs out.
#[derive(Debug, PartialEq, Eq)]
pub struct Elapsed;

/// Polls `fut` at most `budget` times. On exhaustion returns `Err(Elapsed)` and drops `fut`.
pub async fn with_budget<F: Future>(fut: F, budget: usize) -> Result<F::Output, Elapsed> {
    // Pin the inner future inside OUR state machine (the async fn's future is itself pinned by
    // whoever polls it, so this stack-looking pin lives in the outer future's state).
    let mut fut = pin!(fut);
    let mut polls = 0;
    poll_fn(|cx| {
        if polls == budget {
            return Poll::Ready(Err(Elapsed));
        }
        polls += 1;
        fut.as_mut().poll(cx).map(Ok)
    })
    .await
    // `fut` is dropped when this async fn returns: on `Err(Elapsed)` that is the cancellation.
}

/// A byte source that delivers one chunk per "I/O event": each chunk is preceded by one
/// `Pending` (provided).
#[derive(Debug)]
pub struct ChunkSource {
    chunks: VecDeque<Vec<u8>>,
}

impl ChunkSource {
    pub fn new(chunks: Vec<Vec<u8>>) -> Self {
        ChunkSource {
            chunks: chunks.into(),
        }
    }

    /// Next chunk, or `None` at EOF. Pending once before every chunk.
    pub fn next_chunk(&mut self) -> NextChunk<'_> {
        NextChunk {
            src: self,
            waited: false,
        }
    }
}

/// Future for [`ChunkSource::next_chunk`] (provided). Cancel-safe: a chunk is removed from the
/// source only in the poll that returns it.
pub struct NextChunk<'a> {
    src: &'a mut ChunkSource,
    waited: bool,
}

impl Future for NextChunk<'_> {
    type Output = Option<Vec<u8>>;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if self.src.chunks.is_empty() {
            return Poll::Ready(None);
        }
        if !self.waited {
            self.waited = true;
            cx.waker().wake_by_ref();
            return Poll::Pending;
        }
        Poll::Ready(self.src.chunks.pop_front())
    }
}

/// NOT cancel-safe (provided, to study): partial progress lives in the future's local `buf`.
pub async fn read_n_unsafe(src: &mut ChunkSource, n: usize) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    while buf.len() < n {
        // If the future is dropped while suspended here, `buf` (and its bytes) are dropped too.
        let chunk = src.next_chunk().await?;
        buf.extend_from_slice(&chunk);
    }
    // (Also wrong: bytes beyond `n` in the last chunk are discarded. FrameReader keeps them.)
    buf.truncate(n);
    Some(buf)
}

/// Cancel-safe framed reader: partial progress lives in `self.buf`.
#[derive(Debug)]
pub struct FrameReader {
    src: ChunkSource,
    buf: Vec<u8>,
}

impl FrameReader {
    pub fn new(src: ChunkSource) -> Self {
        FrameReader {
            src,
            buf: Vec::new(),
        }
    }

    /// Bytes received but not yet returned.
    pub fn buffered(&self) -> &[u8] {
        &self.buf
    }

    /// Reads exactly `n` bytes. `None` if EOF arrives first (buffered bytes stay buffered).
    pub async fn read_n(&mut self, n: usize) -> Option<Vec<u8>> {
        loop {
            if self.buf.len() >= n {
                // Take the prefix; leftovers stay for the next frame.
                return Some(self.buf.drain(..n).collect());
            }
            // Cancellation point. Everything we've received so far is already in `self.buf`.
            let chunk = self.src.next_chunk().await?;
            self.buf.extend_from_slice(&chunk);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::task::Waker;

    fn drive<F: Future>(fut: F) -> F::Output {
        let mut fut = pin!(fut);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }

    fn source() -> ChunkSource {
        ChunkSource::new(vec![b"ab".to_vec(), b"cd".to_vec(), b"ef".to_vec()])
    }

    #[test]
    fn budget_large_enough_passes_output_through() {
        let r = drive(with_budget(async { 5 }, 1));
        assert_eq!(r, Ok(5));
        let mut src = source();
        assert_eq!(
            drive(with_budget(src.next_chunk(), 2)),
            Ok(Some(b"ab".to_vec()))
        );
    }

    #[test]
    fn budget_zero_never_polls() {
        let polled = Cell::new(false);
        let r = drive(with_budget(
            async {
                polled.set(true);
            },
            0,
        ));
        assert_eq!(r, Err(Elapsed));
        assert!(!polled.get());
    }

    #[test]
    fn budget_exhaustion_drops_inner_future() {
        struct OnDrop<'a>(&'a Cell<bool>);
        impl Drop for OnDrop<'_> {
            fn drop(&mut self) {
                self.0.set(true);
            }
        }
        let dropped = Cell::new(false);
        let r = drive(with_budget(
            async {
                let _guard = OnDrop(&dropped);
                std::future::pending::<()>().await;
            },
            3,
        ));
        assert_eq!(r, Err(Elapsed));
        assert!(dropped.get(), "the timed-out future must be cancelled (dropped)");
    }

    #[test]
    fn unsafe_reader_loses_data_on_cancel() {
        // This documents the BUG in the provided `read_n_unsafe`.
        let mut src = source();
        // 2 polls: Pending, then gets "ab" into the local buf, then Pending again → Elapsed.
        assert_eq!(drive(with_budget(read_n_unsafe(&mut src, 4), 2)), Err(Elapsed));
        assert_eq!(drive(read_n_unsafe(&mut src, 4)), Some(b"cdef".to_vec()));
    }

    #[test]
    fn frame_reader_reads_exact_frames_with_leftovers() {
        let mut r = FrameReader::new(source());
        assert_eq!(drive(r.read_n(3)), Some(b"abc".to_vec()));
        assert_eq!(r.buffered(), b"d");
        assert_eq!(drive(r.read_n(3)), Some(b"def".to_vec()));
        assert_eq!(drive(r.read_n(1)), None);
    }

    #[test]
    fn frame_reader_is_cancel_safe() {
        let mut r = FrameReader::new(source());
        assert_eq!(drive(with_budget(r.read_n(4), 2)), Err(Elapsed));
        assert_eq!(r.buffered(), b"ab", "partial progress kept in self");
        assert_eq!(drive(r.read_n(4)), Some(b"abcd".to_vec()));
        assert_eq!(drive(r.read_n(2)), Some(b"ef".to_vec()));
    }

    #[test]
    fn frame_reader_survives_many_cancellations() {
        let mut r = FrameReader::new(ChunkSource::new(
            (0u8..10).map(|i| vec![i]).collect(),
        ));
        // Keep timing out after 2 polls; each attempt still makes progress.
        let frame = loop {
            if let Ok(f) = drive(with_budget(r.read_n(10), 2)) {
                break f;
            }
        };
        assert_eq!(frame, Some((0u8..10).collect::<Vec<_>>()));
    }

    #[test]
    fn eof_keeps_partial_bytes_buffered() {
        let mut r = FrameReader::new(ChunkSource::new(vec![b"xy".to_vec()]));
        assert_eq!(drive(r.read_n(5)), None);
        assert_eq!(r.buffered(), b"xy");
    }

    #[test]
    fn zero_length_read_is_immediate() {
        let mut r = FrameReader::new(source());
        assert_eq!(drive(with_budget(r.read_n(0), 1)), Ok(Some(vec![])));
    }
}
