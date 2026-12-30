# Project 18 — `avlmap`: an ordered map on a self-balancing AVL tree, built from `Option<Box<Node>>`

You will implement `BTreeMap`'s little cousin from scratch: an ordered map as an AVL tree where
every child is an `Option<Box<Node<K, V>>>`. There is no `Rc`, no `RefCell` and no `unsafe`. This is the
purest exercise in *ownership of a recursive structure*. Rotations become "move three boxes around
without ever having two owners", iterators have to borrow into a tree that mutates elsewhere, and
`IterMut` is famous for being the point where people think safe Rust cannot express the thing.
(It can.) You also meet `Borrow<Q>` (why you can look up a `String` key with a `&str`) and the
classic trap of a deeply nested `Drop`.

**Difficulty:** ★★★★☆ · **Estimated time:** 14–20 hours ·
**Prerequisites:** [Module 02 — ownership](../modules/02-ownership-borrowing/README.md),
[Module 03 — enums & patterns](../modules/03-structs-enums-patterns/README.md),
[Module 05 — iterators](../modules/05-collections-iterators-closures/README.md),
[Module 06 — traits & generics](../modules/06-traits-generics/README.md),
[Module 07 — lifetimes](../modules/07-lifetimes/README.md),
[Module 08 — smart pointers](../modules/08-smart-pointers-interior-mutability/README.md) (`Box`, `Drop`).

## What you will learn

| Rust concept | Where it bites in THIS project | The question you must be able to answer afterward |
|---|---|---|
| Moving out of `&mut` (`Option::take`, `mem::replace`, `mem::take`) | Every rotation and every `remove` | Why is `let n = self.left;` rejected on `&mut self`, and what does `take()` leave behind so the type stays valid? |
| `Option<Box<T>>` as an owning tree edge; `as_ref`, `as_deref`, `as_deref_mut` | Traversal without moving | What is the type of `self.left.as_deref()` and why is it not `Option<&Box<Node>>`? |
| Ownership shuffles | A rotation re-parents a subtree with no clone | At the instant between "detach" and "attach", who owns the subtree? |
| Recursion vs `&mut` | Recursive `insert`/`remove` returning the new subtree root | Why does a function that rebalances take `Box<Node>` by value and return `Box<Node>`, versus taking `&mut Option<Box<Node>>`? Trade-offs? |
| Generics with trait bounds: `K: Ord`, `Borrow<Q>`, `Q: ?Sized` | `get(&"abc")` vs `get("abc")` on `String` keys | Why does `String: Borrow<str>` make lookups allocation-free, and why must `Borrow`'s `Ord`/`Eq`/`Hash` agree with the owned type? |
| Lifetimes in iterators | `Iter<'a, K, V>` holds `&'a Node` stack | Why can `Iter::next` return `&'a V` rather than a reference tied to `&mut self`? |
| `IterMut` and the aliasing rule | Yielding `&mut V` for many nodes at once | Why does this *not* violate "one `&mut` at a time", and which data structure in your iterator proves it to the compiler? |
| `DoubleEndedIterator`, `ExactSizeIterator`, `FusedIterator` | `.rev()`, `.len()` | What invariant must a double-ended iterator keep when both ends meet? |
| `Drop` and the call stack | Dropping a 1,000,000-node degenerate tree | Where exactly does the default drop recurse, and what does your explicit `Drop` use instead of the call stack? |
| Invariants and testing | A test-only `assert_invariants()` | Which invariants are structural (types guarantee) vs semantic (you must check)? |

## Ground rules

1. **Std only.** No `BTreeMap` in the implementation (allowed only as the *test oracle*), no `Rc`, `RefCell`, `unsafe`, raw pointers, or `NonNull`.
2. **No `unwrap()`/`expect()` in non-test code** except where an invariant is *proven in a comment* directly above (one line: why `None` is impossible). Count them; the budget is 5.
3. **No `clone()` of keys or values inside the tree algorithms** (insert/remove/rotate/iterate). `K: Clone` bounds in the core API are a bug.
4. **Write each rotation first as a diagram in a comment**, then in code. No code before the diagram.
5. **Public API stays safe and minimal.** Internal helpers are private; `assert_invariants` is `#[cfg(test)]`. Note that `cfg(test)` items are visible only to unit tests *inside* `src/` (`#[cfg(test)] mod tests;`), never to `tests/*.rs` integration tests, which link your crate as an ordinary dependency. So everything that calls `assert_invariants` or builds a degenerate chain out of the private `Node` (the oracle test, the invariant tests, R9) lives in `src/` unit tests (the BTreeMap oracle is fine there: it is test code). Put only public-API tests in `tests/`.
6. **Recursion is allowed for insert/remove (tree height is O(log n)). It is not allowed for `Drop` or iterators.**

**Forbidden shortcuts (and why):**

| Do not use | Why |
|---|---|
| `std::collections::BTreeMap`/`BTreeSet` in non-test code | The whole point. Use as oracle in test code only (`#[cfg(test)]` modules or `tests/`). |
| `Vec<Option<Node>>` + indices instead of `Box` | A different project (see arena in `domtree`). Here you must wrestle with `Box` ownership. |
| `Option::map(...)`-chains that hide a move you do not understand | Write the `match`/`take()` form first, refactor to combinators after it passes tests. |
| `Box<Node>` -> `Rc<Node>` "to make iterators easy" | Removes exactly the borrow problem `Iter`/`IterMut` teach. |
| `mem::transmute`, `Box::into_raw`, `as *mut` for `IterMut` | The safe solution exists (a stack of `&mut`); finding it is the lesson. |
| `K: Clone` to "simplify" `remove` of a two-child node | Successor extraction must *move* the key/value up. |

## Concept labs

Do each lab BEFORE the milestone that needs it. Type snippets by hand in a scratch directory under `/tmp` (not your project) and write your **Predict** answer down before running.

### Lab A — Deliberately broken: popping from a boxed list (before M1)

```rust
struct Node { val: i32, next: Option<Box<Node>> }
struct Stack { head: Option<Box<Node>> }
impl Stack {
    fn pop(&mut self) -> Option<i32> {
        match self.head {
            Some(node) => { self.head = node.next; Some(node.val) }
            None => None,
        }
    }
}
fn main() { let mut s = Stack { head: None }; println!("{:?}", s.pop()); }
```

**Predict:** error code (**E0507**) and *what the compiler thinks could go wrong* if it allowed this. **Fix it two different ways:** (1) `self.head.take()`; (2) `std::mem::replace(&mut self.head, None)`. Explain what value sits in `self.head` between the first and second line of the fixed `pop`, and why the type system demanded you put *something* there.

### Lab B — `Borrow` in action (before M3)

```rust
use std::collections::BTreeMap;
fn main() {
    let mut m: BTreeMap<String, i32> = BTreeMap::new();
    m.insert("a".to_string(), 1);
    println!("{:?}", m.get("a"));
    println!("{:?}", m.get(&"a"));
}
```

**Predict:** which line fails and with what error (**E0277**: `String: Borrow<&str>` is not satisfied). **Explain** why `"a"` (type `&str`, so `Q = str`) works but `&"a"` (so `Q = &str`) does not. Then read the signature of `BTreeMap::get`, write *your own* signature for `AvlMap::get` with `K: Borrow<Q>, Q: Ord + ?Sized`, and write down what `?Sized` allows (`Q = str`, `Q = [u8]`) that omitting it would forbid.

### Lab C — Deliberately broken: the naive `IterMut` (before M6)

```rust
struct Node { val: i32, next: Option<Box<Node>> }
struct IterMut<'a> { next: Option<&'a mut Node> }
impl<'a> Iterator for IterMut<'a> {
    type Item = &'a mut i32;
    fn next(&mut self) -> Option<Self::Item> {
        self.next.map(|n| {
            self.next = n.next.as_deref_mut();
            &mut n.val
        })
    }
}
fn main() {
    let mut head = Node { val: 1, next: Some(Box::new(Node { val: 2, next: None })) };
    for v in (IterMut { next: Some(&mut head) }) { *v += 10; }
}
```

**Predict:** the error (**E0507**: cannot move out of `self.next` which is behind a mutable reference). `&mut` references are not `Copy`; `Option<&mut T>::map` takes `self` by value. **Fix it** with one method call (hint: the same method as Lab A) and then explain why the fixed version is sound *even though* it hands out a `&mut` to `n.val` while keeping a `&mut` to `n.next`: what does the compiler see about the two fields? Now sketch on paper why a *tree* is harder than this list: after yielding a node, you have *two* subtrees to visit later.

### Lab D — Drop recursion (before M7)

```rust
struct Node { next: Option<Box<Node>> }
fn main() {
    let mut head: Option<Box<Node>> = None;
    for _ in 0..1_000_000 { head = Some(Box::new(Node { next: head })); }
    println!("built");
    drop(head);
    println!("dropped");
}
```

**Predict:** does it print `dropped`? **Run it.** (Output: `built`, then `thread 'main' has overflowed its stack` and an abort. The *build* was iterative; the compiler-generated `Drop` is recursive.) **Explain.** Now write an explicit `impl Drop for Node` that takes `next` and loops (without recursion). Verify with the same program. Then answer: an AVL tree has height ≤ ~1.44·log2(n). Is the default recursive drop actually dangerous for your *AVL* tree? What if someone builds a degenerate tree through a private bug? Decide whether your `Drop` is needed, and write the reasoning in DESIGN.md (the acceptance tests will make you build one anyway for the iterators).

### Lab E — `as_ref` vs `as_deref` (before M1)

```rust
fn main() {
    let o: Option<Box<String>> = Some(Box::new("avl".to_string()));
    let a: Option<&Box<String>> = o.as_ref();
    let b: Option<&str> = o.as_deref().map(|s| s.as_str());
    let c: Option<&String> = o.as_deref();
    println!("{a:?} {b:?} {c:?}");
    let mut m: Option<Box<i32>> = Some(Box::new(1));
    if let Some(x) = m.as_deref_mut() { *x += 1; }
    println!("{m:?}");
}
```

**Predict** the output (`Some("avl") Some("avl") Some("avl")` then `Some(2)`). **Explain** what `as_deref` does with `Deref` and why it is the right tool for walking a `Box` chain. Change `a`'s annotation to `Option<&String>` and read the **E0308** message and its suggested fix.

## Requirements

### API

```rust
pub struct AvlMap<K, V> { root: Option<Box<Node<K, V>>>, len: usize }

impl<K: Ord, V> AvlMap<K, V> {
    pub fn new() -> Self;
    pub fn len(&self) -> usize;       pub fn is_empty(&self) -> bool;
    pub fn insert(&mut self, k: K, v: V) -> Option<V>;
    pub fn get<Q>(&self, k: &Q) -> Option<&V> where K: Borrow<Q>, Q: Ord + ?Sized;
    pub fn get_mut<Q>(&mut self, k: &Q) -> Option<&mut V> where K: Borrow<Q>, Q: Ord + ?Sized;
    pub fn get_key_value<Q>(&self, k: &Q) -> Option<(&K, &V)> where /* same */;
    pub fn contains_key<Q>(&self, k: &Q) -> bool where /* same */;
    pub fn remove<Q>(&mut self, k: &Q) -> Option<V> where /* same */;
    pub fn remove_entry<Q>(&mut self, k: &Q) -> Option<(K, V)> where /* same */;
    pub fn first_key_value(&self) -> Option<(&K, &V)>;   pub fn last_key_value(&self) -> Option<(&K, &V)>;
    pub fn pop_first(&mut self) -> Option<(K, V)>;       pub fn pop_last(&mut self) -> Option<(K, V)>;
    pub fn iter(&self) -> Iter<'_, K, V>;                pub fn iter_mut(&mut self) -> IterMut<'_, K, V>;
    pub fn keys(&self) -> impl DoubleEndedIterator<Item = &K>;   pub fn values(&self) -> impl DoubleEndedIterator<Item = &V>;
    pub fn range<Q, R>(&self, r: R) -> Range<'_, K, V> where K: Borrow<Q>, Q: Ord + ?Sized, R: RangeBounds<Q>;
    pub fn entry(&mut self, k: K) -> Entry<'_, K, V>;
    pub fn clear(&mut self);
}
```

* **R1 (ordering).** `iter()` yields keys ascending; `.rev()` descending. `Iter` implements `DoubleEndedIterator + ExactSizeIterator + FusedIterator`. Interleaving `next()` and `next_back()` never yields an item twice and ends exactly when they meet.
* **R2 (AVL).** After every public mutation: for each node, `|height(left) - height(right)| <= 1` and `height = 1 + max(children)`; BST order holds; `len` equals node count. For `n` inserts in sorted order the height is ≤ `1.44 * log2(n+2)`.
* **R3 (insert).** Replacing an existing key keeps the *old key* and returns the old value (document this, as `std` does), so `len` unchanged.
* **R4 (remove).** Three cases (leaf, one child, two children). For two children, replace by in-order successor *by moving*, not cloning. Rebalancing walks back up the recursion path.
* **R5 (range).** `range(a..b)`, `range(..=b)`, `range("c"..)` with `Bound::Excluded` on either side (`(Bound<&Q>, Bound<&Q>)`). Panics like `BTreeMap::range` if start > end or both bounds are equal-and-excluded (document it, test it with `#[should_panic]`). `Range` is double-ended and takes O(log n + k). `IterMut` need not be double-ended.
* **R6 (iterators).** `Iter` (items `(&K, &V)`), `IterMut` (items `(&K, &mut V)`), `IntoIter` (items `(K, V)`, consuming, double-ended, drops the remainder correctly if not exhausted; note the front and back ends cannot each *own* the same ancestor `Box`, so decide up front how the back end gets its nodes while staying O(height) and without `unsafe`), plus `IntoIterator` for `AvlMap`, `&AvlMap`, `&mut AvlMap`. All three use O(height) extra space; none recurse.
* **R7 (entry).** `Entry::{Occupied, Vacant}` with `or_insert`, `or_insert_with`, `or_default`, `and_modify`, `key`, and for `OccupiedEntry`: `get`, `get_mut`, `into_mut`, `insert`, `remove`. Word-count example must compile: `*map.entry(w).or_insert(0) += 1;`.
* **R8 (traits).** `Default`, `Debug` (format `{k: v, ...}` in order), `Clone` (where `K: Clone, V: Clone`, implemented *without recursion on the stack* or proven depth-safe), `PartialEq/Eq` (element-wise, order-significant), `FromIterator<(K, V)>`, `Extend`, `Index<&Q>` (panics on missing key, like `HashMap`).
* **R9 (drop).** `Drop` frees nodes without recursion deeper than a small constant. Test: dropping a hand-built 1,000,000-node *degenerate* chain (test helper only) does not overflow the stack of a thread spawned with a 256 KiB stack.

### Example

```text
let mut m = AvlMap::new();
for w in "the quick brown fox jumps over the lazy dog the end".split(' ') { *m.entry(w).or_insert(0) += 1; }
m.iter().collect::<Vec<_>>()   // [("brown",1),("dog",1),("end",1),("fox",1),("jumps",1),("lazy",1),("over",1),("quick",1),("the",3)]
m.range("e".."l").map(|(k, _)| *k).collect::<Vec<_>>()  // ["end", "fox", "jumps"]
```

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `Node`, plain BST `insert`/`get`/`len`, `assert_invariants` (order + len) | Differential test vs `BTreeMap` on 10k random ops passes |
| M2 | Heights, balance factor, four rotations, rebalancing `insert` | `assert_invariants` checks AVL balance after every insert, including sorted/reverse/zig-zag input |
| M3 | `Borrow<Q>` lookups, `get_mut`, `contains_key`, `first/last` | `AvlMap<String, _>` queried by `&str` with no allocation (verify with a counting allocator or by type) |
| M4 | `remove` with rebalancing, `pop_first/last` | Random insert/remove mix keeps invariants; `len` correct |
| M5 | `Iter`, `IntoIter`, double-ended, `ExactSizeIterator` | Interleaved `next`/`next_back` property test; `rev()` equals reversed `collect` |
| M6 | `IterMut`, `Range`, `Entry` API | `IterMut` test mutates every value; word-count example compiles; range bounds table test |
| M7 | Iterative `Drop`, `Clone`, trait impls, benches vs `BTreeMap` | R9 passes; timing table (insert 1M random, lookup 1M, iterate) with commentary |

| # | Think first | Checkpoint question |
|---|---|---|
| M1 | What is `Option<Box<Node<K,V>>>`'s size? Is it a pointer or two words? Why? What does `len` buy you over counting? | Why does your recursive `insert` need `&mut Option<Box<Node>>` (or by-value in/out)? Show both signatures and pick one. |
| M2 | Draw the left-left, right-right, left-right, right-left cases with three nodes `a b c` and subtrees `t1..t4`. Label which `Box` moves where. | For a single left rotation write the sequence of `take()`/assignments. At no point may a subtree have two owners: show the instant each box is *momentarily nowhere* (a local variable). |
| M3 | What do `Q` and `K` have to agree on for `Borrow` to be *correct*, not just compile? | Why must `Hash`/`Eq`/`Ord` on `Q` be consistent with those on `K`? Give a counterexample type. |
| M4 | In which order do heights get recomputed on the way back up? What if the removed node had two children and you also pull up a successor? | Show the exact case where rebalancing after remove needs *more than one* rotation on the same path. |
| M5 | What does the iterator store? Why a stack of `&'a Node` and not parent pointers? How do you make the back end work? | Why does `Iter::next` return `Option<(&'a K, &'a V)>` and not tie the lifetime to `&mut self`? What would break if it did? |
| M6 | For `IterMut`, what does each stack frame need to own so that no two `&mut` alias? | In one paragraph: why is it fine that you hold `&mut` to a node's value *and* `&mut` to its right subtree at the same time? |
| M7 | What is the maximum recursion depth of your `insert`? Of the default drop of a *valid* AVL tree? | Does the 1,000,000-node chain test pass without the custom `Drop`? What does that tell you about the "valid tree" assumption? |

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs        pub use map::AvlMap; pub use iter::{Iter, IterMut, IntoIter, Range}; pub use entry::*;
src/node.rs       struct Node<K, V> { key: K, val: V, height: u8, left: Link<K, V>, right: Link<K, V> }
                  type Link<K, V> = Option<Box<Node<K, V>>>;
                  fn height<K, V>(l: &Link<K, V>) -> u8;   fn balance<K, V>(n: &Node<K, V>) -> i8;   fn update<K, V>(n: &mut Node<K, V>);
                  fn rotate_left<K, V>(n: Box<Node<K, V>>) -> Box<Node<K, V>>;   fn rotate_right<..>(..);   fn rebalance<..>(n: Box<Node<K, V>>) -> Box<Node<K, V>>;
src/map.rs        fn insert_node<K: Ord, V>(link: Link<K, V>, k: K, v: V, old: &mut Option<V>) -> Box<Node<K, V>>;
                  fn remove_node<K, V, Q>(link: Link<K, V>, k: &Q, out: &mut Option<(K, V)>) -> Link<K, V> where ..;
                  fn take_min<K, V>(n: Box<Node<K, V>>) -> (Link<K, V>, Box<Node<K, V>>);   // detach the leftmost
src/iter.rs       pub struct Iter<'a, K, V> { front: Vec<&'a Node<K, V>>, back: Vec<&'a Node<K, V>>, remaining: usize }
src/entry.rs      pub enum Entry<'a, K, V> { Occupied(OccupiedEntry<'a, K, V>), Vacant(VacantEntry<'a, K, V>) }
src/tests.rs      #[cfg(test)] oracle + invariants + R9 chain builder (needs private `Node` and `assert_invariants`)
tests/            public-API-only tests (borrow tests, word-count example)   benches as bin: src/bin/bench.rs
```

### Design decisions you must make and justify

1. **Rotation style:** by-value `fn rotate_left(Box<Node>) -> Box<Node>` vs in-place on `&mut Box<Node>` with `mem::replace`/`take`. The by-value version consumes the `Box` and returns one, so a caller can never observe a half-rotated node; the in-place version needs a placeholder (`take`/`replace`) while it works. Which composes better with recursive `insert`?
2. **Height storage:** `u8` height per node (max height of a 2^64-node AVL tree is under 100) vs storing only a `-1/0/+1` balance factor (smaller, trickier updates on remove). Choose; justify with `size_of::<Node<u32,u32>>()`.
3. **`insert` signature:** by-value-in/by-value-out (`fn insert(link: Link) -> Box<Node>`) or `&mut Link` with `take()` at the top. How does each affect the "old value" out-parameter?
4. **Two-child removal:** extract the successor with a recursive `take_min` returning the new subtree, or swap key/value *by `mem::swap`* with the successor and remove that. Which one avoids a second lookup? Which needs less careful ownership reasoning?
5. **`Range` start-up:** how do you build the initial stack for "first element ≥ lower bound" in O(log n), for all three `Bound` kinds, with `Borrow<Q>`? How does the *back* end do the mirror image? There is no `remaining` count here, so how do the two ends know they have met (and what if they meet on the same node)?
6. **`IterMut` shape:** see Lab C and Hint 4. State, as a comment above the struct, the invariant that makes your iterator sound.
7. **`Entry` for `Vacant`:** `VacantEntry::insert` must return `&'a mut V` to the node it just created. Trap: `insert` *moves* the key into the tree, so "insert, then `get_mut(&key)`" does not compile (E0382) and `K: Clone` is forbidden. Work out how to find the new node again without the key (hint: what did you know *during* the insert walk, and what can a rotation change about it?) vs a stack of `&mut` links down to the insertion point (one walk, hard because rebalancing happens on the way back up). Choose v1 = the first; do the other as stretch 1.
8. **`ExactSizeIterator`:** a `remaining: usize` counter is trivial; what do you do for `Range`, where the count is not known up front? (Answer: you don't implement it. Say why.)

### Compiler errors you WILL hit

| Error | Where | Why the compiler is right | Shape of the fix |
|---|---|---|---|
| **E0507** cannot move out of `node.left` which is behind a mutable reference | `rotate_right(&mut self)`: `let l = self.left;` | Moving out would leave `self.left` uninitialised while `self` is still usable. | `self.left.take()`; the `None` left behind is a valid state of the type. |
| **E0382** use of moved value `node` | after `rotate_left(node)` you read `node.height` | By-value rotation consumes the `Box`. | Use the returned box; arrange each function as "take in, return out". |
| **E0499 / E0506** cannot borrow `*link` as mutable more than once / cannot assign to `*link` because it is borrowed | `while let Some(n) = link.as_mut() { link = &mut n.left; }` followed by `*link = Some(new_node)` | The scrutinee `link.as_mut()` keeps a reborrow of `*link` alive past the loop, so the final assignment conflicts. | Re-assign via a cursor loop that matches `link` itself: `loop { match link { Some(n) => link = &mut n.left, None => break } }` (this form compiles; work out why); or avoid by recursion. (A known borrow-checker limitation exists in some *conditional return* shapes. For example, a guard arm such as `Some(n) if n.right.is_some() => cur = &mut n.right, Some(_) => break` followed by a use of `cur` fails with E0499/E0506; test the condition with `cur.as_ref().is_some_and(..)` in the `while` header instead. If you hit it, restructure rather than reach for `unsafe`.) |
| **E0106** missing lifetime specifier | `pub struct Iter<K, V> { stack: Vec<&Node<K, V>> }` | A struct holding a reference must name the borrow it depends on. | `Iter<'a, K, V>`, plus `K: 'a, V: 'a` is *inferred*; explain why you do not have to write it. |
| **E0277** `String: Borrow<&str>`, or `Q` size not known at compile time | `get("a")` on `K = String` without `?Sized`, or `get(&"a")` | `Q = str` is unsized; `&"a"` made `Q = &str`. | Add `?Sized` to `Q`; call `get("a")`. |
| **E0308** mismatched types `Option<&Box<Node>>` vs `Option<&Node>` | `self.left.as_ref()` fed into a function expecting `Option<&Node>` | `as_ref` keeps the `Box`. | `as_deref()`. |
| **E0502** cannot borrow `*self` as mutable because it is also borrowed as immutable | `for (k, v) in map.iter() { map.insert(..) }` in a test or in `Extend`/`retain`-style helper | `Iter` holds `&'a Node`s into the tree for the whole loop; an insert could rotate those nodes away. This is the iterator-invalidation bug other languages leave to you. | Collect what you need first, or build a new map; explain why this error is a feature. |
| **E0509** cannot move out of type `AvlMap`, which implements the `Drop` trait | `IntoIter { next: self.root }` in `fn into_iter(self)` | A type with a destructor must stay whole until `drop` runs, or `drop` would see a half-moved value. | `let root = self.root.take();` (leaves `None` for `drop` to see), or `mem::take(&mut self.root)`. |
| **E0594/E0596** cannot assign to / borrow as mutable through `&` | writing `n.val = v` after getting `n` through `as_deref()` | Shared reference. | `as_deref_mut()`. |

<details><summary>Hint 1: nudge — the heart of a rotation</summary>

For a right rotation on `n` you need `n.left` (call it `l`). Take `l` out of `n` with `take()`. Then `l.right` must become `n.left`, and `n` must become `l.right`. Three assignments, and each uses `take()`/move on the right-hand side. Write them in the right order on paper so that no `Box` is ever referenced twice. Then recompute `n.height` *before* `l.height` — why that order?
</details>

<details><summary>Hint 2: concept pointer — "rebalance returns the new root"</summary>

If `insert_node(link: Link<K, V>, ..) -> Box<Node<K, V>>` recurses into `left` or `right` by `node.left = Some(insert_node(node.left.take(), ..))` and then ends with `rebalance(node)`, you never hold two live borrows. Notice what `take()` is doing here: it is you telling the compiler "I own this edge for the duration of the call". What happens if the recursion hits an early return, and where does the taken subtree go?
</details>

<details><summary>Hint 3: concept pointer — the iterator stack</summary>

An in-order `Iter` pushes "the left spine" of a subtree: push the node, then go left until `None`. `next()` pops a node, pushes the left spine of its **right** child, and yields. Why is the stack at most `height + 1` long? What makes the *back* iterator symmetric, and how do `remaining` counters keep the two stacks from crossing?
</details>

<details><summary>Hint 4: shape — a sound `IterMut`</summary>

You cannot keep "a `&mut Node` and also `&mut` to its parts later". Take the node apart *once*, by destructuring `Node { key, val, left, right, .. }` through the `&mut`. After that, `key`/`val` and each child link are *separate* `&mut` bindings (disjoint fields). Yield one, keep another on the stack. So the stack's frames hold `(&'a K, &'a mut V)` pairs *and* the not-yet-visited `Option<&'a mut Node>` right subtrees. Think about what to push when, and why the **order** you push them matters for in-order output.
</details>

<details><summary>Hint 5: shape — iterative drop</summary>

`impl Drop for AvlMap`: move `root` into a `Vec<Box<Node>>` work list; loop: pop a node, `take()` both children and push them if `Some`, let the node (now childless) drop. Each node is dropped at O(1) depth. Remember `IntoIter` has its own remaining nodes to free the same way.
</details>

## Acceptance criteria

* `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` all clean. Two lints you will meet: `clippy::reversed_empty_ranges` (deny by default) fires on a literal `range(5..3)` in your `#[should_panic]` test, so write it as a `(Bound::Included(&5), Bound::Included(&3))` tuple; and `clippy::type_complexity` fires on a stack of `(&K, &mut V, Option<&mut Node>)` tuples, so give the frame a `type` alias or a small struct.
* **Oracle test:** 200k random operations (insert / remove / get / range / iter / pop_first) with a seeded hand-written PRNG, comparing every observable result with `BTreeMap` and calling `assert_invariants()` after each mutation (reduce to every 100th op for the largest runs).
* **Invariants checked by `assert_invariants` (test-only):** BST ordering with *strict* comparison; stored `height` equals recomputed; balance in `{-1,0,1}`; `len` equals node count; no cycles (a visited counter ≤ `len`).
* **Edge cases (each a named test):** empty map everything; single element remove; remove root with two children; duplicate insert returns `Some(old)`; remove missing key; ascending / descending / zig-zag 100k inserts have height ≤ 1.44·log2(n+2); `range` with each of the 9 bound-kind combinations; `range` on empty range; `rev()` of `range`; `IntoIter` dropped half-way (use a `DropCounter` value type to prove exactly `n` drops overall).
* **Borrow tests:** compile-fail tests documented in a `docs/` file (or `compile_fail` doctests) proving that you cannot call `insert` while an `Iter` is alive and that two `get_mut` borrows conflict.
* **Stack test:** R9 under a 256 KiB thread stack for drop and `IntoIter` on the degenerate chain, `Clone` of a valid 1M-node tree, and recursive `insert` of 1M ascending keys, all on the same small stack.
* **Miri:** `cargo +nightly miri test` passes (it should: no `unsafe`). Miri is ~100x slower, so gate the big tests with `cfg!(miri)` (e.g. 3k ops instead of 200k, skip the 1M-node stack tests with `#[cfg_attr(miri, ignore)]`); expect minutes, not seconds, even so.
* **Perf sanity (release):** insert 1M random `u64`s within 10x of `BTreeMap`; document the ratio and why `BTreeMap` wins (cache behaviour of B-tree nodes vs pointer-chasing).

## Reflection

Answer in `DESIGN.md`, in your own words, with evidence from your own tests and measurements.

1. Explain why `Option<Box<Node>>` can be pointer-sized (niche) and what that says about `None` vs `Some` in memory. Print `size_of` for `Option<Box<Node<u32,u32>>>` and `Node<u32,u32>` and explain each number.
2. `take()` and `mem::replace` both "move out of a `&mut`". What invariant is the language protecting, and what would a language with a GC let you do instead?
3. What would break if you changed `Link` from `Option<Box<Node>>` to `Option<Rc<Node>>`? (Consider `insert`, `get_mut`, `IterMut` separately.)
4. In your first language, you would give each node a `parent` pointer to make iteration and deletion easy. Why does that not fit `Box`, and how does the explicit stack in your iterator replace it?
5. Explain, in terms of lifetimes, why `Iter<'a, K, V>::next` may return `&'a V` that outlives the call to `next`, whereas a *lending iterator* could not. Why is `IterMut` fine with this signature?
6. `K: Borrow<Q>` — why is the bound on `K` and not `Q`? Why does `remove` need the same bound as `get`?
7. What would go wrong if `insert` replaced the stored key as well as the value? Can you write a `Borrow`-based counterexample where the *old* key and the *new* key are `Ord`-equal but distinguishable?
8. Where did you reach for recursion, where for an explicit stack, and what was the rule you used to choose?

## Stretch goals

1. **One-lookup `Vacant::insert`** via a path of `&mut` links (the "cursor" problem): explain the borrow-checker limits you hit.
2. **`BTreeMap`-style `split_off`/`append`** via `concat` of AVL trees in O(log n) (join-based algorithms).
3. **Order statistics:** add `size` to nodes, implement `nth(i)` and `rank(&k)` in O(log n); update every rotation.
4. **Persistent AVL:** replace `Box` with `Rc` and path-copy on insert (shares structure; compare with the `Rope` in [project 16](16-textbuf.md)).
5. **`Allocator`-free arena version** (`Vec<Node>` with `u32` links) and measure the cache effect (preview of [Module 13](../modules/13-performance-engineering/README.md)).
6. **`unsafe` parent-less cursor** using `NonNull`, with a written safety argument for each block, checked under Miri (preview of [Module 11](../modules/11-unsafe-and-internals/README.md)).

## Further reading

* The Rust Book: ch. 15.1 (`Box`), 15.3 (`Drop`), ch. 10.3 (lifetimes), ch. 13.2 (iterators).
* *Learn Rust With Entirely Too Many Linked Lists* (rust-unofficial.github.io/too-many-lists): especially the chapters on the singly-linked stack (`IterMut`) and "A Bad Safe Deque".
* std docs: `Option::{take, replace, as_deref, as_deref_mut}`, `std::mem::{take, replace, swap}`, `core::borrow::Borrow`, `std::ops::RangeBounds`, `std::collections::btree_map::Entry`.
* Rustonomicon: "Implementing Vec" and "Drop check".
* Adelson-Velsky & Landis (1962) or any algorithms text for the AVL rotation cases; Wikipedia's "AVL tree" for diagrams.
