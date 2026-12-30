# Project 21 — `mapreduce`: a parallel map-reduce engine, from scoped threads to pools to pipelines

You will build a small MapReduce engine and run two classic jobs on it: **word count** and an
**inverted index**. The engine partitions input, runs the *map* function on scoped threads that **borrow**
the input (no copying, no `Arc`), shuffles the emitted pairs into reducer partitions by hash, and runs
*reduce* in parallel. Then you rebuild the execution layer twice: as a **thread pool** (a queue plus `Condvar`,
where borrowing is no longer possible and you will feel why) and as a **pipeline** of stages connected by
bounded channels. You measure everything: contention vs per-thread maps, speed-up vs Amdahl's prediction.

**Difficulty:** ★★★★☆ · **Estimated time:** 14–20 hours ·
**Prerequisites:** [Module 05 — collections, iterators, closures](../modules/05-collections-iterators-closures/README.md),
[Module 06 — traits & generics](../modules/06-traits-generics/README.md),
[Module 08 — smart pointers](../modules/08-smart-pointers-interior-mutability/README.md),
[Module 09 — concurrency](../modules/09-concurrency/README.md).
Helpful: [project 19 `chatd`](19-chatd.md) (channels) and [project 20 `lockfree`](20-lockfree.md) (atomics).

## What you will learn

| Rust concept | Where it bites in THIS project | The question you must be able to answer afterward |
|---|---|---|
| `thread::scope` and borrowing local data | Mappers read `&[Doc]` that lives in `main` | Why does `scope` let threads borrow non-`'static` data, and what does it guarantee at the closing brace? |
| `Send`/`Sync` bounds on generic closures | `M: Fn(&I) -> Vec<(K, V)> + Sync`, `K: Send` ... | Why is `Sync` needed on the *closure* when several threads call the same `&M`, but only `Send` on the pairs it returns? |
| Generic API design: unconstrained type parameters, associated types | `Job<M, R>` needs `I, K, V, O` | Why does `impl<I, K, V, O, M, R> Job<M, R>` give E0207, and which three designs fix it? |
| `Arc` vs borrowing | Pool tasks are `'static`; scoped tasks are not | When is cloning an `Arc` the *price* of a design choice rather than a convenience? |
| `Mutex<HashMap>` vs per-thread data merged later | Combiner design | Why is "no sharing" faster than "fine-grained sharing", and what does merging cost? Where is the crossover? |
| `RwLock`, `Condvar` | Read-mostly config/stop-words; the pool's work queue | Why must a `Condvar` wait be in a `while` / `wait_while` loop? What is a spurious wake-up? |
| Hashing: `RandomState` vs `DefaultHasher::new()`, `Hash`/`Eq` contract | Partitioning keys to reducers | Why does partitioning with a *per-map* `RandomState` silently corrupt results? |
| Moving vs cloning data across a shuffle | Mapper output buckets handed to reducers | Which step in your engine *moves* every `(K, V)` and where would a `.clone()` double memory? |
| Atomics for progress counters | `AtomicUsize` records-mapped read by a monitor thread | Which `Ordering` does a pure counter need, and why is that not enough to publish data? |
| Panics across threads, `JoinHandle::join` | A mapper panics mid-job | What does the engine return, and are other threads left running? |
| Measuring honestly | `Instant`, `available_parallelism`, Amdahl | What would make your speed-up numbers lie (debug builds, thermal state, hyperthreads, one input)? |

## Ground rules

1. **Std only.** No `rayon`, `crossbeam`, `dashmap`, `threadpool`, `num_cpus`. Use `std::thread::available_parallelism()`.
2. **No `unwrap()`/`expect()` in library code.** Lock results: define a policy (recover with `into_inner`, or return `JobError::Poisoned`). Join results: surface panics as `JobError::WorkerPanicked`.
3. **Release builds for every measurement.** A debug-build benchmark is not a benchmark.
4. **Borrow first.** v1 uses `thread::scope` and must not use `Arc` for the input data at all. `Arc` appears only in the pool variant, as the *cost* you analyse.
5. **No `clone()` of keys/values/documents in the engine** (shuffle and reduce *move*). If you believe you need one, write the compiler error you are avoiding in a comment first.
6. **Deterministic output.** Results are returned sorted by key (document why sorting is a design cost), so tests can compare exact vectors regardless of thread count.
7. **No `sleep` for synchronisation**; sleeps are allowed only in the progress monitor's *display* cadence, and even there prefer `Condvar::wait_timeout`.

**Forbidden shortcuts (and why):**

| Do not use | Why |
|---|---|
| `par_iter`-like helper crates | It is the thing you are building. |
| `Arc<Vec<Doc>>` + `thread::spawn` for v1 | Hides the lesson of scoped borrowing. You may build it *afterwards* as a comparison. |
| `HashMap::new().hasher()` / `RandomState` to choose a partition | Each `RandomState` has different keys; two maps disagree on every key's hash (Lab E). |
| `String::split_whitespace` for the tokenizer in the word-count job | Hand-roll tokenization with `char_indices`/`is_alphanumeric` and lowercase *without allocating per char*; this teaches borrowed `&str` slices flowing through a pipeline (a `Cow<str>` stretch builds on it). |
| `Mutex<Vec<(K, V)>>` as a single global output | That is the contention baseline you build *on purpose* and then beat. |
| `unsafe` | Not needed in the engine, pool or pipeline; if you think it is, read the error you are getting again. The single exception is the counting allocator in the allocation check (test/bench binary only). |

## Concept labs

Do each lab BEFORE the milestone that needs it. Type snippets by hand in a scratch directory under `/tmp` (not your project) and write your **Predict** answer down before running.

### Lab A — Deliberately broken: two scoped threads writing one `Vec` (before M1)

```rust
use std::thread;
fn main() {
    let data = vec![1, 2, 3, 4, 5, 6];
    let mut out: Vec<i32> = Vec::new();
    thread::scope(|s| {
        for chunk in data.chunks(3) {
            s.spawn(|| out.push(chunk.iter().sum()));
        }
    });
    println!("{out:?}");
}
```

**Predict:** error **E0499** (two closures each need a unique borrow of `out`) and *which line* it points at. **Fix it three ways:** (1) `Mutex<Vec<_>>` captured by reference; (2) each thread *returns* its sum through `ScopedJoinHandle::join` and the parent collects; (3) pre-size a `Vec` and hand each thread a disjoint `&mut` via `chunks_mut`. Run (2):

```rust
use std::thread;
fn main() {
    let data = vec![1, 2, 3, 4, 5, 6];
    let sums: Vec<i32> = thread::scope(|s| {
        let hs: Vec<_> = data.chunks(3).map(|c| s.spawn(move || c.iter().sum::<i32>())).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("{sums:?} (data still usable: {})", data.len());
}
```

Note `move` here moves the *reference* `c` (a `&[i32]`, `Copy`), not the data. Which of the three would you use for the *map phase* of the engine, and why does it avoid all locking?

### Lab B — Deliberately broken: a closure that is `Send` but not `Sync` (before M1)

```rust
use std::thread;
fn run_all<F: Fn(i32) -> i32 + Send>(f: F) {
    thread::scope(|s| {
        s.spawn(|| f(1));
        s.spawn(|| f(2));
    });
}
fn main() { run_all(|x| x + 1); }
```

**Predict:** the error (**E0277**: `F` cannot be shared between threads safely) and which of the two bounds on `F` is missing. **Fix:** change `Send` to `Sync`, then ask: why is `Sync` enough here, and why would `Send` *also* be required if you called `s.spawn(move || f(1))` once? (Rule to derive: `&F: Send` iff `F: Sync`; the closures borrow `f`.) Now change the bound to `FnMut(i32) -> i32 + Sync` and read the error (**E0277**: `F` cannot be *sent* between threads, because the closures would hold `&mut F`); add `+ Send` and read the next one (**E0499**: two closures borrow `f` mutably). What does the type system say about two threads calling an `FnMut`, and why must the engine's `map` be `Fn`?

### Lab C — `Condvar` the right way (before M4)

```rust
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;
fn main() {
    let pair = Arc::new((Mutex::new(false), Condvar::new()));
    let p2 = Arc::clone(&pair);
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        *p2.0.lock().unwrap() = true;
        p2.1.notify_one();
    });
    let (m, cv) = &*pair;
    let g = cv.wait_while(m.lock().unwrap(), |ready| !*ready).unwrap();
    println!("ready = {}", *g);
}
```

**Predict** the output and *what `wait` does to the lock while it blocks*. **Explain** why the predicate lives **inside the mutex** with the data, why `wait_while` takes the guard **by value** and gives it back, and what could go wrong with `if !*ready { cv.wait(g) }` (spurious wake-ups; notification sent *before* the waiter started waiting). Then write by hand a version with `while !*g { g = cv.wait(g).unwrap(); }` and say what error you would get if you forgot to reassign `g` (ownership!).

### Lab D — `RwLock`: many readers, one writer (before M6)

```rust
use std::sync::{RwLock, TryLockError};
fn main() {
    let l = RwLock::new(5);
    let r1 = l.read().unwrap();
    let r2 = l.read().unwrap();
    println!("two readers: {} {}", *r1, *r2);
    match l.try_write() {
        Err(TryLockError::WouldBlock) => println!("writer would block"),
        other => println!("unexpected {:?}", other.is_ok()),
    }
    drop((r1, r2));
    *l.write().unwrap() += 1;
    println!("{:?}", l.try_read().map(|g| *g).ok());
}
```

**Predict** every line. **Run it.** **Explain:** how many guards may exist at once for each of `read`/`write`; what happens if a thread holding a read guard calls `write()` on the same lock (the docs say it may deadlock or panic: only ever probe this with `try_write`, never with a blocking call). Which data in `mapreduce` is read-mostly (stop-word set, partition count) and which is write-heavy (word counts)?

### Lab E — Partitioning needs a *stable* hash (before M2)

```rust
use std::collections::hash_map::{DefaultHasher, RandomState};
use std::hash::{BuildHasher, Hash, Hasher};
fn h_default(k: &str) -> u64 { let mut h = DefaultHasher::new(); k.hash(&mut h); h.finish() }
fn main() {
    let (s1, s2) = (RandomState::new(), RandomState::new());
    println!("two RandomStates agree?   {}", s1.hash_one("apple") == s2.hash_one("apple"));
    println!("same RandomState agrees?  {}", s1.hash_one("apple") == s1.hash_one("apple"));
    println!("DefaultHasher::new() agrees? {}", h_default("apple") == h_default("apple"));
    println!("available_parallelism = {:?}", std::thread::available_parallelism());
}
```

**Predict** the four lines. **Run it.** (`false`, `true`, `true`, then `Ok(N)`.) **Explain:** `RandomState` seeds every instance randomly (to resist hash-flooding); `DefaultHasher::new()` is a fixed-key SipHash. For partitioning you need *the same key -> same reducer in every mapper thread*. Why do mapper threads in the **same process** still need a shared hasher choice (a `BuildHasher` value created once and shared by `&`, or `DefaultHasher::new()`), and what exact symptom would you see in word-count output if each mapper created its own `RandomState`? Note also that `DefaultHasher`'s algorithm is *not* guaranteed stable across Rust releases: why is that fine here but not for an on-disk format?

## Requirements

### Engine API (the generic core)

```rust
pub struct Engine { pub mappers: usize, pub reducers: usize }

pub struct Job<M, R> { pub map: M, pub reduce: R }
// M: Fn(&I) -> Vec<(K, V)> + Sync        (called once per input item, from many threads)
// R: Fn(&K, Vec<V>) -> O + Sync          (called once per distinct key)

impl Engine {
    pub fn run<I, K, V, O, M, R>(&self, input: &[I], job: &Job<M, R>) -> Result<Vec<(K, O)>, JobError>
    where I: Sync, K: Hash + Eq + Ord + Send, V: Send, O: Send,
          M: Fn(&I) -> Vec<(K, V)> + Sync, R: Fn(&K, Vec<V>) -> O + Sync;
}
pub enum JobError { WorkerPanicked { phase: Phase, worker: usize }, Poisoned, ZeroWorkers }
pub enum Phase { Map, Reduce }
```

* **R1 (phases).** `run` does: split `input` into at most `mappers` contiguous chunks (balanced to within one item); map phase on scoped threads; shuffle; reduce phase on scoped threads; concatenate and sort by key.
* **R2 (shuffle).** Each mapper produces `reducers` buckets `Vec<Vec<(K, V)>>`, bucket index = stable-hash(key) mod `reducers`. The shuffle *moves* buckets: reducer `r` receives `bucket[r]` from every mapper (no cloning, no shared map). Show the type of what each reducer receives.
* **R3 (reduce).** A reducer groups its pairs by key (`HashMap<K, Vec<V>>`), calls `reduce` once per key, and returns `Vec<(K, O)>`.
* **R4 (determinism).** The result for a given input is identical for any `mappers`/`reducers` in `1..=64`, *provided* `reduce` does not depend on the order of its `Vec<V>`. For order-dependent reducers (e.g. "take the first value") your engine must preserve input order: values reach a reducer in mapper-chunk order, then emission order. Document this guarantee and test it.
* **R5 (panic safety).** A panic inside `map` or `reduce` makes `run` return `Err(WorkerPanicked { .. })` after all threads of that phase have finished (scoped threads guarantee this). No thread outlives `run`.
* **R6 (edges).** Empty input; `mappers > input.len()`; `reducers == 1`; `reducers > distinct keys`; zero workers -> `ZeroWorkers`.

### Demo jobs (binary `mr`)

* **R7 (word count).** `mr wc FILE...`: **a corpus file holds one document per line**; the engine's input items are the lines of all files, in order (so one big file still parallelises), and a document id is its 0-based line number across the files. Tokens = maximal runs of alphanumeric chars, lowercased (Unicode-aware via `char::to_lowercase`), top-N by count (ties by word). Map emits `(word, 1)`. Provide a **combiner** variant in which each mapper pre-aggregates into a local `HashMap<String, u64>` before shuffling; both variants must produce identical output. A per-item `map` cannot pre-aggregate across items, so the combiner needs an extra hook you design (e.g. `run_combined(.., combine: &C)` with `C: Fn(&K, Vec<V>) -> V + Sync` applied to each mapper's whole chunk output before bucketing); note that `reduce` then receives already-combined values, which is only valid for associative/commutative reduces.
* **R8 (inverted index).** `mr index FILE...`: `word -> sorted, deduplicated list of document ids`; `mr index --query "rust AND borrow"` supports `AND`/`OR`/`NOT` with set operations on *sorted slices* that you implement (merge-style, `O(n+m)`).
* **R9 (corpus).** `mr gen --docs 2000 --words 5000 --seed 7 > corpus.txt` generates a reproducible synthetic corpus: vocabulary of 50,000 words (synthetic tokens such as `w1`, `w4711`, not English) with a Zipf-like skew from a hand-written LCG, one document per line. All benchmarks use it (real text may be used additionally).

### Variants

* **R10 (contended baseline).** `run_shared`: all mappers insert into one `Mutex<HashMap<K, Vec<V>>>`. Must be correct; exists to be measured.
* **R11 (thread pool).** `ThreadPool::new(n)`, `execute<F: FnOnce() + Send + 'static>(&self, f: F)`, `Drop` waits for queued jobs and joins workers. Implementation: `Mutex<State { queue: VecDeque<Task>, shutting_down: bool }>` + `Condvar`. **No work stealing** (one shared queue). Provide `run_pooled` that executes a job on the pool: here the input must be owned (`Arc<Vec<I>>` or `Vec<I>` chunks moved into tasks), and the `Job` closures must be `'static` too (share them as `Arc<Job<M, R>>`; `M`/`R` may not borrow locals). Since `execute` returns `()`, results come back through a channel you create per call. Contrast with the scoped version.
* **R12 (pipeline).** `run_pipeline`: stages = *reader/splitter* -> N mappers -> shuffler -> M reducers, connected by `sync_channel(cap)`. Documents stream through; the **queues** are bounded by `cap`, independent of corpus size (reducer-side grouping state is not: `reduce` takes all values of a key, so reducers hold O(distinct keys + values) unless you add a combiner/fold; say so in `DESIGN.md`). The N mappers must share one input: `Receiver` is `!Sync`, so use `Mutex<Receiver<I>>` (scoped, by reference) or one channel per mapper with round-robin sends. Provide a test that a 1 GB *virtual* corpus (a generator iterator) runs in bounded memory (assert on queue depth counters, not RSS).
* **R13 (progress).** `AtomicUsize` counters `records_mapped`, `pairs_emitted`, `keys_reduced` updated by workers; a monitor thread (inside the same `scope`) prints `mapped 63% (1260/2000)` every ~100 ms and stops promptly when the job finishes (no waiting for a full interval).
* **R14 (measurements).** `mr bench` prints, for threads in `{1, 2, 4, ..., available_parallelism}`: wall time, speed-up S, efficiency S/N, and the **estimated serial fraction** `s = (1/S - 1/N) / (1 - 1/N)` (Amdahl; undefined at N = 1, so print `-` there; it exceeds 1 when a variant is *slower* than its own 1-thread run, which the shared-mutex variant will be; include `available_parallelism` itself even if it is not a power of two; on Apple Silicon it counts efficiency cores, so S saturates well below N). Do it for: scoped v1, contended baseline, combiner, pool, pipeline. Run each 5 times, report the *median*.

### Example session

```text
$ mr gen --docs 2000 --words 5000 --seed 7 > corpus.txt
$ mr wc corpus.txt --top 3 --mappers 8 --reducers 8      # words/counts illustrative (synthetic vocabulary)
w1      48123
w2      27911
w3      26004
$ mr bench corpus.txt
threads  scoped   shared-mutex  combiner  pool    pipeline
1        812ms    830ms         790ms     845ms   880ms
8        131ms    402ms         118ms     160ms   142ms        (illustrative numbers; on a real run the shared-mutex column may be *slower* than at 1 thread)
```

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | Sequential reference implementation of word-count + the scoped *map-only* phase (Lab A, B) | Parallel map output (before shuffle) equals sequential for 1..16 mappers |
| M2 | Stable-hash shuffle + reduce; full `Engine::run` | R1-R6 tests pass; Lab E reproduced with the *wrong* hasher to show the bug |
| M3 | Word count + combiner + inverted index + corpus generator | R7-R9 tests; combiner output == non-combiner output |
| M4 | Contended baseline (`Mutex<HashMap>`) and `RwLock` stop-word filter; progress counters + monitor with `Condvar` | R10, R13 pass |
| M5 | `ThreadPool` (queue + `Condvar`), `run_pooled`, `Drop` correctness | R11 tests (all tasks run exactly once; drop joins; panicking task does not kill the pool) |
| M6 | Bounded-channel pipeline | R12 tests, no deadlock when `cap = 1` and `cap = 0` |
| M7 | Benchmarks, Amdahl analysis, `RESULTS.md` | R14 table + a written explanation of each curve |

| # | Think first | Checkpoint question |
|---|---|---|
| M1 | What does each mapper own, borrow and return? Write the type of `chunks` and of the thread's return value. | Why do you not need `Arc` here? What does the compiler know at the end of `scope` that it cannot know for `spawn`? |
| M2 | Draw the matrix `mapper x reducer` of buckets. Who owns each cell at each phase? | Show the line where a bucket is *moved* from a mapper's output into a reducer's input. Why is there no `clone()` and no lock? |
| M3 | What is the *type* of a combiner's output and can it reuse the same `reduce`? When is a combiner *invalid* (non-associative reduce)? | What changed in shuffle volume (count the pairs) with the combiner? |
| M4 | Predict contention: how does throughput of the shared map scale with threads? What dominates: lock hold time, cache-line transfer, or allocation? | Where in the numbers did your prediction fail? |
| M5 | What are the pool's states and what wakes each waiting thread? What exactly does `Drop` wait for? | Why must pool tasks be `'static` while scoped tasks need not be? What did that force you to do with the input? |
| M6 | Which stage is the bottleneck? What does a full channel do to the stage upstream? | With `sync_channel(0)`, which send blocks until what? Can the pipeline keep its memory bounded if the shuffler must collect *all* mapper output before forwarding anything? Can a cycle of full bounded channels deadlock it, and who drains the final output channel? |
| M7 | Which variant will have the smallest serial fraction? Which phase is the serial bottleneck of the scoped version? | What is the serial fraction of your *best* variant and which line of code is the biggest part of it? |

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs        pub mod engine; pub mod pool; pub mod pipeline; pub mod jobs; pub mod corpus; pub mod stats;   // not `gen`: it is a reserved keyword in edition 2024 (`r#gen` works but is ugly)
src/engine.rs     pub fn run<..>(&self, input: &[I], job: &Job<M, R>) -> Result<Vec<(K, O)>, JobError>;
                  fn chunk_bounds(len: usize, parts: usize) -> Vec<std::ops::Range<usize>>;
                  fn bucket_of<K: Hash>(k: &K, reducers: usize) -> usize;      // stable hasher
                  fn map_phase<..>(..) -> Result<Vec<Vec<Vec<(K, V)>>>, JobError>;   // [mapper][reducer] -> pairs
                  fn transpose<T>(m: Vec<Vec<T>>) -> Vec<Vec<T>>;                    // moves, never clones
src/pool.rs       pub struct ThreadPool { workers: Vec<JoinHandle<()>>, shared: Arc<Shared> }
                  type Task = Box<dyn FnOnce() + Send + 'static>;
src/pipeline.rs   pub fn run_pipeline<..>(source: impl Iterator<Item = I> + Send, ..) -> Result<Vec<(K, O)>, JobError>;
src/jobs.rs       pub fn tokenize(text: &str) -> impl Iterator<Item = &str>;   pub fn wc_job() -> Job<..>;   pub mod postings { pub fn and(a: &[u32], b: &[u32]) -> Vec<u32>; .. }
src/bin/mr.rs     tests/engine.rs  tests/pool.rs  tests/jobs.rs
```

### Design decisions you must make and justify

1. **Job as a struct of closures or as a trait with associated types?** `Job<M, R>` with `I, K, V, O` as parameters on `Engine::run` (as above) vs `trait Job { type Input; type Key; ... fn map(&self, ..) }`. Count the type annotations a caller must write in each, and say which parameters are *inferred* from the closures. Lab-style: try to put `I, K, V, O` on the `impl` header and read **E0207**.
2. **Chunking:** contiguous equal-size chunks vs dynamic pull of small chunks via an `AtomicUsize` cursor (`fetch_add`). Which balances skewed documents better? Which preserves chunk order for R4 more easily?
3. **Mapper output:** `Vec<(K, V)>` returned per item (allocation per item) vs an `&mut Emitter` argument that pushes into a per-mapper bucket array. Which is faster, and which makes `M`'s signature uglier (and what does `Fn(&I, &mut dyn FnMut(K, V))` cost per call)?
4. **Reducer grouping:** `HashMap<K, Vec<V>>` vs sort-and-group (sort the partition by key, then walk runs). Which allocates less? Which makes the final sorted output free?
5. **Error propagation across threads:** `ScopedJoinHandle::join()` returns `Err(Box<dyn Any + Send>)` for a panic. Do you convert, or re-raise with `std::panic::resume_unwind`? What is lost in each?
6. **Pool queue:** `Mutex<VecDeque<Task>>` + `Condvar`, or `Arc<Mutex<Receiver<Task>>>` shared by workers (this makes `Receiver`'s `!Sync` visible). Which has *worse* contention and why? What does shutdown look like for each?
7. **Pipeline termination:** how does each stage learn "no more input"? (Dropping the last `Sender` ends `for x in rx`.) Which handles must be dropped, *in which thread*, for the pipeline to finish? Write the list.
8. **Progress counters:** `Relaxed` is sufficient for a pure counter. State what you rely on and what you do *not* rely on (a reader seeing the *results* of the counted work).

### Compiler errors you WILL hit

| Error | Where | Why the compiler is right | Shape of the fix |
|---|---|---|---|
| **E0499** cannot borrow `out` as mutable more than once | scoped threads pushing to one `Vec` | Lab A | Return values from threads, or `Mutex`, or disjoint `chunks_mut`. |
| **E0277** `F` cannot be shared between threads safely | generic `run` with closure bound `+ Send` only | Lab B | `+ Sync` on the closure type in the where-clause (note the closure value itself is *borrowed* by threads). |
| **E0207** type parameter `I` is not constrained by the impl trait, self type, or predicates | `impl<I, K, V, O, M, R> Job<M, R> where M: Fn(&I) -> ..` | `I`/`K`/`V`/`O` appear only in bounds on other params: many `(I, K, V, O)` could satisfy the impl for one `Job<M, R>`, so method resolution would be ambiguous. | Move them to the *method* (`fn run<I, K, V, O>(..) where M: Fn(&I) -> ..`), or make them associated types of a trait, or add `PhantomData<fn(&I) -> (K, V, O)>` to the struct. |
| **E0521** borrowed data escapes outside of function | `pool.execute(move \|\| use(input_slice))` where `input_slice: &[I]` | `execute` requires `'static`; a borrowed slice is tied to the caller's frame. | Own the data in the task (`Arc<[I]>`/moved chunks) or use `scope`. The fix is the design lesson of M5. |
| **E0373** closure may outlive the current function | `thread::spawn(\|\| ..)` capturing locals by reference | Spawned threads may outlive the function. | `move`, or `thread::scope`. |
| **E0308** mismatched types: no two closures have the same type | `vec![move \|\| a, move \|\| a + 1]` for a task queue | Each closure is its own anonymous type. | `Vec<Box<dyn FnOnce() + Send>>`. Explain what the box and vtable cost. |
| **E0382** use of moved value | reusing a `Sender` / `Vec` after moving it into a stage thread | Ownership moved to the thread. | `Sender::clone` per producer; collect results from `join()`. |
| **E0505** cannot move out of `x` because it is borrowed (often with **E0373** alongside) | calling `drop(input)` inside the `scope` closure after spawning a thread that borrows `input` | The scope guarantees threads are joined *before* `scope` returns, not before you use the data inside it. | Move the consumption after `thread::scope(...)` returns. |
| **Hang (runtime)** | pipeline never ends | A `Sender` clone is still alive (e.g. held by the main thread) so `recv` never sees disconnection. | `drop(tx)` in the right place; list the live senders. |

<details><summary>Hint 1: nudge — chunking arithmetic</summary>

For `len` items in `parts` chunks: `base = len / parts`, and the first `len % parts` chunks get one extra. Check by summing ranges and testing `len < parts` and `len == 0` *before* writing threads.
</details>

<details><summary>Hint 2: concept pointer — the shape of the shuffle</summary>

After the map phase you hold `Vec<Vec<Vec<(K, V)>>>` indexed `[mapper][reducer]`. A reducer wants `[reducer][mapper]`. A transpose that **moves** elements can be written with `Vec::into_iter` on the outer vec and one iterator per row; think of "zipping" `mappers` many iterators into rows, and which `Vec`-of-`IntoIter` shape lets you `next()` from each in turn.
</details>

<details><summary>Hint 3: concept pointer — the pool's worker loop</summary>

`loop { lock; while queue empty && !shutting_down { guard = cv.wait(guard) }; take a task or exit; unlock; run it }`. The crucial property is that the lock is *not held* while the task runs. Where in your code does the guard go out of scope? What if `Task` panics: does the worker die, and does anyone notice? (`catch_unwind` needs `UnwindSafe`; read about `AssertUnwindSafe` and decide.)
</details>

<details><summary>Hint 4: shape — a monitor that stops promptly</summary>

Use the pair `(Mutex<bool /* done */>, Condvar)` from Lab C: the monitor does `wait_timeout_while(guard, 100ms, |done| !*done)`; the finishing code sets `done = true` and calls `notify_all`. It prints on every timeout and returns when `done`. The counters it reads are the `AtomicUsize`s from R13.
</details>

<details><summary>Hint 5: shape — avoiding pipeline deadlock and unbounded memory</summary>

A shuffler that waits for *all* mapper output before forwarding defeats the bounded-memory goal, so make it route as it receives, one batch at a time, into per-reducer senders. Then look for cycles: if the shuffler blocks on `send` to reducer 3, and reducer 3 blocks on `send` to a full output channel that nobody drains until the pipeline ends, every stage waits on the next and nothing moves. Decide which thread drains the final channel, and make sure it runs *concurrently* with the stages feeding it.
</details>

## Acceptance criteria

* `cargo test` green in debug **and** `--release`; `cargo clippy --all-targets -- -D warnings`; `cargo fmt --check`.
* **Correctness:** an oracle test compares `Engine::run` against a sequential `HashMap`-based word count on 100 random corpora x mappers in `1..=16` x reducers in `1..=16` (hand-written LCG, seeds printed on failure).
* **Combiner equivalence:** with and without combiner produce identical results; pair counts after shuffle are printed and the combiner version is strictly smaller on the Zipf corpus.
* **Edge cases (named tests):** empty input; one item; `mappers > items`; `reducers = 1`; keys that all hash to one bucket (craft a `K` with a constant `Hash`); one huge document and many tiny ones; Unicode text with `ß`, `İ`, combining accents (document what you do about case-folding; note that a combining mark such as U+0301 is not alphanumeric, so `e\u{301}` tokenizes as `e`, and `İ`.to_lowercase() is two chars); a panicking `map` and a panicking `reduce`.
* **Panic test:** after `Err(WorkerPanicked)` the process has no leftover threads (count with a Drop-guard counter around worker bodies); the panicking job does not poison later jobs run on the same `Engine`.
* **Pool tests:** 10,000 tasks each increment an `AtomicUsize` once; `drop(pool)` returns only after all ran; 1,000 create/drop cycles don't leak threads; a task that panics does not reduce the live-worker count (or does, and you handled it: assert your documented choice).
* **Pipeline tests:** `cap in {0, 1, 8}` all finish on a corpus smaller than and larger than total capacity; each channel has a max-depth gauge (increment just *before* `send`, decrement just *after* `recv`) whose maximum stays within `cap + (producers + consumers on that channel)`; derive the exact bound for your wiring, and note that a gauge shared by several channels (e.g. one per reducer) multiplies it.
* **No data races:** a Miri run of the engine on a tiny corpus (`cargo +nightly miri test -- tiny`) passes; set `mappers` to 4.
* **Benchmark deliverable:** `RESULTS.md` with the machine (core count, `available_parallelism`), five-run medians, the Amdahl serial-fraction estimate per variant, one chart or ASCII plot, and a one-paragraph interpretation for **each** of: why the shared-mutex variant scales badly, how the combiner compares to plain scoped (it clearly wins at 1-2 threads on the 50,000-word corpus, but on a many-core machine the gap can vanish or flip, so explain what you measured), how pool and pipeline compare to scoped (they are expected to be close; report and explain the sign of the difference rather than assuming the pool loses), and which phase limits speed-up.
* **Allocation check:** a counting `#[global_allocator]` wrapper (this needs an `unsafe impl GlobalAlloc`, which is permitted *only in a test/bench binary*, with a `SAFETY` comment) reports allocations per input word for the plain, combiner and `&str`-borrowing variants.

## Reflection

Answer in `DESIGN.md`, in your own words, with evidence from your own tests and measurements.

1. State precisely what `thread::scope` guarantees and how the *type system* uses that guarantee to allow non-`'static` borrows. Why can't plain `thread::spawn` offer it?
2. Why must `M: Sync` and not only `Send`? What changes if each mapper thread received its *own clone* of the closure instead (what bound do you need then)?
3. What would break if you changed the partition hash from `DefaultHasher::new()` to a fresh `RandomState` per mapper? Describe the exact symptom in the word-count output and how your oracle test would catch it.
4. In your first language, how would you have written the parallel map (thread pool futures, goroutines, `parallel stream`, GIL-bound `multiprocessing`)? Which part of your Rust version has *no runtime check at all* that the other language would have needed (data-race detection, defensive copies)?
5. Explain, with numbers from `RESULTS.md`, why "more locks, finer-grained" lost to "no sharing + merge". What cost did merging introduce and where is the crossover as keys become more unique (try a corpus with a huge vocabulary)?
6. `AtomicUsize` progress counters use `Relaxed`. Why is that correct for the monitor, and what *wrong* assumption would make it incorrect (e.g. using the counter as a "results are ready" signal)?
7. Why does the thread pool require `'static` tasks and what did that cost you in the input representation? When would you pay it anyway?
8. Compute the maximum possible speed-up of your best variant from its serial fraction. How far from that bound are you at N = `available_parallelism`, and what are the top two suspected reasons (memory bandwidth, allocator contention, hyperthreads, skewed chunks)?

## Stretch goals

1. **Work stealing:** replace the single pool queue with per-worker `Mutex<VecDeque>`s and steal from the back; compare tail latencies on a skewed corpus (one 100x larger document). Preview of the lock-free deques in [project 20](20-lockfree.md).
2. **Zero-copy keys:** `K = &'a str` borrowed from the corpus through the whole shuffle (lifetimes across threads and phases), then `Cow<'a, str>` for lowercased tokens; measure allocations saved (see [Module 07](../modules/07-lifetimes/README.md) and [Module 13](../modules/13-performance-engineering/README.md)).
3. **External sort shuffle:** spill buckets to temp files when memory exceeds a budget; k-way merge with a `BinaryHeap`. Error handling with `io::Error` + your `JobError`.
4. **Async version** of the pipeline with channels and tasks after [Module 10](../modules/10-async/README.md); compare to threads for I/O-bound readers.
5. **Fault tolerance:** retry a failed map chunk (re-run on a fresh thread); define idempotence requirements for `M`; test with a flaky mapper that panics 30% of the time.
6. **Custom partitioner and skew handling:** detect hot keys (e.g. "the") and split them across reducers with a two-level reduce; show the effect on the max-reducer time.

## Further reading

* The Rust Book: ch. 16 (concurrency), the final project chapter (building a thread pool, for contrast with *your* design), ch. 13 (closures and `Fn` traits).
* std docs: `std::thread::scope`, `std::sync::{Mutex, RwLock, Condvar, mpsc}`, `std::thread::available_parallelism`, `std::hash::{BuildHasher, Hasher}`, `std::collections::hash_map::DefaultHasher`.
* Dean & Ghemawat, *MapReduce: Simplified Data Processing on Large Clusters* (OSDI 2004).
* *Rust Atomics and Locks* by Mara Bos, ch. 1 (scoped threads, `Mutex`, `Condvar`) and ch. 5 (channels).
* Amdahl's law (any textbook or Wikipedia) for the serial-fraction formula used in R14.
