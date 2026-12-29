//! # ex16 — Dijkstra's shortest paths with BinaryHeap + Reverse
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** implement Dijkstra on an adjacency list with non-negative `u64` weights, then
//! reconstruct the actual path.
//!
//! **Concepts:** `BinaryHeap` is a max-heap -> wrap in `Reverse` for min-first; tuple ordering
//! `(dist, node)`; "lazy deletion" (push duplicates, skip stale entries on pop) since std's
//! heap has no decrease-key; `Vec<Option<u64>>` vs `u64::MAX` sentinels; predecessor arrays;
//! `iter::successors` to walk a parent chain; `checked_add`.
//!
//! **Graph format:** `graph[u]` is a list of `(v, weight)` edges `u -> v` (directed).
//!
//! **Hints (progressive):**
//! 1. `dist = vec![u64::MAX; n]`, `dist[src] = 0`, `heap.push(Reverse((0, src)))`.
//! 2. Pop `Reverse((d, u))`. If `d > dist[u]`, this entry is stale -> `continue`.
//! 3. For each `(v, w)`: `let nd = d + w; if nd < dist[v] { dist[v] = nd; prev[v] = Some(u); push }`.
//! 4. Path: start at `dst`, follow `prev` back to `src`, then reverse.
//!    `successors(Some(dst), |&n| prev[n]).collect::<Vec<_>>()` does the walk in one line.
//!
//! **Run:** `cargo test -p m05-exercises ex16`

use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub type Graph = Vec<Vec<(usize, u64)>>;

/// Core: distances plus predecessor array.
fn run(graph: &Graph, src: usize) -> (Vec<u64>, Vec<Option<usize>>) {
    let n = graph.len();
    let mut dist = vec![u64::MAX; n]; // MAX = "unreached" inside the algorithm only
    let mut prev = vec![None; n];
    if src >= n {
        return (dist, prev);
    }
    dist[src] = 0;
    // Reverse makes the max-heap pop the SMALLEST (dist, node). Ordering by node second is just
    // a deterministic tiebreak.
    let mut heap = BinaryHeap::new();
    heap.push(Reverse((0u64, src)));

    while let Some(Reverse((d, u))) = heap.pop() {
        if d > dist[u] {
            continue; // stale entry: we already found a shorter route to u (lazy deletion)
        }
        for &(v, w) in &graph[u] {
            // saturating_add: astronomically large weights can't wrap around to small values.
            let nd = d.saturating_add(w);
            if nd < dist[v] {
                dist[v] = nd;
                prev[v] = Some(u);
                heap.push(Reverse((nd, v)));
            }
        }
    }
    (dist, prev)
}

/// Shortest distance from `src` to every node (`None` = unreachable).
pub fn dijkstra(graph: &Graph, src: usize) -> Vec<Option<u64>> {
    let (dist, _) = run(graph, src);
    // Convert the sentinel to Option at the API boundary: callers can't misuse u64::MAX.
    dist.into_iter()
        .map(|d| (d != u64::MAX).then_some(d))
        .collect()
}

/// Shortest path `src -> dst` as (total distance, nodes including both ends).
pub fn shortest_path(graph: &Graph, src: usize, dst: usize) -> Option<(u64, Vec<usize>)> {
    if dst >= graph.len() {
        return None;
    }
    let (dist, prev) = run(graph, src);
    if dist[dst] == u64::MAX {
        return None;
    }
    let mut path: Vec<usize> = std::iter::successors(Some(dst), |&node| prev[node]).collect();
    path.reverse();
    Some((dist[dst], path))
}

/// Build a graph from an edge list `(u, v, w)` with `n` nodes; `undirected` adds both directions.
pub fn build_graph(n: usize, edges: &[(usize, usize, u64)], undirected: bool) -> Graph {
    let mut g = vec![Vec::new(); n];
    for &(u, v, w) in edges {
        g[u].push((v, w));
        if undirected {
            g[v].push((u, w));
        }
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Graph {
        // Directed edges (weight in brackets); node 4 is isolated.
        //   0 -[1]-> 1 -[3]-> 3
        //   0 -[4]-> 2 -[1]-> 3
        //            1 -[1]-> 2
        // Best 0->3 is 0->1->2->3 = 3 (not 0->1->3 = 4, not 0->2->3 = 5).
        build_graph(5, &[(0, 1, 1), (0, 2, 4), (1, 2, 1), (1, 3, 3), (2, 3, 1)], false)
    }

    #[test]
    fn distances() {
        let d = dijkstra(&sample(), 0);
        assert_eq!(d, vec![Some(0), Some(1), Some(2), Some(3), None]);
    }

    #[test]
    fn path_reconstruction() {
        assert_eq!(shortest_path(&sample(), 0, 3), Some((3, vec![0, 1, 2, 3])));
        assert_eq!(shortest_path(&sample(), 0, 0), Some((0, vec![0])));
        assert_eq!(shortest_path(&sample(), 0, 4), None);
        assert_eq!(shortest_path(&sample(), 3, 0), None); // directed
    }

    #[test]
    fn undirected_graph() {
        let g = build_graph(4, &[(0, 1, 5), (1, 2, 5), (0, 2, 20), (2, 3, 1)], true);
        assert_eq!(dijkstra(&g, 3), vec![Some(11), Some(6), Some(1), Some(0)]);
        assert_eq!(shortest_path(&g, 3, 0), Some((11, vec![3, 2, 1, 0])));
    }

    #[test]
    fn zero_weight_edges_and_parallel_edges() {
        let g = build_graph(3, &[(0, 1, 0), (1, 2, 0), (0, 2, 7), (0, 2, 3)], false);
        assert_eq!(dijkstra(&g, 0), vec![Some(0), Some(0), Some(0)]);
    }

    #[test]
    fn out_of_range_inputs() {
        let g = sample();
        assert_eq!(dijkstra(&g, 99), vec![None; 5]);
        assert_eq!(shortest_path(&g, 0, 99), None);
        assert_eq!(dijkstra(&Vec::new(), 0), vec![]);
    }

    #[test]
    fn grid_graph_matches_manhattan_distance() {
        // 10x10 grid, unit weights, 4-neighbour: distance from corner = x + y.
        let n = 10;
        let id = |x: usize, y: usize| y * n + x;
        let mut edges = Vec::new();
        for y in 0..n {
            for x in 0..n {
                if x + 1 < n {
                    edges.push((id(x, y), id(x + 1, y), 1));
                }
                if y + 1 < n {
                    edges.push((id(x, y), id(x, y + 1), 1));
                }
            }
        }
        let g = build_graph(n * n, &edges, true);
        let d = dijkstra(&g, 0);
        for y in 0..n {
            for x in 0..n {
                assert_eq!(d[id(x, y)], Some((x + y) as u64));
            }
        }
    }

    #[test]
    fn huge_weights_do_not_wrap() {
        let g = build_graph(3, &[(0, 1, u64::MAX - 1), (1, 2, 10)], false);
        let d = dijkstra(&g, 0);
        assert_eq!(d[1], Some(u64::MAX - 1));
        // 0 -> 2 would overflow; saturating to MAX means "unreachable" in our encoding.
        assert_eq!(d[2], None);
    }
}
