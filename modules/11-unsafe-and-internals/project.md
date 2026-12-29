# Module 11 Project — `minicoll`: unsafe-backed collections with a C API

Build a small, Miri-clean collections library from raw memory up: a small-vector that lives
inline until it spills to the heap, an O(1) LRU cache built on a hand-written doubly linked
list of `NonNull` nodes, a counting global allocator to *prove* how many allocations your code
performs, and a C-compatible API so the cache can be used from C.

These are the kinds of building blocks inside databases (buffer-pool LRUs), compilers
(small-vectors everywhere) and game engines (allocation tracking). Each one needs a precise
unsafe invariant, so each one practices the whole module.

Create it outside this repo (`cargo new --lib minicoll`) or as a scratch crate. std-only: no
dependencies except optionally `criterion` for the stretch benchmarks.

## Requirements

### R1 — `SmallVec<T, const N: usize>`

- Stores up to `N` elements **inline** (no allocation). On the `N+1`-th push it **spills**: it
  moves all elements to a heap buffer (raw `std::alloc`, *not* `Vec`) and continues growing
  geometrically.
- Representation: your choice, but you must document it with an ASCII diagram and state
  `size_of::<SmallVec<u64, 4>>()` in a test. Suggested: `len: usize` plus
  `enum Data { Inline([MaybeUninit<T>; N]), Heap { ptr: NonNull<T>, cap: usize } }`, or a
  `union` of the two with the capacity field doubling as the discriminant (what the `smallvec`
  crate does).
- API: `new` (const), `push`, `pop`, `insert`, `remove`, `truncate`, `clear`, `len`,
  `capacity`, `spilled() -> bool`, `Deref`/`DerefMut<Target = [T]>`, `IntoIterator` (by value,
  dropping unconsumed elements), `FromIterator`, `Extend`, `Clone`, `Debug`, `PartialEq`.
- `shrink_to_fit` moves the elements back inline when `len <= N`.
- Works with ZSTs and with `N = 0`.

### R2 — `LruCache<K, V>`

- `new(capacity)`, `get(&mut self, &K) -> Option<&V>` (marks as most recently used),
  `get_mut`, `put(K, V) -> Option<V>` (evicts the least recently used entry when full and
  returns the evicted value, or the replaced value if `K` existed), `remove`, `len`,
  `iter()` from most to least recently used, and `peek` (doesn't change recency).
- All operations O(1) average. Use `HashMap<K, NonNull<Node<K, V>>>` plus a doubly linked
  list of heap nodes (`Box::leak`/`Box::from_raw`, or raw `alloc`), with `head`/`tail`
  pointers. **No `Rc<RefCell<..>>`.** The point is to manage aliasing yourself.
- Keys need `K: Hash + Eq`. Storing the key both in the map and the node needs `K: Clone`, or
  (stretch) a single key stored only in the node with the map keyed by a `KeyRef<K>` wrapper
  around `*const K`.
- `Drop` frees every node exactly once. `Send`/`Sync` impls are justified in comments with the
  correct bounds (think about what `&LruCache` allows).
- The `iter()` iterator borrows the cache (`Iter<'a, K, V>` with `PhantomData<&'a (K, V)>`) and
  is `ExactSizeIterator`.

### R3 — `CountingAlloc`: a global allocator that counts

- `struct CountingAlloc;` implementing `unsafe impl GlobalAlloc` by delegating to
  `std::alloc::System` and counting allocations, deallocations, reallocations and current and
  peak bytes in `static` atomics (no `static mut`).
- Installed with `#[global_allocator]` **only in an integration test or example**, not in the
  library itself.
- A helper `fn measure<R>(f: impl FnOnce() -> R) -> (R, Stats)` that snapshots the counters
  before and after.
- Use it to assert allocation behaviour: `SmallVec<u32, 8>` with 8 pushes allocates **0 times**;
  the 9th push allocates exactly once. For `LruCache::put`, measure and document how many
  allocations a fresh insert, an update of an existing key, and an evicting insert perform.
  (Bonus: make the evicting insert reuse the evicted node's memory, so it allocates nothing.)

### R4 — C API for the LRU cache

- Build the crate also as a `cdylib` (`[lib] crate-type = ["rlib", "cdylib"]`).
- Export with `#[unsafe(no_mangle)] pub unsafe extern "C" fn` (and `# Safety` docs):
  `minicoll_lru_new(capacity: usize) -> *mut LruHandle`,
  `minicoll_lru_put(h, key: u64, value: *const c_char) -> c_int`,
  `minicoll_lru_get(h, key: u64) -> *mut c_char` (a newly allocated copy, or NULL),
  `minicoll_string_free(*mut c_char)`, `minicoll_lru_free(h)`.
  `LruHandle` is an opaque type (C sees only a pointer).
- NULL handles and NULL strings are handled gracefully (error code or NULL), never UB.
- No panic may unwind across the boundary: wrap bodies in `std::panic::catch_unwind` and
  return an error code.
- Write the matching `minicoll.h` by hand, plus a tiny `main.c` that uses it. Compile and link
  it with `cc main.c -L target/debug -lminicoll` (on macOS, set `DYLD_LIBRARY_PATH` to run it).

### R5 — Unsafe hygiene

- Crate-level `#![deny(unsafe_op_in_unsafe_fn)]` and
  `#![warn(clippy::undocumented_unsafe_blocks, clippy::multiple_unsafe_ops_per_block)]`.
- Every `unsafe` block has a `// SAFETY:` comment; every `unsafe fn` has `# Safety` docs;
  every type with unsafe invariants documents them in its doc comment.
- `cargo clippy --all-targets -- -D warnings` is clean.

## Milestones (aligned with the README day plan)

| # | When | Deliverable |
|---|---|---|
| M1 | day 5 | `SmallVec` inline-only (`push`/`pop`/`Deref`/`Drop`) + layout test + Miri clean |
| M2 | day 7 | `SmallVec` spilling, `insert`/`remove`/`IntoIterator`/`shrink_to_fit`; panic-safety tests (a `T` whose `Clone` panics; a `Drop` that counts) |
| M3 | day 8 | `LruCache` with linked list + map; eviction; `iter()`; `Drop` |
| M4 | day 9 | `CountingAlloc` + allocation-count tests for R3 |
| M5 | day 9+ | C API + `minicoll.h` + `main.c` running; run all tests under Miri with Stacked *and* Tree Borrows |

## Acceptance criteria

1. `cargo test` passes; `cargo +nightly miri test` passes (FFI-calling tests may be
   `#[cfg_attr(miri, ignore)]`, but the Rust-side logic of the C API functions must be tested
   under Miri by calling them directly from Rust);
   `MIRIFLAGS="-Zmiri-tree-borrows" cargo +nightly miri test` passes too.
2. `cargo clippy --all-targets -- -D warnings` is clean with the R5 lints enabled.
3. Tests cover, at minimum: empty, single-element, exactly-`N`, `N+1` (spill), ZST element type,
   `N = 0`, drop counts (every element dropped exactly once, including after partial
   iteration), a panicking `Clone` during `SmallVec::clone`, LRU eviction order, `put` on an
   existing key, `remove` of head/tail/middle nodes, capacity 1, and `get` updating recency.
4. Allocation tests (R3) assert exact counts for `SmallVec` and document the counts for `LruCache`
   operations.
5. `main.c` builds against your hand-written header, round-trips at least 1000 put/get calls,
   frees everything, and shows no leaks under `leaks --atExit -- ./main` on macOS (or valgrind
   on Linux).
6. Each type's doc comment states its invariants, and a `DESIGN.md` (half a page) explains
   your `SmallVec` representation choice, its size, and the aliasing discipline in the LRU
   (which pointers may exist at the same time as which references).

## Stretch goals

- **`SmallVec` with a union representation**: make `size_of::<SmallVec<u8, 16>>()` equal to
  24 (like `smallvec` with `union` enabled) by reusing the capacity field as the
  inline/heap discriminant.
- **Single key storage in the LRU** via `KeyRef<K>(*const K)` implementing `Borrow`-like
  lookup, removing the `K: Clone` bound.
- **Benchmarks** (module 13 preview): `SmallVec<u32, 8>` vs `Vec<u32>` for 1M "build a vec of
  ≤ 8 items and drop it" iterations; your LRU vs a `HashMap` + `VecDeque` naive LRU. Report
  ns/op and allocation counts from `CountingAlloc`.
- **`#[may_dangle]` on nightly**: add `unsafe impl<#[may_dangle] T, const N: usize> Drop` behind
  a cargo feature and write a test that only compiles with it (a `SmallVec<&'a T>` dropped after
  the `'a` data).
- **Generational slab** `Slab<T>` with `Key { index: u32, generation: u32 }` built on
  `MaybeUninit` slots and a free list, so stale keys are detected instead of aliasing a new value.
- **cbindgen-free header check**: a test that compiles `main.c` with `cc` from a build script or
  an `#[ignore]` test, so the header can't drift from the Rust signatures unnoticed.
