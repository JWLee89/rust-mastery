# Module 00: Toolchain, Workflow & How Rust Compiles

> Prerequisites: none. Time: **5 days** at 1.5-3 h/day (plan at the end).
> Crates: `m00-exercises` (your work) and `m00-solutions` (reference). Extras: `broken/` (make-it-compile files),
> `drills.md` (timed katas), and `project.md` (the mini-project).

---

## 1. Why this matters

Elite Rust engineers don't win by memorizing syntax. They win because their **feedback loop is tight** and their
**mental model of the compiler is accurate**. Every system you will eventually write by hand (an HTTP server, a
key-value store, a lock-free queue, an async runtime) is built one compile-test-read-the-error cycle at a time.
If each cycle takes 3 seconds and you understand what the compiler is telling you, you can build anything. If
each cycle takes 30 seconds and the errors read like noise, Rust feels like a fight. This module sets up the
loop (rustup, cargo, clippy, rustfmt, rust-analyzer, tests, watch mode). It also gives you a first, accurate
picture of what happens between `cargo build` and a running binary: where the type checker and the borrow
checker sit, why debug and release builds behave differently, and how to look at the machine code yourself.
It ends with a practice method (write-from-blank katas plus spaced repetition), which you will use for the rest
of the curriculum.

---

## 2. Mental model: intuition first

### 2.1 The toolchain is a set of layers

```text
 you ──▶ editor + rust-analyzer       (live errors, types on hover, go-to-definition)
            │
            ▼
         cargo                        (the build system + package manager + test runner)
            │  calls
            ├──▶ rustc                (the compiler: one crate at a time)
            ├──▶ rustdoc              (docs + doc-tests)
            ├──▶ clippy-driver        (rustc + 800+ extra lints)
            └──▶ rustfmt              (canonical formatting)
            ▲
         rustup                       (installs/updates all of the above, per toolchain)
```

Here's an analogy. **rustup** is the toolbox vendor: it hands you a matched set of tools at a given version.
**cargo** is the foreman: you tell it "build", "test", or "lint", and it decides which crates to compile in what
order and with what flags. **rustc** is the craftsman. It only ever builds one crate at a time and knows nothing
about crates.io, `Cargo.toml`, or your workspace.

### 2.2 The compiler is a pipeline of translations

Rust source code goes through a series of increasingly low-level representations. Each one exists because
some job is *easiest* on that shape of program:

```text
  main.rs (text)
     │  lex + parse
     ▼
    AST   ── macro expansion (println! becomes real code), name resolution
     │  lower
     ▼
    HIR   ── type inference + type checking, trait resolution        → E0308, E0277
     │
     ▼
   THIR   ── match exhaustiveness, unsafe checking                   → E0004, E0133
     │  build
     ▼
    MIR   ── BORROW CHECKING, move checking, const eval,             → E0382, E0499, E0502, E0384
     │       MIR optimizations, monomorphization (generic → concrete)
     ▼
  LLVM IR ── LLVM optimizations: inlining, constant folding, loop vectorization ...
     │
     ▼
  machine code (.o object files, one per "codegen unit")
     │  link (with std, your dependencies, libc)
     ▼
  executable
```

Here is the analogy. Think of a manuscript going to print. First it is checked for spelling and grammar
(parse), then references are resolved ("see chapter 3": name resolution), then for meaning (types), then for
logical consistency of the plot over time ("the character can't use the sword after giving it away": borrow
checking). Only after that does it get typeset (LLVM) and printed (machine code). **If an earlier check fails,
the later ones often never run.** That's why you sometimes fix a type error and suddenly three borrow errors
appear. They were always there; the borrow checker simply hadn't run yet.

### 2.3 Where your data lives: a first look at stack vs heap

Every running Rust program has (at least) three places where bytes live:

```text
  ┌──────────────────────────────┐ high addresses
  │ STACK (per thread)           │  function frames: locals, arguments, return addresses
  │   main's frame               │  fixed size per frame, known at compile time
  │   └─ greet's frame           │  push on call, pop on return: allocation is just "move a pointer"
  │        ↓ grows down          │
  ├──────────────────────────────┤
  │            ...               │
  ├──────────────────────────────┤
  │ HEAP                         │  allocated at run time with malloc-like calls
  │   [h][e][l][l][o]            │  any size, lives until explicitly freed (in Rust: until dropped)
  ├──────────────────────────────┤
  │ STATIC DATA (in the binary)  │  string literals, `static` items: live for the whole program
  │   "hello" (read-only)        │
  ├──────────────────────────────┤
  │ CODE (.text)                 │  your compiled functions
  └──────────────────────────────┘ low addresses
```

```text
  let s = String::from("hi");       let t: &str = "hi";

  STACK: s (24 bytes)               STACK: t (16 bytes)
  ┌──────────┐                      ┌──────────┐
  │ ptr ─────┼──▶ HEAP [h][i]       │ ptr ─────┼──▶ STATIC [h][i]  (inside the executable)
  │ cap = 2  │                      │ len = 2  │
  │ len = 2  │                      └──────────┘
  └──────────┘
```

Here's the intuition to keep. **The stack is a stack of plates.** It is fast, ordered, and sized ahead of time.
**The heap is a warehouse.** It is flexible and big, but you need a ticket (a pointer) to find anything, and
getting space costs a trip to the allocator. A `String` is a small fixed-size ticket on the stack that points
to its characters in the warehouse. Module 02 turns this picture into ownership rules, and module 11 makes it
byte-precise. Exercise ex12 asks you to predict these sizes.

---

## 3. Core concepts

### 3.1 rustup: toolchains and components

```console
$ rustup show                         # active toolchain + installed targets
$ rustup update                       # update every installed toolchain
$ rustup toolchain install nightly    # side-by-side; stable stays the default
$ rustup component add rust-src       # std source code: rust-analyzer needs it to index std
$ rustup component list --installed   # clippy, rustfmt, rust-docs, rust-std, ...
$ rustup doc --std                    # the std docs, OFFLINE, in your browser
$ rustup override set 1.90            # pin THIS directory to a toolchain
$ cargo +nightly build                # one-off: use nightly for this command only
```

What it actually does: `~/.cargo/bin/cargo` and `~/.cargo/bin/rustc` aren't the real compilers. They are
**proxies**. Each one works out which toolchain applies, checking in this order: a `+toolchain` argument, the
`RUSTUP_TOOLCHAIN` environment variable, a directory override, a `rust-toolchain.toml` file up the directory
tree, and finally the default. It then runs the real binary from `~/.rustup/toolchains/<name>/bin/`. Teams
pin versions with a `rust-toolchain.toml`:

```toml
[toolchain]
channel = "1.100"
components = ["clippy", "rustfmt", "rust-src"]
```

Rust ships a new stable release **every six weeks**. Stable releases are backward compatible: code that
compiled on 1.85 compiles on 1.100. Nightly gives you unstable features (`-Z` flags, `#![feature(...)]`). In
this curriculum you'll touch it only for Miri in module 11.

### 3.2 cargo: projects, builds, and the commands you'll type 10,000 times

```console
$ cargo new hello            # binary crate (src/main.rs); --lib for a library (src/lib.rs)
$ cd hello
$ cargo run                  # build (debug) + run
$ cargo check                # type/borrow check only, NO codegen: the fastest feedback
$ cargo build --release      # optimized build into target/release/
$ cargo test                 # build the test harness + run unit, integration and doc tests
$ cargo fmt                  # format everything (cargo fmt --check in CI)
$ cargo clippy               # lint (cargo clippy --fix applies machine-fixable suggestions)
$ cargo doc --open           # build HTML docs for your crate AND its deps, then open them
$ cargo add serde            # edit Cargo.toml for you (not needed in this std-only curriculum)
$ cargo tree                 # dependency graph
$ cargo build --timings      # HTML report of where build time goes
```

`cargo new hello` on 1.100 generates this:

```toml
[package]
name = "hello"
version = "0.1.0"
edition = "2024"

[dependencies]
```

Here's the key habit. **Default to `cargo check`, not `cargo build`.** It stops right after MIR borrow checking
and does no code generation, so it is typically several times faster. rust-analyzer runs this kind of check on
save. Build only when you want to *run* something.

**Workspaces.** This repo is a cargo workspace: one `Cargo.toml` at the root lists member crates
(`modules/*/exercises`, `modules/*/solutions`). All of them share one `Cargo.lock` and one `target/`
directory. `-p` selects a package:

```console
$ cargo test -p m00-exercises          # only this crate
$ cargo clippy -p m00-solutions --all-targets -- -D warnings
```

Note the `--`. Arguments **before** it go to cargo. Arguments **after** it go to the underlying tool: rustc,
clippy, or the compiled test binary. You will use this a lot.

### 3.3 Tests and test filters

A test is a function annotated `#[test]`. Unit tests usually live in a `#[cfg(test)] mod tests` at the bottom
of the file they test. `cfg(test)` means the module is compiled **only** when building the test harness, so it
costs nothing in your real binary.

```rust
pub fn double(x: i32) -> i32 {
    x * 2
}

#[cfg(test)]
mod tests {
    use super::*; // bring the parent module's items into scope

    #[test]
    fn doubles_positive() {
        assert_eq!(double(21), 42);
    }

    #[test]
    #[should_panic(expected = "overflow")]
    fn overflow_panics_in_debug() {
        double(i32::MAX); // debug builds check for overflow (see 3.6)
    }
}
```

What the compiler actually does: `cargo test` compiles your crate a **second time** with `--test`. That flag
turns on `cfg(test)`, collects every `#[test]` function, and generates a `main` that runs them **in parallel on
multiple threads** and **captures their stdout**. That's why `println!` output inside a passing test is
invisible by default.

The filter syntax is worth memorizing. A filter is a **substring of the test's full path**, such as
`ex03_fizzbuzz::tests::fizz_buzz_fizzbuzz`:

```console
$ cargo test -p m00-exercises ex03                 # every test whose path contains "ex03"
$ cargo test -p m00-exercises fizzbuzz::tests::seq # narrower substring
$ cargo test -- --exact tests::alpha_one           # exact full path only
$ cargo test -- --skip slow                        # everything EXCEPT paths containing "slow"
$ cargo test -- --ignored                          # only #[ignore] tests
$ cargo test -- --include-ignored                  # everything
$ cargo test -- --nocapture                        # show println! output from tests
$ cargo test -- --test-threads=1                   # serial (tests that share a file, port, ...)
$ cargo test -- --list                             # list test names without running them
$ cargo test --lib / --doc / --test NAME           # unit / doc-tests / one integration-test file
```

Exercise ex15 makes you drive every one of these.

### 3.4 Watch mode: closing the loop

```console
$ cargo watch -x check                                   # re-check on every save
$ cargo watch -x 'test -p m00-exercises ex03'            # re-run one exercise's tests on save
$ cargo watch -c -x clippy                               # -c clears the screen each time
```

`cargo-watch` (installed via `cargo install cargo-watch`) re-runs a cargo command whenever a file changes. Its
own README now points to **bacon** and **watchexec** as actively developed alternatives, and either one is a
fine choice. The point is the habit: keep a terminal split next to your editor that always shows the current
state of the code. Combined with rust-analyzer's inline errors, you rarely need to "go run the compiler" at all.

### 3.5 rust-analyzer, rustfmt, clippy, rustdoc

- **rust-analyzer** is the language server: completion, inline types ("inlay hints"), go-to-definition (into
  `std` too, if `rust-src` is installed), rename, and "expand macro recursively" (put the cursor on
  `println!`). It's the cheapest way to see what a macro becomes. Learn your editor's shortcuts for *hover
  type*, *go to definition*, *find references*, *rename*, and *code action*. They're worth hours.
- **rustfmt** gives you one canonical style. Nobody argues about formatting in Rust. Configure it via
  `rustfmt.toml` sparingly, if at all. Run `cargo fmt --check` in CI.
- **clippy** adds over 800 lints (842 on 1.100) in groups: `correctness` (deny by default), `suspicious`, `style`,
  `complexity`, `perf` (all warn by default), plus opt-in `pedantic`, `nursery`, `restriction`, and `cargo`.
  Run it constantly. Every lint has a page at `https://rust-lang.github.io/rust-clippy/` explaining *why*.
  Reading those pages is one of the fastest ways to learn idioms.
- **rustdoc** turns `///` (outer) and `//!` (inner) doc comments into HTML. Code blocks inside doc comments
  are compiled and run by `cargo test` as **doc-tests**, so examples can't silently rot:

````rust
/// Converts Celsius to Fahrenheit.
///
/// ```
/// assert_eq!(m00_solutions::ex04_temperature::c_to_f(100.0), 212.0);
/// ```
pub fn c_to_f(c: f64) -> f64 {
    c * 9.0 / 5.0 + 32.0
}
````

### 3.6 Debug vs release: same source, different programs

`cargo build` uses the **`dev` profile**. `cargo build --release` uses the **`release` profile**. Their
defaults are:

| setting            | `dev` (debug)       | `release`        | effect |
|--------------------|---------------------|------------------|--------|
| `opt-level`        | 0                   | 3                | how hard LLVM optimizes |
| `debug`            | true (full)         | false            | debug info for debuggers/profilers |
| `debug-assertions` | on                  | off              | `debug_assert!` runs or is compiled out |
| `overflow-checks`  | **on**              | **off**          | integer overflow panics vs **wraps** |
| `incremental`      | on                  | off              | reuse previous compilation work |
| `codegen-units`    | 256                 | 16               | parallelism vs cross-unit optimization |

(This repo's root `Cargo.toml` overrides `[profile.release] debug = 1` so that profilers can read stack
traces in module 13.)

Here's the most important difference for correctness: **integer overflow**. I ran this program both ways:

```rust
#[inline(never)]
fn add(a: u8, b: u8) -> u8 {
    a + b
}

fn main() {
    let x: u8 = std::hint::black_box(200); // stop the optimizer from folding it at compile time
    println!("{}", add(x, 100));
}
```

```console
$ cargo run
thread 'main' (1083795) panicked at src/main.rs:3:5:
attempt to add with overflow
$ cargo run --release
44
```

In release, 200 + 100 = 300 wraps modulo 256 to 44. This is **defined behavior** (two's-complement wrapping),
not undefined behavior as signed overflow is in C. Still, it is almost certainly a bug. When wrapping is what
you *mean*, say so explicitly: `a.wrapping_add(b)`, `a.checked_add(b)` (returns `Option`),
`a.saturating_add(b)`, or `a.overflowing_add(b)`. Exercise ex11 drills this.

Performance: debug builds can be 10-100x slower than release for iterator-heavy code, because nothing gets
inlined. **Never benchmark or judge Rust's speed from a debug build.**

### 3.7 Editions

An **edition** (2015, 2018, 2021, 2024) is an opt-in set of *source-level* changes that would otherwise break
old code: new keywords, changed defaults, and different lint levels. You set it per crate in `Cargo.toml`.
Edition 2024 was stabilized in Rust 1.85 and is what this curriculum uses. Three facts matter:

1. **Editions are per crate and fully interoperable.** A 2024 crate can depend on a 2015 crate. All editions
   compile to the same MIR, so there is no ecosystem split.
2. Editions aren't versions. You get new compiler features on every edition. Only the rare *breaking*
   syntax and semantics changes are gated behind one.
3. `cargo fix --edition` migrates code automatically, as far as possible.

Some edition-2024 changes you'll meet later: `gen` is a reserved keyword. Attributes that can cause UB must be
marked unsafe, e.g. `#[unsafe(no_mangle)]` (you'll use that one below). `extern` blocks must be written
`unsafe extern`. `impl Trait` return types capture all in-scope lifetimes by default (module 07). Temporaries
in `if let` scrutinees and block tail expressions are dropped earlier (module 08). Taking references to
`static mut` is denied by default through the `static_mut_refs` lint (module 09).

### 3.8 Reading compiler errors

rustc's errors are among the best in any language, but only if you read them **completely and in order**.
Here is real output from Rust 1.100:

```text
error[E0382]: borrow of moved value: `s`
 --> e1.rs:4:16
  |
2 |     let s = String::from("hi");
  |         - move occurs because `s` has type `String`, which does not implement the `Copy` trait
3 |     let t = s;
  |             - value moved here
4 |     println!("{s} {t}");
  |                ^ value borrowed here after move
  |
help: consider cloning the value if the performance cost is acceptable
  |
3 |     let t = s.clone();
  |              ++++++++

error: aborting due to 1 previous error

For more information about this error, try `rustc --explain E0382`.
```

Anatomy:

```text
error[E0382]          ← stable error CODE: look it up with `rustc --explain E0382`
: borrow of moved ... ← one-line summary: often enough on its own
 --> e1.rs:4:16       ← file:line:column of the PRIMARY span (the ^^^)
 - labels             ← secondary spans tell the STORY: "moved here" ... "used here"
help:                 ← a suggested fix, often machine-applicable (cargo fix / clippy --fix)
note:                 ← background facts ("doesn't implement Copy")
```

Here's the method I use:

1. **Fix the first error first.** Later errors are often consequences of earlier ones.
2. Read the labels **as a story in line order**: where the value came from, what happened to it, and where it
   was misused.
3. If the code is unfamiliar, run `rustc --explain EXXXX`. You get an explanation plus erroneous and fixed
   examples, offline.
4. Treat `help:` as a *hypothesis*, not an order. Here `.clone()` compiles, but borrowing (`let t = &s;`) is
   usually the better fix. The compiler optimizes for "make it compile", and you optimize for "make it right".
5. Note which **stage** the error came from (section 2.2). A type error and a borrow error need different
   kinds of thinking.

The `broken/` directory has seven files, each of which fails with one specific error. Fix them all (Day 3).

---

## 4. Under the hood: how Rust compiles, in more detail

### 4.1 The stages, with what each one is for

- **Lexing and parsing → AST.** The text becomes a syntax tree. Macros are still unexpanded calls at this point.
- **Macro expansion and name resolution** (still on the AST). `println!("{x}")` expands into code that
  builds a `fmt::Arguments` and calls into `std::io`. Format strings are parsed and **checked at compile time**
  (`broken/b06`). Every identifier is resolved to a definition, so a typo gives E0425 (`broken/b04`).
  `cargo expand` (a third-party subcommand, `cargo install cargo-expand`) prints the expanded source. It
  relies on rustc's unstable `-Zunpretty=expanded` output, so check its README for the current toolchain
  requirements.
- **HIR** (High-level IR) is a desugared AST. `for` loops become `loop` + `match` on `Iterator::next`,
  `while let` becomes `loop` + `match`, and `?` becomes a `match` on `Try::branch`. **Type inference and
  checking** and **trait resolution** happen here. E0308 (mismatched types) and E0277 (trait not implemented)
  come from this stage.
- **THIR** (Typed HIR) is a fully typed, even more explicit tree. **Match exhaustiveness** (E0004) and
  **unsafe checking** (E0133) run on it, and MIR is built from it.
- **MIR** (Mid-level IR) is a **control-flow graph** of basic blocks with explicit temporaries, moves,
  copies, drops, and checks. This is where the **borrow checker** runs. Borrow checking needs to ask
  flow-sensitive questions like "on *every* path that reaches this line, is `s` still initialized, and is no
  `&mut` to it alive?", and those are graph questions. A CFG answers them naturally, and a tree doesn't. Rust
  2018 moved borrowck onto MIR. That change was "non-lexical lifetimes" (NLL): borrows end where they're last
  *used*, not at the end of their lexical scope. MIR is also where **const evaluation** happens: rustc's compile-time interpreter executes MIR
  (Miri, the UB detector from module 11, is built on that same interpreter), where MIR-level optimizations happen, and where
  **monomorphization** collects every concrete instantiation of every generic (`Vec<i32>`, `Vec<String>`, ...)
  to be compiled separately (module 06).
- **LLVM IR** is a typed, assembly-like language in SSA form. rustc hands it to **LLVM**, which does the
  heavy optimizations: inlining, constant propagation, dead code elimination, loop unrolling, vectorization.
- **Machine code**: LLVM selects instructions and allocates registers for your CPU. It emits one object file
  per **codegen unit**. Splitting into units makes codegen parallel, at some cost to cross-unit optimization.
- **Linking**: the system linker combines your objects with the precompiled `std`, your dependencies, and
  the C runtime into one executable. Rust links its own crates **statically** by default.

A precision note: rustc isn't literally a sequence of passes. It is **query-based** ("give me the type of
item X", "give me the MIR of function Y"), with results cached on disk for **incremental compilation**. The
pipeline above is the dependency order of those queries, and it's the right mental model.

### 4.2 Seeing MIR for yourself

MIR output is available on stable. Here's what `a + b` on `u8` becomes in a debug build:

```console
$ rustc --edition 2024 --crate-type lib --emit=mir -o add.mir add.rs
```

```text
fn add(_1: u8, _2: u8) -> u8 {
    debug a => _1;
    debug b => _2;
    let mut _0: u8;
    let mut _3: (u8, bool);

    bb0: {
        _3 = AddWithOverflow(copy _1, copy _2);
        assert(!move (_3.1: bool), "attempt to compute `{} + {}`, which would overflow",
               copy _1, copy _2) -> [success: bb1, unwind continue];   // (wrapped for print)
    }

    bb1: {
        _0 = move (_3.0: u8);
        return;
    }
}
```

The output is easy to read once you know the shape. `_0` is always the return slot, `_1`.. are the arguments,
and `bb0`, `bb1` are basic blocks. The overflow check from section 3.6 is an explicit `assert` terminator with
two exits: success continues to `bb1`, and failure panics. The words `copy` and `move` on every operand are
exactly what the borrow checker reasons about. (HIR and THIR dumps, `-Zunpretty=hir` and
`-Zunpretty=thir-tree`, are nightly-only: on stable you get `error: the option 'Z' is only accepted on the
nightly compiler`.)

### 4.3 Seeing LLVM IR and assembly

```console
$ rustc --edition 2024 --crate-type lib -C opt-level=0 --emit=llvm-ir -o add0.ll add.rs
$ rustc --edition 2024 --crate-type lib -C opt-level=3 --emit=asm     -o add3.s  add.rs
$ cargo rustc --release -- --emit=asm      # inside a cargo project; then: find target -name '*.s'
```

The same function, unoptimized and optimized, as LLVM IR:

```text
; opt-level=0: the overflow check survives as a compare + branch to a panic
define i8 @add_nm(i8 %a, i8 %b) unnamed_addr #0 {
start:
  %_3.0 = add i8 %a, %b
  %_3.1 = icmp ult i8 %_3.0, %a
  br i1 %_3.1, label %panic, label %bb1
bb1:
  ret i8 %_3.0
panic:
  call void @..panic_const_add_overflow(...)
  unreachable
}

; opt-level=3 (release profile has no overflow checks): a single wrapping add
define noundef i8 @add_nm(i8 noundef %a, i8 noundef %b) unnamed_addr #1 {
start:
  %_0 = add i8 %b, %a
  ret i8 %_0
}
```

And the AArch64 assembly at `opt-level=3` (Apple Silicon):

```text
_add_nm:
	add	w0, w1, w0
	ret
```

Arguments arrive in registers `w0` and `w1`, the result is returned in `w0`, and there is no stack frame at
all. The optimizer can also do much more. This function

```rust
#[unsafe(no_mangle)]
pub fn sum_to(n: u64) -> u64 {
    (1..=n).sum()
}
```

compiles at `opt-level=3` to a few branches (for `n == 0` and `n == 1`) plus a multiply (`mul`/`umulh`),
and **no loop**. LLVM
recognized the sum and replaced it with the closed-form formula n(n+1)/2. That's what people mean by
"zero-cost abstractions": the iterator chain leaves no trace in the machine code.

There's a pitfall that confuses everyone the first time, and I verified it on 1.100. If you emit asm for a
library containing a small, non-generic `pub fn` at `opt-level` ≥ 1, **the function may not appear at all**.
rustc marks small functions as cross-crate-inlinable and leaves code generation to the crate that calls them.
To force a symbol, add `#[inline(never)]` or `#[unsafe(no_mangle)]`. The `no_mangle` version also gives a
readable name (`_add_nm` instead of `__RNvCs..._3add3add`, which is a "v0"-mangled name). Generic functions
are never emitted until they are instantiated, for the same monomorphization reason.

**Compiler Explorer (godbolt.org)** does all of this in the browser. Pick a Rust compiler, pass
`-C opt-level=3 --edition 2024`, and color-coded lines map source to assembly. Make functions `pub` and apply
the trick above. For local work, the third-party `cargo-show-asm` (`cargo install cargo-show-asm`, then
`cargo asm crate::path::to_fn`) is the most convenient tool. Godbolt and `cargo asm` will be your main
instruments in module 13.

### 4.4 Sizes: the numbers to know now

These are on a 64-bit target, verified with `size_of::<T>()`. `size_of` is in the prelude, so you can call it
without a `use`.

| type                | bytes | where the *contents* live |
|---------------------|-------|---------------------------|
| `i32`, `char`       | 4     | inline (`char` is a Unicode scalar value, not a byte) |
| `bool`, `u8`        | 1     | inline |
| `()`                | 0     | a zero-sized type: takes no space at all |
| `&str`              | 16    | fat pointer (ptr, len); bytes are elsewhere |
| `String`, `Vec<T>`  | 24    | (ptr, cap, len) inline; elements on the heap |
| `Box<i32>`          | 8     | pointer inline; the `i32` on the heap |
| `Option<Box<i32>>`  | 8     | the "niche" optimization: `None` is the null pointer |
| `Option<i32>`       | 8     | tag (padded to 4) + 4-byte payload (an `i32` has no spare bit patterns) |
| `[u8; 16]`          | 16    | inline: arrays have no header |
| `(u8, u32)`         | 8     | 5 bytes of data, padded so the `u32` is 4-aligned |

The stack is small and fixed. The main thread typically gets 8 MiB on macOS and Linux, and threads spawned
with `std::thread::spawn` get 2 MiB by default. Overflowing it aborts the whole process with
`thread 'main' (<thread id>) has overflowed its stack` followed by `fatal runtime error: stack overflow`.
(It is an abort, not a panic: no unwinding, no `Drop`, and `catch_unwind` can't intercept it.) Big or dynamically sized data goes on the heap, and only its
fixed-size "handle" sits on the stack.

---

## 5. Idiomatic Rust (the habits to start on day one)

| Don't | Do | Enforced by |
|-------|----|-------------|
| `return x;` as the last line | end with the expression `x` | `clippy::needless_return` |
| `let r = expr; r` | just `expr` | `clippy::let_and_return` |
| `if s.len() == 0` | `if s.is_empty()` | `clippy::len_zero` |
| `fn f(s: &String)` / `fn f(v: &Vec<T>)` | `fn f(s: &str)` / `fn f(v: &[T])` | `clippy::ptr_arg` |
| `out.push_str("!")` | `out.push('!')` | `clippy::single_char_add_str` |
| `for i in 0..v.len() { v[i] }` | `for x in &v` / iterators | `clippy::needless_range_loop` |
| `x = x + 1` | `x += 1` | `clippy::assign_op_pattern` |
| `format!("{}", name)` | `format!("{name}")` | `clippy::uninlined_format_args` (pedantic) |
| `n % 3 == 0` on unsigned | `n.is_multiple_of(3)` | `clippy::manual_is_multiple_of` |
| leaving `dbg!` in committed code | remove it | `clippy::dbg_macro` (restriction) |
| `x as f64` for a lossless widening | `f64::from(x)` | `clippy::cast_lossless` (pedantic) |
| `a == b` on floats | compare with a tolerance | `clippy::float_cmp` (pedantic) |

Formatting idioms, which ex02, ex06, and ex09 drill:

```rust
let name = "ferris";
let pi = 3.14159_f64;
let n = 255_u32;
assert_eq!(format!("{name:>8}|"), "  ferris|"); // right-align, width 8
assert_eq!(format!("{name:<8}|"), "ferris  |"); // left-align
assert_eq!(format!("{name:^8}|"), " ferris |"); // center
assert_eq!(format!("{pi:.2}"), "3.14");         // precision
assert_eq!(format!("{pi:8.3}"), "   3.142");    // numbers right-align by default
assert_eq!(format!("{n:#x} {n:#b}"), "0xff 0b11111111");
assert_eq!(format!("{n:08b}"), "11111111");
assert_eq!(format!("{n:05}"), "00255");
let w = 6;
assert_eq!(format!("{n:>w$}"), "   255");       // width from a variable
assert_eq!(format!("{{}}"), "{}");              // literal braces are doubled
```

Debug output:

```rust
#[derive(Debug)]
struct P { x: i32, name: &'static str }

let p = P { x: 5, name: "pt" };
println!("{p:?}");   // P { x: 5, name: "pt" }
println!("{p:#?}");  // pretty, multi-line:
                     // P {
                     //     x: 5,
                     //     name: "pt",
                     // }
let b = dbg!(2 * 2) + 1;   // stderr: [src/main.rs:LINE:COL] 2 * 2 = 4   and returns 4, so b == 5
dbg!(&p);                  // pass a reference, or dbg! MOVES p (it takes ownership and returns it)
```

`dbg!` writes to **stderr** (not stdout), prints file:line:column plus the *expression text*, and **returns
its argument**, so you can wrap any sub-expression without restructuring code. It works in release builds
too. It isn't compiled out.

More rules:

- **Derive `Debug` on almost every type you define** (API guideline C-DEBUG). Implement `Display` only when
  there's one obvious user-facing text form (ex10).
- **`cargo fmt` and `cargo clippy` before every commit.** In CI, use
  `cargo clippy --all-targets -- -D warnings`. Don't put `#![deny(warnings)]` in library source, because a
  future compiler that adds a lint would break your users' builds.
- **Name tests as sentences describing behavior**: `centuries_are_not_leap_unless_div_400`, not `test3`.
  The test name is the first thing you read when it fails.

---

## 6. Performance notes

- **Measure release builds only.** `cargo run --release`. Debug builds keep overflow checks, never inline,
  and keep every iterator adapter as a real function call.
- **`format!` allocates** a new `String` every time. In hot loops, write into a reused buffer with
  `write!(&mut buf, ...)` (`use std::fmt::Write`), or write straight to a locked, buffered stdout
  (`let mut out = std::io::stdout().lock();` and then `writeln!(out, ...)`). `println!` locks stdout on
  **every call**. stdout is line-buffered, so each newline also triggers a write syscall. That's fine for a
  few lines and slow for a million (ex16 and the project touch this).
- **Overflow checks cost something in debug**: one compare and one branch per arithmetic op, which you saw in
  the IR above. In release they're gone. If you want them in release too, set
  `[profile.release] overflow-checks = true`, which some security-sensitive projects do.
- **Compile-time performance is part of your feedback loop.** `cargo check` beats `cargo build`.
  Incremental builds beat clean ones. `cargo build --timings` shows which crate is slow. Heavy generics
  (monomorphization) and big dependency trees are the usual culprits (module 13).
- **Abstractions are zero-cost only after optimization.** The `(1..=n).sum()` example became a formula at
  `-O3` and stays a loop of function calls at `-O0`. Check with Godbolt, not with folklore.

---

## 7. Common compiler errors you'll meet this week

| Code | Message (abridged) | Usual cause | Fix |
|------|--------------------|-------------|-----|
| E0308 | mismatched types: expected `i32`, found `()` | trailing `;` on the last expression | remove the `;` (`broken/b01`) |
| E0384 | cannot assign twice to immutable variable | missing `mut` | `let mut x`, or restructure to avoid mutation (`broken/b02`) |
| E0277 | `T` doesn't implement `std::fmt::Display` | `{}` on a type without `Display` | `{:?}` + `#[derive(Debug)]`, or `impl Display` (`broken/b03`) |
| E0425 | cannot find value `x` in this scope | typo / out of scope | follow the "similar name exists" help (`broken/b04`) |
| E0382 | borrow of moved value | using a non-`Copy` value after moving it | borrow (`&`) instead of moving; `.clone()` only if needed (`broken/b05`) |
| (none) | 2 positional arguments in format string, but there is 1 argument | format string/argument mismatch | fix the format string (`broken/b06`) |
| E0599 | no method named `foo` found | wrong type, or a trait not in scope | check the type with rust-analyzer hover; `use` the trait |
| E0061 | this function takes 2 arguments but 1 argument was supplied | call/definition mismatch | match the signature |
| E0004 | non-exhaustive patterns | `match` missing a case | add arms or `_ =>` (module 03) |

Real output for E0308:

```text
error[E0308]: mismatched types
 --> e2.rs:1:27
  |
1 | fn add(a: i32, b: i32) -> i32 {
  |    ---                    ^^^ expected `i32`, found `()`
  |    |
  |    implicitly returns `()` as its body has no tail or `return` expression
2 |     a + b;
  |          - help: remove this semicolon to return this value
```

---

## 8. Practicing deliberately: how to actually get good

Reading this curriculum won't make you an elite Rust engineer. **Retrieval** will: producing code from an
empty file, under mild time pressure, repeatedly, spaced out over days. The research behind this is solid.
The *testing effect* says recalling beats re-reading, and the *spacing effect* says reviews spread over
increasing intervals beat cramming.

**The kata loop** (every drill in `drills.md`):

1. Open a **blank file** (`cargo new --lib /tmp/kata` or a scratch module). No copy-paste, no looking at
   old solutions, no AI completion. Turn off Copilot-style tools for drills. rust-analyzer is allowed,
   since it's part of your real environment.
2. Start a timer. Write the solution **and its tests**.
3. Stop when the tests pass and clippy is clean. Write down the time.
4. Compare with the reference solution. Note **one** thing to do differently, then write the solution again
   from blank immediately if you missed the target time by a lot.
5. Schedule repetitions on **day 1, 3, 7, 14, 30** after first contact. Each time, beat the target with
   zero references. A drill is "graduated" when you hit the target twice in a row without hesitation.

**Write-from-blank for exercises.** After you solve an exercise, delete your function body the next day and
write it again. The second attempt is where learning consolidates.

**Read errors before fixes.** When you get stuck, spend 60 seconds explaining the compiler error *out loud*
(to yourself or in a notes file) before you change any code. Over time you'll start predicting errors
before you compile, which is the real goal.

**Keep a log.** A `LOG.md` in your learning repo, one line per session: date, what you did, drill times,
one thing you learned, one thing that confused you. Review it every Sunday. Confusions turn into your next
drills.

### Setting up your learning repo

This repository is your learning repo. A good setup looks like this:

```text
rust-mastery/
  Cargo.toml                  # workspace: members = ["modules/*/exercises", "modules/*/solutions"]
  modules/00-.../exercises    # you edit these
  modules/00-.../solutions    # peek only after an honest attempt (or a 20-minute stuck timer)
  kata/                       # YOUR blank-file drill attempts (a workspace member, or a separate crate)
  LOG.md                      # session log + drill times
```

Recommended setup:

1. Commit often: `git commit -m "m00 ex03 fizzbuzz"`. Your history becomes your progress record.
2. Editor: install rust-analyzer. Enable format-on-save and "check on save" using clippy:
   the setting is `rust-analyzer.check.command = "clippy"`.
3. Terminal layout: editor | `cargo watch -c -x 'test -p m00-exercises ex05'` | a free shell.
4. Bookmarks: `rustup doc --std` (offline std docs), the clippy lint list, godbolt.org, and The Book.

---

## 9. Day-by-day plan (5 days)

Each day has four parts: read (30-45 min), exercises (45-60 min), drills (15-30 min), and project or
exploration (the rest). Drills are referenced by number from `drills.md`. There are no earlier modules to
review yet, so the spaced repetitions here are within the module. From module 01 on, each day plan also
schedules reviews of earlier modules' drills.

**Day 1: tools and the loop.**
- Read sections 1, 2, 3.1-3.5, and 8. Set up your learning repo, editor, and `cargo watch`.
- Verify the toolchain: `rustup show`, `cargo --version`, `cargo clippy --version`, `rustup doc --std`.
- Exercises: ex01 hello, ex02 format basics, ex03 fizzbuzz, ex04 temperature.
- Drills (first contact): D1 (toolchain command sheet), D2 (fizzbuzz), D3 (temperature).
- Start `LOG.md`.

**Day 2: printing, debugging, tests.**
- Read section 5 (formatting and debug parts) and re-read 3.3 (tests and filters).
- Exercises: ex05 debug printing, ex06 predict-the-format, ex07 `dbg!`, ex08 writing tests, ex09 number formats.
- Drills: D4 (Debug and `dbg!`), D5 (format alignment), D6 (leap year with tests). If you missed the target
  time on D2 or D3 yesterday, redo that drill once from blank now. Its scheduled repetition is still day 3.
- Exploration: run `cargo test -p m00-exercises -- --list`, try `--nocapture`, `--skip`, `--exact`.

**Day 3: how Rust compiles.**
- Read sections 3.6-3.8, 4, and 7.
- Fix all seven `broken/` files. For each one, name the pipeline stage that reports it before you look at
  `solutions/broken_fixed/README.md`.
- Exercises: ex11 overflow and profiles, ex12 stack/heap sizes, ex13 pipeline quiz.
- Lab (30 min): reproduce section 4.2 and 4.3 on your machine with `--emit=mir`, `--emit=llvm-ir`, and
  `--emit=asm`, then on godbolt.org. Run the overflow program in debug and release.
- Drills: D7 (number formats round-trip), D10 (pipeline diagram from memory). **Repetition: D1, D2, D3** (day 3 for them).

**Day 4: idioms and Display.**
- Read section 6 and re-read 5.
- Exercises: ex10 `Display` impl, ex14 refactor-to-idiomatic, ex15 Collatz and test filters, ex16 table render.
- Drills: D8 (Display for a type), D9 (Collatz + ignored test). **Repetition: D4, D5, D6** (day 3 for them).
- Project: milestones 1-2 of `project.md`.

**Day 5: integration.**
- Exercise: ex17 parse-and-convert (★★★★).
- Project: milestones 3-4, plus the "compiler lab" milestone.
- Drills: D11 (parse a conversion line), D12 (stdout table writer). **Repetition: D7, D10.**
- Answer every self-check question (section 10) without looking, then check yourself.
- Write your week summary in `LOG.md`.

**After this module:** every drill keeps its repetition schedule (see the table at the top of `drills.md`).
Day 6 is the first day of module 01, so for example D1-D3 come due again on module 01's day 2 (module day 7).
Module 01's day plan lists these reviews.

---

## 10. Self-check questions

1. What does `rustup` do that `cargo` doesn't? Which binary actually runs when you type `cargo`?
<details><summary>Answer</summary>

rustup installs and selects toolchains (rustc, cargo, std, clippy, rustfmt, docs) and components. The
`cargo` in `~/.cargo/bin` is a rustup *proxy*. It resolves the toolchain from `+toolchain`,
`RUSTUP_TOOLCHAIN`, a directory override, `rust-toolchain.toml`, or the default, and then runs that
toolchain's real cargo.
</details>

2. Why is `cargo check` faster than `cargo build`, and which errors can it still report?
<details><summary>Answer</summary>

It skips code generation (LLVM and linking), which is usually most of the build time. It still runs
parsing, macro expansion, name resolution, type checking, and MIR borrow checking, so it reports every
compile error and almost every warning. A few errors that only show up at monomorphization or codegen time
can slip past it, but you'll rarely hit one.
</details>

3. On which intermediate representation does borrow checking run, and why that one?
<details><summary>Answer</summary>

MIR. MIR is a control-flow graph with explicit moves, copies, drops, and basic blocks. Questions like "is
this value initialized on every path to here?" and "is a conflicting borrow live at this point?" are
data-flow questions over a CFG. Running on MIR is what enables non-lexical lifetimes: a borrow ends at its
last use, not at the end of its scope.
</details>

4. `let x: u8 = 255; let y = x + 1;` with `x` coming from runtime input: what happens in debug? In release?
<details><summary>Answer</summary>

Debug panics with "attempt to add with overflow", because `overflow-checks` is on in the dev profile.
Release wraps to `0` (defined two's-complement behavior, not UB). To make the intent explicit, use
`checked_add`, `wrapping_add`, `saturating_add`, or `overflowing_add`. (If both operands are compile-time
constants, rustc's `arithmetic_overflow` lint rejects the code at compile time.)
</details>

5. You emitted assembly for a library with a tiny `pub fn` at `-O`, and the function isn't there. Why, and how
do you make it appear?
<details><summary>Answer</summary>

rustc treats small non-generic functions as cross-crate inlinable, so it doesn't codegen them in the
defining crate. The calling crate will inline them. Add `#[inline(never)]` or `#[unsafe(no_mangle)]` to force
a symbol (and `no_mangle` gives it a readable name). Generic functions aren't emitted until instantiated.
</details>

6. What's the difference between `{}`, `{:?}`, and `{:#?}`, and which traits do they require?
<details><summary>Answer</summary>

`{}` uses `Display`, the user-facing form, which you implement by hand. `{:?}` uses `Debug`, the
programmer-facing form, usually derived. `{:#?}` is `Debug` with the alternate flag, which derived `Debug`
renders as pretty multi-line output. Using a format a type doesn't support is a compile-time error (E0277).
</details>

7. Name three properties of `dbg!` that `println!` doesn't have.
<details><summary>Answer</summary>

It prints to stderr, it includes `[file:line:col]` and the source text of the expression, and it returns its
argument (taking ownership, so pass `&x` if you still need `x`). Also: it requires `Debug`, not `Display`,
and it isn't removed in release builds.
</details>

8. How do you run only the ignored tests in the `m00-exercises` crate whose path contains `ex15`, with output
shown?
<details><summary>Answer</summary>

`cargo test -p m00-exercises ex15 -- --ignored --nocapture`. The filter goes before `--` (cargo passes it to
the test binary), and the harness flags go after.
</details>

9. What is an edition, and can a 2024-edition crate depend on a 2015-edition crate?
<details><summary>Answer</summary>

An edition is an opt-in, per-crate set of source-level breaking changes (keywords, defaults, lint levels).
Yes: editions are fully interoperable, because all crates lower to the same internal representation. New
features generally arrive on all editions, and only syntax and semantics changes that would break old code
are edition-gated.
</details>

10. Why is `size_of::<String>()` 24 when the string holds a 1 MB text? Where is the text?
<details><summary>Answer</summary>

A `String` value is a fixed-size header: pointer, capacity, and length, each a `usize` (8 bytes on 64-bit).
The text lives in a heap allocation that the pointer refers to. `size_of` measures only the inline part.
</details>

11. Why does `Option<Box<i32>>` take 8 bytes while `Option<i32>` takes 8 too, but for a different reason?
<details><summary>Answer</summary>

`Box` can never be null, so the compiler uses the null bit pattern to represent `None` (the niche
optimization), which means no extra tag. `i32` uses all 2^32 bit patterns, so `Option<i32>` needs a separate
tag. With alignment that comes to 4 (tag, padded) + 4 = 8.
</details>

12. A colleague's error output shows 14 errors. What's your procedure?
<details><summary>Answer</summary>

Fix the first error only and recompile, because many later errors are cascades. For each error, read the code,
the summary, and every label in line order as a story, then any `note:`. Use `rustc --explain` for unfamiliar
codes. Treat `help:` as a suggestion to evaluate (clone vs borrow, for example), not an instruction.
Identify the stage (resolution, types, or borrowck) to choose the right kind of fix.
</details>

---

## 11. Further reading

- *The Rust Programming Language* ("The Book"), chapters 1 (Getting Started), 2 (Guessing Game), and 11
  (Writing Automated Tests), at `https://doc.rust-lang.org/book/`, or offline via `rustup doc --book`.
- *The Cargo Book*, especially "Profiles", "Workspaces", and "cargo test":
  `https://doc.rust-lang.org/cargo/`.
- *The rustup book*, "Overrides" and "Toolchains": `https://rust-lang.github.io/rustup/`.
- *The Rust Edition Guide*, the Rust 2024 chapter: `https://doc.rust-lang.org/edition-guide/`.
- *Rust Compiler Development Guide* ("rustc-dev-guide"), "Overview of the compiler", "The MIR", and "MIR
  borrow check": `https://rustc-dev-guide.rust-lang.org/`.
- *std::fmt* module docs, the full format-string grammar: `https://doc.rust-lang.org/std/fmt/`.
- *Clippy lint list*: `https://rust-lang.github.io/rust-clippy/`.
- *Rust API Guidelines*, checklist (C-DEBUG, C-COMMON-TRAITS): `https://rust-lang.github.io/api-guidelines/`.
- Compiler Explorer: `https://godbolt.org/`.
- *Rust for Rustaceans* (Jon Gjengset), chapter 6, "Testing", once you're past module 04.
- Jon Gjengset's YouTube channel, "Crust of Rust" series, for live-coded deep dives later in the curriculum.
- *Make It Stick* (Brown, Roediger, McDaniel): the learning science behind retrieval practice and spacing.
