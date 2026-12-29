//! # ex10 — A persistent (immutable, structurally shared) list with `Rc`
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** the "third list" from *Too Many Lists*: `prepend` and `tail` return *new* lists that
//! share their nodes with the old one, so they never copy. Shared nodes mean shared ownership,
//! and that is `Rc`. Then write an iterative `Drop` that stops at the first node someone
//! else still owns.
//!
//! ```text
//! list1 = A -> B -> C
//! list2 = list1.tail()      =      B -> C        (shares B and C)
//! list3 = list2.prepend(X)  = X -> B -> C        (shares B and C)
//! ```
//!
//! **Concepts:** `Rc<Node<T>>`, `Rc::clone` for O(1) sharing, why you can't `pop` (you don't own
//! the nodes uniquely), `Rc::try_unwrap` (succeeds only when strong count is 1), the iterative drop.
//!
//! **Hints:**
//! 1. `prepend`: `List { head: Some(Rc::new(Node { elem, next: self.head.clone() })) }`.
//!    `Option<Rc<_>>::clone` bumps the refcount.
//! 2. `tail`: `List { head: self.head.as_ref().and_then(|n| n.next.clone()) }`.
//! 3. `head`: `self.head.as_deref().map(|n| &n.elem)`.
//! 4. `Iter` is identical to ex09's, with `as_deref()` on `Option<Rc<Node<T>>>`.
//! 5. `Drop`: loop `while let Some(node) = cur { match Rc::try_unwrap(node) { Ok(mut n) => cur = n.next.take(), Err(_) => break } }`.
//!
//! **Heads-up:** until your `Drop` is iterative, the `*_does_not_overflow` test overflows the
//! stack, and a stack overflow aborts the *whole* test binary (not just that test). Work on the
//! rest first with `cargo test -p m08-exercises ex10 -- --skip overflow`.
//!
//! **Run:** `cargo test -p m08-exercises ex10`

use std::rc::Rc;

pub struct List<T> {
    head: Link<T>,
}

type Link<T> = Option<Rc<Node<T>>>;

struct Node<T> {
    elem: T,
    next: Link<T>,
}

impl<T> List<T> {
    pub fn new() -> Self {
        List { head: None }
    }

    /// New list with `elem` in front of `self`. `self` stays valid and unchanged.
    pub fn prepend(&self, elem: T) -> List<T> {
        // O(1): one allocation for the new node, one refcount increment for the shared tail.
        List { head: Some(Rc::new(Node { elem, next: self.head.clone() })) }
    }

    /// New list without the first element (empty if `self` is empty).
    pub fn tail(&self) -> List<T> {
        List { head: self.head.as_ref().and_then(|node| node.next.clone()) }
    }

    pub fn head(&self) -> Option<&T> {
        self.head.as_deref().map(|node| &node.elem)
    }

    pub fn is_empty(&self) -> bool {
        self.head.is_none()
    }

    pub fn iter(&self) -> Iter<'_, T> {
        Iter { next: self.head.as_deref() }
    }

    /// How many lists/nodes point at the first node (0 for an empty list). Useful to *see* sharing.
    pub fn head_refcount(&self) -> usize {
        self.head.as_ref().map_or(0, Rc::strong_count)
    }

    /// True if both lists start at the very same node (not just equal values).
    pub fn shares_head_with(&self, other: &List<T>) -> bool {
        match (&self.head, &other.head) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl<T> Default for List<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Clone for List<T> {
    // O(1): a list "clone" is just another owner of the same head. Manual impl so that
    // `T: Clone` isn't required (derive would add that bound).
    fn clone(&self) -> Self {
        List { head: self.head.clone() }
    }
}

impl<T> Drop for List<T> {
    fn drop(&mut self) {
        let mut cur = self.head.take();
        while let Some(node) = cur {
            // We may only tear down nodes that we own uniquely. The first shared node belongs
            // (also) to another list; dropping our `Rc` just decrements its count, so we stop.
            match Rc::try_unwrap(node) {
                Ok(mut node) => cur = node.next.take(),
                Err(_shared) => break, // `_shared` dropped here: count - 1, nothing freed
            }
        }
    }
}

pub struct Iter<'a, T> {
    next: Option<&'a Node<T>>,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> {
        self.next.map(|node| {
            self.next = node.next.as_deref();
            &node.elem
        })
    }
}

impl<T> FromIterator<T> for List<T> {
    /// Builds a list whose iteration order equals the input order.
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let items: Vec<T> = iter.into_iter().collect();
        let mut list = List::new();
        for x in items.into_iter().rev() {
            list = list.prepend(x);
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        let list = List::new();
        assert_eq!(list.head(), None);
        let list = list.prepend(1).prepend(2).prepend(3);
        assert_eq!(list.head(), Some(&3));
        let list = list.tail();
        assert_eq!(list.head(), Some(&2));
        let list = list.tail();
        assert_eq!(list.head(), Some(&1));
        let list = list.tail();
        assert_eq!(list.head(), None);
        let list = list.tail(); // tail of empty is empty
        assert!(list.is_empty());
    }

    #[test]
    fn old_versions_stay_valid() {
        let a: List<i32> = [1, 2, 3].into_iter().collect();
        let b = a.prepend(0);
        let c = a.tail();
        assert_eq!(a.iter().copied().collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(b.iter().copied().collect::<Vec<_>>(), [0, 1, 2, 3]);
        assert_eq!(c.iter().copied().collect::<Vec<_>>(), [2, 3]);
    }

    #[test]
    fn nodes_are_shared_not_copied() {
        let a: List<i32> = [1, 2, 3].into_iter().collect();
        assert_eq!(a.head_refcount(), 1);
        let b = a.prepend(0);
        assert_eq!(a.head_refcount(), 2, "a's head is now also b's second node");
        assert!(b.tail().shares_head_with(&a));
        let a2 = a.clone();
        assert!(a2.shares_head_with(&a));
        assert_eq!(a.head_refcount(), 3);
        drop(b);
        drop(a2);
        assert_eq!(a.head_refcount(), 1);
    }

    #[test]
    fn drop_frees_only_unshared_prefix() {
        let tracker = Rc::new(());
        let base: List<Rc<()>> = (0..5).map(|_| Rc::clone(&tracker)).collect();
        let longer = base.prepend(Rc::clone(&tracker)).prepend(Rc::clone(&tracker));
        assert_eq!(Rc::strong_count(&tracker), 8);
        drop(longer); // frees its 2 own nodes, stops at `base`'s head
        assert_eq!(Rc::strong_count(&tracker), 6);
        assert_eq!(base.iter().count(), 5);
        drop(base);
        assert_eq!(Rc::strong_count(&tracker), 1);
    }

    #[test]
    fn long_list_drop_does_not_overflow() {
        let mut list = List::new();
        for i in 0..1_000_000 {
            list = list.prepend(i);
        }
        drop(list);
    }

    #[test]
    fn collect_preserves_order() {
        let l: List<char> = "abc".chars().collect();
        assert_eq!(l.iter().collect::<String>(), "abc");
    }
}
