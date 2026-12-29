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
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// Returns `true` if the value was newly inserted, `false` if it was already present.
    pub fn insert(&mut self, value: T) -> bool {
        todo!()
    }

    pub fn contains(&self, value: &T) -> bool {
        todo!()
    }

    pub fn min(&self) -> Option<&T> {
        todo!()
    }

    pub fn max(&self) -> Option<&T> {
        todo!()
    }

    /// Number of nodes on the longest root-to-leaf path (0 for an empty tree).
    /// Iterative (level-order) so degenerate trees can't overflow the stack.
    pub fn height(&self) -> usize {
        todo!()
    }

    /// Removes `value`. Returns `true` if it was present.
    pub fn remove(&mut self, value: &T) -> bool {
        todo!()
    }

    /// Detaches the minimum node of a non-empty subtree and returns its value.
    fn take_min(link: &mut Link<T>) -> T {
        todo!()
    }

    pub fn iter(&self) -> Iter<'_, T> {
        todo!()
    }
}

impl<T: Ord> Default for BstSet<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Ord> FromIterator<T> for BstSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        todo!()
    }
}

impl<T> Drop for BstSet<T> {
    fn drop(&mut self) {
        // TODO. Leave no `todo!()` here: a panic inside `drop` while a failing
        // test is already unwinding aborts the whole test binary.
    }
}

/// In-order (sorted) borrowing iterator.
pub struct Iter<'a, T> {
    stack: Vec<&'a Node<T>>,
}

impl<'a, T> Iter<'a, T> {
    fn push_left(&mut self, mut node: Option<&'a Node<T>>) {
        todo!()
    }
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> {
        todo!()
    }
}

impl<'a, T: Ord> IntoIterator for &'a BstSet<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;
    fn into_iter(self) -> Iter<'a, T> {
        todo!()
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
