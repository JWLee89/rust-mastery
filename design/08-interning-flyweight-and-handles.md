# 08 — Interning, flyweights and handles

Programs that process lots of text or build graphs repeat the same data thousands of times and hold references between nodes that the borrow checker will not let you express with plain `&`. The Rust answers are *interning* (store each distinct value once, pass around a small `Copy` id), *handles* (indices or generational keys into an owning container instead of pointers), *arenas* and *pools* (own many objects together, release together or recycle), and `Cow` (copy only if you must). Read this after projects 11 (`ecs-lite`) and 13 (`lexkit`), and use it again in projects 16 (`textbuf`), 17 (`domtree`) and 23 (`slabby`).

## The problem

A lexer produces a stream of identifiers. Most are repeated (`i`, `count`, `self`...). Cloning each into a `String` allocates every time, uses memory proportional to the total token count, and makes equality an `O(len)` byte comparison.

```rust
fn main() {
    let src = "let x = x + y ; let y = x + x ;";
    // One heap allocation per identifier occurrence, compared byte by byte.
    let idents: Vec<String> = src.split_whitespace()
        .filter(|w| w.chars().all(char::is_alphanumeric))
        .map(String::from)
        .collect();
    let distinct: std::collections::HashSet<&String> = idents.iter().collect();
    println!("{} allocations for {} distinct names", idents.len(), distinct.len());
}
```

## The tempting-but-wrong version

Coming from Java/C#/C++, two instincts appear: "just keep a pointer/reference to the thing" and "use `Rc<RefCell<Node>>` everywhere". The pointer version into a growing container is rejected by the borrow checker, correctly, because the `Vec` may reallocate and move its elements:

```rust,compile_fail
// E0502
fn main() {
    let mut nodes: Vec<String> = vec!["root".to_string()];
    let first: &String = &nodes[0];   // a "pointer" to the root
    nodes.push("child".to_string());  // may reallocate: `first` would dangle
    println!("{first}");
}
```

The other tempting fix is `Rc<RefCell<Node>>` with parent and child pointers. It compiles, but you pay for reference counts and dynamic borrow checks on every access, you must remember `Weak` for parent links or leak cycles, and `borrow_mut` conflicts become *runtime* panics. (Project 17 makes you build this and then rebuild it with an arena so you can feel the difference.)

The third tempting version is the **bare index** with no protection against reuse. Indices into a `Vec` are fine while nothing is removed; once slots are recycled a stale index silently refers to a *different* object (the "ABA problem"):

```rust
fn main() {
    let mut slots: Vec<Option<&str>> = vec![Some("player"), Some("enemy")];
    let enemy = 1usize;         // a bare index "handle"
    slots[enemy] = None;        // enemy dies, slot is free
    slots[enemy] = Some("treasure chest"); // slot is recycled for something else
    println!("stale handle now sees: {:?}", slots[enemy]); // wrong object, no error!
}
```

## The idiomatic Rust version

### 1. A string interner: each distinct string once, `Copy` ids everywhere

```rust
use std::collections::HashMap;
use std::rc::Rc;

// The handle: 4 bytes, Copy, Eq, Hash. Equality is an integer compare.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Symbol(u32);

#[derive(Default)]
pub struct Interner {
    // Rc<str> lets both the map key and the reverse table share ONE heap allocation.
    map: HashMap<Rc<str>, Symbol>,
    names: Vec<Rc<str>>,
}

impl Interner {
    pub fn intern(&mut self, s: &str) -> Symbol {
        if let Some(&sym) = self.map.get(s) { return sym; }   // lookup by &str: no allocation
        let sym = Symbol(self.names.len() as u32);
        let rc: Rc<str> = Rc::from(s);                        // allocate only for NEW strings
        self.names.push(Rc::clone(&rc));
        self.map.insert(rc, sym);
        sym
    }
    pub fn resolve(&self, sym: Symbol) -> &str { &self.names[sym.0 as usize] }
    pub fn len(&self) -> usize { self.names.len() }
    pub fn is_empty(&self) -> bool { self.names.is_empty() }
}

fn main() {
    let mut it = Interner::default();
    let src = "let x = x + y ; let y = x + x ;";
    let toks: Vec<Symbol> = src.split_whitespace().map(|w| it.intern(w)).collect();
    println!("{} tokens, {} distinct strings stored", toks.len(), it.len());
    println!("x == x: {}, x == y: {}", toks[1] == toks[3], toks[1] == toks[5]);
    println!("resolve: {}", it.resolve(toks[5]));
    println!("sizes: Symbol {}, Option<Symbol> {}, String {}, Rc<str> {}",
        size_of::<Symbol>(), size_of::<Option<Symbol>>(), size_of::<String>(), size_of::<Rc<str>>());
}
```

Why: `HashMap<Rc<str>, _>::get(&str)` works because `Rc<str>: Borrow<str>`, so a hit costs no allocation. `Symbol` is `Copy`, so tokens, AST nodes and hash keys carry 4 bytes instead of 24 bytes plus a heap block, and comparing two names is one integer comparison (this is how compilers like rustc store identifiers). The trade-off: symbols are only meaningful with *their* interner, and interned strings live as long as the interner does.

### 2. Generational keys: handles that detect stale use

A **generational arena** (the `slabby` project's second allocator, and the core of ECS libraries like project 11) pairs the slot index with a generation counter that is bumped on every reuse. A stale key then fails the lookup instead of aliasing a new object.

```rust
use std::num::NonZeroU32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Key { index: u32, generation: NonZeroU32 }

enum Slot<T> { Occupied(T), Free { next_free: Option<u32> } }
struct Entry<T> { generation: NonZeroU32, slot: Slot<T> }

pub struct Arena<T> { entries: Vec<Entry<T>>, free_head: Option<u32>, len: usize }

impl<T> Default for Arena<T> {
    fn default() -> Self { Self::new() }
}

impl<T> Arena<T> {
    pub fn new() -> Self { Arena { entries: Vec::new(), free_head: None, len: 0 } }

    pub fn insert(&mut self, value: T) -> Key {
        self.len += 1;
        if let Some(i) = self.free_head {
            let e = &mut self.entries[i as usize];
            let Slot::Free { next_free } = e.slot else { unreachable!() };
            self.free_head = next_free;
            e.slot = Slot::Occupied(value);
            Key { index: i, generation: e.generation }
        } else {
            let one = NonZeroU32::new(1).unwrap();
            self.entries.push(Entry { generation: one, slot: Slot::Occupied(value) });
            Key { index: (self.entries.len() - 1) as u32, generation: one }
        }
    }

    pub fn get(&self, k: Key) -> Option<&T> {
        match self.entries.get(k.index as usize)? {
            Entry { generation, slot: Slot::Occupied(v) } if *generation == k.generation => Some(v),
            _ => None, // wrong generation or freed slot: stale key detected
        }
    }

    pub fn remove(&mut self, k: Key) -> Option<T> {
        let e = self.entries.get_mut(k.index as usize)?;
        if e.generation != k.generation || matches!(e.slot, Slot::Free { .. }) { return None; }
        // Bump the generation so every outstanding Key to this slot becomes stale.
        e.generation = NonZeroU32::new(e.generation.get().wrapping_add(1)).unwrap_or(NonZeroU32::MIN);
        let old = std::mem::replace(&mut e.slot, Slot::Free { next_free: self.free_head });
        self.free_head = Some(k.index);
        self.len -= 1;
        match old { Slot::Occupied(v) => Some(v), Slot::Free { .. } => unreachable!() }
    }
    pub fn len(&self) -> usize { self.len }
    pub fn is_empty(&self) -> bool { self.len == 0 }
}

fn main() {
    let mut a = Arena::new();
    let enemy = a.insert("enemy");
    let player = a.insert("player");
    println!("{:?}", a.remove(enemy));
    let chest = a.insert("treasure chest");     // reuses enemy's slot
    println!("stale key: {:?}", a.get(enemy));  // None, not "treasure chest"
    println!("new key:   {:?}", a.get(chest));
    println!("player:    {:?} (len {})", a.get(player), a.len());
    println!("same slot, different generation: {}", enemy.index == chest.index && enemy != chest);
    println!("sizes: Key {}, Option<Key> {}", size_of::<Key>(), size_of::<Option<Key>>());
}
```

`NonZeroU32` for the generation gives `Option<Key>` the same size as `Key` (the niche optimisation), so "maybe a handle" is free.

### 3. Index handles for graphs and trees (arena + `NodeId`)

Parent/child links stored as `Option<NodeId>` in one owning `Vec` avoid `Rc`, `Weak` and `RefCell` entirely. Mutation needs only `&mut Tree`, so the borrow checker is happy, and dropping the tree frees everything in one pass.

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NodeId(usize);

struct Node { name: &'static str, parent: Option<NodeId>, children: Vec<NodeId> }
#[derive(Default)]
pub struct Tree { nodes: Vec<Node> }

impl Tree {
    pub fn add(&mut self, name: &'static str, parent: Option<NodeId>) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node { name, parent, children: vec![] });
        if let Some(p) = parent { self.nodes[p.0].children.push(id); }
        id
    }
    pub fn path(&self, mut id: NodeId) -> String {
        let mut parts = vec![self.nodes[id.0].name];
        while let Some(p) = self.nodes[id.0].parent { parts.push(self.nodes[p.0].name); id = p; }
        parts.reverse();
        parts.join("/")
    }
}

fn main() {
    let mut t = Tree::default();
    let html = t.add("html", None);
    let body = t.add("body", Some(html));
    let div = t.add("div", Some(body));
    println!("{}  (children of body: {})", t.path(div), t.nodes[body.0].children.len());
}
```

### 4. Object pool: recycle expensive buffers with an RAII guard

When allocation is the bottleneck (parsers, network buffers), keep a free list and hand out a guard that returns the object on drop (see [06 — RAII guards](06-raii-guards-and-scope-cleanup.md)).

```rust
use std::cell::RefCell;
use std::ops::{Deref, DerefMut};

pub struct Pool { free: RefCell<Vec<Vec<u8>>> }
pub struct Pooled<'p> { buf: Option<Vec<u8>>, pool: &'p Pool }

impl Pool {
    pub fn new() -> Self { Pool { free: RefCell::new(Vec::new()) } }
    pub fn get(&self) -> Pooled<'_> {
        let buf = self.free.borrow_mut().pop().unwrap_or_default();
        Pooled { buf: Some(buf), pool: self }
    }
}
impl Deref for Pooled<'_> { type Target = Vec<u8>; fn deref(&self) -> &Vec<u8> { self.buf.as_ref().unwrap() } }
impl DerefMut for Pooled<'_> { fn deref_mut(&mut self) -> &mut Vec<u8> { self.buf.as_mut().unwrap() } }
impl Drop for Pooled<'_> {
    fn drop(&mut self) {
        let mut b = self.buf.take().unwrap();
        b.clear();                                  // keep the capacity, drop the contents
        self.pool.free.borrow_mut().push(b);
    }
}

fn main() {
    let pool = Pool::new();
    let ptr1;
    { let mut b = pool.get(); b.extend_from_slice(&[0u8; 4096]); ptr1 = b.as_ptr(); }
    let b2 = pool.get();
    println!("recycled same allocation: {}, len {}, capacity >= 4096: {}",
        b2.as_ptr() == ptr1, b2.len(), b2.capacity() >= 4096);
}
```

### 5. `Cow`: share when unchanged, copy only when you must

Many transformations leave most inputs untouched. Return `Cow<'a, str>` so the common case borrows and only the changed case allocates.

```rust
use std::borrow::Cow;

fn normalize(input: &str) -> Cow<'_, str> {
    if input.contains('\t') {
        Cow::Owned(input.replace('\t', "    "))   // allocate only when there is work to do
    } else {
        Cow::Borrowed(input)                      // zero-copy fast path
    }
}

fn main() {
    for s in ["no tabs here", "a\tb"] {
        let out = normalize(s);
        let kind = match &out { Cow::Borrowed(_) => "borrowed", Cow::Owned(_) => "owned" };
        println!("{:?} -> {:?} ({kind})", s, out);
    }
    let mut c = normalize("plain");
    c.to_mut().push('!');       // clone-on-write: first mutation promotes Borrowed -> Owned
    println!("{c} {}", matches!(c, Cow::Owned(_)));
}
```

## Why this works in Rust

- **The borrow checker forbids pointers into movable storage** (E0502 above), which pushes you toward handles. A handle is just data (`u32`, `Copy`); validity is checked at the lookup, not assumed.
- **Ownership gives arenas a single owner.** Everything is freed when the `Vec` is dropped, with no per-node refcounts. That is also why `&mut Tree` is enough for edits, with no interior mutability.
- **`Copy` newtypes are zero-cost.** `Symbol(u32)` and `NodeId(usize)` have the layout of their field. Distinct types for distinct id spaces stop you from using a `NodeId` as a `Symbol`.
- **Niches.** `NonZeroU32` and references have an invalid bit pattern that `Option` reuses: `Option<Key>` is the same size as `Key`, `Option<Symbol>` is not (plain `u32` has no niche; use `NonZeroU32` inside `Symbol` if you want that, as the output above shows).
- **`Rc<str>`/`Arc<str>` are shared, immutable, fat pointers** (16 bytes), cheaper than `Rc<String>` (an extra indirection) when the string never changes. `Arc` makes this thread-safe at the cost of atomic counts.
- **`Cow` is an enum**, so "borrowed or owned" is checked exhaustively and a borrow keeps its lifetime tracked, so you cannot outlive the source.
- **Pools fit RAII.** The guard's `Drop` returns the object, so "forgot to return it" cannot happen, and the lifetime `'p` stops the guard outliving the pool.

## Variants and trade-offs

| Need | Tool | Cost / caveat |
|---|---|---|
| Many equal strings, cheap equality | `Symbol(u32)` interner | Extra table; symbols only valid with their interner; never freed unless interner is |
| Share immutable data, read-only | `Rc<T>` / `Arc<T>` / `Rc<str>` | Refcount traffic; `Arc` atomics; cycles leak |
| Stable references between nodes, no removal | `Vec<T>` + `usize` index newtype | Simple and fast; stale indices possible after removals |
| Removal and reuse of slots | generational arena (`Key`) | One extra `u32` per slot, check per lookup; generation wraps after ~4 billion reuses of one slot |
| Many allocations freed all at once | bump arena (`&mut T` from one chunk, project 23) | No individual free; ideal for per-request/per-parse data |
| Expensive-to-create, reusable objects | object pool with guard | Must `clear()` state on return; pool must outlive guards |
| Maybe-modify strings/slices | `Cow<'a, T>` | Lifetime parameter spreads through types; to store long-term convert with `into_owned` |
| Cross-thread interner | `Mutex<Interner>` or sharded map; `Arc<str>` values | Lock contention; resolving should hand back `Arc<str>` since `&str` cannot outlive the guard |

When NOT to use these:

- Do not intern strings that are mostly unique (hashing every one costs more than the copy) or small enough that `String`/`SmolStr`-style inline storage wins.
- Do not use `Rc` for sharing just because the borrow checker complained: first ask whether an index into an owner solves it.
- Do not use a generational arena when nothing is ever removed; a plain `Vec` plus index newtype is simpler.
- Do not use `Cow` in public APIs when callers always have a `String` ready, since `String`/`&str` parameters (`impl AsRef<str>`) are clearer.
- Do not pool small cheap allocations; modern allocators are fast and pools add `clear()` bugs.

## Seen in the standard library

- `Rc<str>`, `Arc<str>`, `Arc<[T]>` via `From<&str>`; `Rc::ptr_eq`, `Rc::strong_count`.
- `Cow`: `String::from_utf8_lossy` returns `Cow<str>` (borrowed if the bytes were already valid); `Path::to_string_lossy` likewise; `Cow<str>` also implements `From<&str>`/`From<String>`, `Deref<Target = str>` and `into_owned`.
- `NonZeroU32` and the `Option<NonZero*>` niche; `Option<Box<T>>` and `Option<&T>` are pointer-sized.
- `Vec::swap_remove` is the idiomatic O(1) removal when order does not matter (but it invalidates the *last* element's index, a reason to prefer generational keys).
- `std::mem::take`/`replace` are how arenas move values out of `&mut` slots, as in the code above.

```rust
use std::borrow::Cow;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::Arc;

fn main() {
    let a: Rc<str> = Rc::from("shared");
    let b = Rc::clone(&a);
    println!("ptr_eq={} strong={}", Rc::ptr_eq(&a, &b), Rc::strong_count(&a));
    let t: Arc<str> = Arc::from("threadsafe");
    println!("{t} {}", size_of::<Arc<str>>());

    let ok = String::from_utf8_lossy(b"valid");
    let bad = String::from_utf8_lossy(&[b'a', 0xFF]);
    println!("{} {}", matches!(ok, Cow::Borrowed(_)), matches!(bad, Cow::Owned(_)));

    println!("{} {} {}", size_of::<Option<NonZeroU32>>(), size_of::<Option<Box<u8>>>(), size_of::<Option<u32>>());

    let mut v = vec!['a', 'b', 'c', 'd'];
    let removed = v.swap_remove(0);
    println!("{removed} {v:?}");  // 'd' moved to index 0: stale index hazard
}
```

## Apply it

1. **Project 13 (`lexkit`, [../projects/13-lexkit.md](../projects/13-lexkit.md)).** Keep the zero-copy `&'src str` tokens, then add an `Interner` for identifiers and measure allocations (a counting `GlobalAlloc` wrapper works). Self-check: when does the zero-copy token still win over the interned `Symbol`, and why do symbols make an environment `HashMap<Symbol, Value>` faster than `HashMap<String, Value>`?
2. **Project 17 (`domtree`, [../projects/17-domtree.md](../projects/17-domtree.md)).** Compare the `Rc`/`Weak` tree with the `NodeId` arena version: count lines, `RefCell` calls and possible runtime panics. Self-check: how would you implement `detach` so that stale `NodeId`s are detected? (Hint: generations.)
3. **Project 11 (`ecs-lite`, [../projects/11-ecs-lite.md](../projects/11-ecs-lite.md)) and project 23 (`slabby`, [../projects/23-slabby.md](../projects/23-slabby.md)).** Give entities generational `Key`s and write a test that reuses a freed slot and asserts the old key is rejected. Self-check: what exactly would break if you forgot to bump the generation on removal?
4. **Project 16 (`textbuf`, [../projects/16-textbuf.md](../projects/16-textbuf.md)).** Make `rope.slice(range)` return `Cow<str>` (borrowed when the range falls inside one leaf, owned when it spans leaves). Self-check: what lifetime ties the `Cow` to the rope, and what edits does that forbid while the slice is alive?

## Checklist

- Are repeated identical values stored once, and is equality on them an integer or pointer compare?
- Do your handles have their own newtype (`NodeId`, `Symbol`) rather than bare `usize`?
- If slots can be freed and reused, does the handle carry a generation (or are you sure nothing can hold a stale one)?
- Does a lookup with a stale handle return `None`/`Err` instead of panicking or aliasing?
- Is `Rc<RefCell<..>>` there because sharing is real, or because an arena would remove it?
- Do all `Weak`/parent links exist to break cycles, and is there a test that dropping the root frees everything?
- Does a `Cow`-returning function document when it allocates, and do callers avoid calling `into_owned` in a loop?
- Do pooled objects get fully reset before reuse (no data leaking between users)?
