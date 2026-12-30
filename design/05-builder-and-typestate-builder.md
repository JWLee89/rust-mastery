# 05 — Builder and the typestate builder

Rust has no named arguments, no default arguments and no overloading, so "construct a thing with many knobs" needs a pattern. The builder is that pattern, and Rust's type system lets you go one step further than other languages: a *typestate* builder makes "forgot a required field" a compile error instead of a runtime exception. Read this after project 26 (`unitsafe`, typestate), and revisit it while building the configuration surfaces of projects 29 (`lsmlite` options) and 33 (`sshell` command/pipeline construction).

## The problem

You are writing a storage engine (project 29) and a user wants to open a database. There are two required settings (a path and a memtable size) and a growing list of optional ones (compression, sync mode, block size, ...). Every new option must not break existing callers.

```rust
// The pain: positional arguments. Which bool is which? Every new option is a breaking change.
struct Db { path: String, memtable_bytes: usize, sync: bool, compress: bool }

fn open(path: &str, memtable_bytes: usize, sync: bool, compress: bool) -> Db {
    Db { path: path.to_string(), memtable_bytes, sync, compress }
}

fn main() {
    // Reader: "what does `false, true` mean?" Writer: "did I swap them?"
    let db = open("/tmp/db", 4096, false, true);
    println!("{} {} sync={} compress={}", db.path, db.memtable_bytes, db.sync, db.compress);
}
```

Booleans of the same type are swappable without any compiler complaint. Adding a fifth parameter breaks every call site. People from Java call this the "telescoping constructor" problem and reach for overloads; Rust has none, so you need a different tool.

## The tempting-but-wrong version

Two wrong turns are common. The first is the "Option-heavy struct": make everything `Option`, let the caller fill in what they like, and `unwrap` later.

```rust
// Wrong turn 1: required fields are Option, so "missing" is a runtime event.
#[derive(Default)]
struct Config { path: Option<String>, memtable_bytes: Option<usize>, sync: bool }

fn open(c: Config) -> String {
    // Both of these panic at runtime if the caller forgot. The type says "maybe"
    // for fields that are in fact mandatory, so the compiler cannot help.
    format!("{} {}", c.path.unwrap(), c.memtable_bytes.unwrap())
}

fn main() {
    let ok = open(Config { path: Some("/tmp/db".into()), memtable_bytes: Some(4096), ..Default::default() });
    println!("{ok}");
    // This compiles fine and panics: `open(Config::default())`
    let r = std::panic::catch_unwind(|| open(Config::default()));
    println!("forgot required fields -> panicked: {}", r.is_err());
}
```

The second wrong turn is the `&mut self` builder transliterated from Java, where each setter returns `&mut Self` and `build` takes `&self`. This works when you finish the chain in one expression but breaks the moment you try to store the half-built builder in a `let`:

```rust,compile_fail
// E0716
struct Builder { name: String, retries: u32 }
impl Builder {
    fn new() -> Self { Builder { name: String::new(), retries: 0 } }
    fn name(&mut self, n: &str) -> &mut Self { self.name = n.to_string(); self }
    fn retries(&mut self, r: u32) -> &mut Self { self.retries = r; self }
    fn build(&self) -> String { format!("{}:{}", self.name, self.retries) }
}

fn main() {
    // The temporary `Builder::new()` is dropped at the end of this statement,
    // but `b` still borrows it.
    let b = Builder::new().name("x");
    b.retries(3);
    println!("{}", b.build());
}
```

What is wrong, concretely:

- `Option` for required fields moves a *compile-time* guarantee to a runtime panic, and every consumer must re-check.
- `&mut self` chaining returns a *borrow* of a temporary. `Builder::new().name("x").retries(3).build()` in one expression is fine, but you cannot bind the intermediate value (error E0716), and you cannot hand the builder to another function and keep chaining.
- Neither version enforces the invariants (for example `memtable_bytes > 0`) in one place.

## The idiomatic Rust version

Use a **consuming builder**: each setter takes `self` by value and returns `Self`. Ownership flows through the chain, there are no borrows to dangle, and `build` can consume the builder and move its `String`s into the product without cloning. Put validation in `build` and return `Result`.

```rust
use std::fmt;

#[derive(Debug)]
pub struct Db { path: String, memtable_bytes: usize, sync: bool, compress: bool }

#[derive(Debug, PartialEq)]
pub enum BuildError { MissingPath, ZeroMemtable }

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BuildError::MissingPath => write!(f, "path is required"),
            BuildError::ZeroMemtable => write!(f, "memtable_bytes must be > 0"),
        }
    }
}
impl std::error::Error for BuildError {}

#[derive(Default)]
pub struct DbBuilder { path: Option<String>, memtable_bytes: usize, sync: bool, compress: bool }

impl Db {
    // `Db::builder()` is the discoverable entry point (same convention as std's `Command::new`).
    pub fn builder() -> DbBuilder { DbBuilder { memtable_bytes: 4 << 20, ..Default::default() } }
}

impl DbBuilder {
    // `impl Into<String>` lets callers pass &str or String without ceremony.
    pub fn path(mut self, p: impl Into<String>) -> Self { self.path = Some(p.into()); self }
    pub fn memtable_bytes(mut self, n: usize) -> Self { self.memtable_bytes = n; self }
    pub fn sync(mut self, yes: bool) -> Self { self.sync = yes; self }
    pub fn compress(mut self, yes: bool) -> Self { self.compress = yes; self }

    // `build` consumes the builder: the String moves into Db, no clone, and the
    // builder cannot be reused by accident.
    pub fn build(self) -> Result<Db, BuildError> {
        let path = self.path.ok_or(BuildError::MissingPath)?;
        if self.memtable_bytes == 0 { return Err(BuildError::ZeroMemtable); }
        Ok(Db { path, memtable_bytes: self.memtable_bytes, sync: self.sync, compress: self.compress })
    }
}

fn main() {
    let db = Db::builder().path("/tmp/db").sync(true).compress(true).build().unwrap();
    println!("{db:?}");

    // Partial builders are plain values: store them, pass them, branch on them.
    let base = Db::builder().path("/data").memtable_bytes(1 << 20);
    let db = if std::env::args().count() > 5 { base.sync(true) } else { base }.build().unwrap();
    println!("sync={}", db.sync);

    println!("{:?}", Db::builder().build().unwrap_err());
    println!("{}", Db::builder().path("x").memtable_bytes(0).build().unwrap_err());
}
```

Notice the names: every setter is named after the field (`path`, not `set_path` or `with_path`). That is the convention in the Rust API Guidelines and in std's own builders.

### Going further: the typestate builder

The consuming builder still reports a missing `path` at runtime (`Err(MissingPath)`). If a field is truly mandatory you can make the *type* record which fields have been supplied, and only define `build` for the "all supplied" type. Missing field means no method `build`, which is a compile error. This is the same typestate idea as project 26, applied to construction.

```rust
use std::marker::PhantomData;

// Zero-sized marker types: "has this field been set yet?"
pub struct Missing;
pub struct Set;

pub struct Server { addr: String, workers: usize, tls: bool }

// One type parameter per *required* field. Optional fields need no marker.
pub struct ServerBuilder<Addr, Workers> {
    addr: Option<String>,
    workers: Option<usize>,
    tls: bool,
    _state: PhantomData<(Addr, Workers)>,
}

impl Server {
    pub fn builder() -> ServerBuilder<Missing, Missing> {
        ServerBuilder { addr: None, workers: None, tls: false, _state: PhantomData }
    }
}

// Setters for required fields change the type parameter: Missing -> Set.
// They are generic over the *other* parameter so call order does not matter.
impl<W> ServerBuilder<Missing, W> {
    pub fn addr(self, a: impl Into<String>) -> ServerBuilder<Set, W> {
        ServerBuilder { addr: Some(a.into()), workers: self.workers, tls: self.tls, _state: PhantomData }
    }
}
impl<A> ServerBuilder<A, Missing> {
    pub fn workers(self, n: usize) -> ServerBuilder<A, Set> {
        ServerBuilder { addr: self.addr, workers: Some(n), tls: self.tls, _state: PhantomData }
    }
}
// Optional setters are available in every state.
impl<A, W> ServerBuilder<A, W> {
    pub fn tls(mut self, yes: bool) -> Self { self.tls = yes; self }
}

// `build` exists ONLY when both required fields are Set.
impl ServerBuilder<Set, Set> {
    pub fn build(self) -> Server {
        // The unwraps cannot fail: the type proves the options are Some.
        Server { addr: self.addr.unwrap(), workers: self.workers.unwrap(), tls: self.tls }
    }
}

fn main() {
    // Any order works.
    let a = Server::builder().workers(4).addr("0.0.0.0:80").tls(true).build();
    let b = Server::builder().addr("127.0.0.1:8080").workers(1).build();
    println!("{} {} {}", a.addr, a.workers, a.tls);
    println!("{} {} {}", b.addr, b.workers, b.tls);
    println!("marker sizes: {} {}", size_of::<Missing>(), size_of::<Set>());
    println!("builder sizes equal across states: {}",
        size_of::<ServerBuilder<Missing, Missing>>() == size_of::<ServerBuilder<Set, Set>>());
}
```

Forgetting a required field is now rejected by the compiler, with an error that names the missing method:

```rust,compile_fail
// E0599
use std::marker::PhantomData;
pub struct Missing;
pub struct Set;
pub struct ServerBuilder<A, W> { addr: Option<String>, workers: Option<usize>, _s: PhantomData<(A, W)> }
impl ServerBuilder<Missing, Missing> {
    pub fn new() -> Self { ServerBuilder { addr: None, workers: None, _s: PhantomData } }
}
impl<W> ServerBuilder<Missing, W> {
    pub fn addr(self, a: &str) -> ServerBuilder<Set, W> {
        ServerBuilder { addr: Some(a.into()), workers: self.workers, _s: PhantomData }
    }
}
impl ServerBuilder<Set, Set> {
    pub fn build(self) -> String { format!("{:?} {:?}", self.addr, self.workers) }
}

fn main() {
    // `workers` was never set, so the type is ServerBuilder<Set, Missing>,
    // which has no `build` method.
    let s = ServerBuilder::new().addr("x").build();
    println!("{s}");
}
```

## Why this works in Rust

- **Move semantics make consuming builders free.** `fn path(mut self, ..) -> Self` moves the builder in and out of each call. In optimized builds this is usually just register/stack traffic with no allocation, and `build` moves owned fields out with no clones. A consuming builder cannot be used after `build`: the compiler reports use-after-move (E0382), which prevents "built twice" bugs.
- **Generics are compile-time facts.** `ServerBuilder<Set, Missing>` and `ServerBuilder<Set, Set>` are different types; `impl ServerBuilder<Set, Set>` simply does not provide `build` for the others. There is no runtime flag to check.
- **Zero-sized markers.** `Missing`, `Set` and `PhantomData<(A, W)>` occupy zero bytes (the program above prints `0 0` and `true`), so the typestate costs nothing at runtime: all `ServerBuilder` instantiations have the same layout.
- **Orthogonal impl blocks.** Because each required-field setter is generic over the *other* parameter, any call order compiles. If you instead wrote `ServerBuilder<Missing, Missing> -> ServerBuilder<Set, Missing> -> ServerBuilder<Set, Set>` you would force one order (a legitimate choice for protocols; see project 26's session example).

## Variants and trade-offs

| Approach | Required fields checked | Reusable builder | Cost / friction |
|---|---|---|---|
| Struct literal + `..Default::default()` | by the compiler, if no field has a default | n/a | Fine for small, all-public config structs. Breaks on adding a field unless `#[non_exhaustive]` |
| Consuming builder (`self -> Self`) | at runtime in `build()` | no (moved) | Simplest; works across statements, `if`, loops. Best default |
| `&mut self` builder (`-> &mut Self`) | at runtime | yes (build from `&self`/clones) | Needed when you build many similar values from one template, or call setters in a loop. One-expression chains only |
| Typestate builder | **at compile time** | no | One generic param per required field; type names show up in errors and in public signatures; not object-safe or storable in a `Vec` of mixed states |
| Separate `new(required...)` + optional setters | at compile time via the constructor | depends | Often the simplest of all when there are only 1-2 required fields |

When NOT to use a builder:

- **Few fields.** A struct literal with `..Default::default()` or a 2-argument `new` is clearer than 40 lines of builder.
- **A newtype per parameter is enough.** If the pain was "which `bool` is which", replace `bool`s with two-variant enums (`Sync::Yes`) before reaching for a builder.
- **Typestate for every field.** Three or more required fields give 8 states of generics and unreadable error messages. Make only the ones that really are mandatory typestate, validate the rest in `build() -> Result`.
- **Runtime-decided requirements.** If "field B is required only when field A is true" depends on values, typestate cannot express it; use `build() -> Result`.

## Seen in the standard library

- `std::process::Command` is a `&mut self` builder: `Command::new("echo").arg("hi").env("K", "V")` returns `&mut Command`, and you finish with `.output()` or `.spawn()`.
- `std::thread::Builder` is a consuming builder: `thread::Builder::new().name("worker".into()).stack_size(64 * 1024).spawn(..)` returns `io::Result<JoinHandle<_>>`, i.e. failure is reported by the terminal method.
- `std::fs::OpenOptions` is a `&mut self` builder: `OpenOptions::new().read(true).write(true).create(true).open(path)`.

```rust
use std::process::Command;
use std::thread;
use std::fs::OpenOptions;

fn main() {
    // &mut-style: `Command` is reused across statements, so the &mut flavour is natural here.
    let mut cmd = Command::new("echo");
    cmd.arg("hello");
    cmd.arg("builder");
    let out = cmd.output().unwrap();
    println!("{}", String::from_utf8_lossy(&out.stdout).trim());

    // Consuming-style, failure surfaced at the end.
    let h = thread::Builder::new().name("worker".into()).spawn(|| {
        thread::current().name().map(str::to_owned)
    }).unwrap();
    println!("thread name = {:?}", h.join().unwrap());

    // Errors come from the terminal method, not the setters.
    let e = OpenOptions::new().read(true).open("/definitely/not/here");
    println!("open failed: {}", e.is_err());
}
```

## Apply it

1. **Project 29 (`lsmlite`, [../projects/29-lsmlite.md](../projects/29-lsmlite.md)).** Give `Db::open` an `Options` builder. Make the directory path a typestate-required field and keep `memtable_bytes`, `sync_wal` and `bloom_bits_per_key` optional with defaults. Self-check: can you write a test that proves, with a `compile_fail` doc test, that `Options::builder().build()` is rejected?
2. **Project 26 (`unitsafe`, [../projects/26-unitsafe.md](../projects/26-unitsafe.md)).** Compare the session typestate there with this builder. Self-check: what is the difference between a typestate that models a *protocol* (state changes over time) and one that models *construction* (fields accumulate)? Which one needs the order of calls to be fixed?
3. **Project 33 (`sshell`, [../projects/33-sshell.md](../projects/33-sshell.md)).** Design a `PipelineBuilder` (`stage("ls").arg("-l")`, `.stdin_from(file)`, `.stdout_to(file)`). Decide whether to use the `&mut` or consuming style, then justify it. Self-check: would you ever need to build the same stage twice, and does that change the answer?
4. **Any project with a constructor of 4 or more positional arguments.** Count them. Replace each ambiguous `bool` with an enum first, and only then decide whether a builder is still warranted. Self-check: did the enums alone remove the need for the builder?

## Checklist

- Is every required field required by *type* (constructor argument or typestate), not by a runtime `unwrap`?
- Do setters take `self` by value (or `&mut self` for a deliberate, documented reason), and are they named after the field?
- Does `build` return `Result` for invariants that depend on values (like "must be non-zero")?
- Did you use `impl Into<String>` (or `AsRef<Path>`) so callers do not write `.to_string()` everywhere?
- Do the optional fields have sensible defaults visible in one place (`Default` or the `builder()` function)?
- Are there fewer than about three typestate parameters, and do the error messages stay readable?
- Would a plain struct literal, a newtype or a two-variant enum remove the need for this builder?
- Is the builder `#[must_use]` (or do its methods return values the compiler already warns about), so that a dropped half-built builder is noticed?
