# Roadmap: 26 weeks to building systems in Rust by hand

This schedule lays the modules' own day plans (152 study days in total) end to end. A week has:

- **6 study days.** Each one is one "module day" from that module's README §8/§9 day plan, using the
  session template in [README.md](README.md#daily-routine).
- **1 weekly review day** (the "R" day). Use it for the cumulative drill rotation listed for that week,
  your error journal, redoing `broken/` files from memory, catching up on project milestones, and the
  weekly reflection in [PROGRESS.md](PROGRESS.md#weekly-reflection-template). No new material.

Notation: `M05 d3` means module 05, day 3 of its README day plan. `M05 D12` means drill D12 in
`modules/05-*/drills.md`. Drill times and dates go in [PROGRESS.md](PROGRESS.md).

**Falling behind is normal.** If a week slips, push the whole schedule back. Don't skip the review day
and don't drop drills. If you are ahead, spend the extra time on project stretch goals, not on the next
module.

---

## Phases at a glance

| Phase | Weeks | Modules | You come out able to... |
|---|---|---|---|
| 1. Foundations | 1–6 | 00–04 | write correct, tested, idiomatic single-threaded programs that model data with enums and handle errors properly |
| 2. Abstraction | 7–13 | 05–08 | design with iterators, traits, generics, and lifetimes; build linked structures; stop fighting the borrow checker |
| 3. Concurrency and internals | 14–19 | 09–12 | write threaded and async code from first principles; write sound `unsafe`; build std types and macros |
| 4. Engineering | 19–22 | 13–14 | measure and optimize; design production-grade APIs and crates |
| 5. Capstone | 22–26 (+ season) | 15 | turn requirements into designs and designs into working, measured systems |

## Spaced-repetition rules (apply every week)

1. **In-module repetitions** are already in each day plan (the "repeat"/"redo" column): day 1, 3, 7.
2. **Day 14 and day 30 repetitions** happen in later modules. Each module's warm-up block takes 15–30
   minutes. Pick the drills that are due from your PROGRESS.md dates.
3. **The weekly review rotation** below is cumulative. It always mixes this week's drills with drills
   from 2–4 weeks ago and one or two **evergreen** drills from much earlier. Evergreens are the katas
   worth keeping forever. If a listed drill is already owned and you hit its target last time, swap in
   any overdue drill.
4. **Evergreen set** (rotate one or two per review day for the rest of the curriculum): M02 D10
   (`split_at_mut`), M02 D11 (`mem::take` state machine), M03 D7 (let-else parser), M04 D3 (error enum
   with `From` and `source`), M05 D2 (word count top-k), M05 D11 (sliding window max), M05 D12 (Dijkstra),
   M06 D10 (`clone_box`), M07 D5 (`StrSplit`), M08 D8 (`Stack<T>`), M08 D12 (arena graph), M09 D9 (bounded
   queue), M09 D11 (thread pool), M10 D9 (executor), M11 D8 (`MyVec`), M12 D8 (typestate builder),
   M13 D7 (`ints()`), M14 D9 (library error enum), M15 D3 (LRU), M15 D8 (Pratt parser).

---

## Phase 1: Foundations (weeks 1–6)

### Week 1: Toolchain and first contact with the language
- **Study days:** M00 d1–d5, M01 d1.
- **Project:** M00 `tconv` milestones M1–M5 (including the compiler lab).
- **Review day:** M00 D1, D2, D3 (day 7), D6, D10; redo all `broken/` from M00 from memory.
- **Reading:** The Book ch. 1–3; Rust by Example "Hello World", "Primitives", "Formatted print";
  Rustlings `intro`, `variables`, `functions`, `if`, `primitive_types`.
- **Checkpoint: by the end of week 1 you can** set up a crate, run filtered tests with `cargo watch`,
  read a compiler error top to bottom, explain debug vs release overflow behavior, and point to where
  MIR and assembly come from.

### Week 2: Language basics
- **Study days:** M01 d2–d7.
- **Project:** M01 `numkit` M1–M5.
- **Review day:** M01 D1, D2 (day 7), D5, D10, D12; M00 D6, D11 (day 14).
- **Reading:** The Book ch. 3 (re-read), Programming Rust 2e ch. 3 (Fundamental Types) and ch. 6
  (Expressions); Rustlings `vecs`, `quiz1`.
- **Checkpoint: by the end of week 2 you can** choose integer types on purpose, pick between `as`,
  `From`, and `TryFrom`, use `loop`/`match`/`if` as expressions, and write wrapping, checked, and
  saturating arithmetic without looking anything up.

### Week 3: Ownership and borrowing (part 1)
- **Study days:** M02 d1–d6.
- **Project:** M02 `logslice` M1–M2.
- **Review day:** M02 D1, D2, D3, D4 (day 7 for the first ones); M01 D4, D9 (day 14); M00 D12.
- **Reading:** The Book ch. 4; Programming Rust 2e ch. 4 (Ownership and Moves) and ch. 5 (References);
  Rustlings `move_semantics`.
- **Checkpoint: by the end of week 3 you can** predict drop order, say whether a value is moved, copied,
  or borrowed at each line, and write `first_word`-style functions that return slices.

### Week 4: Ownership (part 2) and data modeling
- **Study days:** M02 d7–d8, M03 d1–d4.
- **Project:** M02 `logslice` M3–M4.
- **Review day:** M02 D5–D10; M03 D1, D2; M01 D1, D2 (day 30).
- **Reading:** The Book ch. 5, 6, and 19 (patterns); Programming Rust 2e ch. 9–10; Rustlings `structs`,
  `enums`, `strings`.
- **Checkpoint: by the end of week 4 you can** fix E0382/E0499/E0502/E0505 errors without cloning, use
  `mem::take`/`replace`/`swap`, explain `String` vs `&str` vs `&String`, and model data with structs and
  enums.

### Week 5: Patterns, Option/Result, and errors
- **Study days:** M03 d5–d8, M04 d1–d2.
- **Project:** M03 `crab-quest` M1–M4.
- **Review day:** M03 D3–D8; M02 D11, D12; M04 D1; evergreen: M02 D10.
- **Reading:** The Book ch. 9; Programming Rust 2e ch. 7 (Error Handling); Rust by Example "Error
  handling"; Rustlings `options`, `error_handling`.
- **Checkpoint: by the end of week 5 you can** write exhaustive matches with slice patterns, binding
  modes, let-else, and let chains, replace `if let` ladders with combinators, and write an enum state
  machine.

### Week 6: Modules, crates, testing
- **Study days:** M04 d3–d7, M05 d1.
- **Project:** M04 `envcheck` M1–M4.
- **Review day:** M04 D1–D8; M03 D9, D11, D12; M02 D1–D4 (day 30); evergreen: M02 D11.
- **Reading:** The Book ch. 7 and 11; Programming Rust 2e ch. 8 (Crates and Modules); Rust for
  Rustaceans ch. 4 (Error Handling), ch. 5 (Project Structure), and ch. 6 (Testing); Rustlings `modules`,
  `tests`.
- **Milestone: Phase 1 complete.** **By the end of week 6 you can** write a multi-module crate with a
  library error enum (`Display`, `Error`, `source`, `From`), a thin binary, and unit, integration, and
  doc tests, and you can explain exactly what `?` desugars to. *Self-test:* write M04 D3 and M03 D9 from
  blank within target time.

---

## Phase 2: Abstraction (weeks 7–13)

### Week 7: Collections and iterators
- **Study days:** M05 d2–d7.
- **Project:** read M05 `project.md`; sketch the `Record` type.
- **Review day:** M05 D1–D7; M04 D9, D10, D11; M03 D1, D2 (day 30); evergreen: M03 D7.
- **Reading:** The Book ch. 8 and 13; Programming Rust 2e ch. 14 (Closures), 15 (Iterators), and 16
  (Collections); Rustlings `hashmaps`, `iterators`; Crust of Rust: "Iterators" and "Functions, Closures,
  and Their Traits".
- **Checkpoint: by the end of week 7 you can** pick the right collection by complexity, use the `entry`
  API, write lazy iterator pipelines and collect into `Result`, and explain capture modes and the `Fn`
  traits.

### Week 8: Iterators done; traits begin
- **Study days:** M05 d8–d9, M06 d1–d4.
- **Project:** M05 `logq` M1–M5; M06 `tracelite` M1.
- **Review day:** M05 D8–D14; M06 D1, D2; M04 D1–D8 (day 30); evergreen: M05 D12.
- **Reading:** The Book ch. 10.1–10.2 and ch. 18 (OOP features, trait objects); Programming Rust 2e
  ch. 11 (Traits and Generics); Rustlings `generics`, `traits`; Crust of Rust: "Dispatch and Fat
  Pointers".
- **Checkpoint: by the end of week 8 you can** implement `Iterator` and `IntoIterator` for your own types,
  write Dijkstra with `BinaryHeap<Reverse<_>>` from memory, and implement a trait both generically and
  as `dyn`.

### Week 9: Traits and generics
- **Study days:** M06 d5–d9, M07 d1.
- **Project:** M06 `tracelite` M2–M4.
- **Review day:** M06 D3–D10; M05 D1–D4 (day 14); evergreen: M04 D3.
- **Reading:** Programming Rust 2e ch. 12 (Operator Overloading) and ch. 13 (Utility Traits); Rust for
  Rustaceans ch. 2 (Types) and ch. 3 (Designing Interfaces); Rust API Guidelines "Interoperability"
  chapter (C-COMMON-TRAITS, C-CONV-TRAITS).
- **Checkpoint: by the end of week 9 you can** decide between static and dynamic dispatch, explain vtable
  layout and dyn compatibility, use associated types, blanket impls, and extension or sealed traits, and
  work within the orphan rule using newtypes.

### Week 10: Lifetimes
- **Study days:** M07 d2–d7.
- **Project:** M07 `logq` (zero-copy) M1–M4.
- **Review day:** M07 D1–D8; M06 D11, D12; M05 D8–D14 (day 14); evergreen: M02 D10.
- **Reading:** The Book ch. 10.3; Crust of Rust: "Lifetime Annotations" (the `StrSplit` stream that
  inspired D5) and "Subtyping and Variance"; Rustonomicon "Ownership" chapter (lifetimes, elision,
  subtyping and variance).
- **Checkpoint: by the end of week 10 you can** apply the elision rules, write structs and iterators that
  borrow with multiple lifetime parameters, explain `'static` vs `T: 'static` and variance, and use HRTBs.

### Week 11: Lifetimes wrap-up; smart pointers
- **Study days:** M07 d8, M08 d1–d5.
- **Project:** M07 `logq` M5; M08 `lru` M1–M2.
- **Review day:** M07 D9–D12; M08 D1–D4; M06 D1–D4 (day 14); evergreen: M05 D11.
- **Reading:** The Book ch. 15; Learn Rust With Entirely Too Many Linked Lists, ch. 1–3; Crust of Rust:
  "Smart Pointers and Interior Mutability".
- **Checkpoint: by the end of week 11 you can** use the borrow-checker playbook (split borrows, entry API,
  indices instead of references), choose between `Box`, `Rc`, and `Arc`, and explain what `RefCell`
  checks at runtime.

### Week 12: Data structures with smart pointers
- **Study days:** M08 d6–d11.
- **Project:** M08 `lru` M3–M5.
- **Review day:** M08 D5–D12; M07 D1–D5 (day 14); M05 D1–D7 (day 30); evergreen: M06 D10.
- **Reading:** Too Many Lists ch. 4–5 (and ch. 6 if you're curious); Programming Rust 2e ch. 13
  (`Deref`, `Drop`, `Borrow`, `Cow`); Rust for Rustaceans ch. 1 (Foundations).
- **Checkpoint: by the end of week 12 you can** write a singly linked stack with all three iterators,
  a BST, a tree with `Weak` parent pointers, and an arena graph, and explain when `Rc<RefCell<T>>` is the
  wrong choice.

### Week 13: Smart pointers done; concurrency begins
- **Study days:** M08 d12, M09 d1–d5.
- **Project:** M09 `pgrep` M1.
- **Review day:** M08 D13, D14; M09 D1–D5; M07 D6–D12 (day 14); M06 all (day 30); evergreen: M08 D8.
- **Reading:** The Book ch. 16; Rust Atomics and Locks ch. 1–3; Crust of Rust: "Atomics and Memory
  Ordering" and "Channels".
- **Milestone: Phase 2 complete.** **By the end of week 13 you can** design with traits, generics, and
  lifetimes without fighting the compiler, build any linked or graph data structure, and spawn scoped
  threads sharing data through `Arc<Mutex<T>>`. *Self-test:* write M05 D12, M07 D5, and M08 D12 from blank
  within target time.

---

## Phase 3: Concurrency and internals (weeks 14–19)

### Week 14: Concurrency deep dive
- **Study days:** M09 d6–d9, M10 d1–d2.
- **Project:** M09 `pgrep` M2–M5.
- **Review day:** M09 D6–D12; M08 D1–D7 (day 14); M07 all (day 30); evergreen: M02 D11.
- **Reading:** Rust Atomics and Locks ch. 4–6 (spin lock, channels, `Arc`); Rust for Rustaceans ch. 10
  (Concurrency and Parallelism); Programming Rust 2e ch. 19 (Concurrency).
- **Checkpoint: by the end of week 14 you can** explain `Send` and `Sync` precisely, choose
  Relaxed/Acquire/Release/SeqCst and justify the choice, write a spinlock, a bounded blocking queue
  (`Mutex` + `Condvar`), and a thread pool, and avoid deadlocks with lock ordering.

### Week 15: Async from first principles
- **Study days:** M10 d3–d8.
- **Project:** M10 `minirt` M1–M4.
- **Review day:** M10 D1–D8; M09 D1–D5 (day 14); evergreen: M09 D9.
- **Reading:** Asynchronous Programming in Rust (the Async Book); The Book ch. 17 (Async and Await);
  Rust for Rustaceans ch. 8 (Asynchronous Programming); Programming Rust 2e ch. 20; Crust of Rust:
  "async/await".
- **Checkpoint: by the end of week 15 you can** desugar an `async fn` into a state machine by hand,
  implement `Future` with correct `Waker` handling, write `block_on`, timers, `join`, and `select`, and
  explain what `Pin` guarantees and why.

### Week 16: Async done; unsafe begins
- **Study days:** M10 d9, M11 d1–d5.
- **Project:** M10 `minirt` M5; M11 `minicoll` M1.
- **Review day:** M10 D9–D12; M11 D1–D4; M09 D6–D12 (day 14); M08 all (day 30); evergreen: M10 D9.
- **Reading:** Tokio tutorial (the whole thing, ideally typing along in a scratch project outside this
  workspace); The Rustonomicon: "Meet Safe and Unsafe", "Data Representation", "Uninitialized Memory";
  Rust for Rustaceans ch. 9 (Unsafe Code).
- **Checkpoint: by the end of week 16 you can** write a multi-task executor from blank, map your
  hand-written runtime onto tokio's (`spawn`, `JoinHandle`, `select!`, `spawn_blocking`), state the
  safety contract of an `unsafe fn`, and run your code under Miri.

### Week 17: Unsafe and std internals
- **Study days:** M11 d6–d9, M12 d1–d2.
- **Project:** M11 `minicoll` M2–M5.
- **Review day:** M11 D5–D13; M10 D1–D6 (day 14); evergreen: M11 D8 (start it now, then keep it).
- **Reading:** The Rustonomicon: "Implementing Vec", "Implementing Arc and Mutex", "Ownership Based
  Resource Management", "FFI"; Programming Rust 2e ch. 22 (Unsafe Code) and ch. 23 (Foreign Functions);
  Crust of Rust: "The Drop Check".
- **Checkpoint: by the end of week 17 you can** build `Vec`, `Box`, `Rc`/`Weak`, and `Cell` from raw
  allocation and pass them under Miri, predict struct layout and padding, use `MaybeUninit` correctly,
  and expose a safe Rust type through a C API.

### Week 18: Macros and advanced types
- **Study days:** M12 d3–d8.
- **Project:** M12 `declarg` M1–M4.
- **Review day:** M12 D1–D9; M11 D1–D6 (day 14); M10 D7–D12 (day 14); M09 all (day 30); evergreen: M08 D12.
- **Reading:** The Little Book of Rust Macros (optional); Programming Rust 2e ch. 21 (Macros); Rust for
  Rustaceans ch. 7 (Macros); The Book ch. 20 (Advanced Features); Crust of Rust: "Declarative Macros".
- **Checkpoint: by the end of week 18 you can** write recursive `macro_rules!` with internal rules and tt
  munchers, explain hygiene and `$crate`, and use const generics, GATs, typestate, and `PhantomData`
  units.

### Week 19: Advanced types done; performance begins
- **Study days:** M12 d9, M13 d1–d5.
- **Project:** M12 `declarg` M5; M13 `logcrunch` M0–M2.
- **Review day:** M12 D10–D13; M13 drills 1–6; M11 D7–D13 (day 14); evergreen: M12 D8.
- **Reading:** The Rust Performance Book (all of it: it's short); Rust Atomics and Locks ch. 7
  (Understanding the Processor).
- **Milestone: Phase 3 complete.** **By the end of week 19 you can** write sound concurrent, async, and
  unsafe code from first principles and explain the machine-level reason for every rule. *Self-test:*
  write M09 D11, M10 D9, and M11 D8 from blank within target time.

---

## Phase 4: Engineering (weeks 19–22)

### Week 20: Performance engineering; API design begins
- **Study days:** M13 d6–d7, M14 d1–d4.
- **Project:** M13 `logcrunch` M3–M4 and its stretch goals.
- **Review day:** M13 drills 7–14; M14 D1–D4; M12 D1–D7 (day 14); M10 all (day 30); evergreen: M05 D2
  (then make it fast with M13 drills 3 and 12).
- **Reading:** Rust API Guidelines (whole checklist); Rust for Rustaceans ch. 3 (Designing Interfaces,
  re-read with fresh eyes).
- **Checkpoint: by the end of week 20 you can** benchmark properly, profile with samply or flamegraph,
  remove allocations from hot paths, apply data-oriented layouts (SoA), write bounds-check-free loops,
  and parallelize with scoped threads, all backed by measurements.

### Week 21: Idioms and API design
- **Study days:** M14 d5–d10.
- **Project:** M14 `shorty` M1–M2.
- **Review day:** M14 D5–D11, D14; M13 drills 1–6 (day 14); M11 all (day 30); evergreen: M04 D3 next to
  M14 D9 (compare the two error designs).
- **Reading:** Rust for Rustaceans ch. 13 (The Rust Ecosystem); the clippy lint list (skim the
  `pedantic` group); `std` source for one type you use every day.
- **Checkpoint: by the end of week 21 you can** design a library API that follows the guidelines
  (naming, generic inputs, newtypes, builders, RAII guards, iterator returns, a `#[non_exhaustive]` error
  enum) and configure lints and formatting for a real crate.

### Week 22: API design done; capstone begins
- **Study days:** M14 d11–d12, M15 d1–d4.
- **Project:** M14 `shorty` M3–M5.
- **Review day:** M14 D12, D13; M15 D1–D5; M13 drills 7–14 (day 14); M12 all (day 30); evergreen: M09 D11.
- **Reading:** Rust for Rustaceans ch. 11 (FFI) and ch. 12 (Rust Without the Standard Library) if
  curious; re-read M15 §3.1 (requirements-to-design).
- **Milestone: Phase 4 complete.** **By the end of week 22 you can** write production-shaped Rust: a
  multi-crate workspace with ports and adapters, thin binaries, clean errors, docs, lints, property tests,
  and measured performance. *Self-test:* review your own M14 project against M14 §9.1 in 15 minutes.

---

## Phase 5: Capstone (weeks 22–26, then the capstone season)

### Week 23: System building blocks
- **Study days:** M15 d5–d10.
- **Review day:** M15 D6–D8; M14 D1–D7 (day 14); evergreen: M15 D3, M05 D12.
- **Reading:** Crafting Interpreters (Robert Nystrom, free online) Part II chapters on scanning and
  parsing, alongside M15 ex10–ex11; Rust Atomics and Locks ch. 8–9 (OS primitives, building locks).
- **Checkpoint: by the end of week 23 you can** write a ring buffer, token bucket, LRU, trie, regex
  matcher, consistent-hash ring, and an incremental RESP parser, all tested and from memory.

### Week 24: Interpreters, storage, servers
- **Study days:** M15 d11–d16 (finishes Phase A; starts capstone 1 `bitkv`: DESIGN.md, M1–M3).
- **Review day:** M15 D9–D13; M14 D8–D14 (day 14); M13 all (day 30); evergreen: M15 D8.
- **Reading:** "Bitcask: A Log-Structured Hash Table for Fast Key/Value Data" (Basho paper);
  Crafting Interpreters Part III (bytecode VM) skimmed.
- **Checkpoint: by the end of week 24 you can** build a Pratt parser, a tree-walking evaluator, a bytecode
  VM, an append-only log store with crash recovery, a thread pool with graceful shutdown, and an HTTP
  request parser.

### Week 25: Capstones 1 and 4
- **Study days:** M15 d17–d22 (bitkv M4–M5; capstone 4 interpreter DESIGN.md, M1–M3).
- **Review day:** M15 D1–D7 (day 14); one system-design kata (K1–K30); evergreen: M11 D8, M10 D9.
- **Checkpoint: by the end of week 25 you can** write a DESIGN.md that a senior engineer would accept
  and deliver against it milestone by milestone.

### Week 26: Finish the interpreter, retrospective
- **Study days:** M15 d23–d24 (interpreter M4–M5, benchmarks, retrospective), then 4 days of buffer:
  catch up, stretch goals, or start capstone season early.
- **Review day:** full gauntlet: one evergreen drill from every module, back to back, timed. Write the
  curriculum retrospective in PROGRESS.md.
- **Milestone: Curriculum complete.** **By the end of week 26 you can** take a spec for a non-trivial
  system (storage engine, network server, language runtime) and build it by hand in idiomatic,
  tested, measured Rust.

### Capstone season (weeks 27–34, optional but recommended)
Capstones 2, 3, 5, and 6 from [modules/15-capstone-systems/project.md](modules/15-capstone-systems/project.md),
in any order, one to two weeks each, at the same 1.5–3 h/day. Every day: 15–30 minutes of drills or one
K-kata, the rest on the capstone. Capstone 3 (`redlite`, threaded then async) is the place to use the
Tokio tutorial for real.

---

## Companion reading list

Core texts first. All are well-known, freely available or widely published resources.

| Resource | What it is | Use it in weeks |
|---|---|---|
| **The Rust Programming Language** ("The Book"), doc.rust-lang.org/book | The official introduction | 1–8 (ch. 1–13, 18–19), 11 (ch. 15), 13 (ch. 16), 15 (ch. 17), 18 (ch. 20), 14 (ch. 21 thread pool, with M09 d7) |
| **Rust by Example**, doc.rust-lang.org/rust-by-example | Runnable examples per topic | 1–10, as a second explanation when a lesson section doesn't click |
| **Rustlings**, github.com/rust-lang/rustlings | Small fix-the-code exercises | 1–8, as extra warm-ups on short days |
| **Programming Rust, 2nd ed.** (Blandy, Orendorff, Tindall) | The thorough systems-programmer's reference | 2–5 (ch. 3–10), 6 (ch. 8), 7–9 (ch. 11–16), 14–15 (ch. 19–20), 17–18 (ch. 21–23) |
| **Rust for Rustaceans** (Jon Gjengset) | Intermediate-to-advanced: types, interfaces, unsafe, async, concurrency | 6 (ch. 4–6), 9 (ch. 2–3), 12 (ch. 1), 14 (ch. 10), 15 (ch. 8), 16 (ch. 9), 18 (ch. 7), 20–22 (ch. 3, 11–13) |
| **Rust Atomics and Locks** (Mara Bos), marabos.nl/atomics | Atomics, memory ordering, building locks and channels | 13 (ch. 1–3), 14 (ch. 4–6), 19 (ch. 7), 23 (ch. 8–9) |
| **The Rustonomicon**, doc.rust-lang.org/nomicon | The official guide to unsafe Rust | 10 (Ownership/variance), 16–17 (layout, uninit, Vec, Arc, FFI) |
| **Learn Rust With Entirely Too Many Linked Lists**, rust-unofficial.github.io/too-many-lists | Linked lists as a tour of ownership, `Rc`, and unsafe | 11–12 (with M08) |
| **The Rust Performance Book**, nnethercote.github.io/perf-book | Short, practical optimization guide | 19–20 (with M13) |
| **Rust API Guidelines**, rust-lang.github.io/api-guidelines | The checklist for library APIs | 9 (interoperability), 20–22 (all, with M14) |
| **Asynchronous Programming in Rust** (the Async Book), rust-lang.github.io/async-book | Futures, executors, pinning | 15–16 (with M10) |
| **Tokio tutorial**, tokio.rs/tokio/tutorial | Building a mini-Redis with tokio | 16, capstone 3 |
| **Crust of Rust** (Jon Gjengset, YouTube) | Live-coded deep dives | 7 Iterators; Functions, Closures, and Their Traits · 8 Dispatch and Fat Pointers · 10 Lifetime Annotations; Subtyping and Variance · 11 Smart Pointers and Interior Mutability · 13 Atomics and Memory Ordering; Channels · 15 async/await · 17 The Drop Check · 18 Declarative Macros |

Also useful (optional): **Crafting Interpreters** (Robert Nystrom) for capstone 4, **The Little Book of
Rust Macros** for module 12, the **Rust Reference** and **std source** (`rustup component add rust-src`)
whenever a lesson cites `library/...` paths.

---

## Extra projects

For more building time, pick from [projects/](projects/README.md): 33 additional projects indexed by module.
Use them in place of or after a module's own project, or on the weekend block.
