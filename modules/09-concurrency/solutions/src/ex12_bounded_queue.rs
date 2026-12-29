//! # ex12 — a bounded blocking queue with `Mutex` + `Condvar` (solution)
//!
//! **Difficulty:** ★★★
//!
//! **Concepts:** condition variables, the "wait in a loop" rule (spurious wakeups and
//! stolen wakeups), `Condvar::wait_while` / `wait_timeout_while`, two condvars for two
//! conditions (not-empty / not-full), `notify_one` vs `notify_all`, graceful close.
//!
//! **Run:** `cargo test -p m09-solutions ex12`

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

#[derive(Debug)]
struct State<T> {
    items: VecDeque<T>,
    closed: bool,
}

/// A fixed-capacity MPMC queue. `push` blocks while full, `pop` blocks while empty.
/// After `close()`, pushes fail and pops drain what is left, then return `None`.
#[derive(Debug)]
pub struct BoundedQueue<T> {
    state: Mutex<State<T>>,
    not_empty: Condvar,
    not_full: Condvar,
    capacity: usize,
}

impl<T> BoundedQueue<T> {
    /// Panics if `capacity == 0`.
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be positive");
        Self {
            state: Mutex::new(State {
                items: VecDeque::with_capacity(capacity),
                closed: false,
            }),
            not_empty: Condvar::new(),
            not_full: Condvar::new(),
            capacity,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.state.lock().unwrap().items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Blocks while the queue is full. Returns `Err(item)` if the queue is (or becomes) closed.
    pub fn push(&self, item: T) -> Result<(), T> {
        let guard = self.state.lock().unwrap();
        // `wait_while` = `while cond(&mut state) { state = cv.wait(state) }`. It atomically
        // releases the mutex and sleeps, then re-acquires before re-checking. The LOOP is
        // what makes it correct: a wakeup may be spurious, or another producer may have
        // filled the slot between notify and our re-acquire.
        let mut state = self
            .not_full
            .wait_while(guard, |s| !s.closed && s.items.len() >= self.capacity)
            .unwrap();
        if state.closed {
            return Err(item);
        }
        state.items.push_back(item);
        // Drop the lock before notifying so the woken consumer doesn't immediately block
        // on the mutex we still hold (an optimization; notifying under the lock is also correct).
        drop(state);
        // One new item can satisfy at most one consumer: notify_one.
        self.not_empty.notify_one();
        Ok(())
    }

    /// Non-blocking push: `Err(item)` if full or closed.
    pub fn try_push(&self, item: T) -> Result<(), T> {
        let mut state = self.state.lock().unwrap();
        if state.closed || state.items.len() >= self.capacity {
            return Err(item);
        }
        state.items.push_back(item);
        drop(state);
        self.not_empty.notify_one();
        Ok(())
    }

    /// Blocks while empty. Returns `None` only when closed AND drained.
    pub fn pop(&self) -> Option<T> {
        let guard = self.state.lock().unwrap();
        let mut state = self
            .not_empty
            .wait_while(guard, |s| !s.closed && s.items.is_empty())
            .unwrap();
        let item = state.items.pop_front();
        drop(state);
        if item.is_some() {
            self.not_full.notify_one();
        }
        item
    }

    /// Non-blocking pop.
    pub fn try_pop(&self) -> Option<T> {
        let item = self.state.lock().unwrap().items.pop_front();
        if item.is_some() {
            self.not_full.notify_one();
        }
        item
    }

    /// Like `pop` but gives up after `timeout` (returns `None`).
    pub fn pop_timeout(&self, timeout: Duration) -> Option<T> {
        let guard = self.state.lock().unwrap();
        // wait_timeout_while tracks the REMAINING time across spurious wakeups for us.
        let (mut state, _timeout_result) = self
            .not_empty
            .wait_timeout_while(guard, timeout, |s| !s.closed && s.items.is_empty())
            .unwrap();
        let item = state.items.pop_front();
        drop(state);
        if item.is_some() {
            self.not_full.notify_one();
        }
        item
    }

    /// Closes the queue and wakes EVERY waiter (all of them must re-check `closed`).
    pub fn close(&self) {
        self.state.lock().unwrap().closed = true;
        self.not_empty.notify_all();
        self.not_full.notify_all();
    }
}

// Alternative approaches:
// - One condvar for both conditions works only with notify_all (otherwise a producer might
//   wake another producer and the consumer sleeps forever: a "lost wakeup").
// - `mpsc::sync_channel` is a ready-made bounded queue (single consumer); crossbeam's
//   `ArrayQueue` is a lock-free bounded MPMC ring buffer.

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::Instant;

    #[test]
    fn fifo_single_thread() {
        let q = BoundedQueue::new(3);
        assert!(q.is_empty());
        q.push(1).unwrap();
        q.push(2).unwrap();
        q.push(3).unwrap();
        assert_eq!(q.len(), 3);
        assert_eq!(q.try_push(4), Err(4), "full");
        assert_eq!(q.pop(), Some(1));
        assert_eq!(q.try_pop(), Some(2));
        assert_eq!(q.pop(), Some(3));
        assert_eq!(q.try_pop(), None);
        assert_eq!(q.capacity(), 3);
    }

    #[test]
    #[should_panic(expected = "capacity must be positive")]
    fn zero_capacity_panics() {
        let _ = BoundedQueue::<i32>::new(0);
    }

    #[test]
    fn many_producers_many_consumers() {
        let q = BoundedQueue::new(4);
        let total = AtomicUsize::new(0);
        let count = AtomicUsize::new(0);
        thread::scope(|s| {
            let producers: Vec<_> = (0..4)
                .map(|p| {
                    let q = &q;
                    s.spawn(move || {
                        for i in 0..1000 {
                            q.push(p * 1000 + i).unwrap();
                            assert!(q.len() <= 4, "capacity exceeded");
                        }
                    })
                })
                .collect();
            for _ in 0..3 {
                s.spawn(|| {
                    while let Some(v) = q.pop() {
                        total.fetch_add(v, Ordering::Relaxed);
                        count.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
            for p in producers {
                p.join().unwrap();
            }
            q.close(); // lets the consumers' `pop` return None once drained
        });
        assert_eq!(count.load(Ordering::Relaxed), 4000);
        assert_eq!(total.load(Ordering::Relaxed), (0..4000).sum::<usize>());
    }

    #[test]
    fn push_blocks_when_full_until_pop() {
        let q = BoundedQueue::new(1);
        q.push(1).unwrap();
        let pushed = AtomicUsize::new(0);
        thread::scope(|s| {
            s.spawn(|| {
                q.push(2).unwrap(); // blocks
                pushed.store(1, Ordering::SeqCst);
            });
            thread::sleep(Duration::from_millis(50));
            assert_eq!(
                pushed.load(Ordering::SeqCst),
                0,
                "push must block while full"
            );
            assert_eq!(q.pop(), Some(1));
        });
        assert_eq!(pushed.load(Ordering::SeqCst), 1);
        assert_eq!(q.pop(), Some(2));
    }

    #[test]
    fn close_wakes_blocked_consumers_and_rejects_pushes() {
        let q: BoundedQueue<i32> = BoundedQueue::new(2);
        thread::scope(|s| {
            let consumers: Vec<_> = (0..3).map(|_| s.spawn(|| q.pop())).collect();
            thread::sleep(Duration::from_millis(30));
            q.close();
            for c in consumers {
                assert_eq!(c.join().unwrap(), None);
            }
        });
        assert_eq!(q.push(5), Err(5));
        assert_eq!(q.try_push(6), Err(6));
    }

    #[test]
    fn close_wakes_blocked_producer() {
        let q = BoundedQueue::new(1);
        q.push(1).unwrap();
        thread::scope(|s| {
            let p = s.spawn(|| q.push(2));
            thread::sleep(Duration::from_millis(30));
            q.close();
            assert_eq!(p.join().unwrap(), Err(2));
        });
    }

    #[test]
    fn pop_drains_after_close() {
        let q = BoundedQueue::new(3);
        q.push('a').unwrap();
        q.push('b').unwrap();
        q.close();
        assert_eq!(q.pop(), Some('a'));
        assert_eq!(q.pop(), Some('b'));
        assert_eq!(q.pop(), None);
    }

    #[test]
    fn pop_timeout_times_out() {
        let q: BoundedQueue<u8> = BoundedQueue::new(1);
        let start = Instant::now();
        assert_eq!(q.pop_timeout(Duration::from_millis(50)), None);
        assert!(start.elapsed() >= Duration::from_millis(45));
    }

    #[test]
    fn pop_timeout_gets_item_pushed_later() {
        let q = BoundedQueue::new(1);
        thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(Duration::from_millis(20));
                q.push(9).unwrap();
            });
            assert_eq!(q.pop_timeout(Duration::from_secs(5)), Some(9));
        });
    }
}
