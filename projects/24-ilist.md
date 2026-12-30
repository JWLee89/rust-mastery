# Project 24 — `ilist`: a `SmallVec<T, N>` and an intrusive doubly linked list

Two containers that real systems code reaches for, and that safe Rust cannot express without help: a
**`SmallVec<T, const N: usize>`** that keeps up to `N` elements inline and spills to the heap, and an
**intrusive doubly linked list** whose links live *inside* the elements. Both have safe public APIs over
`unsafe` cores. The first teaches **uninitialised memory, drop discipline and panic safety**. The second teaches
**why moving a linked node is UB**, what `Pin` actually promises, and why a "safe" list API can be unsound in
ways that are not obvious until you try to break it.

**Difficulty:** ★★★★★  **Estimated time:** 25–35 hours
**Prerequisites:** [Module 07 (lifetimes)](../modules/07-lifetimes/README.md),
[Module 08 (smart pointers & interior mutability)](../modules/08-smart-pointers-interior-mutability/README.md),
[Module 11 (unsafe & internals)](../modules/11-unsafe-and-internals/README.md). Helpful: Module 10's `Pin` discussion
([10-async](../modules/10-async/README.md)) and project [23-slabby](23-slabby.md) for raw allocation.

---

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must be able to answer afterward |
|---|---|---|
| `MaybeUninit<T>` / `MaybeUninit<[T; N]>` | Inline storage is "N slots, `len` of them initialised" | Which bytes are initialised at every line of `push`, `pop`, `insert`? Why is `[MaybeUninit<T>; N]` allowed to be "uninitialised" but `[T; N]` is not? |
| Enum-of-storage, niches, size measurement | `enum { Inline, Heap }` versus a flat struct with a tag | What does `size_of::<SmallVec<u32, 4>>()` cost versus `Vec<u32>`, and which niches did the compiler use for you? |
| `NonNull<T>` and variance | Heap pointer; `Option<NonNull<T>>` as the list head | Why is `*mut T` invariant while `NonNull<T>` is covariant, and what must you add (`PhantomData<T>`) to keep drop-check honest? |
| `Deref<Target = [T]>` | You get ~60 slice methods for free | Which invariant must hold every time `deref` is called, and which of your methods can break it temporarily? |
| Panic (exception) safety | `Clone`, `extend`, `insert` call user code that can unwind mid-operation | At every call to `T::clone` or an iterator's `next`, what is the state of `len` and who drops what if it panics? |
| Leak amplification | `drain`, `IntoIter`, `mem::forget` | Why is it *allowed* to leak but never allowed to double-drop? Which `len` trick makes leaking safe? |
| `Drop` check | Counting-drop type proves each value dropped exactly once | How do you write a test that distinguishes "dropped once" from "dropped twice and leaked once"? |
| `Pin`, `PhantomPinned`, the *drop guarantee* | Linked nodes hold raw pointers to each other | What are the two promises `Pin<&mut T>` makes for `T: !Unpin`, and which one does an intrusive list rely on? |
| `repr(C)`, `offset_of!`, container-of | Getting from a `&Link` back to the `Node` that contains it | Why is the offset of a field only meaningful under `repr(C)`? What does `repr(Rust)` promise instead? |
| Aliasing and `UnsafeCell`/`Cell` | The list mutates neighbours' links while users hold `&Node` | Why must the link fields be `Cell`/`UnsafeCell` and not plain `*mut`? |
| Safe wrappers around `unsafe` | `# Safety` contracts versus soundness of the safe API | Can you construct safe code that triggers UB in your safe API? (You must try.) |

## Ground rules

* **std only. No `smallvec`, `arrayvec`, `tinyvec`, `intrusive-collections`, `pin-project`, `memoffset`.**
* `#![deny(unsafe_op_in_unsafe_fn)]`; every `unsafe` block has `// SAFETY:`; every `unsafe fn` has `# Safety`. Run `cargo clippy -- -D warnings -W clippy::undocumented_unsafe_blocks`.
* **No `Vec`/`Box<[T]>` as the *heap* backing of `SmallVec`.** Use `std::alloc::{alloc, realloc, dealloc, Layout}` directly. (If you want to compare with a `Vec`-backed version, do it afterwards, as a benchmark.)
* **`SmallVec` must not store a pointer to its own inline buffer** (see Reflection 5). Derive the pointer from `&self`/`&mut self` each time.
* **No `mem::transmute` and no `mem::uninitialized`/`mem::zeroed` on `T`.** (`MaybeUninit` is the replacement; the first two are the reason it exists.)
* **Write the invariants first.** Each type gets a doc-comment block `# Invariants` *before* any method. If a method needs to temporarily break an invariant, say so in a comment at that line.
* **Unsafe budget:** at most one `unsafe` block per function, and at most ~15 lines inside it. If you need more, extract a private helper with a `# Safety` contract.
* **Forbidden shortcuts:**

| Shortcut | Why not |
|---|---|
| `Vec::from_raw_parts`, `Vec::set_len` tricks to implement `SmallVec` | Hides the raw-allocation lesson. |
| `std::ptr::read` of the whole inline array for `into_iter` | Move-out-of-`Drop` semantics are the lesson; use `ManuallyDrop` and write the iterator by hand. |
| `Rc<RefCell<Node>>` for the list | That is Module 08's list. Here the *user* owns nodes and the list never allocates. |
| `Pin::new_unchecked` anywhere in *safe* wrappers without a comment proving the pinned value will not move | That is the entire point of `Pin`. |
| `#[derive(Clone)]` on `SmallVec` | Derived `Clone` would copy bytes of `MaybeUninit`; you must write `Clone` by hand and make it panic-safe. |

## Concept labs (do these BEFORE the milestone that needs them)

### Lab A — niches and storage sizes (before M1)

```rust
use std::mem::{size_of, MaybeUninit};
use std::ptr::NonNull;
enum Storage<T, const N: usize> {
    Inline { len: usize, buf: [MaybeUninit<T>; N] },
    Heap { ptr: NonNull<T>, cap: usize, len: usize },
}
fn main() {
    println!("{} {}", size_of::<*const u8>(), size_of::<Option<*const u8>>());
    println!("{} {}", size_of::<NonNull<u8>>(), size_of::<Option<NonNull<u8>>>());
    println!("{} {}", size_of::<Box<u8>>(), size_of::<Option<Box<u8>>>());
    println!("{} {}", size_of::<Option<Option<bool>>>(), size_of::<Option<u32>>());
    println!("{} {} {}", size_of::<Storage<u32, 4>>(), size_of::<Storage<u32, 8>>(), size_of::<Storage<u32, 0>>());
    println!("{}", size_of::<Vec<u32>>());
}
```

**Predict** all 12 numbers (a "dead code" warning is fine). **Run.** (Observed on 64-bit: `8 16`, `8 8`, `8 8`, `1 8`, `32 48 24`, `24`.)
**Explain:** which types have a *niche* (an invalid bit-pattern the compiler uses for `None`)? Why does `Option<*const u8>` have none? Why is `Storage<u32, 0>` 24, not smaller, and why is `Storage<u32, 4>` 32 when its inline payload is only `8 + 16 = 24` bytes (where did the other 8 go)? Now re-design `Storage` so `len` is stored once, outside the enum, and **measure** `N = 4` and `N = 8`: how much did you save? (Predict first. The honest answer is surprising: work out why the tag still costs 8 bytes, and what you would have to change, e.g. a narrower length type or encoding "inline" in `cap`, before this layout actually wins.) Which layout gives the best `size_of::<SmallVec<u8, 16>>()`?

### Lab B — moving a pinned value (before M3). Deliberately broken (E0596)

```rust
use std::marker::PhantomPinned;
use std::pin::Pin;
struct Node { val: u32, _pin: PhantomPinned }
fn main() {
    let mut a = Node { val: 1, _pin: PhantomPinned };
    let mut b = Node { val: 2, _pin: PhantomPinned };
    let mut pa = unsafe { Pin::new_unchecked(&mut a) };
    let mut pb = unsafe { Pin::new_unchecked(&mut b) };
    std::mem::swap(&mut *pa, &mut *pb);
    println!("{}", pa.val);
}
```

**Predict:** the error code and the exact reason (`DerefMut` for `Pin<P>` requires what?). **Run.** **E0596** (cannot borrow data in dereference of `Pin<&mut Node>` as mutable).
Fix it **two ways**: (a) delete `PhantomPinned` so `Node: Unpin`, then `swap` compiles. Explain why that is *exactly the point*: you just proved the swap was available to safe code. (b) Keep `!Unpin` and write `fn set(self: Pin<&mut Self>, v: u32)` that changes `val` **in place** (hint: `Pin::get_unchecked_mut` is `unsafe`; what promise are you making when you call it? Alternatively make `val` a `Cell<u32>` and no `unsafe` is needed).
**Explain:** if `Node` contained a raw pointer to its *neighbour's* link, what does `swap` do to the neighbour's pointer back to this node?

### Lab C — panic safety in a clone loop (before M2)

Type this from scratch: a `thread_local!` counter `LIVE: Cell<i32>`; a `Tracked` struct whose constructor increments and whose `Drop` decrements; a function `make(i: usize) -> Tracked` that panics when `i == 2`.
Then in `main`: `let mut buf: [MaybeUninit<Tracked>; 4] = [const { MaybeUninit::uninit() }; 4];`, run `for i in 0..4 { buf[i].write(make(i)); }` inside `std::panic::catch_unwind(AssertUnwindSafe(|| ...))`, and print `(result.is_err(), LIVE.get())`.
**Predict** the pair (the point is the second number). **Run.** (Observed: `(true, 2)`.)
**Explain:** `MaybeUninit<T>` never drops its contents, so unwinding leaked two `Tracked`. In a real `Clone for SmallVec`, those two leaked values are the *already cloned elements*. Sketch (do not code yet) a small guard type whose `Drop` cleans up exactly the elements written so far, and say what *it* must record after every successful write.

### Lab D — field offsets and container-of (before M5)

```rust
use std::mem::offset_of;
use std::ptr::addr_of;
#[repr(C)] struct Link { prev: *mut Link, next: *mut Link }
#[repr(C)] struct Job { id: u8, link: Link, payload: u64 }
struct Mixed { a: u8, b: u32, c: u8 }
fn main() {
    let j = Job { id: 1, link: Link { prev: std::ptr::null_mut(), next: std::ptr::null_mut() }, payload: 0 };
    let base = &j as *const Job as usize;
    let field = addr_of!(j.link) as usize;
    println!("offset_of={} measured={}", offset_of!(Job, link), field - base);
    println!("payload at {}", offset_of!(Job, payload));
    println!("Mixed.b at {}", offset_of!(Mixed, b));
}
```

**Predict:** all three numbers, and which one you would *not* bet on across compiler versions (and why `offset_of!` on a `repr(Rust)` type still compiles). **Run.** (Observed with a recent stable rustc: `8`/`8`, `24`, and `Mixed.b at 0`, because `repr(Rust)` is free to reorder the fields; yours may differ.) **Explain:** if you hold only a `*const Link` and know it is the `link` field of a `Job`, what pointer arithmetic recovers the `*const Job`? Which of `pointer::sub`, `byte_sub` do you want, and what is the pointer-provenance caveat?
Now write down: what goes wrong if `Job` is `repr(Rust)` and you hard-coded `8`?

### Lab E — `unsafe fn` in edition 2024 (before M1). Deliberately broken (E0133)

```rust
unsafe fn first(p: *const u32) -> u32 { *p }
fn main() {
    let x = 7u32;
    println!("{}", first(&x));
}
```

**Predict:** how many diagnostics, and of what severity? **Run.** You get **E0133** as an *error* for the call in `main` and, in edition 2024, a **warning** (same code) for the deref inside `first` (lint `unsafe_op_in_unsafe_fn`). Fix both **two ways**: (a) `unsafe { }` blocks in both places with `SAFETY:` comments; (b) keep `first` safe by taking `&u32`, and note what that changed about who carries the proof.
**Explain:** an `unsafe fn` *declares* obligations on the caller; an `unsafe` block *discharges* them. Why did the language stop treating the whole body of an `unsafe fn` as one big block?

## Requirements

### Part 1 — `SmallVec<T, const N: usize>`

**R1.** `SmallVec::new() -> Self` (`const fn`), `with_capacity(n)`, `push`, `pop`, `insert(i, v)` (panics if `i > len`), `remove(i)`, `swap_remove(i)`, `truncate(n)`, `clear`, `len`, `capacity`, `is_empty`, `spilled() -> bool`, `reserve(additional)`, `shrink_to_fit` (moves back inline if `len <= N`).
**R2.** While `len <= N` there is **no heap allocation** (prove with a counting `#[global_allocator]` in an integration test). The first `push` beyond `N` allocates capacity `max(2*N, 4)` and moves elements with a single `ptr::copy_nonoverlapping`; growth after that doubles.
**R3.** `impl Deref<Target = [T]>` and `DerefMut`: `v.iter()`, `v.sort()`, `v[1..3]`, `v.first()`, `v.contains(..)` all work with no extra code.
**R4.** `impl Extend<T>`, `FromIterator<T>`, `IntoIterator` for `SmallVec<T, N>` (owned; its own `IntoIter` type with a correct `Drop`, `DoubleEndedIterator`, `ExactSizeIterator`) and for `&SmallVec`/`&mut SmallVec`.
**R5.** `impl<T: Clone, const N: usize> Clone for SmallVec<T, N>`: panic-safe (if `T::clone` panics at element *k*, exactly the *k* clones already made are dropped, once). `Debug`, `PartialEq`, `Eq`, `Hash`, `Default`, `From<[T; M]>`.
**R6.** Zero-sized `T` and `N == 0` are supported (state in DESIGN.md what `capacity()` returns for ZSTs; `Vec` uses `usize::MAX`).
**R7.** `T: Drop` values are dropped exactly once and in index order (`clear`, `truncate`, `Drop`, `IntoIter` remainder).
**R8.** `size_of::<SmallVec<u8, 16>>()` ≤ 32 on 64-bit and `size_of::<SmallVec<u64, 0>>() <= 3 * size_of::<usize>()`; state both in DESIGN.md with the layout you chose.

### Part 2 — Intrusive doubly linked list

Nodes are owned by the *user* (stack variables, struct fields, `Pin<Box<_>>`); the list **never allocates**.

**R9.** `Link` (two `Cell<*mut Link>`-style pointers + `PhantomPinned`, plus whatever R12's `len()` forces you to add), `Node<T> { link: Link, value: T }` with `#[repr(C)]` and `!Unpin`. `Node::new(value)`, `Node::value(&self) -> &T`, `Node::is_linked(&self) -> bool`.
**R10. `BorrowedList<'a, T>`: the sound, safe design.** The list *borrows each node for `'a`*:

```rust
pub fn push_back(&mut self, node: Pin<&'a mut Node<T>>);
pub fn push_front(&mut self, node: Pin<&'a mut Node<T>>);
pub fn pop_front(&mut self) -> Option<Pin<&'a mut Node<T>>>;   // gives the borrow back
pub fn pop_back(&mut self)  -> Option<Pin<&'a mut Node<T>>>;
pub fn iter(&self) -> Iter<'_, T>;  pub fn iter_mut(&mut self) -> IterMut<'_, T>;   // &T / &mut T of the *value*
pub fn len(&self) -> usize;  pub fn clear(&mut self);
```

`Drop` for the list unlinks everything so every node reports `!is_linked()` afterwards. Pushing a node that is already linked (for instance one left stale by a `mem::forget`-ed list) must be rejected (panic); say in DESIGN.md what `mem::forget(list)` leaks (with a boxed sentinel, the sentinel).
**R11. `IntrusiveList<T>`: the unsafe-API design** (this is what kernels and `intrusive-collections` do). Nodes unlink *themselves* when dropped, in any order relative to the list; the API is `unsafe` where it must be, with a written contract:

```rust
pub unsafe trait Linked { fn link(this: NonNull<Self>) -> NonNull<Link>; unsafe fn from_link(l: NonNull<Link>) -> NonNull<Self>; }
impl<T: Linked> IntrusiveList<T> {
    pub unsafe fn push_back(&mut self, node: Pin<&mut T>);
    pub fn pop_front(&mut self) -> Option<NonNull<T>>;   // why NonNull and not a reference?
}
```

(`IntrusiveList::new()` returns the list by value, so an inline sentinel cannot point at itself yet. Either initialise the ring lazily on the first `push_back` and put "the list must not move while any node is linked" in the `# Safety` contract, or take `Pin<&mut Self>`. A list that is `mem::forget`-ed while nodes are linked also leaves those nodes pointing into dead memory, so the contract must forbid that too.)

Implement `Linked` for `Node<T>` using `offset_of!` (R9 is `repr(C)` for this reason).
**R12.** Both lists: O(1) push/pop/remove-self, no allocation, `len()` O(1). Caveat for `IntrusiveList`: a node that unlinks itself in `Drop` only knows its two neighbours, so with just `prev`/`next` it cannot decrement a list-side counter. Decide in DESIGN.md how a node finds the counter (e.g. one more pointer in `Link`) or whether `len()` is allowed to be O(n) there. If you add such a pointer, check what it points at after `mem::forget(list)` in the `BorrowedList` case.
**R13.** A node can be dropped while linked (R11 only) and the list stays consistent; a list dropped while nodes are linked leaves nodes unlinked, in either order.
**R14.** Tests include a counting-drop payload and a scenario matrix: `{list dropped first, node dropped first}` × `{front, middle, back, only node}`.

## Milestones

| # | Milestone | Done when | Think first (DESIGN.md) | Checkpoint question |
|---|---|---|---|---|
| M1 | `SmallVec` inline only: `new`, `push`, `pop`, `Deref`, `Drop` (R1, R3, R7 partly), Labs A and E | Fills to `N`, panics (`unimplemented!`) on the `N+1`-th push; counting-drop test green | What is the exact invariant relating `len`, the buffer and "initialised"? Which type holds the inline buffer and what does `Drop` of that type do? | If `len == 3`, which `N` slots hold live values? What does `drop` of the `MaybeUninit` array do with them? |
| M2 | Spill to heap, `insert/remove/truncate/reserve`, `IntoIter`, `Extend`, `Clone`, Lab C (R1, R2, R4–R7) | All behaviour tests, `PanicOnClone` test, ZST/`N=0` tests, "no allocation while inline" test | What are the *states* of the storage enum, what are the transitions, and which operation is *not* allowed to panic between "copy elements to heap" and "switch state"? | In `Clone`, where exactly is each of the *k* clones owned at the moment `T::clone` panics? |
| M3 | `BorrowedList` (R9, R10, Lab B) | Scenario tests; **compile-fail doctests** that show (a) a node dropped while linked is rejected, (b) a node moved while linked is rejected | Who owns each node, who owns each link, and what does `'a` buy us? Where is the list's sentinel, and does it need pinning itself? (Choose: pinned list, or a heap-allocated sentinel.) | Which safe API would be *unsound* if `iter()` returned `&'a Node<T>` instead of tying it to `&self`? Construct the use-after-free. |
| M4 | Soundness attack on M3 | A file `tests/attack.rs` with 6+ attempts to cause UB or a crash through the safe API, each documented as "rejected by the compiler (error code) / impossible at runtime because …" | What are all the ways to move, drop, alias or leak (`mem::forget`) a node? | What happens if a pinned node is `mem::forget`-ed while linked? Is that sound for design R10? For design R11? |
| M5 | `IntrusiveList` (R11–R14), Lab D | Scenario matrix green; Miri green | What does the node's `Drop` need to find (neighbours, the list)? What is the list's own relocation story: can the *list* move while nodes are linked? | What exactly are the preconditions of `push_back` that the compiler cannot check, and which promise of `Pin` makes it possible to state them at all? |
| M6 | Hardening: Miri, leak amplification, size report (R8) | All acceptance criteria | What is the worst thing `mem::forget(vec.drain(..))` can do in your implementation? | Why is *leaking* never UB but *double-dropping* always UB? |

## Implementation guidance

### Suggested layout (signatures only)

```rust
// src/smallvec.rs
pub struct SmallVec<T, const N: usize> { len: usize, data: Data<T, N> }
enum Data<T, const N: usize> { Inline(MaybeUninit<[T; N]>), Heap { ptr: NonNull<T>, cap: usize } }
impl<T, const N: usize> SmallVec<T, N> {
    fn as_ptr(&self) -> *const T;           // inline: cast the buffer; heap: ptr.as_ptr()
    fn as_mut_ptr(&mut self) -> *mut T;
    unsafe fn set_len(&mut self, n: usize);
    fn spill(&mut self, new_cap: usize);    // inline -> heap, or grow heap
}
pub struct IntoIter<T, const N: usize> { sv: ManuallyDrop<SmallVec<T, N>>, start: usize, end: usize }
// src/list.rs
pub struct Link { prev: Cell<*mut Link>, next: Cell<*mut Link>, _pin: PhantomPinned }
#[repr(C)] pub struct Node<T> { link: Link, value: T }
pub struct BorrowedList<'a, T> { sentinel: Box<Link>, len: usize, _nodes: PhantomData<Pin<&'a mut Node<T>>> }
```

### Decisions you must make and justify

1. **`[MaybeUninit<T>; N]` or `MaybeUninit<[T; N]>`?** Both are the same bytes. One lets you index a slot safely; the other needs a pointer cast. Which makes `as_ptr` shorter, which makes `Drop` harder to get wrong? Check with Lab A how each affects the enum's size.
2. **Where does `len` live?** Inside each enum arm (as in Lab A) or outside the enum? Compare the size and the code in `push` (how many `match`es?).
3. **How does `spill` stay panic-safe?** `alloc` can fail (call `handle_alloc_error`, which aborts) or `Layout` can overflow (panic): list every point in `spill` that can panic or abort and write the state of the vec at that point. Rule of thumb: finish all *fallible* work before you start the *irreversible* work.
4. **`set_len` discipline.** Option A: write to slot `len` then `len += 1` each time (`push` style). Option B: `set_len` once at the end of a batch (`extend` style: fast, **not** panic-safe by itself). Option C: a guard struct that updates `len` in its `Drop`. Choose per method.
5. **Leak amplification.** `drain(range)` can set `len = start` *first*, so that if the `Drain` is leaked the tail elements are leaked but nothing is double-dropped; the alternative (leave `len` alone) makes a leaked `Drain` hand out dropped values. Explain which one is sound, and write the test using `mem::forget`.
6. **List sentinel placement.** Boxed sentinel (list is freely movable; one allocation) versus an inline sentinel (no allocation; list must be pinned too). `BorrowedList` may allocate one sentinel; justify.
7. **Why is `iter()` sound in R10 but unsound for R11?** Write the argument as a table: *who can drop or move a node during an iteration* in each design.
8. **Link fields: raw `*mut Link` vs `Cell<*mut Link>`.** The list rewrites `prev/next` of neighbours through a `&Link` the user also holds. Which is allowed by the aliasing rules, and why does this make `Link: !Sync` automatically?

### Common compiler errors you WILL hit

| Error | Why the compiler is right | Shape of the fix |
|---|---|---|
| **E0133** unsafe call/deref outside `unsafe` | See Lab E | Smallest block + `SAFETY:` |
| **E0509** cannot move out of type `SmallVec`, which implements `Drop` | Moving a field out would leave a half-dropped value that `Drop` would still run on | Wrap in `ManuallyDrop` (or `mem::forget`) and read fields with `ptr::read`; take over responsibility for drop yourself |
| **E0308** `*mut MaybeUninit<T>` vs `*mut T` | Different types, same address | `.cast::<T>()` (after asking whether the cast is *valid*) |
| **E0277** `PhantomPinned` types "cannot be unpinned" when you call `Pin::new` | The type opted out of `Unpin` | `pin!`, `Box::pin`, or `Pin::new_unchecked` with a proof |
| **E0596** `cannot borrow ... in dereference of Pin<&mut T> as mutable` | Lab B | Project a field access in place, or use `Cell` |
| **E0597** `x` does not live long enough when a node is declared *after* the list | `BorrowedList<'a, T>` borrows the node for `'a`; the node would be dropped before the list (and the list has a `Drop` impl which may still look at it) | Declare nodes before the list. Study why even a *non-*`Drop` list behaves differently here (drop check) |
| **E0505** cannot move out of `node` because it is borrowed | You tried to move a node the list still borrows | Pop it back out first, or end the list |
| no code: "generic parameters may not be used in const operations" | You wrote `[T; N * 2]` or `[T; N + 1]` | Not available on stable; store a capacity at runtime instead |

### Hints

<details><summary>Hint 1 (nudge): `push` for inline storage</summary>

Three steps: check `len < capacity`; get a `*mut T` to slot `len`; `write` (not `=`) the value; then bump `len`. Why is it important that the bump comes *last*? Which one of these three steps is `unsafe`?
</details>

<details><summary>Hint 2 (concept pointer): taking the pointer to inline storage</summary>

From a `MaybeUninit<[T; N]>` field: `as_ptr()` / `as_mut_ptr()` give `*const [T; N]`; you want `*const T`, i.e. a **cast**, not an index. That cast keeps the provenance of the whole array. Why would a pointer made from a reference to just the *first element* have narrower provenance than one cast from the whole array, and what does Miri do when you later access slot 1 through it?
</details>

<details><summary>Hint 3 (concept pointer): `IntoIter`</summary>

Hold the vec in a `ManuallyDrop` so its own `Drop` does not run, track `start..end` of not-yet-yielded elements, `ptr::read` from `start` in `next`, from `end - 1` in `next_back`, and in `Drop for IntoIter` drop the remaining range **as a slice** with `ptr::drop_in_place(slice_ptr)` and then free a heap buffer if there is one. Why is the buffer freed by code that does *not* go through `SmallVec::drop`?
</details>

<details><summary>Hint 4 (concept pointer): panic-safe `Clone`</summary>

Build the clone as `SmallVec::with_capacity(self.len())` and push clones one by one with the *ordinary* `push`. Where does a panic leave the half-built new vec? Does its normal `Drop` do the right thing without any extra guard? Now rewrite for speed with `set_len` at the end and show where it becomes unsound.
</details>

<details><summary>Hint 5 (concept pointer): why `Pin` here</summary>

`Pin<P>` promises two things for `P::Target: !Unpin`: the value **won't be moved** out of its memory location, **and its memory won't be reused or freed without `drop` having run first**. The unlinking-on-drop design (R11) is sound *only* because of the second promise. Where, in your `push_back` contract, does that sentence appear?
</details>

<details><summary>Hint 6 (shape of solution): self-unlinking drop</summary>

`impl Drop for Link` reads its own `prev` and `next`. If they are non-null, it makes its two neighbours point at each other (two writes through raw pointers), then nulls its own links. With a circular list and a sentinel there are *no* special cases for front/back/only-node, which is the whole reason for the sentinel. The list's `Drop` walks the ring and nulls every node's links *before* its sentinel dies. Careful: if the sentinel is itself a `Link` with this `Drop`, it will run `unlink` too, using whatever `prev`/`next` it still holds. Reset the sentinel's own links as well, or the dying sentinel writes into the last node it pointed at (found by running the `!is_linked()` check after dropping the list).
</details>

## Acceptance criteria

* `cargo test` green; `cargo clippy --all-targets -- -D warnings` clean.
* **Miri** (`cargo +nightly miri test`, with `MIRIFLAGS="-Zmiri-strict-provenance -Zmiri-symbolic-alignment-check"`): every test passes, including panic-safety tests. Not optional. Tests that deliberately `mem::forget` a `Drain`/`IntoIter`/list leak memory on purpose, and Miri reports that as an error; put them in their own test file and run that file with `-Zmiri-ignore-leaks` added (or free the leaked buffer by hand at the end of the test).
* **No double drop, no unintended leak:** a `Counted` payload with a global (per test, `thread_local!`) counter of `created`/`dropped`, checked after: normal use, `clear`/`truncate`, `IntoIter` dropped half way, `extend` with an iterator that panics after *k* items, `PanicOnClone` at element 0, *k*, and *last*, `mem::forget(drain)`.
* `size_of` report in DESIGN.md for `SmallVec<u8,16>`, `<u32,4>`, `<String,2>`, `<u64,0>`, and a comparison with `Vec`. Explain at least one surprising number.
* "No allocation while inline" integration test using a counting `#[global_allocator]` (a minimal wrapper over `System` using only atomics).
* `BorrowedList` compile-fail doctests (at least 3) with the expected error codes (`E0597`, `E0505`, and one more you found). **Caveat:** on stable, `rustdoc` only checks that the snippet fails to compile; it does *not* verify the `EXXXX` in `compile_fail,EXXXX` (try a wrong code and see). So also compile each snippet by hand with `rustc --edition 2024` and confirm the code you wrote, and keep a passing twin so the doctest cannot fail for an unrelated reason. Expect more than one code per snippet: because the list has a `Drop` impl, dropping or moving a node while it is linked reports **both** E0505 and E0597. Trim the snippet (or pick the dominant code) until the one you document is the one you get.
* `IntrusiveList` scenario matrix from R14 (8 scenarios) passes under Miri.
* `tests/attack.rs` has 6+ attempts, each documented. At least one is a *real* soundness bug you found in your first draft; describe it and the fix in DESIGN.md. (If you found none, you did not attack hard enough: try `mem::forget`, `mem::swap` of values vs nodes, dropping the list inside `iter_mut`'s closure, re-entrancy from `Drop`, and `Clone` that panics.)

## Reflection (write in DESIGN.md)

1. State the full set of invariants of `SmallVec`, then, for each `unsafe` block, name the invariant it relies on and the line where it is established.
2. Why is it *impossible* for safe code to reach a double drop in your `IntoIter`, even if it panics in the middle of `Drop`? (Walk through `drop_in_place` of a slice when one element's destructor panics.)
3. **What would break if you changed** `Cell<*mut Link>` into a plain `*mut Link` in `Link`? Be specific: which reference, held by whom, would be invalidated by which write (Stacked/Tree Borrows terms, or just "the optimiser may assume X")?
4. Why does `Pin` make intrusive structures expressible in safe-*looking* APIs at all? State the *drop guarantee* in your own words and the exact line of R11's `Drop` that needs it.
5. **How would this look in your first language and why is the Rust version different?** (C++ `small_vector`: stores a pointer to inline storage; moves are user-defined and fix it up. Linux `list_head`: C macro `container_of`. Why can't Rust's *default move* (a `memcpy`) allow either, and what did each of your two designs do about it?)
6. Compare `BorrowedList` and `IntrusiveList`: what does each *give up* to be safe, and in which situation would you pick the other?
7. Why is `Clone` the hardest method of `SmallVec`, even though it is "just a loop"?
8. In Lab A, what does it mean that `Option<Option<bool>>` is one byte? What is the compiler doing, and could your own types opt in to this? (Which std types expose niches publicly, e.g. `NonZeroU32`, `NonNull`, `bool`, `char`.)

## Stretch goals

1. **`drain(range)` with a correct `Drain` guard** (leak amplification), then `splice`.
2. **`ArrayString<N>` / `ArrayVec<T, N>`** (no spill) and a `trait Array` so `SmallVec<A: Array>` can replace the const generic. Why did the ecosystem move to `const N`?
3. **Multiple links per node** (a node on two lists at once) via two adapters: `Linked<Tag>` with a marker type parameter (preview of Module 12's phantom/marker types and project [26-unitsafe](26-unitsafe.md)).
4. **A cursor API** (`CursorMut`) with `insert_before`, `remove_current`, and the `unsafe` contract for each.
5. **Thread safety:** make `IntrusiveList` `Send` under a stated condition; discuss why `Sync` is rarely right. (Preview of Module 09's `Send`/`Sync`; try an `AtomicPtr` link.)
6. **Replace the heap backing with an allocator parameter** from project [23-slabby](23-slabby.md) (`Bump`), and discuss why `Drop` + a bump allocator is subtle.

## Further reading

* The Rustonomicon: "Implementing Vec" (all of it, but especially the `IntoIter`/`Drain` chapters), "Exception Safety", "Leaking", "Working with Uninitialized Memory", "Data Layout" (`repr(C)`, niches).
* `std::pin` module docs: "Drop guarantee", "Pinning is structural / not structural".
* `std::mem::MaybeUninit`, `std::mem::offset_of!`, `std::ptr::NonNull`, `std::ptr::drop_in_place` docs.
* The Miri README on Stacked/Tree Borrows and provenance flags.
* Learn Rust With Entirely Too Many Linked Lists (the free online book): the "unsafe queue" chapters, for contrast with your intrusive design.
