# Module 08 Project — `lru`: an LRU cache, built twice

**Time budget:** about 6–8 hours spread over days 3–12 (milestones M1–M5 in the README day plan).
**Deliverable:** a library crate `lru` (std only) with tests, a short `DESIGN.md`, and a tiny
benchmark binary.

## Why this project

An LRU (least-recently-used) cache is the classic interview and production data structure: a hash
map for O(1) lookup, plus a doubly linked list that orders entries by recency, so the oldest entry
can be evicted in O(1). It needs everything in this module. There are shared nodes and back
pointers (`Rc`/`Weak`/`RefCell`), the same design redone with an arena and indices,
interior mutability for statistics behind `&self`, `Cow` for key normalization, `OnceLock` for
global defaults, observers for eviction events, and careful `Drop`. Building it **twice** and
measuring is the lesson. You'll *feel* why the arena version is what production code uses.

```text
         HashMap<K, handle>                       recency list (most recent at head)
   +-----------+-----------+
   | "a" -> h1 | "c" -> h3 |        head -> [c] <-> [a] <-> [b] <- tail
   | "b" -> h2 |           |                             evict from tail when full
   +-----------+-----------+
   handle = Rc<RefCell<Node>> (v1)  or  u32 index into Vec<Slot> (v2)
```

## Requirements

### Common API (both versions implement this trait)

```rust
pub trait Cache<K, V> {
    /// Inserts or updates; marks the key most-recently used. Returns the evicted (K, V), if any.
    fn put(&mut self, key: K, value: V) -> Option<(K, V)>;
    /// Returns the value and marks the key most-recently used.
    fn get(&mut self, key: &K) -> Option<&V>;   // v1 may return a clone or a guard; see notes
    /// Looks without touching recency.
    fn peek(&self, key: &K) -> Option<&V>;      // same note
    fn remove(&mut self, key: &K) -> Option<V>;
    fn len(&self) -> usize;
    fn capacity(&self) -> usize;
    /// Keys from most- to least-recently used.
    fn keys_mru(&self) -> Vec<K>;
}
```

You may adjust the return types for v1, because `Rc<RefCell<..>>` can't hand out a plain `&V`.
Document what you chose and why (that friction is part of the lesson). Suggested: v1 returns
`Option<V>` where `V: Clone`, or `Option<Ref<'_, V>>`.

### v1 — `RcLru<K, V>`: `HashMap<K, Rc<RefCell<Node>>>` + doubly linked list

* `next` links strong (`Rc`), `prev` links `Weak`, so there are no reference cycles.
* O(1) `put`/`get`/`remove`/evict.
* An iterative `Drop` (or prove with a test that the default doesn't overflow at 1,000,000
  entries; it will, so write the `Drop`).
* No leaks: a test holds a `Weak` to a node, drops the cache, and asserts `upgrade()` is `None`.

### v2 — `ArenaLru<K, V>`: `HashMap<K, u32>` + `Vec<Slot<K, V>>` with index links

* `Slot { key, value, prev: Option<u32>, next: Option<u32> }` (or sentinel indices).
* A **free list** so evicted or removed slots are reused, with no growth after reaching capacity.
* `get` returns a plain `Option<&V>`, and the whole thing is `Send` if `K` and `V` are.
* No `Rc`, `RefCell`, or `unsafe`.

### Shared features (implement once, use in both)

1. **Stats behind `&self`:** `hits()`, `misses()`, `evictions()` using `Cell<u64>`, and they must
   update even from `peek(&self)`. Explain in `DESIGN.md` why `Cell` and not `RefCell`.
2. **Key normalization with `Cow`:** a `StringKeyCache<V>` wrapper whose keys are `String`, where
   lookups normalize (trim + ASCII lowercase) via `fn normalize(s: &str) -> Cow<'_, str>` that
   **does not allocate** for already-normal keys. Prove it with a test that counts allocations: a
   counting `#[global_allocator]` in a test binary, or at minimum assert `Cow::Borrowed`.
3. **Global defaults with `OnceLock`:** `pub fn default_capacity() -> usize` read once from the
   `LRU_CAPACITY` environment variable (falling back to 128), and `Cache::with_default_capacity()`.
4. **Eviction listeners with `Weak`:** `on_evict(&self, listener: &Rc<dyn EvictListener<K, V>>)`.
   The cache holds listeners weakly, prunes dead ones, and never holds a `RefCell` guard while
   calling a listener. A listener that calls back into a *different* cache must not panic.
5. **Drop logging (tests only):** a value type that records drops into a shared log, used to prove
   that evicted values are dropped exactly once, at eviction time, and that the remaining values
   drop when the cache drops.

## Milestones

| # | When | What | Done when |
|---|---|---|---|
| M1 | days 3–4 | `normalize` (Cow), `default_capacity` (OnceLock), the stats struct (Cell), the `Cache` trait, and a naive reference implementation (`Vec<(K, V)>`, O(n)) used as a test oracle | unit tests pass; `normalize("abc")` is `Borrowed` |
| M2 | days 5–6 | v1 skeleton: node type, `push_front`, `unlink`, `move_to_front` on the `Rc<RefCell>` list; drop-logging value type | list unit tests incl. 1M-element drop test |
| M3 | days 7–8 | v1 complete with the HashMap and eviction; eviction listeners with `Weak` | v1 passes the shared test suite |
| M4 | days 9–10 | v2 arena version with free list | v2 passes the same suite; `get` returns `&V` |
| M5 | days 11–12 | benchmark binary + `DESIGN.md` | numbers recorded, design trade-offs written up |

## Acceptance criteria

* **One shared test suite** (a generic `fn suite<C: Cache<String, i32>>(make: impl Fn(usize) -> C)`)
  runs against both versions *and* the naive oracle, with at least: capacity 0 and 1 edge cases,
  update-existing-key doesn't evict, `get` refreshes recency, `peek` doesn't, `remove` then
  re-insert, eviction order over a long random-ish sequence (use a simple LCG, no crates) checked
  against the oracle.
* `cargo clippy --all-targets -- -D warnings` clean, no `unsafe` anywhere.
* Drop tests: every value is dropped exactly once. A million-entry cache drops without stack
  overflow (both versions).
* Leak test for v1 (a `Weak` to a node is dead after the cache is dropped).
* Re-entrancy test: an eviction listener that subscribes another listener while being notified
  doesn't panic.
* `normalize` allocation test passes.
* `DESIGN.md` (about 1 page) covers why `next` is strong and `prev` is weak, what you had to change
  in the API for v1 and why, the free-list design, and your benchmark table.
* **Benchmark** (`src/bin/bench.rs`, run with `--release`): 1,000,000 mixed `put`/`get` operations
  with a 10,000 capacity on both versions, reporting ops/sec with `std::time::Instant`. Expect
  the arena to be noticeably faster. Record the actual ratio and explain it: allocations per
  `put`, refcount traffic, borrow-flag checks, locality.

## Stretch goals

1. **Generational handles:** expose `Handle { index: u32, generation: u32 }` from v2's `put`, plus
   `get_by_handle`, which returns `None` for a stale handle after the slot is reused.
2. **TTL:** entries expire after a `Duration`. Take the clock as a `&dyn Fn() -> Instant` parameter
   so tests can fake time.
3. **`iter()` for v2** returning `impl Iterator<Item = (&K, &V)>` in MRU order (easy with indices,
   painful in v1, so explain why in DESIGN.md).
4. **`Arc` preview:** wrap v2 in `Arc<Mutex<ArenaLru<..>>>` and hammer it from 4 threads with
   `std::thread::scope` (a preview of module 09). Explain why v1 can't do this at all.
5. **Count allocations** in the benchmark with a counting global allocator and report
   allocations per operation for each version.
6. Read *Too Many Lists* chapter 6 and sketch (don't build yet) a v3 with raw pointers. Which
   invariants would you have to uphold by hand? Keep the notes for module 11.
