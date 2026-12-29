//! # ex11 — Binary search tree with `Option<Box<Node>>`
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** an ordered set `BstSet<T: Ord>` with `insert`, `contains`, `min`, `max`, `len`,
//! `height`, `remove`, and an in-order borrowing iterator. Write `insert`/`contains`/`remove`
//! **iteratively** with a cursor of type `&mut Option<Box<Node>>`. That is the idiomatic way to
//! walk-and-mutate an owned tree.
//!
//! **Concepts:** the "cursor over `&mut Link`" pattern, `Ordering` with `match x.cmp(&y)`,
//! `Option::take` to detach subtrees, stack-based in-order traversal, unbalanced worst case
//! (sorted input → height n → recursive algorithms overflow; see the Drop note).
//!
//! **Hints:**
//! 1. Insert: `let mut cur = &mut self.root; while let Some(node) = cur { cur = match ... { Less => &mut node.left, ... Equal => return false } } *cur = Some(Box::new(Node::new(value)));`
//! 2. `contains` is the same walk with `&Link` and no mutation.
//! 3. `remove`: walk the cursor to the link that holds the value. Then take the node out:
//!    - no left child → replace the link with the right subtree (and vice versa)
//!    - two children → detach the minimum of the right subtree (walk left from `node.right`)
//!      and put its value into `node`.
//! 4. In-order `Iter`: keep a `Vec<&Node>` stack. `push_left(node)` pushes a node and all its left
//!    descendants. `next` pops one, yields it, and calls `push_left` on its right child.
//! 5. `Drop`: a degenerate tree is a linked list, so tear it down with an explicit stack.
//!
//! **Heads-up:** until your `Drop` is iterative, the `*_does_not_overflow` test overflows the
//! stack, and a stack overflow aborts the *whole* test binary (not just that test). Work on the
//! rest first with `cargo test -p m08-exercises ex11 -- --skip overflow`.
//!
//! **Run:** `cargo test -p m08-exercises ex11`

use std::cmp::Ordering;

type Link<T> = Option<Box<Node<T>>>;

struct Node<T> {
    value: T,
    left: Link<T>,
    right: Link<T>,
}

impl<T> Node<T> {
    fn new(value: T) -> Self {
        Node { value, left: None, right: None }
    }
}

pub struct BstSet<T> {
    root: Link<T>,
    len: usize,
}

impl<T: Ord> BstSet<T> {
    pub fn new() -> Self {
        BstSet { root: None, len: 0 }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns `true` if the value was newly inserted, `false` if it was already present.
    pub fn insert(&mut self, value: T) -> bool {
        // `cur` is a mutable reference *to a link*, the slot where a child may live. When we
        // find an empty slot we write the new node directly into it. No parent pointers needed.
        let mut cur = &mut self.root;
        while let Some(node) = cur {
            cur = match value.cmp(&node.value) {
                Ordering::Less => &mut node.left,
                Ordering::Greater => &mut node.right,
                Ordering::Equal => return false,
            };
        }
        *cur = Some(Box::new(Node::new(value)));
        self.len += 1;
        true
    }

    pub fn contains(&self, value: &T) -> bool {
        let mut cur = &self.root;
        while let Some(node) = cur {
            cur = match value.cmp(&node.value) {
                Ordering::Less => &node.left,
                Ordering::Greater => &node.right,
                Ordering::Equal => return true,
            };
        }
        false
    }

    pub fn min(&self) -> Option<&T> {
        let mut node = self.root.as_deref()?;
        while let Some(left) = node.left.as_deref() {
            node = left;
        }
        Some(&node.value)
    }

    pub fn max(&self) -> Option<&T> {
        let mut node = self.root.as_deref()?;
        while let Some(right) = node.right.as_deref() {
            node = right;
        }
        Some(&node.value)
    }

    /// Number of nodes on the longest root-to-leaf path (0 for an empty tree).
    /// Iterative (level-order) so degenerate trees can't overflow the stack.
    pub fn height(&self) -> usize {
        let mut level: Vec<&Node<T>> = self.root.as_deref().into_iter().collect();
        let mut h = 0;
        while !level.is_empty() {
            h += 1;
            level = level
                .iter()
                .flat_map(|n| [n.left.as_deref(), n.right.as_deref()])
                .flatten()
                .collect();
        }
        h
    }

    /// Removes `value`. Returns `true` if it was present.
    pub fn remove(&mut self, value: &T) -> bool {
        // 1. Walk the cursor to the link holding `value`.
        let mut cur = &mut self.root;
        loop {
            match cur {
                None => return false,
                Some(node) => match value.cmp(&node.value) {
                    Ordering::Less => cur = &mut cur.as_mut().unwrap().left,
                    Ordering::Greater => cur = &mut cur.as_mut().unwrap().right,
                    Ordering::Equal => break,
                },
            }
        }
        // (The `cur.as_mut().unwrap()` re-derivation above sidesteps a current borrow-checker
        // limitation, NLL problem case #3: if we assigned `cur = &mut node.left` directly, `cur`
        // would still be considered borrowed in the `break` path.)

        // 2. Detach the node and splice its children back in.
        let mut node = cur.take().expect("loop breaks only on Some");
        *cur = match (node.left.take(), node.right.take()) {
            (None, None) => None,
            (Some(l), None) => Some(l),
            (None, Some(r)) => Some(r),
            (Some(l), Some(r)) => {
                // Two children: replace with the in-order successor (min of right subtree).
                let mut right = Some(r);
                let succ = Self::take_min(&mut right);
                node.value = succ;
                node.left = Some(l);
                node.right = right;
                Some(node)
            }
        };
        self.len -= 1;
        true
    }

    /// Detaches the minimum node of a non-empty subtree and returns its value.
    fn take_min(link: &mut Link<T>) -> T {
        let mut cur = link;
        while cur.as_ref().is_some_and(|n| n.left.is_some()) {
            cur = &mut cur.as_mut().unwrap().left;
        }
        let mut min = cur.take().expect("non-empty subtree");
        *cur = min.right.take(); // the min has no left child; lift its right subtree
        min.value
    }

    pub fn iter(&self) -> Iter<'_, T> {
        let mut it = Iter { stack: Vec::new() };
        it.push_left(self.root.as_deref());
        it
    }
}

impl<T: Ord> Default for BstSet<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Ord> FromIterator<T> for BstSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut s = BstSet::new();
        for x in iter {
            s.insert(x);
        }
        s
    }
}

impl<T> Drop for BstSet<T> {
    fn drop(&mut self) {
        // Explicit stack instead of recursion: inserting sorted data yields a height-n "list".
        let mut stack: Vec<Box<Node<T>>> = self.root.take().into_iter().collect();
        while let Some(mut node) = stack.pop() {
            stack.extend(node.left.take());
            stack.extend(node.right.take());
            // `node` dropped here with no children attached.
        }
    }
}

/// In-order (sorted) borrowing iterator.
pub struct Iter<'a, T> {
    stack: Vec<&'a Node<T>>,
}

impl<'a, T> Iter<'a, T> {
    fn push_left(&mut self, mut node: Option<&'a Node<T>>) {
        while let Some(n) = node {
            self.stack.push(n);
            node = n.left.as_deref();
        }
    }
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> {
        let node = self.stack.pop()?;
        self.push_left(node.right.as_deref());
        Some(&node.value)
    }
}

impl<'a, T: Ord> IntoIterator for &'a BstSet<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;
    fn into_iter(self) -> Iter<'a, T> {
        self.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted<T: Ord + Clone>(s: &BstSet<T>) -> Vec<T> {
        s.iter().cloned().collect()
    }

    #[test]
    fn insert_and_contains() {
        let mut s = BstSet::new();
        assert!(s.is_empty());
        assert!(s.insert(5));
        assert!(s.insert(3));
        assert!(s.insert(8));
        assert!(!s.insert(5), "duplicates rejected");
        assert_eq!(s.len(), 3);
        assert!(s.contains(&3));
        assert!(s.contains(&8));
        assert!(!s.contains(&4));
    }

    #[test]
    fn min_max() {
        let s: BstSet<i32> = [5, 3, 8, 1, 4, 9].into_iter().collect();
        assert_eq!(s.min(), Some(&1));
        assert_eq!(s.max(), Some(&9));
        let e: BstSet<i32> = BstSet::new();
        assert_eq!(e.min(), None);
        assert_eq!(e.max(), None);
    }

    #[test]
    fn iter_is_sorted() {
        let s: BstSet<i32> = [50, 30, 70, 20, 40, 60, 80, 35].into_iter().collect();
        assert_eq!(sorted(&s), [20, 30, 35, 40, 50, 60, 70, 80]);
        let mut n = 0;
        for _ in &s {
            n += 1;
        }
        assert_eq!(n, 8);
    }

    #[test]
    fn height_balanced_vs_degenerate() {
        let balanced: BstSet<i32> = [4, 2, 6, 1, 3, 5, 7].into_iter().collect();
        assert_eq!(balanced.height(), 3);
        let list_like: BstSet<i32> = (1..=7).collect();
        assert_eq!(list_like.height(), 7);
        assert_eq!(BstSet::<i32>::new().height(), 0);
    }

    #[test]
    fn remove_leaf_one_child_two_children() {
        let mut s: BstSet<i32> = [50, 30, 70, 20, 40, 60, 80, 35].into_iter().collect();
        assert!(s.remove(&20)); // leaf
        assert!(s.remove(&40)); // one child (35)
        assert!(s.remove(&50)); // root with two children
        assert!(!s.remove(&50));
        assert!(!s.remove(&999));
        assert_eq!(sorted(&s), [30, 35, 60, 70, 80]);
        assert_eq!(s.len(), 5);
    }

    #[test]
    fn remove_everything() {
        let vals = [8, 3, 10, 1, 6, 14, 4, 7, 13];
        let mut s: BstSet<i32> = vals.into_iter().collect();
        for (i, v) in vals.iter().enumerate() {
            assert!(s.remove(v));
            assert!(!s.contains(v));
            assert_eq!(s.len(), vals.len() - i - 1);
            let rest = sorted(&s);
            assert!(rest.windows(2).all(|w| w[0] < w[1]), "still a BST: {rest:?}");
        }
        assert!(s.is_empty());
        assert_eq!(s.min(), None);
    }

    #[test]
    fn works_with_strings() {
        let s: BstSet<String> = ["pear", "apple", "fig"].map(String::from).into_iter().collect();
        assert!(s.contains(&"fig".to_string()));
        assert_eq!(sorted(&s), ["apple", "fig", "pear"]);
    }

    #[test]
    fn degenerate_tree_drop_does_not_overflow() {
        // Inserting sorted data through `insert` is O(n^2), so build a right-leaning chain
        // of 1,000,000 nodes directly (tests can see private fields).
        let mut s: BstSet<u32> = BstSet::new();
        let mut cur = &mut s.root;
        for i in 0..1_000_000 {
            cur = &mut cur.insert(Box::new(Node::new(i))).right;
        }
        s.len = 1_000_000;
        assert_eq!(s.max(), Some(&999_999));
        assert_eq!(s.min(), Some(&0));
        drop(s);
    }
}
