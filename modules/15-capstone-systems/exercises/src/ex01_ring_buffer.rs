//! # ex01 — Fixed-capacity ring buffer
//!
//! **Difficulty:** ★ (warmup)
//!
//! **Goal:** implement a bounded FIFO queue over a pre-allocated `Vec<Option<T>>` with a `head`
//! index and a `len`. When full, `push` either rejects (`try_push`) or overwrites the oldest
//! element (`push_overwrite`, the policy used by log tails, metrics windows and audio buffers).
//!
//! **Concepts:** modular index arithmetic, `Option::take` to move out of a slot without
//! `unsafe`, invariants (`len <= capacity`), iterators that borrow (`impl Iterator + '_`).
//!
//! **Hints (progressive):**
//! 1. Physical index of logical element `i` is `(head + i) % capacity`.
//! 2. The tail slot (where the next push goes) is `(head + len) % capacity`.
//! 3. `pop` = take the slot at `head`, then advance `head` and decrement `len`.
//! 4. `push_overwrite` on a full buffer: the tail slot *is* the head slot; replace it and
//!    advance `head` (the oldest element is returned to the caller).
//!
//! **Run:** `cargo test -p m15-exercises ex01`

/// A bounded FIFO queue. Capacity is fixed at construction and never reallocates.
#[derive(Debug)]
pub struct RingBuffer<T> {
    // `Option<T>` lets us move values out of a slot safely with `take()`. For `T` with a
    // niche (Box, &T, NonZero*) this costs zero extra bytes; otherwise one tag per slot.
    // Module 11 shows the `MaybeUninit<T>` version that avoids the tag.
    slots: Vec<Option<T>>,
    head: usize,
    len: usize,
}

impl<T> RingBuffer<T> {
    /// Creates an empty buffer. Panics (message contains "capacity must be > 0") if
    /// `capacity == 0` (a zero-capacity ring has no useful
    /// semantics and would make every `% capacity` a division by zero).
    pub fn with_capacity(capacity: usize) -> Self {
        todo!()
    }

    pub fn capacity(&self) -> usize {
        todo!()
    }

    pub fn len(&self) -> usize {
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        todo!()
    }

    pub fn is_full(&self) -> bool {
        todo!()
    }

    fn tail(&self) -> usize {
        todo!()
    }

    /// Pushes `value` at the back. If the buffer is full, returns `Err(value)` so the caller
    /// keeps ownership (the same convention as `std::sync::mpsc::SyncSender::try_send`).
    pub fn try_push(&mut self, value: T) -> Result<(), T> {
        todo!()
    }

    /// Pushes `value` at the back; if full, evicts and returns the oldest element.
    pub fn push_overwrite(&mut self, value: T) -> Option<T> {
        todo!()
    }

    /// Removes and returns the oldest element.
    pub fn pop(&mut self) -> Option<T> {
        todo!()
    }

    /// Returns a reference to the oldest element without removing it.
    pub fn peek(&self) -> Option<&T> {
        todo!()
    }

    /// Returns the logical element `i` (0 = oldest).
    pub fn get(&self, i: usize) -> Option<&T> {
        todo!()
    }

    /// Iterates oldest → newest. The returned iterator borrows `self` (`'_`).
    pub fn iter(&self) -> impl Iterator<Item = &T> + '_ {
        // A bare `todo!()` does not compile here: its type `!` does not implement Iterator,
        // and `impl Trait` needs a concrete type. Replace this whole body.
        std::iter::from_fn(|| todo!())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_buffer_is_empty() {
        let rb: RingBuffer<i32> = RingBuffer::with_capacity(3);
        assert!(rb.is_empty());
        assert!(!rb.is_full());
        assert_eq!(rb.len(), 0);
        assert_eq!(rb.capacity(), 3);
        assert_eq!(rb.peek(), None);
    }

    #[test]
    #[should_panic(expected = "capacity must be > 0")]
    fn zero_capacity_panics() {
        let _rb: RingBuffer<i32> = RingBuffer::with_capacity(0);
    }

    #[test]
    fn fifo_order() {
        let mut rb = RingBuffer::with_capacity(3);
        rb.try_push(1).unwrap();
        rb.try_push(2).unwrap();
        rb.try_push(3).unwrap();
        assert!(rb.is_full());
        assert_eq!(rb.pop(), Some(1));
        assert_eq!(rb.pop(), Some(2));
        assert_eq!(rb.pop(), Some(3));
        assert_eq!(rb.pop(), None);
    }

    #[test]
    fn try_push_rejects_when_full_and_returns_value() {
        let mut rb = RingBuffer::with_capacity(2);
        rb.try_push(String::from("a")).unwrap();
        rb.try_push(String::from("b")).unwrap();
        assert_eq!(rb.try_push(String::from("c")), Err(String::from("c")));
        assert_eq!(rb.len(), 2);
    }

    #[test]
    fn wraps_around_many_times() {
        let mut rb = RingBuffer::with_capacity(3);
        for i in 0..100 {
            rb.try_push(i).unwrap();
            if rb.len() == 3 {
                assert_eq!(rb.pop(), Some(i - 2));
            }
        }
        assert_eq!(rb.iter().copied().collect::<Vec<_>>(), vec![98, 99]);
    }

    #[test]
    fn overwrite_evicts_oldest() {
        let mut rb = RingBuffer::with_capacity(3);
        assert_eq!(rb.push_overwrite(1), None);
        assert_eq!(rb.push_overwrite(2), None);
        assert_eq!(rb.push_overwrite(3), None);
        assert_eq!(rb.push_overwrite(4), Some(1));
        assert_eq!(rb.push_overwrite(5), Some(2));
        assert_eq!(rb.len(), 3);
        assert_eq!(rb.iter().copied().collect::<Vec<_>>(), vec![3, 4, 5]);
        assert_eq!(rb.peek(), Some(&3));
    }

    #[test]
    fn get_is_logical_index() {
        let mut rb = RingBuffer::with_capacity(4);
        for i in 0..6 {
            rb.push_overwrite(i);
        }
        assert_eq!(rb.get(0), Some(&2));
        assert_eq!(rb.get(3), Some(&5));
        assert_eq!(rb.get(4), None);
    }

    #[test]
    fn pop_then_push_after_overwrite() {
        let mut rb = RingBuffer::with_capacity(2);
        rb.push_overwrite('a');
        rb.push_overwrite('b');
        rb.push_overwrite('c');
        assert_eq!(rb.pop(), Some('b'));
        rb.try_push('d').unwrap();
        assert_eq!(rb.iter().copied().collect::<String>(), "cd");
    }

    #[test]
    fn drops_values_exactly_once() {
        use std::rc::Rc;
        let tracker = Rc::new(());
        {
            let mut rb = RingBuffer::with_capacity(2);
            for _ in 0..5 {
                rb.push_overwrite(Rc::clone(&tracker));
            }
            assert_eq!(Rc::strong_count(&tracker), 3);
            drop(rb.pop());
            assert_eq!(Rc::strong_count(&tracker), 2);
        }
        assert_eq!(Rc::strong_count(&tracker), 1);
    }
}
