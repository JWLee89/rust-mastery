//! # ex12 — A single-threaded async channel with wakers
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** an unbounded multi-producer single-consumer channel for ONE thread (like
//! `tokio::sync::mpsc::unbounded_channel`, but `!Send`):
//!
//! * `Sender::send(&self, v) -> Result<(), T>`: never blocks; `Err(v)` if the receiver is gone.
//! * `Receiver::recv(&mut self).await -> Option<T>`: waits for a value; `None` once the queue is
//!   empty AND all senders are dropped.
//! * Cloning a `Sender` adds a producer; dropping the last one wakes the receiver so it can
//!   observe the close.
//!
//! ```text
//!   Sender ─┐                  Rc<RefCell<Shared<T>>>
//!   Sender ─┼──► { queue: VecDeque<T>, senders: usize, receiver_alive: bool, recv_waker: Option<Waker> }
//!   Sender ─┘                         ▲
//!                         Receiver ───┘   recv(): Recv<'_, T> future
//! ```
//!
//! **Concepts:** `Rc<RefCell<_>>` shared state for single-threaded async, the waker hand-off
//! protocol (store on `Pending`, take-and-wake on state change), close detection via `Drop`,
//! a future that borrows (`Recv<'a, T>` holds `&'a mut Receiver<T>`).
//!
//! **Hints (progressive):**
//! 1. `Recv::poll`: borrow shared state; pop → `Ready(Some)`; else if `senders == 0` →
//!    `Ready(None)`; else store `cx.waker().clone()` → `Pending`.
//! 2. `send`: push, then `take()` the waker and wake it. Release the `RefCell` borrow BEFORE
//!    calling `wake()`: a waker may run arbitrary code (even re-poll synchronously in some
//!    executors), which could try to borrow again and panic.
//! 3. `impl Drop for Sender`: decrement; if it hits 0, wake the receiver.
//! 4. `impl Drop for Receiver`: set `receiver_alive = false`; drop queued items (optional).
//!
//! **Run:** `cargo test -p m10-exercises ex12`

use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

struct Shared<T> {
    queue: VecDeque<T>,
    senders: usize,
    receiver_alive: bool,
    recv_waker: Option<Waker>,
}

/// Producer half. Cheap to clone.
pub struct Sender<T> {
    shared: Rc<RefCell<Shared<T>>>,
}

/// Consumer half.
pub struct Receiver<T> {
    shared: Rc<RefCell<Shared<T>>>,
}

/// Creates an unbounded single-threaded channel.
pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
    let shared = Rc::new(RefCell::new(Shared {
        queue: VecDeque::new(),
        senders: 1,
        receiver_alive: true,
        recv_waker: None,
    }));
    (
        Sender {
            shared: Rc::clone(&shared),
        },
        Receiver { shared },
    )
}

impl<T> Sender<T> {
    /// Enqueues `value`, waking the receiver if it is waiting. `Err(value)` if the receiver
    /// was dropped (so the caller gets its value back, like std's `SendError`).
    pub fn send(&self, value: T) -> Result<(), T> {
        let waker = {
            let mut sh = self.shared.borrow_mut();
            if !sh.receiver_alive {
                return Err(value);
            }
            sh.queue.push_back(value);
            sh.recv_waker.take()
        }; // RefMut dropped here, before waking
        if let Some(w) = waker {
            w.wake();
        }
        Ok(())
    }
}

impl<T> Clone for Sender<T> {
    // Manual impl: `#[derive(Clone)]` would require `T: Clone`, which we don't need.
    fn clone(&self) -> Self {
        self.shared.borrow_mut().senders += 1;
        Sender {
            shared: Rc::clone(&self.shared),
        }
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        let waker = {
            let mut sh = self.shared.borrow_mut();
            sh.senders -= 1;
            if sh.senders == 0 {
                sh.recv_waker.take()
            } else {
                None
            }
        };
        // The receiver must observe "closed", so wake it on the last drop.
        if let Some(w) = waker {
            w.wake();
        }
    }
}

impl<T> Receiver<T> {
    /// Waits for the next value. `None` when closed and drained.
    pub fn recv(&mut self) -> Recv<'_, T> {
        Recv { receiver: self }
    }

    /// Non-blocking attempt (no waker registration).
    pub fn try_recv(&mut self) -> Option<T> {
        self.shared.borrow_mut().queue.pop_front()
    }

    /// Number of queued values.
    pub fn len(&self) -> usize {
        self.shared.borrow().queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<T> Drop for Receiver<T> {
    fn drop(&mut self) {
        let mut sh = self.shared.borrow_mut();
        sh.receiver_alive = false;
        // Drop buffered values now rather than when the last Sender goes away.
        sh.queue.clear();
    }
}

/// Future returned by [`Receiver::recv`]. Borrowing `&mut Receiver` statically guarantees a
/// single outstanding `recv` at a time, so one waker slot is enough.
pub struct Recv<'a, T> {
    receiver: &'a mut Receiver<T>,
}

impl<T> Future for Recv<'_, T> {
    type Output = Option<T>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<T>> {
        let mut sh = self.receiver.shared.borrow_mut();
        if let Some(v) = sh.queue.pop_front() {
            Poll::Ready(Some(v))
        } else if sh.senders == 0 {
            Poll::Ready(None)
        } else {
            match &sh.recv_waker {
                Some(w) if w.will_wake(cx.waker()) => {}
                _ => sh.recv_waker = Some(cx.waker().clone()),
            }
            Poll::Pending
        }
    }
}

// Cancellation safety: `recv` is cancel-safe. If a `Recv` future is dropped before completion,
// no value is lost, because a value is only removed from the queue in the same poll that
// returns it. (A stale waker may remain stored; the next `recv` replaces it.)

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::Wake;

    struct CountingWaker(AtomicUsize);
    impl Wake for CountingWaker {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    fn counting() -> (Arc<CountingWaker>, Waker) {
        let c = Arc::new(CountingWaker(AtomicUsize::new(0)));
        (c.clone(), Waker::from(c))
    }

    /// Tiny single-threaded executor for `!Send` futures: run tasks round-robin, but only those
    /// that were woken (tracked with a shared flag per task).
    fn run_local(tasks: Vec<Pin<Box<dyn Future<Output = ()>>>>) {
        struct Flag(std::sync::atomic::AtomicBool);
        impl Wake for Flag {
            fn wake(self: Arc<Self>) {
                self.0.store(true, Ordering::SeqCst);
            }
        }
        let mut tasks: Vec<_> = tasks
            .into_iter()
            .map(|t| (t, Arc::new(Flag(true.into()))))
            .collect();
        let mut idle_rounds = 0;
        while !tasks.is_empty() {
            let mut progressed = false;
            tasks.retain_mut(|(t, flag)| {
                if !flag.0.swap(false, Ordering::SeqCst) {
                    return true;
                }
                progressed = true;
                let waker = Waker::from(flag.clone());
                t.as_mut().poll(&mut Context::from_waker(&waker)).is_pending()
            });
            idle_rounds = if progressed { 0 } else { idle_rounds + 1 };
            assert!(idle_rounds < 2, "deadlock: tasks pending but nobody was woken");
        }
    }

    #[test]
    fn send_then_recv() {
        let (tx, mut rx) = channel();
        tx.send(1).unwrap();
        tx.send(2).unwrap();
        assert_eq!(rx.len(), 2);
        let mut cx = Context::from_waker(Waker::noop());
        assert_eq!(Pin::new(&mut rx.recv()).poll(&mut cx), Poll::Ready(Some(1)));
        assert_eq!(Pin::new(&mut rx.recv()).poll(&mut cx), Poll::Ready(Some(2)));
        assert!(rx.is_empty());
    }

    #[test]
    fn recv_pends_then_is_woken_by_send() {
        let (tx, mut rx) = channel::<&str>();
        let (count, waker) = counting();
        let mut cx = Context::from_waker(&waker);
        let mut fut = rx.recv();
        assert_eq!(Pin::new(&mut fut).poll(&mut cx), Poll::Pending);
        assert_eq!(count.0.load(Ordering::SeqCst), 0);
        tx.send("hello").unwrap();
        assert_eq!(count.0.load(Ordering::SeqCst), 1, "send must wake the receiver");
        assert_eq!(Pin::new(&mut fut).poll(&mut cx), Poll::Ready(Some("hello")));
    }

    #[test]
    fn dropping_last_sender_closes_and_wakes() {
        let (tx, mut rx) = channel::<u8>();
        let tx2 = tx.clone();
        let (count, waker) = counting();
        let mut cx = Context::from_waker(&waker);
        let mut fut = rx.recv();
        assert!(Pin::new(&mut fut).poll(&mut cx).is_pending());
        drop(tx);
        assert_eq!(count.0.load(Ordering::SeqCst), 0, "one sender still alive");
        assert!(Pin::new(&mut fut).poll(&mut cx).is_pending());
        drop(tx2);
        assert_eq!(count.0.load(Ordering::SeqCst), 1, "last drop must wake");
        assert_eq!(Pin::new(&mut fut).poll(&mut cx), Poll::Ready(None));
    }

    #[test]
    fn buffered_values_are_drained_before_none() {
        let (tx, mut rx) = channel();
        tx.send('a').unwrap();
        tx.send('b').unwrap();
        drop(tx);
        let mut cx = Context::from_waker(Waker::noop());
        assert_eq!(Pin::new(&mut rx.recv()).poll(&mut cx), Poll::Ready(Some('a')));
        assert_eq!(Pin::new(&mut rx.recv()).poll(&mut cx), Poll::Ready(Some('b')));
        assert_eq!(Pin::new(&mut rx.recv()).poll(&mut cx), Poll::Ready(None));
    }

    #[test]
    fn send_after_receiver_dropped_returns_value() {
        let (tx, rx) = channel();
        drop(rx);
        assert_eq!(tx.send(String::from("lost?")), Err(String::from("lost?")));
    }

    #[test]
    fn try_recv_does_not_wait() {
        let (tx, mut rx) = channel();
        assert_eq!(rx.try_recv(), None);
        tx.send(5).unwrap();
        assert_eq!(rx.try_recv(), Some(5));
    }

    #[test]
    fn dropping_a_pending_recv_loses_nothing() {
        let (tx, mut rx) = channel();
        let mut cx = Context::from_waker(Waker::noop());
        {
            let mut fut = rx.recv();
            assert!(Pin::new(&mut fut).poll(&mut cx).is_pending());
        } // cancelled
        tx.send(9).unwrap();
        assert_eq!(Pin::new(&mut rx.recv()).poll(&mut cx), Poll::Ready(Some(9)));
    }

    #[test]
    fn producers_and_consumer_as_tasks() {
        let (tx, mut rx) = channel::<u32>();
        let received = Rc::new(RefCell::new(Vec::new()));
        let sink = received.clone();
        let consumer = Box::pin(async move {
            while let Some(v) = rx.recv().await {
                sink.borrow_mut().push(v);
            }
        }) as Pin<Box<dyn Future<Output = ()>>>;
        let mut tasks = vec![consumer];
        for p in 0..3u32 {
            let tx = tx.clone();
            tasks.push(Box::pin(async move {
                for i in 0..3 {
                    tx.send(p * 10 + i).unwrap();
                    // Yield so producers interleave.
                    let mut yielded = false;
                    std::future::poll_fn(|cx| {
                        if yielded {
                            Poll::Ready(())
                        } else {
                            yielded = true;
                            cx.waker().wake_by_ref();
                            Poll::Pending
                        }
                    })
                    .await;
                }
            }));
        }
        drop(tx);
        run_local(tasks);
        let mut got = received.borrow().clone();
        assert_eq!(got.len(), 9);
        got.sort();
        assert_eq!(got, vec![0, 1, 2, 10, 11, 12, 20, 21, 22]);
    }
}
