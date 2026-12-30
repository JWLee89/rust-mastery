# 17 — Composite and recursive structures: Box, Rc/Weak, or an arena?

Composite means "a thing that is either a leaf or a container of more of the same thing": expressions, DOM nodes, file systems, ropes, JSON values. In Rust the pattern is easy to state and awkward to *own*: every node needs exactly one owner, parent links want a second reference, and a tree a million nodes deep will crash a naive `Drop`. Read this after [project 03](../projects/03-jsonlite.md) (recursive `Value`), [project 16](../projects/16-textbuf.md) (rope), [project 17](../projects/17-domtree.md) (parent pointers) and [project 18](../projects/18-avlmap.md) (`Box` tree and its `Drop`).

## The problem

You are modelling a tree where nodes have children, and most real programs also need to walk *up* (the parent, the path to the root), walk *sideways* (siblings), move subtrees, and sometimes keep old versions alive after an edit.

```text
        html
       /    \
    head    body          children: owned, ordered, many
            /  \          parent:   a second way to reach the same node
          div   p         versions: old root + new root share most nodes
```

Four decisions hide in that picture: who owns a child, what a parent link is, how to traverse without blowing the stack, and what happens on drop.

## The tempting-but-wrong version

Transliterate the Java class: a node holds its children and a reference to its parent. First attempt, by value:

```rust,compile_fail E0072
struct Node {
    value: i32,
    next: Option<Node>, // error[E0072]: recursive type `Node` has infinite size
}
fn main() {}
```

The compiler must know `size_of::<Node>()`, and a node that contains a node has no finite size. Something must sit behind a pointer. The next reflex is `Rc<Node>` for children *and* for the parent. That compiles, and it leaks:

```rust
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default)]
struct Node {
    name: &'static str,
    parent: RefCell<Option<Rc<Node>>>, // strong: the child keeps the parent alive
    children: RefCell<Vec<Rc<Node>>>,  // strong: the parent keeps the child alive
}

fn node(name: &'static str) -> Rc<Node> {
    Rc::new(Node { name, ..Default::default() })
}

fn main() {
    let root = node("root");
    let leaf = node("leaf");
    *leaf.parent.borrow_mut() = Some(Rc::clone(&root));
    root.children.borrow_mut().push(Rc::clone(&leaf));
    assert_eq!(Rc::strong_count(&root), 2);

    let probe = Rc::downgrade(&root);
    drop(root);
    drop(leaf);
    // Both handles are gone, yet the cycle keeps both nodes alive forever.
    assert_eq!(probe.upgrade().map(|n| n.name), Some("root"));
    println!("leaked: the tree is unreachable but not freed");
}
```

What is wrong: a strong parent pointer makes a reference cycle. `Rc` counts owners; it cannot see cycles, and leaking is *safe* in Rust, so nothing warns you. (Every access also goes through `RefCell`, so aliasing mistakes are runtime panics.)

## The idiomatic Rust version

Choose the lightest encoding that satisfies the requirements (the table under *Variants* compares them). Four, in order of increasing machinery:

**1. Downward-only: a recursive enum.** `Box` supplies the indirection; `Vec` is also an indirection, so a variant holding a `Vec<Expr>` needs no `Box`.

```rust
use std::mem::size_of;

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Num(i64),
    Neg(Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
    Sum(Vec<Expr>),
}

impl Expr {
    fn eval(&self) -> i64 {
        match self {
            Expr::Num(n) => *n,
            Expr::Neg(e) => -e.eval(),
            Expr::Add(a, b) => a.eval() + b.eval(),
            Expr::Sum(v) => v.iter().map(Expr::eval).sum(),
        }
    }
}

fn main() {
    use Expr::*;
    let e = Add(Box::new(Num(2)), Box::new(Sum(vec![Num(3), Neg(Box::new(Num(4)))])));
    assert_eq!(e.eval(), 1);
    assert_eq!(size_of::<Box<Expr>>(), 8);
    assert_eq!(size_of::<Option<Box<Expr>>>(), 8); // null niche: None is free
    println!("{e:?} = {}", e.eval());
}
```

The enum gets `Clone`, `Debug` and `PartialEq` by derive, and `match` is exhaustive. This is the shape of `Value` in [project 03](../projects/03-jsonlite.md).

**2. Parent links and mutation: an arena with typed indices.** Nodes live in one `Vec`; "pointers" are `NodeId`s. There is one owner (the arena), no `Rc`, no `RefCell`, no cycle to leak, and `&mut Tree` is all you need to edit.

```rust
use std::iter::successors;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct NodeId(usize);

struct Node<T> {
    value: T,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
}

struct Tree<T> {
    nodes: Vec<Node<T>>,
}

impl<T> Tree<T> {
    fn add(&mut self, value: T, parent: Option<NodeId>) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node { value, parent, children: Vec::new() });
        if let Some(p) = parent {
            self.nodes[p.0].children.push(id);
        }
        id
    }

    fn value(&self, id: NodeId) -> &T { &self.nodes[id.0].value }
    fn parent(&self, id: NodeId) -> Option<NodeId> { self.nodes[id.0].parent }

    /// `id`, its parent, its grandparent, ... up to the root.
    fn ancestors(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        successors(Some(id), |&n| self.parent(n))
    }

    /// Depth-first with an explicit stack: depth is limited by memory, not by the call stack.
    fn preorder(&self, root: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        let mut stack = vec![root];
        std::iter::from_fn(move || {
            let id = stack.pop()?;
            stack.extend(self.nodes[id.0].children.iter().rev().copied()); // rev: first child pops first
            Some(id)
        })
    }
}

fn main() {
    let mut t = Tree { nodes: Vec::new() };
    let html = t.add("html", None);
    let head = t.add("head", Some(html));
    let body = t.add("body", Some(html));
    let div = t.add("div", Some(body));
    let _p = t.add("p", Some(body));

    let order: Vec<_> = t.preorder(html).map(|id| *t.value(id)).collect();
    assert_eq!(order, ["html", "head", "body", "div", "p"]);
    let up: Vec<_> = t.ancestors(div).map(|id| *t.value(id)).collect();
    assert_eq!(up, ["div", "body", "html"]);
    assert_eq!(t.parent(head), Some(html));
    println!("{order:?} up={up:?}");
}
```

The iterators return `NodeId`s, which are `Copy` and borrow nothing, so you can collect ids, then mutate the tree, which a `&Node` reference would forbid. [Project 17](../projects/17-domtree.md) v2 is exactly this.

**3. Shared handles: `Rc` down, `Weak` up.** Ownership flows one way (parent owns children); the back-edge is a non-owning `Weak` that you must `upgrade` before use.

```rust
use std::cell::RefCell;
use std::rc::{Rc, Weak};

#[derive(Default)]
struct Node {
    name: String,
    parent: RefCell<Weak<Node>>,
    children: RefCell<Vec<Rc<Node>>>,
}

impl Node {
    fn new(name: &str) -> Rc<Node> {
        Rc::new(Node { name: name.into(), ..Default::default() })
    }

    fn append(parent: &Rc<Node>, child: Rc<Node>) {
        *child.parent.borrow_mut() = Rc::downgrade(parent);
        parent.children.borrow_mut().push(child);
    }
}

fn main() {
    let root = Node::new("root");
    let leaf = Node::new("leaf");
    Node::append(&root, Rc::clone(&leaf));
    assert_eq!(leaf.parent.borrow().upgrade().unwrap().name, "root");
    assert_eq!((Rc::strong_count(&root), Rc::weak_count(&root)), (1, 1));

    drop(root); // the only strong owner: the root is freed even though `leaf` lives on
    assert!(leaf.parent.borrow().upgrade().is_none());
    println!("no leak, and a dangling parent is just `None`");
}
```

`Weak::upgrade` returns `Option<Rc<T>>`, so "the parent is gone" is a value you must handle, not a dangling pointer. `Rc::new_cyclic` (below) builds a node that needs a `Weak` to itself.

**4. A `Box` tree edited through a slot.** Pass `&mut Option<Box<Node>>` ("the slot I may fill") down the tree: `match slot { None => *slot = Some(Box::new(..)), Some(n) => insert(&mut n.left, k) }`. You replace a slot and never hold two owners, which is why rotations in [project 18](../projects/18-avlmap.md) are "move three boxes around". Its in-order iterator keeps a `Vec<&'a Node>` and pushes the left spine, so it needs no recursion.

## Why this works in Rust

- **`Box<T>` is one pointer** and `Option<Box<T>>` is the same size (the null niche), so a recursive type costs one word per edge and an empty child is free.
- **Single ownership makes `Drop` automatic and acyclic.** A `Box` tree is freed by walking it once; the borrow checker guarantees no one else points into it.
- **Indices are plain data.** A `NodeId` is `Copy`, has no lifetime, cannot dangle in the memory-safety sense (a stale id panics or returns the wrong node, never UB), and lets one `&mut Tree` do everything a web of `RefCell`s would.
- **`Weak` encodes "I do not own this".** Strong counts follow ownership edges, weak counts follow back-edges, so cycles of ownership cannot form by accident.

### Dropping a deep tree

The compiler-generated `Drop` for `Option<Box<Node>>` is recursive: dropping a node drops its child inside that call. A list or degenerate tree a million levels deep therefore overflows the stack when it is dropped, even though building it was fine. I checked this on 1.101 (debug build, 8 MiB main stack):

```text
// struct Link { next: Option<Box<Link>> }
let mut head = None;
for _ in 0..1_000_000 { head = Some(Box::new(Link { next: head })); }
drop(head); // "thread 'main' has overflowed its stack", then abort (exit 134)
```

The fix is a manual `Drop` that unlinks children into an explicit stack, so each node is dropped with empty child slots:

```rust
struct Node {
    left: Option<Box<Node>>,
    right: Option<Box<Node>>,
}

impl Drop for Node {
    fn drop(&mut self) {
        let mut stack: Vec<Box<Node>> = Vec::new();
        stack.extend(self.left.take());
        stack.extend(self.right.take());
        while let Some(mut n) = stack.pop() {
            stack.extend(n.left.take());
            stack.extend(n.right.take());
            // `n` drops here with both slots empty: no recursion
        }
    }
}

fn main() {
    let mut root = Node { left: None, right: None };
    for _ in 0..1_000_000 {
        root = Node { left: Some(Box::new(root)), right: None };
    }
    drop(root); // fine
    println!("dropped a million-deep tree");
}
```

For a list the loop is simpler (`while let Some(mut b) = cur { cur = b.next.take(); }`). The same trap exists for `Rc` chains, where the loop must stop at the first node whose strong count is not 1 (`Rc::try_unwrap` or `Rc::into_inner`). Recursive *functions* (`eval`, `Clone`, `Debug`, `PartialEq`) share the problem; derive-generated ones are recursive too, so untrusted input needs a depth limit or an explicit stack ([project 03](../projects/03-jsonlite.md) asks you to cap nesting).

## Variants and trade-offs

| Encoding | Owner | Parent link | Mutation | Cost per node | Watch out for |
|---|---|---|---|---|---|
| `Box` / `Vec` children | the parent | none | `&mut` | one allocation | recursive `Drop`; no way up |
| Arena + `NodeId` | the arena | `Option<NodeId>` | `&mut Tree` | none beyond the slot | stale ids after removal; free-list or generations |
| `Rc` + `Weak` + `RefCell` | shared | `Weak` | runtime borrow check | alloc + 2 counts + flag | panics on re-borrow; cycles if you slip a strong link |
| Immutable `Rc`/`Arc` nodes | shared | none (or rebuild path) | copy the spine | alloc + counts | O(log n) copying per edit |

Choosing:

- **Tree you build once and read** (AST, JSON): recursive enum with `Box`/`Vec`. No parent link.
- **Tree you edit, with parent links** (DOM, scene graph): arena. This is what most production code does, because ids are `Copy`, cache-friendly and borrow-checker-proof.
- **Shared handles, or versions that must survive edits**: `Rc`/`Weak` (`Arc` across threads); immutable shared nodes, below.
- **Do not** build a tree when a flat structure suffices: a sorted `Vec` or adjacency list is often simpler and faster ([08](08-interning-flyweight-and-handles.md) covers handles, [20](20-data-oriented-design-and-ecs.md) data-oriented design).

Arena removal: detaching a subtree is cheap (drop the id from the parent's `children`), but reusing freed slots makes old ids silently point at new data. A generation counter in the id (`{ index, generation }`, checked on access) makes that detectable; it is about twenty std-only lines.

### Structural sharing

If nodes are never mutated, an "edit" copies only the path from the root to the change and reuses everything else. Old roots remain valid versions, which is undo for free.

```rust
use std::rc::Rc;

enum Set {
    Empty,
    Node(Rc<Set>, i32, Rc<Set>),
}

fn insert(set: &Rc<Set>, x: i32) -> Rc<Set> {
    match &**set {
        Set::Empty => Rc::new(Set::Node(Rc::new(Set::Empty), x, Rc::new(Set::Empty))),
        Set::Node(l, v, r) if x < *v => Rc::new(Set::Node(insert(l, x), *v, Rc::clone(r))),
        Set::Node(l, v, r) if x > *v => Rc::new(Set::Node(Rc::clone(l), *v, insert(r, x))),
        Set::Node(..) => Rc::clone(set), // already present: share the whole thing
    }
}

fn main() {
    let mut v1 = Rc::new(Set::Empty);
    for x in [5, 2, 8] {
        v1 = insert(&v1, x);
    }
    let v2 = insert(&v1, 9); // copies the path 5 -> 8 only; v1 stays valid: free undo

    let (Set::Node(l1, _, r1), Set::Node(l2, _, r2)) = (&*v1, &*v2) else { unreachable!() };
    assert!(Rc::ptr_eq(l1, l2));  // the untouched left subtree is the same allocation
    assert!(!Rc::ptr_eq(r1, r2)); // the right spine was copied
    assert_eq!(Rc::strong_count(l1), 2); // shared by two versions
    println!("two versions, one shared subtree");
}
```

When the change is smaller than a node, `Rc::make_mut` gives copy-on-write: it mutates in place if you are the only owner and clones first if not (shown below). That is the engine behind the rope in [project 16](../projects/16-textbuf.md) v2, where concatenating two ropes is O(1) and old versions stay alive.

## Seen in the standard library

```rust
use std::collections::{BTreeMap, LinkedList};
use std::path::Path;
use std::rc::{Rc, Weak};

struct Gadget {
    me: Weak<Gadget>,
}

fn main() {
    // Path::ancestors: "walk up to the root" as an iterator.
    let up: Vec<_> = Path::new("/usr/local/bin").ancestors().map(|p| p.to_str().unwrap()).collect();
    assert_eq!(up, ["/usr/local/bin", "/usr/local", "/usr", "/"]);

    // Rc::new_cyclic: a node that holds a Weak to itself, built without unsafe or RefCell.
    let g = Rc::new_cyclic(|me| Gadget { me: me.clone() });
    assert!(Rc::ptr_eq(&g, &g.me.upgrade().unwrap()));
    assert_eq!(Rc::weak_count(&g), 1);

    // Rc::make_mut: copy-on-write. Shared, so it clones; then it is unique, so it does not.
    let mut a = Rc::new(vec![1, 2, 3]);
    let snapshot = Rc::clone(&a);
    Rc::make_mut(&mut a).push(4);
    assert_eq!((a.len(), snapshot.len()), (4, 3));
    assert!(!Rc::ptr_eq(&a, &snapshot));

    // BTreeMap: an ordered tree with a borrowing, stack-based range iterator.
    let m: BTreeMap<_, _> = (1..=10).map(|k| (k, k * k)).collect();
    let r: Vec<_> = m.range(3..6).map(|(k, _)| *k).collect();
    assert_eq!(r, [3, 4, 5]);

    // LinkedList: a recursive structure whose Drop does not recurse.
    drop((0..1_000_000).collect::<LinkedList<u32>>()); // no stack overflow
    println!("{up:?} {r:?}");
}
```

`Path::ancestors` is the iterator form of a parent link; `Rc::new_cyclic` and `Weak` are the std answer to cyclic ownership; `BTreeMap` stores arrays of keys per node, so it allocates far less than an `Option<Box<Node>>` tree; `LinkedList` drops its nodes in a loop, which is why a million elements are safe.

## Apply it

1. In [project 03](../projects/03-jsonlite.md), `Value` is a recursive enum (`Array(Vec<Value>)`, `Object(..)`). Feed your recursive parser an input of 100 000 nested `[`. Add a depth limit that returns an error, then write the iterative version with an explicit stack of partially built containers. *Self-check*: with the limit removed, where exactly does the program die, and does your `Drop` for the resulting `Value` survive a depth the parser accepted?
2. In [project 16](../projects/16-textbuf.md), build the rope with immutable `Rc<Node>` and edit it with path copying. After an insert, count nodes allocated versus nodes shared using `Rc::ptr_eq` and `Rc::strong_count`. *Self-check*: why is undo "keep the old root", and what does `Rc::make_mut` do when the root is shared versus unique?
3. In [project 17](../projects/17-domtree.md), do the `Rc<RefCell<Node>>` plus `Weak` parent version, then the arena version, then write the same "move subtree" operation in both. *Self-check*: in v1, what are the strong and weak counts of a node after you move it under a new parent, and which line of v1 would create a leak if `parent` were an `Rc`?
4. In [project 18](../projects/18-avlmap.md), insert 1 000 000 ascending keys into a plain (unbalanced) tree (use an iterative insert, since a recursive one overflows first), then drop it. Then add the stack-based `Drop` from this document. *Self-check*: why does the balanced AVL tree survive the default `Drop` while the degenerate tree does not, and is "balanced" a safe thing to rely on for stack safety?

## Checklist

- Does each node have exactly one owner? If not, is the sharing deliberate (`Rc`) and are the back-edges `Weak` or indices?
- Do I need a parent link at all, or is a stack of ancestors during traversal enough?
- Would an arena with typed ids remove the `Rc<RefCell<..>>` entirely?
- What stops a stale `NodeId` from pointing at the wrong node (free list policy, generations)?
- Can input depth be attacker-controlled? Then do `eval`, `Clone`, `PartialEq`, `Debug` and `Drop` all survive it, or do I need a depth limit or an explicit stack?
- Do my iterators hold references (`&'a Node`) or ids, and does the caller need to mutate while iterating?
- If versions must survive edits, am I copying only the changed path and sharing the rest?
