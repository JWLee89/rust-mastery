//! # ex09 — A singly linked stack: `Option<Box<Node<T>>>`
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** the "second list" from *Learn Rust With Entirely Too Many Linked Lists*: a generic
//! stack with `push`, `pop`, `peek`, `peek_mut`, `len`, `IntoIter`, `Iter`, `IterMut`, and an
//! **iterative** `Drop` so a million-node list doesn't overflow the stack.
//!
//! **Concepts:** `Option<Box<Node>>` (null-pointer optimized: 8 bytes), `Option::take`,
//! `Option::map`, `as_deref` / `as_deref_mut`, iterator structs that borrow the list,
//! why the derived/compiler drop glue is *recursive*.
//!
//! **Hints:**
//! 1. `push`: `let node = Box::new(Node { elem, next: self.head.take() }); self.head = Some(node);`
//! 2. `pop`: `self.head.take().map(|node| { self.head = node.next; node.elem })`. Moving fields
//!    out of a `Box<Node>` by value works: `node` is owned.
//! 3. `peek`: `self.head.as_ref().map(|n| &n.elem)`. `peek_mut` uses `as_mut`.
//! 4. `Iter<'a, T> { next: Option<&'a Node<T>> }`, created with `self.head.as_deref()`.
//!    In `next`: `self.next.map(|node| { self.next = node.next.as_deref(); &node.elem })`.
//!    `Option<&T>` is `Copy`, so `self.next.map(..)` doesn't move anything.
//! 5. `IterMut` holds `Option<&'a mut Node<T>>`, which is NOT `Copy`, so you need `self.next.take().map(..)`.
//! 6. `Drop`: `let mut cur = self.head.take(); while let Some(mut node) = cur { cur = node.next.take(); }`.
//!    Each `node` box is freed at the end of its iteration, and its `next` is already `None`.
//!
//! **Heads-up:** until your `Drop` is iterative, the `*_does_not_overflow` test overflows the
//! stack, and a stack overflow aborts the *whole* test binary (not just that test). Work on the
//! rest first with `cargo test -p m08-exercises ex09 -- --skip overflow`.
//!
//! **Run:** `cargo test -p m08-exercises ex09`

pub struct Stack<T> {
    head: Link<T>,
    len: usize,
}

// `Option<Box<_>>` is exactly one pointer wide: `None` is represented by null.
type Link<T> = Option<Box<Node<T>>>;

struct Node<T> {
    elem: T,
    next: Link<T>,
}

impl<T> Stack<T> {
    pub fn new() -> Self {
        Stack { head: None, len: 0 }
    }

    pub fn len(&self) -> usize {
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        todo!()
    }

    pub fn push(&mut self, elem: T) {
        todo!()
    }

    pub fn pop(&mut self) -> Option<T> {
        todo!()
    }

    pub fn peek(&self) -> Option<&T> {
        todo!()
    }

    pub fn peek_mut(&mut self) -> Option<&mut T> {
        todo!()
    }

    pub fn iter(&self) -> Iter<'_, T> {
        todo!()
    }

    pub fn iter_mut(&mut self) -> IterMut<'_, T> {
        todo!()
    }

    /// Reverses the list in place by relinking nodes. No allocation, O(n).
    pub fn reverse(&mut self) {
        todo!()
    }
}

impl<T> Default for Stack<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for Stack<T> {
    fn drop(&mut self) {
        // TODO. Leave no `todo!()` here: a panic inside `drop` while a failing
        // test is already unwinding aborts the whole test binary.
    }
}

// ----- consuming iterator -----

pub struct IntoIter<T>(Stack<T>);

impl<T> Iterator for IntoIter<T> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        todo!()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        todo!()
    }
}

impl<T> ExactSizeIterator for IntoIter<T> {}

impl<T> IntoIterator for Stack<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;
    fn into_iter(self) -> IntoIter<T> {
        todo!()
    }
}

// ----- shared iterator -----

pub struct Iter<'a, T> {
    next: Option<&'a Node<T>>,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> {
        todo!()
    }
}

impl<'a, T> IntoIterator for &'a Stack<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;
    fn into_iter(self) -> Iter<'a, T> {
        todo!()
    }
}

// ----- mutable iterator -----

pub struct IterMut<'a, T> {
    next: Option<&'a mut Node<T>>,
}

impl<'a, T> Iterator for IterMut<'a, T> {
    type Item = &'a mut T;
    fn next(&mut self) -> Option<&'a mut T> {
        todo!()
    }
}

impl<'a, T> IntoIterator for &'a mut Stack<T> {
    type Item = &'a mut T;
    type IntoIter = IterMut<'a, T>;
    fn into_iter(self) -> IterMut<'a, T> {
        todo!()
    }
}

// ----- building from iterators -----

impl<T> FromIterator<T> for Stack<T> {
    /// Pushes in iteration order, so the LAST item ends up on top.
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        todo!()
    }
}

impl<T> Extend<T> for Stack<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_pop_lifo() {
        let mut s = Stack::new();
        assert_eq!(s.pop(), None);
        s.push(1);
        s.push(2);
        s.push(3);
        assert_eq!(s.len(), 3);
        assert_eq!(s.pop(), Some(3));
        assert_eq!(s.pop(), Some(2));
        s.push(4);
        assert_eq!(s.pop(), Some(4));
        assert_eq!(s.pop(), Some(1));
        assert_eq!(s.pop(), None);
        assert!(s.is_empty());
        assert_eq!(s.len(), 0);
    }

    #[test]
    fn peek_and_peek_mut() {
        let mut s = Stack::new();
        assert_eq!(s.peek(), None);
        assert_eq!(s.peek_mut(), None);
        s.push(String::from("a"));
        s.push(String::from("b"));
        assert_eq!(s.peek().map(String::as_str), Some("b"));
        if let Some(top) = s.peek_mut() {
            top.push('!');
        }
        assert_eq!(s.pop().as_deref(), Some("b!"));
    }

    #[test]
    fn into_iter_drains_top_first() {
        let s: Stack<i32> = (1..=4).collect();
        let it = s.into_iter();
        assert_eq!(it.len(), 4);
        assert_eq!(it.collect::<Vec<_>>(), [4, 3, 2, 1]);
    }

    #[test]
    fn iter_borrows() {
        let s: Stack<i32> = (1..=3).collect();
        assert_eq!(s.iter().collect::<Vec<_>>(), [&3, &2, &1]);
        let mut total = 0;
        for x in &s {
            total += x;
        }
        assert_eq!(total, 6);
        assert_eq!(s.len(), 3, "iter must not consume");
    }

    #[test]
    fn iter_mut_modifies_in_place() {
        let mut s: Stack<i32> = (1..=3).collect();
        for x in &mut s {
            *x *= 10;
        }
        assert_eq!(s.iter().copied().collect::<Vec<_>>(), [30, 20, 10]);
    }

    #[test]
    fn iter_mut_items_can_coexist() {
        // Every `&mut T` handed out stays valid at once: the iterator gives disjoint borrows.
        let mut s: Stack<i32> = (1..=3).collect();
        let refs: Vec<&mut i32> = s.iter_mut().collect();
        for r in refs {
            *r += 1;
        }
        assert_eq!(s.pop(), Some(4));
    }

    #[test]
    fn reverse_in_place() {
        let mut s: Stack<i32> = (1..=5).collect();
        s.reverse();
        assert_eq!(s.iter().copied().collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
        let mut e: Stack<i32> = Stack::new();
        e.reverse();
        assert!(e.is_empty());
    }

    #[test]
    fn long_list_drop_does_not_overflow() {
        // With the compiler's recursive drop glue, this aborts with a stack overflow
        // (especially in debug builds and on test threads, which have small 2 MiB stacks).
        let mut s = Stack::new();
        for i in 0..1_000_000 {
            s.push(i);
        }
        drop(s);
    }

    #[test]
    fn drops_every_element_exactly_once() {
        use std::rc::Rc;
        let tracker = Rc::new(());
        {
            let mut s = Stack::new();
            for _ in 0..10 {
                s.push(Rc::clone(&tracker));
            }
            s.pop();
            assert_eq!(Rc::strong_count(&tracker), 10);
        }
        assert_eq!(Rc::strong_count(&tracker), 1);
    }

    #[test]
    fn option_box_is_one_pointer() {
        assert_eq!(std::mem::size_of::<Link<u64>>(), std::mem::size_of::<usize>());
    }
}
