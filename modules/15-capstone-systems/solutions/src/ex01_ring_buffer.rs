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
        assert!(capacity > 0, "RingBuffer capacity must be > 0");
        // `resize_with` because `Option<T>: Clone` would require `T: Clone`.
        let mut slots = Vec::with_capacity(capacity);
        slots.resize_with(capacity, || None);
        Self {
            slots,
            head: 0,
            len: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn is_full(&self) -> bool {
        self.len == self.capacity()
    }

    fn tail(&self) -> usize {
        (self.head + self.len) % self.capacity()
    }

    /// Pushes `value` at the back. If the buffer is full, returns `Err(value)` so the caller
    /// keeps ownership (the same convention as `std::sync::mpsc::SyncSender::try_send`).
    pub fn try_push(&mut self, value: T) -> Result<(), T> {
        if self.is_full() {
            return Err(value);
        }
        let tail = self.tail();
        self.slots[tail] = Some(value);
        self.len += 1;
        Ok(())
    }

    /// Pushes `value` at the back; if full, evicts and returns the oldest element.
    pub fn push_overwrite(&mut self, value: T) -> Option<T> {
        if self.is_full() {
            // Full: tail == head. Replace the oldest and advance head; len is unchanged.
            let old = self.slots[self.head].replace(value);
            self.head = (self.head + 1) % self.capacity();
            old
        } else {
            let tail = self.tail();
            self.slots[tail] = Some(value);
            self.len += 1;
            None
        }
    }

    /// Removes and returns the oldest element.
    pub fn pop(&mut self) -> Option<T> {
        if self.is_empty() {
            return None;
        }
        let value = self.slots[self.head].take();
        self.head = (self.head + 1) % self.capacity();
        self.len -= 1;
        value
    }

    /// Returns a reference to the oldest element without removing it.
    pub fn peek(&self) -> Option<&T> {
        if self.is_empty() {
            None
        } else {
            self.slots[self.head].as_ref()
        }
    }

    /// Returns the logical element `i` (0 = oldest).
    pub fn get(&self, i: usize) -> Option<&T> {
        if i >= self.len {
            return None;
        }
        self.slots[(self.head + i) % self.capacity()].as_ref()
    }

    /// Iterates oldest → newest. The returned iterator borrows `self` (`'_`).
    pub fn iter(&self) -> impl Iterator<Item = &T> + '_ {
        // `filter_map(Option::as_ref)` would also work but would hide invariant bugs; the
        // range-based version makes the logical→physical mapping explicit.
        (0..self.len).filter_map(move |i| self.get(i))
    }
}

// Alternative approaches:
// - `std::collections::VecDeque` is exactly this (a growable ring buffer). In production use it
//   with a manual capacity check: `if dq.len() == cap { dq.pop_front(); } dq.push_back(x);`.
// - Power-of-two capacities let you replace `% cap` with `& (cap - 1)`, which matters in hot
//   loops (a division is ~20-40 cycles; an AND is 1).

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
