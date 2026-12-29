# Rust Mastery

A self-paced, hands-on curriculum that takes you from "I can write some Rust" to "I can build any system
in Rust by hand, idiomatically, and make it fast."

It has 16 modules, 276 graded exercises with tests, 205 timed drills plus 30 system-design katas, 150
"make it compile" files, 16 mini-projects, and six capstone systems. Everything builds offline with
std only.

```text
rust-mastery/
  README.md        <- you are here: how the repo works and how to practice
  ROADMAP.md       <- week-by-week schedule (26 weeks + capstone season), reading list
  PROGRESS.md      <- checklist tracker, error journal, weekly reflection templates
  CHEATSHEET.md    <- dense quick reference (ownership, traits, iterators, Send/Sync, orderings, errors)
  kata/            <- YOUR scratch crate for blank-file drills (workspace member, yours to break)
  modules/NN-slug/
    README.md      <- the lesson
    drills.md      <- timed katas, written from a blank file, repeated on a schedule
    project.md     <- the module's mini-project
    broken/        <- files that do not compile; you fix them
    exercises/     <- crate `mNN-exercises`: todo!() stubs + tests (you edit these)
    solutions/     <- crate `mNN-solutions`: reference implementations, same tests, all green
```

---

## Who this is for

- You have written some code in another language, and you have touched Rust: maybe you are doing
  Advent of Code in it, maybe you finished part of The Book.
- You want **real fluency**, not familiarity. You want to type `impl<T: Ord> FromIterator<T> for ...`
  without looking it up, to know what `Pin` is for, to write a thread pool, an async executor, an
  LRU cache, or a `Vec` from scratch, and to explain *why* each line is there.
- You can give it **1.5 to 3 hours a day**, most days, for about six months.

You do not need a CS degree. You do need to be willing to write the same 40 lines of code from a blank
file five times over a month. That is the whole trick.

## Philosophy: intuition, then precision, then deliberate practice, then systems

Every module follows the same four steps, and so should every study session.

1. **Intuition first.** Each lesson opens with a mental model: an analogy, a memory diagram, a picture of
   what the compiler does. If you can't draw it, you don't understand it yet.
2. **Then precision.** The exact rules: desugarings, layouts (`size_of`), monomorphization, the borrow
   checker's actual algorithm, memory orderings, the error codes. Intuition gets you started. Precision
   keeps you out of trouble.
3. **Then deliberate practice.** Reading feels productive, but retrieval is what builds skill. You write
   code from a blank file, under mild time pressure, spaced over days (see
   [Muscle memory](#muscle-memory-methodology)). The exercises build understanding. The drills make it
   automatic.
4. **Then build systems.** Every module ends in a project, and the curriculum ends in six capstones (a
   Bitcask-style KV store, an HTTP server, a Redis-compatible server, a bytecode VM, and more). You know
   Rust when you can turn requirements into a design and the design into working, tested, measured code.

## How the repo works

### Exercises and solutions

Each module has two crates with **the same files and the same tests**:

| Crate | Path | What's in it | Your job |
|---|---|---|---|
| `mNN-exercises` | `modules/NN-*/exercises/` | Stubs with `todo!()` plus thorough tests. Each file begins with a `//!` header: goal, difficulty (★ to ★★★★), concepts, progressive hints, and the command to run it. | Make the tests pass. |
| `mNN-solutions` | `modules/NN-*/solutions/` | Idiomatic, clippy-clean reference code with comments explaining *why*, and often "Alternative approaches". | Read **after** an honest attempt. |

The exercise crates always **compile**. Their tests fail at runtime (with `todo!()` panics) until you
solve them. Exercise kinds are mixed: implement a function, implement a type or trait, refactor to
idiomatic code, and predict the output (a function returning your prediction, checked by a test).

### Running a module's tests

```sh
cargo test -p m02-exercises                 # every exercise in module 02 (fails until solved)
cargo test -p m02-exercises ex05            # one exercise (test-name filter)
cargo test -p m02-exercises ex05 -- --nocapture   # see println! output
cargo watch -c -x 'test -p m02-exercises ex05'    # re-run on every save (install: cargo install cargo-watch)
cargo clippy -p m02-exercises --all-targets -- -D warnings   # hold yourself to the same bar as the solutions
cargo test -p m02-solutions                 # the reference: always green
```

Tip: use a three-pane layout. Editor on the left, `cargo watch` on the right, a free shell below.

Don't run `cargo test --workspace`. It runs every unsolved exercise crate and fails by design. Always
pass `-p`.

### `broken/` files

`modules/NN-*/broken/*.rs` files are **not part of any crate**. Each one fails to compile in a way the
lesson teaches you to read. Compile one, read the whole error, predict the fix, and then fix it:

```sh
rustc --edition 2024 --crate-type lib modules/02-ownership-borrowing/broken/b05_*.rs -o /tmp/x
```

Fixed and explained versions are in `solutions/broken_fixed/` or `solutions/src/broken_fixed/`,
depending on the module.

### When to peek at solutions

- **After** the tests pass: always. Compare idioms, then note one thing to do differently.
- **When stuck:** read the hints in the exercise header in order first. Then set a **20-minute timer**.
  If you're still stuck when it rings, read the solution, close it, and write your own version from
  memory. Mark the exercise in [PROGRESS.md](PROGRESS.md) with a `peeked` note and redo it from blank
  two days later.
- **Never** copy-paste from a solution. Retyping it from memory is where the learning happens.

### The `kata/` crate

`kata/` is your workspace member for drills. Empty `kata/src/lib.rs`, start a timer, write the drill and
its tests, then run `cargo test -p kata` and `cargo clippy -p kata --all-targets -- -D warnings`. It is
yours: it can be broken, half-done, or full of scratch code.

---

## Daily routine

Every session has the same five parts. Only the proportions change with the time you have. The module
README's **day-by-day plan** tells you *what* to read, solve, and drill each day. This template tells you
*how* to spend the session.

| Block | 1.5 h day | 2 h day | 3 h+ day |
|---|---|---|---|
| **1. Warm-up: drill recall** (blank file, timed: today's due drills from [PROGRESS.md](PROGRESS.md)) | 15 min | 20 min | 30 min |
| **2. Reading** (the module README sections for today; type out and run every code block) | 25 min | 30 min | 45 min |
| **3. Exercises** (today's `exNN`s and `broken/` files) | 40 min | 50 min | 60 min |
| **4. Project** (the current `project.md` milestone) | — (move it to the weekend) | 10 min | 30–45 min |
| **5. Review and notes** (error journal, one-line log, tick PROGRESS.md, schedule repetitions) | 10 min | 10 min | 15 min |

Rules of thumb:

- **Drills come first, and they are never the thing you cut.** If the day runs short, cut project time.
- **On a 1.5 h day, do the exercises and drills and skip the project.** Catch up on project milestones on
  a longer day or on the weekly review day.
- **3 h+ days:** add a second round of exercises redone from blank (delete yesterday's function body and
  rewrite it), or a reading from the companion list in [ROADMAP.md](ROADMAP.md).
- **End every session with green tests or a written note** saying exactly where you stopped and what you
  are going to try next. You will start faster tomorrow.

---

## Muscle-memory methodology

Understanding something and being able to produce it are different skills. These five habits build the
second one.

### 1. Write from blank

A drill means an **empty file**: no notes, no old code, no AI completion (turn Copilot-style tools off
for drills; rust-analyzer is fine because it's part of your real environment). You write the
implementation **and the tests**. You stop when `cargo test` and `clippy -D warnings` are both green.

The same applies to exercises: **the day after** you solve an exercise, delete the body and write it
again. The second attempt is where it consolidates.

### 2. Timed katas

Every drill has a target time (3–25 minutes). Log **time / number of compile errors**, for example
`6:40/2`. A drill is **owned** when you hit the target twice in a row with zero compiler errors and
clean clippy. Slow but correct beats fast and wrong. The time target is there so you notice hesitation.

### 3. Spaced repetition schedule

Do each drill on **day 1** (first contact), then **day 3, 7, 14, and 30**. Missed the target? Reset that
drill to day 1 and redo it tomorrow. After day 30, owned drills go into the **evergreen rotation**: one or
two per weekly review day, chosen from the ones you are least sure of. [ROADMAP.md](ROADMAP.md) gives a
cumulative rotation for every review day, and [PROGRESS.md](PROGRESS.md) has the date columns.

```text
drill   | d1      | d3      | d7      | d14     | d30
M05 D12 | 21:10/4 | 16:30/1 | 14:05/0 | 13:40/0 | 12:55/0  -> owned
```

### 4. Teach-it-back notes

After each module, write **one page from memory** (no peeking) explaining its core idea to a
smart colleague who doesn't know Rust: for example, "Why `&mut` means exclusive, not mutable", "What a
`Waker` is for", or "Why `Relaxed` is enough for a counter but not for a flag." Then check it against the
lesson and fix it in a different color. The gaps you find are your next drills. Keep the pages in
`notes/` (create it; it's yours).

### 5. Error journal

Each time the compiler (or a failing test, or Miri) teaches you something, log it with the template in
[PROGRESS.md](PROGRESS.md): **error code → what I wrote → why it's wrong → the fix → the rule**. Review the
journal on every weekly review day. When you see the same error three times, turn it into a drill:
write the broken code from memory, predict the error message, then fix it.

---

## Advent of Code as a parallel practice track

You already have an Advent of Code habit. Keep it. It's the best *unscripted* practice you can get, and
it complements this curriculum well. The curriculum gives you structure. AoC gives you problems you haven't
seen.

- **Cadence.** One or two puzzles a week from past years (any year; 2015–2024 cover everything), done on a
  weekend or as the project block on a short day. In December, AoC replaces the project block. Keep doing
  the drills.
- **Match the puzzles to the module.** Use each puzzle to practice what you're studying:

  | Modules | What to practice on AoC |
  |---|---|
  | 00–01 | Clean `main`, parsing with `lines()` and `split_whitespace()`, `parse::<i64>()`, tests on the sample input |
  | 02–04 | Zero-copy parsing into `&str` slices; enums for instructions; `Result` + `?` instead of `unwrap` in parsing |
  | 05 | Iterator pipelines, `HashMap` and `HashSet`, `BinaryHeap` with `Reverse` for Dijkstra, `VecDeque` for BFS |
  | 06–07 | A reusable `Grid<T>` with `Index<(usize, usize)>`, a `Point` with operator traits, borrowing iterators |
  | 08 | Arena and index graphs instead of `Rc<RefCell>`; trees for parse-heavy puzzles |
  | 09 | Parallelize the brute-force days with `std::thread::scope` and measure the speedup |
  | 12 | A small `macro_rules!` for test boilerplate; const-generic fixed grids |
  | 13 | Make every solution in a year run in under 1 second total. Module 13 §3.13 has the AoC performance checklist; drills 3, 7, 10, 12, and 14 are AoC tools. |
  | 14 | Refactor your AoC repo: shared `aoc-utils` crate, lints in `[lints]`, docs, no `unwrap` on input |

- **The after-solve ritual** (15 min): (1) clippy pedantic on your solution, (2) compare with one
  well-regarded community solution and note one idiom, (3) if the puzzle used a reusable technique
  (flood fill, Dijkstra, interval merge, memoized DFS), add it to your drill log as a kata.

---

## Module map

Estimated days assume 1.5–3 h/day and come from each module's own day plan. The total is 152 study days;
[ROADMAP.md](ROADMAP.md) arranges them into 26 weeks with weekly review days.

| # | Module | Est. days | Key outcomes |
|---|---|---|---|
| 00 | [Toolchain, workflow & how Rust compiles](modules/00-toolchain-and-mental-model/README.md) | 5 | rustup/cargo/clippy/rustfmt/watch loop; test filters; debug vs release; read MIR/LLVM IR/asm; read compiler errors like a pro |
| 01 | [Language basics: types, expressions, control flow](modules/01-basics/README.md) | 7 | Scalar types and overflow semantics; `as` vs `From`/`TryFrom`; everything-is-an-expression; loops with values; `!` |
| 02 | [Ownership, borrowing & slices](modules/02-ownership-borrowing/README.md) | 8 | Moves, `Copy`/`Clone`, drop order; aliasing XOR mutability; NLL, reborrows; fat pointers; `String`/`&str`/UTF-8; `mem::take` |
| 03 | [Structs, enums, pattern matching, Option & Result](modules/03-structs-enums-patterns/README.md) | 8 | Data modeling; exhaustive `match`; binding modes; let-else and let chains; combinators; niche layout; state machines |
| 04 | [Error handling, modules, crates & testing](modules/04-errors-modules-testing/README.md) | 7 | `?` desugaring; custom error enums with `source()`; `Box<dyn Error>`; module tree and visibility; unit, integration, and doc tests |
| 05 | [Collections, iterators & closures](modules/05-collections-iterators-closures/README.md) | 9 | `Vec`/`VecDeque`/`HashMap`/`BTreeMap`/`BinaryHeap` internals; iterator adapters and laziness; custom iterators; `Fn`/`FnMut`/`FnOnce` |
| 06 | [Traits & generics](modules/06-traits-generics/README.md) | 9 | Static vs dynamic dispatch; vtables; dyn compatibility; associated types; coherence and orphan rule; the std trait tour |
| 07 | [Lifetimes deep dive](modules/07-lifetimes/README.md) | 8 | Elision rules; structs holding refs; `'static` vs `T: 'static`; variance; HRTBs; 2024 capture rules; the borrow-checker playbook |
| 08 | [Smart pointers, interior mutability & data structures](modules/08-smart-pointers-interior-mutability/README.md) | 12 | `Box`/`Rc`/`Weak`/`Arc`; `Cell`/`RefCell`/`OnceLock`; `Cow`; linked lists, trees with parent pointers, arena graphs |
| 09 | [Fearless concurrency: threads, Sync, atomics](modules/09-concurrency/README.md) | 9 | Scoped threads; `Send`/`Sync`; Mutex/RwLock/Condvar/channels; atomics and memory ordering; spinlock, queue, and thread pool from scratch |
| 10 | [Async Rust from first principles](modules/10-async/README.md) | 9 | `Future`/`poll`/`Waker`; what `async fn` compiles to; `Pin`; a hand-written executor, timers, join/select; cancellation; tokio in practice |
| 11 | [Unsafe Rust, memory layout & std types from scratch](modules/11-unsafe-and-internals/README.md) | 9 | Safety contracts and UB; raw pointers, provenance, Miri; layout and `repr`; `MaybeUninit`; build `Vec`, `Box`, `Rc`, `Cell`; FFI |
| 12 | [Macros, advanced types & type-level design](modules/12-macros-and-advanced-types/README.md) | 9 | `macro_rules!` (tt munchers, hygiene); DSTs; const generics; GATs; typestate; units of measure; `Any` |
| 13 | [Performance engineering](modules/13-performance-engineering/README.md) | 7 | Benchmarking and profiling (samply, flamegraph); allocation discipline; data-oriented design; bounds checks and SIMD-friendly loops; hashing; parallelism |
| 14 | [Idiomatic Rust, API design & production practices](modules/14-idioms-api-design/README.md) | 12 | API Guidelines; newtypes ("parse, don't validate"); builders; RAII guards; `#[must_use]`/`#[non_exhaustive]`; library errors; ports and adapters |
| 15 | [Capstone: build real systems by hand](modules/15-capstone-systems/README.md) | 24 | Requirements-to-design method; ring buffer, LRU, RESP, Pratt parser, VM, append-only log, thread pool, HTTP; six capstones |

### Getting started (today)

```sh
cd rust-mastery
rustup show && cargo --version && cargo clippy --version
cargo test -p m00-solutions          # see what green looks like
cargo test -p m00-exercises ex01     # see what red looks like, then make it green
```

Then open [modules/00-toolchain-and-mental-model/README.md](modules/00-toolchain-and-mental-model/README.md)
and [ROADMAP.md](ROADMAP.md) week 1, and tick your first box in [PROGRESS.md](PROGRESS.md).

### Toolchain

Rust stable, **edition 2024** (set at the workspace level). Optional tools used in later modules:
`cargo-watch`, Miri (`rustup +nightly component add miri`, modules 08 and 11), `samply` or
`cargo-flamegraph` (module 13). The exercises need no crates.io dependencies. The lessons mention crates
(`thiserror`, `anyhow`, `rayon`, `tokio`, `criterion`) where they matter in real code.
