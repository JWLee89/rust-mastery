# 04 — Module boundaries and the public API surface

Every `pub` you write is a promise to people you will never meet. Rust gives you a fine-grained toolbox for keeping that promise small: private-by-default modules, `pub(crate)`, re-exports, sealed traits, `#[non_exhaustive]` and the `lib.rs`/`main.rs` split. Read this after [project 06](../projects/06-tomlite.md) (module layout and error types), [project 14](../projects/14-plugin-bus.md) (who may implement your trait), [project 26](../projects/26-unitsafe.md) (sealed traits, `#[non_exhaustive]`) and [project 29](../projects/29-lsmlite.md) (a library with a small facade over a large engine).

## The problem

You are shipping a small key-value library. Internally it has a file format, a cache, a codec and an error type. Users should see `Db`, `Error` and one extension trait, and nothing else. Next year you want to reorganize the internals, add an error variant and add a method to the extension trait, all without a major version bump.

```text
my_kv::Db::open(path)?          // the front door
my_kv::Error                    // matchable, but may grow
my_kv::prelude::*               // the three names you always want
my_kv::codec::fnv1a(..)         // oops: was this meant to be public?
```

The decision is: for each item, who may name it, who may implement it, who may construct it and who may match it exhaustively? Each of those is a separate lever in Rust.

## The tempting-but-wrong version

Make everything `pub` "so tests and users can reach it", mirror the file layout in the public paths, and leave enums and structs fully open.

```rust
pub mod store {
    pub mod codec {
        pub fn fnv1a(bytes: &[u8]) -> u64 {
            bytes.iter().fold(0xcbf29ce484222325, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
        }
    }
    pub struct Db {
        pub entries: Vec<(String, String)>, // callers can push duplicates
        pub checksum: u64,                  // ... and desync this
    }
    pub enum Error { NotFound, Corrupt }
    pub trait Backend { fn load(&self) -> Vec<u8>; }
}

fn main() {
    let mut db = store::Db { entries: vec![], checksum: 0 };
    db.entries.push(("k".into(), "v".into()));
    // The invariant "checksum matches entries" is now the caller's problem.
    println!("{} {}", db.checksum == store::codec::fnv1a(b"k"), db.entries.len());
    match store::Error::NotFound { store::Error::NotFound => {}, store::Error::Corrupt => {} }
}
```

Every item above is now frozen by semver:

- `store::codec::fnv1a` is public, so moving or renaming the module is a breaking change.
- `pub` fields let users construct `Db` with a literal and break its invariants. Adding a field breaks every such literal.
- Adding `Error::Io` breaks every exhaustive `match` downstream.
- Anyone can implement `Backend`, so adding a required method breaks them.

Inside one crate the compiler happily lets you reach into a module whose items you did not mark `pub`, as long as you are inside it. Outside, it stops you:

```rust,compile_fail E0603
mod engine {
    fn compact() {}              // private: visible only inside `engine`
    pub fn open() { compact(); }
}

fn main() {
    engine::open();
    engine::compact();           // error[E0603]: function `compact` is private
}
```

## The idiomatic Rust version

Keep the module tree private, expose a flat facade with `pub use`, give internals `pub(crate)`, seal the traits you own, mark growing types `#[non_exhaustive]`, and offer a prelude. The listing below is one file so that it compiles here; in a real crate each inline `mod` is its own file and `lib.rs` holds only `mod x;` lines plus the facade.

```text
my_kv/
  Cargo.toml
  src/
    lib.rs          // facade: declares modules, re-exports the public names
    db.rs           // pub struct Db  (private fields)
    error.rs        // #[non_exhaustive] pub enum Error
    codec.rs        // pub(crate) helpers
    ext.rs          // sealed extension trait
    main.rs         // thin binary: parses args, calls my_kv::run
```

```rust
// ---- src/codec.rs ----
mod codec {
    pub(crate) fn fnv1a(bytes: &[u8]) -> u64 {
        bytes.iter().fold(0xcbf29ce484222325, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
    }
}

// ---- src/error.rs ----
mod error {
    use std::fmt;

    #[derive(Debug)]
    #[non_exhaustive] // downstream matches need a wildcard arm; we may add variants
    pub enum Error {
        NotFound(String),
        Corrupt { expected: u64, found: u64 },
    }

    impl fmt::Display for Error {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Error::NotFound(k) => write!(f, "key not found: {k}"),
                Error::Corrupt { expected, found } => write!(f, "corrupt: {expected:#x} != {found:#x}"),
            }
        }
    }
    impl std::error::Error for Error {}
}

// ---- src/db.rs ----
mod db {
    use crate::{codec, Error};

    #[derive(Debug, Default)]
    pub struct Db {
        entries: Vec<(String, String)>, // private: invariants live here
        checksum: u64,
    }

    impl Db {
        pub fn new() -> Self { Self::default() }

        pub fn put(&mut self, k: impl Into<String>, v: impl Into<String>) {
            self.entries.push((k.into(), v.into()));
            self.checksum = self.compute();
        }

        pub fn get(&self, k: &str) -> Result<&str, Error> {
            self.verify()?;
            self.entries.iter().rev().find(|(ek, _)| ek == k).map(|(_, v)| v.as_str())
                .ok_or_else(|| Error::NotFound(k.to_owned()))
        }

        pub(crate) fn len(&self) -> usize { self.entries.len() } // for sibling modules only

        fn compute(&self) -> u64 {
            self.entries.iter().fold(0, |a, (k, v)| a ^ codec::fnv1a(k.as_bytes()) ^ codec::fnv1a(v.as_bytes()))
        }
        fn verify(&self) -> Result<(), Error> {
            let found = self.compute();
            if found == self.checksum { Ok(()) } else { Err(Error::Corrupt { expected: self.checksum, found }) }
        }
    }
}

// ---- src/ext.rs ----
mod ext {
    use crate::Db;

    mod private { pub trait Sealed {} }          // `private` is unreachable from outside the crate
    impl private::Sealed for Db {}

    /// Extension methods. Sealed: only this crate can implement it,
    /// so adding a method later is not a breaking change.
    pub trait DbExt: private::Sealed {
        fn get_or<'a>(&'a self, k: &str, default: &'a str) -> &'a str;
        fn count(&self) -> usize;
    }
    impl DbExt for Db {
        fn get_or<'a>(&'a self, k: &str, default: &'a str) -> &'a str { self.get(k).unwrap_or(default) }
        fn count(&self) -> usize { self.len() }
    }
}

// ---- src/lib.rs: the facade. The `mod` lines above are `mod codec;` etc. in a real crate ----
pub use db::Db;
pub use error::Error;
pub use ext::DbExt;

pub mod prelude {
    //! The names almost every user wants, in one glob.
    pub use crate::{Db, DbExt, Error};
}

// ---- src/main.rs (a user of the library; `mod app` stands in for the separate crate) ----
mod app {
use crate::prelude::*;

pub fn run() {
    let mut db = Db::new();
    db.put("lang", "rust");
    println!("{} {} {}", db.get_or("lang", "?"), db.get_or("x", "?"), db.count());
    match db.get("x") {
        Err(Error::NotFound(k)) => println!("missing {k}"),
        Err(e) => println!("other: {e}"), // required wildcard for #[non_exhaustive] across crates
        Ok(_) => unreachable!(),
    }
}
}

fn main() { app::run(); }
```

Decisions worth noticing:

- The module tree is an implementation detail. Users write `my_kv::Db`, not `my_kv::db::Db`, so you may split or merge files freely.
- `pub(crate)` is the workhorse: "shared inside the crate, invisible outside". Prefer it over `pub` inside private modules, because it documents intent and lets the `unreachable_pub` lint catch accidents.
- Fields stay private and construction goes through `new`/builders ([05](05-builder-and-typestate-builder.md)); the checksum can never disagree with the entries.
- `main.rs` is a thin shell. All logic lives in `lib.rs` so it is testable, documentable and reusable.

The `lib.rs`/`main.rs` split, in Cargo terms: a package with both files gets a library crate and a binary crate of the same name, and the binary depends on the library like any other client. It therefore sees only the public API, which is exactly the check you want.

Examples in doc comments are compiled and run by `cargo test` as if they were an external user, so they double as a semver tripwire:

````rust
/// Counts the entries.
///
/// ```
/// use my_kv::prelude::*;
/// let mut db = Db::new();
/// db.put("a", "1");
/// assert_eq!(db.count(), 1);
/// ```
pub fn documented() {}

fn main() { documented(); }
````

If a refactor makes that snippet stop compiling, a user's code would have stopped compiling too.

## Why this works in Rust

- **Privacy is module-based, and default-private.** An item is visible in its defining module and its descendants. `pub` widens it, `pub(crate)`, `pub(super)` and `pub(in path)` widen it by exact amounts. Child modules can see their parents' private items, never the reverse.
- **Visibility and reachability are separate.** `pub trait Sealed` inside a private module is "pub" but cannot be named outside the crate, which is the whole sealed-trait trick: a public trait can mention it as a supertrait, but nobody else can implement the supertrait.
- **`pub use` decouples path from definition.** The facade path is the contract; the definition path is a refactoring detail, and rustdoc shows the re-exported item at its facade path.
- **`#[non_exhaustive]` is enforced at crate boundaries.** Outside the defining crate, an exhaustive `match` on the enum (error[E0004], `_` not covered) or a struct literal on a `#[non_exhaustive]` struct is a compile error. Inside the crate it is ignored, so you keep exhaustiveness checking in your own code.
- **Cargo's package layout gives you two crates for free.** `src/lib.rs` and `src/main.rs` in one package link as a library and a binary, and integration tests in `tests/` are further clients that see only `pub` items.

Visibility, summarized:

```rust
mod outer {
    pub mod inner {
        pub fn everyone() {}
        pub(crate) fn this_crate() {}
        pub(super) fn parent_only() {}
        pub(in crate::outer) fn same_as_super() {}
        fn private() {}
    }
    pub fn call() {
        inner::everyone();
        inner::this_crate();
        inner::parent_only();
        inner::same_as_super();
    }
}

fn main() {
    outer::call();
    outer::inner::everyone();
    outer::inner::this_crate();
    // outer::inner::parent_only();   // error[E0603]: private to `outer`
}
```

## Variants and trade-offs

| Tool | Restricts | Cost to you | Cost to users |
|---|---|---|---|
| private fields + constructor | construction and mutation | write `new`/getters | no struct literals, no field patterns |
| `pub(crate)` | who can call | none | none |
| facade `pub use` | the path names | keep re-exports in sync | none (stable paths) |
| sealed trait | who can implement | one hidden module | cannot add their own impls |
| `#[non_exhaustive]` enum | who can match exhaustively | none | must write a wildcard arm |
| `#[non_exhaustive]` struct | who can build by literal | provide constructor | no struct literal, `..` required in patterns |
| prelude | import noise | must curate carefully | glob imports may clash with their names |

Choosing:

- **Closed, growing set of errors or kinds**: `#[non_exhaustive]` enum. If you promise that the set is complete (like `Option`), leave it exhaustive.
- **Trait users should *call* but not implement** (extension traits, marker traits, trait you will extend): seal it. If users must implement it (like `Iterator`), it must be open, and adding a required method is a breaking change; give new methods default bodies.
- **Plain data you want users to build with literals** (a point, a color): leave fields `pub` and the type exhaustive, and accept that it is frozen.
- **Prelude**: only for names used in nearly every program. A prelude with 30 items is just a namespace dump. Names added to a prelude later can clash with users' own names, so grow it as carefully as any `pub` item.
- **Workspace split**: when the "internals" need to be shared with another crate but not published to end users, a separate `-core` crate is cleaner than `pub #[doc(hidden)]`.

Semver hazards, with a demonstration of the first one. Adding a private field to a struct that had only public fields breaks literals:

```rust,compile_fail E0451
mod v2 {
    pub struct Point { pub x: i32, pub y: i32, z: i32 } // v1 had no `z`
}

fn main() {
    let p = v2::Point { x: 1, y: 2, z: 3 }; // error[E0451]: field `z` is private
    let _ = p;
}
```

User code that wrote `Point { x: 1, y: 2 }` against v1 now fails too ("cannot construct `Point` with struct literal syntax due to private fields", or E0451 if it names `z`). Either way, code that compiled before does not. A list of changes that are breaking, and the ones that are not:

```text
Breaking (major):                              Fine (minor):
- remove or rename a pub item or re-export     - add a new pub item
- add a variant to an exhaustive enum          - add a variant to a #[non_exhaustive] enum
- add a field to an exhaustive struct          - add a private field to a struct that already had one
- add a required method to an open trait       - add a defaulted method to an open trait*
- add #[non_exhaustive] to an existing type
- change a function signature or bound         - loosen a bound; add a defaulted generic parameter
- add an auto-trait-removing field (!Send)     - add a new inherent method*
(* may still break glob-import or method-resolution ambiguities; tools such as cargo-semver-checks catch many cases)
```

## Seen in the standard library

```rust
use std::collections::HashMap;
use std::io::{self, ErrorKind};

fn describe(e: &io::Error) -> &'static str {
    match e.kind() {
        ErrorKind::NotFound => "not found",
        ErrorKind::PermissionDenied => "denied",
        _ => "other", // ErrorKind is #[non_exhaustive]: this arm is mandatory for us
    }
}

fn main() {
    // Facade: HashMap lives in std::collections::hash_map but is re-exported one level up.
    let m: HashMap<u8, u8> = HashMap::new();
    let n: std::collections::hash_map::HashMap<u8, u8> = m.clone();
    println!("{}", m == n);

    let e = std::fs::read("/definitely/not/here").unwrap_err();
    println!("{}", describe(&e));

    // Prelude: Vec, Option, String, ToString, Iterator... are in scope with no `use`.
    let v: Vec<String> = Some(1).into_iter().map(|n| n.to_string()).collect();
    println!("{v:?}");
}
```

- `std::io::ErrorKind` is `#[non_exhaustive]` so new OS error kinds can be added in minor releases.
- `std::collections::HashMap` is defined in `hash_map` and re-exported: a facade over a private-ish layout.
- `std::prelude::rust_2024` is a prelude chosen per edition, and `std::io::prelude` is an opt-in prelude (`Read`, `Write`, `BufRead`, `Seek`).
- `std::slice::SliceIndex` is sealed: implementing it in your own crate fails with the error below, so std can add methods freely.

```text
error: trait cannot be implemented outside `core`
```

## Apply it

1. In [project 06](../projects/06-tomlite.md), move the lexer, the span type and the parser into private modules and expose only `parse`, `Value` and `ParseError` from `lib.rs`. *Self-check*: after the move, can you rename `lexer.rs` without touching a single test in `tests/`?
2. In [project 14](../projects/14-plugin-bus.md), decide which traits plugin authors must implement (open) and which they only call (seal them). *Self-check*: which new method could you now add to the sealed trait without a major version bump, and why not to `Plugin`?
3. In [project 26](../projects/26-unitsafe.md), seal the dimension marker trait and mark the error enum `#[non_exhaustive]`. Write an integration test in `tests/` that implements the marker. *Self-check*: the compiler reports E0277 (the supertrait `Sealed` is not satisfied); why does the same impl inside `src/` succeed?
4. In [project 29](../projects/29-lsmlite.md), keep `Db` as the only public type, make the SSTable and WAL `pub(crate)`, and add a doc-tested example on `Db::open`. *Self-check*: which of your internal refactors would now have broken a doc test, and was that breakage something users would also have felt?

## Checklist

- Could this item be private or `pub(crate)`, and what concrete user need makes it `pub`?
- Does the public path describe the API (facade) or my file layout?
- Do any `pub` fields allow a caller to break an invariant?
- Might this enum or error type gain variants? Is it `#[non_exhaustive]`, and do my own matches still use the exhaustive checking inside the crate?
- Should downstream crates implement this trait? If not, is it sealed?
- Is `main.rs` thin enough that everything important is reachable through `lib.rs` and tested as a client?
- Does every public function have a doc example that `cargo test` runs?
- Would `cargo semver-checks` or a diff of the public API flag my next change?
