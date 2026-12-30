# Project 23 — `slabby`: three allocators (bump arena, generational slab, size-class `GlobalAlloc`)

You build memory management from the bottom up: a **bump arena** that hands out `&mut T`, a **typed slab** with
generational keys, and a **size-class free-list allocator** you install with `#[global_allocator]`, instrumented
so you can watch your own program allocate. Allocators are the best place to learn `unsafe` honestly:
every function has a precondition you must write down and every pointer has a provenance you must justify.

**Difficulty:** ★★★★☆  **Estimated time:** 20–30 hours
**Prerequisites:** [Module 02 (ownership & borrowing)](../modules/02-ownership-borrowing/README.md),
[Module 07 (lifetimes)](../modules/07-lifetimes/README.md),
[Module 08 (smart pointers & interior mutability)](../modules/08-smart-pointers-interior-mutability/README.md),
[Module 11 (unsafe & internals)](../modules/11-unsafe-and-internals/README.md).

---

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must be able to answer afterward |
|---|---|---|
| `Layout` (size, align) and padding | Every allocation request is a `Layout`; the arena and the size classes must round correctly | Why is `size` always a multiple of `align` after `pad_to_align`, and why must `dealloc` receive the *same* `Layout` that `alloc` got? |
| Alignment math on **addresses** | Bump pointer rounding; static buffer alignment | Why is rounding the *offset* up not enough when the buffer's base is not aligned? |
| `NonNull<T>`, raw pointers, `ptr::write`/`read`/`copy` | Slab slot access, free-list links | Why is `*p = v` UB on uninitialised memory when `T: Drop`, but `ptr::write(p, v)` is not? |
| `MaybeUninit<T>` | Slab slots hold values only sometimes | What is the exact invariant of each slot state, and who upholds it? |
| `Drop`, `ptr::drop_in_place`, `mem::needs_drop` | Arena reset, slab `Drop`, removing an element | Which values does your arena drop, when, and what do you document about the ones it never drops? |
| Aliasing: `&mut` from `&self` | `Bump::alloc(&self) -> &mut T` | Why does returning many `&mut` from a shared `&self` not violate aliasing, and what would? (disjointness + `UnsafeCell`) |
| Provenance (strict-provenance APIs) | Computing aligned pointers; `ptr in my buffer?` in `dealloc` | What is the difference between a pointer's *address* and its *provenance*? Why use `map_addr`/`with_addr` rather than `as usize as *mut`? |
| `unsafe` contracts and `# Safety` docs | Every `unsafe fn`, `unsafe impl Sync`, `unsafe impl GlobalAlloc` | What are the caller's obligations vs the implementor's obligations of `GlobalAlloc`? |
| Interior mutability for statics | `static HEAP: UnsafeCell<..>`, atomics for counters, spin lock | Why is a `static` with `UnsafeCell` not `Sync` automatically, and what does `unsafe impl Sync` assert? |
| `#[global_allocator]` and reentrancy | Allocator that must not allocate | What happens if `alloc` calls `println!` or pushes to a `Vec`? |
| Miri | Acceptance criteria | What class of bugs does Miri find that tests never will? What can it not tell you? |

## Ground rules

* **std only.** No `bumpalo`, `typed-arena`, `slab`, `generational-arena`, `slotmap`, `linked_list_allocator`, `libc`, `memmap`.
* Allowed in the library: `std::alloc::{Layout, System, GlobalAlloc, alloc, dealloc, realloc, handle_alloc_error}`, `std::ptr`, `std::mem::{MaybeUninit, ManuallyDrop}`, `std::cell`, `std::sync::atomic`.
* **Every `unsafe` block has a `// SAFETY:` comment** that names the invariant relied upon and where it is established. Every `unsafe fn` has a `# Safety` section. `#![deny(unsafe_op_in_unsafe_fn)]` (it is a warning by default in edition 2024; make it an error) and `#![warn(clippy::undocumented_unsafe_blocks)]`.
* **Safe API first.** For milestones M1–M3, deliver a *safe* public API over a minimal private `unsafe` core. The unsafe code is allowed to be wrong only in ways Miri would catch; the safe API must be impossible to misuse.
* **No `as usize as *mut T` round trips** to "fix" pointers; use `addr()`, `map_addr`, `with_addr`, `byte_add`. If you believe you need `expose_provenance`, write the justification in DESIGN.md first.
* **No allocation inside `GlobalAlloc::alloc/dealloc/realloc`** (including `format!`, `println!`, `Vec`, `Box`, `String`, thread-locals with lazy init). Instrumentation uses `static` atomics only.
* **No `clone()` / `Box` to dodge a borrow error in M1–M3.** If the borrow checker rejects the safe-looking version, write a comment explaining *which rule* it protects before you reach for `unsafe`.
* **Forbidden shortcuts:**

| Shortcut | Why not |
|---|---|
| `Vec<u8>` as the arena's storage with `Vec::as_mut_ptr` in M1 | A `Vec<u8>` has alignment 1; you would hand out misaligned `&mut u64`. Allocate the chunk with `std::alloc::alloc(Layout)` yourself. |
| `Vec<Option<T>>` as the *raw* slab | Fine for the safe `Slab` (M2) but M3 is the same API on hand-managed memory: that is the learning. |
| `std::alloc::System` for every request in the global allocator | System is only the *fallback* (huge or over-aligned requests, or buffer exhaustion). The classes must serve small requests from your own memory. |
| `#[derive(Clone, Copy)]` on `Key` containing a raw pointer | Keys are indices + generation, never pointers, so a stale key is detectable rather than dangling. |
| `std::mem::transmute` between `*mut u8` and `*mut T` | `cast::<T>()` exists, preserves provenance, and is checked by the type system. |

## Concept labs (do these BEFORE the milestone that needs them)

Type each lab into `labs/`; prediction first.

### Lab A — layout and padding (before M1)

```rust
use std::alloc::Layout;
use std::mem::{align_of, size_of};
struct A { a: u8, b: u32, c: u8 }
#[repr(C)] struct B { a: u8, b: u32, c: u8 }
fn main() {
    println!("A  size={} align={}", size_of::<A>(), align_of::<A>());
    println!("B  size={} align={}", size_of::<B>(), align_of::<B>());
    println!("u128 align={}", align_of::<u128>());
    let l = Layout::new::<[u16; 5]>();
    println!("[u16;5] size={} align={}", l.size(), l.align());
    println!("{}", Layout::from_size_align(8, 3).is_err());
    println!("pad_to_align: {}", Layout::from_size_align(5, 4).unwrap().pad_to_align().size());
    println!("ZST: {}", size_of::<()>());
    println!("mask: {:#x}", 0x1001usize & !0xFusize);
}
```

**Predict** every line (write them down). **Run.** (Observed here, 64-bit macOS/aarch64: 8/4, 12/4, 16, 10/2, `true`, 8, 0, `0x1000`; `u128` alignment is 16 on current compilers but was 8 on older ones, so never hard-code it.)
**Explain:** why does `repr(Rust)` reorder fields and `repr(C)` not? What does `!0xF` look like in binary, and what does `x & !0xF` compute? *Derive* (on paper) a formula that rounds an address **up** to a power-of-two alignment; state the precondition on `align` and what the formula does if `align` is not a power of two. `Layout::from_size_align(8, 3)` returns `Err` for a reason related to that precondition.

### Lab B — mutating through `&self` (before M1)

```rust
struct Bump { next: usize }
impl Bump {
    fn take(&self, n: usize) -> usize { let at = self.next; self.next += n; at }
}
fn main() { let b = Bump { next: 0 }; b.take(8); }
```

**Predict:** error code. **Run.** **E0594** ("cannot assign to `self.next`, which is behind a `&` reference").
Fix it **two ways**: (a) change the field to `Cell<usize>`, (b) change the receiver to `&mut self`. Keep both versions. **Explain:** an arena's `alloc` must take `&self` (see Lab C for why `&mut self` is not an option), so the bump offset needs interior mutability. Which of `Cell`, `RefCell`, `AtomicUsize` is the right tool for a *single-threaded* arena, and what does your choice make `Bump` automatically: `Send`? `Sync`?

### Lab C — two `&mut` at once (before M1)

```rust
fn main() {
    let mut slots = [1, 2, 3];
    let a = &mut slots[0];
    let b = &mut slots[1];
    *a += 1;
    *b += 1;
}
```

**Predict:** error code. **Run.** **E0499.** Fix it **two ways** without `unsafe`: `split_at_mut`, and `iter_mut()` + two `next()` calls.
**Explain:** the borrow checker does not track *which* index you used (the error names `slots[_]`): to it, both borrows are "some element of `slots`", so it must assume they may overlap. Both fixes work by *proving disjointness to the type system* (one safe-library function contains the `unsafe` that does it). Your arena's `alloc(&self) -> &mut T` has to prove the same thing about disjoint byte ranges by hand. Write down, in one sentence, the invariant that makes returning many `&mut T` from one `&Bump` sound (hint: no byte range is ever handed out twice until `reset(&mut self)`), and why `reset` must take `&mut self`.

### Lab D — assignment, `ptr::write`, `drop_in_place` (before M2)

```rust
use std::mem::ManuallyDrop;
use std::ptr;
use std::cell::Cell;
thread_local! { static DROPS: Cell<u32> = const { Cell::new(0) }; }
struct Noisy(&'static str);
impl Drop for Noisy {
    fn drop(&mut self) { DROPS.with(|d| d.set(d.get() + 1)); println!("drop {}", self.0); }
}
fn main() {
    let mut slot = Noisy("first");
    slot = Noisy("second");                              // (1)
    println!("after assign: {}", DROPS.get());
    let mut raw = ManuallyDrop::new(Noisy("raw-a"));
    unsafe { ptr::write(&mut *raw, Noisy("raw-b")); }    // (2)
    println!("after ptr::write: {}", DROPS.get());
    unsafe { ptr::drop_in_place(&mut *raw); }            // (3)
    println!("after drop_in_place: {}", DROPS.get());
    let _ = &slot;
}
```

**Predict** the full output including which names are dropped and which are *never* dropped. **Run.** (A "value assigned is never read" warning is expected.)
**Explain:** assignment drops the old value; `ptr::write` does not, so overwriting a live value with it **leaks** `raw-a` (safe, but a bug in a slab); `drop_in_place` runs the destructor but leaves the memory; afterwards the slot is logically uninitialised again.
Draw the three states of a slab slot (vacant, occupied, being-removed) and name which of these three operations moves between them.

### Lab E — "is it initialised?" (before M3)

```rust
fn main() {
    let x: u32;
    if std::env::args().count() > 5 { x = 1; }
    println!("{x}");
}
```

**Predict:** code. **Run.** **E0381.** Fix it **two ways**: (a) make all paths initialise it, (b) store it in a `MaybeUninit<u32>`, `write` it, and `assume_init` it inside `unsafe`.
**Explain:** the compiler tracks initialisation statically for locals; `MaybeUninit` moves that obligation to *you* for memory it cannot see through. In (b), write the `# Safety`-style sentence that justifies `assume_init`. Now change (b) so `write` is only on one branch and describe (don't run) what `assume_init` would mean.

## Requirements

### Part 1 — `Bump` arena

**R1.** `Bump::with_capacity(bytes: usize) -> Bump` allocates one chunk via `std::alloc::alloc` with alignment ≥ 16 (store the `Layout`; `Drop` frees it). Panics via `handle_alloc_error` on OOM.
**R2.** `fn alloc<T>(&self, value: T) -> &mut T` (panics or calls `handle_alloc_error` when full: decide and document) and its fallible sibling `try_alloc<T>(&self, T) -> Result<&mut T, T>` (returns the value if full; why must it return it?). Respects `align_of::<T>()`; zero-sized `T` consume no bytes.
**R3.** `fn alloc_slice_copy<T: Copy>(&self, &[T]) -> &mut [T]`, `fn alloc_str(&self, &str) -> &mut str`, and `fn alloc_from_iter<T, I: ExactSizeIterator<Item=T>>(&self, I) -> &mut [T]` (what if the iterator panics halfway? what if its `len()` lies?).
**R4.** `fn reset(&mut self)`; `fn used(&self) -> usize`; `fn remaining(&self) -> usize`.
**R5.** *Drop policy* (choose and document): (a) never runs destructors (document it loudly; restrict `alloc` to `T: Copy` or add `alloc_leaky`), or (b) keeps a drop list and runs destructors in reverse allocation order on `reset`/`Drop`. v1 = (a); v2 = (b) is stretch goal 1.

### Part 2 — `Slab<T>` with generational keys

**R6.** `#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] pub struct Key { index: u32, generation: u32 }` (private fields). `insert(&mut self, T) -> Key`, `get(&self, Key) -> Option<&T>`, `get_mut`, `remove(&mut self, Key) -> Option<T>`, `len`, `iter() -> impl Iterator<Item=(Key, &T)>`, `retain(|Key, &mut T| -> bool)`.
**R7.** A **stale key** (removed, or removed-then-slot-reused) returns `None` from `get`/`remove`; it never returns the new occupant. Generation overflow policy documented (wrap vs retire slot).
**R8.** Vacant slots form an intrusive free list (indices, not pointers). `insert` after `remove` reuses the most recently freed slot.
**R9.** Two implementations behind one test-suite via a trait or macro: `SafeSlab<T>` (`Vec<Entry<T>>`, no `unsafe`) and `RawSlab<T>` (`NonNull<Slot<T>>`, manual `Layout::array`, manual growth by `realloc`, `MaybeUninit<T>` slots). Both must pass identical tests.

### Part 3 — `SizeClassAlloc` (`GlobalAlloc`)

**R10.** `pub struct SizeClassAlloc<const BYTES: usize>` with `const fn new()`. Backing store: an `UnsafeCell<[u8; BYTES]>` inside the struct, wrapped in a small private struct that carries `#[repr(align(4096))]` (`repr(align)` applies to your own types, not to a field or to `UnsafeCell`; the 4096 base alignment is what makes class-aligned carving correct), so tests can make small local instances — `static` instances work because `new` is `const`.
**R11.** Size classes `16, 32, 64, 128, 256, 512, 1024, 2048` bytes. A request whose `Layout.size().max(align)` fits a class is served from that class; each class has a singly linked **free list stored inside the freed blocks** (first word = next pointer). When a free list is empty, **carve** a fresh block from the unused tail of the buffer (bump).
**R12.** A request whose `max(size, align)` exceeds 2048, or any request made after the buffer is exhausted, **falls back to `System`**. (Decide how you make a class-`N` block satisfy any `align <= N`; carving blocks at multiples of their own class size is one way, and it has a cost you should measure.) `dealloc` decides which side owns a pointer by an **address-range check** against the buffer (use `addr()` comparisons only; no deref).
**R13.** `alloc_zeroed` zeroes only what it must (a recycled block is dirty; a freshly carved one may or may not be, depending on your static initialiser; reason about it). `realloc` returns the same pointer when old and new request map to the same class, otherwise allocates/copies/frees.
**R14.** Thread safety: a spin lock you write from `AtomicBool` (`compare_exchange_weak` acquire/`store` release) guards the free lists and bump pointer. Document why `Ordering::Acquire`/`Release` is enough and what `Relaxed` would break.
**R15.** Instrumentation via static atomics (no allocation): `allocs`, `deallocs`, `bytes_live`, `bytes_peak`, per-class hits, `fallbacks`. `stats() -> Stats` (a plain `Copy` struct).
**R16.** `examples/demo.rs` installs it with `#[global_allocator]` and prints, for a workload (build a `HashMap<String, Vec<u32>>` of 10 000 entries, then drop it): `stats()` snapshots taken *before the workload*, *after building* and *after dropping*, and the *leak check* on **deltas**: `(allocs_after_drop - allocs_before) == (deallocs_after_drop - deallocs_before)` and `bytes_live_after_drop == bytes_live_before`. Do **not** assert absolute zero: the Rust runtime allocates before `main` and `println!` lazily allocates stdout's buffer (1 KiB, one allocation) and never frees it. That means the first `println!` must happen *before* your "before" snapshot (or print everything at the end from saved snapshots), otherwise your own delta check fails by exactly that buffer. Decide what `bytes_live` counts (the requested `Layout::size()` is the choice that keeps `dealloc` and same-class `realloc` consistent) and document it. Find out how many bytes `bytes_live` already shows at the top of `main` and say what they are in DESIGN.md.

Example output shape:

```text
$ cargo run --release --example demo
before: allocs=<small, nonzero> bytes_live=<small>
after build: +20013 allocs, bytes_live +1_076_824, peak=1_400_656, fallbacks=9
after drop: +20013 deallocs, bytes_live delta=0
class hits: 16=20001 64=2 256=1 ... fallbacks=9     (illustrative numbers, yours will differ; fallbacks come from the HashMap's table growing past 2 KiB, so expect roughly 8-10, not 0 and not thousands)
```

## Milestones

| # | Milestone | Done when | Think first (DESIGN.md) | Checkpoint question |
|---|---|---|---|---|
| M1 | `Bump` (R1–R5), Labs A–C | tests for alignment of `u8,u64,u128,[u8;3]` interleaved; `reset` reuse; ZST test; exhaustion test | What is the *type* of the bump cursor and who owns it? Where is the invariant "bytes below `cursor` are handed out, bytes above are free" stored? | Why can `reset` take `&mut self` but `alloc` cannot? What would `alloc(&mut self)` do to a caller wanting two live allocations? |
| M2 | `SafeSlab` (R6–R8), Lab D | stale-key, reuse-LIFO, `retain`, iteration-order tests | What are the states of a slot and what data does each carry? Why does the free list reuse the slot's own storage? | Why must a *remove* bump the generation, not an *insert*? Show the ABA bug if you bump on insert only. |
| M3 | `RawSlab` (R9), Lab E | `SafeSlab`'s whole test suite passes against `RawSlab`; counting-drop test: exactly one drop per live value, none for vacant | Where do you store the generation and the free-list link for a vacant slot when `T` occupies the same bytes? (union vs enum vs side-array.) | Walk through `remove` and say, at each line, which bytes are initialised. What does `Drop for RawSlab` iterate over? |
| M4 | `SizeClassAlloc` single-threaded (R10–R13) on a **local** instance | class selection tests; reuse test (free then alloc returns same address); fallback tests; `realloc` same-class test | How do you map a `Layout` to a class index in O(1) without a loop? What is stored in a free block and what does that require of the minimum class size? | Why is it sound to write a `*mut Block` into memory the caller just freed? And why is it *unsound* if the caller `dealloc`s with a smaller `Layout` than they allocated? |
| M5 | Spin lock + stats + `#[global_allocator]` (R14–R16) | demo runs; leak check passes; multi-threaded stress on a local instance (8 threads × 100 000 alloc/free of random sizes, hand-written PRNG) with `bytes_live == 0` at end | What must the lock protect? Can `stats()` read the counters without the lock? What is the lock's progress guarantee? | Why would `println!` inside `alloc` be a bug even if it appeared to work? |
| M6 | Miri + hardening | all acceptance criteria | Which of your `unsafe` blocks has the weakest justification? Rewrite it or its API until it has a strong one. | Pick one UB you *deliberately* introduce (e.g. return a pointer aligned by offset not address); what does Miri print and which line does it blame? |

## Implementation guidance

### Suggested layout (signatures only)

```rust
// src/bump.rs
pub struct Bump { base: NonNull<u8>, layout: Layout, cursor: Cell<usize> /* offset or address: decide */ }
impl Bump {
    pub fn with_capacity(bytes: usize) -> Bump;
    pub fn alloc<T>(&self, value: T) -> &mut T;
    pub fn try_alloc<T>(&self, value: T) -> Result<&mut T, T>;
    pub fn reset(&mut self);
}
// src/slab.rs
pub struct Key { index: u32, generation: u32 }
pub struct SafeSlab<T> { entries: Vec<Entry<T>>, free_head: Option<u32>, len: usize }
enum Entry<T> { Occupied { generation: u32, value: T }, Vacant { generation: u32, next_free: Option<u32> } }
pub struct RawSlab<T> { ptr: NonNull<Slot<T>>, cap: usize, len: usize, free_head: u32 }
// src/sizeclass.rs
pub struct SizeClassAlloc<const BYTES: usize> { heap: UnsafeCell<Heap<BYTES>>, lock: AtomicBool, /* free heads, cursor */ }
unsafe impl<const BYTES: usize> Sync for SizeClassAlloc<BYTES> {}
unsafe impl<const BYTES: usize> GlobalAlloc for SizeClassAlloc<BYTES> { /* alloc, dealloc, alloc_zeroed, realloc */ }
```

### Decisions you must make and justify

1. **Bump cursor as offset or address?** An *offset* from `base` is easy to bound-check but rounding it up is only correct if `base` is aligned to the maximum alignment you accept (so you cap `align` or over-align the chunk). An *address* rounds correctly always but needs `ptr.with_addr(..)` to rebuild a pointer with the chunk's provenance. Pick, list the failure mode of the other, and test it with `align = 64` and a deliberately misaligned base. (Note for Miri: with `-Zmiri-symbolic-alignment-check`, handing out an align-64 `&mut` from a chunk whose *allocation* is only 16-aligned is reported as UB even when the address happens to be right. Either over-align the chunk (R1 says "alignment ≥ 16", so choose a larger one or cap the supported `align`), or run that one test without the flag.)
2. **Slab slot representation (RawSlab).** (a) `enum Slot<T> { Occupied(T), Vacant(next) }` (safe, can be niche-optimised, but then what is `MaybeUninit` doing?), (b) `struct Slot<T> { generation: u32, state: u8, data: MaybeUninit<T> }` + a union for the free link, (c) separate `Vec<u32>` generations + `MaybeUninit<T>` array. Compare size for `T = u8`, `u64`, `String`, and growth/realloc complexity.
3. **Growth.** Doubling vs `1.5×` vs fixed chunks. With `realloc` the slots *move*: what does that do to outstanding `&T` references? (Why is the answer "nothing" for a safe API and what in the signature of `get` guarantees it?) Observe `Vec`'s capacity sequence for `u64` and for `()` before choosing.
4. **Class mapping.** A `match` ladder, a table, or `leading_zeros` of `(size - 1)`. Which has no branch and why do you still need a bounds check?
5. **Where the free list lives under concurrency.** One lock for everything vs one lock per class. What does your stress test say, and what does the demo's single-thread cost look like?
6. **Fallback ownership.** Range check by address vs tagging blocks with a header. A header costs memory and breaks alignment; a range check costs one comparison. What breaks the range check? (hint: a `System` pointer that happens to lie inside your buffer can't, why not?)

### Common compiler errors you WILL hit

| Error | Why the compiler is right | Shape of the fix |
|---|---|---|
| **E0594 / E0596** assigning or borrowing mutably through `&self` | See Lab B | `Cell`/`UnsafeCell` for the cursor |
| **E0499** from calling `bump.alloc(..)` twice while the first `&mut` is live, *if* you wrote `&mut self` | Exactly what the lab shows | Take `&self`; make the safety argument yourself |
| **E0133** call to unsafe function / deref of raw pointer without `unsafe` block | Unsafe operations must be visibly marked; in edition 2024 this also applies *inside* an `unsafe fn` body (lint `unsafe_op_in_unsafe_fn`) | Smallest possible `unsafe { }` with a `SAFETY:` comment |
| **E0277** `*mut T` / `UnsafeCell<..>` "cannot be shared between threads safely" on a `static` | `static` requires `Sync`; raw pointers and `UnsafeCell` are not | `unsafe impl Sync for X {}` **plus** the proof in a comment (the lock guards all access) |
| **E0015** non-const function in `const fn new()` / `static` initialiser | Statics are built at compile time | Use only `const fn`: `AtomicBool::new`, `UnsafeCell::new`, `[0; N]`, `ptr::null_mut()` |
| **E0308** `*mut u8` vs `*mut T`, `NonNull<u8>` vs `NonNull<T>` | Pointer types are distinct types | `.cast::<T>()` |
| **E0382** use of moved value in `try_alloc` after you `ptr::write` it | `write` moved the value; if you needed it for the error path you must decide *before* writing | Check capacity first, then move into the slot, never both |
| *runtime*: stack overflow / hang in the demo | You allocated (or printed) inside `alloc` | Remove it; counters are atomics only |

### Hints

<details><summary>Hint 1 (nudge): `Bump::alloc` in five steps</summary>

Write the five steps as comments before any code: (1) read the cursor, (2) round **up** to `align_of::<T>()`, (3) add `size_of::<T>()` with overflow checking, (4) compare with the end, (5) publish the new cursor and write the value. Which of these can be done in safe code? Only one place needs `unsafe`. Which one?
</details>

<details><summary>Hint 2 (concept pointer): checked arithmetic</summary>

`usize::checked_add` and `checked_next_multiple_of`-style reasoning (note: `next_multiple_of` exists on unsigned integers but not as a *power-of-two* mask; prefer the mask form from Lab A, and `debug_assert!(align.is_power_of_two())`). Why can `size + align - 1` overflow near `usize::MAX`, and does that matter for a buffer of at most `isize::MAX` bytes (the limit `Layout` itself enforces)?
</details>

<details><summary>Hint 3 (concept pointer): slab slot states</summary>

Write a table with columns *state / generation / `data` initialised? / free-link meaningful?*. `insert` takes you Vacant → Occupied and must `ptr::write` (not assign). `remove` takes you Occupied → Vacant and must `ptr::read` the value *out* (so it is not dropped twice) before bumping the generation. `Drop for RawSlab<T>` must visit only Occupied slots and call `drop_in_place`, then free the buffer with the **same `Layout`** it was allocated with.
</details>

<details><summary>Hint 4 (concept pointer): growth with `realloc`</summary>

`Layout::array::<Slot<T>>(n)` returns a `Result` (why can it fail?). `std::alloc::realloc(ptr, old_layout, new_size)` takes the *old* layout and the new size in bytes; its result may be a different address, and the old pointer is invalid after success. If it returns null the **old block is still valid**. If `size_of::<Slot<T>>() == 0` (possible only if you keep generations in a side array) do you even allocate? With generations inside `Slot`, it is never zero: check your own layout.
</details>

<details><summary>Hint 5 (shape of solution): free-block links</summary>

A freed block of at least `size_of::<*mut u8>()` bytes and `align_of::<*mut u8>()` alignment can store the next pointer as its first word: `ptr.cast::<*mut u8>().write(next)`. This is why the smallest class is 16, not 1 or 8. Pop is the mirror image: read the first word, make it the new head. Both are `unsafe` with the *same* precondition: the block is currently owned by the allocator.
</details>

<details><summary>Hint 6 (shape of solution): lock guard</summary>

Wrap the `AtomicBool` in a private `Guard<'a>` whose `Drop` releases, and whose `Deref/DerefMut` gives access to the mutable allocator state inside an `UnsafeCell`. Then every method of `GlobalAlloc` is "take guard; do safe-looking work on `&mut State`". The `unsafe` is concentrated in *two* places (`Guard::deref_mut`, `unsafe impl Sync`) instead of scattered.
</details>

### Running Miri

Miri is not part of the stable toolchain's default components: `rustup toolchain install nightly --component miri`, then `cargo +nightly miri test`. Useful flags
(`MIRIFLAGS`): `-Zmiri-strict-provenance` (rejects int→pointer casts), `-Zmiri-symbolic-alignment-check` (catches alignment that is only right by luck of the allocator),
`-Zmiri-backtrace=full`. Run the *local-instance* unit tests under Miri; guard the heavy stress test with `#[cfg(miri)]` to shrink iteration counts (Miri is ~100× slower). The `#[global_allocator]` integration test (every `Box`/`Vec` in the test harness goes through your allocator) is likely to fail under Miri's default Stacked Borrows even when the local-instance tests pass: the pointer a `Box` hands to `dealloc` is a protected, size-limited reference, and your free-list link write (first word of the freed block) and later re-issue of that block interact badly with it. Run it with `-Zmiri-tree-borrows`, or skip it under `#[cfg(miri)]`, and explain in DESIGN.md which you did and what the difference between the two models is.

## Acceptance criteria

* `cargo test` green; `cargo clippy --all-targets -- -D warnings` clean (with `undocumented_unsafe_blocks` on); `cargo doc` has no warnings and every `unsafe fn` shows a `# Safety` section.
* **Miri** (`cargo +nightly miri test`, flags above): all `bump`, `slab`, and local `SizeClassAlloc` tests pass (default Stacked Borrows; the over-aligned-chunk test per the note in Decision 1). If you cannot run Miri, the build is **not done**: instead install it or run on CI.
* `bump`: allocations of mixed types are aligned (`ptr.addr() % align == 0` asserted for every allocation in a randomized sequence, 10 000 steps); no two returned ranges overlap (assert on address intervals); `reset` then re-allocation returns the original first address.
* `slab`: counting-drop test: after inserts/removes/`retain`/drop, `created == dropped` and a value is never dropped while its key is live; stale-key test across 1 000 insert/remove cycles on one slot; `RawSlab` and `SafeSlab` agree under a randomized op sequence (use a hand-written xorshift PRNG; no `rand`).
* `SizeClassAlloc`: for every class, `alloc; dealloc; alloc` returns the same address; `alloc(Layout::from_size_align(24, 8))` and `(32, 32)` land in class 32 and 32 respectively; requests of `(4096, 4096)` and `(1, 8192)` take the fallback and `dealloc` frees them via `System` (count `fallbacks`); exhausting a 64 KiB buffer triggers fallback, not failure.
* **Leak/accounting:** in `demo`, the workload's alloc/dealloc *deltas* are equal and `bytes_live` returns to its pre-workload value; the multi-threaded stress test (run on a **local** `SizeClassAlloc` instance by calling the `GlobalAlloc` methods directly, so nothing else allocates through it) ends with `bytes_live == 0`.
* **Performance sanity (release):** 1 M `Box::new(u64)`/drop pairs through `SizeClassAlloc` is not more than 3× slower than `System`. If it is, report why (the spin lock? the stats counters?), do not hide it.
* `size_of::<Key>() == 8`, `size_of::<Option<Key>>()` printed and explained in DESIGN.md (stretch goal 3 gets it to 8).

## Reflection (write in DESIGN.md)

1. State, for `GlobalAlloc::dealloc`, every precondition the *caller* must satisfy and the *implementor* must tolerate. What happens, concretely in your allocator, if `Layout` differs from the one used in `alloc`?
2. Why is a `Bump` that returns `&mut T` from `&self` sound, but a version that returns `&mut T` from a `&self` *and then lets you `reset` through `&self`* not? Write the smallest program that would exhibit the UB.
3. Explain "provenance" with the specific example of a pointer you computed from an address vs one derived from `base`. Which of your operations preserve provenance?
4. **What would break if you changed** the slab's `remove` to bump the generation at *insert* time instead? Give a three-step interleaving of calls that returns the wrong value.
5. Why does `ptr::read` out of a slot *require* that you then treat the slot as uninitialised? What does Rust's type system do for `Option::take` that you must do manually here?
6. Why can't the `GlobalAlloc` use `std::sync::Mutex`-protected `Vec`s, and what *would* work (even on current std where `Mutex::new` is `const`)? Name two distinct hazards.
7. **How would this look in your first language and why is the Rust version different?** (C: `malloc`/`free` with no layout on free; C++: `std::pmr` arenas and `placement new`; GC languages: none of this is exposed.) What does passing `Layout` to `dealloc` buy the allocator?
8. Miri passed. List two real bugs it *cannot* find in this project.

## Stretch goals

1. **Drop-aware arena:** keep a drop list *inside* the arena (allocated from it), run destructors in reverse order on `reset`/`Drop`, and make it panic-safe if a destructor panics. Preview of [Module 11](../modules/11-unsafe-and-internals/README.md)'s panic-safety lessons and `ptr::drop_in_place` on slices.
2. **Typed arena with `Drop` and a lifetime brand** (`Arena<'brand>`) so that references from one arena cannot be used with another (preview of Module 12's PhantomData/variance and `for<'a>` tricks).
3. **Niche the key:** store `generation` as `NonZeroU32` so `Option<Key>` is 8 bytes; discuss overflow and retiring slots.
4. **Per-thread caches** (`#[thread_local]`-free: `thread_local!` with `const` init that does not allocate); measure contention vs the single lock.
5. **Coalescing / buddy allocator** for the >2 KiB range; write a fragmentation report.
6. **Allocator-aware `RawSlab<T, A: Allocator>`** on nightly's `allocator_api` (feature-gated, optional), or a `Box`-like `ArenaBox<'a, T>` that runs `Drop` but not `dealloc`.

## Further reading

* The Rustonomicon: "Data Layout", "Working with Uninitialized Memory", "Implementing Vec" (the allocation and growth chapters), "Exception Safety", "Aliasing".
* `std::alloc` module docs: `GlobalAlloc` safety contract, `Layout`; `std::ptr` module docs on **provenance** and the strict-provenance APIs (`addr`, `with_addr`, `map_addr`); `std::mem::MaybeUninit` docs.
* The Miri README (flags: `-Zmiri-strict-provenance`, `-Zmiri-symbolic-alignment-check`).
* Mara Bos, *Rust Atomics and Locks*, ch. 4 "Building Our Own Spin Lock" (Acquire/Release).
* The Rust Book, "Advanced Features" chapter, section "Unsafe Rust".
