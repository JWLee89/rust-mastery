# Module 05 — Collections, Iterators & Closures

> Prerequisites: modules 02 (ownership, borrowing, slices), 03 (enums, `Option`, `Result`), 04 (errors, tests).
> Toolchain: Rust 1.100, edition 2024. Every size and capacity number below was measured on aarch64 macOS with that toolchain.

## 1. Why this matters

Almost every program you will ever write by hand comes down to the same thing: put data in a container, walk over it, transform it, and look things up. A rate limiter is a `HashMap<Ip, VecDeque<Instant>>`. A scheduler is a `BinaryHeap<Reverse<(Deadline, TaskId)>>`. A log indexer is a `BTreeMap<Timestamp, Vec<Offset>>`. A request pipeline is an iterator chain. A callback registry is a `Vec<Box<dyn FnMut(&Event)>>`. If you know the std collections well (their memory layout, their complexity, and the APIs that save you work), pick the right one without thinking, and write iterator chains and closures fluently, then most of "write a system from requirements" is just plumbing. This module covers the parts of Rust you will type most often, and it shows that the high-level style costs nothing at runtime.

---

## 2. Mental model: intuition first

### 2.1 A `Vec<T>` is three words on the stack and a buffer on the heap

```text
 stack (24 bytes)                     heap (cap * size_of::<T>() bytes)
+------------------+                 +----+----+----+----+----+----+----+----+
| ptr  ------------+---------------> | 10 | 20 | 30 | 40 | 50 | ?? | ?? | ?? |
| cap = 8          |                 +----+----+----+----+----+----+----+----+
| len = 5          |                  \_______ initialized ______/\_ spare __/
+------------------+
```

- `len` is how many slots hold real values. `cap` is how many slots exist.
- `push` writes into slot `len` and bumps `len`. If `len == cap`, it first **reallocates**: it asks the allocator for a bigger buffer, copies everything over, and frees the old one. That is why a `push` can move every element and invalidate every reference into the Vec, and why the borrow checker won't let you hold `&v[0]` across a `v.push(..)`.
- `String` is exactly a `Vec<u8>` plus the promise "these bytes are valid UTF-8". `&[T]` and `&str` are **fat pointers**: `(ptr, len)`, 16 bytes, with no capacity, because a borrowed view can't grow.

### 2.2 An iterator is a cursor you pull from

Picture a conveyor belt that only moves when someone at the far end pulls. `v.iter().map(f).filter(g)` builds the belt: three nested structs, and **no work happens yet**. The consumer at the end (`sum`, `collect`, `for`, `count`...) pulls one item at a time. Each pull goes back through the chain: `filter` asks `map` for an item, `map` asks the slice iterator, gets `&x`, applies `f`, and hands the result to `filter`, which runs `g` and either passes it on or pulls again.

```text
 consumer.sum()  --next()-->  Filter{g}  --next()-->  Map{f}  --next()-->  slice::Iter{ptr,end}
      ^                          |                      |                       |
      +------- Some(y) ----------+------- Some(f(x)) ---+-------- Some(&x) -----+
```

Each element goes all the way through the chain before the next one starts. There are no intermediate `Vec`s.

### 2.3 A closure is an anonymous struct that holds what it captured

```rust
let threshold = 10;
let above = |x: i32| x > threshold;
assert!(above(11));
```

The compiler generates roughly this: a struct with one field, `threshold: &i32`, and an implementation of the `Fn(i32) -> bool` trait whose body is your closure body, with `threshold` replaced by `*self.threshold`. Every closure has its **own unique type**. Calling it is an ordinary (usually inlined) function call, not an indirect call. Closures are only dynamically dispatched if you explicitly put one behind `dyn`.

---

## 3. Core concepts

### 3.1 `Vec<T>`: growth, capacity, and the everyday toolkit

**Growth policy.** When a push finds `len == cap`, `RawVec` grows to `max(2 * cap, len + 1, MIN_NON_ZERO_CAP)`, where the minimum non-zero capacity is 8 for 1-byte elements, 4 for elements up to 1 KiB, and 1 for anything larger. Measured:

```text
Vec<i32> capacities while pushing 100 items: [0, 4, 8, 16, 32, 64, 128]
Vec<u8>  first capacity: 8
Vec<[u8; 2000]> first capacity: 1
String   capacities while pushing 40 chars:  [8, 16, 32, 64]
```

**Why doubling gives amortized O(1).** Push `n` items. The reallocations copy 4 + 8 + 16 + ... + n/2 elements, a geometric series that adds up to less than `n`. So `n` pushes cost fewer than `2n` element moves in total: O(1) per push *on average*, even though one particular push can cost O(n). If the Vec grew by a fixed `+k` instead, the total would be O(n²).

**Control it when you know the size:**

```rust
let n = 1_000;
let mut v: Vec<u64> = Vec::with_capacity(n); // one allocation up front
for i in 0..n as u64 {
    v.push(i * i); // never reallocates
}
assert!(v.capacity() >= n);

v.reserve(500);       // ensure room for 500 MORE (may over-allocate, keeps amortization)
v.reserve_exact(10);  // exactly that much more (use rarely: defeats amortization if repeated)
v.truncate(10);       // drops elements, keeps capacity
v.shrink_to_fit();    // gives memory back (a realloc), capacity becomes ~len
v.clear();            // len = 0, capacity unchanged: reuse the buffer in a loop
```

`clear()` keeps the allocation. That is the standard trick for a hot loop: one scratch `Vec` declared outside the loop and `clear()`ed on every iteration, instead of a fresh `Vec::new()` each time.

**The toolkit (most of it lives on slices `[T]`, and `Vec` gets it through auto-deref):**

| Need | Method | Cost | Notes |
|---|---|---|---|
| append one / many | `push`, `extend`, `extend_from_slice` | amortized O(1) per item | `extend` uses `size_hint` to reserve once |
| remove by index | `remove(i)` / `swap_remove(i)` | O(n) / O(1) | `swap_remove` moves the last element into the hole, so order changes |
| keep matching | `retain(\|x\| ..)`, `retain_mut` | O(n), in place | instead of `filter().collect()` into a new Vec |
| take a range out | `drain(a..b)` | O(n) | returns an iterator; the tail shifts down when it's dropped |
| pull out matches | `extract_if(.., pred)` | O(n) | the "drain where" you always wanted |
| sort | `sort` / `sort_unstable` | O(n log n) | stable (driftsort, may allocate a buffer) vs unstable (ipnsort, in place, usually faster) |
| sort by derived key | `sort_by_key`, `sort_by_cached_key` | | cached: computes each key once (use when keys are expensive, e.g. `to_lowercase`) |
| remove consecutive dups | `dedup`, `dedup_by_key` | O(n) | **only adjacent** duplicates: `[1,1,2,1]` becomes `[1,2,1]`. Sort first for set semantics |
| search sorted | `binary_search(&x)` | O(log n) | `Ok(i)` = found, `Err(i)` = where to insert to stay sorted |
| fixed-size groups | `chunks(n)`, `chunks_exact(n)` | lazy | last chunk may be short / is available via `.remainder()` |
| overlapping views | `windows(n)` | lazy | `[1,2,3,4].windows(2)` yields `[1,2] [2,3] [3,4]` |

```rust
let mut v = vec![5, 3, 8, 3, 1, 8];
v.sort_unstable();                 // [1, 3, 3, 5, 8, 8]
v.dedup();                         // [1, 3, 5, 8]
match v.binary_search(&4) {
    Ok(_) => unreachable!(),
    Err(pos) => v.insert(pos, 4),  // keeps it sorted: [1, 3, 4, 5, 8]
}
v.retain(|&x| x != 5);             // [1, 3, 4, 8]
let front: Vec<i32> = v.drain(..2).collect();
assert_eq!((front, v), (vec![1, 3], vec![4, 8]));

let sums: Vec<i32> = [1, 2, 3, 4, 5].chunks(2).map(|c| c.iter().sum()).collect();
assert_eq!(sums, [3, 7, 5]);
let rising = [1, 2, 2, 5].windows(2).all(|w| w[0] <= w[1]);
assert!(rising);
```

When should you reach for `sort` rather than `sort_unstable`? Only when equal elements must keep their original relative order, for example sorting records by one field after they were already sorted by another. Sorting primitives with `sort` triggers `clippy::stable_sort_primitive` (pedantic), because stability is unobservable for plain integers.

### 3.2 Building `String`s

`String` is a `Vec<u8>`, so everything about capacity carries over. The idioms:

```rust
use std::fmt::Write; // brings `write!` for String into scope

let words = ["alpha", "beta", "gamma"];
let mut out = String::with_capacity(64);
for (i, w) in words.iter().enumerate() {
    if i > 0 {
        out.push_str(", ");
    }
    write!(out, "{i}:{w}").unwrap(); // formats directly into `out`; no temporary String
}
assert_eq!(out, "0:alpha, 1:beta, 2:gamma");
assert_eq!(words.join("-"), "alpha-beta-gamma");
let shout: String = "hi".chars().map(|c| c.to_ascii_uppercase()).collect();
assert_eq!(shout, "HI");
assert_eq!(("héllo".len(), "héllo".chars().count()), (6, 5)); // bytes vs chars!
```

Avoid `s += &format!(..)`. It allocates a temporary `String` on every iteration only to copy it and throw it away. `clippy::format_push_string` (pedantic group) flags it. Writing into the `String` with `write!` costs nothing extra (the `fmt::Write` impl for `String` never fails, so the `unwrap` is fine).

### 3.3 `VecDeque<T>`: a ring buffer

```text
 VecDeque { buf: [ptr, cap=8], head = 6, len = 4 }    logical order: 0 1 2 3
 physical:  +----+----+----+----+----+----+----+----+
            | 2  | 3  |    |    |    |    | 0  | 1  |
            +----+----+----+----+----+----+----+----+
              ^ wraps around                ^ head
```

The elements wrap around the end of the buffer, so pushing or popping at **either end** is O(1). Nothing ever shifts; only `head` and `len` change. Indexing is still O(1) (`buf[(head + i) % cap]`). The cost of this layout is that the elements are not always contiguous: `as_slices()` returns the two halves, and `make_contiguous()` rotates them in place when you need a single `&mut [T]`. Since Rust 1.67 the capacity no longer has to be a power of two.

```rust
use std::collections::VecDeque;
let mut q = VecDeque::with_capacity(4);
q.push_back(1);
q.push_back(2);
q.push_front(0);
assert_eq!(q.as_slices(), (&[0][..], &[1, 2][..])); // wrapped!
assert_eq!(q.pop_front(), Some(0));
q.make_contiguous().sort();
```

Use it for queues (BFS), sliding windows (ex15), undo buffers with a max length, and "recent N" histories. Never use `Vec::remove(0)` as a queue. That is O(n) per pop, and `VecDeque::pop_front` is O(1).

### 3.4 `HashMap<K, V>` and `HashSet<T>`

**Layout: SwissTable.** Since Rust 1.36, std's map is a port of Google's SwissTable (the `hashbrown` crate). It is a single allocation holding the bucket array plus one **control byte** per bucket:

```text
 hash(key) = 64 bits ->  h1 = which group to start probing     h2 = top 7 bits (a "fingerprint")

 control bytes: | 0x80 | h2=0x1A | EMPTY | h2=0x33 | h2=0x1A | EMPTY | ... |   (one group)
 buckets:       |  --  | (k, v)  |  --   | (k, v)  | (k, v)  |  --   | ... |
```

A lookup computes the hash, jumps to a group, and compares `h2` against a whole group of control bytes **at once** with SIMD (16 bytes per group with SSE2; 8 bytes on NEON and the portable fallback). Only buckets whose fingerprint matches get a real `==` key comparison. EMPTY and DELETED control bytes have the high bit set, so "is there any free slot here?" is one more SIMD test. The table grows when it is 7/8 full. The result: lookups touch very few cache lines, and iteration is a linear scan.

**Hashing: SipHash-1-3 with random keys.** `HashMap::new()` uses `RandomState`, which seeds SipHash with random keys (generated once per thread, and incremented for each new `RandomState`). This makes the map resistant to **HashDoS**. An attacker who controls the keys (HTTP headers, JSON object keys) can't precompute a pile of colliding keys that turns your O(1) map into an O(n) list. The costs: SipHash is slower than non-cryptographic hashes for small keys like `u64`, and **iteration order is unspecified and differs between runs**. Never let a test depend on HashMap order (sort the output, or use a `BTreeMap`).

**Custom hashers.** The third type parameter `S: BuildHasher` lets you swap the algorithm: `HashMap<K, V, S>`. When the keys are *not* attacker-controlled (compiler internals, graph node ids, simulations), the crates `rustc-hash` (FxHash, the one rustc itself uses), `foldhash`, and `ahash` are often several times faster for integer keys. Exercises in this course are std-only, so you'll only read about them here. Measure before switching (module 13), and never use a weak hasher on untrusted input.

**The entry API: one lookup instead of two.**

```rust
use std::collections::HashMap;

let text = "the cat the dog the end";
let mut freq: HashMap<&str, usize> = HashMap::new();
for w in text.split_whitespace() {
    *freq.entry(w).or_insert(0) += 1; // hash once; insert 0 if missing; return &mut usize
}
assert_eq!(freq["the"], 3);

let mut groups: HashMap<usize, Vec<&str>> = HashMap::new();
for w in text.split_whitespace() {
    groups.entry(w.len()).or_default().push(w); // Vec::default() == Vec::new()
}

// Full control: match on the Entry enum.
use std::collections::hash_map::Entry;
match freq.entry("cow") {
    Entry::Occupied(mut e) => *e.get_mut() += 1,
    Entry::Vacant(e) => {
        e.insert(1);
    }
}
```

`if !m.contains_key(&k) { m.insert(k, v) }` hashes twice and trips `clippy::map_entry`. Two other details are worth knowing. `or_insert(expensive())` evaluates `expensive()` **even when the key exists**, so use `or_insert_with(|| expensive())` for anything costly. And `entry` needs an *owned* key, so with `HashMap<String, _>` you pay for a `to_string()` even on hits. In a hot path where most lookups hit, `if let Some(v) = m.get_mut(k) { .. } else { m.insert(k.to_owned(), ..) }` can be faster.

**Looking up `String` keys with `&str`.** `get` takes `&Q` where `K: Borrow<Q>`, so `HashMap<String, V>::get("literal")` works without allocating. That's why `Borrow` requires `Hash`/`Eq` to agree between `String` and `str`.

**Two mutable references at once.** `m.get_disjoint_mut([&a, &b])` (stable since 1.86) returns `[Option<&mut V>; 2]` and panics if the keys overlap. It is the safe way to swap two values in a map.

**Key requirements.** `K: Eq + Hash`, and `a == b` must imply `hash(a) == hash(b)`. Deriving both guarantees this. `f64` is neither `Eq` nor `Hash` (NaN != NaN), so it can't be a key directly. Store `x.to_bits()` (a `u64`, after normalizing `-0.0` and NaN if they can occur) or use an ordered-float wrapper. Mutating a key while it is inside the map (through interior mutability) is a logic error: it won't cause UB, but you'll get wrong answers.

`HashSet<T>` is literally `HashMap<T, ()>`. `insert` returns `bool` ("was it new?"), which is the idiomatic way to write "seen before?" (ex05). Sets have `union`, `intersection`, `difference`, and `symmetric_difference` as lazy iterators.

### 3.5 `BTreeMap<K, V>` and `BTreeSet<T>`: ordered

A B-tree stores many keys per node (std uses B = 6, so nodes hold up to 11 keys) in sorted arrays. Compared to a binary tree, that means far fewer pointer hops and much better cache behavior. All operations are O(log n). What you get over a hash map:

- **Sorted iteration**, deterministic and free.
- **Range queries**: `map.range(lo..hi)`, `..=hi`, `lo..`, with any `RangeBounds`.
- **Neighbors**: "largest key <= x" is `map.range(..=x).next_back()`.
- **Min/max**: `first_key_value`, `last_key_value`, `pop_first`, `pop_last` (so a `BTreeSet` also works as a priority queue that supports removing arbitrary elements).
- `split_off(&k)` and `append` for partitioning.

```rust
use std::collections::BTreeMap;
let mut prices: BTreeMap<u32, &str> = BTreeMap::new(); // timestamp -> event
prices.insert(100, "open");
prices.insert(250, "dip");
prices.insert(400, "close");
let window: Vec<_> = prices.range(200..=400).map(|(t, e)| (*t, *e)).collect();
assert_eq!(window, [(250, "dip"), (400, "close")]);
assert_eq!(prices.range(..=300).next_back(), Some((&250, &"dip"))); // floor lookup
assert_eq!(prices.first_key_value(), Some((&100, &"open")));
```

Keys only need `Ord` (no `Hash`). **Choosing:** use a `HashMap` by default for point lookups, and a `BTreeMap` when you need order, ranges, deterministic output, or `Ord`-only keys. For small maps (tens of entries), a sorted `Vec<(K, V)>` with `binary_search`, or even a linear scan, often beats both.

### 3.6 `BinaryHeap<T>`: a max-heap, and `Reverse`

`BinaryHeap` is a complete binary tree stored implicitly in a `Vec` (the children of `i` are at `2i+1` and `2i+2`). `peek` is O(1), `pop` is O(log n), and `push` is O(log n) worst case but O(1) on average. It is a **max**-heap: `pop` returns the greatest element. For a min-heap, wrap the items in `std::cmp::Reverse`, which flips `Ord`:

```rust
use std::cmp::Reverse;
use std::collections::BinaryHeap;

let mut pq = BinaryHeap::new();
pq.push(Reverse((5u64, "e")));   // (priority, payload): tuples compare lexicographically
pq.push(Reverse((1, "a")));
pq.push(Reverse((3, "c")));
let Reverse((d, name)) = pq.pop().unwrap();
assert_eq!((d, name), (1, "a"));  // smallest first
```

Two facts drive the classic algorithms:

1. **No decrease-key.** Dijkstra and A* push a *new* entry when a distance improves, and skip stale entries when they pop out ("lazy deletion": `if d > dist[u] { continue; }`). See ex16.
2. **Top-k smallest/largest in O(n log k):** keep a heap of size `k` holding the *opposite* ordering. For the k largest, keep a min-heap (`Reverse`) and pop whenever its length exceeds `k` (ex06).

`f64` is not `Ord`, so for float priorities use a newtype whose `Ord` impl calls `f64::total_cmp`, or scale to integers.

### 3.7 The `Iterator` trait

```rust
pub trait Iterator {
    type Item;                                   // associated type: ONE item type per iterator
    fn next(&mut self) -> Option<Self::Item>;    // the only required method
    // ... ~75 provided methods: map, filter, fold, collect, ... all built on `next`
}
```

Why an associated type and not `Iterator<T>`? Because a given iterator yields exactly one kind of thing. With a generic parameter, one type could implement `Iterator<u8>` *and* `Iterator<char>`, and every call to `.next()` would need an annotation. The associated type makes `Item` a *function* of the iterator type, so inference just works (more in module 06).

**Laziness is enforced by the type system.** An adapter only returns a new struct. If you forget the consumer, the compiler warns (real output):

```text
warning: unused `Map` that must be used
 --> e4.rs:1:23
  |
1 | pub fn d(v: &[i32]) { v.iter().map(|x| x * 2); }
  |                       ^^^^^^^^^^^^^^^^^^^^^^^
  |
  = note: iterators are lazy and do nothing unless consumed
```

**Adapters** (they take an iterator and return an iterator, all lazy):

| Adapter | Yields | Example |
|---|---|---|
| `map(f)` | `f(x)` | `.map(\|s\| s.len())` |
| `filter(p)` | `x` where `p(&x)` | `.filter(\|x\| **x > 0)` (note `&&i32` from `iter()`) |
| `filter_map(f)` | the `Some` values of `f(x)` | `.filter_map(\|s\| s.parse().ok())` |
| `flat_map(f)` / `flatten` | items of each inner iterable | `.flat_map(\|w\| w.chars())` |
| `enumerate()` | `(index, x)` | |
| `zip(other)` | `(a, b)`, **stops at the shorter** | `a.iter().zip(&b)` |
| `chain(other)` | all of self, then other | |
| `take(n)`, `skip(n)` | first n / all but first n | |
| `take_while(p)`, `skip_while(p)`, `map_while(f)` | prefix-based | stops / starts at first failure |
| `step_by(k)` | every k-th, starting with the first | `(0..10).step_by(3)` -> 0 3 6 9 |
| `scan(state, f)` | running state, can stop early | prefix sums |
| `peekable()` | adds `peek`, `next_if` | tokenizers, run-length encoding |
| `rev()` | reversed (requires `DoubleEndedIterator`) | |
| `inspect(f)` | `x`, after calling `f(&x)` | debugging a chain |
| `copied()` / `cloned()` | `T` from `&T` | prefer `copied` for `Copy` types (`clippy::cloned_instead_of_copied`) |

`windows(n)` and `chunks(n)` are **slice** methods that return iterators. They are not `Iterator` adapters, because overlapping windows need random access to the underlying storage.

**Consumers** (they drive the iterator and produce a value):

| Consumer | Returns | Short-circuits? |
|---|---|---|
| `collect::<B>()` | any `B: FromIterator<Item>` | only for `Result`/`Option` targets |
| `sum`, `product` | `S: Sum<Item>` (also `Option<S>`/`Result<S, E>`) | for Option/Result |
| `fold(init, f)` | the accumulator | no |
| `try_fold(init, f)` | `R: Try` (e.g. `Option`, `Result`) | **yes** |
| `count`, `last`, `nth(n)` | `usize` / `Option` | `nth` stops early |
| `any(p)`, `all(p)` | `bool` | yes |
| `find(p)`, `find_map(f)`, `position(p)` | `Option` | yes |
| `min`, `max`, `min_by_key`, `max_by`, ... | `Option<Item>` | no |
| `partition(p)` | `(B, B)` | no |
| `unzip()` | `(A, B)` from pairs | no |
| `for_each(f)` | `()` | no |

Tie-breaking, verified: for equal keys, `max_by_key` returns the **last** maximum and `min_by_key` returns the **first** minimum. For `[(1,'a'),(3,'b'),(3,'c'),(1,'d')]` keyed on `.0`, `max_by_key` gives `(3,'c')` and `min_by_key` gives `(1,'a')`. That bites people who want the "first index of the max" (ex04 makes you deal with it).

**`collect` and `FromIterator`.** `collect` is generic over its *return* type, so you have to say what you want, either with a binding annotation or a turbofish:

```rust
use std::collections::{BTreeSet, HashMap};
let v: Vec<i32> = (1..=3).collect();
let s = "b a b".split(' ').collect::<BTreeSet<_>>();      // turbofish; `_` = infer element
let m: HashMap<char, usize> = "abc".chars().zip(0..).collect();
let up: String = ['h', 'i'].into_iter().collect();
assert_eq!((v.len(), s.len(), m[&'c'], up.as_str()), (3, 2, 2, "hi"));
```

**Collecting `Result`s: stop at the first error.** `Result<V, E>` implements `FromIterator<Result<T, E>>` whenever `V: FromIterator<T>`. Iteration stops at the first `Err` and returns it. No manual loop needed:

```rust
fn parse_all(s: &str) -> Result<Vec<i32>, std::num::ParseIntError> {
    s.split_whitespace().map(str::parse::<i32>).collect()
}
assert_eq!(parse_all("1 2 3"), Ok(vec![1, 2, 3]));
assert!(parse_all("1 x 3").is_err());

let total: Option<i32> = [Some(1), None, Some(3)].into_iter().sum(); // None: one was missing
assert_eq!(total, None);
let (evens, odds): (Vec<i32>, Vec<i32>) = (1..=6).partition(|x| x % 2 == 0);
assert_eq!((evens, odds), (vec![2, 4, 6], vec![1, 3, 5]));
let checked = [i64::MAX, 1].iter().try_fold(0i64, |acc, &x| acc.checked_add(x));
assert_eq!(checked, None); // overflow detected, stopped early
```

### 3.8 `iter()`, `iter_mut()`, `into_iter()`, and what `for` really does

| Call on `v: Vec<T>` | Item | `v` afterwards | `for` sugar |
|---|---|---|---|
| `v.iter()` | `&T` | usable | `for x in &v` |
| `v.iter_mut()` | `&mut T` | usable | `for x in &mut v` |
| `v.into_iter()` | `T` | **moved** | `for x in v` |

The `for` loop is sugar over the `IntoIterator` trait:

```rust
pub trait IntoIterator {
    type Item;
    type IntoIter: Iterator<Item = Self::Item>;
    fn into_iter(self) -> Self::IntoIter;
}
```

and the compiler rewrites

```rust,ignore
for x in expr {
    body(x);
}
```

into (roughly, following the Reference):

```rust,ignore
{
    let mut iter = IntoIterator::into_iter(expr);
    loop {
        match iter.next() {
            Some(x) => { body(x); }
            None => break,
        }
    }
}
```

So `for x in &v` works because std has `impl<'a, T> IntoIterator for &'a Vec<T>` (yielding `&T`, it just calls `.iter()`), and similarly for `&mut Vec<T>` and `Vec<T>`. Every `Iterator` is also `IntoIterator` (blanket impl returning itself), which is why you can `for` over `v.iter().rev()`. Make your own collections feel native by implementing `IntoIterator` for `&MyType`, `&mut MyType`, and `MyType` (ex11).

Edition notes: since edition 2021, `array.into_iter()` yields values `T` (arrays implement `IntoIterator` by value). In edition **2024**, `Box<[T]>::into_iter()` also yields `T` (before that, method-call syntax went through auto-ref and yielded `&T`). Calling `.into_iter()` on a `&Vec`/`&[T]` just yields references and triggers `clippy::into_iter_on_ref`. Write `.iter()` to say what you mean.

### 3.9 Implementing `Iterator` for your own types

```rust
/// Counts down from `n` to 1.
#[derive(Debug, Clone)]
pub struct Countdown {
    lo: u32, // next value to yield from the back (smallest remaining)
    hi: u32, // next value to yield from the front (largest remaining); empty when lo > hi
}

impl Countdown {
    pub fn new(n: u32) -> Self {
        Countdown { lo: 1, hi: n }
    }
}

impl Iterator for Countdown {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.lo > self.hi {
            return None;
        }
        let out = self.hi;
        self.hi -= 1; // safe: hi >= lo >= 1
        Some(out)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = (self.hi as usize + 1).saturating_sub(self.lo as usize); // no u32 overflow
        (n, Some(n)) // exact -> collect() allocates exactly once
    }
}

impl DoubleEndedIterator for Countdown {
    fn next_back(&mut self) -> Option<u32> {
        if self.lo > self.hi {
            return None;
        }
        let out = self.lo;
        self.lo += 1;
        Some(out)
    }
}

impl ExactSizeIterator for Countdown {}            // .len() from the exact size_hint
impl std::iter::FusedIterator for Countdown {}     // promise: None forever after the first None

assert_eq!(Countdown::new(3).collect::<Vec<_>>(), [3, 2, 1]);
assert_eq!(Countdown::new(3).rev().collect::<Vec<_>>(), [1, 2, 3]);
assert_eq!(Countdown::new(5).len(), 5);
assert_eq!(Countdown::new(4).map(|x| x * 10).filter(|x| x % 20 == 0).sum::<u32>(), 60);
```

Implement one method, `next`, and you get all ~75 adapters and consumers for free. The extra traits:

- **`size_hint`** returns `(lower, Option<upper>)`. `collect`/`extend` use the lower bound to pre-allocate. It must never lie (the lower bound must not be too high, the upper bound must not be too low), though a wrong hint can only cost performance, never memory safety.
- **`DoubleEndedIterator`** (`next_back`) unlocks `rev`, `rfind`, `rposition`, and `next_back`. The invariant: the front and back must meet in the middle without yielding any element twice.
- **`ExactSizeIterator`** is a promise that `size_hint` is exact. It gives you `len()`.
- **`FusedIterator`** lets `.fuse()` be a no-op.

**No struct needed:** `std::iter::from_fn(move || ..)` turns a closure into an iterator, and `std::iter::successors(Some(first), |prev| next)` produces a sequence where each item comes from the previous one (ex09). Return them as `impl Iterator<Item = T>`. The caller gets a concrete, inlinable type without having to name it.

```rust
fn powers_of_two() -> impl Iterator<Item = u64> {
    std::iter::successors(Some(1u64), |&x| x.checked_mul(2)) // ends at overflow
}
assert_eq!(powers_of_two().count(), 64);
```

### 3.10 Closures: capture, the `Fn` traits, and returning them

**Capture modes.** The compiler looks at how the body *uses* each captured variable and captures it in the least powerful way that works:

| Body does | Captured as | Closure field |
|---|---|---|
| only reads `x` | shared borrow | `&T` |
| mutates `x` | unique borrow | `&mut T` |
| moves `x` out (or drops it) | by value | `T` |

`move` forces **every** capture to be by value (for `Copy` types, that's a copy). You need it when the closure outlives the stack frame: returning it, spawning a thread with it, storing it in a struct. Since edition 2021, closures capture **disjoint fields**. `|| self.count += 1` captures `self.count`, not all of `self`, so other fields stay borrowable.

**Desugaring.** Given

```rust
let threshold = 10;
let mut hits = Vec::new();
let mut record = |x: i32| {
    if x > threshold {
        hits.push(x);
    }
};
record(5);
record(42);
assert_eq!(hits, [42]);
```

the compiler generates the equivalent of this (stable Rust can't implement the `Fn*` traits by hand, so here they're plain methods):

```rust
struct RecordClosure<'a> {
    threshold: &'a i32,      // read-only use  -> &
    hits: &'a mut Vec<i32>,  // mutating use   -> &mut
}
impl RecordClosure<'_> {
    // FnMut::call_mut(&mut self, args) — needs &mut self because it mutates through `hits`.
    fn call_mut(&mut self, x: i32) {
        if x > *self.threshold {
            self.hits.push(x);
        }
    }
}
let threshold = 10;
let mut hits = Vec::new();
let mut record = RecordClosure { threshold: &threshold, hits: &mut hits };
record.call_mut(5);
record.call_mut(42);
assert_eq!(hits, [42]);
```

So the closure *value* is that struct. Its size is the sum of its captures (measured: a non-capturing closure is 0 bytes, capturing one `u64` by reference or by `move` is 8 bytes, and `move`-capturing a `String` is 24 bytes). It is `Copy`/`Clone` exactly when all its captures are. And `let mut record` is needed because calling an `FnMut` takes `&mut self`, which is what error E0596 below is about.

**The three traits** (simplified signatures):

```text
// consumes the closure:
trait FnOnce<Args> { type Output; fn call_once(self, args: Args) -> Self::Output; }
trait FnMut<Args>: FnOnce<Args> {    fn call_mut(&mut self, args: Args) -> Self::Output; }
trait Fn<Args>:    FnMut<Args>  {    fn call(&self, args: Args) -> Self::Output; }

         +-----------------------------+
         | FnOnce  (callable >= once)  |   every closure
         |   +-----------------------+ |
         |   | FnMut (mutates state) | |   didn't move captures out
         |   |   +---------------+   | |
         |   |   | Fn (shared)   |   | |   didn't mutate captures either
         |   |   +---------------+   | |
         |   +-----------------------+ |
         +-----------------------------+
```

The **body** decides which traits a closure implements. `move` does not. A `move` closure that only reads its owned `String` is still `Fn`. As a **caller** (taking a closure parameter), ask for the *weakest* bound you can live with: `FnOnce` if you call it once, `FnMut` if you call it repeatedly in sequence, and `Fn` only if you need shared/concurrent calls. That way callers can pass the widest range of closures. std does exactly this: `Option::map` takes `FnOnce`, `Iterator::map` takes `FnMut`.

Plain functions and **non-capturing closures** coerce to function pointers `fn(A) -> B` (8 bytes). That's why `.map(str::len)` and `.map(i32::abs)` work, and why `clippy::redundant_closure_for_method_calls` suggests them.

**Taking closures:**

```rust
// static dispatch: one monomorphized copy per closure type
fn apply_twice<F: Fn(i32) -> i32>(f: F, x: i32) -> i32 { f(f(x)) }
// dynamic dispatch: one copy of the function, an indirect call through the vtable
fn apply_dyn(f: &dyn Fn(i32) -> i32, x: i32) -> i32 { f(x) }
// heterogeneous closures in one collection
fn call_all(fs: &mut [Box<dyn FnMut()>]) { for f in fs { f() } }
assert_eq!(apply_twice(|x| x + 3, 1), 7);
assert_eq!(apply_dyn(&|x| x * 2, 4), 8);
```

**Returning closures.** Every closure has its own unnameable type, so you return it either as `impl Fn..` (one concrete type, chosen by the function, zero cost) or as `Box<dyn Fn..>` (a heap allocation plus a vtable, but any closure type can go in, for example one per match arm):

```rust
fn make_counter() -> impl FnMut() -> u32 {
    let mut n = 0;            // moved INTO the closure: the state lives as long as the closure
    move || { n += 1; n }
}
fn make_op(op: char) -> Option<Box<dyn Fn(i64, i64) -> i64>> {
    match op {
        '+' => Some(Box::new(|a, b| a + b)),
        '*' => Some(Box::new(|a, b| a * b)),
        _ => None,
    }
}
let mut c = make_counter();
assert_eq!((c(), c(), c()), (1, 2, 3));
assert_eq!(make_op('*').map(|f| f(6, 7)), Some(42));
```

`Box<dyn Fn>` is 16 bytes (a data pointer plus a vtable pointer, the fat-pointer pattern from module 02). Module 06 covers `dyn Trait` and vtables in depth.

---

## 4. Under the hood

**Sizes (64-bit, measured):**

| Type | `size_of` | Why |
|---|---|---|
| `Vec<T>`, `String` | 24 | ptr + cap + len |
| `Option<Vec<T>>` | 24 | niche: the pointer is never null |
| `&[T]`, `&str`, `Box<[T]>` | 16 | ptr + len |
| `VecDeque<T>` | 32 | buf (ptr + cap) + head + len |
| `HashMap<K,V>`, `HashSet<T>` | 48 | raw table (ctrl ptr, bucket mask, items, growth_left) + `RandomState` (2 x u64) |
| `BTreeMap<K,V>`, `BinaryHeap<T>` | 24 | root ptr + height + len / a Vec |
| closure capturing nothing | 0 | zero-sized type |
| `(0..10).map(\|x\| x*2).filter(..)` | 8 | just the `Range<i32>`; the closures are ZSTs |
| `Box<dyn Fn()>` | 16 | data ptr + vtable ptr |

**Where to read std:** run `rustup component add rust-src`, then look under `$(rustc --print sysroot)/lib/rustlib/src/rust/library/`:

- `alloc/src/vec/mod.rs` (Vec), `alloc/src/raw_vec/mod.rs` (growth, `MIN_NON_ZERO_CAP`)
- `alloc/src/collections/vec_deque/mod.rs`, `alloc/src/collections/binary_heap/mod.rs`
- `alloc/src/collections/btree/node.rs` (`const B: usize = 6`)
- `std/src/collections/hash/map.rs` (a wrapper over the vendored `hashbrown`)
- `core/src/iter/traits/iterator.rs` (the trait), `core/src/iter/adapters/` (`map.rs`, `filter.rs`, `zip.rs`...)

**Why iterator chains are zero-cost.** `v.iter().filter(p).map(f).sum()` builds `Map<Filter<slice::Iter<'_, i64>, P>, F>`, a nested struct whose type mentions the exact closure types `P` and `F`. `sum` is generic, so the compiler **monomorphizes** one copy specialized to exactly this chain, and since every `next` is small and `#[inline]`, LLVM inlines the whole tower into a single loop. Then it optimizes that loop like any other: it hoists invariants, removes bounds checks (a `slice::Iter` is a `ptr..end` pair, so no index can go out of range), unrolls, and vectorizes. I compiled these three with `rustc -C opt-level=3 --emit asm`:

```rust
pub fn loop_version(v: &[i64]) -> i64 {
    let mut t = 0;
    for &x in v { if x % 2 != 0 { t += x * x; } }
    t
}
pub fn iter_version(v: &[i64]) -> i64 {
    v.iter().filter(|&&x| x % 2 != 0).map(|&x| x * x).sum()
}
#[allow(clippy::needless_range_loop)]
pub fn index_version(v: &[i64]) -> i64 {
    let mut t = 0;
    for i in 0..v.len() { if v[i] % 2 != 0 { t += v[i] * v[i]; } }
    t
}
```

All three became the same shape on aarch64: a main loop unrolled 4x with four independent accumulators, branch-free (`tst`/`csel` to zero out even squares), plus a scalar tail loop, and **no panic/bounds-check calls at all**. The iterator version was actually the shortest (61 lines of asm vs 77 for the `for` loop). The core of the iterator version's inner loop:

```text
	ldp	x15, x16, [x13, #-16]     ; load 4 elements
	ldp	x17, x2, [x13], #32
	mul	x3, x15, x15              ; square all four
	...
	tst	w15, #0x1                 ; odd?
	csel	x15, x3, xzr, ne          ; keep square or 0, no branch
	...
	add	x8, x15, x8               ; 4 independent running sums
```

You can try it yourself: put the functions in a file, mark them `#[unsafe(no_mangle)]`, and run `rustc --edition 2024 --crate-type lib -C opt-level=3 --emit asm f.rs`, or use Compiler Explorer (godbolt.org) with `-C opt-level=3`. In a **debug** build none of this inlining happens, and iterator chains can be 10x+ slower than in release. Always benchmark with `--release`.

**When the abstraction does cost:**
- `Box<dyn Iterator>` / `&mut dyn Iterator`: one virtual call per element, and no inlining across it.
- `chain` and `flat_map` have an internal "which half am I in" branch per `next`, which can block vectorization. `for_each`/`fold` on them is often faster than an external `for` loop, because `fold` is specialized to run each half as a tight internal loop.
- `collect()` in the middle of a chain (`.collect::<Vec<_>>().into_iter()`) allocates a buffer you didn't need.
- `skip_while`/`take_while` with side effects, or `peekable`, add a little state. That's usually negligible.

---

## 5. Idiomatic Rust: do / don't

| Don't | Do | Clippy lint |
|---|---|---|
| `for i in 0..v.len() { t += v[i] }` | `for x in &v` / `v.iter().sum()` | `needless_range_loop` |
| `if !m.contains_key(&k) { m.insert(k, 0); }` | `m.entry(k).or_insert(0)` | `map_entry` |
| `fn f(v: &Vec<i32>)` | `fn f(v: &[i32])` (accepts arrays, slices, Vecs) | `ptr_arg` |
| `v.iter().map(\|s\| s.len())` | `v.iter().map(String::len)` | `redundant_closure_for_method_calls` (pedantic) |
| `v.iter().cloned().collect::<Vec<_>>()` | `v.to_vec()` | `iter_cloned_collect` |
| `.cloned()` on `&i32` | `.copied()` | `cloned_instead_of_copied` (pedantic) |
| `.filter_map(\|x\| x)` | `.flatten()` | `filter_map_identity` |
| `.map(f).flatten()` | `.flat_map(f)` | `map_flatten` |
| `.skip(2).next()` / `.iter().nth(0)` | `.nth(2)` / `.first()` / `.get(0)` | `iter_skip_next`, `iter_nth` |
| `.fold(0, \|a, b\| a + b)` | `.sum()` | `unnecessary_fold` |
| `m.iter().map(\|(_, v)\| v)` | `m.values()` | `iter_kv_map` |
| `let mut v = Vec::new(); v.push(1); v.push(2);` | `vec![1, 2]` | `vec_init_then_push` |
| manual `let mut i = 0; ... i += 1` in a for | `.enumerate()` | `explicit_counter_loop` |
| `slice.into_iter()` | `slice.iter()` | `into_iter_on_ref` |
| `s += &format!(..)` | `write!(s, ..)` | `format_push_string` (pedantic) |
| `fn f(m: &HashMap<K, V>)` in a library | `fn f<S: BuildHasher>(m: &HashMap<K, V, S>)` | `implicit_hasher` (pedantic) |

More guidelines:

- **Accept the most general input:** `&[T]` over `&Vec<T>`, `&str` over `&String`, `impl IntoIterator<Item = T>` when you just iterate once.
- **Return the most useful output:** `impl Iterator<Item = T>` when the caller might not need everything (laziness), and `Vec<T>` when they'll need random access or the result outlives borrowed inputs.
- **Pick the weakest closure bound** (`FnOnce` < `FnMut` < `Fn` in strictness for callers).
- Don't make output depend on `HashMap` iteration order. Sort it, or use `BTreeMap`.
- Prefer `sort_unstable*` unless you need stability. Use `sort_by_key(|x| Reverse(x.score))` for descending order instead of `sort_by(|a, b| b.score.cmp(&a.score))`.
- **Prefer a plain `for` loop when** the body has several pieces of mutable state, complex early exits, `?` on side-effecting calls, or `.await`. Also when the chain would need `scan` acrobatics nobody can read. Iterator chains are a tool, not a religion. Both compile to the same machine code, so choose whatever reads best.

---

## 6. Performance notes

- **Allocation is the main cost in collection-heavy code.** Pre-size with `with_capacity` when you know or can bound the size. Reuse buffers with `clear()`. `collect` already uses `size_hint` (exact for `map` over a slice, only a lower bound of 0 after `filter`).
- `Vec` beats everything else for iteration because the elements are contiguous and prefetchable. A `LinkedList` is nearly always slower, even for middle insertions on modest `n`, because every hop is a cache miss.
- **`HashMap` costs:** hashing (SipHash is roughly tens of ns for short keys), plus one or two cache misses. For tiny `n`, a linear scan over a `Vec<(K, V)>` wins. For integer keys in trusted contexts, a faster hasher, or a dense `Vec<V>` indexed by id, wins big.
- `HashMap::with_capacity(n)` avoids rehash cascades. Growth doubles the table and **reinserts every element**.
- `BTreeMap` lookups cost O(log n) comparisons spread over a few nodes. They're cache-friendlier than a binary tree but slower than a hash for point lookups.
- `sort_unstable` is in-place and usually faster than `sort`. `sort_by_cached_key` avoids recomputing expensive keys O(n log n) times.
- `retain` and `dedup` run in place in O(n). `v.remove(i)` inside a loop is O(n²). Use `retain`/`extract_if`.
- `VecDeque` costs a modulo-style index computation per access, and its contents can be split. If you only push and pop at the back, use `Vec`.
- **Measure:** `cargo bench` / `std::time::Instant` for quick checks, then `samply` or `cargo flamegraph` (both installed) for profiles. Module 13 covers benchmarking methodology. Always measure in `--release`.

---

## 7. Common compiler errors (real output, rustc 1.100)

**E0502: mutating a collection while borrowing it** (`broken/b01`, `broken/b05`)

```text
error[E0502]: cannot borrow `*v` as mutable because it is also borrowed as immutable
```

Cause: `for x in v.iter() { v.push(..) }`. The push might reallocate and leave the iterator dangling. In C++ this is iterator invalidation (UB); in Java it's a `ConcurrentModificationException` at runtime. Rust rejects it at compile time. Fixes: collect what you need first (`let extra: Vec<_> = v.iter().filter(..).map(..).collect(); v.extend(extra);`), iterate by index over a snapshot of the length (`for i in 0..v.len()`), or build a new Vec. The `b05` variant: `if let Some(x) = map.get(&k) { return x; } map.insert(..)` is rejected (a known limitation of current NLL). The fix is the entry API: `map.entry(k).or_insert_with(..)`.

**E0373: closure may outlive the current function** (`broken/b02`)

```text
error[E0373]: closure may outlive the current function, but it borrows `n`, which is owned by the current function
```

Cause: returning (or spawning) a closure that captured a local *by reference*. Fix: `move |x| x + n`.

**E0525: closure is `FnOnce` but `Fn` was required** (`broken/b03`)

```text
error[E0525]: expected a closure that implements the `Fn` trait, but this closure only implements `FnOnce`
```

Cause: the body moves a captured value out (`let owned = words;`), so it can run only once. Fix: borrow instead (`words.len()`), clone inside the body, or change the API to `FnOnce` if calling once is the real intent.

**E0282: type annotations needed** (`broken/b04`)

```text
error[E0282]: type annotations needed
```

Cause: `let v = iter.collect();`. `collect` can build dozens of types. Fix: `let v: Vec<_> = ...` or `.collect::<Vec<_>>()`.

**E0277: wrong item type for `collect`**

```text
error[E0277]: a value of type `Vec<i32>` cannot be built from an iterator over elements of type `&i32`
  |
help: the trait `FromIterator<&_>` is not implemented for `Vec<i32>`
      but trait `FromIterator<_>` is implemented for it
note: the method call chain might not have had the expected associated types
  |                                   - ^^^^^^ ---------- `Iterator::Item` remains `&i32` here
```

Cause: `v.iter()` yields `&i32`. Fix: `.copied()` (or `.cloned()` for non-`Copy` types), or iterate by value with `into_iter()`. A relative of this one is `the trait bound Values<'_, i32, i32>: DoubleEndedIterator is not satisfied`, which comes from calling `.rev()` on a `HashMap` iterator: hash maps have no order to reverse.

**E0308: two closures are never the same type**

```text
error[E0308]: `if` and `else` have incompatible types
  = note: no two closures, even if identical, have the same type
  = help: consider boxing your closure and/or using it as a trait object
```

Cause: `-> impl Fn(i32) -> i32 { if add { move |x| x + n } else { move |x| x - n } }`. Fix: return `Box<dyn Fn(i32) -> i32>` and box each arm, or restructure into one closure: `move |x| if add { x + n } else { x - n }`. (Curiously, if neither closure captures anything, this compiles: both coerce to the same `fn(i32) -> i32` pointer type.)

**E0596: calling an `FnMut` through an immutable binding**

```text
error[E0596]: cannot borrow `inc` as mutable, as it is not declared as mutable
  |  calling `inc` requires mutable binding due to mutable borrow of `count`
```

Fix: `let mut inc = || count += 1;`. Calling an `FnMut` needs `&mut` access to the closure struct.

**E0507: moving out of an index**

```text
error[E0507]: cannot move out of index of `Vec<String>`
```

Cause: `let s = v[0];` with non-`Copy` elements. Fix: borrow `&v[0]`, `.clone()`, or move out properly with `v.swap_remove(0)`, `v.into_iter().next()`, or `std::mem::take(&mut v[0])`.

---

## 8. Day-by-day plan (9 days, 1.5–3 h/day)

Drills are in `drills.md` (D1–D14). "Review" means spaced repetition of earlier modules' drills (from blank files, timed). Use your own drill log to pick the ones due today.

| Day | Read (30–45 min) | Exercises (45–60 min) | Drills (15–30 min) | Extra |
|---|---|---|---|---|
| 1 | §1–2, §3.1–3.2, §4 sizes table | ex01, ex02 | D1 (Vec growth), D2 (word count) | Review: two module 02 drills |
| 2 | §3.4 HashMap/HashSet, §3.5 BTreeMap | ex05, ex06, ex18 | D3 (two-sum), D4 (anagrams); redo D1 | Review: one module 03 drill |
| 3 | §3.3 VecDeque, §3.6 BinaryHeap | ex07, ex14, ex15 | D10 (intervals), D11 (window max); redo D2 | Review: one module 04 drill |
| 4 | §3.7 Iterator trait, adapters, consumers | ex03 (predict first), ex04, ex08 | D7 (collect Result), D13 (`for` desugar); redo D3, D4 | |
| 5 | §3.8–3.9, §4 zero-cost section; reproduce the asm experiment yourself | ex09, ex10, ex11 | D5 (Fibonacci), D6 (Countdown DEI) | Review: module 02 + 03 drills |
| 6 | §3.10 closures, §7 errors | ex12, ex13, all of `broken/` (predict the error, then fix) | D8 (closure factory), D9 (memoize), D14 (desugar a closure); redo D10, D11 | |
| 7 | §5 idioms, §6 performance; run `cargo clippy -- -W clippy::pedantic` on your ex solutions | ex16, ex17 | D12 (Dijkstra); redo D5, D6, D7 | |
| 8 | `project.md` | Project milestones 1–3 | redo D8, D9, D13 (day-3 repetition) | |
| 9 | Self-check questions (§9) without peeking | Project milestones 4–5, compare against acceptance criteria | redo D1–D4 (day-7 repetition), D12 | Review: module 04 drill |

After the module: repeat the drills on days 14 and 30 (see the schedule in `drills.md`). When you can do D2, D4, D11, and D12 from a blank file within target time, you own this module.

Run commands:

```text
cargo test -p m05-exercises ex05          # one exercise
cargo test -p m05-exercises               # everything (fails until solved)
rustc --edition 2024 --crate-type lib broken/b01_push_while_iterating.rs   # read the error first
```

Fixed and explained versions of every `broken/` file are in `solutions/src/broken_fixed/`
(compiled and tested as part of `m05-solutions`). Look only after you have made your own fix.

---

## 9. Self-check questions

1. A `Vec<u32>` has `len = 4, cap = 4`. You push one element. Describe exactly what happens in memory and what the new capacity is.
<details><summary>Answer</summary>

`len == cap`, so `RawVec` grows to `max(2*4, 5, 4) = 8`. It (re)allocates a 32-byte buffer (`realloc` may extend in place or move), copies the 4 existing elements if it moved, frees the old buffer, writes the new value at index 4, and sets `len = 5`. Any reference into the old buffer would now dangle. That's why the borrow checker forbids holding one across `push`.
</details>

2. Why is pushing `n` elements O(n) total even though some pushes are O(n)?
<details><summary>Answer</summary>

Capacity doubles, so the copy costs form a geometric series 4 + 8 + ... + n/2 < n. Total work is fewer than `n` copies plus `n` writes, which is O(1) amortized per push.
</details>

3. What does `[1, 1, 2, 2, 1].to_vec()` look like after `dedup()`? How do you get unique values?
<details><summary>Answer</summary>

`[1, 2, 1]`, because `dedup` only removes *consecutive* duplicates. For unique values, `sort_unstable()` then `dedup()`, or collect into a `HashSet`/`BTreeSet`. If you must keep first-occurrence order: `let mut seen = HashSet::new(); v.retain(|x| seen.insert(*x));`.
</details>

4. Why does std's `HashMap` use SipHash by default, and when would you change it?
<details><summary>Answer</summary>

SipHash with random per-map keys resists HashDoS: an attacker can't predict which keys collide. Change it (FxHash/foldhash/ahash via the `S: BuildHasher` parameter) when the keys are not attacker-controlled and profiling shows hashing matters, typically with small integer keys.
</details>

5. What does `map.entry(k).or_insert(compute())` cost when `k` is already present? How do you fix it?
<details><summary>Answer</summary>

`compute()` is evaluated anyway, because arguments are evaluated before the call. Use `or_insert_with(compute)` (or `or_insert_with(|| compute())`), which only calls it on a miss.
</details>

6. How many times is the closure called? `let n = (1..=100).map(|x| { calls += 1; x * 2 }).filter(|x| x % 3 == 0).take(2).count();`
<details><summary>Answer</summary>

6. Laziness plus `take(2)`: values 1..=6 are mapped (2, 4, **6**, 8, 10, **12**), and after the second match `take` stops pulling. Without a consumer it would be 0.
</details>

7. Write the desugaring of `for x in &mut v { *x += 1; }`.
<details><summary>Answer</summary>

`{ let mut it = IntoIterator::into_iter(&mut v); loop { match it.next() { Some(x) => { *x += 1; } None => break } } }`, where `into_iter` for `&mut Vec<T>` returns `std::slice::IterMut<'_, T>` yielding `&mut T`.
</details>

8. A closure is declared with `move` and only calls `.len()` on a captured `String`. Which `Fn` traits does it implement? What is its size?
<details><summary>Answer</summary>

All three (`Fn`, `FnMut`, `FnOnce`): the body only reads, and `move` affects capture mode, not the trait. Its size is 24 bytes, because it owns the `String` (ptr, cap, len).
</details>

9. Why can't you `return if c { |x| x + n } else { |x| x - n }` as `impl Fn(i32) -> i32` (with `move` captures)? Give two fixes.
<details><summary>Answer</summary>

Each closure has a distinct anonymous type, but `impl Trait` stands for exactly one concrete type. Fixes: box both arms into `Box<dyn Fn(i32) -> i32>`, or write a single closure that branches inside: `move |x| if c { x + n } else { x - n }`.
</details>

10. What does `collect::<Result<Vec<i32>, _>>()` do when the 2nd of 1,000 items is an `Err`?
<details><summary>Answer</summary>

It returns that `Err` immediately. It stops pulling, so items 3..1000 are never parsed, and the partially built Vec is dropped.
</details>

11. Your custom iterator implements `DoubleEndedIterator`. What invariant must hold?
<details><summary>Answer</summary>

Front and back consumption share one pool of remaining elements: no element is yielded twice, none is skipped, and once they meet both ends return `None`. Plus, if it's `ExactSizeIterator`, `size_hint` must decrease by exactly one per call from either end.
</details>

12. Why can a `filter().map().sum()` chain be *faster* than an index loop?
<details><summary>Answer</summary>

The slice iterator walks a `ptr..end` range, so there are no indices to bounds-check. After monomorphization and inlining, LLVM sees one simple loop it can unroll and vectorize. An index loop can only match that if LLVM manages to prove every `v[i]` is in bounds (it often can, but not always).
</details>

13. When would you choose `BTreeMap` over `HashMap`? When a sorted `Vec`?
<details><summary>Answer</summary>

`BTreeMap`: when you need sorted iteration, range queries, floor/ceiling lookups, min/max, deterministic output, or keys that are `Ord` but not `Hash`. A sorted `Vec` with `binary_search`: when the data is built once and then queried many times (fewer allocations, contiguous memory), or when `n` is small.
</details>

14. Dijkstra with `BinaryHeap`: why do you need `Reverse`, and how do you handle the missing decrease-key?
<details><summary>Answer</summary>

`BinaryHeap` is a max-heap, and Dijkstra needs the minimum distance, so push `Reverse((dist, node))`. Without decrease-key, push a new entry whenever a distance improves, and on pop skip entries whose `dist` is greater than the best known (`dist[node]`). Those are stale.
</details>

---

## 10. Further reading

- *The Rust Programming Language* (the Book), ch. 8 "Common Collections" and ch. 13 "Functional Language Features: Iterators and Closures", including 13.4, which compares loop and iterator performance.
- `std::collections` module docs: the "When Should You Use Which Collection?" and performance tables at the top of that page are excellent.
- `std::iter` module docs: the overview of `Iterator`, `IntoIterator`, `for` loops, and laziness.
- The Rust Reference: "Closure expressions" (capture modes) and "Iterator loops" (the `for` desugaring).
- *Rust for Rustaceans* (Jon Gjengset), ch. 3 (designing interfaces: generic vs dyn arguments) and the sections on iterators/closures.
- Crust of Rust (Jon Gjengset, YouTube): "Iterators" and "Functions, Closures, and Their Traits".
- Abseil "Swiss Tables Design Notes" (abseil.io), and the `hashbrown` crate README.
- *The Rust Performance Book* (Nicholas Nethercote): chapters on hashing, heap allocations, and iterators.
- Next: module 06 explains the generics and trait machinery behind everything here (`impl Trait`, `dyn Trait`, monomorphization). Module 08 builds an O(1) LRU with real linked nodes.
