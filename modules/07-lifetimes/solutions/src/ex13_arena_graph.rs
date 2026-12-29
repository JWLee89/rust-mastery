//! # ex13 — arena-style graph: indices instead of references
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** build a directed graph (cycles allowed!) where nodes live in one `Vec` (the arena)
//! and edges are `NodeId(usize)` handles. No `Rc`, no `RefCell`, no lifetimes on the graph type.
//!
//! **Concepts:** "indices instead of references" — the #1 borrow-checker escape hatch for
//! graphs/trees/ECS; newtype IDs; borrowing two nodes mutably at once (`get_disjoint_mut`);
//! two-pass updates (snapshot, then write) to avoid read-while-write conflicts.
//!
//! **Hints:**
//! 1. `nodes: Vec<Node<T>>`, `Node { data: T, edges: Vec<NodeId> }`. `add_node` returns
//!    `NodeId(nodes.len())` *before* pushing.
//! 2. `neighbors(&self, id) -> impl Iterator<Item = NodeId> + '_`: `self.nodes[id.0].edges.iter().copied()`.
//! 3. BFS: `VecDeque` + `visited: Vec<bool>` indexed by id. Visit neighbours in edge-insertion order.
//! 4. `pair_mut`: `self.nodes.get_disjoint_mut([a.0, b.0])`.
//! 5. `absorb_in_neighbors`: first compute every node's increment from the OLD values (immutable
//!    pass), then apply them (mutable pass).
//!
//! **Run:** `cargo test -p m07-exercises ex13`

use std::collections::VecDeque;
use std::ops::AddAssign;

/// A handle into a `Graph`. `Copy` + 8 bytes: pass it around freely; it borrows nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub usize);

#[derive(Debug, Clone)]
struct Node<T> {
    data: T,
    edges: Vec<NodeId>,
}

#[derive(Debug, Clone)]
pub struct Graph<T> {
    nodes: Vec<Node<T>>,
}

impl<T> Default for Graph<T> {
    // Manual impl: `#[derive(Default)]` would add an unnecessary `T: Default` bound.
    fn default() -> Self {
        Graph { nodes: Vec::new() }
    }
}

impl<T> Graph<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn add_node(&mut self, data: T) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node {
            data,
            edges: Vec::new(),
        });
        id
    }

    /// Directed edge `from -> to`. Panics if either id is invalid; an invalid `to` must panic
    /// with a message containing `"invalid target"` (an invalid `from` panics via indexing).
    pub fn add_edge(&mut self, from: NodeId, to: NodeId) {
        assert!(to.0 < self.nodes.len(), "invalid target {to:?}");
        self.nodes[from.0].edges.push(to);
    }

    pub fn data(&self, id: NodeId) -> &T {
        &self.nodes[id.0].data
    }

    pub fn data_mut(&mut self, id: NodeId) -> &mut T {
        &mut self.nodes[id.0].data
    }

    /// Out-neighbours in insertion order. The iterator borrows the graph (shared).
    pub fn neighbors(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes[id.0].edges.iter().copied()
    }

    /// Breadth-first order of nodes reachable from `start` (including `start`).
    pub fn bfs(&self, start: NodeId) -> Vec<NodeId> {
        let mut visited = vec![false; self.nodes.len()];
        let mut order = Vec::new();
        let mut queue = VecDeque::from([start]);
        visited[start.0] = true;
        while let Some(id) = queue.pop_front() {
            order.push(id);
            for n in self.neighbors(id) {
                // `visited` is a separate local: no conflict with the shared borrow of `self`.
                if !std::mem::replace(&mut visited[n.0], true) {
                    queue.push_back(n);
                }
            }
        }
        order
    }

    pub fn has_path(&self, from: NodeId, to: NodeId) -> bool {
        self.bfs(from).contains(&to)
    }

    /// Two mutable data references at once. `None` if `a == b` or either is out of bounds.
    pub fn pair_mut(&mut self, a: NodeId, b: NodeId) -> Option<(&mut T, &mut T)> {
        let [na, nb] = self.nodes.get_disjoint_mut([a.0, b.0]).ok()?;
        Some((&mut na.data, &mut nb.data))
    }
}

impl<T: Copy + AddAssign> Graph<T> {
    /// Every node adds the OLD value of each node that has an edge INTO it
    /// (once per edge). All updates are based on values from before the call.
    pub fn absorb_in_neighbors(&mut self) {
        // Pass 1 (shared borrow): compute increments from old values.
        let mut incoming: Vec<Option<T>> = vec![None; self.nodes.len()];
        for node in &self.nodes {
            for &to in &node.edges {
                match &mut incoming[to.0] {
                    Some(acc) => *acc += node.data,
                    slot @ None => *slot = Some(node.data),
                }
            }
        }
        // Pass 2 (mutable borrow): apply. The shared borrow from pass 1 has ended.
        for (node, inc) in self.nodes.iter_mut().zip(incoming) {
            if let Some(inc) = inc {
                node.data += inc;
            }
        }
    }
}

// Alternative approaches:
// - `Rc<RefCell<Node>>` graphs (module 08) work, but cost a heap allocation per node, runtime
//   borrow flags, and leak on cycles unless you use `Weak`.
// - Production crates: `petgraph` (index-based, same design), `slotmap`/`generational-arena`
//   (indices + generation counters so stale IDs are detected after removals).

#[cfg(test)]
mod tests {
    use super::*;

    fn diamond() -> (Graph<i32>, [NodeId; 4]) {
        // a -> b, a -> c, b -> d, c -> d
        let mut g = Graph::new();
        let a = g.add_node(1);
        let b = g.add_node(10);
        let c = g.add_node(100);
        let d = g.add_node(1000);
        g.add_edge(a, b);
        g.add_edge(a, c);
        g.add_edge(b, d);
        g.add_edge(c, d);
        (g, [a, b, c, d])
    }

    #[test]
    fn ids_are_sequential() {
        let (g, [a, b, c, d]) = diamond();
        assert_eq!([a, b, c, d], [NodeId(0), NodeId(1), NodeId(2), NodeId(3)]);
        assert_eq!(g.len(), 4);
        assert!(!g.is_empty());
        assert!(Graph::<u8>::new().is_empty());
    }

    #[test]
    fn neighbors_in_insertion_order() {
        let (g, [a, b, c, d]) = diamond();
        assert_eq!(g.neighbors(a).collect::<Vec<_>>(), [b, c]);
        assert_eq!(g.neighbors(d).count(), 0);
    }

    #[test]
    fn bfs_order_and_cycles() {
        let (mut g, [a, b, c, d]) = diamond();
        assert_eq!(g.bfs(a), [a, b, c, d]);
        g.add_edge(d, a); // cycle
        assert_eq!(g.bfs(c), [c, d, a, b]);
    }

    #[test]
    fn self_loop_is_fine() {
        let mut g = Graph::new();
        let x = g.add_node("x");
        g.add_edge(x, x);
        assert_eq!(g.bfs(x), [x]);
        assert!(g.has_path(x, x));
    }

    #[test]
    fn has_path_directed() {
        let (g, [a, _, _, d]) = diamond();
        assert!(g.has_path(a, d));
        assert!(!g.has_path(d, a));
    }

    #[test]
    fn data_and_data_mut() {
        let (mut g, [a, ..]) = diamond();
        *g.data_mut(a) += 5;
        assert_eq!(*g.data(a), 6);
    }

    #[test]
    fn pair_mut_disjoint_only() {
        let (mut g, [a, b, ..]) = diamond();
        {
            let (x, y) = g.pair_mut(a, b).unwrap();
            std::mem::swap(x, y);
        }
        assert_eq!((*g.data(a), *g.data(b)), (10, 1));
        assert!(g.pair_mut(a, a).is_none());
        assert!(g.pair_mut(a, NodeId(99)).is_none());
    }

    #[test]
    fn absorb_uses_old_values() {
        let (mut g, [a, b, c, d]) = diamond();
        g.absorb_in_neighbors();
        assert_eq!(*g.data(a), 1); // nothing points to a
        assert_eq!(*g.data(b), 11); // 10 + old a
        assert_eq!(*g.data(c), 101); // 100 + old a
        assert_eq!(*g.data(d), 1110); // 1000 + old b (10) + old c (100)
    }

    #[test]
    fn absorb_counts_parallel_edges_and_cycles() {
        let mut g = Graph::new();
        let x = g.add_node(1);
        let y = g.add_node(2);
        g.add_edge(x, y);
        g.add_edge(x, y);
        g.add_edge(y, x);
        g.absorb_in_neighbors();
        assert_eq!(*g.data(x), 3); // 1 + old y
        assert_eq!(*g.data(y), 4); // 2 + old x twice
    }

    #[test]
    #[should_panic(expected = "invalid target")]
    fn add_edge_to_invalid_node_panics() {
        let mut g = Graph::new();
        let a = g.add_node(());
        g.add_edge(a, NodeId(5));
    }
}
