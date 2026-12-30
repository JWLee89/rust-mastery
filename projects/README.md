# Projects: build more, learn deeper

Each module has its own `project.md`. This folder adds **33 more std-only projects**, so you can keep
building at every stage of the curriculum. They are written to make you *derive* Rust's rules rather than
pattern-match from another language.

After a project, read the matching documents in [design/](../design/README.md) to compare your solution with idiomatic designs and patterns.

## How a project file works

Every project uses the same sections:

| Section | Purpose |
|---|---|
| **What you will learn** | The Rust concept, where it bites in this project, and the question you must be able to answer afterward |
| **Ground rules / forbidden shortcuts** | Constraints that stop you bypassing the lesson (no `unwrap`, no `clone` without a reason, no crates, ...) |
| **Concept labs** | Predict → run → explain experiments, including broken code whose error code you must predict first |
| **Requirements / Milestones** | Testable behaviour, plus a *Think first* design question and a *Checkpoint* question per milestone |
| **Implementation guidance** | Signatures and trade-offs only, the compiler errors you will hit and why the compiler is right, then escalating collapsible hints |
| **Acceptance criteria** | Tests, `clippy -D warnings`, Miri, allocation and performance checks where relevant |
| **Reflection** | Questions to answer in your own `DESIGN.md`. If you cannot explain it, you have not learned it |
| **Stretch goals** | Deeper concepts and previews of later modules |

**Working method.** Create each project in its own crate *outside* this workspace (`cargo new`). Do the labs
before the milestone that needs them. Write your answer to every *Think first* prompt before you write
code. Open hints one at a time, and only after 20 minutes of real effort. Keep a journal entry for every
compiler error that surprised you (see [PROGRESS.md](../PROGRESS.md)).

Everything is std-only unless a stretch goal says otherwise. The difficulty and time estimates inside each
file are rough and unmeasured. Treat them as guides.

## Modules 01–03: values, ownership, data modelling

| # | Project | You build | Core Rust concepts |
|---|---|---|---|
| 01 | [`bitforge`](01-bitforge.md) | Bit-twiddling and integer-semantics toolkit | integer types, overflow modes, `as` vs `TryFrom`, newtypes, `Binary`/`LowerHex` |
| 02 | [`minivm`](02-minivm.md) | Stack bytecode VM with a two-pass assembler | enums as instructions, exhaustive `match`, VM errors as `Result`, byte encoding |
| 03 | [`jsonlite`](03-jsonlite.md) | JSON parser, printer, path queries | recursive enums, UTF-8 offsets, error positions, `Cow<'a, str>` |
| 04 | [`sudoku-lab`](04-sudoku-lab.md) | Sudoku solver: by value, by `&mut` with undo, bitmasks | `Copy` vs `Clone`, `&mut` through recursion, iterator lifetimes |
| 05 | [`exprkit`](05-exprkit.md) | Expression parser, evaluator, symbolic differentiator | `Box<Expr>`, pattern matching, moving out of boxes, consuming transforms |

## Modules 04–05: errors, modules, collections, iterators

| # | Project | You build | Core Rust concepts |
|---|---|---|---|
| 06 | [`tomlite`](06-tomlite.md) | TOML-subset parser with rustc-style diagnostics | `Error` + `source()`, `From` and `?`, visibility, integration and doc tests |
| 07 | [`graphlab`](07-graphlab.md) | BFS/DFS, Dijkstra, toposort, union-find, MST, SCC | `BinaryHeap` and custom `Ord`, closures as weights, index newtypes |
| 08 | [`mdlite`](08-mdlite.md) | Markdown-to-HTML as an iterator chain | custom `Iterator`, `Peekable`, `Cow`, `impl Trait` |
| 09 | [`diffy`](09-diffy.md) | LCS and Myers diff, unified output, patch | generics over `PartialEq`, borrowed edits, round-trip tests |
| 10 | [`searchlite`](10-searchlite.md) | Full-text search engine with TF-IDF and an on-disk index | `BTreeMap` vs `HashMap`, `entry`, merging iterators, `total_cmp`, buffered IO |

## Modules 06–07: traits, generics, lifetimes

| # | Project | You build | Core Rust concepts |
|---|---|---|---|
| 11 | [`ecs-lite`](11-ecs-lite.md) | Entity-component-system | `dyn Any`, `TypeId`, associated types, borrow splitting for two `&mut` |
| 12 | [`linalg`](12-linalg.md) | Const-generic matrix library | operator traits, const generics, orphan rule, monomorphization cost |
| 13 | [`lexkit`](13-lexkit.md) | Zero-copy lexer and Pratt parser | struct lifetimes, elision, why self-referential structs fail and the escapes |
| 14 | [`plugin-bus`](14-plugin-bus.md) | Event bus and plugin host | dyn compatibility, vtables, `Send + Sync` supertraits, `PhantomData` |
| 15 | [`csvstream`](15-csvstream.md) | Zero-copy streaming CSV reader | the lending-iterator problem, `Cow`, HRTBs, GATs preview |

## Modules 08–09: smart pointers, data structures, concurrency

| # | Project | You build | Core Rust concepts |
|---|---|---|---|
| 16 | [`textbuf`](16-textbuf.md) | Editor core: gap buffer, then persistent rope with undo | `Rc::make_mut`, clone-on-write, UTF-8 boundaries, justified `RefCell` |
| 17 | [`domtree`](17-domtree.md) | DOM with parent pointers: `Rc`/`Weak`, then arena | reference cycles, `BorrowMutError`, leak proofs, typed indices |
| 18 | [`avlmap`](18-avlmap.md) | Ordered map on an AVL tree with `Iter`/`IterMut`/`IntoIter` | `Option<Box<_>>` ownership, `take`/`replace`, `Borrow<Q>`, deep `Drop` |
| 19 | [`chatd`](19-chatd.md) | Multi-room TCP chat server | `Send`/`Sync` errors, `Arc<Mutex>` vs channels, deadlock and poisoning |
| 20 | [`lockfree`](20-lockfree.md) | Spinlock, ticket lock, Treiber stack, SPSC ring buffer | memory ordering, CAS loops, ABA, `UnsafeCell`, false sharing |
| 21 | [`mapreduce`](21-mapreduce.md) | Parallel map-reduce engine | scoped threads, `Sync` bounds, contention vs per-thread maps, Amdahl |

## Modules 10–12: async, unsafe, macros, type-level design

| # | Project | You build | Core Rust concepts |
|---|---|---|---|
| 22 | [`asynclib`](22-asynclib.md) | `join`, `select`, `timeout`, async channel, semaphore on your own executor | `poll` contract, `Waker`, `Pin`, cancel safety, lost wakeups |
| 23 | [`slabby`](23-slabby.md) | Bump arena, generational slab, size-class `GlobalAlloc` | `Layout`, alignment, `NonNull`, `MaybeUninit`, provenance, Miri |
| 24 | [`ilist`](24-ilist.md) | `SmallVec<T, N>` and an intrusive linked list | `MaybeUninit`, panic safety, `Pin`, `repr(C)`, `offset_of!` |
| 25 | [`macrolab`](25-macrolab.md) | `bitflags!`-lite and friends | `macro_rules!`, fragment specifiers, hygiene, tt-munchers, `$crate` |
| 26 | [`unitsafe`](26-unitsafe.md) | Dimensional analysis and typestate APIs | ZSTs, `PhantomData`, sealed traits, `compile_fail` doctests |
| 27 | [`ffi-bridge`](27-ffi-bridge.md) | Rust calling C, and C calling Rust | edition-2024 `unsafe extern`, `#[unsafe(no_mangle)]`, ownership across FFI, unwinding |

## Modules 13–15: performance, API design, systems

These do not repeat the six capstones in [Module 15](../modules/15-capstone-systems/project.md).

| # | Project | You build | Core Rust concepts |
|---|---|---|---|
| 28 | [`rex`](28-rex.md) | Regex engine: backtracking, Thompson NFA, lazy DFA | AST enums, state arenas, bitsets, memoization, differential testing |
| 29 | [`lsmlite`](29-lsmlite.md) | LSM-tree store: WAL, SSTables, Bloom filter, compaction | `Read`/`Write`/`Seek`, `sync_all`, varints, generic merge iterators |
| 30 | [`gitlet`](30-gitlet.md) | Version control with your own SHA-1 | byte-level code, wrapping arithmetic, `Path`/`OsStr`, integration tests |
| 31 | [`raytrace`](31-raytrace.md) | CPU ray tracer, then fast and parallel | operator traits, dyn vs enum dispatch measured, `chunks_mut` with scoped threads |
| 32 | [`dnsq`](32-dnsq.md) | DNS codec and stub resolver | parsing untrusted bytes, bounds safety, `TryFrom`, injectable clocks |
| 33 | [`sshell`](33-sshell.md) | Unix shell with pipelines and redirections | `Command`/`Stdio`, owning pipe ends, `OwnedFd`, `unsafe extern "C"` signals |

## Suggested order

Do projects in number order *within* the module you are studying. Projects 01–05 are good warm-ups
before or alongside each module's own `project.md`. From 20 onward, expect a week or more per project.

If you want the **highest learning per hour** on the hardest topics:
`13 lexkit` (lifetimes) → `17 domtree` (smart pointers) → `18 avlmap` (ownership of recursive data) →
`20 lockfree` (memory model) → `22 asynclib` (async internals) → `24 ilist` (unsafe).
