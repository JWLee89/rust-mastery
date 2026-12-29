//! # ex13 — a one-shot channel (solution)
//!
//! **Difficulty:** ★★★
//!
//! **Concepts:** encoding protocol rules in types (`send(self)` can only be called once,
//! `recv(self)` too), shared state in `Arc<Mutex<_>>` + `Condvar`, `Drop` impls that report
//! disconnection, a state machine enum. (*Rust Atomics and Locks*, ch. 5 builds the same
//! API with atomics and `unsafe`.)
//!
//! **Run:** `cargo test -p m09-solutions ex13`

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
    let shared = Arc::new(Shared {
        state: Mutex::new(State::Waiting),
        ready: Condvar::new(),
    });
    (
        Sender {
            shared: Arc::clone(&shared),
        },
        Receiver { shared },
    )
}

impl<T> Sender<T> {
    /// Sends the value. Takes `self` by value: the type system forbids a second send.
    /// Returns `Err(value)` if the receiver is already gone.
    pub fn send(self, value: T) -> Result<(), T> {
        let mut state = self.shared.state.lock().unwrap();
        match *state {
            State::ReceiverGone => Err(value),
            State::Waiting => {
                *state = State::Ready(value);
                drop(state);
                self.shared.ready.notify_one();
                Ok(())
            }
            // `send(self)` consumes the only Sender, so we can't have sent before, and
            // SenderGone is only set by our own Drop, which hasn't run yet.
            State::Ready(_) | State::Taken | State::SenderGone => unreachable!(),
        }
        // `self` is dropped here: Drop sees Ready (or ReceiverGone) and leaves it alone.
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        // `unwrap_or_else(into_inner)`: never panic inside Drop (a panic during unwinding
        // aborts the process).
        let mut state = self
            .shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if matches!(*state, State::Waiting) {
            *state = State::SenderGone;
            drop(state);
            // Wake the receiver so it can report Disconnected instead of sleeping forever.
            self.shared.ready.notify_one();
        }
    }
}

impl<T> Receiver<T> {
    /// Blocks until the value arrives (`Ok`) or the sender is dropped without sending (`Err`).
    pub fn recv(self) -> Result<T, Disconnected> {
        let guard = self.shared.state.lock().unwrap();
        let mut state = self
            .shared
            .ready
            .wait_while(guard, |s| matches!(s, State::Waiting))
            .unwrap();
        // Move the value out, leaving a marker behind: `mem::replace` is how you take
        // ownership out of a `&mut` place.
        match std::mem::replace(&mut *state, State::Taken) {
            State::Ready(v) => Ok(v),
            State::SenderGone => Err(Disconnected),
            State::Waiting | State::Taken | State::ReceiverGone => unreachable!(),
        }
    }

    /// Like `recv`, but returns `Ok(None)` if nothing arrived within `timeout`.
    /// Takes `&self` so the caller can try again later. After the value has been received,
    /// further calls return `Err(Disconnected)`.
    pub fn recv_timeout(&self, timeout: Duration) -> Result<Option<T>, Disconnected> {
        let guard = self.shared.state.lock().unwrap();
        let (mut state, _) = self
            .shared
            .ready
            .wait_timeout_while(guard, timeout, |s| matches!(s, State::Waiting))
            .unwrap();
        match std::mem::replace(&mut *state, State::Taken) {
            State::Ready(v) => Ok(Some(v)),
            State::SenderGone => {
                *state = State::SenderGone; // keep reporting disconnection
                Err(Disconnected)
            }
            State::Waiting => {
                *state = State::Waiting; // timed out: put it back
                Ok(None)
            }
            State::Taken => {
                *state = State::Taken;
                Err(Disconnected) // already received earlier; nothing more will come
            }
            State::ReceiverGone => unreachable!(),
        }
    }

    /// Non-blocking: has a value arrived?
    pub fn is_ready(&self) -> bool {
        matches!(*self.shared.state.lock().unwrap(), State::Ready(_))
    }
}

impl<T> Drop for Receiver<T> {
    fn drop(&mut self) {
        let mut state = self
            .shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if matches!(*state, State::Waiting) {
            *state = State::ReceiverGone;
        }
        // If a value is Ready but never received, it is dropped together with the last Arc.
    }
}

// Alternative approaches:
// - Lock-free version: an `AtomicU8` state + `UnsafeCell<MaybeUninit<T>>` + thread::park
//   for blocking (Mara Bos, ch. 5). Faster, but every line needs a SAFETY argument.
// - Production: `tokio::sync::oneshot` (async) or a `sync_channel(1)` used once.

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
