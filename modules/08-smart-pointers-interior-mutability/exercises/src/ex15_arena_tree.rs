//! # ex15 — The same parent-pointer tree, arena style: `Vec<Node>` + `NodeId`
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** redo ex13 without `Rc`, `Weak` or `RefCell`. All nodes live in one `Vec`, and links
//! are `NodeId(u32)` indices. Then add operations that were awkward with `Rc<RefCell>`:
//! lowest common ancestor, re-parenting, and a pre-order walk that returns plain `&T`.
//!
//! ```text
//!   nodes: [ 0:root{parent:None, children:[1,2]} | 1:a{parent:0, children:[3]} | 2:b{..} | 3:c{..} ]
//! ```
//!
//! **Concepts:** indices instead of pointers (no refcounts, no borrow flags, one allocation,
//! cache-friendly, trivially `Clone`/`Send`); `&mut self` methods mutate freely; the cost is that a
//! stale `NodeId` is a logic error the compiler can't catch (see the README on generational indices).
//!
//! **Hints:**
//! 1. `add(&mut self, value, parent: Option<NodeId>) -> NodeId`: id = `NodeId(self.nodes.len() as u32)`,
//!    push the node, then `self.nodes[p].children.push(id)`.
//! 2. `ancestors(id)`: follow `parent` until `None`, collecting ids.
//! 3. `lca(a, b)`: collect the ancestors of `a` (including `a`) into a `HashSet`, then walk
//!    up from `b` until you hit one.
//! 4. `reparent(child, new_parent)`: reject if `new_parent` is `child` or a descendant of it
//!    (that is, `child` is among `new_parent`'s ancestors). Otherwise remove the child from its
//!    old parent's `children` and push it onto the new one's.
//! 5. `preorder(root) -> Vec<&T>`: explicit stack of ids; push children reversed.
//!
//! **Run:** `cargo test -p m08-exercises ex15`

use std::collections::HashSet;

/// `u32` halves the size of each link vs `usize`/pointers. 4 billion nodes is plenty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(u32);

impl NodeId {
    fn idx(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone)]
struct Node<T> {
    value: T,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
}

#[derive(Debug, Clone)]
pub struct ArenaTree<T> {
    nodes: Vec<Node<T>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReparentError {
    /// The move would make a node its own ancestor (a cycle).
    WouldCreateCycle,
}

impl<T> ArenaTree<T> {
    pub fn new() -> Self {
        ArenaTree { nodes: Vec::new() }
    }

    pub fn len(&self) -> usize {
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// Adds a node, optionally under `parent`. Panics if `parent` is not a valid id.
    pub fn add(&mut self, value: T, parent: Option<NodeId>) -> NodeId {
        todo!()
    }

    pub fn value(&self, id: NodeId) -> &T {
        todo!()
    }

    pub fn value_mut(&mut self, id: NodeId) -> &mut T {
        todo!()
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        todo!()
    }

    pub fn children(&self, id: NodeId) -> &[NodeId] {
        todo!()
    }

    /// `id` itself, then its parent, grandparent, ... up to the root.
    pub fn ancestors(&self, id: NodeId) -> Vec<NodeId> {
        todo!()
    }

    pub fn depth(&self, id: NodeId) -> usize {
        todo!()
    }

    /// Lowest common ancestor, or `None` if the nodes are in different trees of the forest.
    pub fn lca(&self, a: NodeId, b: NodeId) -> Option<NodeId> {
        todo!()
    }

    /// Moves `child` (with its subtree) under `new_parent`.
    pub fn reparent(&mut self, child: NodeId, new_parent: NodeId) -> Result<(), ReparentError> {
        todo!()
    }

    /// Pre-order values of the subtree rooted at `root`: plain `&T`, no guards.
    pub fn preorder(&self, root: NodeId) -> Vec<&T> {
        todo!()
    }

    /// Applies `f` to every value in the subtree. Easy with `&mut self` + indices.
    pub fn map_subtree(&mut self, root: NodeId, mut f: impl FnMut(&mut T)) {
        todo!()
    }
}

impl<T> Default for ArenaTree<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    //        root
    //       /    \
    //      a      b
    //     / \      \
    //    c   d      e
    fn build() -> (ArenaTree<&'static str>, [NodeId; 6]) {
        let mut t = ArenaTree::new();
        let root = t.add("root", None);
        let a = t.add("a", Some(root));
        let b = t.add("b", Some(root));
        let c = t.add("c", Some(a));
        let d = t.add("d", Some(a));
        let e = t.add("e", Some(b));
        (t, [root, a, b, c, d, e])
    }

    #[test]
    fn structure() {
        let (t, [root, a, b, c, ..]) = build();
        assert_eq!(t.len(), 6);
        assert_eq!(t.parent(root), None);
        assert_eq!(t.parent(c), Some(a));
        assert_eq!(t.children(root), &[a, b]);
        assert_eq!(*t.value(c), "c");
    }

    #[test]
    fn ancestors_and_depth() {
        let (t, [root, a, _, c, ..]) = build();
        assert_eq!(t.ancestors(c), [c, a, root]);
        assert_eq!(t.depth(c), 2);
        assert_eq!(t.depth(root), 0);
    }

    #[test]
    fn lowest_common_ancestor() {
        let (mut t, [root, a, b, c, d, e]) = build();
        assert_eq!(t.lca(c, d), Some(a));
        assert_eq!(t.lca(c, e), Some(root));
        assert_eq!(t.lca(a, c), Some(a));
        assert_eq!(t.lca(b, b), Some(b));
        let other_root = t.add("island", None);
        assert_eq!(t.lca(other_root, c), None);
    }

    #[test]
    fn preorder_walk() {
        let (t, [root, a, ..]) = build();
        assert_eq!(t.preorder(root), [&"root", &"a", &"c", &"d", &"b", &"e"]);
        assert_eq!(t.preorder(a), [&"a", &"c", &"d"]);
    }

    #[test]
    fn reparent_moves_subtree() {
        let (mut t, [root, a, b, _, d, e]) = build();
        assert_eq!(t.reparent(a, e), Ok(()));
        assert_eq!(t.children(root), &[b]);
        assert_eq!(t.ancestors(d), [d, a, e, b, root]);
        assert_eq!(t.preorder(root), [&"root", &"b", &"e", &"a", &"c", &"d"]);
    }

    #[test]
    fn reparent_rejects_cycles() {
        let (mut t, [root, a, _, c, ..]) = build();
        assert_eq!(t.reparent(a, c), Err(ReparentError::WouldCreateCycle));
        assert_eq!(t.reparent(a, a), Err(ReparentError::WouldCreateCycle));
        assert_eq!(t.reparent(root, a), Err(ReparentError::WouldCreateCycle));
        assert_eq!(t.parent(a), Some(root), "unchanged after a rejected move");
    }

    #[test]
    fn mutate_through_mut_self() {
        let mut t = ArenaTree::new();
        let r = t.add(1, None);
        let x = t.add(2, Some(r));
        let _y = t.add(3, Some(x));
        let other = t.add(100, None);
        t.map_subtree(x, |v| *v *= 10);
        *t.value_mut(r) += 1;
        assert_eq!(t.preorder(r), [&2, &20, &30]);
        assert_eq!(*t.value(other), 100);
    }

    #[test]
    fn arena_is_clone_and_send() {
        fn assert_send<T: Send>(_: &T) {}
        let (t, [root, ..]) = build();
        assert_send(&t); // an Rc-based tree could never be Send
        let copy = t.clone(); // deep copy, links stay valid because they are indices
        assert_eq!(copy.preorder(root), t.preorder(root));
    }
}
