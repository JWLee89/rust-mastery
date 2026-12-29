# Module 14 — Idiomatic Rust, API Design & Production Practices

> Prerequisites: modules 02–08 (ownership, traits, lifetimes, smart pointers) and 13 (performance).
> This module stops asking "does it compile?" and starts asking "would a senior Rust engineer
> merge it?"

---

## 1. Why this matters

By now you can make almost anything compile. The next skill is writing code that *other people*
(including you in six months) can use correctly without reading its body. In Rust, a well-designed
API pushes bugs from runtime into compile time. A `Port` that can't be zero, a builder that won't
let you forget `build()`, an error enum that tells you which line failed, a guard that always
releases the lock: none of these cost anything at runtime, and each removes a whole category of
mistakes. Idioms matter for the same reason: when your code looks like `std`, readers predict
correctly what `as_bytes`, `into_inner`, `iter_mut` and `try_from` do, and they make fewer
mistakes. When you build systems by hand from requirements (module 15), the code that survives is
the code whose types encode the requirements. This module is the toolbox for that: the Rust API
Guidelines, the patterns that make up idiomatic Rust, the anti-patterns that give away code written
by someone fighting the language, and the production practices (lints, formatting, docs, tests,
logging, project layout) that let a team ship it.

---

## 2. Mental model: intuition first

### 2.1 An API is a contract enforced by the type checker

Think of your public API as a **vending machine**. Users push buttons (call functions) and only
the buttons on the front panel exist for them. Good machines make wrong purchases impossible: there
is no "insert -3 coins" button. Bad machines have a single text field where you type `"cola,large,
no-ice"` and hope.

```text
          caller's world                    |         your crate
                                            |
  "8080" ──parse──▶ Port ─────────────────▶ | fn listen(port: Port)   ← can't be 0, ever
  "x@y.io" ─parse─▶ Email ────────────────▶ | fn invite(to: &Email)   ← already valid
  bool, bool ─────✗ (doesn't compile) ────▶ | fn render(style: Style) ← self-describing
                                            |
     validation happens ONCE, at the edge   |   the interior trusts its types
```

This is **"parse, don't validate"**: instead of checking a `String` everywhere it is used (and
forgetting once), you convert it into a type whose existence *proves* the check passed.

### 2.2 Who owns the data? Decide in the signature

Every parameter and return type answers three questions: *who owns it, who may mutate it, how long
does it live?* Idiomatic signatures give the **caller** the most freedom (C-CALLER-CONTROL):

```text
            I only read it        I need to keep it          I transform and return it
  input:    &str / &[T] /         impl Into<String> /        T (by value), return T
            impl AsRef<str>       String (owned)
  output:   &str borrowed from    String / Vec<T>            Cow<'_, str> (maybe-borrowed)
            self or an input      (caller owns)              impl Iterator (lazy, no alloc)
```

### 2.3 Naming encodes cost

The `as_` / `to_` / `into_` prefixes are a cost model you can read:

```text
  as_bytes(&self) -> &[u8]       ┌──────────────┐   free: reinterpret what you have
                                 │ String       │
                                 │ ptr ─────────┼──▶ [h e l l o]   ◀── as_bytes() points here
                                 │ cap  len     │
                                 └──────────────┘
  to_uppercase(&self) -> String  allocates a NEW buffer and copies   ──▶ [H E L L O]
  into_bytes(self) -> Vec<u8>    reuses the SAME buffer; `self` is gone (ownership transfer)
```

### 2.4 Exterior mutability is the default; interior mutability is an exception

```text
  exterior (&mut T):        one writer XOR many readers, proven at COMPILE time, zero cost
  interior (Cell/RefCell):  mutation through &T, checked at RUNTIME (RefCell: a borrow counter),
                            panics on violation; use when sharing is the *point* (caches,
                            counters, observers, graphs), not to silence the borrow checker
```

If you reach for `Rc<RefCell<T>>` to make an error go away, step back: usually one owner plus
IDs/indices or passing `&mut` down is the design the compiler was asking for.

---

## 3. Core concepts

### 3.1 The naming conventions (API Guidelines C-CASE, C-CONV, C-GETTER, C-ITER, C-CTOR)

| Pattern | Meaning | std examples |
|---|---|---|
| `as_x(&self) -> &X` | free borrowed view | `String::as_str`, `Vec::as_slice`, `Path::as_os_str` |
| `to_x(&self) -> X` | expensive conversion, new owned value | `str::to_lowercase`, `Path::to_path_buf` |
| `to_x(self) -> X` (Copy types) | conversion on a cheap Copy value | `f64::to_bits`, `char::to_ascii_uppercase` |
| `into_x(self) -> X` | consume self, often reusing its buffer | `String::into_bytes`, `Vec::into_boxed_slice` |
| `x(&self)` getter | no `get_` prefix | `Vec::len`, `Duration::as_secs` (conversion), `Formatter::width` |
| `set_x(&mut self, v)` | setter | `TcpStream::set_nodelay` |
| `iter` / `iter_mut` / `into_iter` | borrowing / mutable / consuming iteration | every collection |
| `new`, `with_capacity`, `from_*` | constructors | `Vec::with_capacity`, `String::from_utf8` |
| `try_*` | fallible variant returning `Result`/`Option` | `try_reserve`, `TryFrom::try_from` |
| `*_mut` | `&mut` variant of an accessor | `get_mut`, `as_mut_slice`, `last_mut` |
| `is_*`, `has_*` | boolean query | `is_empty`, `is_some` |

`get` *is* used when there is a key or index (`HashMap::get`, `slice::get`) or for the one value a
wrapper holds (`Cell::get`, `NonZeroU16::get`). Case conventions: `UpperCamelCase` for types and
traits, `snake_case` for functions and variables, `SCREAMING_SNAKE_CASE` for consts and statics;
acronyms are one word (`Uuid`, `HttpClient`, not `UUID`, `HTTPClient`).

The collection trio from ex01:

```rust
pub struct Palette { colors: Vec<Rgb> }
# #[derive(Clone, Copy)] pub struct Rgb([u8; 3]);

impl Palette {
    pub fn iter(&self) -> std::slice::Iter<'_, Rgb> { self.colors.iter() }
}
impl<'a> IntoIterator for &'a Palette {
    type Item = &'a Rgb;
    type IntoIter = std::slice::Iter<'a, Rgb>;
    fn into_iter(self) -> Self::IntoIter { self.colors.iter() }
}
```

**What the compiler does:** `for c in &palette { .. }` desugars to
`let mut it = IntoIterator::into_iter(&palette); while let Some(c) = it.next() { .. }`. Without
the `&Palette` impl, users must write `palette.iter()`; with it, your type feels built in. Also
implement `FromIterator` (so `.collect::<Palette>()` works) and `Extend` (C-COLLECT).

Clippy helps: `wrong_self_convention` flags `fn into_x(&self)` or `fn as_x(self)`;
`len_without_is_empty` and `new_without_default` catch missing companions. But note that many
naming lints are **suppressed for public items** by default, because renaming a public method is a
breaking change. Set `avoid-breaking-exported-api = false` in `clippy.toml` while an API is still
pre-1.0 (verified: with the default, `pub fn into_bytes(&self)` produces no warning).

### 3.2 Accept general inputs (C-GENERIC, clippy `ptr_arg`)

```rust
use std::path::Path;

// Don't                                   // Do
// fn count(s: &String) -> usize           fn count(s: &str) -> usize { s.len() }
// fn total(v: &Vec<i64>) -> i64           fn total(v: &[i64]) -> i64 { v.iter().sum() }
// fn open(p: &String)                     fn open(p: impl AsRef<Path>) { let _p: &Path = p.as_ref(); }

pub struct Greeter { name: String }
impl Greeter {
    // Caller with a String moves it in: zero copies. Caller with &str: exactly one allocation.
    pub fn new(name: impl Into<String>) -> Self { Greeter { name: name.into() } }
}
```

Rules of thumb:

* **Only reading?** Take `&str`, `&[T]`, or `impl AsRef<str>` / `impl AsRef<Path>`. Deref coercion
  already turns `&String` into `&str` at the call site, so `&str` accepts strictly more callers.
* **Need to store it?** Take `impl Into<String>` (or plain `String`). Taking `&str` and calling
  `.to_owned()` inside forces a copy even when the caller had a `String` to give away.
* **Any sequence?** Take `impl IntoIterator<Item = T>`. Arrays, `Vec`s, ranges, and iterator chains
  all work, with no intermediate `Vec`.
* **Never** `&Vec<T>`, `&String`, `&Box<T>`: one extra indirection and fewer accepted types.

**What the compiler does: monomorphization.** Every distinct `T` behind an `impl AsRef<str>`
creates a new copy of the function. For big functions, use the **inner-function trick**, which std
uses itself (`std::fs::read` is written this way):

```rust
pub fn word_count(text: impl AsRef<str>) -> usize {
    fn inner(text: &str) -> usize { text.split_whitespace().count() } // compiled once
    inner(text.as_ref())                                               // tiny generic shim
}
```

Don't over-generalize either (see §5 anti-patterns): `fn f<S: AsRef<str>>(s: S)` on a private
helper that is only called with `&str` is noise.

### 3.3 Return the right ownership; stop the clone spam

* Return a **borrow** when the data lives in `self` or in an input: `fn name(&self) -> &str`,
  `fn longest_word(text: &str) -> Option<&str>`. Lifetime elision ties the output to the input
  (module 07).
* Return **owned** when you create the data.
* Return **`Cow<'_, str>`** when you *usually* don't need to modify the input:

```rust
use std::borrow::Cow;

pub fn normalize_whitespace(s: &str) -> Cow<'_, str> {
    if !s.contains("  ") && !s.starts_with(' ') && !s.ends_with(' ') && !s.contains(['\t', '\n']) {
        return Cow::Borrowed(s); // no allocation on the hot path
    }
    Cow::Owned(s.split_whitespace().collect::<Vec<_>>().join(" "))
}
```

`Cow<str>` is 24 bytes (measured), the same as `String`: the enum tag hides in a niche of
`String`'s capacity field. It derefs to `&str`, so callers mostly don't notice.

* **Move out of what you own:** `users.into_iter().map(|u| u.name).collect()` moves each `String`
  instead of cloning it.
* **Move out from behind `&mut`:** `std::mem::replace(&mut user.name, new)` and
  `std::mem::take(&mut v)` (leaves `Default::default()`, which for `String`/`Vec` doesn't allocate),
  or `Option::take`.

Clippy: `redundant_clone` (nursery group), `unnecessary_to_owned` (perf), `implicit_clone` and
`assigning_clones` (pedantic: suggests `clone_into` so the existing buffer is reused).

### 3.4 Newtypes: parse, don't validate (C-NEWTYPE, C-VALIDATE, C-CUSTOM-TYPE)

```rust
use std::num::NonZeroU16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Port(NonZeroU16);              // private field: the only way in is `new`

impl Port {
    pub fn new(n: u16) -> Option<Port> { NonZeroU16::new(n).map(Port) }
    pub const fn get(self) -> u16 { self.0.get() }
}
```

Layout: `size_of::<Port>() == 2` and, thanks to the `NonZero` **niche**, `size_of::<Option<Port>>()
== 2` too (an `Option<u16>` is 4). The validation is free at runtime after construction, and
downstream functions have no error path:

```text
  Option<u16>:  [tag:2][value:2]   = 4 bytes
  Option<Port>: [value:2]          = 2 bytes, 0x0000 means None (Port can never be 0)
```

A complete newtype usually provides: a smart constructor (`new`/`parse` returning `Result`),
`TryFrom<raw>`, `FromStr` if it has a text form, `Display`, `AsRef<str>` (for string-like ones),
an `into_inner`, and derived `Debug, Clone, PartialEq, Eq, Hash`. ex06 also stores the index of
the `@` inside `Email`, so `local_part()` and `domain()` are plain slices: you parse once and keep
the results of parsing, not just a yes/no answer.

Newtypes are also how you get around the **orphan rule** (`impl Display for Vec<String>` is E0117;
`impl Display for Tags` where `struct Tags(Vec<String>)` is fine), and how you keep units straight
(`struct Meters(f64)` vs `struct Feet(f64)`).

The same idea kills **stringly-typed** code: `status: &str` compared against `"active"` becomes
`enum Status { Active, Suspended, Deleted }` with a `FromStr` at the boundary. Size: 1 byte, and
adding a variant makes the compiler list every `match` that needs updating.

### 3.5 Make illegal states unrepresentable: no boolean parameters

```rust
// Don't: what does `true, false` mean at the call site?
// fn format_name(first: &str, last: &str, reverse: bool, upper: bool) -> String

#[derive(Clone, Copy, Default)] pub enum Order { #[default] FirstLast, LastFirst }
#[derive(Clone, Copy, Default)] pub enum Case { #[default] Preserve, Upper }

// Data lives in the variant that needs it: there is no "retry count" when retries are off.
pub enum RetryPolicy { Never, Times(u32) }
```

`(bool, u32)` has 2 × 2³² states, and half are nonsense ("don't retry, up to 5 times").
`RetryPolicy` has exactly the meaningful ones. Clippy pedantic: `fn_params_excessive_bools`
(3+ bool params) and `struct_excessive_bools` (4+ bool fields, often a state machine in disguise).
A bool is fine as a *named setter* (`builder.follow_redirects(false)`), because the method name
says what it means.

### 3.6 `Default`, struct update syntax, and builders (C-BUILDER)

For configs with good defaults and all-public fields, `Default` + struct update syntax is the
lightest option:

```rust
#[derive(Debug, Clone)]
pub struct ServerConfig { pub port: u16, pub workers: usize, pub verbose: bool }

impl Default for ServerConfig {
    fn default() -> Self { ServerConfig { port: 8080, workers: 4, verbose: false } }
}

let cfg = ServerConfig { workers: 1, ..Default::default() };
```

**Desugaring:** `..base` moves (or copies) every *remaining* field out of `base`. If some of those
fields are non-`Copy`, `base` becomes partially moved, which is why you normally write
`..Default::default()` and use a temporary.

Use a **builder** when construction needs validation, there are many optional parameters, or
fields must stay private. There are two kinds:

```text
  owned / consuming builder                 &mut / non-consuming builder
  fn timeout(self, d) -> Self               fn param(&mut self, k, v) -> &mut Self
  fn build(self) -> Result<T, E>            fn build(&self) -> T
  + one-expression chains                   + conditionals/loops without re-binding
  + build can move fields out (no clones)   + can build() many times
  − conditional config needs re-binding     − build must clone (it only has &self)
    (b = b.verbose(true);)                  − can't chain off a temporary into a `let`
  examples: reqwest::ClientBuilder          examples: std::process::Command,
            (most crates)                             std::thread::Builder is owned
```

Put the required arguments in the constructor (`ClientConfig::builder(base_url)`), the optional
ones in setters, and *all* validation in `build`, so setters stay infallible and chainable. Mark
the builder type `#[must_use]`: `builder.timeout(x);` on its own drops the result.
`broken/b04_moved_builder.rs` shows the E0382 you get when you treat an owned builder like a
`&mut` one.

A struct with all-public fields can't gain a field later without breaking users who construct it
with a literal. Configs that will grow should be `#[non_exhaustive]` (users then *must* go through
`Default` or a builder; see §3.9).

### 3.7 RAII guards

"Do X when this scope ends, however it ends" is what `Drop` is for: `MutexGuard` unlocks,
`File` closes, `Vec::drain`'s `Drain` shifts the tail back, a `TimerGuard` records elapsed time.

```rust
pub struct ScopeGuard<F: FnOnce()> { f: Option<F> }
pub fn defer<F: FnOnce()>(f: F) -> ScopeGuard<F> { ScopeGuard { f: Some(f) } }

impl<F: FnOnce()> Drop for ScopeGuard<F> {
    fn drop(&mut self) {
        if let Some(f) = self.f.take() { f() }  // drop gets &mut self; FnOnce needs ownership
    }
}
```

Facts to know cold:

* Locals drop in **reverse declaration order**. Struct fields drop in **declaration order**.
* `let _guard = lock();` keeps the guard until end of scope. **`let _ = lock();` drops it
  immediately**, because `_` is a pattern, not a binding. (rustc's `let_underscore_lock` lint is
  deny-by-default for lock guards; `let_underscore_drop` is allow-by-default.)
* Drop runs on normal exit, early `return`, `?`, and **panic unwinding** (unless `panic = "abort"`).
* `std::mem::forget` and `Rc` cycles skip `Drop`. Leaking is safe in Rust, so a guard must never
  be required *for memory safety* (the old `thread::scoped` API was unsound for exactly this
  reason; the fix was `std::thread::scope` with a closure).
* A guard that borrows its parent mutably blocks the parent while it lives (E0502 in
  `broken/b06_guard_borrow.rs`). That exclusivity is a feature.
* Don't panic in `drop`: a panic during unwinding aborts the process.

### 3.8 Interior vs exterior mutability: choosing

| Situation | Choose |
|---|---|
| One owner mutates | `&mut self`. Default. Zero cost, compile-time checked. |
| Two `&mut` into one collection | split borrows: `split_at_mut`, `HashMap::get_disjoint_mut` (1.86+), or indices |
| Graph / many-to-many relations | arena + IDs (`Vec<Node>`, `NodeId(u32)`), not `Rc<RefCell<Node>>` |
| Logically read-only method with an internal cache or counter | `Cell<T>` (Copy values) / `RefCell<T>` |
| Shared handle appended to by many scopes (logger, recorder) | `RefCell` (single thread), `Mutex` (threads) |
| Lazily initialized once | `OnceCell` / `OnceLock` / `LazyLock` |
| Cross-thread counters/flags | atomics (module 09) |

ex15 rewrites a Java-style bank (`Vec<Rc<RefCell<Account>>>`, where `transfer(a, a)` panicked
with "already mutably borrowed") into `HashMap<AccountId, Account>` owned by `Bank`, with
`transfer(&mut self, from, to, amt)`. The aliasing case becomes a typed `SameAccount` error
instead of a runtime panic. Memory comparison per account: `Rc<RefCell<Account>>` adds a heap
block with strong + weak counts (16 bytes) and a borrow flag (8 bytes), plus pointer-chasing; the
map stores the `Account` inline.

When you do use `RefCell`, **never hold a borrow across a call that might borrow again**: copy
the value out in one statement (`self.memo.borrow().get(&n).copied()`), release, then recurse.

### 3.9 `#[must_use]`, `#[non_exhaustive]`, and semver

`#[must_use]` turns "ignored the return value" into a warning:

* On a **function** whose only effect is its return value: `#[must_use = "bump_minor returns a new
  Version; it does not modify self"]`. The message is printed in the warning, so explain *why*.
* On a **type** that is pointless to drop silently: builders, guards, futures (std's `Future`
  trait is `#[must_use]`), transactions. `Result` is already `#[must_use]`, which is why
  `write_changelog(v);` warns. `Option` is not.
* clippy `double_must_use` (style, on by default): a bare `#[must_use]` on a function returning
  an already-`#[must_use]` type is redundant (verified; adding a message silences it).
  `must_use_candidate` and `return_self_not_must_use` are pedantic and noisy: on this module's
  solutions, pedantic reported 70 `must_use_candidate` hits. Apply judgment rather than
  blanket-adding the attribute.

`#[non_exhaustive]` reserves the right to grow. It only has an effect **in other crates**:

```text
error[E0004]: non-exhaustive patterns: `_` not covered
  = note: `mylib::Error` is marked as non-exhaustive, so a wildcard `_` is necessary to match exhaustively

error[E0639]: cannot create non-exhaustive struct using struct expression
```

(Real output from a two-crate test.) Use it on public error enums and on config structs. Don't
use it on enums whose exhaustiveness is the point (`Ordering`, a state machine users must handle
fully).

**Semver hazards** (see the Cargo book's *SemVer Compatibility* chapter). Major (breaking) changes
include:

| Change | Why it breaks |
|---|---|
| Add a pub field to a struct whose fields are all pub | struct literals now miss a field (E0063) |
| Add a variant to an exhaustive pub enum | users' `match` is no longer exhaustive (E0004) |
| Add a trait method without a default | all implementors break |
| Tighten generic bounds (`T: Clone` → `T: Clone + Send`) | callers' types may not satisfy them |
| Change a return type from `impl Iterator` that was `Send` to one that isn't | auto traits leak through `impl Trait` |
| Remove/rename any pub item, or make it less visible | obviously |
| Add `#[non_exhaustive]` to an existing item | struct literals / exhaustive matches stop compiling |

Usually minor (non-breaking): adding items, adding a defaulted trait method (there is a small
ambiguity risk), loosening bounds, adding a variant to a `#[non_exhaustive]` enum. Pre-1.0,
Cargo treats `0.x` → `0.(x+1)` as breaking. Tools: `cargo-semver-checks` lints your public API
against the last published version. **Seal** traits you don't want users to implement (C-SEALED):

```rust
mod private { pub trait Sealed {} }
pub trait Backend: private::Sealed { fn name(&self) -> &str; }
// Only types in this crate can impl Sealed, so only they can impl Backend,
// and you may add methods to Backend later without breaking anyone.
```

### 3.10 Iterators in APIs (C-ITER, C-ITER-TY)

Return iterators instead of `Vec`s or `&Vec`s: the caller decides whether to collect, count, take
the first, or chain further, and nothing allocates unless they ask.

```rust
pub struct Item { pub name: String, pub qty: u32 }
pub struct Inventory { items: Vec<Item> }

impl Inventory {
    // Edition 2024: return-position impl Trait captures all in-scope lifetimes automatically,
    // so no `+ '_` is needed (edition 2021 required it).
    pub fn in_stock(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|i| i.qty > 0)
    }
    pub fn named(&self, prefix: String) -> impl Iterator<Item = &str> {
        // `move`: the closure must own `prefix`; the parameter dies when we return.
        self.items.iter().map(|i| i.name.as_str()).filter(move |n| n.starts_with(&prefix))
    }
}
```

* Prefer a **concrete, nameable type** when you have one (`std::slice::Iter<'_, T>`): callers get
  `DoubleEndedIterator`, `ExactSizeIterator`, `Clone`, and can store it in a struct.
* Use `impl Iterator` when the type involves closures (unnameable).
* `impl Trait` is **one** concrete type. Two branches returning different adapters fail with
  E0308 (`broken/b05`). Fix with an `Either` enum (zero alloc), the `Option`-`flatten` trick, or
  `Box<dyn Iterator<Item = T> + '_>` (one allocation, dynamic dispatch per `next`).
* Edition 2024 nuance: if you want *not* to capture a lifetime, use precise capturing:
  `fn ids(&self) -> impl Iterator<Item = u32> + use<>` (stable since 1.82), which promises the
  iterator does not borrow `self`.
* `todo!()` in a function returning `impl Iterator` does not compile: its type `!` doesn't
  implement `Iterator` (E0277 "`!` is not an iterator"). The exercise stubs use
  `todo!() as std::iter::Empty<_>` for this reason.

### 3.11 Error types for libraries (C-GOOD-ERR)

Libraries return **typed** errors that callers can match on; applications usually collect them
into one opaque type (`Box<dyn Error + Send + Sync>`, `anyhow::Error`) and add context.

```rust
use std::{error::Error, fmt, io, path::PathBuf};

#[derive(Debug)]
#[non_exhaustive]                       // you will add variants; don't make that a major release
pub enum ConfigError {
    Io { path: PathBuf, source: io::Error },                  // context + cause
    Syntax { line: usize, kind: SyntaxErrorKind },
    InvalidValue { line: usize, key: String, source: Box<dyn Error + Send + Sync> },
    MissingKey(&'static str),
}
# #[derive(Debug)] #[non_exhaustive] pub enum SyntaxErrorKind { MissingEquals }

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // Describe THIS layer only. Don't print `source` here: reporters walk the chain.
            ConfigError::Io { path, .. } => write!(f, "failed to read config {}", path.display()),
            ConfigError::Syntax { line, .. } => write!(f, "line {line}: syntax error"),
            ConfigError::InvalidValue { line, key, .. } => {
                write!(f, "line {line}: invalid value for `{key}`")
            }
            ConfigError::MissingKey(k) => write!(f, "missing required key `{k}`"),
        }
    }
}

impl Error for ConfigError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ConfigError::Io { source, .. } => Some(source),
            ConfigError::InvalidValue { source, .. } => Some(source.as_ref()),
            _ => None,
        }
    }
}
```

Checklist for a library error type:

1. Implements `Debug`, `Display`, `Error`; is `Send + Sync + 'static` (write a compile-time
   assertion: `fn assert<T: Send + Sync + 'static>() {}`).
2. Messages: lowercase, no trailing period, no repeated source text.
3. Carries context (line, key, path). An `io::Error` "No such file or directory" with no path is
   the classic useless error.
4. `#[non_exhaustive]`, plus accessor methods (`fn line(&self) -> Option<usize>`) for common
   questions.
5. One error type per *failure domain*, not one giant crate-wide enum that every function returns
   (callers can't tell which variants a given function can actually produce). ex17 uses separate
   `ShortenError` and `ResolveError`.
6. Keep it small: `Result<T, E>` is at least as big as `E`. clippy `result_large_err` (perf)
   warns above 128 bytes; box large payloads. Measured: `io::Error` is 8 bytes,
   `Box<dyn Error + Send + Sync>` is 16.

In real projects, `thiserror` derives the boilerplate for exactly this design:

```rust,ignore
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ConfigError {
    #[error("failed to read config {}", path.display())]
    Io { path: PathBuf, #[source] source: io::Error },
    #[error("line {line}: invalid value for `{key}`")]
    InvalidValue { line: usize, key: String, source: Box<dyn Error + Send + Sync> },
}
```

(A field named `source` is the source automatically; `#[from]` also generates a `From` impl. Use
`#[from]` sparingly: it lets `?` convert *without* adding context.) Binaries use `anyhow`:
`fs::read_to_string(&p).with_context(|| format!("reading {}", p.display()))?`, and print
`{:#}` for the chain.

### 3.12 Testing strategies

* **Unit tests** in `#[cfg(test)] mod tests` next to the code (they can see private items);
  **integration tests** in `tests/*.rs` (public API only, each file is its own crate);
  **doc tests** in `///` examples (compiled and run by `cargo test`, so examples can't rot).
* **Table-driven tests** (ex14): one test, many rows, and an assertion message that names the row.

```rust,ignore
let cases: &[(&str, Result<Duration, DurationError>)] = &[
    ("1h30m", Ok(ms(5_400_000))),
    ("30m1h", Err(OutOfOrder)),
];
for (input, want) in cases {
    assert_eq!(parse_duration(input), *want, "input {input:?}");
}
```

* **Property tests** state invariants over generated inputs: round trips (`parse(format(x)) == x`),
  idempotence (`normalize(normalize(s)) == normalize(s)`), model equivalence (your `LruCache`
  behaves like a naive `Vec` model). `proptest` generates inputs and, on failure, **shrinks** them to
  a minimal counterexample:

```rust,ignore
proptest! {
    #[test]
    fn roundtrip(ms in 0u64..u64::MAX / 2) {
        let d = Duration::from_millis(ms);
        prop_assert_eq!(parse_duration(&format_duration(d)), Ok(d));
    }
}
```

  ex14 hand-rolls the same idea with a seeded xorshift PRNG (std-only, reproducible).
* **Fuzzing** with `cargo-fuzz` (libFuzzer; needs nightly): `cargo fuzz init`, `cargo fuzz add
  parse_config`, write `fuzz_target!(|data: &[u8]| { if let Ok(s) = std::str::from_utf8(data) {
  let _ = parse_config(s); } });`, then `cargo +nightly fuzz run parse_config`. It finds panics
  (index out of bounds, overflow in debug builds, `unwrap` on bad input) in parsers in minutes. Any
  function that takes untrusted bytes deserves a fuzz target.
* **Snapshot tests** with `insta`: `insta::assert_snapshot!(render(&report))` writes the output to a
  `.snap` file the first time; later runs diff against it; `cargo insta review` accepts or rejects
  changes interactively. Great for formatted output, error messages, and CLI help text.
* **Test doubles at trait boundaries** (ex13, ex17): a `FakeClock`, an in-memory repository, a
  store that always fails. Prefer hand-written fakes; `mockall` exists for when you need call
  expectations.

### 3.13 Logging and tracing (overview)

* `log` is a logging *facade* (`info!`, `warn!`); a binary picks a backend (`env_logger`).
* `tracing` adds **spans** (timed, structured, nested contexts) on top of events:
  `#[tracing::instrument(skip(password))] fn login(user: &str, password: &str)` creates a span
  with `user` as a field. A binary installs a subscriber, e.g.
  `tracing_subscriber::fmt().with_env_filter(EnvFilter::from_default_env()).init()`
  (`RUST_LOG=myapp=debug`).
* **Rule:** libraries *emit* (through the facade) and never install a global subscriber or
  logger; binaries *configure*. Libraries never `println!` (clippy restriction lints
  `print_stdout`, `print_stderr`) and never `std::process::exit`.
* Log structured fields (`info!(user_id, elapsed_ms, "request done")`), not formatted prose. Never
  log secrets; wrap them in a newtype whose `Debug` prints `"***"`.

### 3.14 Project structure for real systems

```text
myapp/                       (cargo workspace)
├── Cargo.toml               [workspace] members, [workspace.dependencies], [workspace.lints]
├── crates/
│   ├── myapp-core/          domain types (newtypes, enums), services, PORT traits. No I/O deps.
│   ├── myapp-store-sqlite/  ADAPTER: impl UserRepository for SqliteRepo
│   ├── myapp-http/          ADAPTER: HTTP handlers that call core services
│   └── myapp/               thin binary: parse config/args, build adapters, wire, run
└── tests/ or crates/*/tests integration tests against the core with in-memory adapters
```

For a single crate, the same idea at file level is **lib + thin bin**: `src/lib.rs` holds
everything testable and `src/main.rs` is ~20 lines:

```rust,ignore
use std::process::ExitCode;

fn main() -> ExitCode {
    let config = match myapp::Config::from_env() {
        Ok(c) => c,
        Err(e) => { eprintln!("error: {e}"); return ExitCode::from(2); }
    };
    match myapp::run(config) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
    }
}
```

**Hexagonal-ish architecture:** the core defines traits for what it needs from the outside world
(storage, time, randomness, network: the *ports*), and the outer layers implement them
(*adapters*). Dependencies point inward: `core` never imports `sqlite`. You get fast, deterministic
tests (in-memory adapters, fake clock), and swapping a database touches one crate. Don't overdo
it: a trait with exactly one implementation and no tests using a fake is just indirection.

**Dependency injection: generics vs `dyn`:**

```rust,ignore
pub struct UserService<R: UserRepository> { repo: R }     // static: monomorphized, inlinable
pub struct UserService { repo: Box<dyn UserRepository> }  // dynamic: one copy, vtable calls
```

| | Generic `S<R: Trait>` | `Box<dyn Trait>` / `&dyn Trait` |
|---|---|---|
| Call cost | direct, inlinable | indirect call through vtable (~1–3 ns), blocks inlining |
| Binary size / compile time | one copy per `R` | one copy |
| Type signature | `R` spreads to everything that holds the service | stays simple |
| Runtime choice (config flag) | awkward | natural |
| Trait requirements | any trait | must be dyn-compatible (no generic methods, no `Self` returns) |
| Fat pointer | n/a | 16 bytes (data + vtable), measured |

A forwarding impl, `impl<R: UserRepository + ?Sized> UserRepository for Box<R>`, lets one generic
service accept both (ex13). The same trick for `&T` (ex17: `impl<T: Clock + ?Sized> Clock for &T`)
lets tests lend a fake and keep a handle to it.

---

## 4. Under the hood

**Monomorphization and `impl Trait` arguments.** `fn f(x: impl AsRef<str>)` is sugar for
`fn f<T: AsRef<str>>(x: T)` (except that callers can't turbofish `T`). Each `T` used produces a
separate function in the binary. Inspect with `cargo llvm-lines` or `cargo bloat` (module 13).

**`AsRef` vs `Borrow` vs `Deref`.** `AsRef<U>`: cheap reference conversion, many targets allowed
(`String: AsRef<str> + AsRef<[u8]> + AsRef<Path> + AsRef<OsStr>`). `Borrow<U>`: same shape, plus a
*contract* that `Hash`, `Eq` and `Ord` agree between `T` and `U`. That's why
`HashMap<String, V>::get` accepts `&str` (`library/core/src/borrow.rs`). `Deref`: a single target
used for method resolution and auto-deref; reserved for smart pointers (C-DEREF).

**`From`/`Into` blanket.** `impl<T, U: From<T>> Into<U> for T` lives in
`library/core/src/convert/mod.rs`. Implement `From`, never `Into` directly (clippy
`from_over_into`). `TryFrom` likewise gives you `TryInto`. There is also a reflexive
`impl<T, U: Into<T>> TryFrom<U> for T` with `Error = Infallible`, which is why ex16 can't use the
same generic `insert` for an already-validated `HeaderName` with a different error type.

**`?` desugaring.** `expr?` becomes roughly
`match Try::branch(expr) { Continue(v) => v, Break(r) => return FromResidual::from_residual(r) }`,
and for `Result` that calls `From::from(e)` on the error. A `From<RepoError> for ServiceError` impl
is what lets `self.repo.insert(..)?` compile inside a function returning `ServiceError`.

**`#[must_use]`** is a lint attribute: zero codegen. `#[non_exhaustive]` changes type checking in
downstream crates only. Neither affects layout.

**Newtypes are free.** `struct Port(NonZeroU16)` has the same size, alignment and ABI class as its
field. Add `#[repr(transparent)]` if you need it *guaranteed* (FFI, transmute). Niche
optimization flows through: `Option<Port>` is 2 bytes, `Option<Box<T>>` is 8.

**Drop glue.** The compiler generates drop glue for each type: call `Drop::drop` if implemented,
then drop each field in declaration order. During unwinding, the landing pads call the same glue
for every live local. That's why RAII guards fire on panic.

**Builder codegen.** A consuming builder returning `Self` by value looks expensive (moving a
100-byte struct through 8 calls), but after inlining LLVM typically builds the final value in
place; measure with `cargo asm` (module 13) before "optimizing" a builder into `&mut`.

---

## 5. Idiomatic Rust: do / don't, and the anti-pattern catalogue

| Anti-pattern | Smell | Fix | Lint / guideline |
|---|---|---|---|
| `Rc<RefCell<T>>` everywhere | runtime "already borrowed" panics, Java-style object graphs | single owner + IDs, pass `&mut`, split borrows | ex15 |
| Clone spam | `.clone()` to silence E0382/E0502 | borrow, return borrows, `into_iter`, `mem::take`, `Cow` | `redundant_clone`, `unnecessary_to_owned` |
| Stringly-typed | `fn set_status(s: &str)` + `== "active"` | enum + `FromStr` at the boundary | C-CUSTOM-TYPE |
| Bool params | `f(true, false, true)` | enums, options struct | `fn_params_excessive_bools` |
| Over-generic | `fn f<T: AsRef<str> + Clone + Debug>` on private helpers; trait for one impl | concrete types until a second use appears | YAGNI |
| Deref polymorphism | `impl Deref for MyVec { Target = Vec<T> }` to "inherit" | delegate methods explicitly, or implement traits | C-DEREF |
| Giant enum of everything | one `Error`/`Message` enum used by every function | one type per failure domain or protocol layer | C-GOOD-ERR |
| `unwrap()` in libraries | panics on user input | return `Result`; `expect("invariant: ...")` only for true invariants | `unwrap_used` (restriction) |
| `&Vec<T>` / `&String` params | fewer callers, extra indirection | `&[T]` / `&str` | `ptr_arg` |
| Getters named `get_x` | Java accent | `x()` | C-GETTER |
| Public fields on invariant-bearing types | users can break invariants | private fields + constructor | C-STRUCT-PRIVATE |
| `pub` everything | huge semver surface | `pub(crate)` by default | `unreachable_pub` (rustc, allow-by-default) |
| Index loops | `for i in 0..v.len()` | iterators | `needless_range_loop` |
| Returning `Vec` from queries | forced allocation | `impl Iterator` | C-ITER |
| Validating in every function | duplicated checks, one forgotten | parse into a newtype once | C-VALIDATE |

**Why Deref polymorphism hurts:** `Deref` participates in method lookup, so `Tags` that derefs to
`Vec<String>` exposes `push`, `clear`, `retain`... including through `DerefMut`, bypassing any
invariant `Tags` was supposed to protect. Generic code also doesn't see it: a function taking
`T: AsRef<[String]>` doesn't accept `Tags` just because it derefs. Deref is for smart pointers
(`Box`, `String` → `str`, `MutexGuard`), where "acts like the target" is the whole point.

**Eagerly implement common traits (C-COMMON-TRAITS):** `Debug` on every public type (C-DEBUG),
plus `Clone`, `Copy` (small plain values), `PartialEq`/`Eq`, `Hash`, `PartialOrd`/`Ord` (when
meaningful), `Default`, `Display` (user-facing types), `Send`/`Sync` (auto, so don't accidentally
lose them with `Rc` inside). Users can't add these later because of the orphan rule.

### Tooling configuration

`Cargo.toml` (workspace-wide lints, stable since 1.74):

```toml
[workspace.lints.rust]
unsafe_code = "forbid"          # or "deny" + #[allow] on the audited module
missing_docs = "warn"           # libraries
unreachable_pub = "warn"

[workspace.lints.clippy]
pedantic = { level = "warn", priority = -1 }   # group first (lower priority), overrides after
must_use_candidate = "allow"    # too noisy (see §3.9)
module_name_repetitions = "allow"
missing_errors_doc = "warn"
unwrap_used = "warn"            # restriction lints are opt-in, one by one
dbg_macro = "warn"
print_stdout = "warn"           # libraries
```

Member crates opt in with `[lints] workspace = true`. Never enable the whole `restriction` group
(clippy itself warns against it with `blanket_clippy_restriction_lints`); pick individual lints.
The `nursery` group contains useful-but-unstable lints (`redundant_clone`, `use_self`,
`missing_const_for_fn`): try them occasionally. Prefer `#[expect(clippy::lint, reason = "...")]`
(stable since 1.81) over `#[allow]`: it warns when the suppression becomes unnecessary.

`clippy.toml`: `avoid-breaking-exported-api = false` (pre-1.0), `msrv = "1.85"` (lints won't
suggest newer APIs).

`rustfmt.toml`: keep it nearly empty; the value of rustfmt is that everyone's code looks the same.
Stable options worth knowing: `edition = "2024"`, `style_edition = "2024"`, `max_width = 100`,
`use_field_init_shorthand = true`, `newline_style = "Unix"`. Nightly-only options like
`imports_granularity` and `group_imports` require `cargo +nightly fmt`. CI runs
`cargo fmt --check`.

### Documentation standards (C-CRATE-DOC, C-EXAMPLE, C-FAILURE, C-LINK)

```rust
/// Parses a human duration such as `1h30m`.
///
/// Units must appear at most once, largest first. See [`format_duration`] for the inverse.
///
/// # Examples
///
/// ```
/// # use std::time::Duration;
/// # fn parse_duration(_: &str) -> Result<Duration, ()> { Ok(Duration::from_secs(5400)) }
/// assert_eq!(parse_duration("1h30m")?, Duration::from_secs(5400));
/// # Ok::<(), ()>(())
/// ```
///
/// # Errors
///
/// Returns [`DurationError::OutOfOrder`] if units repeat or ascend, ...
pub fn parse_duration(s: &str) -> Result<std::time::Duration, DurationError> { todo!() }
# pub fn format_duration() {}
# pub enum DurationError { OutOfOrder }
```

* First line: one-sentence summary (shown in module listings).
* Sections: `# Examples` (with `?`, not `unwrap`, C-QUESTION-MARK), `# Errors`, `# Panics`,
  `# Safety` (for `unsafe fn`, mandatory). clippy pedantic `missing_errors_doc` and
  `missing_panics_doc` enforce two of them.
* Lines starting with `# ` inside a doc test are compiled but hidden.
* Intra-doc links (``[`Vec`]``, ``[`Self::new`]``) are checked by `rustdoc::broken_intra_doc_links`.
* Crate-level docs (`//!` in `lib.rs`) explain *what the crate is for* and show a quick start.
* `cargo doc --open --no-deps`; `cargo test --doc`.

---

## 6. Performance notes

* **Zero-cost:** newtypes, enums instead of strings or bools (1 byte instead of a 24-byte
  `String` plus a heap allocation), `#[must_use]`, `#[non_exhaustive]`, RAII guards (a `Drop` call
  is a normal function call), generic DI (monomorphized and inlined), returning `impl Iterator`
  (fused into the caller's loop; module 05).
* **Saves allocations:** `impl Into<String>` (callers hand over buffers), `Cow` (allocate only
  when modifying), `into_iter` and `mem::take` instead of `clone`, iterator returns instead of
  `Vec`, `clone_into` reusing an existing buffer, ASCII case-insensitive comparison
  (`eq_ignore_ascii_case`) instead of `to_lowercase() == ...`.
* **Costs something:** `dyn Trait` (indirect call, no inlining, usually 16-byte fat pointers),
  `Box<dyn Iterator>` (allocation + indirect `next`), `RefCell` (a borrow-flag check on each borrow,
  plus a panic path), `Rc` (refcount inc/dec, heap block), `Arc` (atomic refcounts), monomorphization
  (compile time and code size; use the inner-fn trick).
* **Builders:** measure before replacing an owned builder with `&mut`; inlining usually erases
  the moves.
* **Error size:** a 200-byte error type makes every `Result` 200 bytes, copied on every `?`. Box
  big variants (clippy `result_large_err`, `large_enum_variant`).
* **Small collections:** for ~30 headers, a `Vec<(K, V)>` with a linear scan beats a `HashMap`
  (no hashing, contiguous memory, order preserved). ex16 does this. Measure with your real sizes.
* **How to measure:** benches with `criterion` or `std::hint::black_box` timers (module 13),
  `cargo bloat --crates` for code size, `cargo llvm-lines` for monomorphization bloat.

---

## 7. Common compiler errors (real output, rustc 1.101)

**`unused_must_use` (escalated with `deny`)**, `broken/b01`:

```text
error: unused return value of `Version::bump_minor` that must be used
35 |     v.bump_minor();
   = note: bump_minor returns a new Version; it does not modify self
help: if you wish to disregard this recommendation, use `let _ = ...` to ignore the value
```

Cause: a pure method's result was discarded. Fix: `let next = v.bump_minor();`. The compiler's
`let _ =` suggestion silences the lint *and keeps the bug*.

**E0423 / E0616: private newtype field**, `broken/b02`:

```text
error[E0423]: cannot initialize a tuple struct which contains private fields
29 |     Some(Port(n))
help: consider making the field publicly accessible
12 |     pub struct Port(pub u16);
```

The help text is exactly wrong for a validating newtype. Fix: call `Port::new(n)` and `p.get()`.

**E0308: mismatched types for over-specific params**, `broken/b03`:

```text
error[E0308]: mismatched types
17 |     let b = count_matches("a literal haystack", &vec!["literal".to_string()]);
   |                           ^^^^^^^^^^^^^^^^^^^^ expected `&String`, found `&str`
```

Fix the signature: `fn count_matches<S: AsRef<str>>(haystack: &str, needles: &[S])`.

**E0382: owned builder used after move**, `broken/b04`:

```text
error[E0382]: use of moved value: `builder`
38 |     builder.retries(3);
   |             ---------- `builder` moved due to this method call
40 |         builder.verbose(true);
   |         ^^^^^^^ value used here after move
note: `ConfigBuilder::retries` takes ownership of the receiver `self`, which moves `builder`
```

Fix: `builder = builder.retries(3);`, chain, or switch to a `&mut` builder.

**E0308: `impl Trait` with two concrete types**, `broken/b05`:

```text
error[E0308]: `if` and `else` have incompatible types
   = note: expected struct `Filter<std::slice::Iter<'_, u32>, {closure@...}>`
              found struct `Rev<std::slice::Iter<'_, u32>>`
help: you could change the return type to be a boxed trait object
```

**E0502: guard still alive**, `broken/b06`:

```text
error[E0502]: cannot borrow `*stats` as immutable because it is also borrowed as mutable
38 |     let guard = stats.time();
   |                 ----- mutable borrow occurs here
41 |     let n = stats.count();
   |             ^^^^^ immutable borrow occurs here
42 |     drop(guard);
   |          ----- mutable borrow later used here
```

**E0117: orphan rule**, `broken/b07`:

```text
error[E0117]: only traits defined in the current crate can be implemented for types defined outside of the crate
13 | impl fmt::Display for Vec<String> {
   = note: define and implement a trait or new type instead
```

**E0004 / E0639: `#[non_exhaustive]` from another crate:** add a `_ =>` arm; construct through
`Default`/constructor instead of a struct literal (outputs in §3.9).

**E0063: missing field**, the semver break you cause when you add a pub field:
`error[E0063]: missing field `host` in initializer of `Open``.

**E0277: `!` is not an iterator**, from `todo!()` in an `-> impl Iterator` function. Give the
stub a concrete type.

---

## 8. Day-by-day plan (12 days, 1.5–3 h/day)

Drills are in `drills.md` (D1–D14). "Review" means spaced repetition of earlier modules' drills,
from blank files and timed. Use your drill log to pick the ones due.

| Day | Read (30–45 min) | Exercises (45–60 min) | Drills (15–30 min) | Extra |
|---|---|---|---|---|
| 1 | §1–2, §3.1–3.2 | ex01, ex02 | D1 (naming), D2 (generic inputs) | Review: 2 module 06 drills |
| 2 | §3.3, §3.5 | ex05, ex03 | D3 (Cow); redo D2 | Review: 1 module 07 drill |
| 3 | §3.4, §4 newtype/From paragraphs | ex04, ex06, `broken/b02`, `b07` | D4 (Port newtype); redo D1, D2 (day-3 rep) | |
| 4 | §3.6 | ex08, ex09, `broken/b04` | D5 (owned builder), D6 (`&mut` builder) | Review: 1 module 08 drill |
| 5 | §3.7–3.8 | ex10, ex15, `broken/b06` | D7 (ScopeGuard); redo D3 | |
| 6 | §3.10–3.11 | ex11, ex12, `broken/b05` | D8 (iterator API), D9 (error enum); redo D4, D5 (day-3) | |
| 7 | §3.9, §7 | ex07, `broken/b01`; write the two-crate `non_exhaustive` experiment yourself | D10 (must_use); redo D1, D2 (day-7) | Review: module 05 + 06 drills |
| 8 | §3.12–3.13, §5 tooling + docs | ex14, ex13 | D11 (table + property test), D14 (lint config) | Add `[lints]` + `rustfmt.toml` to a personal crate and fix everything pedantic reports |
| 9 | §3.14, §5 anti-patterns, §6 | ex16, ex17 | D12 (repository), D13 (ports + fake clock); redo D3, D6, D7 | |
| 10 | `project.md` | Project milestones 1–2 | redo D8, D9 (day-3 rep of day 6); redo D4, D5 (day-7 rep) | |
| 11 | Code review checklist (§9.1) | Project milestones 3–4 | redo D10, D11, D14 | Review: module 09 drill |
| 12 | Self-check questions (§9) without peeking | Project milestone 5; review your own project against §9.1 | redo D12, D13 (day-3 rep); redo D6, D7 (day-7 rep) | |

After the module: keep repeating drills on days 14 and 30. You own this module when you can do D4,
D5, D9 and D12 from a blank file within target time, and when you can review a 300-line PR against
§9.1 in 15 minutes.

Run commands:

```text
cargo test -p m14-exercises ex06          # one exercise
cargo test -p m14-exercises               # everything (fails until solved)
rustc --edition 2024 --crate-type lib broken/b01_ignored_must_use.rs   # read the error first
cargo clippy -p m14-solutions -- -W clippy::pedantic                   # see what pedantic thinks
```

---

## 9. Self-check questions

### 9.1 Code review checklist (use it on every PR, including your own)

**API surface**
- [ ] Names follow `as_`/`to_`/`into_`, no `get_` prefixes, `iter`/`iter_mut`/`into_iter`.
- [ ] Parameters are as general as needed (`&str`, `&[T]`, `impl AsRef`, `impl Into`, `IntoIterator`) but no more.
- [ ] No positional `bool` parameters; no stringly-typed values; invariants live in newtypes.
- [ ] Fields private unless the type is plain data; `pub(crate)` by default.
- [ ] Common traits implemented (`Debug` always); `Send`/`Sync` not lost accidentally.
- [ ] `#[must_use]` on pure functions whose result is the point, builders, guards.
- [ ] Public enums/structs that will grow are `#[non_exhaustive]`; no semver hazards introduced.

**Errors**
- [ ] Library returns typed errors with context; `Display` doesn't repeat `source`; `Send + Sync + 'static`.
- [ ] No `unwrap`/`expect` on anything influenced by input; `expect` messages state the invariant.

**Ownership and performance**
- [ ] No clone used to silence the borrow checker; no `Rc<RefCell>` where one owner would do.
- [ ] No needless allocations (`Vec` returns, `to_string` for comparison, `format!` in loops).
- [ ] `RefCell` borrows are short and never span re-entrant calls.

**Correctness and tests**
- [ ] Edge cases tested (empty, max, overflow, unicode); table-driven where there are many cases.
- [ ] Parsers have a property test or fuzz target; bug fixes come with a regression test.
- [ ] Integer arithmetic on external data uses `checked_*`/`saturating_*`.

**Hygiene**
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo doc` clean.
- [ ] Public items documented with `# Errors` / `# Panics` / examples; no `println!` in libraries.
- [ ] Every `#[allow]` has a reason (prefer `#[expect(.., reason = "..")]`).

### 9.2 Questions

1. What's the difference between `to_bytes`, `as_bytes` and `into_bytes`, in cost and ownership?

<details><summary>Answer</summary>

`as_bytes(&self) -> &[u8]` is a free borrowed view of existing data. `to_bytes(&self) -> Vec<u8>`
(by convention) allocates and copies into a new owned value. `into_bytes(self) -> Vec<u8>` consumes
`self` and typically reuses its buffer (no copy), so the original is gone.
</details>

2. Why is `fn f(s: &str)` strictly better than `fn f(s: &String)`? When is `impl Into<String>` better than both?

<details><summary>Answer</summary>

Deref coercion converts `&String` to `&str` at call sites, so `&str` accepts everything `&String`
does plus literals and substrings, and avoids a double indirection. `impl Into<String>` is better
when the function *stores* the string: a caller who owns a `String` moves it in without copying,
while a `&str` caller pays the one allocation that was needed anyway.
</details>

3. Your `Email` type has a `pub` inner `String`. What guarantee did you lose?

<details><summary>Answer</summary>

Anyone can construct `Email(String::from("garbage"))` or mutate the inner string after
validation, so holding an `Email` no longer proves validity, and every consumer must re-validate.
"Parse, don't validate" requires the field to be private so construction goes through the parser.
</details>

4. Give two reasons to prefer `enum RetryPolicy { Never, Times(u32) }` over `(retry: bool, times: u32)`.

<details><summary>Answer</summary>

(1) Call sites are self-describing (`RetryPolicy::Times(3)` vs `true, 3`). (2) Illegal states
(`false, 5`) can't be expressed, so the function needs no rule for them. Bonus: adding a third
policy (`Backoff { .. }`) makes the compiler point at every `match` to update.
</details>

5. When do you choose an owned builder vs a `&mut` builder?

<details><summary>Answer</summary>

Owned (`self -> Self`) when construction is usually a single chained expression and `build` should
move fields out without cloning; it's the common choice for config builders. `&mut self -> &mut
Self` when configuration is built up conditionally or in loops, or when you want to `build`
multiple times from the same builder (`std::process::Command`), accepting that `build(&self)` must
clone.
</details>

6. What does `let _ = mutex.lock().unwrap();` do, and why is it almost always a bug?

<details><summary>Answer</summary>

`_` is not a binding, so the `MutexGuard` is dropped at the end of the statement: the lock is
acquired and released immediately, and the following code runs unprotected. Use
`let _guard = ...;`. rustc's `let_underscore_lock` lint (deny by default) catches this specific case.
</details>

7. Why must an RAII guard never be required for memory safety?

<details><summary>Answer</summary>

Safe code can skip destructors: `std::mem::forget(guard)`, `Rc` cycles, `Box::leak`. If soundness
depended on `Drop` running, safe code could cause UB. APIs like `std::thread::scope` instead take a
closure and do the cleanup themselves after it returns.
</details>

8. `#[non_exhaustive]` on an enum: what changes for code in the same crate, and in other crates?

<details><summary>Answer</summary>

Same crate: nothing. Other crates: `match` must include a wildcard arm (E0004 otherwise), and for
structs or variants marked `#[non_exhaustive]`, they can't use struct literal syntax (E0639) or
exhaustive destructuring without `..`. The benefit is that adding variants or fields later is a
minor, not major, semver change.
</details>

9. Why shouldn't `Display` for a wrapping error print its `source`?

<details><summary>Answer</summary>

Error reporters (`anyhow`'s `{:#}`, `eyre`, custom loops) print `Display` for each error in the
`source()` chain. If each layer also embeds its source's text, the message repeats ("failed to
read config: No such file: No such file"). Each layer describes itself; the chain supplies the rest.
</details>

10. Generic `UserService<R: UserRepository>` vs `UserService { repo: Box<dyn UserRepository> }`: give two advantages of each.

<details><summary>Answer</summary>

Generic: static dispatch with inlining (fastest); works with traits that aren't dyn-compatible
(generic methods, `Self` returns). `dyn`: one compiled copy (smaller binary, faster compiles);
simpler types that don't propagate a parameter; choosing the implementation at runtime is
natural. A forwarding `impl<R: Repo + ?Sized> Repo for Box<R>` lets a generic service accept both.
</details>

11. Why does `fn in_stock(&self) -> impl Iterator<Item = &Item>` compile in edition 2024 without `+ '_`, and how do you opt out of capturing?

<details><summary>Answer</summary>

In edition 2024, return-position `impl Trait` implicitly captures all in-scope generic parameters,
including lifetimes, so the hidden type may borrow from `self`. To capture less, use precise
capturing syntax: `-> impl Iterator<Item = u32> + use<>` (captures nothing) or `+ use<'a, T>`.
</details>

12. Name three semver-breaking changes that look innocent.

<details><summary>Answer</summary>

Adding a public field to a struct whose fields are all public (breaks struct literals); adding a
variant to an exhaustive public enum (breaks matches); adding a required trait method; tightening
a generic bound; a returned `impl Trait` silently losing `Send` because you stored an `Rc` inside;
adding `#[non_exhaustive]` to an existing type.
</details>

13. What is "Deref polymorphism" and what should you do instead?

<details><summary>Answer</summary>

Implementing `Deref` (and often `DerefMut`) on a non-pointer wrapper to "inherit" the inner
type's methods, emulating OOP inheritance. It leaks the representation, lets users bypass
invariants, confuses method resolution, and doesn't work with generic bounds. Instead, expose the
methods you mean (delegation), implement relevant traits (`AsRef`, `IntoIterator`, `Extend`), or
provide `as_inner()`.
</details>

14. A library function does `println!("warning: ...")` and calls `std::process::exit(1)` on bad input. List the problems.

<details><summary>Answer</summary>

It hijacks the application's output (stdout may be a data pipe), it can't be filtered or routed
like logs, it kills the whole process instead of letting the caller recover, it skips destructors
of other threads/scopes (no flushes, no cleanup), and it makes the function untestable. Return an
error, and emit diagnostics through `log`/`tracing`.
</details>

15. Where is `RefCell` the *right* choice in an otherwise ownership-first design?

<details><summary>Answer</summary>

When shared access is inherent and mutation is an implementation detail, single-threaded: memo
caches behind `&self` methods, a recorder or logger that many live guards append to, observer
lists, test fakes that record calls through `&self` trait methods. Not when it's used to dodge a
borrow error that a different ownership structure would remove.
</details>

---

## 10. Further reading

* **Rust API Guidelines** (rust-lang.github.io/api-guidelines), especially the checklist. Every
  C-XXX code above comes from it.
* **The Cargo Book**: *SemVer Compatibility* chapter; *Workspaces*; the `[lints]` table.
* **The Rust Reference**: *Attributes → Diagnostics* (`must_use`), *Type system → non_exhaustive*,
  *Destructors* (drop order).
* **The Rust Book** ch. 7 (packages, crates, modules), ch. 11 (testing), ch. 14 (publishing,
  documentation comments), ch. 17 / 18 (patterns, OOP trade-offs).
* **Rust for Rustaceans** (Jon Gjengset): ch. 3 "Designing Interfaces" (unsurprising, flexible,
  obvious, constrained) and ch. 6 "Testing". The best single chapter on this module's topic.
* **Rust Design Patterns** (rust-unofficial.github.io/patterns): builder, newtype, RAII guards,
  and the anti-patterns section (Deref polymorphism, `#![deny(warnings)]` in libraries).
* **Clippy lint list** (rust-lang.github.io/rust-clippy): filter by group to read the pedantic lints.
* **rustdoc book**: documentation tests, intra-doc links, `#[doc]` attributes.
* Alexis King, *Parse, don't validate* (2019 blog post): the origin of the phrase.
* Crate docs worth reading for their API design: `std::process::Command`, `reqwest::ClientBuilder`,
  `thiserror`, `anyhow`, `tracing`, `proptest`, `insta`, and the `cargo-fuzz` book (rust-fuzz.github.io/book).
* Crust of Rust (Jon Gjengset, YouTube): episodes on iterators, smart pointers and interior
  mutability, and the `Drop` check.
