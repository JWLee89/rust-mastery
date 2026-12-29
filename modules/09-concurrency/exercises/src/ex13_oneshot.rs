//! # ex13 — a one-shot channel
//!
//! **Difficulty:** ★★★
//!
//! **Concepts:** encoding protocol rules in types (`send(self)` can only be called once,
//! `recv(self)` too), shared state in `Arc<Mutex<_>>` + `Condvar`, `Drop` impls that report
//! disconnection, a state machine enum. (*Rust Atomics and Locks*, ch. 5 builds the same
//! API with atomics and `unsafe`.)
//!
//! **Hints (read one at a time, only when stuck):**
//! 1. The scaffolding is given: `Arc<Shared<T>>` holds a `Mutex<State<T>>` plus a `Condvar`. Draw the state machine (Waiting -> Ready -> Taken, Waiting -> SenderGone, Waiting -> ReceiverGone) before coding.
//! 2. `send(self)` and `recv(self)` take `self` by value, so the type system enforces "at most once".
//! 3. The `Sender`'s `Drop` must mark the channel disconnected (if nothing was sent) and notify the receiver.
//!
//! **Run:** `cargo test -p m09-exercises ex13`

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// The receiver will never get a value: the sender was dropped without sending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Disconnected;

#[derive(Debug)]
enum State<T> {
    /// Nothing sent yet, both ends alive.
    Waiting,
    /// A value is waiting to be received.
    Ready(T),
    /// The receiver took the value.
    Taken,
    /// Sender dropped without sending.
    SenderGone,
    /// Receiver dropped (before receiving).
    ReceiverGone,
}

#[derive(Debug)]
struct Shared<T> {
    state: Mutex<State<T>>,
    ready: Condvar,
}

pub struct Sender<T> {
    shared: Arc<Shared<T>>,
}

pub struct Receiver<T> {
    shared: Arc<Shared<T>>,
}

pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
    todo!()
}

impl<T> Sender<T> {
    /// Sends the value. Takes `self` by value: the type system forbids a second send.
    /// Returns `Err(value)` if the receiver is already gone.
    pub fn send(self, value: T) -> Result<(), T> {
        todo!()
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        todo!()
    }
}

impl<T> Receiver<T> {
    /// Blocks until the value arrives (`Ok`) or the sender is dropped without sending (`Err`).
    pub fn recv(self) -> Result<T, Disconnected> {
        todo!()
    }

    /// Like `recv`, but returns `Ok(None)` if nothing arrived within `timeout`.
    /// Takes `&self` so the caller can try again later. After the value has been received,
    /// further calls return `Err(Disconnected)`.
    pub fn recv_timeout(&self, timeout: Duration) -> Result<Option<T>, Disconnected> {
        todo!()
    }

    /// Non-blocking: has a value arrived?
    pub fn is_ready(&self) -> bool {
        todo!()
    }
}

impl<T> Drop for Receiver<T> {
    fn drop(&mut self) {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn send_then_recv() {
        let (tx, rx) = channel();
        tx.send(String::from("hi")).unwrap();
        assert!(rx.is_ready());
        assert_eq!(rx.recv(), Ok("hi".to_string()));
    }

    #[test]
    fn recv_blocks_until_sent_from_other_thread() {
        let (tx, rx) = channel();
        let h = thread::spawn(move || {
            thread::sleep(Duration::from_millis(30));
            tx.send(42).unwrap();
        });
        assert_eq!(rx.recv(), Ok(42));
        h.join().unwrap();
    }

    #[test]
    fn dropped_sender_disconnects() {
        let (tx, rx) = channel::<i32>();
        drop(tx);
        assert_eq!(rx.recv(), Err(Disconnected));
    }

    #[test]
    fn sender_dropped_on_other_thread_wakes_receiver() {
        let (tx, rx) = channel::<i32>();
        let h = thread::spawn(move || {
            thread::sleep(Duration::from_millis(30));
            drop(tx);
        });
        assert_eq!(rx.recv(), Err(Disconnected));
        h.join().unwrap();
    }

    #[test]
    fn send_to_dropped_receiver_returns_value() {
        let (tx, rx) = channel();
        drop(rx);
        assert_eq!(tx.send(vec![1, 2]), Err(vec![1, 2]));
    }

    #[test]
    fn recv_timeout_then_value() {
        let (tx, rx) = channel();
        assert_eq!(rx.recv_timeout(Duration::from_millis(20)), Ok(None));
        assert!(!rx.is_ready());
        tx.send(7).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_millis(20)), Ok(Some(7)));
        assert_eq!(rx.recv_timeout(Duration::from_millis(1)), Err(Disconnected));
    }

    #[test]
    fn recv_timeout_reports_disconnect_repeatedly() {
        let (tx, rx) = channel::<u8>();
        drop(tx);
        assert_eq!(rx.recv_timeout(Duration::from_millis(1)), Err(Disconnected));
        assert_eq!(rx.recv_timeout(Duration::from_millis(1)), Err(Disconnected));
        assert_eq!(rx.recv(), Err(Disconnected));
    }

    #[test]
    fn unreceived_value_is_dropped() {
        let marker = Arc::new(());
        let (tx, rx) = channel();
        tx.send(Arc::clone(&marker)).unwrap();
        assert_eq!(Arc::strong_count(&marker), 2);
        drop(rx);
        assert_eq!(
            Arc::strong_count(&marker),
            1,
            "value freed with the channel"
        );
    }

    #[test]
    fn ends_are_send() {
        fn assert_send<T: Send>() {}
        assert_send::<Sender<String>>();
        assert_send::<Receiver<String>>();
    }
}
