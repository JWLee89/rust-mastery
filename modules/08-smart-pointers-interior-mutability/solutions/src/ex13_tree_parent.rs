//! # ex13 — A tree with parent pointers: strong down, weak up
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** a DOM-like tree where each node owns its children (`Rc`) and knows its parent
//! (`Weak`). Prove it doesn't leak: dropping the root frees the whole tree even though every
//! child points back up.
//!
//! ```text
//!            root (strong=1 from the caller)
//!           /  ^  \
//!   strong /   |   \ strong          children: RefCell<Vec<Rc<TreeNode>>>
//!         v    |weak v
//!       a  ----+    b                parent:   RefCell<Weak<TreeNode>>
//! ```
//!
//! **Concepts:** ownership direction (parents own children, never the reverse),
//! `Weak::new()` (dangling, upgrade → None), `Rc::downgrade`, `RefCell` for fields mutated
//! after construction, `Rc::ptr_eq`, iterative walks up the parent chain.
//!
//! **Hints:**
//! 1. `add_child(parent: &Rc<TreeNode>, child: Rc<TreeNode>)` is an associated fn (not a method)
//!    because it needs the parent's `Rc` to downgrade. Steps: set `child.parent` to
//!    `Rc::downgrade(parent)`, then push `child` into `parent.children`.
//! 2. `path_to_root`: start at `node.clone()`, loop `parent.borrow().upgrade()` until `None`.
//!    Note `.upgrade()` is evaluated and the `Ref` guard dropped before the next iteration.
//! 3. `detach(node)`: find the parent, `retain` children that are not `ptr_eq` to `node`, and
//!    reset `node.parent` to `Weak::new()`.
//! 4. `find(root, value)`: iterative DFS with a `Vec<Rc<TreeNode>>` stack.
//!
//! **Run:** `cargo test -p m08-exercises ex13`

use std::cell::RefCell;
use std::rc::{Rc, Weak};

#[derive(Debug)]
pub struct TreeNode {
    pub value: String,
    parent: RefCell<Weak<TreeNode>>,
    children: RefCell<Vec<Rc<TreeNode>>>,
}

impl TreeNode {
    pub fn new(value: &str) -> Rc<TreeNode> {
        Rc::new(TreeNode {
            value: value.to_string(),
            parent: RefCell::new(Weak::new()), // no allocation; upgrade() → None
            children: RefCell::new(Vec::new()),
        })
    }

    /// Attaches `child` under `parent`. If the child already had a parent, detach it first.
    pub fn add_child(parent: &Rc<TreeNode>, child: Rc<TreeNode>) {
        TreeNode::detach(&child);
        *child.parent.borrow_mut() = Rc::downgrade(parent);
        parent.children.borrow_mut().push(child);
    }

    pub fn parent(&self) -> Option<Rc<TreeNode>> {
        self.parent.borrow().upgrade()
    }

    /// Values of the children, in insertion order.
    pub fn child_values(&self) -> Vec<String> {
        self.children.borrow().iter().map(|c| c.value.clone()).collect()
    }

    pub fn child_count(&self) -> usize {
        self.children.borrow().len()
    }

    /// Values from this node up to the root, e.g. `["leaf", "mid", "root"]`.
    pub fn path_to_root(node: &Rc<TreeNode>) -> Vec<String> {
        let mut out = vec![node.value.clone()];
        let mut cur = node.parent();
        while let Some(n) = cur {
            out.push(n.value.clone());
            cur = n.parent();
        }
        out
    }

    /// Number of edges from the root (root has depth 0).
    pub fn depth(node: &Rc<TreeNode>) -> usize {
        TreeNode::path_to_root(node).len() - 1
    }

    /// Removes `node` from its parent's children (no-op for a root). Returns `true` if detached.
    pub fn detach(node: &Rc<TreeNode>) -> bool {
        // `take()` replaces the parent link with `Weak::new()` and returns the old one.
        let old = node.parent.take();
        match old.upgrade() {
            Some(parent) => {
                parent.children.borrow_mut().retain(|c| !Rc::ptr_eq(c, node));
                true
            }
            None => false,
        }
    }

    /// Depth-first search for the first node with `value`.
    pub fn find(root: &Rc<TreeNode>, value: &str) -> Option<Rc<TreeNode>> {
        let mut stack = vec![Rc::clone(root)];
        while let Some(n) = stack.pop() {
            if n.value == value {
                return Some(n);
            }
            // Push children in reverse so the leftmost child is visited first (pre-order).
            stack.extend(n.children.borrow().iter().rev().cloned());
        }
        None
    }

    /// Total number of nodes in this subtree.
    pub fn size(root: &Rc<TreeNode>) -> usize {
        let mut stack = vec![Rc::clone(root)];
        let mut n = 0;
        while let Some(node) = stack.pop() {
            n += 1;
            stack.extend(node.children.borrow().iter().cloned());
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build() -> (Rc<TreeNode>, Rc<TreeNode>, Rc<TreeNode>) {
        let root = TreeNode::new("root");
        let mid = TreeNode::new("mid");
        let leaf = TreeNode::new("leaf");
        TreeNode::add_child(&root, Rc::clone(&mid));
        TreeNode::add_child(&mid, Rc::clone(&leaf));
        TreeNode::add_child(&root, TreeNode::new("sibling"));
        (root, mid, leaf)
    }

    #[test]
    fn parent_links() {
        let (root, mid, leaf) = build();
        assert!(root.parent().is_none());
        assert!(Rc::ptr_eq(&mid.parent().unwrap(), &root));
        assert!(Rc::ptr_eq(&leaf.parent().unwrap(), &mid));
        assert_eq!(root.child_values(), ["mid", "sibling"]);
    }

    #[test]
    fn path_and_depth() {
        let (root, _mid, leaf) = build();
        assert_eq!(TreeNode::path_to_root(&leaf), ["leaf", "mid", "root"]);
        assert_eq!(TreeNode::depth(&leaf), 2);
        assert_eq!(TreeNode::depth(&root), 0);
    }

    #[test]
    fn counts_show_direction_of_ownership() {
        let (root, mid, _leaf) = build();
        assert_eq!(Rc::strong_count(&root), 1, "children hold only Weak to the parent");
        assert_eq!(Rc::weak_count(&root), 2, "mid and sibling point up");
        assert_eq!(Rc::strong_count(&mid), 2, "our local + root.children");
    }

    #[test]
    fn dropping_root_frees_everything() {
        let (root, mid, leaf) = build();
        let weak_root = Rc::downgrade(&root);
        let weak_mid = Rc::downgrade(&mid);
        drop(mid);
        drop(root);
        assert!(weak_root.upgrade().is_none(), "root freed");
        assert!(weak_mid.upgrade().is_none(), "mid freed with its parent");
        assert!(leaf.parent().is_none(), "leaf's parent link now dangles → None");
        assert_eq!(Rc::strong_count(&leaf), 1);
    }

    #[test]
    fn detach_and_reattach() {
        let (root, mid, leaf) = build();
        assert!(TreeNode::detach(&mid));
        assert!(!TreeNode::detach(&mid), "already a root");
        assert_eq!(root.child_values(), ["sibling"]);
        assert!(mid.parent().is_none());
        assert_eq!(TreeNode::path_to_root(&leaf), ["leaf", "mid"]);
        // move `leaf` directly under root
        TreeNode::add_child(&root, Rc::clone(&leaf));
        assert_eq!(mid.child_count(), 0, "add_child detaches from the old parent");
        assert_eq!(TreeNode::path_to_root(&leaf), ["leaf", "root"]);
    }

    #[test]
    fn find_and_size() {
        let (root, _mid, _leaf) = build();
        assert_eq!(TreeNode::size(&root), 4);
        let found = TreeNode::find(&root, "leaf").unwrap();
        assert_eq!(TreeNode::depth(&found), 2);
        assert!(TreeNode::find(&root, "nope").is_none());
    }
}
