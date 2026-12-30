# Project 30 — `gitlet`: a content-addressed version control system with its own SHA-1

Build a miniature Git: your own **SHA-1** from the specification, a content-addressed **object store** (blob, tree, commit), a binary **index**, and the commands `init`, `add`, `commit`, `log`, `branch`, `checkout`, `diff`, plus plumbing (`hash-object`, `cat-file`, `ls-tree`, `merge-base`). Objects are stored *uncompressed*, but the bytes you hash are identical to real Git's, so you can use the real `git` binary as an oracle: `gitlet hash-object f` must equal `git hash-object f`.

Why this is a good vehicle: a VCS is bytes all the way down. You will do `u32` wrapping arithmetic and rotation, define newtypes for 20-byte hashes with `Display`/`FromStr`, confront the fact that **file names are not `String`s**, build deterministic trees from `BTreeMap`, design an error type that carries *which path failed*, model object kinds with a trait, walk a DAG with BFS, and test a CLI end to end through `std::process::Command`.

**Difficulty:** ★★★★☆  **Estimated time:** 22–30 hours over 2–3 weeks  **Std only.** Unix (macOS/Linux): Lab 3 uses `std::os::unix`.

**Prerequisites:** [01 basics](../modules/01-basics/README.md), [02 ownership and borrowing](../modules/02-ownership-borrowing/README.md), [03 structs, enums, patterns](../modules/03-structs-enums-patterns/README.md), [04 errors, modules, testing](../modules/04-errors-modules-testing/README.md), [05 collections, iterators](../modules/05-collections-iterators-closures/README.md), [06 traits, generics](../modules/06-traits-generics/README.md). Module [14 idioms and API design](../modules/14-idioms-api-design/README.md) pairs well with M1 and M8.

---

## What you will learn

| Rust concept | Where it bites in this project | Question you must answer afterward |
|---|---|---|
| Integer types, wrapping arithmetic, rotate | SHA-1's round function is `u32` math mod 2^32 | What does `+` do on overflow in debug vs release, and which method states your *intent*? |
| Newtypes and the orphan rule | `Hash([u8; 20])` with `Display`, `FromStr`, `Debug` | Why can you not `impl Display for [u8; 20]`, and what does a newtype cost at runtime? |
| `Path`, `PathBuf`, `OsStr` | Names on disk can be non-UTF-8 | Why does `Path` exist separately from `str`, and when is `to_string_lossy` a bug? |
| Owned vs borrowed pairs | `PathBuf`/`&Path`, `Vec<u8>`/`&[u8]` | Why can you return `PathBuf` but not `&Path` built in the function? |
| Error design and context | `fs` errors lack the path; `?` only converts | What information must an error carry for a user to fix it, and where does `From` lose it? |
| Traits for polymorphism | `trait Object` implemented by `Blob`, `Tree`, `Commit` | When is a trait better than an enum here, and what would an enum make easier? |
| `BTreeMap` and determinism | Tree hashes depend on entry *order* | Why would `HashMap` give a different commit id on every run? |
| Enums for CLI | `enum Command { Add{..}, Commit{..}, .. }` parsed by hand | How do exhaustive matches turn "forgot a subcommand" into a compile error? |
| Integration testing | `Command::new(env!("CARGO_BIN_EXE_gitlet"))` in `tests/` | Where does Cargo set that variable, and why must tests use a temp working directory? |
| Graph traversal in Rust | BFS over commits with `VecDeque` and `HashSet<Hash>` | Why does `Hash` need `Eq + Hash` derives to be a key, and what does that require of `[u8; 20]`? |

---

## Ground rules

1. **No `crates`** — no `sha1`, `hex`, `flate2`, `clap`, `anyhow`, `walkdir`. Std only.
2. **No `unwrap`/`expect` outside tests and `main`'s final error printing.** No `as` casts between integer widths without a comment stating why truncation is impossible or intended; prefer `u32::try_from`/`from_be_bytes`.
3. **No `to_string_lossy()` / `to_str().unwrap()` on a path you will later *open* or *hash*.** Lossy conversion is allowed only for messages shown to a human.
4. **No `clone()` on `PathBuf`/`Vec<u8>` until a comment names the borrow rejected.**
5. **No `HashMap` for anything that is serialized or hashed.** Only `BTreeMap`/sorted `Vec`.
6. `cargo clippy --all-targets -- -D warnings` clean.

**Forbidden shortcuts (and why):**

- Shelling out to `git` or `shasum` *in the library or binary*. (Using real `git` in an *optional test oracle* is encouraged.)
- `std::hash::Hash`/`DefaultHasher` as "the hash function": it is neither cryptographic nor stable across releases.
- `format!("{:x}", byte)` in a loop to hex-encode without padding: `{:x}` of `5u8` is `5`, not `05`. Write the nibble table yourself in M1 (and write the test that catches the bug).
- `fs::read_to_string` for file content: contents are bytes. Use `fs::read`.
- `std::path::Path::to_str()` to build tree entry names: use `as_bytes()` via `std::os::unix::ffi::OsStrExt`.
- Parsing the index with `lines()`/`split(' ')`: your index is binary and may contain newlines in paths.

---

## Concept labs (do these BEFORE the milestone that needs them)

### Lab 1 — before M1: 32-bit arithmetic with intent

```rust
// check: ok
fn main() {
    let x: u32 = 0x8000_0001;
    println!("{:08x} {:08x} {:08x}", x.rotate_left(1), x.wrapping_add(x), x >> 31);
    println!("{:08x}", (x as i32) >> 31);
    let y = std::hint::black_box(u32::MAX);
    println!("{:?} {:?}", y.checked_add(1), y.overflowing_add(1));
}
```

**Predict** all three lines. **Run it.** Then replace `y.checked_add(1)…` with `y + 1` and run in debug and `--release`; record both. **Explain:** `>>` on an unsigned type is a *logical* shift (zero fill); on a signed type it is arithmetic (sign fill). SHA-1 needs `u32` and rotate; which of `wrapping_add`, `checked_add`, `overflowing_add` expresses "this is modular arithmetic by design"?

### Lab 2 — before M1: you cannot implement `Display` for an array

```rust
// check: E0117
use std::fmt;
impl fmt::Display for [u8; 20] {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self {
            write!(f, "{:02x}", b)?;
        }
        Ok(())
    }
}
fn main() {}
```

**Predict:** code and the *rule* the compiler's note points you to. **Run it.** Fix it **two ways**: (a) an *owning* newtype `struct Hash([u8; 20])`; (b) a *borrowing* adapter `struct Hex<'a>(&'a [u8])` or a free function. **Explain:** orphan rule (at least one of trait/type must be local). For each fix, state what `size_of` is and whether a copy happens when you call `format!("{}", …)`. Why does `{:02x}` zero-pad where `{:x}` did not?

### Lab 3 — before M4: a file name that is not a `String`

```rust
// check: ok
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
fn main() {
    let name = OsStr::from_bytes(b"caf\xe9.txt");
    println!("{:?}", name.to_str());
    println!("{}", name.to_string_lossy());
    let owned: OsString = name.to_os_string();
    println!("{:?}", owned.into_vec());
    println!("{}", String::from_utf8(b"caf\xe9".to_vec()).is_err());
}
```

**Predict** four lines (which one contains `U+FFFD`?). **Run it.** Then try to create such a file on disk with a tiny Rust program using `File::create(name)`. **Platform trap:** on Linux (ext4/tmpfs) this works, and you can confirm `ls` shows it and `fs::read_dir` returns it. On **macOS, APFS rejects non-UTF-8 names** and `File::create` fails with `EILSEQ` (`Illegal byte sequence`, os error 92), so record what you get. Your non-UTF-8 test must then detect that error and skip with an `eprintln!` (or run on Linux/CI); the byte-level logic can still be unit-tested on in-memory names such as `OsStr::from_bytes(b"caf\xe9.txt")`. **Explain:** on Unix a path is a sequence of bytes with no `/` or NUL; `OsStr` models that. If you stored `to_string_lossy()` in a tree entry, two *different* files could collapse to the same name. Which of your tests would detect that?

### Lab 4 — before M4: returning a path

```rust
// check: E0515
use std::path::{Path, PathBuf};
fn object_path(hex: &str) -> &Path {
    let p: PathBuf = PathBuf::from(".gitlet/objects").join(&hex[..2]);
    p.as_path()
}
fn main() {}
```

**Predict** the error code and *what the borrow points into*. **Run it.** Fix it **two ways**: change the return type; or change who owns the buffer (an out-parameter `&mut PathBuf`). **Explain:** a `&Path` is a view; the owner must outlive the view. Note also `&hex[..2]` can panic on non-ASCII input — what does your `Hash`'s `FromStr` guarantee, so the slice is safe?

### Lab 5 — before M3: `?` converts, it does not annotate

```rust
// check: E0277
use std::{fs, path::Path};
#[derive(Debug)]
enum GitletError {
    NotARepo,
}
fn read_head(p: &Path) -> Result<Vec<u8>, GitletError> {
    let bytes = fs::read(p)?;
    Ok(bytes)
}
fn main() {}
```

**Predict:** error code and which `From` impl is missing. **Run it.** Fix it **two ways**: `impl From<std::io::Error> for GitletError`, and `map_err` constructing `GitletError::Io { path, source }`. **Explain:** run the program on a missing file under each fix and compare messages. Which fix tells the user *which file*? Which one is shorter at 40 call sites, and what does that say about when `From` is the right tool?

---

## Requirements

**R1 — SHA-1.** `sha1::digest(&[u8]) -> [u8; 20]` plus an incremental `Sha1 { new, update(&mut self, &[u8]), finish(self) -> [u8; 20] }`. Test vectors (all must pass):

| Input | SHA-1 |
|---|---|
| `""` | `da39a3ee5e6b4b0d3255bfef95601890afd80709` |
| `"abc"` | `a9993e364706816aba3e25717850c26c9cd0d89d` |
| `"The quick brown fox jumps over the lazy dog"` | `2fd4e1c67a2d28fced849ee1bb76e7391b93eb12` |
| `"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"` | `84983e441c3bd26ebaae4aa1f95129e5e54670f1` |
| one million `a` | `34aa973cd4c4daa4f61eeb2bdbad27316534016f` |

Also: feeding the same data in chunks of every size 1..=130 gives identical digests (padding boundaries at 55, 56, 63, 64, 65 bytes are where bugs live).

**R2 — `Hash`.** `#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)] struct Hash([u8; 20])` with `Display` (40 lowercase hex), `Debug` (short form `Hash(a9993e3…)`), `FromStr` (`Err(ParseHashError)` for wrong length or non-hex; accepts uppercase; never panics), `Hash::as_bytes`, `Hash::to_path_parts() -> (String, String)` for the fan-out (`ab`, `cdef…`).

**R3 — Object format (identical to Git's pre-compression bytes).** Stored bytes = `<kind> <len>\0<body>`; id = SHA-1 of those bytes.
- blob body = file bytes.
- tree body = entries sorted as Git sorts them, each `<mode-octal-ascii> <name-bytes>\0<20 raw hash bytes>`; modes `100644` (file), `100755` (executable), `40000` (tree — note: no leading zero). **Sorting trap:** Git compares names as if directory names had a trailing `/`.
- commit body = `tree <hex>\n` + zero or more `parent <hex>\n` + `author Name <email> <unix-ts> <tz>\n` (e.g. `author T <t@x> 1700000000 +0000`) + `committer …\n` (same shape) + `\n` + message. The stored message ends with exactly one `\n` (`git commit-tree -m first` stores `first\n`; add it yourself if the user's `-m` text lacks one).
Objects are written to `.gitlet/objects/ab/cdef…` **uncompressed**, via a temp file in the same directory + `rename` (atomic, idempotent: writing an existing object is a no-op).

**R4 — Repository layout.** `.gitlet/{HEAD, index, objects/, refs/heads/<name>}`. `HEAD` is `ref: refs/heads/main\n` or a bare 40-hex id (detached). Ref names are validated: no `..`, no leading `/`, no NUL, no empty component, no trailing `.lock`.

**R5 — Index.** Binary file: magic `GLIT1\n`; then entries sorted by path bytes, each `path_len: u32 BE, path bytes, mode: u32 BE, hash: [u8; 20]`; then a trailer: SHA-1 of everything before. Loading verifies the trailer and returns `Corruption { file, reason }` on mismatch. Paths are repo-relative, `/`-separated byte strings.

**R6 — Commands.**
```text
gitlet init
gitlet add <path>...                 # files or directories (recursive), skips .gitlet, updates/removes entries
gitlet commit -m <msg>               # refuses if nothing changed; author from GITLET_AUTHOR_NAME / _EMAIL, time from GITLET_DATE (unix secs) or the clock
gitlet log [<rev>]                   # newest first, follows first parent; prints "commit <hex>\nAuthor: …\nDate: …\n\n    msg\n"
gitlet branch [<name>]               # list (current marked *) or create at HEAD
gitlet checkout <branch|hex>         # updates index + working tree; refuses to clobber untracked/modified files
gitlet diff [<rev1> [<rev2>]]        # worktree vs index | index vs rev | rev vs rev; unified diff, 3 lines of context
gitlet status                        # staged / modified / untracked
gitlet hash-object [-w] <file>       gitlet cat-file (-p|-t|-s) <hex>
gitlet ls-tree <hex>                 gitlet merge-base <rev1> <rev2>
```
`<rev>` is a branch name, `HEAD`, a full hex id, or a unique hex prefix ≥ 4 chars (ambiguous prefix is an error that lists candidates).

**R7 — Diff.** Line-based, LCS (dynamic programming) producing hunks in unified format with `@@ -a,b +c,d @@` headers. Match Git's header rule: a count of exactly `1` is omitted (`@@ -1 +1 @@`, not `@@ -1,1 +1,1 @@`), and an empty side is `0,0` (`@@ -0,0 +1 @@` when diffing an empty file against a one-line file). Where several minimal edit scripts exist, Git (Myers) and a DP-LCS may pick different ones, so compare against `git diff --no-index` only on pairs whose minimal script is unique. Handles: empty files, no trailing newline (`\ No newline at end of file`), identical files (no output), binary (contains NUL → `Binary files differ`). Memory: the DP table for two 5 000-line files must not exceed ~100 MB (see Implementation guidance).

**R8 — Merge base.** `merge_base(a, b) -> Result<Option<Hash>, Error>`: all common ancestors (a commit counts as its own ancestor, so if `a` is an ancestor of `b` the answer is `a`), minus those that are ancestors of another common ancestor. One left → return it. None → `Ok(None)`. More than one (criss-cross) → `Err(Error::AmbiguousMergeBase(Vec<Hash>))`. Required test DAGs: linear, simple fork, merge diamond, criss-cross, disjoint histories, `a` an ancestor of `b`.

**R9 — Oracle tests.** If `git` is on `PATH` (check at runtime; `eprintln!` and return early otherwise): `hash-object` agrees with `git hash-object --no-filters` (run in a directory outside any repo, or with `--no-filters`, so `.gitattributes`/autocrlf cannot rewrite the input) on 30 generated files (empty, 1-byte, 55/56/63/64 byte, binary with NULs, 1 MB); a tree built from a fixed directory (a directory `a` plus files `a.b` and `a0`: their order differs with and without the trailing-`/` rule) has the same id as `git write-tree` over the same files; a commit with fixed env produces the same id as `git commit-tree`.

**R10 — Errors.** `enum Error` includes `Io { path: PathBuf, source: io::Error }`, `NotARepository`, `Corruption { file: PathBuf, reason: String }`, `BadRev(String)`, `AmbiguousRev(String, Vec<Hash>)`, `DirtyWorktree(Vec<PathBuf>)`, `AmbiguousMergeBase(Vec<Hash>)`, `InvalidRefName(String)`. `main` prints `gitlet: <message>` to stderr and exits **1** for user errors, **2** for corruption/I-O.

**Example**
```text
$ gitlet init && echo hi > a.txt && gitlet add a.txt && gitlet commit -m first
[main (root-commit) <short-id>] first
$ gitlet hash-object a.txt        # "hi\n" as a Git blob
45b983be36b73c0788dc9cbcb76cbb80fc7bb057
```

---

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `Hash` newtype + hex + SHA-1 | R1 table and chunking test; R2 parse errors; `hash-object` works |
| M2 | Object trait; blob/tree/commit encode+decode | round-trip tests; hand-computed tiny tree matches `git hash-object -t tree` (via R9) |
| M3 | Object store + error type with paths | atomic write, idempotent write, corrupted-object detection on read (hash re-verified) |
| M4 | Index + `add` (files, dirs, non-UTF-8 names) | binary index round-trip; trailer checksum; Lab 3 file survives add→commit→checkout (Linux; on macOS test with in-memory names, see Lab 3) |
| M5 | `commit`, refs, HEAD, `log`, `branch` | R4 validation tests; log order and root-commit message |
| M6 | `checkout` with safety | refuses to overwrite modified files; detached HEAD works; removes files that vanish in target |
| M7 | `diff` | R7 cases; output for a fixed pair matches `git diff --no-index` modulo header lines |
| M8 | `merge-base`, prefix resolution, oracle tests, CLI polish | R8 DAG tests, R9 passing when git is available, exit codes tested |

*Rough effort per milestone:* M1 4h, M2 3h, M3 2h, M4 4h, M5 2h, M6 3h, M7 4h, M8 4h (about 26 h).

**Think first / Checkpoint:**

- **M1.** *Think first:* What are the state variables of an incremental SHA-1 (hint: five `u32`s, a 64-byte buffer, a length)? Which of them are `Copy`? What does `finish(self)` taking `self` by value prevent? *Checkpoint:* why is `w[i] = (w[i-3]^w[i-8]^w[i-14]^w[i-16]).rotate_left(1)` safe from overflow without `wrapping_*`?
- **M2.** *Think first:* Sketch `trait Object { fn kind(&self) -> Kind; fn body(&self) -> Vec<u8>; fn parse(body: &[u8]) -> Result<Self, Error> where Self: Sized; }`. Can you make `Box<dyn Object>` from it? Which method breaks object safety and how do you rescue it? Would an `enum AnyObject` be simpler? *Checkpoint:* where did you land and what did it cost?
- **M3.** *Think first:* List the failure modes of "write object": exists, no permission, disk full, crash mid-write, two processes. Which are handled by temp+rename? *Checkpoint:* after reading an object, how do you know it is not corrupt, and who pays that cost?
- **M4.** *Think first:* What is a tree entry's name type? Who owns the bytes — the index entry, the tree, or both? How do you turn a flat sorted index into nested trees (draw the recursion for `a/b/c`, `a/d`, `e`)? *Checkpoint:* why does `BTreeMap<Vec<u8>, _>` sort `a-b` before `a/b` and does Git agree?
- **M5.** *Think first:* What are the legal states of `HEAD` and how does your type make illegal ones unrepresentable (`enum Head { Branch(String), Detached(Hash) }`)? *Checkpoint:* what happens to a ref file if the process dies mid-update, and what did you do about it?
- **M6.** *Think first:* Define "safe to overwrite" for each path in `{only in current, only in target, in both same, in both different}` crossed with `{clean, modified, untracked}`. Write the 12-cell table in `DESIGN.md` before the code. *Checkpoint:* show a case where your check fails closed.
- **M7.** *Think first:* What is the memory of an `n×m` LCS table with `Vec<Vec<u32>>` vs one flat `Vec<u32>`? What is the trick that reduces it (hint: common prefix/suffix trimming) and when does it not help? *Checkpoint:* explain the hunk header arithmetic for a one-line change at line 1 of a 1-line file.
- **M8.** *Think first:* BFS from `a` building `HashSet<Hash>`; what is the type of the queue; what do you do when a parent object is missing (a shallow history)? *Checkpoint:* why is "first common commit BFS meets" not always a *best* common ancestor?

---

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs        pub mod …; pub use error::Error
src/sha1.rs       pub struct Sha1;  pub fn digest(data: &[u8]) -> [u8; 20]
src/hash.rs       pub struct Hash([u8; 20]);  impl FromStr/Display/Debug
src/object.rs     pub enum Kind { Blob, Tree, Commit };  pub trait Object;  Blob, Tree, Commit
src/store.rs      pub struct Store { root: PathBuf };  read/write/exists
src/index.rs      pub struct Index { entries: BTreeMap<Vec<u8>, Entry> }
src/repo.rs       pub struct Repo;  open/init/head/refs
src/diff.rs       pub fn lcs_diff<'a>(a: &[&'a [u8]], b: &[&'a [u8]]) -> Vec<Edit>
src/graph.rs      pub fn merge_base(store: &Store, a: Hash, b: Hash) -> Result<Option<Hash>, Error>
src/cli.rs        pub enum Cmd;  pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Cmd, Error>
src/main.rs       fn main() -> ExitCode
tests/cli.rs      integration tests using env!("CARGO_BIN_EXE_gitlet")
```
```rust
pub trait Object { const KIND: Kind; fn encode_body(&self, out: &mut Vec<u8>); fn decode_body(body: &[u8]) -> Result<Self, DecodeError> where Self: Sized; }
pub enum Cmd { Init, Add { paths: Vec<PathBuf> }, Commit { message: String }, Log { rev: Option<String> }, Branch { name: Option<String> }, Checkout { target: String }, Diff { revs: Vec<String> } /* … */ }
```
Parse arguments from `std::env::args_os()`, **not** `args()` — the latter panics on non-UTF-8 arguments. Where does `commit -m` need a `String` and where must `add <path>` stay an `OsString`?

### Decisions you must make and justify in `DESIGN.md`

- **Trait with associated `KIND` const vs `dyn Object` vs `enum AnyObject`.** Associated consts make the trait *not* object safe; an enum is closed (fine — the set of Git object kinds is closed). Decide, then show what adding a fourth kind (a tag) costs in each.
- **SHA-1 as a state machine:** one struct with `update`/`finish`, or a pure function over a padded copy of the input? Memory for a 1 GB blob differs enormously; what does the streaming one require of the *caller* (`Read` loop)?
- **Whole-file vs streaming reads** for `hash-object` (R9 has a 1 MB file; the principle matters for 10 GB).
- **Error context strategy:** constructor helpers like `Error::io(path)` returning a closure for `map_err`, vs a trait `ResultExt::at(path)`. Compare ergonomics at call sites; note that an extension trait is a pattern from module 14.
- **Where do you normalize paths?** (`./a//b`, `..` escaping the repo, symlinks.) Decide the policy for symlinks (store as mode `120000` with target as blob? refuse?) and test it.
- **How the diff stores lines:** `Vec<&[u8]>` borrowed from the file buffers (zero-copy, lifetime tied to the buffers) vs `Vec<Vec<u8>>`. What does the borrow checker require you to keep alive?

### Compiler errors you WILL hit

- **E0117 orphan rule** (Lab 2). The compiler protects you from two crates implementing the same trait for the same foreign type.
- **E0277 `?` couldn't convert** (Lab 5), also **E0277 the trait `Hash`/`Eq` is not implemented** when you use `[u8; 20]` wrappers as `HashSet` keys without deriving all of `PartialEq, Eq, Hash`.
- **E0515 returns a reference to a local** (Lab 4). Same family: **E0597 borrowed value does not live long enough** when a `Vec<&[u8]>` of lines outlives the `Vec<u8>` file buffer they point into. Shape: declare the owner *before* the borrower, or restructure so one function owns both.
- **E0382 use of moved value** when a `Hash`-sized thing is moved: `[u8; 20]` is `Copy`, but a newtype is not unless you derive `Copy`. If you forget, the compiler's complaint tells you precisely why newtypes lose traits.
- **E0599 no method `as_bytes` found for `&OsStr`** — the unix extension trait is not in scope. Shape: `use std::os::unix::ffi::OsStrExt;`. Then ask: what would you do on Windows (`encode_wide`) and is it OK that this project is Unix-only? Document it.
- **E0308 mismatched types `&Vec<u8>` vs `&[u8]`** when the mismatch sits *inside* a type constructor or a generic (`Option<&Vec<u8>>` where `Option<&[u8]>` is expected): deref coercion applies at coercion sites such as plain `&Vec<u8>` → `&[u8]` arguments, not inside `Option<_>`/generics. Shape: take `&[u8]` in signatures; convert with `.as_deref()` or `v.as_slice()`.
- **E0502 cannot borrow `entries` as mutable because it is also borrowed as immutable** while iterating the index and removing entries (E0505 is the sibling you get if you *move* the map while an iterator borrows it). Shape: collect keys first, or build the *new* map from the old in one pass.

### Hints

<details><summary>Hint 1 (nudge): SHA-1 has exactly four moving parts</summary>
Padding (append `0x80`, zeros, then the bit length as `u64` big-endian so the total is a multiple of 64), message schedule (16 words from the block via `u32::from_be_bytes`, extended to 80), the 80-round loop with four phases (choose / parity / majority / parity) each with its own constant, and adding the working variables back into the state with wrapping addition. Test each part separately: padding on lengths 0, 55, 56, 64 first.
</details>

<details><summary>Hint 2 (concept): from slice to word without indexing arithmetic</summary>
`chunk.chunks_exact(4)` yields `&[u8]`; converting to `[u8; 4]` is `<[u8; 4]>::try_from(slice)` — a `Result` because the length is checked at runtime. Why is that conversion infallible here, and how do you tell the compiler so without `unwrap`? (Compare `slice::as_chunks::<4>()`, which returns `(&[[u8; 4]], &[u8])` and so needs no fallible conversion at all, with `chunks_exact` plus a `match` that returns an `Err` that can never happen. Which do you prefer and why?)
</details>

<details><summary>Hint 3 (concept): building nested trees from a flat index</summary>
Define a private recursive type: `enum Node { File { mode: u32, hash: Hash }, Dir(BTreeMap<Vec<u8>, Node>) }`. No `Box` appears — find out why `BTreeMap` already provides the indirection that E0072 demanded in other projects. Insert each index path by splitting on `/` (bytes: `split(|b| *b == b'/')`). Then write trees bottom-up: a function that returns the `Hash` of a directory after writing all its children first.
</details>

<details><summary>Hint 4 (concept): the tree-sort trap</summary>
Build a sort key per entry: the name bytes, plus `b'/'` appended when the entry is a directory. Sort by that key, but *serialize* the plain name. `BTreeMap<Vec<u8>, _>` keyed by the plain name will be wrong for a directory `a` next to files `a.b` and `a0` (find out which order Git uses and why). Your R9 test will tell you.
</details>

<details><summary>Hint 5 (shape): LCS with bounded memory</summary>
Trim the common prefix and suffix first (often shrinks the problem by 99%). For the middle, one flat `Vec<u32>` of `(n+1)*(m+1)` cells indexed `i*(m+1)+j`; fill from the end so a forward walk reconstructs the edit script without reversing. Convert the edit script to hunks by grouping changes with ≤ 6 unchanged lines between them (3 context each side).
</details>

<details><summary>Hint 6 (shape): CLI integration test</summary>
In `tests/cli.rs` create a unique temp dir, run `Command::new(env!("CARGO_BIN_EXE_gitlet")).current_dir(&dir).args([...]).env("GITLET_DATE", "1700000000").env("GITLET_AUTHOR_NAME","T").env("GITLET_AUTHOR_EMAIL","t@x").output()`, and assert on `status.code()`, `stdout`, `stderr`. Add a helper `fn gl(dir: &Path, args: &[&str]) -> Output`. Make the same commit twice in two directories and assert the commit ids are equal (determinism = no `HashMap`, no wall clock, no pid in the data).
</details>

---

## Acceptance criteria

- `cargo test` green: R1 vectors, chunked-update test, Hash parse/format round trips (including uppercase input, 39/41 chars, `g`-containing input), object encode/decode, store atomicity (leftover temp files are ignored and cleaned), index checksum corruption, merge-base DAGs (R8), diff cases (R7), and CLI tests for every command in R6.
- **Determinism test:** two repos built by the same script with fixed env produce the same HEAD commit id, and rebuilding with files `add`ed in a different order produces the same id.
- **Non-UTF-8 test:** (on filesystems that allow it: Linux yes, macOS/APFS **no**, where `File::create` fails with `EILSEQ`; skip cleanly there and cover the in-memory name path through unit tests of the tree/index encoders instead) a file named with bytes `caf\xe9.txt` survives `add`, `commit`, `checkout` to another branch and back, and appears byte-exact in `ls-tree`.
- **Oracle tests (R9)** pass on a machine with `git` installed and skip cleanly otherwise.
- **No panics on malformed input:** truncated/garbled object files, index files, HEAD, refs — fuzz 2 000 mutated files with an LCG and assert every outcome is `Ok` or a typed `Error`.
- `cargo clippy --all-targets -- -D warnings` clean; any `unsafe` (there should be none) has `// SAFETY:`.
- Performance sanity (record in `DESIGN.md`): hashing a 200 MB file in release mode; report MB/s and compare with `shasum -a 1`. Find your biggest gap with the profiler in [module 13](../modules/13-performance-engineering/README.md) and fix *one* thing (e.g. avoid per-block allocation, process 64-byte blocks straight from the input slice).

---

## Reflection (write in DESIGN.md)

1. Why is `Hash` a newtype around `[u8; 20]` and not a type alias? List three things the newtype gives you that an alias would not.
2. In debug mode `a + b` on `u32` panics on overflow and in release it wraps. Why does Rust make that a *build-profile* choice for `+` but an explicit *method* choice for `wrapping_add`, and how did you decide which to use in SHA-1?
3. What is the difference between `Path` and `&str` on your machine? Show a byte string that is a valid Unix filename and not valid UTF-8, and describe what each of your commands does with it.
4. **What would break if** you changed the tree map from `BTreeMap` to `HashMap`? Which test fails first and how would you diagnose the *intermittent* failure without the test?
5. `?` converted `io::Error` for you in some places and you used `map_err` in others. State your rule, and what the user sees in each case.
6. **How would this look in your first language and why is the Rust version different?** Think about how `Hash` equality/hash-ability is expressed, how you avoid accidentally treating a file name as text, and what a "null pointer" for "no parent" looks like.
7. A `trait Object` or an `enum AnyObject`: what does each make *easy to add* and *hard to add* (the expression problem), and which one did you pick for a closed set of three kinds?
8. How does the lifetime of `Vec<&[u8]>` in your diff relate to the file buffers? Show the scope structure that makes it compile.

---

## Stretch goals

1. **Three-way merge** (`gitlet merge <branch>`): fast-forward when the merge base equals HEAD; otherwise merge trees by path with your `merge_base`, use a diff3-style line merge for files changed on both sides, write conflict markers, and create a two-parent commit. (Preview of module 15 style state machines: what are the states of an in-progress merge?)
2. **SHA-256 behind a trait** `trait Digest { const LEN: usize; … }` and a repository-format flag; make `Hash<const N: usize>` generic (const generics, module 12) and compare compile errors with the `[u8; 20]` version.
3. **zlib-free packfile**: concatenate objects with a header and an offset index; implement `gitlet gc` that packs loose objects (binary search over the index; `Seek`).
4. **Myers' O(ND) diff** replacing the DP table; benchmark on large files with few changes.
5. **`.gitletignore`** with glob matching (write the matcher by hand; compare with the module 05 iterator patterns and with your `rex` engine from [project 28](28-rex.md) as an optional dependency *via path* — a workspace exercise).
6. **Concurrency safety:** lock file (`index.lock` created with `OpenOptions::create_new`) so two simultaneous `gitlet add`s cannot corrupt the index; test with two spawned processes (module 09 preview: what is the *atomic* operation here, and who provides it?).

---

## Further reading

- FIPS 180-4, *Secure Hash Standard* (SHA-1 and SHA-256 definitions and test vectors) — NIST.
- *Pro Git* (git-scm.com/book), ch. 10 "Git Internals" — objects, trees, commits, refs.
- Git documentation: `gitformat-index`, `gitrepository-layout`, and the object format in `git help hash-object`.
- The Rust Book chapters on enums, error handling, generics/traits, trait objects ("Using Trait Objects That Allow for Values of Different Types"), and the newtype pattern ("Advanced Traits").
- std docs: `std::path`, `std::ffi::OsStr`, `std::os::unix::ffi`, `u32::rotate_left`, `std::process::Command`, `std::collections::BTreeMap`.
- Rust API Guidelines, "Interoperability" (C-COMMON-TRAITS, C-FROM-STR) and "Naming".
- Cargo Book, "Integration tests" (`CARGO_BIN_EXE_<name>`).
