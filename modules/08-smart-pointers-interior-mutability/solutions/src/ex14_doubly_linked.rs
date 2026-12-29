//! # ex14 — A doubly linked deque with `Rc<RefCell<Node>>` + `Weak` (and why it hurts)
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** a safe doubly linked deque: `next` links are strong (`Rc`), `prev` links are weak
//! (`Weak`), so there are no reference cycles. Implement `push_front/back`, `pop_front/back`,
//! `peek_front/back` (returning `Ref<T>` guards), `peek_front_mut`, `len`, `IntoIterator`,
//! and an iterative `Drop`.
//!
//! ```text
//!   head ──Rc──▶ [A] ──Rc──▶ [B] ──Rc──▶ [C] ◀──Rc── tail
//!                [A] ◀─Weak─ [B] ◀─Weak─ [C]
//! ```
//!
//! Notice what you *can't* easily write: `iter()` returning plain `&T`. Every access goes
//! through a `RefCell` guard that can't outlive the borrow of the node it came from. This
//! is chapter 5 ("A Bad Safe Deque") of *Too Many Lists*. The real-world answers: `VecDeque`,
//! an arena with indices (ex15), or `unsafe` raw pointers (module 11).
//!
//! **Concepts:** `Rc::try_unwrap(..).ok().unwrap().into_inner()` to recover the `T` from the
//! last owner, `Ref::map` / `RefMut::map` to project guards, `Option::take` on links,
//! iterative drop for a strong chain.
//!
//! **Hints:**
//! 1. `push_front`: new node; if there's an old head, set `old.prev = Rc::downgrade(&new)` and
//!    `new.next = Some(old)`. Else it's also the tail. Then `head = Some(new)`.
//! 2. `push_back`: mirror image. The old tail's `next` becomes the new node (strong).
//! 3. `pop_front`: `let old = self.head.take()?;` then `let next = old.borrow_mut().next.take();`
//!    as its own statement, so the `RefMut` guard is dropped at the `;`. (A guard created in a
//!    `match` scrutinee lives until the end of the `match`, and then you can't move `old`.)
//!    Fix up `next.prev` / `self.head` / `self.tail`, then `Rc::try_unwrap(old)`. At that
//!    point no other strong `Rc` to `old` may exist: if it fails, a link wasn't cleared.
//! 4. `pop_back`: the new tail is `old.prev.upgrade()`. Remember to clear its `next` (that's the
//!    strong ref to `old`!) before `try_unwrap`.
//! 5. `peek_front`: `self.head.as_ref().map(|n| Ref::map(n.borrow(), |n| &n.elem))`.
//!
//! **Heads-up:** until your `Drop` is iterative, the `*_does_not_overflow` test overflows the
//! stack, and a stack overflow aborts the *whole* test binary (not just that test). Work on the
//! rest first with `cargo test -p m08-exercises ex14 -- --skip overflow`.
//!
//! **Run:** `cargo test -p m08-exercises ex14`

use std::cell::{Ref, RefCell, RefMut};
use std::rc::{Rc, Weak};

type Strong<T> = Rc<RefCell<Node<T>>>;

struct Node<T> {
    elem: T,
    next: Option<Strong<T>>,
    prev: Weak<RefCell<Node<T>>>,
}

pub struct Deque<T> {
    head: Option<Strong<T>>,
    // Strong, too: the tail is owned by its predecessor's `next` AND by `tail`. Two strong
    // refs are fine as long as nothing points strongly *backwards*.
    tail: Option<Strong<T>>,
    len: usize,
}

impl<T> Node<T> {
    fn new(elem: T) -> Strong<T> {
        Rc::new(RefCell::new(Node { elem, next: None, prev: Weak::new() }))
    }
}

/// Recovers the element from a node that we know is uniquely owned.
fn into_elem<T>(node: Strong<T>) -> T {
    // `try_unwrap` succeeds only when strong_count == 1 (weak refs don't count, they will
    // just fail to upgrade afterwards). If this panics, a link was not cleared.
    match Rc::try_unwrap(node) {
        Ok(cell) => cell.into_inner().elem,
        Err(_) => panic!("node still shared: a link was not cleared"),
    }
}

impl<T> Deque<T> {
    pub fn new() -> Self {
        Deque { head: None, tail: None, len: 0 }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn push_front(&mut self, elem: T) {
        let new = Node::new(elem);
        match self.head.take() {
            Some(old) => {
                old.borrow_mut().prev = Rc::downgrade(&new);
                new.borrow_mut().next = Some(old);
            }
            None => self.tail = Some(Rc::clone(&new)),
        }
        self.head = Some(new);
        self.len += 1;
    }

    pub fn push_back(&mut self, elem: T) {
        let new = Node::new(elem);
        match self.tail.take() {
            Some(old) => {
                new.borrow_mut().prev = Rc::downgrade(&old);
                old.borrow_mut().next = Some(Rc::clone(&new));
            }
            None => self.head = Some(Rc::clone(&new)),
        }
        self.tail = Some(new);
        self.len += 1;
    }

    pub fn pop_front(&mut self) -> Option<T> {
        let old = self.head.take()?;
        // Bind the taken link first so the `RefMut` guard on `old` is dropped at the `;`.
        // Matching on `old.borrow_mut().next.take()` directly would keep the guard alive for the
        // whole `match`.
        let next = old.borrow_mut().next.take();
        match next {
            Some(next) => {
                next.borrow_mut().prev = Weak::new();
                self.head = Some(next);
            }
            None => {
                // `old` was also the tail: release that second strong ref.
                self.tail = None;
            }
        }
        self.len -= 1;
        Some(into_elem(old))
    }

    pub fn pop_back(&mut self) -> Option<T> {
        let old = self.tail.take()?;
        let prev = old.borrow().prev.upgrade();
        match prev {
            Some(prev) => {
                // `prev.next` is the other strong ref to `old`: drop it.
                prev.borrow_mut().next = None;
                self.tail = Some(prev);
            }
            None => {
                self.head = None;
            }
        }
        self.len -= 1;
        Some(into_elem(old))
    }

    /// A guard, not a `&T`: the `RefCell` must know a reader exists.
    pub fn peek_front(&self) -> Option<Ref<'_, T>> {
        self.head.as_ref().map(|n| Ref::map(n.borrow(), |n| &n.elem))
    }

    pub fn peek_back(&self) -> Option<Ref<'_, T>> {
        self.tail.as_ref().map(|n| Ref::map(n.borrow(), |n| &n.elem))
    }

    pub fn peek_front_mut(&mut self) -> Option<RefMut<'_, T>> {
        self.head.as_ref().map(|n| RefMut::map(n.borrow_mut(), |n| &mut n.elem))
    }

    /// Visits elements front to back. A closure-based API is the honest way to "iterate" here:
    /// each element is only reachable while its node's guard is held.
    pub fn for_each(&self, mut f: impl FnMut(&T)) {
        let mut cur = self.head.clone();
        while let Some(node) = cur {
            let n = node.borrow();
            f(&n.elem);
            cur = n.next.clone(); // refcount bump per step: one of the costs of this design
        }
    }

    pub fn to_vec(&self) -> Vec<T>
    where
        T: Clone,
    {
        let mut v = Vec::with_capacity(self.len);
        self.for_each(|x| v.push(x.clone()));
        v
    }
}

impl<T> Default for Deque<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for Deque<T> {
    fn drop(&mut self) {
        // The `next` chain is a strong linked list: recursive drop glue would overflow on long
        // deques. Popping is iterative and maintains every invariant.
        while self.pop_front().is_some() {}
    }
}

pub struct IntoIter<T>(Deque<T>);

impl<T> Iterator for IntoIter<T> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        self.0.pop_front()
    }
}

impl<T> DoubleEndedIterator for IntoIter<T> {
    fn next_back(&mut self) -> Option<T> {
        self.0.pop_back()
    }
}

impl<T> IntoIterator for Deque<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;
    fn into_iter(self) -> IntoIter<T> {
        IntoIter(self)
    }
}

impl<T> FromIterator<T> for Deque<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut d = Deque::new();
        for x in iter {
            d.push_back(x);
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty() {
        let mut d: Deque<i32> = Deque::new();
        assert!(d.is_empty());
        assert_eq!(d.pop_front(), None);
        assert_eq!(d.pop_back(), None);
        assert!(d.peek_front().is_none());
        assert!(d.peek_back().is_none());
    }

    #[test]
    fn push_pop_front() {
        let mut d = Deque::new();
        d.push_front(1);
        d.push_front(2);
        d.push_front(3);
        assert_eq!(d.len(), 3);
        assert_eq!(d.pop_front(), Some(3));
        assert_eq!(d.pop_front(), Some(2));
        d.push_front(4);
        assert_eq!(d.pop_front(), Some(4));
        assert_eq!(d.pop_front(), Some(1));
        assert_eq!(d.pop_front(), None);
        assert_eq!(d.len(), 0);
    }

    #[test]
    fn push_pop_back() {
        let mut d = Deque::new();
        d.push_back(1);
        d.push_back(2);
        d.push_back(3);
        assert_eq!(d.pop_back(), Some(3));
        assert_eq!(d.pop_back(), Some(2));
        d.push_back(4);
        assert_eq!(d.pop_back(), Some(4));
        assert_eq!(d.pop_back(), Some(1));
        assert_eq!(d.pop_back(), None);
    }

    #[test]
    fn mixed_ends() {
        let mut d = Deque::new();
        d.push_back(2);
        d.push_front(1);
        d.push_back(3);
        assert_eq!(d.to_vec(), [1, 2, 3]);
        assert_eq!(d.pop_back(), Some(3));
        assert_eq!(d.pop_front(), Some(1));
        assert_eq!(d.pop_back(), Some(2), "single element is both head and tail");
        assert!(d.is_empty());
        d.push_front(9);
        assert_eq!(d.pop_back(), Some(9));
    }

    #[test]
    fn peeks_are_guards() {
        let mut d: Deque<String> = ["a", "b"].map(String::from).into_iter().collect();
        assert_eq!(&*d.peek_front().unwrap(), "a");
        assert_eq!(&*d.peek_back().unwrap(), "b");
        d.peek_front_mut().unwrap().push('!');
        assert_eq!(&*d.peek_front().unwrap(), "a!");
    }

    #[test]
    fn into_iter_both_ends() {
        let d: Deque<i32> = (1..=5).collect();
        let mut it = d.into_iter();
        assert_eq!(it.next(), Some(1));
        assert_eq!(it.next_back(), Some(5));
        assert_eq!(it.collect::<Vec<_>>(), [2, 3, 4]);
    }

    #[test]
    fn no_leaks() {
        let tracker = Rc::new(());
        {
            let mut d = Deque::new();
            for i in 0..10 {
                if i % 2 == 0 {
                    d.push_back(Rc::clone(&tracker));
                } else {
                    d.push_front(Rc::clone(&tracker));
                }
            }
            d.pop_back();
            d.pop_front();
            assert_eq!(Rc::strong_count(&tracker), 9);
        }
        assert_eq!(Rc::strong_count(&tracker), 1, "every node freed: no cycles");
    }

    #[test]
    fn long_deque_drop_does_not_overflow() {
        let d: Deque<u32> = (0..500_000).collect();
        assert_eq!(d.len(), 500_000);
        drop(d);
    }
}
