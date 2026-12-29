# Module 08 — Smart Pointers, Interior Mutability & Data Structures

> **Prerequisites:** Modules 02 (ownership), 03 (enums, `Option`), 05 (iterators), 06 (traits,
> `dyn`), 07 (lifetimes). **Outcome:** you can pick the right owner type for any situation
> (`Box`, `Rc`, `Arc`, `Weak`), choose the right cell (`Cell`, `RefCell`, `OnceCell`, `OnceLock`,
> ...) knowing what each costs, and hand-write linked lists, trees, and graphs in safe Rust,
> including the drop logic that keeps them from overflowing the stack.
>
> **Files:** [exercises](exercises/src) (`cargo test -p m08-exercises exNN`),
> [solutions](solutions/src), [broken/](broken) (make-it-compile, fixes in
> [solutions/broken_fixed](solutions/broken_fixed)), [drills.md](drills.md), [project.md](project.md).

---

## 1. Why this matters

Up to now every value had one owner, and a borrow was a compile-time proof. Real systems don't
always look like that. A GUI widget has a parent and children. A cache is read through `&self` but
must update its statistics. A graph has cycles. A config is written once and read from everywhere.
A string is *usually* fine as-is and only *sometimes* needs escaping. This module covers the std
types that express those shapes: **smart pointers** (who owns this, and how many owners are
there?) and **interior mutability** (who may change this, and who checks?). You will also build
the classic data structures by hand, because nothing teaches ownership faster than a linked list
that won't compile. The goal is not to use `Rc<RefCell<T>>` everywhere. It is to know exactly
what each tool costs, so that when you design a system from requirements you choose the simplest
ownership shape that works. Most often that is plain ownership plus indices.

---

## 2. Mental model / intuition first

### 2.1 Two questions for every piece of data

```text
                      How many owners?
                 one                    many
            +---------------------+---------------------------+
  Who may   | T, Box<T>           | Rc<T> (1 thread)          |
  mutate?   | (&mut via ownership)| Arc<T> (threads)          |
            +---------------------+---------------------------+
  "anyone   | Cell<T>, RefCell<T> | Rc<RefCell<T>>            |
  with a &" | OnceCell<T>         | Arc<Mutex<T>>, Arc<RwLock>|
            +---------------------+---------------------------+
```

* **Smart pointers answer "how many owners".** `Box` means one owner, with the value on the heap.
  `Rc` and `Arc` mean shared owners, and the last one to leave frees the value. `Weak` is an
  observer: it knows where the value is, but it doesn't keep it alive.
* **Cells answer "who may mutate".** Normally only the holder of a `&mut` can. A cell lets
  holders of a `&` mutate too, and it supplies a *different* proof that this is safe: copying
  instead of borrowing (`Cell`), a runtime counter (`RefCell`), write-once (`OnceCell`), or a lock
  (`Mutex`, module 09).

### 2.2 `&T` means *shared*, not *immutable*

This is the most useful reframe in the module. `&T` is a **shared** reference and `&mut T` is a
**unique** reference. The rule "no mutation through `&`" holds for most types because mutating
shared data is usually a bug. Interior-mutable types opt out in a controlled way. `Cell<i32>::set`
takes `&self`, and that is not a loophole: `Cell` makes sure no reference *into* it ever exists,
so no reader can be surprised.

### 2.3 What these look like in memory (64-bit)

```text
Box<T>                         Rc<T>                              Weak<T>
stack       heap               stack      heap (RcInner<T>)       stack
+------+    +-------+          +------+   +--------------+        +------+
| ptr -+--->|   T   |          | ptr -+-->| strong: usize|<-------+- ptr |
+------+    +-------+          +------+   | weak:   usize|        +------+
8 bytes                        8 bytes    | value:  T    |
                                          +--------------+

Box<dyn Trait> / Box<[T]> / Box<str>      Rc<RefCell<T>>
+------+------+                           +------+   +---------------------+
| data | meta |  meta = vtable ptr        | ptr -+-->| strong | weak       |
+------+------+         or length         +------+   | borrow flag: isize  |
16 bytes (fat pointer)                    8 bytes    | value: T            |
                                                     +---------------------+
```

All of these sizes are checked in tests (ex01, ex02, ex09, ex17) and in §4.

---

## 3. Core concepts

### 3.1 `Box<T>`: one owner, on the heap

```rust
let b: Box<i32> = Box::new(41);
let n = *b + 1;           // deref to read
let s = Box::new(String::from("hi"));
let owned: String = *s;   // move OUT of a box: only Box allows this
```

`Box<T>` is the simplest smart pointer. It is a non-null pointer to a heap allocation that it
uniquely owns. Dropping the box drops the `T` and frees the memory. A box is not a reference
type and borrows nothing. It behaves like a `T` that lives somewhere else.

**What the compiler actually does.** `Box::new(x)` calls the global allocator with
`Layout::new::<T>()`, writes `x` into the new memory, and wraps the pointer. (A zero-sized `T`
doesn't allocate at all.) `Box` is a *lang item* with two special powers no user type has:
`*b` can **move out** of it (`let owned: String = *s;` consumes the box), and the borrow
checker tracks moves *through* it (you can move one field out of `*b` and then another).
Drop glue for `Box<T>` is "drop the `T` in place, then deallocate".

**When to use it:**

1. **Recursive types.** The compiler must know `size_of::<T>()`. A type that contains itself
   directly would be infinitely large:

   ```text
   error[E0072]: recursive type `List` has infinite size
     --> b01_recursive_type.rs:9:1
      |
    9 | pub enum List {
      | ^^^^^^^^^^^^^
   10 |     Cons(i32, List),
      |               ---- recursive without indirection
      |
   help: insert some indirection (e.g., a `Box`, `Rc`, or `&`) to break the cycle
   ```

   `Cons(i32, Box<List>)` is 16 bytes: a 4-byte `i32`, padding, and an 8-byte pointer, with
   `Nil` encoded in the pointer's forbidden null value (the *niche*). See [ex01](exercises/src/ex01_box_recursive.rs)
   and `broken/b01`.
2. **Trait objects.** `Box<dyn Shape>` owns a value of *some* type that implements `Shape`.
   The box is a **fat pointer**: data pointer plus vtable pointer. Moving a `Box<Circle>` into a
   place of type `Box<dyn Shape>` is an *unsized coercion* that attaches `Circle`'s vtable:

   ```text
   Box<dyn Shape>                 vtable for <Circle as Shape> (static memory)
   +--------+--------+            +--------------------------+
   | data  -+  vtbl -+----------->| drop_in_place::<Circle>  |
   +---+----+--------+            | size = 8, align = 8      |
       |                          | area:  Circle::area      |
       v  heap: Circle { r }      | name:  Circle::name      |
                                  +--------------------------+
   ```

   `shape.area()` loads the function pointer from the vtable and calls it (module 06).
3. **Large values you want to move cheaply**, or to keep an enum small: a rarely used big variant
   can be boxed so that every other variant doesn't pay for it (`clippy::large_enum_variant`).
4. **Frozen buffers.** `Box<[T]>` and `Box<str>` are a pointer and a length, with no capacity
   word. `vec.into_boxed_slice()` shrinks the allocation to fit. Use them for many
   immutable strings or arrays: 16 bytes each instead of 24 ([ex02](exercises/src/ex02_box_dyn.rs)).

`Box::leak(b)` gives you a `&'static mut T` by never freeing the allocation. That is fine for
one-time global setup, and a memory leak if you do it in a loop.

### 3.2 `Deref` and `Drop`: what makes a pointer "smart"

A smart pointer is a struct that implements **`Deref`** (so `*p` and method calls reach the
target) and usually **`Drop`** (so it cleans up). Deref coercion chains automatically:

```rust
use std::rc::Rc;
fn greet(name: &str) -> usize { name.len() }
let s: Rc<String> = Rc::new("ferris".to_string());
greet(&s);  // &Rc<String> -> &String -> &str : two Deref steps inserted by the compiler
```

Method calls auto-deref the same way. `s.trim()` desugars to `str::trim(&**s)`: the compiler
tries `Rc<String>` (no `trim`), then `String` (no inherent `trim`), then `str`, where it finds
it. The search stops at the *first* match, so `s.len()` resolves to `String::len(&*s)` one step
earlier. That's why you almost never write `*` by hand. Note
that `Rc` implements `Deref` but **not** `DerefMut`. That missing impl is the whole sharing
story (E0596 in §7).

### 3.3 `Rc<T>`: shared ownership, single thread

```rust
use std::rc::Rc;
let a = Rc::new(vec![1, 2, 3]);   // strong = 1
let b = Rc::clone(&a);            // strong = 2, same allocation, no Vec copy
assert!(Rc::ptr_eq(&a, &b));
drop(a);                          // strong = 1
assert_eq!(Rc::strong_count(&b), 1);
```

`Rc` ("reference counted") allocates one block, `RcInner<T> { strong, weak, value }`
(`library/alloc/src/rcs/rc.rs`; older std versions call it `RcBox`). Every `Rc` handle is a
thin pointer to that block.

* `Rc::clone` does `strong += 1` (a plain, non-atomic add, plus an overflow check that aborts).
  It never clones `T`. Write **`Rc::clone(&x)`** rather than `x.clone()`: same machine code, but
  the reader sees right away that this is a cheap refcount bump, not a deep copy. Clippy's
  `clone_on_ref_ptr` (restriction group) enforces it if you opt in.
* Dropping an `Rc` does `strong -= 1`. At **strong == 0** the `T` is dropped. The *memory* is
  freed only when the weak count also reaches zero. (All strong refs together hold one implicit
  weak ref, so the block stays alive while any `Weak` still exists.)
* `Rc` gives out only `&T`. To mutate, you need either uniqueness or a cell:
  * `Rc::get_mut(&mut rc) -> Option<&mut T>` succeeds when no other `Rc` or `Weak` exists.
  * `Rc::make_mut(&mut rc) -> &mut T` is **clone-on-write**: it mutates in place if this handle
    is unique, and otherwise clones `T` into a fresh allocation first. This makes persistent data
    structures cheap.
  * `Rc::try_unwrap(rc) -> Result<T, Rc<T>>` and `Rc::unwrap_or_clone(rc) -> T` take the value
    back out.
* `Rc<str>` and `Rc<[T]>` are fat pointers to an unsized value. `Rc::from("name")` is a great
  interned-string type: clones are O(1), and there is one allocation with no capacity word.

[ex03](exercises/src/ex03_rc_counter.rs) has you predict counts: a *move* of an `Rc` never
touches the count, and only `clone` and drop do.

### 3.4 `Weak<T>` and reference cycles

Refcounting can't free a cycle. If `a` holds an `Rc` to `b` and `b` holds an `Rc` to `a`, each
keeps the other's count at 1 or more forever. I ran this program and **no destructor printed
anything**:

```rust
use std::cell::RefCell;
use std::rc::Rc;
struct Node { name: &'static str, next: RefCell<Option<Rc<Node>>> }
impl Drop for Node { fn drop(&mut self) { println!("drop {}", self.name); } }

fn main() {
    let a = Rc::new(Node { name: "a", next: RefCell::new(None) });
    let b = Rc::new(Node { name: "b", next: RefCell::new(Some(Rc::clone(&a))) });
    *a.next.borrow_mut() = Some(Rc::clone(&b));   // a -> b -> a
    println!("a strong={} b strong={}", Rc::strong_count(&a), Rc::strong_count(&b)); // 2, 2
}   // locals drop: counts go 2 -> 1. Never 0. Leaked.
```

**Leaks are memory-safe in Rust.** `mem::forget` is a safe function, and `Rc` cycles are one way
to leak by accident. The compiler won't save you here. Design will.

`Weak<T>` is a non-owning handle. It increments the **weak** count only.

```rust
use std::rc::{Rc, Weak};
let strong = Rc::new(5);
let weak: Weak<i32> = Rc::downgrade(&strong);
assert_eq!(weak.upgrade().as_deref(), Some(&5)); // Option<Rc<i32>>
drop(strong);
assert!(weak.upgrade().is_none());               // value is gone; Weak knows
```

`Weak` does **not** implement `Deref`. It can't, because the value may already be dead
(`broken/b10`). You always go through `upgrade()`, which returns a temporary `Rc` that keeps the
value alive while you use it.

**The design rule: ownership points one way.** Parents own children (`Rc`), and children point back
with `Weak`. Lists own forward (`next: Rc`) and point backward weakly (`prev: Weak`). Observers
are owned by whoever created them, and the event bus holds them weakly. Draw the strong edges.
If they form a cycle, one of them must become `Weak`.

```text
            root                strong edges: parent --Rc--> child
          /  ^   \              weak edges:   child --Weak--> parent
   Rc    v   |Weak v  Rc        strong graph is a tree => everything is freed
        a ---+     b                                      when root is dropped
```

`Rc::new_cyclic(|weak_self| ...)` builds a value that holds a `Weak` to itself (useful for
"objects that hand out handles to themselves").

### 3.5 `Arc<T>`: the thread-safe `Rc`

`Arc` ("atomically reference counted") has the same API, but the counts are atomics
(`ArcInner { strong: Atomic<usize>, weak: Atomic<usize>, data }` in `library/alloc/src/rcs/arc.rs`).
`clone` is `fetch_add(1, Relaxed)`, and drop is `fetch_sub(1, Release)` plus an `Acquire` fence
before freeing. On aarch64 that's an `ldadd`, and on x86-64 a `lock xadd`.

* **Cost:** an uncontended atomic increment costs a few nanoseconds instead of about one. When many
  cores clone and drop the *same* `Arc` at once, the cache line bounces between cores and each
  operation can cost tens of nanoseconds or more. Measure (module 13), and prefer passing `&T` or
  `&Arc<T>` over cloning in hot loops.
* **Thread safety:** `Rc` is `!Send + !Sync`. A non-atomic count shared across threads could lose
  an update and free memory too early, so the compiler rejects it (`broken/b03`, E0277).
  `Arc<T>` is `Send + Sync` only when `T: Send + Sync`. `Arc<RefCell<T>>` is therefore still not
  shareable (`clippy::arc_with_non_send_sync`). Across threads you use `Arc<Mutex<T>>`, which is
  module 09.
* **Rule:** default to `Rc` in single-threaded code. Don't reach for `Arc` "just in case". The
  compiler will tell you when you need it.

### 3.6 Interior mutability: the family

| Type | Proof of safety | Hands out `&T` to inside? | Overhead | `Sync`? |
|---|---|---|---|---|
| `Cell<T>` | never lends a reference; copies/moves in and out | no | none (same size as `T`) | no |
| `RefCell<T>` | runtime borrow counter, panics on conflict | yes, via `Ref`/`RefMut` guards | one `isize` + a check per borrow | no |
| `OnceCell<T>` | written at most once, then read-only forever | yes, plain `&T` | an "initialized?" check | no |
| `LazyCell<T, F>` | `OnceCell` + the init closure | yes (via `Deref`) | same | no |
| `OnceLock<T>` / `LazyLock<T, F>` | as above, init synchronized across threads | yes | atomic check after init | yes |
| `Mutex<T>` / `RwLock<T>` | OS-assisted lock (module 09) | via guards | lock/unlock | yes |
| `AtomicU64` etc. | hardware atomics (module 09) | no | atomic instructions | yes |

**Pick the cheapest proof that works:** `Cell` for `Copy` counters and flags, `OnceCell` for
compute-once, `RefCell` only when you really need to borrow the inside mutably, and the `Sync`
column only when threads are involved.

### 3.7 `UnsafeCell<T>`: the one primitive underneath

The compiler assumes that data behind a `&T` does not change, and it optimizes on that basis
(loads can be cached or reordered, and LLVM gets `noalias`/`readonly` hints). **`UnsafeCell<T>`
is the only legal way to opt out.** It tells the compiler "data inside me may change even while
`&` references to me exist". Every type in the table above contains an `UnsafeCell`.
Writing through a `&T` to memory that is *not* inside an `UnsafeCell` is undefined behavior,
even with `unsafe`, and casting `&T` to `*mut T` doesn't change that.

```rust
use std::cell::UnsafeCell;
pub struct MyCell<T> { value: UnsafeCell<T> }   // !Sync automatically (UnsafeCell is !Sync)
impl<T: Copy> MyCell<T> {
    pub fn get(&self) -> T { unsafe { *self.value.get() } }      // copy out
    pub fn set(&self, v: T) { unsafe { *self.value.get() = v } } // overwrite
}
```

The `unsafe` is sound because no reference into the cell ever escapes, and `!Sync` rules out
concurrent access. You'll build `MyCell` and a full `MyRefCell` with guards in
[ex17](exercises/src/ex17_build_refcell.rs). It's a preview of module 11, so run it under Miri.

### 3.8 `Cell<T>`: copy in, copy out

```rust
use std::cell::Cell;
struct Lookup { hits: Cell<u32> }
impl Lookup {
    fn get(&self) -> Option<i32> {
        self.hits.set(self.hits.get() + 1);  // mutate through &self
        None
    }
}
```

* `get` requires `T: Copy`, because it returns a copy (`broken/b04` shows the E0599 for
  `Cell<String>`). For any `T`: use `set`, `replace(new) -> old`, `take()` (needs `T: Default`),
  `swap(&other)`, and `into_inner`.
* `get_mut(&mut self) -> &mut T` is free. With unique access, no cell tricks are needed.
* `Cell::from_mut(&mut [T]).as_slice_of_cells()` turns a uniquely borrowed slice into
  `&[Cell<T>]`, so you can read and write overlapping indices with no index gymnastics
  ([ex04](exercises/src/ex04_cell.rs)).
* `Cell<T>` has the same size as `T`, and `get`/`set` compile to plain loads and stores. It is
  genuinely zero-cost. The cost shows up elsewhere: `Cell<T>` is `!Sync`, so it ties the
  containing type to one thread.

### 3.9 `RefCell<T>`: the borrow checker, at run time

```rust
use std::cell::RefCell;
let c = RefCell::new(vec![1, 2]);
{
    let r1 = c.borrow();          // Ref<Vec<i32>>, counter = 1
    let r2 = c.borrow();          // counter = 2: many readers OK
    assert!(c.try_borrow_mut().is_err()); // writer refused while readers exist
}                                 // guards dropped -> counter = 0
c.borrow_mut().push(3);           // RefMut, counter = -1 during this statement
```

`RefCell<T>` stores `borrow: Cell<isize>` next to the value (`library/core/src/cell.rs`). It is
`0` when free, `n > 0` with *n* readers, and negative when mutably borrowed. `borrow()` returns
a **`Ref<'_, T>` guard** that increments the counter, `Deref`s to `&T`, and decrements on drop.
`borrow_mut()` returns a **`RefMut`** that marks the cell exclusively borrowed. Breaking the
rules panics. On Rust 1.100 the messages are:

```text
thread 'main' panicked at src/main.rs:5:73:
RefCell already borrowed            <- borrow_mut() while any guard exists
RefCell already mutably borrowed    <- borrow() while a RefMut exists
```

`try_borrow()`/`try_borrow_mut()` return `Result<_, BorrowError>`/`Result<_, BorrowMutError>`
instead, for code that can recover (ex05 `try_rename`).

**Guard scope is everything.** RefCell bugs are almost always about a guard living longer than
you think:

```rust
use std::cell::RefCell;
let v = RefCell::new(vec![1]);
// A temporary guard in a `match` scrutinee lives until the END of the match:
match v.borrow().first() {
    Some(_) => assert!(v.try_borrow_mut().is_err()), // still borrowed here!
    None => {}
}
// Bind first, then match: the guard dies at the `;`.
let first = v.borrow().first().copied();
if first.is_some() { v.borrow_mut().push(2); }       // fine
```

Edition 2024 helps in two places. Temporaries in an `if let` scrutinee are dropped *before* the
`else` block, and temporaries in a block's tail expression are dropped *before* the block's
locals. So `fn len(&self) -> usize { self.items.borrow().len() }` and the
`let x = RefCell::new(..); x.borrow().len()` tail pattern now compile cleanly.

**The re-entrancy trap.** Never call unknown code (callbacks, trait methods, recursion) while
holding a guard. The memoized `fib` in [ex05](exercises/src/ex05_refcell_memo.rs) panics if
it holds `borrow_mut()` across the recursive call. The event bus in
[ex12](exercises/src/ex12_observer_weak.rs) panics if an observer subscribes during `publish`.
The fix is always the same: **look up, release, compute or call, then re-borrow to store.**

**Projecting guards.** You can't return `&T` out of a guard (E0515, `broken/b07`): when the guard
dies, the `RefCell` forgets the reader exists. Return the guard instead, mapped to the part you
want: `Ref::map(self.label.borrow(), String::as_str) -> Ref<'_, str>`. `Ref::filter_map` returns
a `Result` and suits `Option`-shaped lookups. `RefMut::map` is the mutable version.

### 3.10 `OnceCell`, `LazyCell`, `OnceLock`, `LazyLock`

Write-once cells need no guards. After initialization the value never changes, so plain `&T`
is safe for as long as the cell lives.

```rust
use std::collections::HashSet;
use std::sync::{LazyLock, OnceLock};

#[derive(Debug, Default)]
pub struct Config { pub verbose: bool }
static CONFIG: OnceLock<Config> = OnceLock::new();          // set at startup

pub fn config() -> &'static Config { CONFIG.get_or_init(Config::default) }

static KEYWORDS: LazyLock<HashSet<&'static str>> =           // built on first use
    LazyLock::new(|| ["fn", "let", "impl"].into_iter().collect());
```

* `OnceCell`/`LazyCell` (in `std::cell`) are single-threaded. Use them for lazily computed
  *fields* (`words: OnceCell<usize>` in ex07's `Document`).
* `OnceLock`/`LazyLock` (in `std::sync`) are `Sync`. If several threads race to initialize, one
  runs the initializer and the rest block until it finishes. Use them for **globals**. A `static`
  must be `Sync`, so `static X: RefCell<..>` is E0277 (`broken/b05`) and `static X: OnceLock<..>`
  works. Together they replace the `lazy_static` and `once_cell` crates and nearly every
  `static mut`.
* `OnceLock::set(v)` returns `Err(v)` if the cell was already initialized. `get()` returns
  `Option<&T>`. With `&mut self`, `take()` resets the cell, which is a nice way to invalidate a
  cache.

### 3.11 `Cow<'a, B>`: clone on write

`Cow` ("clone on write") is an enum: `Borrowed(&'a B)` or `Owned(<B as ToOwned>::Owned)`. So
`Cow<'a, str>` holds either `&'a str` or `String`, and `Cow<'a, [T]>` holds either `&'a [T]` or
`Vec<T>`. It derefs to `&B` either way. Use it for functions that *usually* return their input
unchanged:

```rust
use std::borrow::Cow;
pub fn escape_html(s: &str) -> Cow<'_, str> {
    let Some(i) = s.find(['&', '<', '>']) else {
        return Cow::Borrowed(s);               // common case: zero allocations
    };
    let mut out = String::with_capacity(s.len() + 16);
    out.push_str(&s[..i]);                     // copy the clean prefix once
    for c in s[i..].chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    Cow::Owned(out)
}
```

* `to_mut()` switches `Borrowed` to `Owned` by cloning, at most once, and returns
  `&mut Owned` (ex06 `clamp_all`).
* `into_owned()` gives you the owned value. It is free if the `Cow` was already `Owned`.
* As a **parameter**, `impl Into<Cow<'a, str>>` accepts both `&'a str` and `String`, so a struct
  can store either without forcing a clone (`Name<'a>` in ex06).
* `Cow<str>` is 24 bytes, the same as `String`, because the enum tag hides in a niche of
  `String`'s capacity field.

### 3.12 `Rc<RefCell<T>>`: when, and what it costs

`Rc<RefCell<T>>` = shared ownership + runtime-checked mutation. It's the closest safe Rust gets to
"a garbage-collected mutable object", and it's what people coming from Java/Python reach for
first. Treat it as a **code smell to justify**, not a default:

* **Costs:** a heap allocation per node, refcount traffic on every clone and drop, a runtime
  borrow check on every access, guards that can't escape scopes (no plain `&T` iterators!),
  panics instead of compile errors, `!Send`, and leaks if you get a strong cycle.
* **It's right when** ownership really is shared and dynamic: UI trees, the observer pattern,
  interpreter environments, and graph prototypes.
* **Usually better:** (1) restructure so one owner holds the data and others hold `&` or an
  index, (2) an **arena** (`Vec<Node>` + `NodeId`) for trees and graphs (§3.16), (3) message
  passing, (4) pass `&mut` down the call stack ("context" parameters) instead of storing it.

[ex14](exercises/src/ex14_doubly_linked.rs) makes you feel every one of these costs: a doubly
linked deque in safe Rust, where `peek` must return `Ref<T>` and iteration has to be closure-based.

### 3.13 Drop order, `mem::drop`, drop check, `ManuallyDrop`

The drop rules are deterministic, and you should be able to recite them:

1. **Locals** drop in **reverse** declaration order at the end of their scope.
2. **Struct fields, tuple elements, array/`Vec` elements** drop in **forward** order, after the
   containing value's own `Drop::drop` (if any) has run.
3. A **moved-out** variable is not dropped at its old scope. The new owner drops it.
4. **Reassignment** `x = new;` drops the old value of `x` right there.
5. **Temporaries** drop at the end of the enclosing statement (with the edition 2024 adjustments
   in §3.9).
6. `let _ = expr;` with a *value* expression drops the value immediately, because `_` binds
   nothing. `let _guard = expr;` keeps it until scope end. (`let _ = some_var;` with a *place*
   expression does nothing at all: it doesn't move `some_var`.)

[ex08](exercises/src/ex08_drop_order.rs) has you predict three logs and then build a `Defer`
scope guard: the RAII trick behind lock guards and transaction rollback.

**`mem::drop`** is literally `pub fn drop<T>(_x: T) {}`. Moving the value in ends its life. You
can't call `Drop::drop` yourself (E0040, `broken/b11`), because the destructor would then run
again at scope end. And you can't move a field out of a type that implements `Drop` (E0509,
`broken/b08`), because `drop(&mut self)` expects every field to still be there. Use
`mem::take`/`Option::take` instead.

**Drop check (intro).** If a type has a `Drop` impl, the compiler assumes `drop` might use
everything the type borrows, so those borrows must strictly outlive the value:

```text
error[E0597]: `days` does not live long enough
6 |     inspector = Inspector(&days);
  |                           ^^^^^ borrowed value does not live long enough
7 | }
  | - `days` dropped here while still borrowed
  |   borrow might be used here, when `inspector` is dropped and runs the `Drop` code for type `Inspector`
```

Without the `Drop` impl, the same code compiles. Std collections use the unstable `#[may_dangle]`
to promise they only *drop* their `T` and never read it. The Rustonomicon chapter "Drop Check"
and module 11 cover the details.

**`ManuallyDrop<T>` (teaser)** wraps a value and suppresses its destructor. `ManuallyDrop::drop`
is `unsafe`, because you promise to call it at most once and never use the value afterwards. It
is the building block for unions, `Vec`'s internals, and controlling field drop order (module 11).
`mem::forget(x)` is the safe "never drop this" function.

### 3.14 The singly linked list (Too Many Lists, chapter 2)

```rust
pub struct Stack<T> { head: Link<T>, len: usize }
type Link<T> = Option<Box<Node<T>>>;      // 8 bytes: None == null
struct Node<T> { elem: T, next: Link<T> }
```

The core operations come down to one idiom, **`Option::take`**:

```rust
impl<T> Stack<T> {
    pub fn push(&mut self, elem: T) {
        let node = Box::new(Node { elem, next: self.head.take() }); // move old head out, leave None
        self.head = Some(node);
        self.len += 1;
    }
    pub fn pop(&mut self) -> Option<T> {
        self.head.take().map(|node| {          // node: Box<Node<T>>, owned
            self.head = node.next;             // move fields out of the box
            self.len -= 1;
            node.elem
        })
    }
    pub fn peek(&self) -> Option<&T> { self.head.as_ref().map(|n| &n.elem) }
}
```

Writing `next: self.head` instead is **E0507** ("cannot move out of `self.head` which is behind a
mutable reference", `broken/b09`). Through `&mut self` you may *change* `self.head`, but you can't
leave it empty, not even briefly. `take()` = `mem::replace(&mut self.head, None)`.

Iterators come in three flavors, and the difference between the last two is the lesson:

```rust
pub struct Iter<'a, T> { next: Option<&'a Node<T>> }       // from head.as_deref()
impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> {
        self.next.map(|node| {                 // Option<&Node> is Copy: map works on a copy
            self.next = node.next.as_deref();
            &node.elem
        })
    }
}
pub struct IterMut<'a, T> { next: Option<&'a mut Node<T>> } // from head.as_deref_mut()
impl<'a, T> Iterator for IterMut<'a, T> {
    type Item = &'a mut T;
    fn next(&mut self) -> Option<&'a mut T> {
        self.next.take().map(|node| {          // &mut is NOT Copy: take it, or two &mut alias
            self.next = node.next.as_deref_mut();
            &mut node.elem
        })
    }
}
```

`IntoIter<T>(Stack<T>)` just calls `pop`. Add `impl IntoIterator for &'a Stack<T>` so
`for x in &stack` works.

**The recursive-drop problem.** The compiler-generated drop for `Box<Node>` drops `node.next`,
which drops the next box, which drops *its* `next`, and so on: one stack frame per node. A list of
a million elements overflows the 8 MiB main-thread stack (test threads get 2 MiB by default).
The fix is an iterative `Drop` that unlinks before freeing:

```rust
impl<T> Drop for Stack<T> {
    fn drop(&mut self) {
        let mut cur = self.head.take();
        while let Some(mut node) = cur {
            cur = node.next.take();    // detach the tail first...
        }                              // ...so dropping `node` here recurses into nothing
    }
}
```

The same issue hits every pointer chain: `Rc` lists (stop at the first node someone else shares,
using `Rc::try_unwrap`, [ex10](exercises/src/ex10_persistent_list.rs)), degenerate trees (use an
explicit stack, ex11), and `Rc<RefCell>` deques (ex14).

### 3.15 Trees: `Box` children, `Weak` parents

**BST with `Box`** ([ex11](exercises/src/ex11_bst.rs)). The idiomatic walk-and-mutate is a
*cursor over links*: a `&mut Option<Box<Node>>` that points at the slot where a child lives or
should live.

```rust
impl<T: Ord> BstSet<T> {
    pub fn insert(&mut self, value: T) -> bool {
        let mut cur = &mut self.root;
        while let Some(node) = cur {
            cur = match value.cmp(&node.value) {
                Ordering::Less => &mut node.left,
                Ordering::Greater => &mut node.right,
                Ordering::Equal => return false,
            };
        }
        *cur = Some(Box::new(Node { value, left: None, right: None }));
        true
    }
}
```

No parent pointers and no recursion. `remove` uses the same cursor and then splices children
back in. (You'll meet NLL "problem case #3" from module 07 there, and the solution shows the
standard workaround.)

**Tree with parent pointers** ([ex13](exercises/src/ex13_tree_parent.rs)): `children:
RefCell<Vec<Rc<TreeNode>>>`, `parent: RefCell<Weak<TreeNode>>`. The `RefCell`s are there because
links change after the node is shared. Dropping the root frees everything, since strong edges
only point downward.

### 3.16 Graphs: arena + indices (the preferred idiom)

Store all nodes in one `Vec`, and replace pointers with indices:

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NodeId(u32);
struct Node<T> { value: T, parent: Option<NodeId>, children: Vec<NodeId> }
pub struct Arena<T> { nodes: Vec<Node<T>> }
impl<T> Arena<T> {
    pub fn add(&mut self, value: T, parent: Option<NodeId>) -> NodeId {
        let id = NodeId(self.nodes.len() as u32);
        self.nodes.push(Node { value, parent, children: Vec::new() });
        if let Some(p) = parent { self.nodes[p.0 as usize].children.push(id); }
        id
    }
}
```

What you gain:

* No refcounts, no `RefCell`, and no guards. `&mut self` is the single, compile-time-checked
  permission to change anything.
* Cycles are just data. There's no ownership problem, though you still have to *detect* them
  algorithmically.
* One allocation, contiguous memory, and cache-friendly traversal. A `u32` id is half the size of
  a pointer.
* The whole structure is trivially `Clone`, `Send`, and serializable.

What you pay: a stale `NodeId` (one that refers to a removed node) is a *logic* error the
compiler can't catch. The mitigations are **tombstones** (`Vec<Option<Node>>`, ex16) and
**generational indices** (an id carries a generation counter that is checked on every access, as
the `slotmap` and `generational-arena` crates do). `petgraph` is the production graph crate, and
it uses the same idea. [ex15](exercises/src/ex15_arena_tree.rs) redoes ex13 as an arena and adds
LCA and re-parenting. [ex16](exercises/src/ex16_arena_graph.rs) is a dependency graph with
Kahn's topological sort, BFS, and removal.

---

## 4. Under the hood

Sizes measured on aarch64-apple-darwin with Rust 1.100 (same on x86-64):

| Type | Size | Why |
|---|---|---|
| `Box<u64>`, `Rc<u64>`, `Arc<u64>`, `Weak<u64>` | 8 | thin pointer |
| `Option<Box<T>>`, `Option<Rc<T>>` | 8 | null-pointer niche |
| `Box<[u8]>`, `Box<str>`, `Rc<str>`, `Box<dyn Fn()>` | 16 | fat: ptr + len / vtable |
| `Vec<T>`, `String`, `Cow<'_, str>` | 24 | ptr + cap + len; `Cow` hides its tag in a niche |
| `Cell<u64>`, `UnsafeCell<u64>` | 8 | zero overhead |
| `RefCell<u64>`, `RefCell<u8>` | 16 | `isize` borrow flag + value (+ padding) |
| `Ref<'_, u64>`, `RefMut<'_, u64>` | 16 | pointer to value + pointer to the flag |
| `OnceCell<u64>`, `OnceLock<u64>`, `LazyLock<u64>` | 16 | state + value |
| `Mutex<u64>` | 24 | lock state + poison flag + value (padded) |
| heap block of `Rc<T>` | 16 + `size_of::<T>()` | strong + weak counts |

**Std source to read** (in your toolchain at `$(rustc --print sysroot)/lib/rustlib/src/rust/library`):

* `alloc/src/boxed.rs`: `Box`, `into_boxed_slice` lives in `alloc/src/vec/mod.rs`.
* `alloc/src/rcs/rc.rs`: `RcInner`, `inc_strong` (note the abort on overflow), `Drop for Rc`
  (drop the value at strong 0, free at weak 0), `make_mut`, `new_cyclic`.
* `alloc/src/rcs/arc.rs`: the comments on the memory orderings in `Drop for Arc` are a
  classic. Read them again after module 09.
* `core/src/cell.rs`: `BorrowRef::new` (the `isize` counter logic), `Cell::swap`, `RefCell`'s
  `#[track_caller]` panics, and `UnsafeCell` marked `#[lang = "unsafe_cell"]`.
* `std/src/sync/once_lock.rs` and `lazy_lock.rs`: a `Once` plus `UnsafeCell<MaybeUninit<T>>`.
* `alloc/src/borrow.rs`: `Cow`, `ToOwned`.

**Codegen notes.** `Rc::clone` compiles to a load, an increment, an overflow check, and a store.
`RefCell::borrow` is a load, compare, branch, and store, and the guard's drop is a decrement. The
optimizer often removes the check when it can see the whole guard scope. `Box<dyn Trait>` method
calls are indirect calls that the optimizer usually can't inline. `Cell::get/set` are plain
memory operations. You can see all of this with `cargo asm` or on godbolt (module 13).

---

## 5. Idiomatic Rust

| Do | Don't | Lint |
|---|---|---|
| `Vec<T>` | `Box<Vec<T>>` (double indirection) | `clippy::box_collection` |
| `Vec<T>` for sized `T` | `Vec<Box<T>>` unless you need stable addresses or `dyn` | `clippy::vec_box` |
| `Rc<T>` | `Rc<Box<T>>`, `Box<Box<T>>` | `clippy::redundant_allocation` |
| `&T` parameters | `&Box<T>` parameters | `clippy::borrowed_box` |
| `Rc::clone(&x)` | `x.clone()` on an `Rc` (ambiguous to readers) | `clippy::clone_on_ref_ptr` (restriction) |
| `Rc<str>`, `Rc<[T]>` for shared immutable data | `Rc<String>` (two indirections) | `clippy::rc_buffer` (restriction) |
| `(0..n).map(\|_\| Rc::new(..))` for n distinct items | `vec![Rc::new(x); n]` (n handles to ONE value) | `clippy::rc_clone_in_vec_init` |
| `Arc<Mutex<T>>` across threads | `Arc<RefCell<T>>` (not `Send`/`Sync`) | `clippy::arc_with_non_send_sync` |
| `VecDeque` / `Vec` | `std::collections::LinkedList` (rarely faster) | `clippy::linkedlist` (pedantic) |
| `Rc<RefCell<T>>` single-threaded | `Rc<Mutex<T>>` | `clippy::rc_mutex` (restriction) |
| drop guards before `.await` | hold `Ref`/`RefMut` across `.await` (module 10) | `clippy::await_holding_refcell_ref` |
| keys without interior mutability | `Cell`/`RefCell` inside `HashMap` keys | `clippy::mutable_key_type` |

More guidance:

* **Return the simplest ownership.** Return `T`, not `Box<T>`, unless you need dynamic dispatch
  or recursion (`clippy::unnecessary_box_returns`, pedantic). Let callers box if they want to.
* **Accept `&T`, store owned.** A struct holding `Rc<T>` forces every caller into `Rc`. Hold a `T`
  and let the application decide how to share it.
* **Expose `&self` APIs honestly.** If a method is *logically* read-only but updates a cache or
  statistics, `&self` + `Cell`/`RefCell`/`OnceCell` is idiomatic (this is what `mutable` is in
  C++). If it changes observable state, take `&mut self`.
* **Never let a `RefCell` borrow cross a call into code you don't control.** Snapshot, release,
  call.
* **`OnceLock`/`LazyLock` over `static mut`.** `static mut` references are denied by default in
  edition 2024 (`static_mut_refs`).
* **Implement iterative `Drop` for every pointer-chain type you write.** Test it with a million
  elements.
* **Prefer `Cow` returns for "usually unchanged" transforms,** and document that the result may
  borrow.

---

## 6. Performance notes

* **Allocation is the big cost, not the pointer.** Each `Box::new`/`Rc::new` is a call into the
  allocator, typically 20 to 50 ns and occasionally much more, plus a cache miss later when you
  chase the pointer. A linked list does that per element. A `Vec` does it about log₂ n times in
  total and iterates contiguously. That is why `Vec`/`VecDeque` beat linked lists for almost every
  workload, often by 10× or more on traversal.
* **Arena > `Rc<RefCell>` graph**: one allocation, no refcount writes, no borrow-flag checks,
  better locality, and 4-byte ids.
* **`Rc` clone/drop** is about 1 ns (non-atomic). **`Arc` clone/drop** costs a few ns
  uncontended and far more under contention. Clone outside the hot loop and pass `&T` inside it.
* **`RefCell` checks** are cheap (a branch) but not free, and they block some optimizations.
  `Cell` and `get_mut()` are free.
* **`Box<dyn Trait>`** costs an allocation plus an indirect call that can't be inlined. In
  hot code prefer generics or an `enum` of variants (module 06). `Box<[T]>`/`Box<str>` save 8
  bytes per value and make the "never grows" intent explicit.
* **`Cow`** turns "allocate always" into "allocate only on change". Do the scan-first check
  (`find`, `any`) before allocating, and size the buffer once with `with_capacity`.
* **`LazyLock`** costs an atomic load ("initialized?") on each access after init. In very hot
  loops, read it once into a local `&T`.
* **Measure:** `cargo bench` or `std::time::Instant` for a quick look, and a counting allocator
  (wrap `GlobalAlloc`, module 11/13) to *count* allocations in tests. That's the way to prove
  your `Cow` function really allocates zero times on clean input.

---

## 7. Common compiler errors

All captured from rustc 1.100. Try each in `broken/`.

| Code | Typical message | Cause | Fix |
|---|---|---|---|
| E0072 | recursive type `List` has infinite size | type contains itself directly | `Box<List>` (b01) |
| E0596 | cannot borrow data in an `Rc` as mutable | `Rc` has no `DerefMut` | `Rc<RefCell<T>>`, `Rc::make_mut`, or a single owner (b02) |
| E0277 | `Rc<Vec<usize>>` cannot be sent between threads safely | `Rc: !Send` | `Arc`, or `thread::scope` + borrow (b03) |
| E0599 | the method `get` exists for struct `Cell<String>`, but its trait bounds were not satisfied | `Cell::get` needs `T: Copy` | `take`/`replace`, or `RefCell` (b04) |
| E0277 | `RefCell<Option<String>>` cannot be shared between threads safely | `static` needs `Sync` | `OnceLock`, `Mutex`, `thread_local!` (b05) |
| E0507 | cannot move out of an `Rc` | other owners may exist | `Rc::unwrap_or_clone`, `try_unwrap`, clone (b06) |
| E0515 | cannot return value referencing temporary value | `&T` escaping a `Ref` guard | return `Ref<T>` via `Ref::map` (b07) |
| E0509 | cannot move out of type `Connection`, which implements the `Drop` trait | `drop` needs intact fields | `mem::take`, `Option::take` (b08) |
| E0507 | cannot move out of `self.head` which is behind a mutable reference | moving out through `&mut` | `self.head.take()` (b09) |
| E0609 | no field `name` on type `std::rc::Weak<Node>` | `Weak` has no `Deref` | `upgrade()` (b10) |
| E0040 | explicit use of destructor method | calling `x.drop()` | `drop(x)` (b11) |
| E0038 | the trait `Shape` is not dyn compatible | `Clone` supertrait (`Self: Sized`) | `box_clone` pattern (b12) |
| E0597 | ... when `inspector` is dropped and runs the `Drop` code | drop check | declare the borrowed value first / remove `Drop` |

And the runtime ones: `RefCell already borrowed` / `RefCell already mutably borrowed` (a guard
lived too long, so shrink its scope), stack overflow on drop (recursive drop glue, so write an
iterative `Drop`), and silent leaks (strong cycles, so make one edge `Weak`; count with
`Rc::strong_count` in tests).

---

## 8. Day-by-day plan (12 days, 1.5 to 3 h/day)

Drill IDs refer to [drills.md](drills.md). "Review" means re-doing katas from an earlier module's
`drills.md` from a blank file. Exercises are in `exercises/src`, broken files in `broken/`.

| Day | Read (30–45 min) | Exercises / broken (45–60 min) | Drills (15–30 min) | Project |
|---|---|---|---|---|
| 1 | §1–3.2 | ex01, ex02; b01, b12 | D1 | read [project.md](project.md) |
| 2 | §3.3–3.5 | ex03; b02, b03, b06 | D2, D3; repeat D1 | — |
| 3 | §3.6–3.9 | ex04, ex05; b04, b07 | D4; repeat D2; review two Module 02 katas | M1 |
| 4 | §3.10–3.11 | ex06, ex07; b05 | D5, D6; repeat D3, D1 | M1 |
| 5 | §3.13 | ex08; b08, b11 | D7; repeat D4 | M2 |
| 6 | §3.14 + Too Many Lists ch. 1–3 | ex09; b09 | D8, D9; repeat D5, D2; review two Module 05 katas | M2 |
| 7 | §3.12, Too Many Lists ch. 4 | ex10, ex12; b10 | D14; repeat D6, D8 | M3 |
| 8 | §3.15 | ex11 | D10; repeat D9, D7, D1 | M3 |
| 9 | §3.15 (parent pointers), Too Many Lists ch. 5 | ex13, ex14 | D11; repeat D10, D4; review two Module 06 katas | M4 |
| 10 | §3.16 | ex15, ex16 | D12; repeat D11, D8, D3 | M4 |
| 11 | §3.7, §4 (read the std sources) | ex17 (+ run under Miri) | D13; repeat D12, D9, D14 | M5 |
| 12 | §5–7, self-check | redo the two exercises you found hardest, from scratch | timed D8, D10, D13; review two Module 07 katas | M5 + stretch |

After the module, keep going with the drill schedule (day 14 and day 30 repetitions) while you
work through module 09. D8, D10, and D12 are the ones worth keeping forever: lists, trees, and
graphs come up again and again.

---

## 9. Self-check questions

1. Why does `enum List { Cons(i32, List), Nil }` fail, and why is `Option<Box<Node>>` exactly 8
   bytes?
   <details><summary>Answer</summary>
   The size would satisfy `size = 4 + size`, which has no finite solution (E0072). A `Box` is one
   non-null pointer, so `Option<Box<_>>` encodes `None` as null (the niche): 8 bytes, no tag.
   </details>

2. When exactly is the `T` inside an `Rc<T>` dropped, and when is its memory freed?
   <details><summary>Answer</summary>
   `T` is dropped when the strong count reaches 0. The allocation (counts + value slot) is freed
   when the weak count also reaches 0; all strong refs together hold one implicit weak ref, so
   with no `Weak`s both happen at once.
   </details>

3. Why doesn't `Weak<T>` implement `Deref`?
   <details><summary>Answer</summary>
   Because it doesn't keep `T` alive: the value may already be dropped. `upgrade()` checks the
   strong count and returns `Option<Rc<T>>`, a temporary owner that keeps it alive while used.
   </details>

4. `Cell<String>` has no `get`. Why is that the soundness argument for `Cell` and not an
   arbitrary restriction?
   <details><summary>Answer</summary>
   `Cell` is sound because it never hands out a reference to its contents: values are copied or
   moved in and out, so no outstanding `&T` can be invalidated by `set`. `get` returns a copy,
   which requires `Copy`. For non-`Copy` types you can still `take`/`replace`/`swap`.
   </details>

5. This panics with `RefCell already borrowed`. Why, and what's the fix?
   ```rust,ignore
   match self.cache.borrow().get(&k) {
       Some(v) => *v,
       None => { let v = compute(k); self.cache.borrow_mut().insert(k, v); v }
   }
   ```
   <details><summary>Answer</summary>
   The `Ref` temporary in a `match` scrutinee lives until the end of the whole `match`, so the
   `borrow_mut()` in the `None` arm conflicts. Bind first (`let hit = self.cache.borrow().get(&k).copied();`),
   then branch, or use `if let` (whose scrutinee temporaries edition 2024 drops before `else`).
   </details>

6. Why can a `static` be `OnceLock<Config>` but not `RefCell<Config>` or `OnceCell<Config>`?
   <details><summary>Answer</summary>
   A `static` is reachable from all threads, so its type must be `Sync`. `RefCell`/`OnceCell` use
   non-atomic state and are `!Sync`; `OnceLock` synchronizes initialization and is `Sync` when `T: Send + Sync`.
   </details>

7. What does `Rc::make_mut` do when the count is 1? When it is 3?
   <details><summary>Answer</summary>
   Count 1 (and no weak refs): returns `&mut T` to the existing value, no copy. Count 3: clones
   `T` into a new allocation, points this `Rc` at it (the other two keep the old one), and
   returns `&mut` to the clone. Clone-on-write.
   </details>

8. Why does a million-element `Option<Box<Node>>` list overflow the stack on drop, and why does
   `while let Some(mut n) = cur { cur = n.next.take(); }` fix it?
   <details><summary>Answer</summary>
   Drop glue is recursive: dropping a node drops its `next` box, which drops the next node, one
   frame each. The loop detaches each node's tail before the node is dropped, so each drop has
   nothing to recurse into and the work happens in one frame.
   </details>

9. In the persistent `Rc` list, why must the iterative `Drop` stop at the first node for which
   `Rc::try_unwrap` fails?
   <details><summary>Answer</summary>
   That node (and everything after it) is still owned by another list. `try_unwrap` failing means
   strong count > 1; dropping our `Rc` just decrements it. Continuing would require taking
   ownership of nodes we don't own.
   </details>

10. List four concrete costs of `Rc<RefCell<Node>>` compared with an arena of nodes addressed by
    `u32` ids.
    <details><summary>Answer</summary>
    Per-node heap allocation; refcount increments/decrements; runtime borrow checks that can
    panic; guards that prevent returning plain `&T`/iterators; poor locality; 8-byte pointers vs
    4-byte ids; `!Send`; risk of leaking cycles. (The arena's cost: stale-id logic errors.)
    </details>

11. Predict the drop order: `let a = N("a"); let p = (N("p0"), N("p1")); let b = N("b");`
    <details><summary>Answer</summary>
    `b`, `p0`, `p1`, `a`. Locals in reverse; tuple elements forward.
    </details>

12. Why is writing through a `*mut T` obtained by casting a `&T` undefined behavior, while
    `UnsafeCell::get()` is fine?
    <details><summary>Answer</summary>
    The compiler assumes memory behind `&T` is immutable unless it lies inside an `UnsafeCell`,
    and optimizes accordingly. `UnsafeCell` is the language-level opt-out (a lang item), so
    mutation through its pointer is permitted (still subject to aliasing rules you uphold).
    </details>

13. When should a function return `Cow<'_, str>` instead of `String`?
    <details><summary>Answer</summary>
    When the common case returns the input unchanged (escaping, normalization, trimming), so
    callers pay zero allocations on that path; callers needing ownership call `into_owned()`.
    If the function always builds a new string, return `String`.
    </details>

---

## 10. Further reading

* *The Rust Programming Language*, ch. 15 "Smart Pointers" (Box, Deref, Drop, Rc, RefCell,
  reference cycles) and ch. 16.3 for `Arc`/`Mutex`.
* **Aria Beingessner et al., *Learn Rust With Entirely Too Many Linked Lists*** —
  <https://rust-unofficial.github.io/too-many-lists/>. Chapters 2–5 map onto ex09, ex10, and ex14.
  Chapter 6 (unsafe queue) is a good read before module 11.
* std docs: [`std::cell` module overview](https://doc.rust-lang.org/std/cell/index.html) (the
  best short essay on interior mutability), [`std::rc`](https://doc.rust-lang.org/std/rc/index.html),
  [`std::borrow::Cow`](https://doc.rust-lang.org/std/borrow/enum.Cow.html),
  [`std::sync::OnceLock`](https://doc.rust-lang.org/std/sync/struct.OnceLock.html),
  [`std::sync::LazyLock`](https://doc.rust-lang.org/std/sync/struct.LazyLock.html).
* *The Rustonomicon*: "Ownership", "Drop Check", "PhantomData", "Leaking".
* *The Rust Reference*: "Destructors" (exact drop order and temporary scopes), "Interior
  mutability".
* Jon Gjengset, *Crust of Rust: Smart Pointers and Interior Mutability* (YouTube), which
  builds `Cell`, `RefCell`, and `Rc` from scratch. Do it alongside ex17.
* Jon Gjengset, *Rust for Rustaceans*, ch. 1 (memory, ownership, interior mutability) and ch. 9
  (unsafe code).
* Mara Bos, *Rust Atomics and Locks*, ch. 1 (interior mutability, `Send`/`Sync`) and ch. 6
  (building `Arc`), a natural bridge to module 09.
* Crates to know (prose only, not used in exercises): `slotmap`, `generational-arena`,
  `petgraph`, `typed-arena`/`bumpalo`, `dyn-clone`.
