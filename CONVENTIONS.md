# Authoring conventions (for curriculum authors — learners can ignore this file)

Toolchain: rustc/cargo 1.100.0 stable, **edition 2024**, macOS aarch64. Tools installed: clippy, rustfmt,
rust-analyzer, cargo-miri (nightly-2025-03-07 toolchain present), samply, cargo-flamegraph, cargo-watch.
Exercises must be **std-only** (no crates.io deps) so they build offline. Prose may recommend crates.

## Per-module layout

```
modules/NN-slug/
  README.md        # the lesson (theory + intuition + idioms + performance + pitfalls + day plan)
  drills.md        # muscle-memory katas: write-from-blank-file, timed, repeated across days
  project.md       # mini-project spec: requirements, milestones, acceptance criteria, stretch goals
  broken/          # optional: "make it compile" files (NOT part of any crate). Run: rustc --edition 2024 broken/x.rs
  exercises/       # crate `mNN-exercises`: stubs with todo!() + tests (tests fail until solved)
    Cargo.toml
    src/lib.rs     # `#![allow(unused, dead_code)]` + `pub mod ex01_xxx;` ...
    src/ex01_xxx.rs
  solutions/       # crate `mNN-solutions`: same files, same tests, fully implemented, all tests pass
    Cargo.toml
    src/...
```

Crate Cargo.toml template (package name uses the two-digit module number):

```toml
[package]
name = "m05-exercises"     # or m05-solutions
version.workspace = true
edition.workspace = true
publish.workspace = true

[dependencies]
```

## README.md structure (the lesson)
1. **Why this matters** — 1 paragraph, connect to the end goal (writing any system by hand).
2. **Mental model / intuition first** — analogies, ASCII diagrams of memory (stack/heap, fat pointers, vtables, layouts).
3. **Core concepts** — each with: explanation → minimal code → "what the compiler actually does" (desugaring, layout, monomorphization, etc.).
4. **Under the hood** — internals: sizes (`size_of`), representation, codegen, std source pointers (e.g. `library/alloc/src/vec/mod.rs`).
5. **Idiomatic Rust** — do/don't pairs, clippy lints that enforce it, API-guideline references.
6. **Performance notes** — costs, allocations, what is zero-cost and what isn't, how to measure.
7. **Common compiler errors** — error codes (E0382, E0499, E0502, E0505, E0597, E0106, E0277...) with cause → fix.
8. **Day-by-day plan** — assume 1.5–3 h/day. Each day: read X (30–45m), exercises Y (45–60m), drills (15–30m), project time.
9. **Self-check questions** — answers inside `<details><summary>Answer</summary>...</details>`.
10. **Further reading** — The Book chapter, Rust Reference, Rustonomicon, std docs, Rust for Rustaceans, Rust Atomics and Locks, Crust of Rust videos, etc. Only cite resources you are confident exist.

Depth target: README 3,000–6,000 words of dense, correct material. Teach like a senior engineer pairing with a smart beginner: intuition first, then precision. Every code block must be correct for edition 2024.

## Exercises
- 12–20 exercises per module, graded ★ (warmup) → ★★★★ (hard). Each file begins with a `//!` doc comment:
  goal, difficulty, concepts, hints (progressive), and the command to run (`cargo test -p mNN-exercises exNN`).
- Bodies use `todo!()`; the crate MUST compile (`cargo test -p mNN-exercises --no-run`) — tests fail at runtime only.
- Tests are identical between exercises/ and solutions/. Tests should be thorough (edge cases), named descriptively.
- Solutions are idiomatic, clippy-clean (`cargo clippy -p mNN-solutions --all-targets -- -D warnings`), and include
  short comments explaining *why* (idiom/perf choice), plus an "Alternative approaches" note where interesting.
- Mix exercise kinds: implement-a-function, implement-a-type/trait, refactor-to-idiomatic, predict-the-output
  (encode as a test asserting the value the learner must fill in, e.g. `assert_eq!(ANSWER, ...)` with `const ANSWER: _ = todo!()` is not allowed in const — use a fn returning the answer), and "make it compile" (put these in `broken/`, with fixed versions in `solutions/broken_fixed/` as .md or as compiled modules).

## Verification (mandatory before finishing)
Use a private target dir to avoid lock contention with parallel authors:
```
cd /Users/lunit_jaylee/repos/rust-mastery
export CARGO_TARGET_DIR=/tmp/rm-target-NN
cargo test  -p mNN-solutions                      # all pass
cargo clippy -p mNN-solutions --all-targets -- -D warnings
cargo test  -p mNN-exercises --no-run             # compiles
for f in modules/NN-slug/broken/*.rs; do rustc --edition 2024 --crate-type lib -o /tmp/x "$f"; done  # each MUST fail
```
Only edit files inside your own module directory.
