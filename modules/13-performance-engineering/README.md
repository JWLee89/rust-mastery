# Module 13 — Performance Engineering in Rust

> Prerequisites: Modules 02 (ownership, slices), 05 (collections and iterators), 06 (generics and
> `dyn`), 08 (smart pointers), 09 (threads). Module 11 (unsafe, layout) helps but is not required.
>
> Exercises: `modules/13-performance-engineering/exercises` (18 exercises, `cargo test -p m13-exercises exNN`)
> Benchmarks: `cargo test --release -p m13-exercises exNN -- --ignored --nocapture`

## 1. Why this matters

Rust gives you control over memory layout, allocation, and dispatch, but it does not make your
code fast on its own. A `Vec<Vec<char>>` grid, a `HashMap<String, _>` keyed by a fresh `clone()` of
every word, `println!` in a loop, `Box<dyn Trait>` per element: each one compiles cleanly and can
cost 3-300x. Elite engineers don't guess about this. They **measure**, they know roughly what each
operation costs on real hardware, and they shape data so the CPU can do its best work. This module
gives you that loop (benchmark → profile → read the assembly → change one thing → re-measure) and
the main levers it uses: allocation, data layout, branches, bounds checks, SIMD, hashing, dispatch,
parallelism, and I/O. Everything is tied back to the place you will use it first: parsing, grid, and
simulation code that runs in microseconds instead of seconds. When you build systems from scratch later
(Module 15), this is the module that makes them fast on the first attempt rather than the fifth.

All numbers in this README were measured on the author's machine (Apple M2 Pro, 10 cores, macOS,
Rust 1.101, `--release`) with the exercises' own benchmarks. Your numbers will differ. That is
the point: run the benchmarks yourself.

## 2. Mental model / intuition first

### 2.1 The performance loop

```text
      +--------------------------------------------------------------+
      |                                                              |
      v                                                              |
  1. MEASURE  ---> 2. PROFILE ---> 3. HYPOTHESIZE ---> 4. CHANGE ONE ---+
  (benchmark,      (where does     ("allocation in     THING, re-measure;
   release mode,    the time go?    the inner loop")   keep it only if the
   median + noise)  samply/flame)                      difference is real
```

Two rules that save weeks:

1. **Never optimize without a number.** Your intuition about where time goes is wrong more often
   than right, even after years of practice. The profiler is right.
2. **Amdahl's law sets the ceiling before you start.** If a part takes a fraction `p` of the
   runtime and you make it `s` times faster, the whole program speeds up by

   ```text
   speedup = 1 / ((1 - p) + p / s)        ceiling (s -> infinity) = 1 / (1 - p)
   ```

   Make 10% of the runtime 100x faster and you gain 11%. Make 90% of it 2x faster and you gain
   82%. Profile first so you spend effort on the big `p`. (Exercise ex01 encodes this.)

### 2.2 The cost ladder

Fix things in this order. Each rung is typically worth an order of magnitude more than the rung
below it.

```text
  1. Algorithm & data structure     O(n^2) -> O(n log n); memoize; don't simulate 10^14 stones
  2. I/O and system calls           buffer output; read the file once; avoid per-line syscalls
  3. Allocation                     reuse buffers; no clone/collect in the hot loop
  4. Memory layout & cache          contiguous Vec, SoA, smaller types, flat grids
  5. Branches & bounds checks       predictable or branchless; prove lengths up front
  6. Instructions & SIMD            autovectorization, multiple accumulators, intrinsics
```

### 2.3 Latency numbers every programmer should know

The classic table (Jeff Dean / Peter Norvig), updated to rough modern values. Learn the *orders of
magnitude*, not the digits.

| Operation                                   | Time        | In 3 GHz cycles |
|---------------------------------------------|-------------|-----------------|
| Register add, L1 cache hit                  | ~1 ns       | 3-4             |
| Branch mispredict                           | ~5 ns       | 15-20           |
| L2 cache hit                                | ~4 ns       | ~12             |
| L3 / system-level cache hit                 | ~10-30 ns   | 30-90           |
| Uncontended mutex lock/unlock               | ~15-25 ns   | ~60             |
| Main memory (DRAM) access                   | ~80-120 ns  | ~300            |
| Small heap allocation + free (`malloc`)     | ~20-50 ns   | ~100            |
| System call (e.g. `write(2)` to a file)     | ~0.5-10 µs  | thousands       |
| Spawning an OS thread                       | ~10-50 µs   | tens of thousands |
| SSD random read                             | ~20-100 µs  |                 |
| Round trip within a datacenter              | ~500 µs     |                 |

Two consequences drive almost everything in this module:

- **A cache miss to DRAM costs as much as ~100 additions.** Code that walks memory sequentially
  (where the hardware prefetcher fetches ahead) can be 10-100x faster than code that chases
  pointers, even with the same Big-O.
- **A system call costs as much as thousands of additions.** One `write` per line of output is a
  disaster (ex11 measured 2.97 s unbuffered vs 6 ms buffered for 100,000 lines to a file).

### 2.4 The memory hierarchy and cache lines

```text
   CPU core
   +-----------+
   | registers |   ~1 cycle
   +-----------+
   | L1d 64KB+ |   ~4 cycles      <- data moves in CACHE LINES, never single bytes
   +-----------+
   | L2  MBs   |   ~12 cycles
   +-----------+
   | L3 / SLC  |   ~30-90 cycles
   +-----------+
   |   DRAM    |   ~300 cycles
   +-----------+

   One cache line (64 bytes on x86-64; 128 bytes on Apple M-series):
   [ u32 u32 u32 u32 u32 u32 u32 u32 u32 u32 u32 u32 u32 u32 u32 u32 ]   x86: 16 u32s
   Touch one byte -> the whole line is loaded. Use all of it, or you wasted the bandwidth.
```

You can check your machine: `sysctl hw.cachelinesize` prints `128` on an M2 Pro. The mental
model: **memory is fetched in lines, and the prefetcher rewards walking forward.** A
`Vec<u32>` scanned front to back uses every byte of every line it loads. A linked list or a
`Vec<Box<T>>` loads a line per element and uses a few bytes of it.

## 3. Core concepts

### 3.1 Benchmarking correctly

A benchmark answers "how long does this take?" Getting a *trustworthy* answer has five parts.

**1. Release mode, always.** Debug builds have no inlining, keep every bounds check, and check
integer overflow. Debug timings are useless (often 10-50x slower, and not uniformly).

**2. Stop the optimizer from deleting the work.** If the result is unused, LLVM removes the
computation; if the input is a constant, it may compute the answer at compile time.
`std::hint::black_box(x)` returns `x` but makes the optimizer assume it might be read or modified
by anything:

```rust
use std::hint::black_box;
use std::time::Instant;

fn sum(v: &[u64]) -> u64 {
    v.iter().sum()
}

fn main() {
    let v: Vec<u64> = (0..1_000_000).collect();
    let start = Instant::now();
    // black_box the INPUT (no constant folding) and the OUTPUT (no dead-code elimination).
    let r = black_box(sum(black_box(&v)));
    println!("{r} in {:?}", start.elapsed());
}
```

`black_box` is a "best effort" hint: the docs explicitly say it must not be relied on for
correctness, only for benchmarks.

**3. Warm up.** The first runs pay for page faults, cold caches, an untrained branch predictor,
and CPU frequency ramp-up. Run a few untimed iterations first.

**4. Many samples, robust statistics.** Timing data is skewed: you can't run faster than the true
cost, but an interrupt or context switch can make any one run much slower. Report the **median**
(robust to outliers) and **min**, and look at the spread (standard deviation). Two results whose
difference is smaller than the noise are *the same result*.

**5. Mind the clock.** `Instant` is monotonic but has finite resolution: on Apple Silicon it ticks
at 24 MHz, i.e. **~42 ns** per tick (measured: back-to-back `Instant::now()` gives `0ns` or
`42ns`). Never time a single 10 ns operation; time a loop of a million and divide.

The exercises use a tiny std-only harness (`bench_util::bench`, and you build a better one in
ex01). In real projects, use **criterion**, which does warmup, outlier detection, bootstrap
confidence intervals, and comparison against the previous run:

```toml
# Cargo.toml
[dev-dependencies]
criterion = "0.5"   # check crates.io for the current version

[[bench]]
name = "parse"
harness = false     # criterion provides its own main()
```

```rust
// benches/parse.rs
use criterion::{criterion_group, criterion_main, Criterion};
use std::hint::black_box;

fn bench_parse(c: &mut Criterion) {
    let input = "123\n-456\n789\n".repeat(10_000);
    c.bench_function("sum_lines", |b| b.iter(|| my_crate::sum_lines(black_box(input.as_bytes()))));
}

criterion_group!(benches, bench_parse);
criterion_main!(benches);
```

Run with `cargo bench`; it prints something like `time: [1.61 ms 1.63 ms 1.65 ms]` (a confidence
interval) and `change: -12.3% (p = 0.00 < 0.05) Performance has improved.` (The `divan` crate is
a newer, attribute-based alternative. The built-in `#[bench]` is still nightly-only.)

Noise reducers for serious measurements: plug in the laptop, close the browser, don't benchmark
while compiling something else, and compare A and B in the same session.

### 3.2 Profiling on macOS

A benchmark tells you *how long*. A profiler tells you *where*. A sampling profiler interrupts the
program ~1000 times per second and records the call stack; functions that appear in many samples
are where the time goes.

**Prerequisite: symbols in release builds.** This workspace already sets it in the root
`Cargo.toml`:

```toml
[profile.release]
debug = 1        # line tables + function names; no effect on optimization
```

**samply** (installed) — the easiest option. It records and opens the Firefox Profiler UI in your
browser, with a call tree, a flame graph, and source-line attribution:

```text
cargo build --release
samply record ./target/release/day07          # any binary, with its args
samply record cargo test --release -p m13-solutions ex02 -- --ignored   # works on tests too
```

**cargo flamegraph** (installed) — produces a `flamegraph.svg`. On macOS it uses DTrace, which
needs root:

```text
cargo flamegraph --root --bin day07
```

How to read a flame graph:

```text
  [-------------------------- main --------------------------]
  [------------ solve ------------][------- parse -------]
  [-- HashMap::insert --][ hash ]  [ str::parse ][ alloc ]
   ^ width = share of samples (time). Height = stack depth. Color = meaningless.
```

Look for **wide plateaus**: a wide box with nothing on top means the time is spent *in that
function itself*. A wide box called from many places (e.g. `malloc`, `memcpy`,
`core::hash::sip::Hasher::write`) is a systemic cost: allocation or hashing.

**Instruments** (ships with Xcode) — the Time Profiler template gives the same data in a native
UI, plus hardware counters (cache misses, branch mispredicts) in the CPU Counters template. From
the command line: `xcrun xctrace record --template 'Time Profiler' --launch -- ./target/release/day07`.

### 3.3 Reading assembly

When a micro-optimization "should" help but doesn't, read what the compiler produced.

- **cargo-show-asm** (`cargo install cargo-show-asm`): `cargo asm --lib my_crate::dot_chunks`
  prints the assembly of one function, with `--rust` interleaving source lines. Also `--llvm`
  for LLVM IR and `--mir`.
- **Compiler Explorer** (godbolt.org): paste a function, pick `rustc`, add `-C opt-level=3`
  (and `--target aarch64-apple-darwin` or `-C target-cpu=...`). Mark functions `pub` so they
  are not removed as dead code.
- **Plain rustc**: `rustc -O --edition 2024 --crate-type lib --emit asm lib.rs`.

What to look for: `bl ...panic_bounds_check` (a bounds check survived), vector registers and
instructions (`q0`-`q31` / `v0.4s`, `mla.4s`, `fadd.4s` on aarch64; `ymm`/`vfmadd` on x86-64),
`bl` / `call` into functions you expected to be inlined, and loops (`b.ne` back-edges).

A real example. This C-style loop indexes two slices:

```rust
#[unsafe(no_mangle)]
pub fn sum_indexed(a: &[u32], b: &[u32]) -> u32 {
    let mut s = 0u32;
    for i in 0..a.len() {
        s = s.wrapping_add(a[i].wrapping_mul(b[i]));
    }
    s
}
```

The aarch64 output (trimmed) shows LLVM doing something clever: it checks *once* up front whether
`b` is long enough, jumps to a slow path that will panic at the right index if not, and
otherwise runs a vectorized loop with no per-element checks:

```text
_sum_indexed:
    cbz   x1, LBB0_4          ; a.len() == 0 -> return 0
    sub   x8, x1, #1
    cmp   x3, x8              ; b.len() <= a.len() - 1 ?
    b.ls  LBB0_17             ; -> slow path (eventually bl panic_bounds_check)
    ...
    ldp   q4, q5, [x8, #-32]  ; load 8 u32 of a (two 128-bit registers)
    ldp   q16, q17, [x11, #-32]
    mla.4s v0, v16, v4        ; 4 multiply-adds at once
```

So in a loop this simple, modern LLVM removes the check for you. In loops with more complex index
math, or where the panic could happen halfway through a side effect, it can't, and the check stays
inside the loop and blocks vectorization. Section 3.6 shows how to write loops that don't depend
on the optimizer being clever.

### 3.4 Release profile tuning

Cargo's `release` profile defaults: `opt-level = 3`, `debug = false`, `lto = false` (which still
means "thin-local" LTO within one crate), `codegen-units = 16`, `panic = "unwind"`,
`incremental = false`, overflow checks off. The knobs worth knowing:

```toml
[profile.release]
lto = "fat"          # or "thin": optimize across crate boundaries (inline std/deps into you)
codegen-units = 1    # one LLVM module per crate: better optimization, slower build
panic = "abort"      # no unwinding tables/landing pads; smaller, sometimes faster
debug = 1            # keep for profiling; costs nothing at runtime

# A separate profile for the absolutely-final build:
[profile.dist]
inherits = "release"
lto = "fat"
codegen-units = 1
```

| Knob                     | Typical effect                         | Cost                                  |
|--------------------------|----------------------------------------|---------------------------------------|
| `lto = "thin"`           | 0-10% faster, smaller binary           | moderately slower link                |
| `lto = "fat"`            | 0-15% faster                           | much slower link                      |
| `codegen-units = 1`      | 0-10% faster                           | slower, less parallel compile         |
| `panic = "abort"`        | smaller; small speedup in some code    | no `catch_unwind`; panics kill the process |
| `-C target-cpu=native`   | 0-2x on SIMD-heavy code                | binary may crash on older CPUs        |
| PGO                      | 5-20% on branchy code                  | two builds + a representative workload |

`target-cpu=native` lets LLVM use every instruction your CPU has (AVX2/AVX-512 on x86, the newest
NEON/SVE extensions on ARM). Set it per invocation or per project:

```toml
# .cargo/config.toml
[build]
rustflags = ["-C", "target-cpu=native"]
```

On Apple Silicon the default target already assumes an Apple M1-class core, so the gains are
usually small; on x86-64 the default baseline is a 2003-era instruction set (SSE2 only), so
`native` can matter a lot. **Profile-guided optimization (PGO)**: build with
`-Cprofile-generate=/tmp/pgo`, run a representative workload, merge the profiles with
`llvm-profdata`, rebuild with `-Cprofile-use=...`. The `cargo-pgo` tool automates it; rustc
itself is built with PGO.

Measure each knob with your benchmark. Don't cargo-cult `lto = "fat"` into every project.

### 3.5 Allocation: the cheapest allocation is the one you don't make

A heap allocation is a call into the allocator (on macOS, `libmalloc`): tens of nanoseconds,
possibly a lock, possibly a syscall for a fresh page, and the returned memory is probably cold in
cache. One allocation is nothing; one per element of a million-element loop is the profile.

**Where hidden allocations come from:**

```rust
// Every one of these allocates:
let s = word.to_string();                         // String
let lower = s.to_lowercase();                     // another String
let parts: Vec<&str> = line.split(',').collect(); // Vec
let msg = format!("{x},{y}");                     // String
let owned = map_key.clone();                      // String clone
let v2 = v.iter().map(f).collect::<Vec<_>>();     // Vec, often only to be iterated again
```

**Patterns, from most to least impactful:**

1. **Don't materialize.** If you `collect()` only to iterate again, return or pass the iterator.
   If you `clone()` a key to look it up, look it up by reference (`HashMap<String, V>::get(&str)`
   works because `String: Borrow<str>`). Clippy: `needless_collect`, `redundant_clone` (both in
   the `nursery` group, so enable them explicitly), `unnecessary_to_owned`, `iter_overeager_cloned`.
2. **Reuse buffers.** Hoist the `Vec`/`String` out of the loop and `clear()` it each iteration:
   `clear` sets `len = 0` but keeps the capacity, so after the first few iterations the loop
   never allocates again. Let callers pass `&mut Vec<T>` as an output buffer (ex03).

   ```rust
   let mut nums = Vec::new();               // one buffer for all lines
   for line in input.lines() {
       nums.clear();                        // keeps capacity
       nums.extend(line.split_ascii_whitespace().map(|t| t.parse::<i64>().unwrap()));
       // ... use nums ...
   }
   ```

3. **Pre-size.** `Vec::with_capacity(n)` / `String::with_capacity(n)` when you know (or can cheaply
   bound) the size. Without it, a Vec growing to 1,000 elements reallocates and copies about 8
   times (measured growth for `Vec<i32>`: capacity 4, 8, 16, 32, 64, ...). `collect()` from an
   iterator with an exact `size_hint` (ranges, `map` over a slice) already allocates once;
   after `filter` it can't know.
4. **Format into an existing buffer.** `format!` creates a new `String` per call. `write!(buf, ...)`
   (with `use std::fmt::Write`) appends into one you reuse. Same for `x.to_string()` in a loop.
   Clippy: `format_push_string` and `format_collect` (pedantic) catch `s += &format!(..)` and
   `.map(|x| format!(..)).collect::<String>()`.
5. **Keep small collections on the stack.** The 4 neighbours of a grid cell, the digits of a
   number: a fixed-capacity `ArrayVec<T, N>` (ex05; crate `arrayvec`) never allocates;
   `SmallVec<[T; N]>` (crate `smallvec`) stores up to N inline and spills to the heap beyond.
6. **Shrink when frozen.** A finished `String` is 24 bytes (ptr, cap, len) plus spare capacity;
   `into_boxed_str()` gives a 16-byte `Box<str>` with exactly `len` bytes. Same for
   `Vec<T>::into_boxed_slice()`. Worth it for millions of long-lived strings (an interner, a
   parsed dictionary), irrelevant for a few.

```text
String / Vec<u8> (24 bytes)          Box<str> (16 bytes)
+-----+-----+-----+                  +-----+-----+
| ptr | cap | len |                  | ptr | len |
+--+--+-----+-----+                  +--+--+-----+
   v                                    v
  [h e l l o . . . . . .]              [h e l l o]     exact size, no spare capacity
            ^ spare capacity
```

**Measuring allocations.** The exercises install a counting `#[global_allocator]` for tests
(`alloc_counter.rs`, ~30 lines) and assert budgets like "zero allocations for 1,000 lines".
In real projects, `dhat` (heap profiler) or Instruments' Allocations template show *where*
allocations come from.

Measured (ex02, a ~575 KB text): the naive word counter (a `String` per word, `to_lowercase`, a
cloned map key) took 8.7 ms; one allocation per *distinct* word, with a reused scratch buffer and
borrowed lookups, took 2.35 ms (3.7x). On the allocation test, >6,000 allocations drop to under 20.

### 3.6 Data-oriented design

The CPU is fast at one thing: streaming through contiguous memory, doing the same operation on
every element. Design the data so the hot loop is exactly that.

**Contiguous beats linked.** `Vec<T>` stores elements back to back; `LinkedList<T>`,
`Vec<Box<T>>`, `BTreeMap` nodes and tree structures built from `Box` scatter them over the heap.

```text
Vec<Particle>:        [P0][P1][P2][P3][P4]...        one stream, prefetcher-friendly
Vec<Box<Particle>>:   [*][*][*][*]                    each * is a potential cache miss
                       |  |  |  '---> P3 somewhere
                       |  |  '------> P2 somewhere else
```

Even "insert in the middle" is often faster on a `Vec` (a `memmove` of contiguous bytes) than on
a linked list (a pointer chase to find the spot) up to surprisingly large sizes. The same goes
for puzzle-style grids: `Vec<Vec<char>>` is one allocation per row and 4 bytes per ASCII cell; a flat
`Vec<u8>` indexed by `y * w + x` is one allocation and 1 byte per cell (ex18 measured 4.4x faster
for parse + flood fill on a 140x140 grid).

**AoS vs SoA.** An Array of Structs puts all fields of one element together; a Struct of Arrays
puts each field in its own array.

```text
AoS  Vec<Particle>, Particle = { pos: [f32; 3], vel: [f32; 3], mass: f32, alive: bool } = 32 B
     [x y z vx vy vz m a | x y z vx vy vz m a | ...]
     step() needs pos+vel+alive: loads all 32 bytes per particle anyway.

SoA  struct Particles { x: Vec<f32>, y: Vec<f32>, ..., alive: Vec<bool> }
     x:  [x0 x1 x2 x3 x4 x5 x6 x7 ...]   one NEON register = 4 consecutive x's
     vx: [v0 v1 v2 v3 v4 v5 v6 v7 ...]
     step(): x[i] += vx[i] * dt  ->  load 4, multiply-add 4, store 4
```

SoA wins when hot loops touch a subset of the fields, and it makes SIMD natural (consecutive
values of the same field are exactly what a vector register wants). AoS wins when you always
access whole elements at random (e.g. `particles[random_index]` uses all fields). ex06 measured an
important subtlety: the first SoA version was *slower* than AoS (1.45 ms vs 0.87 ms for 1M
particles) because `if alive { *x += vx * dt }` is a *conditional store*, which NEON cannot
vectorize. Rewriting it as an unconditional store of a selected value,
`*x = if alive { *x + vx * dt } else { *x }`, made SoA 0.47 ms: 3x faster than before and nearly
2x faster than AoS. Layout gives the opportunity; the loop body has to take it.

**Smaller types = more elements per cache line.** Memory bandwidth, not arithmetic, limits most
loops over big arrays. Use `u8`/`u16`/`u32` when the range allows: a `Vec<u32>` scans twice as fast
as a `Vec<u64>` once it no longer fits in cache, and NEON processes 16 `u8`s or 4 `u32`s per
instruction. Indices into a `Vec` of under 4 billion items fit in `u32`; a graph with
`Vec<u32>` adjacency uses half the memory of `Vec<usize>`. Accumulate in a wider type
(ex07's `sum_bytes` reads `u8`, sums 4,096-byte chunks in `u32`, widens to `u64` once per chunk).

**Branch prediction.** The CPU guesses the direction of every branch and speculatively executes
ahead; a wrong guess throws away ~15-20 cycles of work. Loops over *random* data with a
data-dependent `if` mispredict up to half the time. Remedies: make the branch predictable (sort
or partition the data first), or make it disappear: compute both sides and select
(`csel`/`cmov`), or turn the condition into arithmetic:

```rust
// Branchy:     if x >= t { sum += x as u64 }
// Branchless:  multiply by 0 or 1
fn sum_at_least(xs: &[u8], t: u8) -> u64 {
    xs.iter().map(|&x| u64::from(x) * u64::from(x >= t)).sum()
}
```

Honest measurement (ex14): on this machine the branchy and branchless versions both ran in 61 µs
on random *and* sorted data, because LLVM had already turned the branchy loop into vectorized
selects. The compiler often beats you to it; that is why you measure instead of assuming. Where
it can't (complex loop bodies, early exits, binary search), `std::hint::select_unpredictable(cond,
a, b)` (stable since 1.88) asks for a conditional move explicitly, and std's own `binary_search_by`
uses it. ex10 measured a branchless binary search ~20% faster than the classic one at every size
from 64 to 1M elements, and a linear scan fastest of all for 8 elements.

**Bounds-check elimination.** Every `v[i]` is `if i >= v.len() { panic } else { *ptr.add(i) }`.
The check itself is a cheap, perfectly predicted branch. The real cost is that a possible panic
in the middle of a loop forbids vectorizing and reordering it. Ways to remove checks *without
`unsafe`*, best first:

```rust
// 1. Iterators: no indices, no checks. zip stops at the shorter slice.
let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();

// 2. Re-slice up front: one check, then the compiler knows b.len() == a.len().
let b = &b[..a.len()];
for i in 0..a.len() { /* a[i], b[i]: checks removed */ }

// 3. assert! the relationship once, before the loop (also documents the precondition).
assert_eq!(a.len(), b.len());

// 4. Fixed-size chunks: each chunk has exactly N elements, known at compile time.
for (x, y) in a.chunks_exact(8).zip(b.chunks_exact(8)) { /* x[0..8] unchecked */ }
// 4b. as_chunks (stable since 1.88): the chunk is a real array &[f32; 8].
let (chunks, tail) = a.as_chunks::<8>();
```

`get_unchecked` (unsafe) exists, but you almost never need it; if you think you do, check the
assembly first.

**Autovectorization and floating-point.** LLVM vectorizes simple loops over slices automatically:
integer sums, element-wise `a[i] = b[i] * c[i]`, min/max, comparisons and counts. It will *not*
vectorize a floating-point reduction like `sum += a[i] * b[i]`, because float addition is not
associative and reordering would change the result. You can grant permission yourself by using
several independent accumulators (you choose the reordering):

```rust
fn dot_chunks(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    let (ca, ra) = a.as_chunks::<8>();
    let (cb, rb) = b.as_chunks::<8>();
    let mut acc = [0.0f32; 8];               // 8 independent partial sums
    for (x, y) in ca.iter().zip(cb) {
        for i in 0..8 {
            acc[i] += x[i] * y[i];           // becomes 2 x 4-lane NEON multiply-adds
        }
    }
    let tail: f32 = ra.iter().zip(rb).map(|(x, y)| x * y).sum();
    acc.iter().sum::<f32>() + tail
}
```

Measured (ex07, 1M `f32`): indexed loop 1.01 ms, `zip().sum()` 1.01 ms, 8 accumulators
**0.113 ms: 9x faster**, same algorithm. The result differs from the serial sum in the last bits,
so tests compare floats with a tolerance.

**Explicit SIMD.** When autovectorization isn't enough:

- `std::simd` (portable SIMD: `f32x8`, `u8x16`, lane-wise ops, reductions) is **nightly-only**
  (`#![feature(portable_simd)]`). It is the future, not yet stable.
- `core::arch::{aarch64, x86_64}` intrinsics are stable and `unsafe`, one function per
  instruction (`vfmaq_f32`, `_mm256_fmadd_ps`). Gate by target and, on x86, by runtime detection:

```rust
#[cfg(target_arch = "x86_64")]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
        // SAFETY: we just checked the CPU supports these features.
        return unsafe { dot_avx2(a, b) };
    }
    dot_portable(a, b)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn dot_avx2(a: &[f32], b: &[f32]) -> f32 {
    use std::arch::x86_64::*;
    // 8 lanes at a time: _mm256_loadu_ps, _mm256_fmadd_ps, then a horizontal sum.
    todo!()
}

fn dot_portable(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
```

(`std::arch::is_aarch64_feature_detected!` exists for ARM. NEON is always available on aarch64.)
Intrinsics are Module 11-level `unsafe` code; reach for them last, after layout and
autovectorization.

### 3.7 Inlining

Inlining replaces a call with the function's body. It removes call overhead, but more importantly
it lets the optimizer see through the call: constant-fold arguments, remove bounds checks, and
vectorize across what used to be a call boundary.

- Generic functions and functions in the same crate are inlinable already. Non-generic functions
  in *another* crate are only inlinable with `#[inline]` (or with LTO); recent compilers also
  make very small leaf functions cross-crate-inlinable automatically.
- `#[inline]` is a hint. `#[inline(always)]` is a stronger hint (use rarely: forcing big functions
  inline bloats code and can slow things down through instruction-cache misses).
- `#[inline(never)]` keeps a function out of line: useful to make it visible in profiles and
  assembly, or to keep a rarely-used big body out of a hot caller.
- `#[cold]` tells the optimizer a function is unlikely to be called: callers lay out the hot path
  as the fall-through. Combine with `#[inline(never)]` for error paths:

```rust
pub fn get_or_die(v: &[u32], i: usize) -> u32 {
    if i >= v.len() {
        out_of_range(i, v.len()); // the hot path stays tiny; this is moved out of the way
    }
    v[i]
}

#[cold]
#[inline(never)]
fn out_of_range(i: usize, len: usize) -> ! {
    panic!("index {i} out of range for length {len}");
}
```

std does exactly this: `panic_bounds_check` is a cold, never-inlined function. Clippy's
`missing_inline_in_public_items` (restriction) exists, but blanket `#[inline]` on everything is not
a best practice; add it to small, hot, non-generic functions in libraries.

### 3.8 Hashing

`HashMap::new()` uses `RandomState`: SipHash-1-3 with random keys per map. It's designed so an
attacker who controls the keys (HTTP headers, user names) can't force every key into one bucket
(HashDoS). The price is speed: for small keys like `u32` or short strings, hashing dominates the
cost of `insert`/`get`. When the keys are not attacker-controlled (parsed input files, compiler internals,
your own ids), use a faster hasher:

```rust
use std::collections::HashMap;
use std::hash::BuildHasherDefault;
// With the `rustc-hash` crate:  use rustc_hash::FxHashMap;
// With `ahash`:                 use ahash::AHashMap;
type FxHashMap<K, V> = HashMap<K, V, BuildHasherDefault<FxHasher>>; // what you build in ex15

let mut m: FxHashMap<u32, u32> = FxHashMap::default(); // not ::new() — that's RandomState-only
```

FxHash (used inside rustc) is one rotate, one xor, one multiply per 8 bytes. Measured (ex15):
counting 200,000 `u32` keys, SipHash 3.2 ms vs FxHash 0.97 ms (3.3x); word frequencies keyed by
`&str`, 2.9 ms vs 1.75 ms. Options: `rustc-hash` (FxHash), `ahash` (fast, uses AES instructions,
some DoS resistance), `foldhash` (the default hasher of the `hashbrown` crate today).

And remember the bigger lever from ex09: **if the keys are small integers, don't hash at all.** A
`[u32; 26]` for letter counts was 8x faster than a `HashMap<char, u32>` (0.87 ms vs 7.1 ms);
2-letter node names map to `0..676` with arithmetic; a `[bool; 256]` is a set of bytes; a
`u64` is a set of 64 small integers; a `Vec<u64>` bitset (ex13) intersected 33,000-member sets in
0.67 µs vs 379 µs for `HashSet` (over 500x).

### 3.9 Dynamic dispatch in hot loops

`Box<dyn Shape>` is a 16-byte fat pointer (data pointer + vtable pointer); each element is a
separate heap allocation, and each `area()` call is an indirect call the optimizer cannot inline.

```text
Vec<Box<dyn Shape>>                         Vec<ShapeEnum>  (24 bytes each, inline)
[ (data*, vtable*) ][ (data*, vtable*) ]    [tag|  payload  ][tag|  payload  ]...
      |        '--> vtable: [drop, size, align, area*]
      '--> heap: Circle { r }                match tag -> inlined area() per variant
```

Alternatives, in order of increasing speed:

1. **Enum dispatch**: a closed set of types becomes an `enum`; `area` is a `match`, every arm
   inlined, elements stored inline in the Vec.
2. **Generics**: `fn total<S: Shape>(xs: &[S])` is monomorphized per type, fully inlined.
3. **Buckets by type**: one `Vec` per concrete type (SoA at the type level); no dispatch at all
   inside the loops.

Measured (ex16, 1M shapes): `Vec<Box<dyn Shape>>` 2.41 ms, `Vec<ShapeEnum>` 0.89 ms, buckets
0.90 ms. Keep `dyn` at the edges (plugin boundaries, strategies chosen from config) and call it
once per *batch*, not once per element. (Module 06 covers the mechanics of vtables.)

### 3.10 Parallelism

Use more cores only *after* the single-threaded code is good: parallelizing wasteful code just
wastes more cores. The workhorse is **rayon**: change `iter()` to `par_iter()` and it splits the
work over a thread pool with work stealing.

```rust
use rayon::prelude::*;

let total: u64 = data.par_iter().map(|&x| expensive(x)).sum();
data.par_iter_mut().for_each(|x| *x = x.sqrt());
let freq = lines
    .par_iter()
    .fold(HashMap::new, |mut m, line| { /* count into m */ m })    // per-thread maps
    .reduce(HashMap::new, |mut a, b| { for (k, v) in b { *a.entry(k).or_insert(0) += v; } a });
```

With only std, `std::thread::scope` (Module 09) lets threads borrow from the caller's stack:
split with `chunks` / `chunks_mut`, give each thread a local accumulator, combine at the end
(ex17). Rules of thumb:

- **No shared hot counters.** Threads hammering one `AtomicU64` or `Mutex<HashMap>` bounce its
  cache line between cores and can be slower than one thread. Accumulate locally, merge once.
- **False sharing**: two threads writing *different* variables that sit in the same cache line
  still bounce it. Pad per-thread slots to the line size (`#[repr(align(128))]`, or crossbeam's
  `CachePadded`).
- **Spawning costs.** Measured (ex17): summing 1,000 numbers takes 83 ns serially and 116 µs with
  10 freshly spawned threads. For 16M numbers, 10 threads took 1.20 ms vs 2.30 ms serially: only
  ~2x, because summing is memory-bandwidth-bound, not compute-bound. Word counting (compute-bound)
  scaled ~5x on 10 cores. Amdahl again: the merge step is serial.

### 3.11 I/O

**Output.** Rust's `stdout` is line-buffered (a `LineWriter`) *even when redirected to a file*, and
every `println!` locks it. Printing a million lines = a million locks and a million `write`
syscalls. Fix: lock once, buffer, and flush at the end:

```rust
use std::io::{self, BufWriter, Write};

fn main() -> io::Result<()> {
    let stdout = io::stdout().lock();          // lock once
    let mut out = BufWriter::new(stdout);      // 8 KiB buffer: one write(2) per 8 KiB
    for i in 0..1_000_000 {
        writeln!(out, "{i}")?;
    }
    out.flush()?;                              // Drop also flushes, but ignores errors
    Ok(())
}
```

Measured (ex11, 100,000 lines to a file): unbuffered 2.97 s, `BufWriter` 6.3 ms (~470x),
formatting by hand into one `Vec<u8>` and a single `write_all` 3.5 ms.

**Input.** For small inputs (KB to a few MB), read the whole file at once:
`std::fs::read_to_string(path)?` (validates UTF-8 once) or `std::fs::read(path)?` (raw bytes, no
validation). For large streams, wrap the file in `BufReader` and reuse one `String` with
`read_line` (ex: broken/b01), rather than `lines()`, which allocates a `String` per line.
`include_str!("input.txt")` / `include_bytes!` embed the input at compile time: zero runtime I/O.

**Parse without allocating.** Work on `&str` slices or `&[u8]` of the input; never
`to_string()` a token just to parse it. ASCII input lets you skip UTF-8 decoding: `as_bytes()`,
`split(|&b| b == b'\n')`, `u8::is_ascii_digit`. A hand-written integer parser:

```rust
fn parse_u64(s: &[u8]) -> Option<u64> {
    if s.is_empty() {
        return None;
    }
    s.iter().try_fold(0u64, |acc, &b| {
        let d = b.wrapping_sub(b'0');            // non-digits wrap to >= 10
        if d >= 10 {
            return None;
        }
        acc.checked_mul(10)?.checked_add(u64::from(d))
    })
}
```

Measured (ex08, 200,000 lines): `lines().map(|l| l.trim().to_string()).parse()` 5.9 ms,
`lines().map(str::parse)` 2.6 ms, a byte scanner that extracts every integer 1.6 ms.

### 3.12 Precompute and memoize

The fastest code is code that doesn't run. Three time scales:

- **Compile time**: `const fn` + `const`/`static` tables (ex12 builds a 256-entry popcount table
  at compile time; `const fn` can't use `for`, so it uses `while`). `include_bytes!` embeds data.
- **Startup**: prefix sums make every range-sum query O(1); sort once so later searches are
  binary; build an index (`HashMap` from name to id) once and use ids afterwards.
- **Runtime memoization**: cache results of pure functions keyed by their arguments. A "stones" puzzle
  (each stone splits or transforms every blink) has ~6.6 x 10^13 stones after 75 blinks of the example, but only a few thousand
  distinct `(stone, blinks_left)` states. Memoized, it takes 0.3 ms.

### 3.13 The performance checklist

When a program is slow, walk this list in order:

1. Is the algorithm right? (State explosion → memoize or count multiplicities; repeated scans
   → index or sort once; BFS on a grid → flat `Vec<bool>` visited, `VecDeque` queue.)
2. Is it a `--release` build?
3. Does the hot loop allocate? (`to_string`, `collect`, `clone`, `format!`, `Vec::new()` inside.)
4. Is it hashing small keys? (Array index, bitset, or FxHash.)
5. Is the grid `Vec<Vec<char>>` or the set `HashSet<(i32, i32)>`? (Flat `Vec<u8>`, `Vec<bool>`.)
6. Is output going through `println!` per line? (`BufWriter` + `lock()`.)
7. Only now: profile with samply and look at the widest plateau.

## 4. Under the hood

**`Vec` growth** (`library/alloc/src/raw_vec/mod.rs`): when `push` finds `len == cap`, it calls
`grow_amortized`, which picks `max(cap * 2, len + 1, MIN_NON_ZERO_CAP)`. `MIN_NON_ZERO_CAP` is 8
for 1-byte elements, 4 for elements up to 1 KiB, 1 above that (which is why a `Vec<i32>` went 4, 8,
16, 32...). Doubling makes `push` amortized O(1): the total copying for n pushes is under 2n
elements. `realloc` can sometimes grow in place, avoiding the copy.

**`HashMap`** (`library/std/src/collections/hash/map.rs`) is a wrapper around the `hashbrown`
crate, a Rust port of Google's SwissTable. Each slot has a 1-byte control tag (7 bits of the
hash, or empty/deleted); a lookup hashes the key once, then compares a whole group of control bytes
at once (16 with SSE2 on x86-64, 8 with NEON on aarch64 or the portable fallback), and only
compares full keys on a tag match. This is why it's fast, and why the *hash function* is often the dominant cost for
small keys.

**`BufWriter`** (`library/std/src/io/buffered/bufwriter.rs`): a `Vec<u8>` (default 8 KiB) plus the
inner writer. Small writes are `memcpy`'d into the buffer; when a write doesn't fit, the buffer is
flushed; writes larger than the buffer go straight to the inner writer. `into_inner()` flushes and
returns the writer (or an `IntoInnerError` holding both the error and the `BufWriter`). Its `Drop`
flushes but *discards* errors, which is why you call `flush()` explicitly.

**`Stdout`** (`library/std/src/io/stdio.rs`): a global `ReentrantLock<RefCell<LineWriter<StdoutRaw>>>`.
`print!` locks it per call. `stdout().lock()` returns a `StdoutLock<'static>` you can hold.
`LineWriter` flushes whenever the written data contains a `\n`.

**`black_box`** (`library/core/src/hint.rs`) is a compiler intrinsic. The optimizer treats the
value as escaping to unknown code, so it must be materialized and anything it points to may be
read.

**The global allocator**: `std::alloc::System` forwards to the platform's `malloc` (libmalloc on
macOS). Replacing it with `#[global_allocator]` is one static. Exercises use that hook to count
allocations; production services sometimes swap in `mimalloc` or `jemalloc` (crates `mimalloc`,
`tikv-jemallocator`) for allocation-heavy workloads, a "free" 5-20% when malloc dominates.

**Sizes worth knowing** (64-bit, verified with `size_of`):

| Type                         | Size | Why                                          |
|------------------------------|------|----------------------------------------------|
| `Vec<T>`, `String`           | 24   | ptr, cap, len                                |
| `&[T]`, `&str`, `Box<str>`   | 16   | ptr, len                                     |
| `Box<dyn Trait>`             | 16   | data ptr, vtable ptr                         |
| `Option<Box<str>>`           | 16   | null-pointer niche: `None` costs nothing     |
| `Option<u16>`                | 4    | no niche in `u16`: a tag + padding           |
| `Option<NonZeroU16>`         | 2    | niche: 0 means `None`                        |
| `char`                       | 4    | a Unicode scalar; an ASCII byte is 1 (`u8`)  |
| `BuildHasherDefault<_>`      | 0    | zero-sized: no per-map random state          |

## 5. Idiomatic Rust

| Don't                                                    | Do                                                         | Lint |
|----------------------------------------------------------|------------------------------------------------------------|------|
| `for i in 0..v.len() { v[i] ... }`                       | `for x in &v` / `iter().zip()` / `enumerate()`             | `needless_range_loop` |
| `let v: Vec<_> = it.collect(); v.len()`                  | `it.count()`; pass iterators instead of Vecs               | `needless_collect` (nursery) |
| `map.get(&key.clone())` / `.to_string()` to look up      | look up by `&str` / `&[u8]` via `Borrow`                   | `redundant_clone` (nursery), `unnecessary_to_owned` |
| `s += &format!("{x},")`                                  | `write!(s, "{x},")` with `std::fmt::Write`                 | `format_push_string` (pedantic) |
| `iter.map(|x| format!(..)).collect::<String>()`          | a loop with `write!` into one `String`                     | `format_collect` (pedantic) |
| `opt.unwrap_or(String::from("x"))`                       | `opt.unwrap_or_else(|| ...)` (lazy)                        | `or_fun_call` (nursery) |
| `Vec::with_capacity(n)` then `v.resize(n, 0)`            | `vec![0; n]` (calloc: zeroed pages for free)              | `slow_vector_initialization` |
| manual index-copy loop                                   | `copy_from_slice` / `extend_from_slice`                    | `manual_memcpy` |
| `Vec<Box<T>>` for sized `T`                              | `Vec<T>`                                                   | `vec_box` |
| enum with one huge variant                               | `Box` the large variant's payload                         | `large_enum_variant` |
| `.iter().filter(|&&b| b == x).count()` on bytes in hot code | fine, or `memchr`/`bytecount` crates for huge inputs      | `naive_bytecount` (pedantic) |
| `chunks_exact(8)` with a constant size                   | `as_chunks::<8>()` (arrays, not slices)                    | `chunks_exact_to_as_chunks` |
| `println!` in a loop                                     | `BufWriter::new(stdout().lock())` + `writeln!`             | — |
| `HashMap<char, u32>` for letters                         | `[u32; 26]`                                                | — |
| `#[inline(always)]` everywhere                           | measure; `#[inline]` on small hot cross-crate fns; `#[cold]` on error paths | — |

Two habits that keep code both idiomatic and fast:

- **Accept borrowed, return owned only when necessary.** Take `&[T]`/`&str`, not `Vec<T>`/`String`
  (clippy `needless_pass_by_value`, pedantic); offer `fn foo_into(&self, out: &mut Vec<T>)`
  variants for hot paths, like std's `read_to_end(&mut Vec<u8>)`.
- **Make the fast path the readable path.** Iterators, `chunks_exact`, `with_capacity`, `clear()`
  and borrowed lookups are both the idiomatic *and* the fast way. Reach for `unsafe`
  (`get_unchecked`, intrinsics) only with a benchmark and an assembly listing that justify it.

## 6. Performance notes

Summary of what the exercises measured on an M2 Pro (median of 20-50 runs, release build):

| Change                                              | Before     | After      | Speedup |
|-----------------------------------------------------|------------|------------|---------|
| ex07 f32 dot, 1 accumulator → 8 (as_chunks)         | 1.01 ms    | 0.113 ms   | 9x      |
| ex09 `HashMap<char,u32>` → `[u32; 26]`              | 7.1 ms     | 0.87 ms    | 8x      |
| ex11 file output, unbuffered → `BufWriter`          | 2.97 s     | 6.3 ms     | ~470x   |
| ex13 `HashSet` intersection → bitset                | 379 µs     | 0.67 µs    | >500x   |
| ex15 SipHash → FxHash (`u32` keys)                  | 3.2 ms     | 0.97 ms    | 3.3x    |
| ex16 `Vec<Box<dyn>>` → `Vec<enum>`                  | 2.41 ms    | 0.89 ms    | 2.7x    |
| ex06 SoA conditional store → select                 | 1.45 ms    | 0.47 ms    | 3x      |
| ex08 `to_string` + `parse` → byte scanner           | 5.9 ms     | 1.6 ms     | 3.6x    |
| ex18 `Vec<Vec<char>>` + `HashSet` → flat `Vec<u8>`  | 1.65 ms    | 0.37 ms    | 4.4x    |
| ex12 stones ×25, simulate → memoize             | 340 µs     | 76 µs      | 4.5x (×75: impossible → 0.3 ms) |
| ex14 branchy → branchless sum                       | 61 µs      | 61 µs      | 1x (LLVM already did it) |

What is zero-cost and what isn't:

- **Zero-cost:** iterators and closures (compile to the same loop as indexing, often better),
  generics (monomorphized), newtypes, `Option<&T>`/`Option<Box<T>>` (niche), `#[derive]`d trait
  impls, `?` on the happy path, slicing (a pointer add plus one check).
- **Not free:** heap allocation, `clone()` of heap data, `dyn` calls in tight loops, SipHash,
  `format!`, UTF-8 decoding via `chars()` when bytes would do, `Rc`/`Arc` refcount traffic
  (especially `Arc` across threads), `RefCell` borrow-flag checks, `Mutex` locks, bounds checks that
  block vectorization, integer overflow checks in debug builds.

## 7. Common compiler errors

Performance refactors (reusing buffers, removing clones, parallelizing) are exactly where you meet
the borrow checker. Each of these has a "make it compile" file in `broken/` with a fixed,
explained version in `solutions/src/broken_fixed/`.

**E0502 — reusing a buffer while borrows into it are alive** (`broken/b01`). You keep a
`Vec<&str>` across iterations, pointing into a `line: String` that you `clear()` and refill:

```text
error[E0502]: cannot borrow `line` as mutable because it is also borrowed as immutable
```

Cause: the `&str`s would point into overwritten (or reallocated and freed) memory. Fix: don't keep
borrows across the refill. Count directly, store byte ranges (`Vec<Range<usize>>`) instead of
`&str`, or declare the Vec inside the loop.

**E0382 — `.remainder()` after the loop consumed the iterator** (`broken/b02`):

```text
error[E0382]: borrow of moved value: `ca`
   |     let ca = a.chunks_exact(4);
   |         -- move occurs because `ca` has type `ChunksExact<'_, f32>`, which does not implement the `Copy` trait
   |     for (x, y) in ca.zip(cb) {
   |                      ------- `ca` moved due to this method call
   |     let tail: f32 = ca.remainder().iter()...
   |                     ^^ value borrowed here after move
```

Fix: read `remainder()` before the loop, iterate `(&mut ca).zip(&mut cb)`, or use
`as_chunks::<4>()`, which returns `(chunks, remainder)` up front. (The compiler's suggestion to
`clone()` the iterator also works and is cheap here, but understanding the move is the point.)

**E0277 — `[T::default(); N]` needs `T: Copy`** (`broken/b03`):

```text
error[E0277]: the trait bound `T: Copy` is not satisfied
```

A repeat expression copies one value bitwise N times, which is only sound for `Copy` types.
Fix: add `T: Copy`, or build the array with `std::array::from_fn(|_| T::default())`.

**E0521 — `thread::spawn` with borrowed data** (`broken/b04`):

```text
error[E0521]: borrowed data escapes outside of function
   |                  `data` escapes the function body here
   |                  argument requires that `'1` must outlive `'static`
note: `'static` lifetime requirement from `spawn` introduced here
```

Fix: `std::thread::scope(|s| { s.spawn(...) })`. Scoped threads are joined before `scope`
returns, so they may borrow. (A related error, E0373 "closure may outlive the current function,
but it borrows ...", appears when a closure passed to `spawn` borrows a *local variable*; adding
`move` fixes that one, but not this one, because what is moved is itself a borrow.)

**E0599 — `FxHashMap::new()`**: `new` is only defined for `HashMap<K, V, RandomState>`. With a
custom hasher, use `FxHashMap::default()` or `HashMap::with_hasher(Default::default())`.

## 8. Day-by-day plan (7 days, 1.5-3 h/day)

Spaced repetition: each day ends with review drills from earlier modules (the drill numbers refer
to those modules' `drills.md`). This module's own drills are in `drills.md` with a 1/3/7/14-day
schedule.

**Day 1 — Measuring.** Read sections 1, 2, 3.1-3.3 (45 min). Exercises ex01 (harness, Amdahl) and
ex02 (word counter) (60 min). Run the ex02 benchmark in release mode; then profile it with
`samply record cargo test --release -p m13-solutions ex02 -- --ignored` and find
`HashMap::insert` and `malloc` in the flame graph (20 min). Drills 1-2. Review: Module 05 drills
(any two).

**Day 2 — Allocation.** Read 3.4-3.5 (40 min). Exercises ex03, ex04, ex05 (75 min). Try the
release-profile knobs (`lto`, `codegen-units = 1`) on the ex02 benchmark and write down the
numbers. Drills 3-4, plus drills 1-2 again (day-1 repetition). Review: Module 02 drills (slices).

**Day 3 — Data layout and bounds checks.** Read 3.6 (45 min). Exercises ex06, ex07 (60 min).
Use `cargo asm` or godbolt to compare `dot_indexed` and `dot_chunks`, find the `mla`/`fmla`
vector instructions. Try the conditional-store version of `step` and measure (15 min). Drills 5-6.
Review: Module 08 drills.

**Day 4 — Parsing and lookup tables.** Read 3.11-3.12 (30 min). Exercises ex08, ex09, ex10
(75 min). Rewrite the input parsing of one of your own earlier programs with the `ints` iterator and
time it. Drills 7-8, plus drills 3-4 (day-3 repetition for drills from day 2: due today). Project
milestone 1.

**Day 5 — Output, memoization, bitsets.** Read 3.7-3.8 (30 min). Exercises ex11, ex12, ex13
(75 min). Drills 9-10, plus drills 1-2 and 5-6 (spaced repetition). Project milestone 2.

**Day 6 — Branches, hashing, dispatch.** Read 3.9 and section 4 (35 min). Exercises ex14, ex15,
ex16 (75 min). Drills 11-12, plus 7-8. Review: Module 06 drills (dispatch). Project milestone 3.

**Day 7 — Parallelism and the grid.** Read 3.10, 3.13, sections 5-7 (40 min). Exercises ex17,
ex18 (60 min). The `broken/` files (15 min). Drills 13-14, plus 1-4 (day-7 repetition for the
first drills). Answer the self-check questions without looking. Project milestone 4 and stretch
goals in the following days.

After the module: keep drills 3, 7, 10 and 12 in your weekly rotation (day 14, then monthly);
they are the ones you will type most often in everyday Rust.

## 9. Self-check questions

1. A function takes 30% of the runtime. You make it 3x faster. What's the overall speedup? What's
   the best you could ever get from optimizing it?
<details><summary>Answer</summary>

`1 / (0.7 + 0.3 / 3) = 1 / 0.8 = 1.25x`. Ceiling: `1 / 0.7 ≈ 1.43x`, even if the function took
zero time.
</details>

2. Why does a benchmark need `black_box` on both its input and its output?
<details><summary>Answer</summary>

Output: if the result is unused, the optimizer deletes the computation as dead code. Input: if
the input is a compile-time constant, the optimizer may compute the result at compile time
(constant folding). Either way you'd be timing nothing.
</details>

3. Why do timing harnesses report the median rather than the mean?
<details><summary>Answer</summary>

Timing noise is one-sided: interrupts, context switches and cache pollution only make runs
slower. A few slow outliers drag the mean up a lot but barely move the median.
</details>

4. `Vec::clear()` vs `v = Vec::new()` inside a loop: what's the difference in allocations?
<details><summary>Answer</summary>

`clear()` sets the length to 0 but keeps the allocated capacity, so later pushes reuse it with no
allocation. `Vec::new()` drops the old buffer (a free) and starts with capacity 0, so the next
pushes allocate and grow again, every iteration.
</details>

5. Why won't LLVM vectorize `for i in 0..n { sum += a[i] * b[i] }` for `f32`, and how do you fix it
   without `unsafe`?
<details><summary>Answer</summary>

Float addition isn't associative; vectorizing reorders the additions and changes the result, which
LLVM won't do without permission (no fast-math in Rust). Use several independent accumulators
(e.g. `chunks_exact(8)`/`as_chunks::<8>()` with `[f32; 8]` partial sums): you chose the order, so
the compiler can map the accumulators onto vector lanes.
</details>

6. When is SoA better than AoS, and when is it worse?
<details><summary>Answer</summary>

Better when hot loops touch a subset of fields for many elements (every loaded byte is useful, and
consecutive values of one field map onto SIMD lanes). Worse when you access whole elements at
random positions: AoS gets all fields of one element in one or two cache lines, while SoA needs
one cache line per field.
</details>

7. Name three ways to remove bounds checks without `unsafe`.
<details><summary>Answer</summary>

Iterators (`iter`, `zip`, `enumerate`) instead of indices; re-slicing up front
(`let b = &b[..a.len()]`) or `assert!`ing the length relation before the loop; fixed-size chunks
(`chunks_exact(N)`, `as_chunks::<N>()`) whose length is known at compile time.
</details>

8. Why is `println!` in a loop slow, even when stdout is redirected to a file?
<details><summary>Answer</summary>

Each call locks the global stdout, and Rust's stdout is always line-buffered (`LineWriter`), so
each line becomes at least one `write` system call. Lock once and wrap in `BufWriter` to batch
writes into 8 KiB chunks.
</details>

9. When is it wrong to replace SipHash with FxHash?
<details><summary>Answer</summary>

When an attacker controls the keys (network input, user-provided names): with a fixed,
non-randomized hash they can craft many colliding keys and turn O(1) operations into O(n)
(HashDoS). For trusted data (trusted input, internal ids), a fast hasher is fine.
</details>

10. What do `#[cold]` and `#[inline(never)]` achieve on an error-reporting function?
<details><summary>Answer</summary>

`#[cold]` tells the optimizer the call is unlikely, so callers lay out the hot path as the
fall-through and optimize for it; `#[inline(never)]` keeps the (usually large) formatting and
panic code out of the hot caller, keeping it small and instruction-cache friendly.
</details>

11. Your parallel version with 10 threads is only 2x faster than serial for summing a big array.
    Why?
<details><summary>Answer</summary>

Summing is memory-bandwidth-bound: each element needs one load and one add, and a few cores
already saturate the memory bus. More threads can't fetch data faster. Compute-heavy work per
element scales much better. Also count the serial parts (spawning, merging): Amdahl.
</details>

12. A `Vec<Vec<char>>` grid vs a `Vec<u8>` grid: list three costs the first one pays.
<details><summary>Answer</summary>

One heap allocation per row (plus the outer Vec); 4 bytes per cell instead of 1 (4x the memory
bandwidth and cache footprint); a double indirection per access (outer Vec → row pointer → cell),
with rows scattered over the heap; plus `chars()` decoding while parsing.
</details>

## 10. Further reading

- *The Rust Performance Book*, Nicholas Nethercote — nnethercote.github.io/perf-book. The
  single best Rust-specific reference: build configuration, profiling, heap allocations, hashing,
  I/O, bounds checks.
- std docs: `std::hint::black_box`, `std::hint::select_unpredictable`, `slice::chunks_exact`,
  `slice::as_chunks`, `std::io::BufWriter`, `std::thread::scope`, `std::alloc::GlobalAlloc`.
- The Cargo Book, "Profiles" chapter (all release-profile knobs and their defaults).
- The rustc book, "Profile-guided Optimization" and "Codegen options" (`target-cpu`, `lto`).
- *criterion.rs* user guide — bheisler.github.io/criterion.rs/book.
- samply — github.com/mstange/samply; cargo-flamegraph — github.com/flamegraph-rs/flamegraph;
  cargo-show-asm — github.com/pacak/cargo-show-asm; Compiler Explorer — godbolt.org.
- *Algorithms for Modern Hardware*, Sergey Slotin — en.algorithmica.org/hpc (branchless binary
  search, SIMD, cache effects; C++, but directly transferable).
- *What Every Programmer Should Know About Memory*, Ulrich Drepper (2007) — the deep dive on caches.
- Agner Fog's optimization manuals (agner.org/optimize) — instruction latencies, microarchitecture.
- Mike Acton, "Data-Oriented Design and C++", CppCon 2014 (talk).
- *Rust for Rustaceans*, Jon Gjengset — chapters on performance-relevant API design and unsafe.
- *Rust Atomics and Locks*, Mara Bos — for the concurrency side (false sharing, atomics costs).
