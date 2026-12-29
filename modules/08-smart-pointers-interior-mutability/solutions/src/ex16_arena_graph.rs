//! # ex16 — A dependency graph via arena + indices (the preferred idiom for graphs)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** a build-system style dependency graph: tasks are nodes with names, and an edge
//! `a → b` means "a must run before b". Cycles are *representable* (no ownership problem
//! at all, unlike `Rc`), so we must detect them. Implement topological ordering (Kahn's
//! algorithm), shortest path by BFS, and removal using tombstones.
//!
//! **Concepts:** `Vec<Node>` + adjacency lists of `TaskId`; `HashMap<String, TaskId>` for name
//! lookup; BFS with `VecDeque` and a `prev: Vec<Option<TaskId>>` array to rebuild the path;
//! in-degree counting; tombstoning (`Option<Node>`) so existing ids stay valid after removal.
//!
//! **Hints:**
//! 1. `add_task` returns the existing id if the name is known (idempotent).
//! 2. `add_dep(before, after)` pushes `after` into `before`'s `out` list (skip duplicates).
//! 3. `topo_order`: compute `indeg` for live nodes, queue every live node with indeg 0, pop,
//!    output, decrement neighbours, enqueue those that hit 0. If you output fewer than the live
//!    count, the remaining nodes are on (or behind) a cycle: return `Err(those ids)`.
//!    For determinism, seed the queue in id order.
//! 4. `shortest_path(from, to)`: standard BFS. Walk `prev` back from `to` and reverse.
//! 5. `remove(id)`: set `nodes[id] = None`, delete the name, and `retain` every remaining out-list.
//!
//! **Run:** `cargo test -p m08-exercises ex16`

use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TaskId(usize);

#[derive(Debug)]
struct Task {
    name: String,
    out: Vec<TaskId>,
}

#[derive(Debug, Default)]
pub struct DepGraph {
    // `None` = removed (tombstone). Ids are never reused, so a stale id can't silently point at a
    // *different* task. It points at `None` instead, which we can detect.
    nodes: Vec<Option<Task>>,
    by_name: HashMap<String, TaskId>,
}

impl DepGraph {
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of live tasks.
    pub fn len(&self) -> usize {
        self.by_name.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_name.is_empty()
    }

    pub fn add_task(&mut self, name: &str) -> TaskId {
        if let Some(&id) = self.by_name.get(name) {
            return id;
        }
        let id = TaskId(self.nodes.len());
        self.nodes.push(Some(Task { name: name.to_string(), out: Vec::new() }));
        self.by_name.insert(name.to_string(), id);
        id
    }

    pub fn id(&self, name: &str) -> Option<TaskId> {
        self.by_name.get(name).copied()
    }

    pub fn name(&self, id: TaskId) -> Option<&str> {
        self.nodes.get(id.0)?.as_ref().map(|t| t.name.as_str())
    }

    fn task(&self, id: TaskId) -> Option<&Task> {
        self.nodes.get(id.0)?.as_ref()
    }

    /// `before` must run before `after`. Returns `false` if either id is dead/invalid.
    pub fn add_dep(&mut self, before: TaskId, after: TaskId) -> bool {
        if self.task(after).is_none() {
            return false;
        }
        match self.nodes.get_mut(before.0).and_then(Option::as_mut) {
            Some(t) => {
                if !t.out.contains(&after) {
                    t.out.push(after);
                }
                true
            }
            None => false,
        }
    }

    /// Direct successors of `id` (empty for dead ids).
    pub fn successors(&self, id: TaskId) -> &[TaskId] {
        self.task(id).map_or(&[], |t| &t.out)
    }

    /// Kahn's algorithm. `Ok(order)` lists every live task such that all edges go forward.
    /// `Err(stuck)` lists (in id order) the tasks that could not be scheduled because of a cycle.
    pub fn topo_order(&self) -> Result<Vec<TaskId>, Vec<TaskId>> {
        let n = self.nodes.len();
        let mut indeg = vec![0usize; n];
        for t in self.nodes.iter().flatten() {
            for &s in &t.out {
                indeg[s.0] += 1;
            }
        }
        let live = |i: usize| self.nodes[i].is_some();
        let mut queue: VecDeque<TaskId> = (0..n).filter(|&i| live(i) && indeg[i] == 0).map(TaskId).collect();
        let mut order = Vec::with_capacity(self.len());
        while let Some(id) = queue.pop_front() {
            order.push(id);
            for &s in self.successors(id) {
                indeg[s.0] -= 1;
                if indeg[s.0] == 0 {
                    queue.push_back(s);
                }
            }
        }
        if order.len() == self.len() {
            Ok(order)
        } else {
            Err((0..n).filter(|&i| live(i) && indeg[i] > 0).map(TaskId).collect())
        }
    }

    /// Fewest-edges path from `from` to `to` (inclusive), or `None` if unreachable.
    pub fn shortest_path(&self, from: TaskId, to: TaskId) -> Option<Vec<TaskId>> {
        self.task(from)?;
        self.task(to)?;
        let mut prev: Vec<Option<TaskId>> = vec![None; self.nodes.len()];
        let mut seen = vec![false; self.nodes.len()];
        let mut queue = VecDeque::from([from]);
        seen[from.0] = true;
        while let Some(id) = queue.pop_front() {
            if id == to {
                let mut path: Vec<TaskId> = std::iter::successors(Some(to), |n| prev[n.0]).collect();
                path.reverse();
                return Some(path);
            }
            for &s in self.successors(id) {
                if !seen[s.0] {
                    seen[s.0] = true;
                    prev[s.0] = Some(id);
                    queue.push_back(s);
                }
            }
        }
        None
    }

    /// Removes a task and every edge touching it. Other ids stay valid.
    pub fn remove(&mut self, id: TaskId) -> bool {
        let Some(task) = self.nodes.get_mut(id.0).and_then(Option::take) else {
            return false;
        };
        self.by_name.remove(&task.name);
        for t in self.nodes.iter_mut().flatten() {
            t.out.retain(|&s| s != id);
        }
        true
    }

    /// Convenience for tests: names in the given id order.
    pub fn names(&self, ids: &[TaskId]) -> Vec<&str> {
        ids.iter().filter_map(|&id| self.name(id)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build() -> DepGraph {
        // fetch → compile → test → package
        //          compile → lint
        let mut g = DepGraph::new();
        let fetch = g.add_task("fetch");
        let compile = g.add_task("compile");
        let test = g.add_task("test");
        let package = g.add_task("package");
        let lint = g.add_task("lint");
        g.add_dep(fetch, compile);
        g.add_dep(compile, test);
        g.add_dep(test, package);
        g.add_dep(compile, lint);
        g
    }

    fn position(order: &[TaskId], id: TaskId) -> usize {
        order.iter().position(|&x| x == id).unwrap()
    }

    #[test]
    fn add_task_is_idempotent() {
        let mut g = DepGraph::new();
        let a = g.add_task("a");
        assert_eq!(g.add_task("a"), a);
        assert_eq!(g.len(), 1);
        assert_eq!(g.name(a), Some("a"));
        assert_eq!(g.id("zzz"), None);
    }

    #[test]
    fn duplicate_edges_ignored() {
        let mut g = DepGraph::new();
        let a = g.add_task("a");
        let b = g.add_task("b");
        assert!(g.add_dep(a, b));
        assert!(g.add_dep(a, b));
        assert_eq!(g.successors(a), &[b]);
    }

    #[test]
    fn topo_order_respects_edges() {
        let g = build();
        let order = g.topo_order().unwrap();
        assert_eq!(order.len(), 5);
        for (before, after) in [("fetch", "compile"), ("compile", "test"), ("test", "package"), ("compile", "lint")] {
            assert!(position(&order, g.id(before).unwrap()) < position(&order, g.id(after).unwrap()));
        }
        assert_eq!(g.names(&order), ["fetch", "compile", "test", "lint", "package"]);
    }

    #[test]
    fn cycles_are_reported() {
        let mut g = build();
        let package = g.id("package").unwrap();
        let compile = g.id("compile").unwrap();
        g.add_dep(package, compile); // compile → test → package → compile
        let stuck = g.topo_order().unwrap_err();
        assert_eq!(g.names(&stuck), ["compile", "test", "package", "lint"]);
    }

    #[test]
    fn shortest_path_bfs() {
        let mut g = build();
        let fetch = g.id("fetch").unwrap();
        let package = g.id("package").unwrap();
        let lint = g.id("lint").unwrap();
        let path = g.shortest_path(fetch, package).unwrap();
        assert_eq!(g.names(&path), ["fetch", "compile", "test", "package"]);
        assert_eq!(g.shortest_path(fetch, fetch), Some(vec![fetch]));
        assert_eq!(g.shortest_path(package, fetch), None, "edges are directed");
        g.add_dep(fetch, package); // shortcut
        assert_eq!(g.names(&g.shortest_path(fetch, package).unwrap()), ["fetch", "package"]);
        assert_eq!(g.names(&g.shortest_path(fetch, lint).unwrap()), ["fetch", "compile", "lint"]);
    }

    #[test]
    fn remove_keeps_other_ids_valid() {
        let mut g = build();
        let test = g.id("test").unwrap();
        let package = g.id("package").unwrap();
        let fetch = g.id("fetch").unwrap();
        assert!(g.remove(test));
        assert!(!g.remove(test), "already removed");
        assert_eq!(g.len(), 4);
        assert_eq!(g.name(test), None);
        assert_eq!(g.name(package), Some("package"), "ids are not shifted");
        assert_eq!(g.shortest_path(fetch, package), None, "edges through `test` are gone");
        assert!(!g.add_dep(fetch, test), "can't link to a tombstone");
        let order = g.topo_order().unwrap();
        assert_eq!(order.len(), 4);
    }

    #[test]
    fn readd_after_remove_gets_fresh_id() {
        let mut g = build();
        let old = g.id("lint").unwrap();
        g.remove(old);
        let new = g.add_task("lint");
        assert_ne!(old, new, "ids are never reused");
    }
}
