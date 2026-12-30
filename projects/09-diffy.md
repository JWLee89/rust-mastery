# Project 09 — `diffy`: a diff and patch tool, from the LCS table to Myers' O(ND)

You will build the machinery behind `diff -u` and `patch`: first the textbook dynamic-programming solution (longest common subsequence),
then Myers' O(ND) algorithm, then unified-diff output and a patch applier that verifies what it patches. The algorithms are famous; the point is what
Rust makes you decide along the way. A diff is a list of *borrowed* items from two different inputs, so it forces you to design lifetimes. The algorithms are
index arithmetic on `usize` and `isize`, so they force you to confront integer types and overflow. And the patch applier reads from two sources and builds a third,
which is where "who owns this text?" gets real.

**Difficulty:** ★★★★ (4 of 5) **Estimated time:** 14–18 hours
**Prerequisites:** [Module 05 — Collections, iterators, closures](../modules/05-collections-iterators-closures/README.md) (primary),
[Module 04 — Errors, modules, testing](../modules/04-errors-modules-testing/README.md),
[Module 03 — Structs, enums, patterns](../modules/03-structs-enums-patterns/README.md),
[Module 02 — Ownership & borrowing](../modules/02-ownership-borrowing/README.md).

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must be able to answer afterward |
|---|---|---|
| Flat `Vec` as a 2-D table + `Index` impls | DP table for LCS; Myers' per-round snapshots | Why is `Vec<Vec<u32>>` worse for this access pattern, and how do you make `t[(i, j)]` work? |
| Slices, `windows`, `chunks`, `split_at` | Common prefix/suffix trimming, hunk grouping, context windows | What is the type of `v.windows(2)`'s item and why can it never be an owned array? |
| Iterator adapters `zip`, `rev`, `scan`, `enumerate` | Backtracking, running line counters, hunk numbering | When is `scan` the right tool and when is it a `for` loop in disguise? |
| Generic functions with trait bounds | `diff<T: PartialEq>(a: &[T], b: &[T])` | Why does `==` on `T` not compile without a bound, and what is the alternative that needs no bound? |
| Lifetimes in enums | `Edit<'a, T>` holds references into the inputs | Why does one `'a` for both inputs compile for inputs of different scopes? What does covariance have to do with it? |
| `?Sized` | `Edit<'a, str>` so that line diffs hand back `&str` slices | What does `T: ?Sized` allow, and why is it only allowed behind a pointer? |
| Integer types, `as`, `try_from`, `checked_*` | Myers' diagonals can be negative; `usize` underflow | What does `-1isize as usize` give? Where does your code make that impossible? |
| Derive pitfalls | `#[derive(Clone, Copy)]` on a type that only holds references | Why does the derive add `T: Copy`, and how do you write the impl that does not? |
| Error types and `io::Error` | Reading files, parse errors with positions, apply failures | Which errors are the caller's fault, which the environment's, and how does each type say so? |
| Round-trip testing | `apply(diff(a, b), a) == b` as the master invariant | Why is a round-trip test stronger than golden outputs for an algorithm with many valid answers? |

## Ground rules

1. **std only.** No `similar`, `diff`, `itertools`, `rand`.
2. **No `unwrap()`/`expect()`/`panic!` in `src/` except behind an `// invariant:` comment.** Index arithmetic is where panics hide; prove each one impossible or turn it into a `Result`.
3. **No `clone()` of the inputs or of lines.** Edits borrow from the inputs. (One legitimate exception: Myers' snapshot of the `V` array per round. Write a comment saying *why that one is not a symptom of fighting the borrow checker*.)
4. **No `as` casts between `usize` and `isize` without a comment stating the range proof**, or use `try_from`. Every conversion is either proven or checked.
5. **The DP table must be a single flat allocation.** No `Vec<Vec<_>>` for the table.
6. **The library never calls external programs.** (Tests may call `diff` and `patch` as oracles, marked `#[ignore]` if absent. Note that macOS ships BSD `diff`, not GNU diff; see the oracle caveats under Acceptance criteria.)
7. **Bytes in, bytes out.** Do not normalize line endings. `\r` is part of a line.

### Forbidden shortcuts (and why)

| Do not use | In | Because |
|---|---|---|
| `str::lines()` | line splitting | It removes `\n`/`\r\n`, so you can no longer tell `"a"` from `"a\n"`; diff must distinguish them. Use `split_inclusive('\n')` and compare lines *with* their terminator. |
| Sorting-based or hash-set "diffs" | LCS | They answer a different question (multiset difference); the order of lines is the whole problem. |
| Copying each line into a `String` to make `T: Clone` | diff | Defeats the point of `Edit<'a, T>`; allocate zero strings in the diff itself. |
| Recursion for LCS backtracking | M1 | The table can be 10^8 cells; recursion depth equals the edit script length. Loop. |
| `usize` for Myers diagonals | M3 | Diagonals range over `-D..=D`. You must decide how to represent negatives and justify it (Lab 1, Part B). |
| `.min()/.max()` on unproven values to dodge an underflow | everywhere | `saturating_sub` hides bugs: first say why the value *can* be negative. |

## Concept labs (do these BEFORE the milestone that needs them)

Work in `/tmp/diffy-labs/`. Type from scratch. Predict first.

### Lab 1 — a flat table, and integers that bite back (before M1)

```rust
fn main() {
    let (n, m) = (2usize, 3usize);
    let w = m + 1;
    let mut t = vec![0u32; (n + 1) * w];
    for i in 0..=n { for j in 0..=m { t[i * w + j] = (10 * i + j) as u32; } }
    println!("{t:?}");
    println!("{}", t[2 * w + 1]);
    let i = std::hint::black_box(0usize);
    println!("{:?} {:?}", i.checked_sub(1), i.saturating_sub(1));
    println!("{}", i - 1);
}
```

**Predict** each line; for the last one, say what happens in a debug build and what would happen with `cargo run --release`
(then check both). **Explain:** row-major layout, why the width is `m + 1`, and the overflow rules (panic in debug, wrap in release, never UB).
Compute by hand the memory of an LCS table for two 20 000-line files at `u32` per cell. Is a table of `u16` safe for 20 000 lines? What is the *invariant*
that decides the answer?

Part B, the Myers problem (diagonals are signed):

```rust
fn main() {
    let k: isize = -3;
    let off: isize = 2;
    println!("{}", (k + off) as usize);
    println!("{}", usize::try_from(k + off).is_err());
    let v = vec![0; 5];
    println!("{:?}", v.get((k + off) as usize));
    println!("{:?}", v.get(usize::try_from(off).unwrap_or(0)));
}
```

**Predict** all four lines. **Explain:** `as` never fails; it reinterprets. Then try `let v = vec![1, 2, 3]; let k: isize = 1; println!("{}", v[k]);`
and read the error (**E0277**): why does std refuse to index by `isize`? Decide how you will represent the `V` array indexed by diagonal `k` in `-D..=D`
(offset into a `Vec`, a small wrapper type with `Index<isize>`, or a `VecDeque`?) and write down the trade-off.

### Lab 2 — the slice and iterator toolbox (before M1)

```rust
fn main() {
    let v = [1, 4, 9, 16, 25];
    let d: Vec<i32> = v.windows(2).map(|w| w[1] - w[0]).collect();
    println!("{d:?}");
    let c: Vec<&[i32]> = v.chunks(2).collect();
    println!("{c:?}");
    let run: Vec<i32> = v.iter().scan(0, |acc, &x| { *acc += x; Some(*acc) }).collect();
    println!("{run:?}");
    let z: Vec<(usize, &i32)> = v.iter().rev().enumerate().take(2).collect();
    println!("{z:?}");
    let pairs: Vec<_> = v.iter().zip(&v[1..]).map(|(a, b)| a + b).collect();
    println!("{pairs:?}");
}
```

**Predict** all five lines. **Run it. Explain:** `windows` overlaps, `chunks` does not and the last chunk may be short; `scan` threads state through a lazy chain;
`rev().enumerate()` numbers from the *reversed* side (what would you write to number from the original side?); `zip` stops at the shorter input.
Which of these will you use for: trimming a common prefix? grouping edits into hunks? computing running line numbers while printing a diff?

### Lab 3 — a borrowed enum outlived its data (before M1)

```rust fail=E0597
#[derive(Debug)]
enum Pick<'a, T> { Item(&'a T) }

fn main() {
    let p;
    {
        let v = vec![1, 2, 3];
        p = Pick::Item(&v[0]);
    }
    println!("{p:?}");
}
```

**Predict:** the code, and which line the compiler labels "borrowed value does not live long enough" versus "borrow later used".
**Fix it two ways:** (a) move `v` to a scope that outlives `p`; (b) change `Pick` to own its item (`Item(T)`), and say what that costs for a diff of 100 000 lines.
**Explain** what the `'a` in `Pick<'a, T>` is a promise about. Now think about `diff(a: &[T], b: &[T])`: the output borrows from *both*. What lifetime relationship will you write?

### Lab 4 — generics need bounds (before M1)

```rust fail=E0369
fn count_eq<T>(a: &[T], b: &[T]) -> usize {
    a.iter().zip(b).filter(|(x, y)| x == y).count()
}

fn main() { println!("{}", count_eq(&[1, 2], &[1, 3])); }
```

**Predict, run, explain** (note the reference-to-reference type in the message). **Fix it two ways:** add `T: PartialEq`; or take an `eq: impl Fn(&T, &T) -> bool`.
Write a call that works with the second and cannot with the first: compare `["A", "b"]` with `["a", "B"]` ignoring ASCII case. Which signature would you give `diff`, and what does the other style cost in ergonomics?

### Lab 5 — errors from the outside world (before M5)

```rust
use std::error::Error;
use std::fs;
use std::io::ErrorKind;

fn main() -> Result<(), Box<dyn Error>> {
    match fs::read_to_string("/definitely/not/here.txt") {
        Err(e) if e.kind() == ErrorKind::NotFound => println!("kind={:?} msg={e}", e.kind()),
        other => println!("{other:?}"),
    }
    let _bytes = fs::read("/definitely/not/here.txt")?;
    Ok(())
}
```

**Predict** the printed line and what the process prints/exits with at the end (`echo $?`). **Explain:** `io::Error` knows *what* failed but not *which path*; message text is platform-dependent, `kind()` is the stable part.
Also: `read_to_string` on a binary file fails with `InvalidData`. Decide: does `diffy` treat non-UTF-8 files as an error, or as `&[u8]` lines (a generic `diff<T>` on `&[u8]` lines needs no UTF-8 at all)?

## Requirements

### Library API

**R1.** `pub enum Edit<'a, T: ?Sized> { Keep(&'a T), Delete(&'a T), Insert(&'a T) }`. `Keep` and `Delete` items come from `a`, `Insert` items from `b`. It is `Copy` and `Clone` for *all* `T` (hand-written impls), `Debug`, `PartialEq` when `T: PartialEq`.
**R2.** `pub fn lcs_len<T: PartialEq>(a: &[T], b: &[T]) -> usize`.
**R3.** `pub fn diff_lcs<'a, T: PartialEq>(a: &'a [T], b: &'a [T]) -> Vec<Edit<'a, T>>` using the flat DP table; and `pub fn diff_myers` with the same signature using Myers' algorithm.
**R4.** Both algorithms return a **minimal** script (same number of `Delete + Insert`, equal to `a.len() + b.len() - 2 * lcs_len`). They may differ in *which* minimal script; but in both, **within every maximal run of non-`Keep` edits, all `Delete`s precede all `Insert`s**.
**R5.** `pub fn diff_lines<'a>(a: &'a str, b: &'a str) -> Vec<Edit<'a, str>>`: lines are produced by `split_inclusive('\n')`, compared *with* terminator (so `"x"` and `"x\n"` differ).
**R6.** Common prefix and suffix are trimmed before running either algorithm; the result is *not* required to be identical to running without trimming (on repeated items the two can legitimately pick different minimal scripts; measure how often on your LCG inputs). Test instead that the trimmed run is a valid reconstruction with the same minimal `Delete + Insert` count as the untrimmed run, and that the trimmed prefix and suffix come back as `Keep`s.

### Unified diff

**R7.** `pub fn write_unified<W: fmt::Write>(out: &mut W, old_name: &str, new_name: &str, edits: &[Edit<'_, str>], context: usize) -> fmt::Result`. Output:

```text
--- a.txt
+++ b.txt
@@ -1,6 +1,6 @@
 one
 two
-three
+THREE
 four
 five
 six
```

Rules: no timestamps. Hunk header `@@ -S,L +S,L @@`; if a length is `1` the `,L` is omitted; if a length is `0` the start is the line *before* the range (so `-0,0` for an empty old file). Two changes belong to the same hunk if there are at most `2 * context` unchanged lines between them. Identical inputs produce **no output at all**.
**R8.** A last line without `\n` is followed by the line `\ No newline at end of file` (and is the only way `"x"` vs `"x\n"` shows up).

### Patch

**R9.** `Patch::parse(text: &str) -> Result<Patch<'_>, PatchError>` parses what `write_unified` writes (and what GNU `diff -u` writes, minus timestamps after a tab, which you must tolerate). `Patch<'p>` borrows from `text`.
**R10.** `Patch::apply(&self, original: &str) -> Result<String, ApplyError>`. Strict: every context and deleted line must equal the original at the stated position; no fuzz, no offset search. Errors say which hunk, which line number, expected vs found text (truncated to 60 chars).
**R11.** Hunk header counts are validated against the hunk body (`PatchError::CountMismatch`).

### CLI

**R12.** `diffy diff [-U N] [--algo lcs|myers] A B` (default `-U 3`, `myers`); exit 0 same, 1 different, 2 trouble (matches `diff`).
`diffy patch FILE PATCHFILE [-o OUT]` writes to stdout unless `-o`. `diffy stat A B` prints `+added -removed ~hunks` (hunks counted with the default `-U 3`).
`diffy lcs-table A B` (LCS only) prints the memory the table would need (untrimmed: `(n+1) * (m+1) * 4` bytes for `u32` cells, `n`/`m` in lines) and **refuses** above 256 MiB with a message suggesting `--algo myers`.
I/O errors name the path: `diffy: cannot read 'x.txt': No such file or directory (os error 2)`.

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `Table`, `lcs_len`, `diff_lcs`, `diff_lines`, R4 normalization | Reconstruction property holds on random inputs; `lcs_len` matches `diff_lcs` |
| M2 | Unified output (`write_unified`), hunk grouping, no-newline marker | Golden tests; byte-identical to `diff -u` (modulo headers) on 20 fixtures whose minimal script is unique (oracle test, see Acceptance) |
| M3 | `diff_myers` with trace and backtrack; prefix/suffix trimming | Same `D` as LCS on 2000 random pairs; 20k-line files with 50 changes diff in <100 ms (release) |
| M4 | `Patch::parse` and `apply` | `apply(parse(unified(diff(a,b))), a) == b` for 2000 random pairs; all error kinds tested |
| M5 | CLI, file errors, memory guard, DESIGN.md | CLI golden tests incl. exit codes; DESIGN.md answers all "Think first" prompts |

* **M1 Think first:** Define `L(i, j)` in one English sentence (what do `i` and `j` count?). Derive on paper its value in the three cases (`i = 0` or `j = 0`; last items equal; last items differ). Which table cells does a cell depend on, and therefore in what order can you fill it? How do you walk back from `(n, m)` to a script, and why does that walk produce edits in *reverse*? **Checkpoint:** what is the memory of your table for `n = m = 10^4`, and which later milestone is the answer to that?
* **M2 Think first:** Given `edits: &[Edit<str>]`, how do you find hunk boundaries in one pass without building an index of changed positions twice? What are the line counters at each edit, and which counter advances on which variant? **Checkpoint:** show the input where the header says `-0,0` and explain the convention in your own words.
* **M3 Think first:** Define a *diagonal* `k = x - y` and the *furthest reaching* `x` on diagonal `k` after `d` non-diagonal moves. Why can you restrict to `k` with the same parity as `d`? What does the **snake** do for free? What must you store to reconstruct the path afterwards, and what does that cost in memory? **Checkpoint:** explain why the *loop over d* terminates for all inputs, and what bounds `d`.
* **M4 Think first:** `Patch<'p>` borrows from the patch text; `apply` reads the original and returns a `String`. Which lifetimes appear in each signature, and why is the output lifetime-free? How do you represent "no newline at end" on a hunk line? **Checkpoint:** what does a *context line that does not match* tell you that a *deleted line that does not match* does not (or does it)?
* **M5 Think first:** Which error enum covers the CLI, which variants wrap `io::Error`, and who adds the path? **Checkpoint:** run `diffy diff missing.txt b.txt; echo $?` and explain each character printed and the exit code.

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs        re-exports
src/edit.rs       Edit, normalization, reconstruct helpers (for tests)
src/table.rs      Table
src/lcs.rs        lcs_len, diff_lcs
src/myers.rs      diff_myers
src/lines.rs      diff_lines
src/unified.rs    write_unified
src/patch.rs      Patch, Hunk, HunkLine, parse, apply, errors
src/main.rs       CLI
tests/            roundtrip.rs (LCG), golden.rs, oracle.rs (#[ignore] if diff/patch missing)
```

```rust skeleton
use std::fmt;
use std::ops::{Index, IndexMut};

#[derive(Debug, PartialEq, Eq)]
pub enum Edit<'a, T: ?Sized> { Keep(&'a T), Delete(&'a T), Insert(&'a T) }
impl<T: ?Sized> Clone for Edit<'_, T> { fn clone(&self) -> Self { *self } }
impl<T: ?Sized> Copy for Edit<'_, T> {}

pub struct Table { w: usize, cells: Vec<u32> }
impl Table { pub fn new(rows: usize, cols: usize) -> Self { todo!() } }
impl Index<(usize, usize)> for Table {
    type Output = u32;
    fn index(&self, (i, j): (usize, usize)) -> &u32 { todo!() }
}
impl IndexMut<(usize, usize)> for Table {
    fn index_mut(&mut self, (i, j): (usize, usize)) -> &mut u32 { todo!() }
}

pub fn lcs_len<T: PartialEq>(a: &[T], b: &[T]) -> usize { todo!() }
pub fn diff_lcs<'a, T: PartialEq>(a: &'a [T], b: &'a [T]) -> Vec<Edit<'a, T>> { todo!() }
pub fn diff_myers<'a, T: PartialEq>(a: &'a [T], b: &'a [T]) -> Vec<Edit<'a, T>> { todo!() }
pub fn diff_lines<'a>(a: &'a str, b: &'a str) -> Vec<Edit<'a, str>> { todo!() }
pub fn write_unified<W: fmt::Write>(out: &mut W, old: &str, new: &str, edits: &[Edit<'_, str>], context: usize) -> fmt::Result { todo!() }

#[derive(Debug)]
pub enum HunkLine<'p> { Context(&'p str), Delete(&'p str), Insert(&'p str), NoNewline }
#[derive(Debug)]
pub struct Hunk<'p> { pub old_start: usize, pub old_len: usize, pub new_start: usize, pub new_len: usize, pub lines: Vec<HunkLine<'p>> }
#[derive(Debug)]
pub struct Patch<'p> { pub old_name: &'p str, pub new_name: &'p str, pub hunks: Vec<Hunk<'p>> }
#[derive(Debug)]
pub enum PatchError { Malformed { line: usize, reason: &'static str }, CountMismatch { hunk: usize } }
#[derive(Debug)]
pub enum ApplyError { Mismatch { hunk: usize, line: usize, expected: String, found: String }, PastEnd { hunk: usize } }
impl<'p> Patch<'p> {
    pub fn parse(text: &'p str) -> Result<Patch<'p>, PatchError> { todo!() }
    pub fn apply(&self, original: &str) -> Result<String, ApplyError> { todo!() }
}
```

### Decisions you must make and justify in `DESIGN.md`

1. **One lifetime or two on `diff`?** `fn diff<'a, T>(a: &'a [T], b: &'a [T])` vs `fn diff<'a, 'b, T>(a: &'a [T], b: &'b [T]) -> Vec<Edit<'a, 'b, T>>`.
   References are covariant, so the compiler shrinks both to the shorter one: does the one-lifetime version ever reject a program the two-lifetime version accepts? Construct the example or argue it cannot.
2. **Items vs indices.** `Edit<'a, T>` holding `&'a T` is pleasant to consume, but `diff_lines` cannot return `Edit<'a, &'a str>` built from a local `Vec<&str>` (try it; read the error: **E0515**). You solve this with `T: ?Sized` and a mapping step. The alternative is an index-based `Op::{Keep{a,b}, Delete{a}, Insert{b}}` with no lifetime at all. Weigh them for: API ergonomics, hunk formatting, memory, and the patch applier.
3. **`#[derive(Clone, Copy)]` vs manual impls.** Derive on `Edit<'a, T>` adds `T: Clone`/`T: Copy` bounds even though the type only holds `&'a T`. Write a 5-line experiment showing an `Edit<'_, String>` that is moved when you expected a copy, then decide.
4. **Table cell type: `u32`, `usize`, `u16`.** What invariant bounds a cell? What are the memory and cache consequences?
5. **Myers' trace: snapshot `V` each round, or only the live window?** Round `d` touches diagonals `-d..=d`. What does snapshotting only that window save, and what does it complicate in index arithmetic?
6. **Where to trim common prefix/suffix** and how to keep the edit offsets right when you splice the pieces back (a `Vec<Edit>` built from three parts).
7. **Binary-safe diffs.** `T = &[u8]` lines vs `T = &str`. What does `diff_lines` assume, and what API would support both without duplicating `write_unified`?

### Compiler errors you WILL hit

| Code | You wrote | Why the compiler is right | Shape of the fix |
|---|---|---|---|
| **E0106** | `fn diff<T: PartialEq>(a: &[T], b: &[T]) -> Vec<Edit<T>>` | Two input lifetimes, one output: elision cannot choose. | Name a lifetime and use it on both inputs and in the return type. |
| **E0369** | `a[i] == b[j]` with unbounded `T` | `==` is `PartialEq::eq`; `T` promised nothing. | `T: PartialEq` (Lab 4). |
| **E0277** | `v[k]` with `k: isize`; `t[(i, j)]` with no `Index` impl | Slices index by `usize`; tuples index nothing until *you* implement `Index`. | Convert once (checked), or implement `Index<(usize, usize)>`. |
| **E0515** | Returning edits built from a local `Vec<&str>` | The edits borrow the vector, which is dropped at return. | `?Sized` + map to `&'a str`, or return indices (decision 2). |
| **E0597** | A borrowed `Edit` stored in a longer-lived collection (Lab 3) | The collection outlives the borrowed data. | Re-scope the data, or own it. |
| **E0382** | Using an `Edit<'_, String>` after "copying" it | `derive(Copy)` was conditional on `T: Copy`. | Manual `Copy` impl for all `T` (decision 3). |
| **E0308** | `usize` vs `isize` vs `u32` in index math | No implicit numeric conversions in Rust. | Choose one type for the arithmetic and convert at the boundaries with `try_from`. |
| **E0502** | `for x in &v { v[k] = *x + 1; }` while updating the same `V` array | You hold a shared borrow of `v` (the loop) while writing to it. | Index loop with `Copy` reads, or restructure so reads finish before the write. |

### Hints (one at a time, after real effort)

<details><summary>Hint 1: LCS fill order (nudge)</summary>

Each cell needs its left, upper, and upper-left neighbors. What loop nesting guarantees they are already filled? Do you need row `i-2`? (If not: can you compute `lcs_len` in two rows? Why can't you *backtrack* with only two rows?)
</details>

<details><summary>Hint 2: backtracking produces edits backwards (concept pointer)</summary>

Start at `(n, m)` and ask "how did this cell get its value?". Three answers, three edit kinds. Push edits to a `Vec` as you go and call `reverse()` once at the end, or collect with `into_iter().rev()`. Why is reversing a `Vec` cheaper than inserting at index 0?
</details>

<details><summary>Hint 3: Myers' loop structure (concept pointer)</summary>

Three nested things: `for d in 0..=max`, `for k in (-d..=d).step_by(2)`, then a *snake* `while` loop that follows matching items. For each `k` you choose between "came from diagonal `k-1` (moved right = delete? or down = insert?)" and "came from `k+1`", by comparing the two neighbors' furthest `x`.
Write the choice rule for `k == -d` and `k == d` separately: those are the boundary cases that tempt out-of-bounds reads.
</details>

<details><summary>Hint 4: reconstructing from the trace (shape of solution)</summary>

Walk `d` from the final round down to 1. At each round, use the *saved snapshot of the previous round* to decide which neighbor the endpoint came from; the snake length is then determined by where you landed. Emit `Keep`s for the snake and one `Delete` or `Insert` for the step. Again reverse at the end.
</details>

<details><summary>Hint 5: hunk grouping as a single pass (shape of solution)</summary>

Track `(old_line, new_line)` counters while iterating edits with `enumerate`. Mark the *index range* of each change run, widen each by `context` on both sides, and merge ranges whose gap is at most `2 * context`. Only then print. Keeping ranges as `Range<usize>` over indices into `edits` avoids allocating line copies.
</details>

<details><summary>Hint 6: the apply loop (shape of solution)</summary>

Split `original` once with `split_inclusive('\n')` into a `Vec<&str>`. Keep a cursor into it. For each hunk: copy untouched lines up to the hunk's first old line (that is `old_start - 1` lines when `old_len > 0`, but `old_start` lines when `old_len == 0`, as in a pure insertion with `-U0`: the start of an empty range is the line *before* it, and `-0,0` is the same rule at the top of the file), then walk the hunk lines checking `Context`/`Delete` against the cursor and pushing `Context`/`Insert` text to the output; finally copy the tail. Which `&str` are you pushing from `original`, which from the patch text, and why is the `String` result unaffected by either lifetime?
</details>

<details><summary>Hint 7: a deterministic random generator for tests</summary>

An LCG with constants `6364136223846793005` and `1442695040888963407`; take the high bits. Generate `a` from an alphabet of 3–5 tokens (so repeats are common: repeats are where diff algorithms disagree), then derive `b` by random edits to `a` so the answer is known to be small.
</details>

## Acceptance criteria

* `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` clean; doc tests on `diff_myers`, `diff_lines`, `Patch::apply`.
* **Reconstruction property** (2000+ LCG pairs, both algorithms, `T = u8` and `T = &str`): keeping `Keep`+`Delete` yields `a`; keeping `Keep`+`Insert` yields `b`.
* **Minimality property**: `deletes + inserts == a.len() + b.len() - 2 * lcs_len(a, b)` for both algorithms. **Normalization property** (R4).
* **Round trip**: `Patch::parse(write_unified(diff_lines(a, b)))?.apply(a) == b` for 2000 LCG text pairs incl. no-trailing-newline, empty files, `\r\n`, and repeated lines.
* Edge cases as named tests: both empty; `a` empty; `b` empty; identical (no output); completely different; one-char change in a one-line file without newline; first line changed; last line changed; two changes exactly `2*context` apart (merged) and `2*context + 1` apart (split); context 0.
* Patch error tests: wrong context, wrong deleted line, hunk past end of file, header count mismatch, garbage before the first `---`.
* Oracle tests (`#[ignore]` with a reason if `diff`/`patch` are missing): your unified output equals `diff -u` (after normalizing the two header lines) on at least 20 fixtures; `patch` applies your output cleanly. Oracle caveats, all verified: (1) many minimal scripts can exist when lines repeat, and `diff` picks among them by its own rules (in a trial with 3-letter alphabets roughly one pair in five differed from a correct minimal script), so byte-identical fixtures must have a *unique* minimal script (for example distinct lines, edited in a few places); for repeated-line fixtures compare only the number of changed lines and that `patch` applies. (2) macOS `diff` is Apple's BSD-derived one, not GNU: it matches the rules in R7 except that with `-U0` an empty range at the very top of a non-empty file is written `-1,0` / `+1,0` instead of GNU's `-0,0` / `+0,0`. Keep `-0,0` (the GNU convention in R7) and skip or special-case that one fixture class when the oracle is BSD (`diff --version` tells them apart).
* Performance (release): two 20 000-line files with 50 scattered changes diff with Myers in under 100 ms; `diffy lcs-table` on them reports the table size and refuses.
* No `Vec<Vec<` in `src/table.rs`; `grep -rnE 'unwrap\(|expect\(' src/` prints nothing outside `// invariant:` lines; every `as` between integer types has an adjacent comment or is gone.
* Miri is not required (no `unsafe`): say so in DESIGN.md, and say what *would* make you reach for it in this project (for example, replacing the bounds-checked `Table` index with `get_unchecked`).

## Reflection (write in DESIGN.md)

1. Why can `Edit<'a, T>` for `a: &'a [T]` and `b: &'a [T]` of different scopes still use one `'a`? Explain covariance in one paragraph without the word "subtyping", then with it.
2. What would break if `Edit` held `T` by value instead of `&'a T`? Give the cost for `T = String` and for `T = u8`, and say when you would still choose it.
3. What would break if you changed the DP table from `Vec<u32>` flat to `Vec<Vec<u32>>`? List performance *and* API consequences (`Index<(usize, usize)>`).
4. How would you write a diff in your first language (arrays of lines, indices everywhere, `null` for "no match"), and what does Rust's version make explicit that the other keeps implicit (ownership of the lines, the meaning of "same line", signedness of indices)?
5. `Patch<'p>` borrows from the patch text. What stops a caller from dropping the text and keeping the `Patch`? Show the error you get and the E-code.
6. Why is the round-trip test stronger than comparing to a golden output for an algorithm that may produce several correct minimal scripts? What does it *not* test (give one bug it would miss)?
7. Which of your integer conversions in Myers is *not* provably in range, and what does your code do about it?
8. `diff_lines` compares lines *including* their terminators. Name one behavior this gives for free and one case (hint: CRLF and LF mixed) where users may be surprised.

## Stretch goals

1. **Linear-space Myers (middle snake / divide and conquer).** Uses O(N) memory instead of O(D^2)-ish trace; requires running the algorithm forwards and backwards. (Concept: recursion over sub-slices `&a[x..y]`, no copying.)
2. **Interned lines.** Map each distinct line to a `u32` via `HashMap<&str, u32>` and diff `&[u32]`. Measure. Explain why this is only possible because the diff is generic over `T`. (Module 06 — traits & generics: what bound does a `Hash`-based speedup need?)
3. **Patience / histogram diff** to produce more readable scripts than raw Myers on code with many repeated lines (`}`); define "readable" by a test.
4. **Word- and char-level intra-line diffs**: `diff_myers` on `&[char]` or on word slices inside changed lines; render with `[-removed-]{+added+}` markers.
5. **Offset/fuzz patching** (find the hunk nearby when context matches elsewhere), with a decision log on when to refuse.
6. **A lazy `diff` returning `impl Iterator<Item = Edit<'a, T>>`**, so a consumer can stop at the first change. What state must the iterator hold, and which algorithm can support it? (Preview: Module 06 and iterator adapters over borrowed state.)

## Further reading

* The Rust Book: ch. 4 (ownership, slices), ch. 10 (generics, traits, lifetimes), ch. 9 (errors), ch. 13.2 (iterators), ch. 11 (testing).
* std docs: `slice::windows`, `slice::chunks`, `slice::split_at`, `Iterator::scan`, `Iterator::zip`, `str::split_inclusive`, `usize::checked_sub`, `TryFrom`, `std::io::ErrorKind`, `std::ops::Index`.
* Rust Reference: "Type cast expressions" (numeric casts) and "Subtyping and Variance". The Rustonomicon has a chapter with the same title.
* Eugene W. Myers, "An O(ND) Difference Algorithm and Its Variations", *Algorithmica* 1 (1986): short and readable; draw its edit graph by hand.
* The GNU diffutils manual, section "Unified Format" for the exact hunk-header rules (including the empty-range convention).
* *Introduction to Algorithms* (CLRS), the longest-common-subsequence section of the dynamic-programming chapter.
