# Project 17 — `domtree`: an HTML-ish DOM with parent pointers, built with `Rc`/`Weak` and then rebuilt with an arena

You will build a small document tree that browsers and XML libraries take for granted: nodes with
children **and** a pointer back to their parent, a tiny parser, tree walks, CSS-like selectors
(`div > p.note`) and mutation (append, remove, move a whole subtree). The design that comes
naturally in most languages (every node points at its parent and its children) is a reference cycle,
and in Rust that is a leak you have to *prove* you avoided. **v1** uses `Rc<RefCell<Node>>` plus `Weak` parents. **v2** uses an arena
and typed indices. You finish by writing up why v2 is what production code tends to choose.

**Difficulty:** ★★★★☆ · **Estimated time:** 14–18 hours ·
**Prerequisites:** [Module 03 — enums & patterns](../modules/03-structs-enums-patterns/README.md),
[Module 04 — errors](../modules/04-errors-modules-testing/README.md),
[Module 05 — iterators](../modules/05-collections-iterators-closures/README.md),
[Module 07 — lifetimes](../modules/07-lifetimes/README.md),
[Module 08 — smart pointers & interior mutability](../modules/08-smart-pointers-interior-mutability/README.md).

## What you will learn

| Rust concept | Where it bites in THIS project | The question you must be able to answer afterward |
|---|---|---|
| `Rc<T>`, `Weak<T>`, `strong_count`/`weak_count` | Child edges are strong, parent edges are weak | Draw the counts of a 3-node tree. What happens to each count when you detach the middle node? |
| Reference cycles and `Drop` | A parent<->child strong cycle never frees | How does a `Drop`-logging type *prove* a leak or its absence, and why is leaking "safe" in Rust? |
| `RefCell` borrow rules at run time | Every access to a node goes through `borrow()`/`borrow_mut()` | Which two lines in your code can panic with `BorrowMutError`/`BorrowError`, and what design removes them? |
| Returning references through guards | `fn name(&self) -> &str` is impossible with `RefCell` | Why does the guard (`Ref`) have to be what you return, and what does `Ref::map` buy you? |
| `Rc::ptr_eq` and identity vs equality | "Is this the same node?" vs "do these look alike?" | Why must node identity not be `PartialEq` on contents? |
| Iterators without long-lived borrows | Depth-first walk that yields nodes while the tree may be queried | Why must an iterator never store a `Ref` across `next()` calls? What does it store instead? |
| Arena + typed index (newtype `NodeId`) | v2 replaces pointers with `u32`s | What does the arena trade away (automatic freeing, dangling-id safety) and what does it gain (no `Rc`, no `RefCell`, `Copy` handles, cache locality)? |
| Aliasing XOR mutation on `Vec<Node>` | Moving a subtree needs two nodes mutated at once | Why does `&mut arena[a]` + `&mut arena[b]` fail (E0499), and what are three ways around it? |
| Traits and generics | `Visitor`/`Selector` matching over either representation | Could one `trait Dom` serve both implementations, and what would its associated types be? |

## Ground rules

1. **Std only.** No `scraper`, `html5ever`, `kuchiki`, `rctree`, `slotmap`, `generational-arena`. You write the parser, the tree and the arena.
2. **No `unwrap()`/`expect()` in library code.** Parse errors are `Result<_, ParseError>` with a line/column. `RefCell` borrow failures must be avoided by design; the one place you may use `try_borrow*` is in a test that provokes the failure.
3. **No `Rc<RefCell<_>>` in v2.** No `unsafe` anywhere.
4. **Parent links are `Weak`, always.** If a strong parent link ever appears, your leak test must catch it (that is the point of M3).
5. **No `clone()` on a node's data until you can state, in a comment, which borrow you could not satisfy** (`Rc::clone` for handles is exempt).
6. **Write the Drop-logging test type before the tree** (M0). You will use it in every later milestone.

**Forbidden shortcuts (and why):**

| Do not use | Why |
|---|---|
| `Rc<RefCell<Node>>` with *strong* parent links "and just remember to unlink" | It leaks on the first early return or error path. The task is to make the design leak-proof by construction. |
| `std::mem::forget` / `Box::leak` to silence a drop-order problem | Hides the bug the lab is meant to show. |
| `str::split`/`regex`-style tokenising for the HTML parser | Hand-roll with `char_indices` + `Peekable` so you own the lifetimes of the `&str` you slice. |
| Storing `Ref<'_, Node>` inside the tree iterator | Self-referential and runtime-panic-prone; see Lab C. |
| `Vec::remove` in the arena to delete a node | Shifts every later id, silently invalidating all `NodeId`s you handed out. Use free-list/tombstones. |
| A `HashMap<NodeId, Node>` "arena" | It is a different data structure with different perf; it skips the `Vec`-indexing/aliasing lesson. |

## Concept labs

Do each lab BEFORE the milestone that needs it. Type snippets by hand in a scratch directory under `/tmp` (not your project) and write your **Predict** answer down before running.

### Lab A — Prove a leak (before M0)

```rust
use std::cell::RefCell;
use std::rc::Rc;
struct N { name: &'static str, other: RefCell<Option<Rc<N>>> }
impl Drop for N { fn drop(&mut self) { println!("drop {}", self.name); } }
fn main() {
    let a = Rc::new(N { name: "a", other: RefCell::new(None) });
    let b = Rc::new(N { name: "b", other: RefCell::new(None) });
    *a.other.borrow_mut() = Some(Rc::clone(&b));
    *b.other.borrow_mut() = Some(Rc::clone(&a));
    println!("a strong = {}, b strong = {}", Rc::strong_count(&a), Rc::strong_count(&b));
    drop(a);
    drop(b);
    println!("end of main");
}
```

**Predict:** both counts, and whether `drop a`/`drop b` lines appear. **Run it.** Counts are 2 and 2; *no drop lines*. **Explain:** each node is kept alive by the other; after `drop(a)` its count falls 2→1, never 0. Now change *one* of the two `other` fields to `RefCell<Option<Weak<N>>>` (use `Rc::downgrade`) and predict again. Note that Rust never promised leak freedom: `mem::forget` and cycles are safe code.

### Lab B — Deliberately broken: returning data borrowed from a guard (before M1)

```rust
use std::cell::RefCell;
use std::rc::Rc;
struct Node { name: String }
fn name_of(n: &Rc<RefCell<Node>>) -> &str {
    &n.borrow().name
}
fn main() {
    let n = Rc::new(RefCell::new(Node { name: "div".into() }));
    println!("{}", name_of(&n));
}
```

**Predict** the error code (**E0515**: cannot return value referencing temporary value) and name the temporary. **Fix it two different ways** and say what each costs: (1) return an owned `String`; (2) take a closure `FnOnce(&str) -> R` and run it while the `Ref` is alive; then (3) read about `Ref::map` and return `Ref<'_, str>`. Decide which one your `Node::tag()` will use. (For `Option<Ref<'_, str>>`, where a text node has no tag, read `Ref::filter_map`.)

### Lab C — Provoke `BorrowMutError` (before M1)

```rust
use std::cell::RefCell;
fn main() {
    let c = RefCell::new(vec![1, 2, 3]);
    for x in c.borrow().iter() {
        if *x == 2 { c.borrow_mut().push(99); }
    }
}
```

**Predict** the line of the panic and its message. **Run it** (`RefCell already borrowed`). **Explain:** the `Ref` from `c.borrow()` lives for the whole `for` loop. Fix it twice: collect indices/values first; or restructure so the mutation happens after the guard is dropped. Then write: *what would a tree iterator that stores a `Ref` between `next()` calls do to a caller who removes a child inside the `for` loop?*

### Lab D — Identity, `Weak`, and what `upgrade` returns (before M2)

```rust
use std::rc::{Rc, Weak};
fn main() {
    let x = Rc::new(String::from("x"));
    let y = Rc::new(String::from("x"));
    println!("{} {}", x == y, Rc::ptr_eq(&x, &y));
    let w: Weak<String> = Rc::downgrade(&x);
    println!("{} {}", Rc::strong_count(&x), Rc::weak_count(&x));
    println!("{:?}", w.upgrade());
    drop(x);
    println!("{:?}", w.upgrade());
}
```

**Predict** all five values. **Run it.** `true false`, `1 1`, `Some("x")`, `None`. **Explain** why `upgrade()` returns `Option<Rc<_>>` and what it *temporarily does* to `strong_count` while the returned `Rc` is alive (add a print to check).

### Lab E — Deliberately broken: two `&mut` into one arena (before M4)

```rust
fn main() {
    let mut arena = vec![String::from("a"), String::from("b")];
    let (i, j) = (0, 1);
    let a = &mut arena[i];
    let b = &mut arena[j];
    a.push('!');
    b.push('?');
    println!("{arena:?}");
}
```

**Predict** the code (**E0499**) and why the compiler rejects it even though `i != j`. **Fix it three ways:** `split_at_mut`, `mem::take`/`swap` out one element and put it back, and do the two mutations one after the other. Which one will `move_subtree` use, and why?

## Requirements

### Document model

* **R1.** `NodeKind::Element { tag: String, attrs: Vec<(String, String)> }` and `NodeKind::Text(String)`. Elements may have children; text nodes may not (make "text with children" unrepresentable, or return an error such as `DomError::TextHasNoChildren` from `append_child`/`insert_before`; say which and why). Whatever you pick, a failed operation must leave the tree unchanged (do the checks before the first mutation).
* **R2.** Attribute names are lower-cased on parse; `class` is a space-separated list; `id` is unique *per document only by convention* (do not enforce, but `get_element_by_id` returns the first in document order).
* **R3.** Operations on both versions (the trait is optional; the *behaviour* is required):

| Operation | Semantics |
|---|---|
| `append_child(parent, child)` | Adds as last child. If `child` already has a parent, it is first detached (a *move*). Appending a node under its own descendant (or itself) returns `Err(DomError::WouldCreateCycle)`. |
| `insert_before(parent, child, reference)` | `reference` must be a child of `parent` else `Err(NotAChild)`. `child == reference` is a no-op `Ok(())`. If `child` is already a child of `parent` it is a move: compute the insertion index only *after* detaching `child`. Same cycle rule as `append_child`. |
| `remove(node)` | Detaches from its parent. The subtree stays valid and owned by whoever still holds the handle. |
| `parent(node)`, `children(node)`, `first_child`, `next_sibling`, `prev_sibling` | Navigation. Roots have no parent. |
| `descendants(node)` | Pre-order iterator, lazy. Yields `node` itself first (this is what Hint 2's stack implies); `query_*` skip it. |
| `text_content(node)` | Concatenated text of all descendant text nodes, document order. |
| `to_html(node)` | Serialises back; escapes `&`, `<`, `>` in text and `&`, `"` in attribute values (attribute `&` must be escaped or `parse(to_html(t))` will not round-trip). Valueless attributes serialise as `name=""`. Void elements serialise as `<br>` with no closing tag and no children. Iterative, so deep trees work. |

### Parser

* **R4.** Grammar: `<tag a="x" b='y' c>children</tag>`, text, void elements `br`, `hr`, `img`, `input` (no closing tag), `<!-- comments -->` (dropped), and the entities `&amp; &lt; &gt; &quot;`. Unclosed or mismatched tags are errors with `(line, col)` — no browser-style error recovery. Pin these down before writing error tests: positions are 1-based, `col` counts `char`s; a mismatched or stray close tag is reported at its `<`; an unclosed element at its own opening `<` (the innermost unclosed one); a bad entity at its `&`; an unterminated comment at its `<!--`. Tag and attribute names are lower-cased. Text is kept verbatim (whitespace-only text nodes are real text nodes). A bare `&` or an unknown entity such as `&nbsp;` is an error. `<x/>` self-closing syntax, unquoted attribute values and `<!DOCTYPE>` are errors; `<br>` is accepted and `</br>` is a stray close tag. A valueless attribute has value `""`.
* **R5.** `parse(&str) -> Result<Document, ParseError>`. `Document` is up to you; the simplest is a synthetic root element (e.g. tag `#document`, which `to_html` serialises as just its children) holding the top-level nodes, so that text and several top-level elements have a parent. The parser works on `&str` and allocates `String`s only for node data, never for scanning.

### Selectors

* **R6.** Grammar: compound selectors `tag`, `.class`, `#id`, `*`, `tag.class#id.other`; attribute presence/equality `[href]`, `[type="text"]`; combinators: descendant (space), child (`>`); comma-separated lists. Attribute values must be quoted (single or double); `[a=b]` is an error. Tag and attribute names match lower-cased; class and id values are case-sensitive.
* **R7.** `query_all(root, &Selector) -> Vec<NodeHandle>` in document order, over the descendants of `root` (not `root` itself, like DOM `querySelectorAll`; ancestors of `root` still take part in combinator matching), no duplicates (a node matched by two comma alternatives appears once). `query_first` stops early.
* **R8.** Parse selectors into a `Selector` AST (enum), then match right-to-left starting from the candidate node, walking `parent` links. This is why parent pointers exist.

Example session:

```text
$ domtree page.html 'div > p.note'
<p class="note">Remember the milk</p>
<p class="note big">Second</p>
$ domtree page.html 'ul li, ol li' --count
7
```

### v1 vs v2 interface

* **R9 (v1).** `type Handle = Rc<RefCell<Node>>` or a newtype `NodeRef(Rc<RefCell<NodeData>>)`. Parent = `Weak`. Children = `Vec<Handle>`.
* **R10 (v2).** `struct Arena { nodes: Vec<Slot> }`, `#[derive(Copy, Clone, PartialEq, Eq, Hash)] struct NodeId { idx: u32, generation: u32 }` (newtype-style, no public constructor). Removal = detach (O(children of parent)), freeing = explicit `free_subtree` that puts slots on a free list. **Stale ids must not alias new nodes silently:** compare the id's `generation` with the slot's on every lookup (return `Err(DomError::StaleId)`).
* **R11.** Both versions pass the **same** test suite. Write the tests against a small trait or a macro that instantiates them twice, so the equivalence is checked, not claimed.

## Milestones

| # | What | Done when |
|---|---|---|
| M0 | `DropLog` test type; Lab A reproduced in your own crate | A test asserts a strong cycle leaks and a weak edge frees (via drop counter) |
| M1 | v1 node + build tree by hand + navigation + `to_html` | Round-trip test for hand-built trees; no `RefCell` panics |
| M2 | v1 mutation: `append_child` (with move), `insert_before`, `remove`, cycle check | After any sequence of ops, every child's `parent` is its real parent (invariant test) |
| M3 | Leak proofs | Build/mutate/drop 10,000 random trees: live `DropLog` count returns to 0; after running queries, `strong_count` and `weak_count` of every node are back to their pre-query values (queries must not leave stray handles) |
| M4 | Parser (`parse`, `ParseError`) | Error tests with exact positions; `parse(to_html(t)) == t` structurally (compare kind and children recursively, never by `Rc` identity; restrict `t` to trees with no empty and no adjacent text nodes, which re-parse as one node, and no void element with children) |
| M5 | Selectors (parse + match + `query_all`) | 25+ selector tests including combinator edge cases |
| M6 | v2 arena version (same API) with generational ids | Shared test suite passes for both; stale-id tests pass |
| M7 | Benchmarks + `COMPARISON.md` | Table: build, query, move-subtree, memory (`size_of` per node + counts), for 100k nodes |

| # | Think first | Checkpoint question |
|---|---|---|
| M0 | What does the live-count global look like? (`thread_local! { static LIVE: Cell<usize> }` or a `Rc<Cell<usize>>` captured by each value?) Which is simpler to reason about and why is `static mut` out? Note `cargo test` runs each test on its own thread: a `thread_local!` counter is per test, a process-wide atomic would make parallel tests see each other's nodes. Each node needs to *own* a `DropLog` field so that dropping the node decrements the count. | After `drop(a); drop(b)` in Lab A, what is `LIVE`? After the `Weak` fix? |
| M1 | Who owns a node? Who can see it? What is the type of `children()`: `Vec<Handle>`, `Ref<'_, [Handle]>`, or an iterator? | Why can `Node::tag(&self)` not return `&str` here? What did you pick instead? |
| M2 | Write the *order of steps* of `append_child` when `child` already has a parent. At which step is each `RefCell` borrowed and released? | Where could two borrows of the *same* `RefCell` overlap, and how does your step order avoid them? |
| M3 | What is the invariant that proves no leak, in one sentence? | What are `strong_count` and `weak_count` of root, a mid node and a leaf in a 3-level tree? Show your test output. |
| M4 | What is the lifetime of the `&str` tokens versus the returned tree? Does the tree borrow the input? | Why does your `Document` not need a lifetime parameter? What did that cost in allocations? |
| M5 | Which direction do you match combinators and why? What is the AST type of `a > b c`? | Why does matching right-to-left need `parent()` but left-to-right would not? |
| M6 | What exactly makes `NodeId` valid? What does a free-list slot hold? | Which of the three Lab E fixes did `move_subtree` use, and why? |
| M7 | Predict the memory per node and who wins each row. | Where was your prediction wrong? |

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs
src/testutil.rs     pub struct DropLog { .. }  impl Drop      pub fn live() -> usize;
src/rc_dom.rs       pub struct NodeRef(Rc<RefCell<NodeData>>);
                    struct NodeData { kind: NodeKind, parent: Weak<RefCell<NodeData>>, children: Vec<NodeRef> }
                    impl NodeRef { pub fn tag(&self) -> Option<Ref<'_, str>>; pub fn parent(&self) -> Option<NodeRef>; .. }
                    pub struct Descendants { stack: Vec<NodeRef> }       // owns handles, holds no Ref
src/arena_dom.rs    pub struct Arena;  #[derive(Copy, Clone, PartialEq, Eq, Hash)] pub struct NodeId { idx: u32, generation: u32 }
                    pub fn descendants(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_;
src/parser.rs       pub fn parse(input: &str) -> Result<Document, ParseError>;     struct Lexer<'a> { src: &'a str, chars: Peekable<CharIndices<'a>>, .. }
src/selector.rs     pub enum Combinator { Descendant, Child }  pub struct Compound { .. }  pub struct Selector { .. }
src/error.rs        DomError, ParseError { line, col, kind }
src/main.rs         optional CLI for the example session (`domtree page.html '<selector>' [--count]`)
tests/shared_suite.rs
```

### Decisions you must make and justify

1. **Handle type v1:** bare `Rc<RefCell<Node>>` alias vs newtype with methods. What can a newtype *forbid* that an alias cannot (hint: constructing a strong parent link)?
2. **Where does the tree own text?** `NodeKind::Text(String)` per node vs interning into one `String` and storing ranges. Which complicates `Drop` and mutation?
3. **Children storage:** `Vec<Handle>` (O(n) remove) vs a linked sibling list (O(1) remove, more pointers, more `Weak`/`Option` plumbing). Choose, justify, measure in M7.
4. **Iterator design:** hold a `Vec<NodeRef>` stack of *owned strong handles* (cheap clones, no borrow held), or a stack of `(NodeRef, child_index)` pairs? What happens if the tree is mutated mid-iteration in each design?
5. **Arena freeing:** tombstones+free-list (stable indices) vs compaction (invalidates ids). What does the generation counter cost per `NodeId` and per lookup?
6. **Selector matching allocation:** can `query_all` run without per-node allocation? Where would a `Vec` be unavoidable?
7. **Cycle check:** walk up from the new parent via `parent()` links checking `Rc::ptr_eq`, or compute a descendant set of `child`? Which is cheaper and does it hold a borrow while walking?

### Compiler errors you WILL hit

| Error | Where | Why the compiler is right | Shape of the fix |
|---|---|---|---|
| **E0515** returns a value referencing data owned by the current function / temporary | `fn tag(&self) -> &str { &self.0.borrow().tag }` | The `Ref` is a temporary dropped at the end of the statement; the `&str` would outlive it. | Return the guard (`Ref::map`), an owned `String`, or use a closure. |
| **E0499** cannot borrow `arena` as mutable more than once | `move_subtree(&mut arena, a, b)` taking two `&mut Node` | Compiler cannot prove `a != b` for `Vec` indexing. | `split_at_mut` on the ordered pair, or temporarily `mem::take` one node, or sequence the borrows. |
| **E0502** mutable borrow while an iterator borrows the arena | `for c in arena.children(id) { arena.detach(c); }` | The iterator borrows `&arena` for the whole loop. | Collect the ids into a `Vec<NodeId>` first (and say why this is correct for `Copy` ids but not for `Ref`s). |
| **E0382** borrow of moved value | passing a `Rc` handle into `append_child` then reusing it | `NodeRef` is not `Copy`. | `NodeRef::clone(&h)` where you genuinely want two owners; or take `&NodeRef` in the API. |
| **E0597** `x` does not live long enough | `let t = { let h = NodeRef::new(..); h.tag() };` returning a `Ref` that borrows the block-local `h` | The `Ref<'_, _>` borrows the handle, which is dropped at the end of the block. | Keep the owning handle alive in the outer scope, or convert to owned data before the block ends. |
| **E0599** method `insert` exists for `HashSet<..>` but its trait bounds were not satisfied (`RefCell<NodeData>: Hash`) | using nodes as `HashSet` keys for de-duplication in `query_all` | `Rc<RefCell<..>>` has no identity-based `Hash`. | Key on `Rc::as_ptr(..) as usize` and explain why that is valid only while the node is alive. |
| **`BorrowError` / `BorrowMutError`** (runtime panics, no compile error) | `append_child` holds `parent.borrow_mut()` then calls a method that `borrow()`s `parent` (e.g. the cycle check): that panics with `BorrowError` (`RefCell already mutably borrowed`). The mirror image, holding a `borrow()` and then calling `borrow_mut()`, panics with `BorrowMutError` (`RefCell already borrowed`, as in Lab C). | Runtime refcount of borrows, the price of `RefCell`. | Shrink the guard's scope: compute, drop the guard, then mutate. Predict which of the two panics each of your buggy variants gives; a `#[should_panic(expected = "...")]` string must match the right message. |

<details><summary>Hint 1: nudge — setting a parent</summary>

Read `Rc::downgrade` and `Weak::new`. A fresh node has no parent yet: what is the value of `Weak<..>` in that state, and what does `upgrade()` give on it?
</details>

<details><summary>Hint 2: concept pointer — a walk that holds no borrow</summary>

Each `next()` should: pop a handle, *briefly* borrow it to copy out its children handles (`Rc::clone` each), release the borrow, push them in reverse so pre-order comes out, and return the popped handle. The only thing stored between calls is a `Vec` of owned handles.
</details>

<details><summary>Hint 3: concept pointer — what `remove` must update</summary>

Detaching `c` from `p` changes **two** nodes: `p.children` loses `c`, and `c.parent` is reset. Which of the two is a `Weak` and cannot "dangle"? Which operation is O(n) in the number of siblings, and is it comparing with `==` or `Rc::ptr_eq`?
</details>

<details><summary>Hint 4: shape — right-to-left selector matching</summary>

`matches(node, selector)`: the last compound must match `node` itself. For a child combinator, the previous compound must match `node.parent()`. For a descendant combinator, it must match *some* ancestor, so try each ancestor: that is a loop (or recursion) with backtracking. Write it recursively over `&[(Combinator, Compound)]` slices (the first entry has no combinator to its left: store each combinator with the compound on its *right* and ignore it for entry 0, or use `Option<Combinator>`).
</details>

<details><summary>Hint 5: shape — generation check</summary>

`Slot { generation: u32, state: Live(Node) | Free { next_free: Option<u32> } }`. Freeing bumps the generation. A lookup compares `id.generation == slot.generation` *and* that the slot is live. Write a test that frees a node, allocates a new one in the same slot, and then uses the old id.
</details>

## Acceptance criteria

* `cargo test` green; `cargo clippy --all-targets -- -D warnings`; `cargo fmt --check`.
* **Leak tests:** (a) strong-cycle control test leaks (asserts `live() > 0` after drop; clean up manually so the suite stays clean), (b) real tree frees all, (c) after `remove(subtree)` and dropping the handle, `live()` drops by exactly the subtree's size, (d) `Rc::strong_count` of every node in a freshly built tree == 1 (+ handles you hold), `weak_count` == number of children.
* **No borrow panics:** a randomised op test (5,000 sequences of 50 ops, hand-written LCG) never panics; one dedicated `#[should_panic]` test provokes `BorrowMutError` on purpose and a second test shows your API's safe path for the same scenario.
* Parser: 20+ cases including deep nesting (depth 10,000 must not overflow the stack: your *drop*, *to_html* and *descendants* must be iterative or you must document the limit and enforce it with an error). Check that this is not vacuous: with the default recursive drop, the v1 tree overflowed a debug-build test thread at depth 5,000 (a stack overflow *aborts* the whole test binary, it is not a catchable panic). Also note that the parser appending each new node through the cycle-checked `append_child` walks up `parent` links every time, so a depth-10,000 parse is O(n * depth); give the parser an internal attach that skips the check (a brand-new node cannot create a cycle) and say why that is sound.
* Selectors: all examples in R6, plus empty selector, trailing combinator, unknown character, and duplicate-match de-duplication.
* Shared suite passes on both implementations; arena stale-id tests pass.
* Miri on the arena version passes (`cargo +nightly miri test`). Miri is 100x+ slower: guard the 5,000x50 random test and the depth-10,000 test with `cfg!(miri)` and shrink them (e.g. 20 sequences, depth 200), or the run will not finish. With no `unsafe` in the crate Miri mostly confirms there is nothing to find; say so in `DESIGN.md`.
* M7: `COMPARISON.md` with numbers and a paragraph per row explaining the *cause*.

## Reflection

Answer in `DESIGN.md`, in your own words, with evidence from your own tests and measurements.

1. Explain in your own words why a parent->child strong edge plus a child->parent strong edge can never be freed by reference counting, and how `Weak` breaks it without making the parent optional to *use*.
2. Why does `upgrade()` return an `Option`? Write the sequence of events in your own tree that makes it `None`.
3. What would break if you changed `Weak<RefCell<Node>>` (parent) to `Rc<RefCell<Node>>`? Which test of yours fails first and what does it print?
4. Why is `Rc<RefCell<T>>` often described as "a runtime-checked `&mut`"? Which compile-time guarantee did you lose and which bug class can now appear in a `domtree` user's code?
5. In your first language, you probably wrote `node.parent = parent` and relied on a garbage collector. What does the GC do in that design that Rust's `Rc` cannot, and what did you write by hand (`Weak`, explicit detach) to make up for it?
6. A `NodeId` is `Copy`. Name two bugs it makes possible that `Rc` handles prevent, and the one mechanism (generations) you used to restore safety.
7. If the iterator stored a `Ref` instead of owned handles, which compiler error or run-time panic would you see first, and why is the owned-handle version immune?
8. Which implementation would you ship and why? Argue from your own measurements, not folklore.

## Stretch goals

1. **Mutation observers:** register `Box<dyn FnMut(&Mutation)>` callbacks; avoid re-entrancy panics when a callback mutates the tree (design around `RefCell` rules; see [Module 06](../modules/06-traits-generics/README.md) on trait objects).
2. **Live collections:** `children()` that reflects later mutations safely (lifetimes vs `Rc` tradeoffs).
3. **`Cow<'a, str>` parser:** make text/attribute values borrow from the input when no entity decoding is needed; contrast with the owned version in allocation counts (preview of [Module 13](../modules/13-performance-engineering/README.md)).
4. **`:nth-child(n)`, `+` and `~` combinators**, requiring sibling navigation; analyse complexity.
5. **`Arc` + `RwLock` arena** shared across threads; decide the lock granularity (preview of [Module 09](../modules/09-concurrency/README.md) and the `lockfree`/`chatd` projects).
6. **Streaming parser** (SAX-style events, `impl Iterator<Item = Result<Event<'a>, ParseError>>`) feeding the tree builder.

## Further reading

* The Rust Book: ch. 15.4–15.6 (`Rc`, `RefCell`, reference cycles and `Weak`), the chapter on trait objects (for stretch 1).
* std docs: `std::rc::{Rc, Weak}`, `std::cell::{RefCell, Ref}` (especially `Ref::map`), `Rc::ptr_eq`.
* Rust Reference: "Destructors" (drop order of fields and temporaries).
* Rustonomicon: "Leaking" (why `mem::forget` is safe).
* WHATWG DOM Standard, "Node tree" and "Selectors Level 3" (specs for the semantics you are imitating, read selectively).
