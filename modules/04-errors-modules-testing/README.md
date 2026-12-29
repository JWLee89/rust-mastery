# Module 04 — Error Handling, Modules, Crates & Testing

> Prerequisites: Module 03 (enums, `match`, `Option`/`Result` basics). This module turns
> "I can write a function" into "I can ship a library or tool that fails well, is organized,
> and is proven correct by tests".

Crates: `exercises/` (`m04-exercises`) and `solutions/` (`m04-solutions`). Both crates are
themselves teaching artifacts: a nested module tree (`ex10_module_tree/`), a second binary
(`src/bin/mgrep_args.rs`), integration tests (`tests/`), shared test helpers
(`tests/common/mod.rs`), fixtures, and doc tests (`ex14`).

```text
cargo test -p m04-exercises ex03                       # one exercise
cargo test -p m04-exercises --test config_integration  # one integration-test file
cargo test -p m04-exercises --doc                      # doc tests only
cargo run  -p m04-solutions --bin mgrep_args_solution -- -in --colour=never foo
rustc --edition 2024 --crate-type lib broken/b02_missing_from_impl.rs
```

---

## 1. Why this matters

Writing a system "by hand from requirements" means most of your code is not the happy path.
It is the config file with a typo on line 41, the port that is already taken, the disk that is
full. In Rust, failure is part of the type signature, so the quality of your error design shows
up in every function. Then there is scale: once a project passes a few hundred lines, you need
modules and visibility to keep invariants local, crates and workspaces to split the work, and a
test suite you trust enough to refactor fearlessly. Elite Rust engineers are recognizable by
three things in this area: their errors tell you exactly what went wrong and where, their public
APIs are small and deliberate, and their tests catch the bugs that matter.

---

## 2. Mental model: intuition first

### 2.1 Two kinds of failure

```text
                   Is the failure caused by a BUG in this program?
                         /                                   \
                       yes                                    no
                        |                                      |
          panic!  (assert!, unwrap/expect             Result<T, E> / Option<T>
           on a broken invariant, index OOB)         (bad input, missing file,
                        |                              network down, parse fail)
          unwinds the thread, prints message,                  |
          exit code 101; tests catch with              caller decides: retry,
          #[should_panic]                              report, fall back, propagate (?)
```

A **panic** is a fire alarm: something that "cannot happen" happened, so continuing could
corrupt state. A **`Result`** is a letter in the mailbox: an expected outcome the caller must
open and handle. The same operation can be either, depending on who is responsible: `v[i]`
panics because the caller promised `i < len`; `v.get(i)` returns `Option` because the caller
admits it doesn't know. std routinely offers both (`[]`/`get`, `/`/`checked_div`,
`RefCell::borrow`/`try_borrow`).

### 2.2 `?` is an early-return with a conversion

```text
let cfg = read_config(path)?;

        +--------------------------+
        | read_config(path)        |
        +------------+-------------+
                     |
          Ok(v) -----+----- Err(e)
            |                 |
     cfg = v, continue     return Err(From::from(e))   <- converts e into
                                                          *this* fn's error type
```

### 2.3 Errors form a linked list

An error that wraps another error exposes it through `Error::source()`. Walking `source()`
gives the *causal chain*, from "what the user was trying to do" down to the OS error:

```text
StartupError ──source()──> ConfigError ──source()──> ReadError ──source()──> io::Error ──> None
"service 'api'             "failed to load            "could not read          "No such file
 failed to start"           configuration"             '/etc/app.toml'"         or directory"
```

Each level says **one** thing, in its own vocabulary. A reporter (anyhow, your `main`, a log
line) walks the list and prints it. That's the whole design in one picture: *display your own
message, return your cause from `source()`, never both*.

### 2.4 Modules are a tree of rooms with doors

```text
crate (src/lib.rs)                       privacy rule: an item is visible in the module
├── mod config        (private)          where it's defined AND in all its descendants.
│   ├── pub struct Config                `pub` opens the door one level up
│   ├── fn unquote    (private)          (and further, if every ancestor door is open,
│   └── mod tests     (#[cfg(test)])     or a `pub use` re-export punches a new door).
└── pub mod cli
    ├── pub fn parse_args
    └── pub(crate) fn levenshtein        children can see their parents' private items;
                                         parents can't see their children's.
```

A **crate** is one compilation unit (one `rustc` invocation) with one such tree. A **package**
(one `Cargo.toml`) contains at most one library crate and any number of binary crates. A
**workspace** groups packages that share a `Cargo.lock` and a `target/` directory, which is
exactly how this curriculum repo is built.

---

## 3. Core concepts

### 3.1 `panic!`, `unwrap`, `expect`: policy

`panic!` unwinds the current thread by default (running destructors), and the panic message
is printed by the panic hook. Real output from Rust 1.100 (note the new thread ID in parentheses):

```text
thread 'main' (1149715) panicked at panics.rs:3:41:
config port must be numeric: ParseIntError { kind: InvalidDigit }
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
```

That's `expect("config port must be numeric")` on an `Err`. Note that it appends the error's
**Debug** form. `unwrap()` prints ``called `Result::unwrap()` on an `Err` value: ...`` instead,
which tells the reader nothing about *why* you believed it couldn't fail.

Policy used throughout this curriculum (and in most serious codebases):

| Situation | Use |
|---|---|
| Expected failure (I/O, parsing user input, lookups) | `Result`/`Option` + `?` |
| Broken invariant, i.e. a bug in *this* code | `expect("why this can't fail")` |
| Caller violated a documented precondition | `assert!`/`panic!` + a `# Panics` doc section |
| Tests, examples, prototypes | `unwrap()` is fine |
| Constant input you can see is valid (`"127.0.0.1".parse()`) | `expect` (or a `const`) |

Write `expect` messages as the *invariant* ("validated settings always contain 'mode'"), not
the failure ("mode missing"). Clippy can enforce the policy in library code:
`clippy::unwrap_used` and `clippy::expect_used` (restriction group, opt-in),
`clippy::unwrap_in_result` (an `unwrap` inside a function that returns `Result` probably
should have been `?`), `clippy::panic_in_result_fn`, and `clippy::missing_panics_doc`
(pedantic).

Two more panic tools: `#[track_caller]` makes the reported location the *caller's* line (how
`Vec` indexing reports your line, not std's; used in ex12 and ex14), and
`std::panic::catch_unwind` catches unwinding panics. It exists for FFI boundaries and test
harnesses, **not** for control flow. With `panic = "abort"` in a profile there is no unwinding
at all.

### 3.2 `?` in full: what the compiler actually does

On stable you write `expr?`. The compiler lowers it through the (still unstable) `Try` and
`FromResidual` traits:

```rust,ignore
// `expr?` becomes, roughly:
match Try::branch(expr) {
    ControlFlow::Continue(v) => v,
    ControlFlow::Break(residual) => return FromResidual::from_residual(residual),
}
```

For `Result`, `branch` splits into `Ok(v)` or a residual `Result<Infallible, E>`, and std's
`impl<T, E, F: From<E>> FromResidual<Result<Infallible, E>> for Result<T, F>` boils down to
`return Err(From::from(e))`. So, practically:

```rust
use std::num::ParseIntError;

#[derive(Debug)]
struct AddError(ParseIntError);

impl From<ParseIntError> for AddError {
    fn from(e: ParseIntError) -> Self { AddError(e) }
}

fn add(a: &str, b: &str) -> Result<i32, AddError> {
    let a: i32 = match a.parse::<i32>() {
        Ok(v) => v,
        Err(e) => return Err(From::from(e)), // <- this is `a.parse()?`
    };
    let b: i32 = b.parse()?;
    Ok(a + b)
}
```

Consequences you must internalize:

1. `?` only works in a function (or closure, or `async` block) whose return type can absorb
   the residual: `Result`, `Option`, `ControlFlow`, `Poll`. In `fn main()` returning `()`
   you get **E0277** "the `?` operator can only be used in a function that returns `Result`
   or `Option`" (`broken/b01`).
2. `?` on `Option` only works in a fn returning `Option`, and the same goes for `Result`.
   Bridge them explicitly: `opt.ok_or(MyError::Missing)?`, `res.ok()?`.
3. The `From::from` call is how one function can `?` five different error types into one enum.
   If no `From` impl exists you get **E0277** "`?` couldn't convert the error to
   `ConfigError`" (`broken/b02`).
4. `From` conversion is *static dispatch*: it costs exactly what your `from` body costs.
   Wrapping into an enum variant is a move; converting into `Box<dyn Error>` is a heap
   allocation.

`main` and tests can return `Result`. With `fn main() -> Result<(), E>` where `E: Debug`, the
`Termination` impl prints `Error: {e:?}` to stderr and exits with code 1 (real output):

```text
Error: ParseIntError { kind: InvalidDigit }
```

It uses **Debug**, not Display. That's why application report types (anyhow, ex16's `Report`)
implement `Debug` as the pretty, human-readable report.

### 3.3 Custom error enums: `Display` + `Error`

```rust
use std::{error::Error, fmt, io, num::ParseIntError};

#[derive(Debug)]
pub enum ConfigError {
    Io(io::Error),                                   // wraps a cause
    BadPort { line: usize, source: ParseIntError },  // cause + context
    MissingKey(&'static str),                        // leaf: no cause
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Io(_) => f.write_str("failed to read config"),
            ConfigError::BadPort { line, .. } => write!(f, "line {line}: invalid port"),
            ConfigError::MissingKey(k) => write!(f, "missing required key '{k}'"),
        }
    }
}

impl Error for ConfigError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ConfigError::Io(e) => Some(e),
            ConfigError::BadPort { source, .. } => Some(source),
            ConfigError::MissingKey(_) => None,
        }
    }
}

impl From<io::Error> for ConfigError {
    fn from(e: io::Error) -> Self { ConfigError::Io(e) }
}
```

What the trait actually is (`library/core/src/error.rs`; `Error` lives in `core` since 1.81,
re-exported as `std::error::Error`):

```rust,ignore
pub trait Error: Debug + Display {
    fn source(&self) -> Option<&(dyn Error + 'static)> { None }
    // deprecated: description(), cause(); unstable: provide()
}
```

* `Debug + Display` are supertraits, so forgetting `Display` is **E0277**
  "`ParseError` doesn't implement `std::fmt::Display`" (`broken/b05`).
* Every method has a default, so a leaf error is just `impl Error for MyError {}`.
* The returned reference is `'static`-bounded (the error *type* owns its data) because
  downcasting (`downcast_ref::<T>()`) needs `TypeId`, which only exists for `'static` types.

Message conventions (std's own and the API guidelines): lowercase, no trailing period,
concise, and **do not** include the source's message when you also return it from `source()`.
Otherwise a reporter prints "invalid port: invalid digit found in string: invalid digit found
in string".

When there are two variants wrapping the same type (two `ParseIntError`s for different
fields), you can't have two `From` impls. Pick the variant at the call site with
`map_err(|source| ConfigError::BadPort { line, source })?`. Use `map_err` whenever you need to
attach context the inner error doesn't have (line number, path, key), as `Config::load_file`
does in ex09.

### 3.4 Type-erased errors: `Box<dyn Error + Send + Sync + 'static>`

```rust
use std::error::Error;
type BoxError = Box<dyn Error + Send + Sync + 'static>;

fn parse_pair(s: &str) -> Result<(i32, i32), BoxError> {
    let (a, b) = s.split_once(',').ok_or("missing comma")?; // &str -> BoxError
    Ok((a.trim().parse()?, b.trim().parse()?))               // ParseIntError -> BoxError
}
```

This works because std provides `impl<'a, E: Error + Send + Sync + 'a> From<E> for Box<dyn
Error + Send + Sync + 'a>` plus `From<&str>` and `From<String>`. Layout: a **fat pointer**,
16 bytes on 64-bit targets:

```text
Box<dyn Error + Send + Sync>
+-----------+-----------+        heap: the concrete error value
| data ptr  | vtable ptr| ---->  vtable: drop_in_place, size, align,
+-----------+-----------+                Debug::fmt, Display::fmt, source, type_id, ...
```

Why `Send + Sync`? Without `Send` the error can't leave a thread (`broken/b06`: E0277
"`dyn std::error::Error` cannot be sent between threads safely"); without `Sync` it can't sit
in an `Arc` shared across threads. `'static` is implied for `Box<dyn Trait>` and enables
downcasting. Callers can recover concrete types with `err.downcast_ref::<io::Error>()` or
`err.is::<T>()`. Errors created from strings use a *private* std type, so you can't match on
them. That's fine for messages, but bad for anything a caller must react to (ex06).

### 3.5 Library vs application: `thiserror` vs `anyhow`

The exercises are std-only. In real projects you'll reach for two crates, and you should know
exactly what they generate, because ex03–ex08 and ex16 build those things by hand.

**Libraries** return precise, matchable error types. `thiserror` derives the boilerplate:

```rust,ignore
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read config")]
    Io(#[from] std::io::Error),              // generates From + source()
    #[error("line {line}: invalid port")]
    BadPort { line: usize, #[source] source: std::num::ParseIntError },
    #[error("missing required key '{0}'")]
    MissingKey(&'static str),
}
```

That expands to exactly the `Display`, `Error::source`, and `From` impls from section 3.3,
with no runtime cost. `thiserror` never shows up in your public API.

**Applications** mostly need to *report* errors, not match on them. `anyhow::Error` is a
type-erased error with context:

```rust,ignore
use anyhow::{Context, Result, bail};

fn load(path: &str) -> Result<Config> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("could not read '{path}'"))?;
    if text.is_empty() { bail!("config file '{path}' is empty"); }
    parse(&text).context("failed to parse configuration")
}
```

`{}` prints the top message, `{:#}` prints the chain on one line (`a: b: c`), and `{:?}`
prints a multi-line report with a `Caused by:` section. ex08 builds `.context()` as an
extension trait and ex16 builds the report type. A subtle point that ex16 and `broken/b08`
make you discover: `anyhow::Error` **does not implement `std::error::Error`**. If it did, its
blanket `impl<E: Error + Send + Sync + 'static> From<E> for anyhow::Error` would overlap with
core's reflexive `impl<T> From<T> for T` (**E0119**, conflicting implementations).

Rule of thumb: **library = `thiserror`-style enums (or opaque structs), application =
`anyhow`-style reports, and the binary's `main` is the only place errors get printed.**

### 3.6 Error design best practices

1. **One error type per "operation family"**, not one giant crate-wide enum that every
   function returns. A `parse_port` that can only fail one way shouldn't force callers to
   handle `DatabaseUnavailable`.
2. **Make errors actionable**: include *where* (line, path, key, byte offset) and *what was
   expected*. ex09 reports `line 5: duplicate key 'host' in section [server] (first defined on
   line 2)`; ex15 says `unknown option '--colour' (did you mean '--color'?)`.
3. **Opaque struct + `kind()`** for libraries that must evolve (like `std::io::Error`):
   private fields plus a `#[non_exhaustive] pub enum ErrorKind`. Adding a kind later isn't a
   breaking change because downstream `match`es must have a `_` arm (ex07).
4. **Keep `Result<T, E>` small**: errors are the cold path. Box large payloads so the hot
   `Ok` path doesn't pay for them (section 6, `clippy::result_large_err`).
5. **Errors should be `Send + Sync + 'static`** where possible, so they work with threads,
   async runtimes, `Box<dyn Error + Send + Sync>`, and anyhow.
6. **Don't discard the cause.** `map_err(|_| MyError::Bad)` throws away information
   (`clippy::map_err_ignore`). Keep it as a `source`.
7. **Panic messages and `expect`s are for developers; `Display` is for users.**
8. Document every error with a `# Errors` section (`clippy::missing_errors_doc`).

### 3.7 The module system

```rust,ignore
// src/lib.rs (the crate root)
mod config;            // loads src/config.rs (or src/config/mod.rs)
pub mod cli;           // public module
mod util {             // inline module
    pub(crate) fn clamp_port(p: u32) -> u16 { p.min(65535) as u16 }
}
pub use config::{Config, ConfigError};   // re-export: public path `mycrate::Config`
```

**Visibility levels**, from narrowest to widest:

| Modifier | Visible in |
|---|---|
| (none) | the current module and its descendants |
| `pub(self)` | same as none (rarely written) |
| `pub(super)` | the parent module (and its descendants) |
| `pub(in crate::a::b)` | the named *ancestor* module and its descendants |
| `pub(crate)` | the whole crate |
| `pub` | everywhere the path is reachable |

Rules to remember:

* A `pub` item inside a private module is only reachable from outside through a `pub use`.
  This is the most important API design tool you have: **organize files for maintainers,
  shape the public API with re-exports for users** (ex10, `broken/b09`).
* A re-export can't widen visibility: `pub use wire::parse_header` on a `pub(crate)` fn is
  **E0364** (`broken/b09`).
* Struct fields are private by default even when the struct is `pub`. Private fields plus a
  validating constructor make invalid states unrepresentable. That's "parse, don't validate"
  (**E0451** on construction, **E0616** on field access; `broken/b04`). Enum variants and
  their fields are always as public as the enum.
* Children see their ancestors' private items. That's why `mod tests` (a child) can test
  private functions via `use super::*;`, and why `catalog::ids::mint` in ex10 can call the
  private `ProductId(..)` constructor.
* Errors: **E0603** (private item or module on the path, `broken/b03`), **E0624** (private
  method), **E0432**/**E0433** (unresolved import or path, `broken/b07`).

**Paths** (edition 2018+): `use` paths start at the current module unless they begin with
`crate::`, `self::`, `super::`, or an external crate name. Prefer `crate::` for cross-tree
paths. Keep `super::` for close relatives (`tests` to its parent, `ids` to `catalog`).

**File layout.** For `mod config;` declared in `src/lib.rs`, the compiler looks for
`src/config.rs` **or** `src/config/mod.rs`. Both existing is **E0761**, and neither is
**E0583**. Submodules of `config` go in `src/config/*.rs` in both styles. The modern style
(used by this crate's ex10) avoids a dozen tabs all named `mod.rs`:

```text
src/
├── lib.rs                     // mod ex10_module_tree;
├── ex10_module_tree.rs        // mod catalog; mod pricing; pub mod prelude;
└── ex10_module_tree/
    ├── catalog.rs             // contains an inline `mod ids { ... }`
    ├── pricing.rs             // contains an inline `mod rounding { ... }`
    └── prelude.rs             // pub use super::{Catalog, Discount, ...};
```

Note that `mod` is a **declaration** that adds a file to the tree exactly once. `use` only
creates a local alias, and `use` declarations are themselves private unless written `pub use`.

**The prelude pattern.** A `prelude` module re-exports the handful of items almost every user
needs, so they can write `use mycrate::prelude::*;` (like `std::io::prelude`). Keep it small:
glob imports make it unclear where a name comes from, and adding items to a prelude can cause
name clashes downstream.

### 3.8 Crates, packages, workspaces

```text
Cargo.toml  ── package "m04-solutions"
  src/lib.rs           -> library crate  `m04_solutions` (hyphens become underscores)
  src/main.rs          -> binary crate named after the package (none here)
  src/bin/mgrep_args.rs-> binary crate `mgrep_args`   (cargo run --bin mgrep_args)
  examples/*.rs        -> cargo run --example NAME
  tests/*.rs           -> one integration-test crate per file
  benches/*.rs         -> cargo bench
```

Binaries depend on the library like any external crate, so they only see its `pub` API. The
**thin `main`, fat `lib`** pattern (`src/bin/mgrep_args.rs`) keeps logic testable: `main`
only wires up args, stdio, and exit codes.

**Workspaces** (this repo's root `Cargo.toml`): `members = ["modules/*/exercises", ...]`,
one `Cargo.lock`, one `target/`, shared `[workspace.package]` fields
(`version.workspace = true`), shared `[workspace.dependencies]`, and shared
`[workspace.lints]` (opt in per crate with `[lints] workspace = true`). Edition 2024
defaults to `resolver = "3"`, which is resolver 2 plus MSRV-aware dependency selection.

**Features** are additive, compile-time switches:

```toml
[features]
default = ["std"]
std = []
json = ["dep:serde_json"]        # enabling `json` enables the optional dependency

[dependencies]
serde_json = { version = "1", optional = true }
```

```rust
#[cfg(feature = "json")]
pub fn to_json(cfg: &Config) -> String { /* ... */ }
```

Cargo *unifies* features: if two crates in the graph enable different features of `foo`, `foo`
is built once with the union. So features must be additive. Never write a feature that
*removes* API or changes behaviour incompatibly. Useful flags: `--features a,b`,
`--no-default-features`, `--all-features`.

**SemVer.** `serde = "1.0.200"` means `^1.0.200`: any `>=1.0.200, <2.0.0`. For `0.x`, the
*minor* number is the breaking one: `^0.2.3` means `>=0.2.3, <0.3.0`, and `^0.0.3` means
exactly `0.0.3` (you implement these rules in ex14). Breaking changes include: removing or
renaming a pub item, adding a pub field to a struct whose fields are all pub (struct literals
break), adding a variant to an exhaustive enum (matches break), adding a required trait
method, and tightening generic bounds. `#[non_exhaustive]` is the escape hatch for the middle
two. The tool `cargo-semver-checks` lints for these automatically.

### 3.9 Cargo profiles

| Setting | `dev` (`cargo build`) | `release` (`--release`) |
|---|---|---|
| `opt-level` | 0 | 3 |
| `debug` | true (full) | false |
| `debug-assertions` | true (`debug_assert!` active) | false |
| `overflow-checks` | true (overflow panics) | false (wraps) |
| `incremental` | true | false |
| `codegen-units` | 256 | 16 |
| `lto` | false | false (thin-local) |
| `panic` | "unwind" | "unwind" |

```toml
[profile.release]
debug = 1            # line tables for profilers (this repo does this)
lto = "fat"          # cross-crate inlining; slower builds, often faster binaries
codegen-units = 1    # better optimization, slower builds
panic = "abort"      # smaller binary, no unwinding: catch_unwind can no longer catch anything

[profile.dev.package."*"]
opt-level = 2        # optimize dependencies even in dev builds

[profile.profiling]  # a custom profile: cargo build --profile profiling
inherits = "release"
debug = true
```

Remember the overflow row: `u8::MAX + 1` panics in dev and wraps in release. Never rely on
either. Use `checked_*`, `wrapping_*`, or `saturating_*` explicitly (ex10's money math).
Profiles are set in the workspace root only; profile sections in member crates are ignored.
Cargo also ignores the `panic` setting when it builds test and bench targets (the harness needs
unwinding to report a failing test and keep going), so `#[should_panic]` keeps working under
`panic = "abort"`.

### 3.10 Testing

**Unit tests** live next to the code, in a child module compiled only for `cargo test`:

```rust
pub fn percent(part: u32, whole: u32) -> u32 {
    assert!(whole != 0, "percent: whole must be non-zero");
    (u64::from(part) * 100 / u64::from(whole)) as u32
}

#[cfg(test)]                 // not compiled into normal builds
mod tests {
    use super::*;            // child module: may use private items

    #[test]
    fn quarter() {
        assert_eq!(percent(1, 4), 25, "1 of 4 should be 25%");
    }

    #[test]
    #[should_panic(expected = "whole must be non-zero")]   // substring match
    fn zero_whole_panics() {
        percent(1, 0);
    }

    #[test]
    fn parses() -> Result<(), std::num::ParseIntError> {   // `?` instead of unwrap
        let n: u32 = "25".parse()?;
        assert_eq!(percent(n, 100), 25);
        Ok(())
    }
}
```

What the harness actually does: `rustc --test` generates a `main` that collects every
`#[test]` fn and runs them **in parallel threads** (so tests must not share files, env vars,
or the working directory without care; see `TempFile` in `tests/common/mod.rs`). Output is
captured unless the test fails (`-- --nocapture` to see it). A test fails if it panics or
returns `Err`. Real failure output for both:

```text
---- tests::returns_err stdout ----
Error: ParseIntError { kind: InvalidDigit }

---- tests::wrong_msg stdout ----
thread 'tests::wrong_msg' (1151563) panicked at t.rs:7:22:
index 5 is invalid
note: panic did not contain expected string
      panic message: "index 5 is invalid"
 expected substring: "out of range"
```

Always give `#[should_panic]` an `expected = "..."`. Without it, a test "passes" when the code
panics for the wrong reason. Other harness tools: `#[ignore = "slow"]` (run with
`-- --ignored`), filtering by substring (`cargo test parse_`), `-- --test-threads=1`, and
`assert!(cond, "format {args}")` messages that explain the failure.

**Integration tests** (`tests/*.rs`) are separate crates linking your library, so they see
only the public API, exactly like users. Each file is its own crate. Shared helpers therefore
go in `tests/common/mod.rs` (a subdirectory isn't treated as a test crate) and get pulled in
with `mod common;`. Cargo builds your binaries first and exposes each one's path as
`env!("CARGO_BIN_EXE_<name>")`, so you can run the real executable and assert on its exit
code and stderr (`tests/cli_integration.rs`). `env!("CARGO_MANIFEST_DIR")` locates fixtures
reliably. Binary-only crates can't have integration tests of their internals, which is one
more reason to keep logic in `lib.rs`.

**Doc tests**: every fenced code block in `///` or `//!` docs is compiled and run by
`cargo test` (library crates only) as an external user of your crate. Lines starting with
`# ` are compiled but hidden in rendered docs. A block ending in `Ok::<(), MyError>(())` may
use `?`. Attributes: `should_panic`, `no_run` (compile only), `compile_fail` (must **not**
compile; great for showing privacy guarantees, see ex14), `ignore`, and `text` (not Rust). In
edition 2024, rustdoc merges compatible doc tests into one binary, which makes them much
faster to run.

**Organization.** Unit tests cover private logic and edge cases. Integration tests cover
public workflows and the binary. Doc tests are examples that must stay true. Prefer
*table-driven* tests (a slice of `(input, expected)` rows, as in ex13's `verify`), and test
every error variant, not only the happy path. ex13 teaches the real yardstick: **a test suite
is as good as the bugs it catches**. Tools like `cargo-mutants` automate that check by
injecting bugs and seeing which ones your tests miss.

**Property testing** (`proptest` crate, prose only here) states *invariants* over generated
inputs instead of picking examples. On failure it *shrinks* the input to a minimal
counterexample:

```rust,ignore
use proptest::prelude::*;

proptest! {
    #[test]
    fn version_display_roundtrips(a in any::<u64>(), b in any::<u64>(), c in any::<u64>()) {
        let v = Version::new(a, b, c);
        prop_assert_eq!(v.to_string().parse::<Version>(), Ok(v));
    }
}
```

Classic properties: roundtrip (`parse(display(x)) == x`), idempotence (`f(f(x)) == f(x)`),
invariants (a sorted output is sorted and a permutation of the input), and an oracle (the fast
implementation agrees with a slow obviously-correct one).

**Benchmarks, intro.** The built-in `#[bench]` is unstable, so on stable use `criterion` or
`divan` in `benches/` (`cargo bench`, which uses the `bench` profile, derived from `release`).
Use `std::hint::black_box` to stop the optimizer from deleting the code you're measuring.
Module 13 covers measurement properly. Until then: never trust a benchmark built in debug
mode.

### 3.11 Documentation

```rust
//! Crate- or module-level docs (`//!` documents the *enclosing* item; top of lib.rs).

/// Item docs (`///` documents the *next* item). First line = summary, shown in lists.
///
/// Links: [`Version::parse`], [`crate::ex09_config_parser::Config`], [the error](VersionError).
///
/// # Errors
/// When and which errors are returned.
///
/// # Panics
/// Every way this can panic.
///
/// # Examples
/// ```
/// // a doc test
/// ```
pub struct Version { /* ... */ }
```

* Intra-doc links are resolved like paths in scope. Broken ones are warned about by
  `rustdoc::broken_intra_doc_links` (on by default). Disambiguate with `struct@Foo`,
  `fn@foo`, or `macro@foo` if needed.
* `cargo doc --open`, `--document-private-items` for internal docs, `#![warn(missing_docs)]`
  for libraries, and `#[doc(hidden)]` for items that must be pub but aren't API.
* Conventional sections: `# Examples`, `# Errors`, `# Panics`, `# Safety` (for `unsafe fn`,
  Module 11). The clippy lints `missing_errors_doc` and `missing_panics_doc` check the first two.

---

## 4. Under the hood

**Sizes** (64-bit, measured on 1.100 with `size_of`):

| Type | Bytes | Why |
|---|---|---|
| `ParseIntError` | 1 | a single `IntErrorKind` enum |
| `Result<u8, ParseIntError>` | 2 | tag + max(payloads) |
| `io::Error` | 8 | bit-packed tagged pointer (`library/std/src/io/error/repr_bitpacked.rs`) |
| `Result<(), io::Error>` | 8 | the pointer's niche encodes `Ok(())` |
| `Result<u64, io::Error>` | 16 | needs a tag, since both payloads use all their bits |
| `Box<dyn Error>` | 16 | fat pointer: data + vtable |
| `Result<u32, Box<dyn Error>>` | 16 | non-null niche in the data pointer encodes `Ok` |
| `Result<u64, String>` | 24 | niche in `String`'s capacity field |
| `Result<u64, [u8; 128]>` | 136 | the huge error inflates *every* return value |
| `Result<u64, Box<[u8; 128]>>` | 16 | boxed cold path |

`io::Error` is the gold standard of compact error design. Its repr packs four cases
(OS error code, simple kind, `&'static` message, boxed custom error) into one `usize` using
the low alignment bits of the pointer as a tag. ex07's `StoreError { inner: Box<Inner> }` is
the beginner-friendly version: one word wide, details on the heap.

**Return values.** A `Result` is returned like any enum. Small ones typically come back in
registers (up to about two words on x86-64 and aarch64). Bigger ones are written through a hidden pointer to
caller-allocated stack space. Every function in a `?` chain copies or moves its `Result`, so a
136-byte error type costs memory traffic on *every successful call*. That's why
`clippy::result_large_err` (on by default) fires on large `Err` variants.

**`?` codegen.** After inlining, `?` is a compare-and-branch on the discriminant. LLVM lays
out the `Err` path as cold when it can see it ends in a return, and `From::from` for an enum
wrap compiles to a few moves. There is no hidden exception machinery: errors-as-values have
predictable, local cost.

**Panics.** `panic!` calls the panic hook (prints message, location, optional backtrace),
then starts unwinding via the platform unwinder (`_Unwind_RaiseException`), running `Drop`
for every live value in each frame. Unwinding past `extern "C"` aborts. `panic = "abort"`
skips unwinding and removes landing pads, giving smaller code. Unwinding has zero cost on the
happy path ("zero-cost exceptions"): just tables, no runtime checks.

**Modules at compile time.** Privacy is checked entirely at compile time. Modules, `pub`,
and re-exports produce *no* runtime code. Moving an item between modules never changes
performance. The crate is the unit of compilation and of (non-LTO) inlining: generic and
`#[inline]` functions are inlinable across crates (and, since Rust 1.75, rustc also marks very
small leaf functions cross-crate-inlinable automatically), and LTO extends that to all functions.

**Std pointers**: `library/core/src/error.rs` (trait `Error`, `downcast_ref`, `Request`),
`library/core/src/result.rs` (`impl FromResidual for Result`), `library/std/src/process.rs`
(`Termination`), `library/alloc/src/boxed/` (the `From<E> for Box<dyn Error>` impls),
and `library/test/` (the test harness).

---

## 5. Idiomatic Rust: do / don't

| Don't | Do | Lint |
|---|---|---|
| `s.parse::<i32>().unwrap()` in library code | `s.parse::<i32>()?` or `expect("invariant")` | `clippy::unwrap_used` |
| `match r { Ok(v) => v, Err(e) => return Err(e.into()) }` | `r?` | `clippy::question_mark` |
| `Ok(s.parse::<i32>()?)` when the types already match | `s.parse::<i32>()` | `clippy::needless_question_mark` |
| `.map_err(\|_\| MyErr::Bad)` | keep the cause: `.map_err(MyErr::Bad)` with a source field | `clippy::map_err_ignore` |
| `opt.ok_or(format!("missing {k}"))` | `opt.ok_or_else(\|\| format!(..))` (lazy) | `clippy::or_fun_call` (nursery) |
| `Result<T, String>` in a library API | an error enum/struct implementing `Error` | — |
| Display that repeats the source's message | Display *or* `source()`, not both | — |
| a fn returning `Result` that never fails | return `T` | `clippy::unnecessary_wraps` (pedantic) |
| a 200-byte error enum | box the large variant or the whole inner struct | `clippy::result_large_err` |
| `#[should_panic]` without `expected` | `#[should_panic(expected = "...")]` | `clippy::should_panic_without_expect` (pedantic) |
| `pub` everything | narrowest visibility, then `pub use` to shape the API | `unreachable_pub` (rustc, allow-by-default) |
| `use super::super::x` across the tree | `use crate::a::x` | — |
| `match ... { Some(v) => v, None => return None }` | `let Some(v) = .. else { return None };` or `?` | `clippy::manual_let_else`, `question_mark` |
| no docs on errors and panics | `# Errors` / `# Panics` sections | `missing_errors_doc`, `missing_panics_doc` |

Enable lints for a whole workspace in `Cargo.toml`:

```toml
[workspace.lints.clippy]
unwrap_used = "warn"
pedantic = { level = "warn", priority = -1 }
missing_errors_doc = "allow"
```

Use `#[expect(clippy::lint_name, reason = "...")]` rather than `#[allow]` for local
exceptions. It warns you when the exception is no longer needed.

---

## 6. Performance notes

* **`Result` is zero-cost in the sense that matters**: no exceptions, no hidden allocation,
  just a discriminant check. The costs you *do* control are the size of `E` and allocation
  in `From`/`map_err`.
* **Keep `E` small.** Aim for at most 2–3 words. Box rarely-used, large payloads
  (`Box<Inner>`, `Box<str>` instead of `String` where it's immutable). Measure with
  `size_of::<Result<T, E>>()` in a test, as ex07 does.
* **Allocate only on the error path**: `ok_or_else`, `map_err(|e| ..)`, and
  `with_context(|| format!(..))` run their closures only on failure. `ok_or(format!(..))`
  allocates every time, even on success.
* **`Box<dyn Error>` costs one allocation per error** plus dynamic dispatch on Display. That's
  fine for application errors, but not for a parser's inner loop that fails and retries
  constantly. There you should return a small `Copy` enum and add context once, at the boundary.
* **Panics are for bugs, not control flow.** Unwinding costs microseconds and takes cold code
  paths. `catch_unwind` as a `try/catch` is both slow and unidiomatic.
* **Backtraces** (`std::backtrace::Backtrace::capture()`) are costly to capture. They're only
  captured when `RUST_BACKTRACE`/`RUST_LIB_BACKTRACE` is set, which is why anyhow makes them
  opt-in.
* **Module structure is free** at runtime. Crate boundaries can affect inlining of
  non-generic functions (mitigated by `#[inline]` on small hot functions, and by LTO).
* **Build performance**: splitting a large crate into a workspace of crates enables parallel
  and incremental compilation. Feature flags that strip heavy dependencies shorten build times.

---

## 7. Common compiler errors (all reproduced in `broken/`)

| Code | Message (abridged, real 1.100 output) | Cause → fix | File |
|---|---|---|---|
| E0277 | the `?` operator can only be used in a function that returns `Result` or `Option` | `?` in a fn returning `()` → return `Result<_, E>` | b01 |
| E0277 | `?` couldn't convert the error to `ConfigError` | no `From<Inner> for ConfigError` → add it, or `map_err` | b02 |
| E0603 | function `checksum` is private | missing/too-narrow visibility → narrowest `pub(..)` that works | b03 |
| E0451 | field `celsius` of struct `Temperature` is private | struct literal with private fields → constructor | b04 |
| E0277 | `ParseError` doesn't implement `std::fmt::Display` | `Error` needs `Debug + Display` → impl Display | b05 |
| E0277 | `dyn std::error::Error` cannot be sent between threads safely | `Box<dyn Error>` across threads → add `+ Send + Sync` | b06 |
| E0432 | unresolved import `shapes` | relative `use` path → `crate::shapes::Rect` | b07 |
| E0119 | conflicting implementations of trait `From<Report>` for type `Report` | blanket `From<E: Error>` + `impl Error` for the same type → drop `impl Error` | b08 |
| E0364 | `parse_header` is only public within the crate, and cannot be re-exported outside | re-export wider than the item → make item `pub`, keep module private | b09 |
| E0616 | field `x` of struct `S` is private | reading a private field → add a getter | — |
| E0624 | method `m` is private | → `pub`/`pub(crate)` method | — |
| E0433 | cannot find module or crate `nothere` in this scope | typo / missing dependency / missing `mod` | — |
| E0761 | file for module `foo` found at both "foo.rs" and "foo/mod.rs" | pick one layout | — |
| E0583 | file not found for module `foo` | create `foo.rs` or `foo/mod.rs` | — |
| E0106 | missing lifetime specifier (on `fn f(e: &(dyn Error + 'static)) -> &(dyn Error + 'static)`) | the explicit `'static` counts as a second lifetime, so elision can't decide → name it: `fn f<'a>(e: &'a (dyn Error + 'static)) -> &'a (dyn Error + 'static)` | ex05 |

Fix each `broken/` file yourself first. Fixed versions, each with a comment explaining the change, are in
`solutions/broken_fixed/bNN_*.rs`, and every one of them compiles with the same `rustc` command.

A related borrow gotcha you will hit when walking chains:
`std::iter::successors(Some(err), |e| e.source())` fails with "lifetime may not live long
enough". The closure receives `&&dyn Error`, and auto-deref makes `source()` borrow from the
short-lived outer reference. Write `|&e| e.source()` to copy out the inner reference. One
more: `todo!()` as the whole body of a fn returning `impl Iterator` doesn't compile ("`!` is
not an iterator"). The exercises show the workaround.

---

## 8. Day-by-day plan (7 days, 1.5–3 h/day)

Drills are in `drills.md` (D1–D12). "Review" means re-doing an earlier module's drills from a
blank file, timed.

| Day | Read (30–45m) | Exercises (45–60m) | Drills (15–30m) | Extra |
|---|---|---|---|---|
| 1 | §1–2, §3.1–3.2 (panic policy, `?` desugaring) | ex01, ex02, ex11 (predict *before* running) | D1, D2 | broken b01, b02. Review: Module 02 D3, D7 |
| 2 | §3.3–3.4 (custom errors, `Box<dyn Error>`) | ex03, ex04, ex05 | D3, D4 + D1 | broken b05, b06 |
| 3 | §3.5–3.6 (thiserror/anyhow, design) | ex06, ex07, ex08 | D5 + D2 | broken b08. Review: Module 01 D4, D10 |
| 4 | §3.7 (modules), §3.8 (crates, features, semver) | ex09 (config parser) + its integration tests | D6, D7 + D3, D4 | broken b03, b04, b07, b09. Project milestone 1 |
| 5 | §3.9–3.11 (profiles, testing, docs) | ex10 (module tree), ex12, ex14 (`cargo doc --open`) | D8, D9 + D5 | project milestone 2. Review: Module 03 drills |
| 6 | §4–6 (under the hood, idioms, performance) | ex13 (mutants), ex15 (CLI parser) | D10 + D1, D2 (day-7 repeat) + D6 | project milestone 3 |
| 7 | §7, §9 (errors table, self-check) | ex16 (report), all integration tests green | D11, D12 + D3, D4 | project milestone 4, then redo every `broken/` file from memory |

After this module, keep repeating D1–D12 on days 14 and 30 relative to first contact,
interleaved with Module 05+ work. If a day runs long, cut project time, not drills.

---

## 9. Self-check questions

1. What exactly does `let x = f()?;` expand to when `f` returns `Result<T, io::Error>` and
   the enclosing fn returns `Result<U, MyError>`?
   <details><summary>Answer</summary>Roughly <code>let x = match f() { Ok(v) => v, Err(e) =&gt; return Err(From::from(e)) };</code>. Formally it goes through <code>Try::branch</code> and <code>FromResidual::from_residual</code>, and for <code>Result</code> that calls <code>From::from</code>. It compiles only if <code>MyError: From&lt;io::Error&gt;</code>.</details>

2. When should a function panic instead of returning `Err`?
   <details><summary>Answer</summary>When the failure means there's a bug: a violated invariant or a broken documented precondition (like an index out of bounds). Continuing would be meaningless or unsafe. Expected, input-dependent failures return <code>Result</code>/<code>Option</code>. Document panics in a <code># Panics</code> section, and consider offering a checked twin.</details>

3. Why should a wrapping error's `Display` not include its source's message?
   <details><summary>Answer</summary>Reporters walk <code>source()</code> and print every level. Including the inner message in <code>Display</code> as well prints it twice. Each level should describe only its own context.</details>

4. Why does `Error::source` return `&(dyn Error + 'static)`?
   <details><summary>Answer</summary>So callers can downcast causes with <code>downcast_ref::&lt;T&gt;()</code>. Downcasting relies on <code>TypeId</code>, which only exists for <code>'static</code> types. The <code>'static</code> bounds the error <em>type</em>, not the reference's lifetime.</details>

5. Why is `Box<dyn Error>` 16 bytes, and why is `Result<u32, Box<dyn Error>>` also 16?
   <details><summary>Answer</summary>It's a fat pointer (data pointer plus vtable pointer). The data pointer is never null, so the compiler uses the null value as the niche for <code>Ok</code> and stores the <code>u32</code> in the remaining bytes. No separate tag is needed.</details>

6. Why doesn't `anyhow::Error` implement `std::error::Error`?
   <details><summary>Answer</summary>It has a blanket <code>impl&lt;E: Error + Send + Sync + 'static&gt; From&lt;E&gt; for anyhow::Error</code>. If <code>anyhow::Error</code> itself implemented <code>Error</code>, that impl would also cover <code>From&lt;anyhow::Error&gt; for anyhow::Error</code>, which conflicts with core's <code>impl&lt;T&gt; From&lt;T&gt; for T</code> (E0119).</details>

7. A `pub fn` lives in a private module. Can another crate call it?
   <details><summary>Answer</summary>Only if some public path reaches it, typically a <code>pub use</code> re-export from a public module. Visibility needs every module on the path to be accessible, or a re-export that creates a new accessible path.</details>

8. What's the difference between `pub(super)` and `pub(crate)`, and which does `broken/b03` need?
   <details><summary>Answer</summary><code>pub(super)</code> exposes the item to the parent module (and its descendants). <code>pub(crate)</code> exposes it to the whole crate. In b03, <code>checksum</code> is in <code>network::packet</code> and the caller is the crate root, which is two levels up, so <code>pub(super)</code> (reaching only <code>network</code>) is not enough. <code>pub(crate)</code> is the narrowest that works (<code>pub(in crate)</code> is equivalent).</details>

9. Why must Cargo features be additive?
   <details><summary>Answer</summary>Cargo unifies features across the dependency graph and builds each crate once with the union of the requested features. A feature that removes or changes API would break other dependents that didn't ask for it.</details>

10. Is adding a public field to `pub struct Point { pub x: i32, pub y: i32 }` a breaking change? How do you avoid that in the future?
    <details><summary>Answer</summary>Yes. Downstream struct literals and exhaustive destructuring patterns stop compiling. Mark the struct <code>#[non_exhaustive]</code> (outside crates can then only construct it via your constructors and must use <code>..</code> in patterns), or keep the fields private.</details>

11. What can an integration test in `tests/` access that a unit test can't, and vice versa?
    <details><summary>Answer</summary>Integration tests can run the crate's binaries (<code>CARGO_BIN_EXE_&lt;name&gt;</code>) and test the public API exactly as users see it. Unit tests are children of the module under test, so they can access private items. Integration tests can't.</details>

12. Why is `#[should_panic]` without `expected` a weak test?
    <details><summary>Answer</summary>It passes if the code panics for <em>any</em> reason, including an unrelated bug like an index out of bounds in setup. <code>expected = "..."</code> pins the panic to the intended message.</details>

13. `u8::MAX + x` with `x = 1` at runtime: what happens in `dev` vs `release`?
    <details><summary>Answer</summary>In <code>dev</code>, <code>overflow-checks = true</code>, so it panics with "attempt to add with overflow". In <code>release</code>, it wraps to 0. Use <code>checked_add</code>/<code>wrapping_add</code>/<code>saturating_add</code> to state your intent.</details>

14. Your error enum has a variant containing a `[u8; 256]` buffer. What's the cost and the fix?
    <details><summary>Answer</summary>Every <code>Result&lt;T, ThatError&gt;</code> becomes at least ~257 bytes, which is copied through every <code>?</code> even on success. Box the payload (<code>Box&lt;[u8; 256]&gt;</code> or <code>Box&lt;Inner&gt;</code>). <code>clippy::result_large_err</code> flags this.</details>

15. What does `fn main() -> Result<(), MyError>` print on `Err`, and what is the exit code?
    <details><summary>Answer</summary><code>Error: {err:?}</code> on stderr (Debug formatting), with exit code 1. For a user-facing CLI, return <code>ExitCode</code> and print a Display-based report yourself, as ex16's <code>run</code> and the <code>mgrep_args</code> binary do.</details>

---

## 10. Further reading

* *The Rust Programming Language*, ch. 7 (Packages, Crates, Modules), ch. 9 (Error Handling),
  ch. 11 (Writing Automated Tests), ch. 14 (More about Cargo and Crates.io).
* *The Rust Reference*: "Visibility and Privacy", "Modules", "Paths", "Use declarations",
  "Testing attributes".
* *The Cargo Book*: "Cargo Targets", "Workspaces", "Features", "Profiles", "SemVer
  Compatibility", "Specifying Dependencies".
* *The rustdoc Book*: "Documentation tests", "Linking to items by name".
* std docs: `std::error::Error`, `std::process::Termination`, `std::io::Error`,
  `std::panic`.
* *Rust API Guidelines*: C-GOOD-ERR (error types are meaningful and well-behaved),
  C-FAILURE (document errors and panics), C-STRUCT-PRIVATE.
* *Rust for Rustaceans* (Jon Gjengset), ch. 4 "Error Handling" and ch. 6 "Testing".
* Docs of `thiserror`, `anyhow`, `proptest`, `criterion`, and the `cargo-mutants` and
  `cargo-semver-checks` tools.
* Andrew Gallant (BurntSushi), "Error Handling in Rust" (blog post).
