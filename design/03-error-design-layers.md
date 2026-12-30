# 03 — Error design in layers

Errors are part of your API, and most Rust code gets them wrong in one of two ways: strings that nobody can
match on, or one giant `Box<dyn Error>` that tells callers nothing. The fix is to design errors per layer:
precise enums in libraries, context-carrying wrappers at the application edge, and panics only for bugs.
Read this after [tomlite](../projects/06-tomlite.md), and apply it to [lsmlite](../projects/29-lsmlite.md),
[gitlet](../projects/30-gitlet.md), [dnsq](../projects/32-dnsq.md) and [sshell](../projects/33-sshell.md).
We implement the part of `thiserror` and `anyhow` you need by hand, so the mechanism is not magic.

## The problem

A parser returns `Result<T, String>`. The caller wants to retry on one kind of failure and report another,
so it inspects the text:

```rust
fn parse_port(s: &str) -> Result<u16, String> {
    s.parse::<u16>().map_err(|e| format!("bad port {s:?}: {e}"))
}

fn main() {
    for input in ["8080", "99999", "abc"] {
        match parse_port(input) {
            Ok(p) => println!("ok {p}"),
            // Control flow keyed on wording. Reword the message and this silently breaks.
            Err(e) if e.contains("too large") => println!("out of range: {e}"),
            Err(e) => println!("other: {e}"),
        }
    }
}
```

It prints `ok 8080`, `out of range: bad port "99999": number too large to fit in target type`, and
`other: bad port "abc": invalid digit found in string`. It works today because `ParseIntError`'s wording
happens to contain "too large". The message is for humans; the program needs a *kind*.

## The tempting-but-wrong version

Habits from exceptions (catch anything), Go (`error` strings) and scripting (`unwrap` everywhere):

```rust
use std::error::Error;
use std::fs;

// Library function: erases everything the caller could have matched on.
pub fn load(path: &str) -> Result<u32, Box<dyn Error>> {
    let text = fs::read_to_string(path)?;
    let n: u32 = text.trim().parse()?;
    if n == 0 {
        return Err("count must be positive".into()); // a bare string
    }
    Ok(n)
}

fn main() {
    match load("/definitely/missing") {
        Ok(n) => println!("{n}"),
        Err(e) => {
            // Was it NotFound? Permission? Parse? Only downcasting can tell.
            let not_found = e
                .downcast_ref::<std::io::Error>()
                .is_some_and(|io| io.kind() == std::io::ErrorKind::NotFound);
            println!("not_found={not_found}: {e}");
        }
    }
}
```

This runs (`not_found=true: No such file or directory (os error 2)`), but look at what it cost:

- **The set of possible errors is not in the signature.** Callers must read the body, and adding a new error
  source is invisible to them. Downcasting recovers types dynamically, at run time, with no exhaustiveness
  check.
- **Context is gone.** "No such file or directory" does not say which file or what we were doing.
- **`Box<dyn Error>` does not itself implement `Error`**, which surprises generic code bounded by `E: Error`.
- **`unwrap()`/`expect()` on input-dependent data** turns a recoverable condition into a process abort
  (`panic = "abort"`) or a poisoned thread.

And the first wall every learner hits when writing a typed error without `From`:

```rust,compile_fail
#[derive(Debug)]
enum MyError {
    BadNumber,
}

fn parse(s: &str) -> Result<u32, MyError> {
    // error[E0277]: `?` couldn't convert the error to `MyError`
    let n = s.parse::<u32>()?;
    Ok(n)
}

fn main() {
    let _ = parse("1");
}
```

## The idiomatic Rust version

Layer 1 is the library: an enum with one variant per *thing a caller might act on*, `Display` for humans,
`source()` to keep the cause chain, `From` where `?` can convert without losing information, and a small
`kind()` for programmatic checks. This is precisely what `#[derive(thiserror::Error)]` generates; writing it
once by hand shows there is nothing hidden.

```rust
use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::io;
use std::num::ParseIntError;

/// Coarse, stable classification for callers that only need to branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    Io,
    Corrupt,
    NotFound,
}

/// Detailed, matchable. #[non_exhaustive]: adding a variant is not a breaking change.
#[derive(Debug)]
#[non_exhaustive]
pub enum StoreError {
    Io { op: &'static str, source: io::Error },
    BadRecord { line: usize, source: ParseIntError },
    MissingEquals { line: usize },
    NotFound { key: String },
}

impl StoreError {
    pub fn kind(&self) -> ErrorKind {
        match self {
            StoreError::Io { .. } => ErrorKind::Io,
            StoreError::BadRecord { .. } | StoreError::MissingEquals { .. } => ErrorKind::Corrupt,
            StoreError::NotFound { .. } => ErrorKind::NotFound,
        }
    }
}

// Display: lowercase, no trailing period, does NOT repeat the source's text.
// Printing the cause is the reporter's job (see the app layer below).
impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io { op, .. } => write!(f, "i/o error during {op}"),
            StoreError::BadRecord { line, .. } => write!(f, "line {line}: bad number"),
            StoreError::MissingEquals { line } => write!(f, "line {line}: expected key=value"),
            StoreError::NotFound { key } => write!(f, "key {key:?} not found"),
        }
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            StoreError::Io { source, .. } => Some(source),
            StoreError::BadRecord { source, .. } => Some(source),
            _ => None,
        }
    }
}

// `From` is only right when the conversion adds nothing to lose. A bare
// io::Error has no line number, so this one gets the generic op name.
impl From<io::Error> for StoreError {
    fn from(source: io::Error) -> Self {
        StoreError::Io { op: "read", source }
    }
}

pub fn parse(text: &str) -> Result<HashMap<String, u32>, StoreError> {
    let mut map = HashMap::new();
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let (k, v) = raw.split_once('=').ok_or(StoreError::MissingEquals { line })?;
        // Context-bearing conversion: map_err, not `?`'s implicit From.
        let n = v.trim().parse().map_err(|source| StoreError::BadRecord { line, source })?;
        map.insert(k.trim().to_string(), n);
    }
    Ok(map)
}

pub fn read(path: &str) -> Result<HashMap<String, u32>, StoreError> {
    let text = std::fs::read_to_string(path)?; // From<io::Error>
    parse(&text)
}

pub fn get(map: &HashMap<String, u32>, key: &str) -> Result<u32, StoreError> {
    map.get(key).copied().ok_or_else(|| StoreError::NotFound { key: key.to_string() })
}

fn main() {
    let e = parse("a=1\nb=x").unwrap_err();
    println!("{e} | kind={:?} | source={:?}", e.kind(), e.source().map(|s| s.to_string()));
    println!("{:?}", read("/definitely/missing").map_err(|e| e.kind()));
    println!("{:?}", get(&parse("a=1").unwrap(), "zz").map_err(|e| e.to_string()));
    println!("size_of StoreError={}", std::mem::size_of::<StoreError>());
}
```

Output: `line 2: bad number | kind=Corrupt | source=Some("invalid digit found in string")`, then `Err(Io)`, then
`Err("key \"zz\" not found")`, then a size line (it printed `size_of StoreError=32` on a 64-bit target). The
caller can now `match e.kind()` to retry on `Io`, or `match &e` for details.

Layer 2 is the application edge, where the question changes from "what can the caller match on?" to "what
should the operator read?". There a single erased type with context is right. This is the whole of what
`anyhow` gives you, minus the backtrace:

```rust
use std::error::Error;
use std::fmt;
use std::process::ExitCode;

#[derive(Debug)]
pub struct AppError {
    msg: String,
    source: Option<Box<dyn Error + Send + Sync>>,
}
impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg)
    }
}
impl Error for AppError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|e| e as &(dyn Error + 'static))
    }
}

/// `.context("...")` on any Result whose error is a normal error type.
pub trait Context<T> {
    fn context(self, msg: impl Into<String>) -> Result<T, AppError>;
}
impl<T, E: Error + Send + Sync + 'static> Context<T> for Result<T, E> {
    fn context(self, msg: impl Into<String>) -> Result<T, AppError> {
        self.map_err(|e| AppError { msg: msg.into(), source: Some(Box::new(e)) })
    }
}

fn report(e: &dyn Error) {
    eprintln!("error: {e}");
    let mut cur = e.source();
    while let Some(c) = cur {
        eprintln!("  caused by: {c}");
        cur = c.source();
    }
}

fn run() -> Result<u32, AppError> {
    let n: u32 = "12x".parse().context("reading the retry count from RETRIES")?;
    Ok(n)
}

fn main() -> ExitCode {
    match run() {
        Ok(n) => {
            println!("{n}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            report(&e);
            ExitCode::FAILURE
        }
    }
}
```

It exits with status 1 and writes `error: reading the retry count from RETRIES` followed by
`  caused by: invalid digit found in string` to stderr. Chain the layers in a real program as
`StoreError` (library, precise) wrapped by `.context("loading settings")` (app, readable); the typed error
stays reachable through `source()` and `downcast_ref` if the application ever needs to branch.

## Why this works in Rust

- **`?` is `match` plus `From::from`.** On `Err(e)` it returns `Err(From::from(e))`, so `impl From<X> for
  MyError` is the single hook that makes `?` work across layers. That is also why `E0277` appears when the
  impl is missing.
- **Enums are exhaustive.** A `match` over `StoreError` must handle every variant, so the compiler lists the
  places to update when you add one. `#[non_exhaustive]` deliberately turns that off *for downstream
  crates*, which then must write a `_` arm; inside your own crate it has no effect.
- **`source()` makes a linked list of causes** with no allocation of its own: each error holds the next one.
  Reporting is a loop, not a string concatenation, so the same chain prints as one line, a tree, or JSON.
- **`dyn Error` is a vtable-backed trait object.** `Box<dyn Error + Send + Sync>` costs one allocation and
  virtual calls on the cold path, which is exactly where you want to spend them. Matching on an enum costs
  a discriminant compare.
- **Size matters on the hot path.** `Result<T, E>` is as large as the larger side. Fat error enums make
  every `Result` return fat; box rare big variants (clippy: `result_large_err`).

## Variants and trade-offs

| Approach | Use for | Cost / catch |
|---|---|---|
| Error enum per module/layer (hand-written or `thiserror`) | Libraries; anything callers branch on | Boilerplate; keep variants about what the caller can *do* |
| Error struct + `kind()` (like `io::Error`) | Stable public API that must grow | Less exhaustive matching; add `source` field for detail |
| `Box<dyn Error + Send + Sync>` | App edge, tests, prototypes | Erases type; matching needs `downcast_ref` |
| `anyhow`-style context wrapper | Binaries that report to humans | Do not expose it from a library |
| `String` errors | Throwaway scripts only | Unmatchable, no `source` |
| `panic!` / `unwrap` / `expect` | Bugs, broken invariants, tests, `main` setup | Aborts the thread; never for bad input |

How to choose between `Option`, `Result` and panic:

| Situation | Choice |
|---|---|
| "Maybe nothing is there" is normal (`HashMap::get`, `str::find`) | `Option` |
| The operation can fail for a reason the caller may report or handle | `Result` |
| A precondition in your own code was violated (index out of range, state machine in impossible state) | panic, with `expect("invariant: ...")` explaining which |
| Input from outside (file, network, user) is bad | `Result`, never panic |

Messages vs kinds: write `Display` for people (and expect it to change), expose `kind()` or variants for
programs (and keep them stable). Never make callers parse your text.

**When NOT to do this.** Do not give a ten-line binary a hierarchy of error enums; `Box<dyn Error>` with
`?` is fine. Do not put `anyhow`-style types in a library's public signatures, and do not implement
`From<io::Error>` if one `io::Error` can come from several operations you want to tell apart (use `map_err`).

## Seen in the standard library

```rust
use std::error::Error;
use std::io::{self, ErrorKind};
use std::num::TryFromIntError;

fn convert(x: i64) -> Result<u8, TryFromIntError> {
    u8::try_from(x)
}

fn main() -> Result<(), Box<dyn Error>> {
    // io::Error: a struct with a stable kind() and an optional inner source.
    let e = std::fs::read("/definitely/missing").unwrap_err();
    assert_eq!(e.kind(), ErrorKind::NotFound);
    let wrapped = io::Error::new(ErrorKind::InvalidData, "bad header");
    assert_eq!(wrapped.kind(), ErrorKind::InvalidData);
    assert!(wrapped.get_ref().is_some());

    assert!(convert(300).is_err());

    // Box<dyn Error>: From<&str> and From<E: Error> make `?` and .into() work.
    let b: Box<dyn Error + Send + Sync> = "plain message".into();
    assert_eq!(b.to_string(), "plain message");

    // Downcasting recovers the concrete type when you really need it.
    let boxed: Box<dyn Error> = Box::new(convert(300).unwrap_err());
    assert!(boxed.downcast_ref::<TryFromIntError>().is_some());

    // main may return Result<(), Box<dyn Error>>: Err is printed with {:?}
    // and the exit code is 1.
    let n: i32 = "42".parse()?;
    assert_eq!(n, 42);
    println!("all std checks passed");
    Ok(())
}
```

## Apply it

1. **tomlite ([06](../projects/06-tomlite.md)).** Give your parser a `ParseError { line, col, kind:
   ParseErrorKind }` where `kind` is an enum (`UnterminatedString`, `DuplicateKey(String)`, ...), and
   render a caret diagnostic only in `Display`. *Self-check:* can a test assert on the kind without
   touching the message text?
2. **lsmlite ([29](../projects/29-lsmlite.md)).** Separate `Corruption` (checksum or format mismatch, never
   retried) from `Io` (maybe retried) in your `Error`, and make recovery code `match e.kind()`. *Self-check:*
   which errors may be swallowed during WAL replay, and which must stop startup?
3. **gitlet ([30](../projects/30-gitlet.md)).** Wrap object-store failures with the object id and the
   command being run using `map_err`, not bare `?`. *Self-check:* does the CLI's final message name the
   object that was corrupt?
4. **dnsq ([32](../projects/32-dnsq.md)) and sshell ([33](../projects/33-sshell.md)).** In dnsq, make
   `DecodeError` carry the byte offset; in sshell, keep `errno` (`io::Error`) as the `source` of
   `ShellError::Spawn { program, source }`. *Self-check:* print the full cause chain from `main` using the
   `report` function above; is each line useful on its own?

## Checklist

- Can a caller tell, from the type alone, which failures to expect and which to handle differently?
- Does every variant correspond to a distinct handling decision, not just a distinct line of code?
- Is the underlying cause kept in `source()` instead of being flattened into the message?
- Does `Display` avoid repeating the source text (so chain printers do not duplicate it)?
- Where I use `?` with a bare `From`, would the error be more useful with added context (path, line, id)?
- Is `Box<dyn Error>` or an `anyhow`-style type confined to `main` and top-level glue?
- Is every `unwrap`/`expect` either in a test or justified by a stated invariant?
- Are public error enums `#[non_exhaustive]` where I expect to add variants, and is that a deliberate choice?
