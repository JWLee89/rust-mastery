# Project 07 — `graphlab`: a graph-algorithm laboratory with its own file format

You will build a small library and CLI that loads graphs from text files and runs the classic algorithms on them: BFS, DFS
(recursive *and* iterative), Dijkstra, topological sort, union-find, minimum spanning tree, and strongly connected components.
Graph algorithms are an unusually good vehicle for Rust's collection and iterator model: the data structure is *a table of
indices*, the algorithms need several mutable arrays updated side by side, and almost every "obvious" way to write them in a
garbage-collected language (nodes pointing at nodes) is exactly what the borrow checker pushes you away from. You will feel why
`Vec<Vec<Edge>>` plus index newtypes is the idiomatic answer, and where `clone()` is a design smell versus a legitimate cost.

**Difficulty:** ★★★ (3 of 5) **Estimated time:** 16–22 hours
**Prerequisites:** [Module 05 — Collections, iterators, closures](../modules/05-collections-iterators-closures/README.md) (primary),
[Module 04 — Errors, modules, testing](../modules/04-errors-modules-testing/README.md),
[Module 02 — Ownership & borrowing](../modules/02-ownership-borrowing/README.md).

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must be able to answer afterward |
|---|---|---|
| `Vec<Vec<T>>` vs `HashMap` vs flat matrix | Choosing the graph representation; the name interner | When is a `HashMap<NodeId, _>` strictly worse than `Vec<_>` indexed by `NodeId`, and what invariant makes the `Vec` safe? |
| Newtypes for indices | `NodeId(u32)` cannot index a slice or be confused with a weight | Why does `adj[n]` with `n: NodeId` fail, and what are the three ways to make it work? |
| `Ord` / `PartialOrd` / `Eq` coherence | Heap entries ordered by *smallest* cost first | What law breaks if `Ord` ignores a field that `Eq` compares? What does `BinaryHeap` do then? |
| `f64` is not `Ord` | Why weights are `u64` in v1 | How does `total_cmp` order `NaN`, and why did std refuse to give `f64` a total order? |
| Returning `impl Iterator` | `neighbors`, `nodes`, `edges` without allocating | What lifetime does an edition-2024 `impl Iterator` capture by default, and how does `use<>` opt out? |
| Closures and `Fn`/`FnMut`/`FnOnce` bounds | Pluggable edge-weight / edge-filter functions | Why does a counting closure fail an `Fn` bound, and which two fixes exist? |
| Disjoint borrows | Union-find, Tarjan's state arrays, two rows of the adjacency list | When can the compiler prove two `&mut` don't overlap, and when must you split or restructure? |
| Entry API | Interning node names; grouping edges | What does `entry` save compared to `contains_key` + `insert`? |
| Custom iterator structs | Lazy `Bfs<'g, G>` holding a borrow of the graph | Where must the lifetime parameter appear, and why does `next(&mut self)` not conflict with the borrow of the graph? |
| Recursion vs explicit stacks | 1,000,000-node path graph | What actually overflows, where does the explicit stack live, and what does it cost? |

## Ground rules

1. **No graph crates (`petgraph`) and no crates at all.** std only.
2. **No `Rc<RefCell<Node>>` graphs and no `&Node` links between nodes.** Nodes are indices. (You will meet pointer-graphs in
   [Module 08](../modules/08-smart-pointers-interior-mutability/README.md); come back and compare.)
3. **No `clone()` or `to_vec()` of adjacency data or of a whole graph inside algorithms.** A cloned `Vec<Edge>` that exists only to dodge E0502 is a bug you
   must instead fix by restructuring. `grep -n 'clone()' src/algo` must be empty. (Cloning a `String` name once, in the interner, is allowed — and you must write a comment on why.)
4. **No `unwrap()`/`expect()` in library code**, except when you can write a one-line `// invariant:` comment proving it. Prefer `let Some(x) = ... else { ... }`.
5. **Public APIs speak `NodeId`, never `usize`, for node identity.** `usize` appears only inside `fn index(self) -> usize`, and in plain counts such as `node_count()`.
6. **Weights are `u64`** in v1 and *edge weights never overflow silently*: use `checked_add`/`saturating_add` and justify your choice per call site.
7. Every algorithm has an **oracle test**: a slower, obviously-correct implementation you compare against on randomly generated graphs (hand-written LCG; no `rand`).

### Forbidden shortcuts (and why)

| Do not use | In | Because |
|---|---|---|
| `HashSet<NodeId>` for `visited` | traversals | Dense ids make `Vec<bool>` the right structure. Hashing is for sparse keys; defend this choice with a measurement in DESIGN.md. |
| Sorting a `Vec` after every push as a priority queue | Dijkstra | It teaches nothing about `Ord` and is O(n log n) per step. Use `BinaryHeap`. |
| `BinaryHeap<(Reverse<u64>, NodeId)>` copy-pasted from memory | Dijkstra v1 | First write the heap entry struct with a **hand-written `Ord`**; only then replace it by `Reverse` and compare. Otherwise you never meet the Eq/Ord coherence law. |
| `Iterator::collect::<Vec<_>>()` inside `neighbors` | graph API | The point is a *lazy* API. Allocating per call fails the allocation test in the acceptance criteria. |
| `std::mem::swap`/`take` to dodge a borrow error before you can name the borrow | everywhere | Write the one-sentence reason in a comment first (same spirit as rule 3). |
| Recursion-only DFS | M2 | You must write an iterative one and show where the recursive one dies. |

## Concept labs (do these BEFORE the milestone that needs them)

Work in `/tmp/graphlab-labs/`. Type the snippets; do not paste. Write your **Predict** down first.

### Lab 1 — heap order and the `f64` wall (before M3)

```rust
use std::cmp::Reverse;
use std::collections::BinaryHeap;

fn main() {
    let mut h = BinaryHeap::new();
    for (d, n) in [(7u32, 'a'), (2, 'b'), (9, 'c'), (2, 'a')] { h.push((d, n)); }
    print!("max-heap:");
    while let Some(x) = h.pop() { print!(" {x:?}"); }
    println!();
    let mut m = BinaryHeap::new();
    for (d, n) in [(7u32, 'a'), (2, 'b'), (9, 'c'), (2, 'a')] { m.push(Reverse((d, n))); }
    print!("min-heap:");
    while let Some(Reverse(x)) = m.pop() { print!(" {x:?}"); }
    println!();
}
```

**Predict** both lines, including the order of the two entries with distance 2. **Run it. Explain:** `BinaryHeap` is a max-heap
by `Ord`; tuples compare lexicographically; `Reverse<T>` flips `Ord`. Now the broken half:

```rust fail=E0277
use std::collections::BinaryHeap;

fn main() {
    let mut h = BinaryHeap::new();
    h.push(1.5f64);
    h.push(0.5);
    println!("{:?}", h.pop());
}
```

**Predict:** the *first* error's code and which trait is missing. (There are follow-on errors for `push` and `pop`; read only the first one.)
**Fix it two ways:** (a) switch to an integer weight type; (b) wrap `f64` in a newtype whose `Ord` is built on `total_cmp`
(you must also write `PartialOrd`, `PartialEq`, `Eq` consistently with it; which of them can you derive, and which can't you?).
Then answer: with `total_cmp`, where does `NaN` sort, and does `-0.0 == 0.0` under your `Eq`?

### Lab 2 — why you can't hold two rows, and why you can hold a graph (before M1/M5)

```rust fail=E0499
fn main() {
    let mut g: Vec<Vec<u32>> = vec![vec![], vec![]];
    let a = &mut g[0];
    let b = &mut g[1];
    a.push(1);
    b.push(2);
    println!("{g:?}");
}
```

**Predict:** the code and which two lines the compiler points at. **Run it. Explain:** `IndexMut::index_mut(&mut self, i)` borrows the
*whole* `Vec`, so the compiler cannot know `0 != 1`. **Fix it two ways:** `split_at_mut`; and `std::mem::take` the row out, mutate, put it back.
Which is zero-cost? Which allocates? (`take` leaves an empty `Vec`; does an empty `Vec` allocate?)

Part B, the pattern you will need in DFS/Tarjan:

```rust fail=E0502
struct G { adj: Vec<Vec<u32>>, seen: Vec<bool> }

impl G {
    fn visit(&mut self, v: usize) {
        self.seen[v] = true;
        for &w in self.adj[v].iter() {
            if !self.seen[w as usize] { self.visit(w as usize); }
        }
    }
}

fn main() {}
```

**Predict** the error code. **Explain** what is borrowed, for how long, and by whom. Now change *only the struct* so the adjacency
data is borrowed (`g: &'g Vec<Vec<u32>>` with a lifetime parameter on `G`) and the same loop body compiles. **Explain** why: the shared reference is `Copy`; reborrowing
through it does not keep `self` borrowed. The lesson is the shape of the fix: **separate what you read from what you mutate**.

### Lab 3 — index newtypes (before M1)

```rust fail=E0308
#[derive(Clone, Copy, Debug)] struct NodeId(u32);
#[derive(Clone, Copy, Debug)] struct EdgeId(u32);

fn degree(_n: NodeId) -> usize { 0 }

fn main() {
    let e = EdgeId(3);
    println!("{}", degree(e));
}
```

**Predict, run, explain.** Then write `fn first(adj: &[Vec<u32>], n: NodeId) -> Option<&Vec<u32>> { adj.get(n) }` and read the error (**E0277**: slice indices are `usize`-based).
List three fixes (an `index()` method; `impl From<NodeId> for usize`; `impl Index<NodeId> for Graph`) and write down which one you would put in a *public* API and why.
What does `size_of::<NodeId>()` print, and why does that matter for a graph with 10^7 edges?

### Lab 4 — `impl Iterator` captures (before M1)

```rust fail=E0373
struct Row { v: Vec<u32> }

impl Row {
    fn scaled(&self, k: u32) -> impl Iterator<Item = u32> + '_ {
        self.v.iter().map(|x| x * k)
    }
}

fn main() {
    let r = Row { v: vec![1, 2, 3] };
    println!("{:?}", r.scaled(2).collect::<Vec<_>>());
}
```

**Predict:** which variable does the compiler say is borrowed, and why does `self` *not* cause the same complaint? **Fix it** with one keyword, then
explain what that keyword changed about the closure's captured data. Next experiment: make a method
`fn nodes(&self) -> impl Iterator<Item = u32>` that returns `0..n` using a local copy of a field. In edition 2024 the return type captures `&self`
implicitly, so a caller cannot keep the iterator after dropping the graph. Add `+ use<>` and show that it now can (write the small caller). When is the
over-capture a real problem for an API user?

### Lab 5 — `Fn` vs `FnMut`, and the entry API (before M3)

```rust fail=E0594
fn apply<F: Fn(u32) -> u32>(f: F) -> u32 { f(1) + f(2) }

fn main() {
    let mut calls = 0;
    let r = apply(|w| { calls += 1; w * 10 });
    println!("{r} {calls}");
}
```

**Predict, run, explain.** **Fix it two ways:** loosen the bound to `FnMut` (what must also change in `apply`'s signature?), or keep `Fn` and use a `std::cell::Cell` counter.
Which one should a *library* choose for "edge weight function" when it only needs to read? What do callers lose if you demand `Fn` when you only need `FnMut`?

Part B, one lookup instead of two:

```rust
use std::collections::HashMap;

fn main() {
    let mut out: HashMap<&str, Vec<&str>> = HashMap::new();
    for (a, b) in [("x", "y"), ("x", "z"), ("y", "z")] {
        out.entry(a).or_default().push(b);
        out.entry(b).or_default();
    }
    let mut keys: Vec<_> = out.iter().map(|(k, v)| (*k, v.len())).collect();
    keys.sort();
    println!("{keys:?}");
}
```

**Predict** the output. Rewrite the loop with `contains_key` + `insert` + `get_mut` and count how many hash lookups each version performs per iteration.

## Requirements

### Graph file format (`.gl`)

```text
# comment to end of line
graph directed          # or: graph undirected  (required, first non-comment line)
a -> b 4                # directed edge a to b, weight 4 (undirected files use `--`)
a -> c                  # weight defaults to 1
c -> b 2
lonely                  # a node with no edges
```

**R1.** Node names match `[A-Za-z_][A-Za-z0-9_]*`. Ids are assigned in order of first appearance. Weights are `u64` decimal.
**R2.** Using `->` in an undirected file or `--` in a directed one is an error. Duplicate edges are allowed (multigraph) and self loops are allowed.
**R3.** `parse_graph(text: &str) -> Result<Graph, ParseError>`; `ParseError` carries the 1-based line number and an enum kind
(`MissingHeader`, `BadHeader`, `BadName`, `BadWeight`, `WrongArrow`, `TrailingInput`). It implements `Display` and `std::error::Error`.
`load(path)` adds `io::Error` via a separate `LoadError` with `From`.

### Representations

**R4.** `Graph`: `Vec<Vec<Edge>>` adjacency lists + interned names (`Vec<String>` and a `HashMap<String, NodeId>`); undirected edges are stored in both directions, except an undirected **self loop**, which is stored once (so `edges()` and degree counts do not double it). `edges()` reports each undirected edge exactly once, as `(u, edge)` with `u <= edge.to`, in ascending `u` and then insertion order.
**R5.** `MatrixGraph`: flat `Vec<Option<u64>>` of `n*n` (row-major). Conversion `MatrixGraph::from(&Graph)`; for multigraphs keep the minimum weight.
**R6.** Both implement `trait GraphView { fn node_count(&self) -> usize; fn neighbors(&self, n: NodeId) -> impl Iterator<Item = Edge>; }`.
Every algorithm below is generic over `G: GraphView` unless the milestone says otherwise.

### Algorithms

**R7 — traversals.** `Bfs<'g, G>` and a DFS are *lazy iterators of `NodeId`* (visit order). `bfs_distances(g, src) -> Vec<Option<u32>>` (hops).
`bfs_path(g, src, dst) -> Option<Vec<NodeId>>` reconstructs via a parent array. DFS exists in three forms: recursive (preorder + postorder callback),
iterative (identical order), and a lazy iterator. Neighbor visit order is *edge insertion order* in all of them (the iterative version has a classic trap here).
**R8 — Dijkstra.** `dijkstra(g, src, weight) -> ShortestPaths` where `weight: impl Fn(Edge) -> Option<u64>` maps an edge to its effective cost, or `None` to forbid it. `ShortestPaths { dist: Vec<Option<u64>>, prev: Vec<Option<NodeId>> }` with `path_to(dst)`.
Lazy deletion (skip stale heap entries); each node settled once.
**R9 — Topological sort.** `toposort(g) -> Result<Vec<NodeId>, Cycle>` where `Cycle(Vec<NodeId>)` is an actual cycle `[a, b, c, a]`, not just "a cycle exists". Deterministic: ties broken by smaller `NodeId`. The reported cycle follows edge direction and is rotated to start at its smallest `NodeId`, so CLI output is reproducible (in `deps.gl` below that gives `build -> test -> lint -> build`, with `build` interned first). An undirected graph has a 2-cycle on every edge, so `toposort` on one returns `Err`.
**R10 — Union-find.** `UnionFind::{new, find, union, same, component_count}` with path compression and union by size.
`connected_components(g: &Graph) -> Vec<Vec<NodeId>>` for undirected graphs using it.
**R11 — MST.** `kruskal(&Graph) -> Forest { edges: Vec<(NodeId, NodeId, u64)>, total: u64 }` (a spanning *forest* for disconnected inputs). Sort the `edges()` list by weight with a *stable* sort, so equal-weight ties resolve in `edges()` order and the CLI output is deterministic; Prim only has to agree on `total`. `kruskal` and `components` ignore edge direction, so on a directed `Graph` they compute the weakly-connected / underlying-undirected answer (CLI `stats` reports weakly-connected components for directed files). Prim's algorithm with a heap as a second implementation used as oracle.
**R12 — SCC.** `scc(g) -> Vec<Vec<NodeId>>` (Tarjan *or* Kosaraju; do the other as an oracle), components in reverse topological order of the condensation. For reproducible CLI output, run Tarjan's outer loop over nodes in `NodeId` order, visit neighbors in insertion order, and sort the members of each component by `NodeId`; the oracle comparison is between *sorted sets of sorted components*, since Kosaraju may emit incomparable components in a different order.

### CLI

**R13.** `graphlab FILE <cmd> [args]` with commands `stats`, `bfs SRC`, `dfs SRC`, `path SRC DST`, `topo`, `scc`, `mst`, `components`, `dot`. Names, not ids, in all input and output. `max-degree` is the longest adjacency list (out-degree for directed files); ties go to the smaller `NodeId`. Exit code 0 on success, 1 if the algorithm reports "no path"/"cycle", 2 for usage or load errors.

Sample files used below (save them as `roads.gl` and `deps.gl` for your golden tests):

```text
# roads.gl
graph undirected
a -- c 1
c -- b 2
b -- d 4
a -- b 7
c -- d 20
a -- c 5
e
```

```text
# deps.gl
graph directed
build -> test
test -> lint
lint -> build
```

```text
$ graphlab roads.gl path a d
a -> c -> b -> d   (cost 7)
$ graphlab deps.gl topo
error: cycle: build -> test -> lint -> build
$ echo $?
1
$ graphlab roads.gl stats
nodes: 5  edges: 6  directed: false  components: 2  max-degree: 4 (node c)
```

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `NodeId`, `Graph`, parser, interner, `neighbors/nodes/edges` iterators, `stats` | Parser tests incl. every `ParseError` kind; allocation-free `neighbors` test |
| M2 | `GraphView`, `MatrixGraph`; BFS (lazy iterator), DFS recursive + iterative + lazy | Orders equal across implementations on random graphs; 1M-node path graph traversed iteratively |
| M3 | Dijkstra with hand-written `Ord` entry, then `Reverse`; closure weight function | Oracle (Bellman-Ford or O(V^2) Dijkstra) agrees on 500 random graphs; forbidden-edge closure test |
| M4 | `UnionFind`, components, Kruskal + Prim, topo sort with real cycle | `kruskal.total == prim.total`; topo order valid for every edge; cycle is a real cycle |
| M5 | SCC + oracle, full CLI, `dot` output, DESIGN.md | Condensation is a DAG (checked by your own `toposort`); CLI golden tests |

* **M1 Think first:** What are the invariants relating `adj.len()`, `names.len()` and every `NodeId` in circulation? Who is allowed to construct a `NodeId`? **Checkpoint:** why is `Graph::neighbors` safe to index without bounds worries, and what would you change if `NodeId`'s field were `pub`?
* **M2 Think first:** What is the type of the `visited` structure, who owns it in a lazy `Bfs<'g, G>`, and what does `'g` protect? How will the iterative DFS remember "where in this node's neighbor list was I"? **Checkpoint:** show the one place the iterative DFS differs from naive "push all neighbors" in visit order, and why.
* **M3 Think first:** What are the fields of the heap entry and which of them take part in `Eq` versus `Ord`? What is the type of `weight` and why `impl Fn` rather than `&dyn Fn`? **Checkpoint:** why can Dijkstra be wrong with a closure that returns different values on repeated calls, and what does the type system *not* stop you from doing?
* **M4 Think first:** Why does `find` need `&mut self`? Is there a design where it needs only `&self`, and what would that cost (preview of interior mutability, Module 08)? **Checkpoint:** explain path compression using only the `Vec<u32>` you hold, no diagrams of "trees".
* **M5 Think first:** Which of Tarjan's arrays are indexed by `NodeId` and which hold `NodeId`s? How do you recurse with `&mut self` while iterating the graph's neighbors (Lab 2 B)? **Checkpoint:** run SCC on a 1M-node chain; where does it die and how would you convert recursion to an explicit stack?

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs          re-exports
src/id.rs           NodeId
src/graph.rs        Graph, Edge, GraphView, MatrixGraph
src/format.rs       parse_graph, ParseError, LoadError
src/algo/{traverse,shortest,order,unionfind,mst,scc}.rs
src/main.rs         CLI
tests/              oracle.rs (LCG-generated graphs), format.rs, cli.rs
```

```rust skeleton
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(u32);
impl NodeId {
    pub fn index(self) -> usize { self.0 as usize }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge { pub to: NodeId, pub weight: u64 }

pub struct Graph {
    adj: Vec<Vec<Edge>>,
    names: Vec<String>,
    ids: HashMap<String, NodeId>,
    directed: bool,
}

impl Graph {
    pub fn new(directed: bool) -> Self { todo!() }
    pub fn intern(&mut self, name: &str) -> NodeId { todo!() }
    pub fn add_edge(&mut self, from: NodeId, to: NodeId, weight: u64) { todo!() }
    pub fn name(&self, n: NodeId) -> &str { todo!() }
    pub fn nodes(&self) -> impl Iterator<Item = NodeId> + use<> { let n = self.adj.len() as u32; (0..n).map(NodeId) }
    pub fn edges(&self) -> impl Iterator<Item = (NodeId, Edge)> { std::iter::empty() }
}

pub trait GraphView {
    fn node_count(&self) -> usize;
    fn neighbors(&self, n: NodeId) -> impl Iterator<Item = Edge>;
}

pub struct Bfs<'g, G: GraphView> { g: &'g G, queue: VecDeque<NodeId>, seen: Vec<bool> }
impl<'g, G: GraphView> Iterator for Bfs<'g, G> {
    type Item = NodeId;
    fn next(&mut self) -> Option<NodeId> { todo!() }
}

pub struct ShortestPaths { pub dist: Vec<Option<u64>>, pub prev: Vec<Option<NodeId>> }
pub fn dijkstra<G: GraphView>(g: &G, src: NodeId, weight: impl Fn(Edge) -> Option<u64>) -> ShortestPaths { todo!() }

#[derive(PartialEq, Eq)]
struct State { cost: u64, node: NodeId }
impl Ord for State { fn cmp(&self, other: &Self) -> Ordering { todo!() } }
impl PartialOrd for State { fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) } }

pub struct UnionFind { parent: Vec<u32>, size: Vec<u32> }
impl UnionFind {
    pub fn new(n: usize) -> Self { todo!() }
    pub fn find(&mut self, x: NodeId) -> NodeId { todo!() }
    pub fn union(&mut self, a: NodeId, b: NodeId) -> bool { todo!() }
}

#[derive(Debug)]
pub struct Cycle(pub Vec<NodeId>);
pub fn toposort<G: GraphView>(g: &G) -> Result<Vec<NodeId>, Cycle> { todo!() }
```

### Decisions you must make and justify in `DESIGN.md`

1. **`Vec<Vec<Edge>>` vs `Vec<(usize,usize)>` edge list vs matrix.** Tabulate: memory for V=10^5, E=5·10^5; `neighbors` cost; "has edge u->v" cost; sorting edges for Kruskal. When does the matrix win?
2. **`neighbors` returning `&[Edge]`, `impl Iterator<Item = &Edge>`, `impl Iterator<Item = Edge>`, or `Box<dyn Iterator>`.** The matrix has no stored `Edge` to point at, which constrains the trait. What does each option cost in allocation, lifetimes and flexibility? (Edge is `Copy` and 16 bytes: is returning by value free?)
3. **`impl Trait` in a trait method (`GraphView`) vs a generic associated type vs `dyn GraphView`.** Try to store the neighbor iterator of a *generic* `G` in a struct field for an iterative postorder DFS. What can't you write, and why? Compare with storing `std::slice::Iter<'g, Edge>` for the concrete `Graph`. Decide where you give up genericity, and where you add a method like `degree`/`edge_at`.
4. **Heap entry.** Hand-written `Ord` on `State { cost, node }` reversing `cost` and tie-breaking on `node`: what breaks if you reverse `cost` in `cmp` but `#[derive(PartialEq)]` compares both fields consistently, versus if `Ord` ignores `node`? Write the law.
5. **Lazy deletion vs decrease-key.** `BinaryHeap` has no decrease-key. State the bound on heap size and total pops with lazy deletion.
6. **Undirected edges stored twice.** Cost? What does `edges()` have to do to report each undirected edge once, and how does MST depend on it?
7. **Recursion vs explicit stack** for DFS and Tarjan: where does state live, and what is the failure mode of each?

### Compiler errors you WILL hit

| Code | You wrote | Why the compiler is right | Shape of the fix |
|---|---|---|---|
| **E0277** | `self.adj[n]` with `n: NodeId` | `Vec<T>` indexes by `usize` (and ranges); your newtype is neither. | `n.index()` inside the module that owns the invariant (Lab 3). |
| **E0507** | `let es = self.adj[u];` | Indexing yields a *place*, you may not move a non-`Copy` value out of it. | Borrow (`&self.adj[u]`), or `mem::take` if you truly want ownership. |
| **E0502** | `for e in self.adj[v].iter() { self.visit(e.to) }` | The loop holds a shared borrow of `self.adj` while `visit` takes `&mut self`. | Separate read-only data from mutable state (Lab 2 B), or swap in an index-based loop that re-borrows each iteration. |
| **E0499** | Two `&mut g[i]` alive at once | Indexing borrows the whole container. | `split_at_mut`, or sequential scopes (Lab 2). |
| **E0373** | `move`-less closure inside a returned `impl Iterator` | The closure borrows a local that dies at return. | `move` (Lab 4). |
| **E0282** | `let mut stack = Vec::new();` never used with a type | Inference needs one use that fixes `T`. | Annotate, or push a typed value first. |
| **E0308** | Comparing/passing `NodeId` where `usize` or `u64` expected | Newtypes are distinct types by design. | Convert at the boundary only. |
| **E0594** | Mutating a captured variable in an `Fn` closure | `Fn` means callable through `&self`. | `FnMut`, or `Cell` (Lab 5). |

### Hints (one at a time, after real effort)

<details><summary>Hint 1: iterative DFS has two natural forms (nudge)</summary>

One pushes *nodes* (and gets reversed neighbor order or a "visited on pop" subtlety), the other pushes *(node, how far through its neighbors I am)*.
Which one can also report postorder? Which one needs `neighbors` to be re-creatable or indexable?
</details>

<details><summary>Hint 2: where the visited bit is set in BFS (concept pointer)</summary>

If you mark a node visited when you *pop* it, how many times can it sit in the queue? Mark at *push* time and prove each node enters at most once.
For Dijkstra the correct moment is different. Explain why.
</details>

<details><summary>Hint 3: the shape of Dijkstra's loop</summary>

State: `dist` (indexed by node), `heap`. Pop the cheapest entry; if `cost > dist[node]` it is stale, continue. For each outgoing edge compute the candidate cost
(through your closure); if it improves `dist[to]`, record `prev[to]` and push. Notice that the closure is called once per *relaxation attempt*. What follows for a closure with side effects?
</details>

<details><summary>Hint 4: Kahn's algorithm and finding the actual cycle</summary>

Kahn's with in-degrees finds *whether* a cycle exists: nodes never reaching in-degree 0 are on or behind a cycle. To print one, take any leftover node and walk "a predecessor that is also leftover" until a node repeats; the repeated suffix is a cycle.
Alternatively a three-colour DFS finds it directly. Which fits `GraphView` (which has no `predecessors`)?
</details>

<details><summary>Hint 5: union-find without recursion</summary>

`find` with path compression is two loops over `parent`: one walks to the root, one walks again rewriting. Why is that legal with `&mut self` and a plain `Vec<u32>`, and why would a recursive `find` risk the same stack problem as the 1M-node DFS?
</details>

<details><summary>Hint 6: Tarjan's bookkeeping (shape of solution)</summary>

A struct holds `index: Vec<Option<u32>>`, `low: Vec<u32>`, `on_stack: Vec<bool>`, `stack: Vec<NodeId>`, `out: Vec<Vec<NodeId>>`, counter, and a *shared* reference to the graph (Lab 2 B).
`visit(&mut self, v)` assigns index and low, iterates neighbors, recurses or updates `low`, and pops a component when `low[v] == index[v]`. For the iterative version store `(NodeId, next_neighbor_index)` frames.
</details>

## Acceptance criteria

* `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` all clean.
* Parser tests for every `ParseError` kind with exact line numbers; Windows line endings accepted; empty file rejected with `MissingHeader`.
* Hand-written LCG generates 500+ random graphs (sizes 0..40, density varied) for each oracle comparison: Dijkstra vs Bellman-Ford; Kruskal vs Prim totals; Tarjan vs Kosaraju component sets (compare as sorted sets); iterative vs recursive DFS orders; topo property (`pos[u] < pos[v]` for every edge) and cycle validity (every consecutive pair is an edge).
* Integration tests cannot construct `NodeId` (private field): obtain ids from `intern`/`nodes()`. Edge cases: empty graph; single node; self-loop (topo reports a cycle `[a, a]`); disconnected graph (BFS distances `None`, MST is a forest); zero-weight edges; parallel edges with different weights; `u64` weights near `u64::MAX` do not wrap (document behavior).
* A 1,000,000-node path graph: iterative DFS and `Bfs` complete; the recursive DFS is run inside `std::thread::Builder::new().stack_size(..)` in a test marked `#[ignore]` with a comment recording what stack size it needed on your machine.
* Allocation test: install a counting `#[global_allocator]` in its **own** integration-test file (`tests/alloc.rs`) containing a single `#[test]` (or count per-thread with a `thread_local!`), because the allocator is process-global and any other test running in parallel threads would inflate the count; iterating `neighbors` over a whole graph performs **zero** allocations; Dijkstra on a 10^5-node graph allocates O(V) times, not O(E).
* Release mode: Dijkstra on 10^5 nodes / 5·10^5 edges under one second on a laptop (record the number in DESIGN.md).
* `grep -rn 'clone()' src/algo` prints nothing; `grep -rnE 'unwrap\(|expect\(' src/` prints only lines with an `// invariant:` comment.

## Reflection (write in DESIGN.md)

1. Why is `visited: Vec<bool>` safe to index with `NodeId::index()` in your code, and who maintains that safety?
2. What would break if `State::cmp` compared only `cost` while `PartialEq` was derived over both fields? Construct two states and a `BinaryHeap` scenario (or `==` check) that exposes it.
3. What would break if you changed `weight: impl Fn(Edge) -> Option<u64>` to `weight: impl FnMut(Edge) -> Option<u64>` in the signature? Who gains, who loses?
4. In your first language, how would you have represented the graph (objects with references to neighbors?) and what does the garbage collector let you ignore? Why does the Rust version converge on indices, and what *new* class of bug do indices introduce that references didn't?
5. Explain why the E0502 in Lab 2 B disappears when the graph is borrowed through a separate reference but not when it is a field of the struct you mutate. Use the words "shared", "exclusive", and "reborrow".
6. Why does `find(&mut self)` exist instead of `find(&self)`, and what would the `&self` version need (name the tool, not the module)?
7. What is the observable difference between `impl Iterator<Item = Edge>` and `Box<dyn Iterator<Item = Edge> + '_>` in your benchmark and in your type signatures?
8. Where in this project would an `f64` weight silently corrupt results, even if the code compiled with a newtype? (Hint: think about addition, not ordering.)

## Stretch goals

1. **Generic weights.** `Graph<W>` with `W: Copy + Ord + Add<Output = W> + Default`; introduce a `Weight` trait with `ZERO` and `checked_add`. Then implement a `Float(f64)` newtype with `total_cmp` and see what Dijkstra's correctness requires beyond `Ord`. (Module 06 — traits & generics.)
2. **A\* search** with a heuristic closure `Fn(NodeId) -> u64`; make an inconsistent heuristic and find a wrong answer.
3. **Bellman-Ford with negative-cycle detection**, and Johnson's reweighting that uses Dijkstra.
4. **Arena-backed pointer graph** for comparison: build the same graph with `Rc<RefCell<Node>>` and `Weak` back-edges and measure memory and BFS time against the index version. (Module 08.)
5. **Parallel BFS** by levels using `std::thread::scope`: what must be shared mutably, and how do you avoid a `Mutex` per node? (Module 09 — concurrency.)
6. **Contraction hierarchies or bidirectional Dijkstra** for point-to-point queries; measure heap pops.

## Further reading

* The Rust Book: ch. 8.3 (`HashMap`, entry API), ch. 10.2 (traits), ch. 13 (closures and iterators), ch. 15.5 and 15.6 (`RefCell` and reference cycles, for the comparison stretch).
* std docs: `std::collections::BinaryHeap` (its examples include Dijkstra), `std::cmp::Reverse`, `f64::total_cmp`, `slice::split_at_mut`, `Iterator::by_ref`.
* The Rust Reference: "Closure types" (capture modes), "Impl trait" (capturing rules, `use<..>` bounds).
* Rust Edition Guide, edition 2024: "RPIT lifetime capture rules".
* The Rustonomicon, "Subtyping and variance" only if lifetime parameters on `Bfs<'g, G>` puzzle you.
* *Introduction to Algorithms* (CLRS) chapters on graph traversal, shortest paths, MSTs, and SCCs for the algorithms themselves.
