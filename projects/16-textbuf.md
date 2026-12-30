# Project 16 — `textbuf`: a text-editor core, built as a gap buffer and then as a persistent rope

You will build the data structure at the heart of every text editor, twice. **v1** is a *gap buffer*
over a `Vec<u8>`. It teaches capacity, in-place shifting, UTF-8 boundaries and `&mut` discipline.
**v2** is a *rope*, a balanced tree of `Rc<Node>` whose edits never mutate shared nodes. Because old
versions stay alive, undo/redo becomes "keep the old root". Along the way you meet `Box`/`Rc` recursive
types, `Rc::make_mut` (clone-on-write), `strong_count` as an experiment tool, and the one place where
`RefCell` is actually justified.

**Difficulty:** ★★★☆☆ (v1 ★★, v2 ★★★★) · **Estimated time:** 12–16 hours ·
**Prerequisites:** [Module 02 — ownership](../modules/02-ownership-borrowing/README.md),
[Module 05 — collections & iterators](../modules/05-collections-iterators-closures/README.md),
[Module 07 — lifetimes](../modules/07-lifetimes/README.md) and
[Module 08 — smart pointers](../modules/08-smart-pointers-interior-mutability/README.md) (read at least `Box`, `Rc`, `Weak`, `RefCell`).

## What you will learn

| Rust concept | Where it bites in THIS project | The question you must be able to answer afterward |
|---|---|---|
| `Vec` capacity vs length, `copy_within`, `Vec<u8>` as raw storage | Moving the gap, growing the buffer without losing text | Why does `Vec::insert(0, x)` cost O(n) and how does the gap avoid that? What does `capacity()` promise and what does it not? |
| `&str` vs `String`, UTF-8, `is_char_boundary` | Every public edit takes byte offsets that may land mid-character | Why does `&s[0..2]` panic on `"héllo"`, and where must you *validate* instead of panic? |
| Borrow checker on `&self` slices | `slice(range) -> &str` of a gap buffer spans two regions | Why can a gap buffer not return one `&str` for the whole text without `&mut self`? |
| Lifetime elision | `fn lines(&self) -> impl Iterator<Item = &str>` | Which input does an elided output lifetime attach to, and what if there are two inputs? |
| `Box<T>` / `Rc<T>` for recursive types | `enum Node` containing child nodes | Why is a directly recursive enum infinite, and what does each pointer type add? |
| `Rc` immutability, `Rc::make_mut`, `Rc::get_mut`, `Rc::strong_count` | Persistent edits: copy only the path from root to the edit | When does `make_mut` clone and when does it mutate in place? How do you *prove* a node is shared? |
| `RefCell` and runtime borrow checking | The lazily built line index behind `&self` | Which invariant moves from compile time to run time, and what is the exact failure mode? |
| Enums and exhaustive `match` | `Command` for undo, `Node::{Leaf, Branch}` | What bug class does exhaustiveness remove from the undo stack? |
| Error handling without panics | `EditError::{OutOfBounds, NotCharBoundary}` | When is a panic a *bug report* and when is it a *user error* that needs `Result`? |

## Ground rules

1. **Std only.** No `ropey`, `xi-rope`, no unicode crates. You are here to build what they build.
2. **No `unwrap()`/`expect()`/indexing-that-can-panic in library code** (tests may use them). Public edits return `Result<_, EditError>`.
3. **No `clone()` on a `String`/`Vec`/`Rc` until you have written a one-line comment saying which borrow the
   compiler rejected and why the clone is the cheapest honest fix.** (`Rc::clone(&x)` is exempt: it is a refcount bump, and you should write it that way, never `x.clone()`, so the cost is visible.)
4. **No `unsafe`** in v1 or v2. If you reach for it, you have missed a safe API (`copy_within`, `split_at_mut`).
5. **`RefCell` is allowed in exactly one place** (the lazy line index, M3). Write in DESIGN.md why `&mut self` was not enough there.
6. **No `Rc<RefCell<Node>>` in the rope.** Nodes are immutable once shared; mutation happens by building new nodes.
7. Every public function gets a doc comment stating its offset unit (**bytes**, always) and its failure cases.

**Forbidden shortcuts (and why):**

| Do not use | Why it would bypass the learning |
|---|---|
| `String::insert_str` / `String::remove` as the v1 storage | It is the O(n) baseline you are supposed to *measure against*, not use. Use it only in the differential test oracle. |
| `Vec::drain`/`splice` to move the gap | Hides the overlapping-copy problem that `copy_within` makes you reason about. |
| `chars().nth(i)` for offsets | O(n) and wrong unit; forces you to decide bytes vs chars deliberately. |
| `str::lines()` for the line index | You must hand-build line starts so you decide what `\r\n` means. Use `lines()` only as a test oracle. |
| `Rc<RefCell<Vec<_>>>` as "easy mutable sharing" | It removes the very problem v2 exists to solve (sharing *without* mutation). |
| `Rc::new(node.clone())` to "update" a node | Defeats structural sharing silently. Your sharing test in M6 will catch it. |

## Concept labs

Do each lab BEFORE the milestone that needs it. Type snippets by hand in a scratch directory under `/tmp` (not your project) and write your **Predict** answer down before running.

### Lab A — Gap shifting needs overlapping copies (before M1)

```rust
fn main() {
    let mut v = vec![1u8, 2, 3, 4, 5];
    v.copy_within(1..4, 2);
    println!("{v:?}");
    let mut w: Vec<u8> = Vec::with_capacity(4);
    let mut caps = vec![w.capacity()];
    for i in 0..20 {
        w.push(i);
        if *caps.last().unwrap() != w.capacity() { caps.push(w.capacity()); }
    }
    println!("{caps:?}");
}
```

**Predict:** the first line (does `copy_within` behave like `memmove` or like a forward byte loop?), and the growth sequence of capacities. **Run it. Explain:** `copy_within` is defined for overlapping ranges (it is `memmove`). A naive `for i in a..b { v[i+k] = v[i] }` would smear. Also note `capacity() >= len()` and growth is amortised-geometric; the exact factor is an implementation detail you must not depend on.

### Lab B — The char-boundary panic (before M2)

```rust
fn main() {
    let s = String::from("héllo");
    println!("{} bytes, {} chars", s.len(), s.chars().count());
    let cut = &s[0..2];
    println!("{cut}");
}
```

**Predict:** compile error or runtime? What is the message? **Run it.** It compiles and panics: `end byte index 2 is not a char boundary; it is inside 'é' (bytes 1..3 of string)` (exact wording varies by Rust version). **Explain:** `str` indexing is by *byte*, and the type guarantees valid UTF-8, so the slice operator enforces it at run time. Now write `fn safe_cut(s: &str, end: usize) -> Option<&str>` using `is_char_boundary` (no panics, `end > len` included). Then look up `str::floor_char_boundary` (stable in recent toolchains; check yours) and decide when snapping is acceptable versus returning an error.

### Lab C — Deliberately broken: the cursor that outlives an edit (before M1)

```rust
fn main() {
    let mut v = vec![10, 20, 30];
    let first = &v[0];
    v.push(40);
    println!("{first}");
}
```

**Predict:** the exact error code (it is **E0502**) and which line each of the two borrows is on. **Fix it two different ways**, and say which one models "the editor must not hand out a `&str` into the buffer across an edit": (1) shorten the borrow (copy `v[0]` out first), (2) reorder. Then explain why a *real* cursor in `textbuf` must be an **offset** (`usize`), not a `&str`/`&u8`.

### Lab D — Clone-on-write and strong counts (before M5)

```rust
use std::rc::Rc;
fn main() {
    let a = Rc::new(vec![1, 2, 3]);
    let mut b = Rc::clone(&a);
    println!("before: strong = {}", Rc::strong_count(&a));
    Rc::make_mut(&mut b).push(4);
    println!("after:  strong = {}, a = {:?}, b = {:?}", Rc::strong_count(&a), a, b);
    println!("same allocation? {}", Rc::ptr_eq(&a, &b));
}
```

**Predict** all four numbers/values. **Run it. Explain:** `make_mut` checks uniqueness; if shared it *clones the contents into a fresh allocation* and re-points `b`. Predict what changes if you `drop(a)` before `make_mut`. Then try `b.push(4)` directly and read the error (**E0596**: cannot borrow data in an `Rc` as mutable) — why must `Rc` forbid it?

### Lab E — The deliberate `RefCell` panic (before M3)

```rust
use std::cell::RefCell;
fn main() {
    let c = RefCell::new(String::from("hi"));
    let r = c.borrow();
    println!("{}", c.try_borrow_mut().is_err());
    c.borrow_mut().push('!');
    println!("{r}");
}
```

**Predict** line 1 of output and where the panic is. **Run it.** `true`, then a panic `RefCell already borrowed`. **Explain:** `RefCell` keeps a runtime counter (many `Ref` *or* one `RefMut`). In `textbuf` you will provoke this on purpose in a test (`#[should_panic]`) and then convert the failing path to `try_borrow_mut`. Note that a correct design cannot be made to panic through the public API (edits need `&mut self`, so no `Ref` can be alive across one); write the test as a `#[cfg(test)]` unit test inside the module that owns the cache, holding a `borrow()` and then calling the rebuild path, or as a deliberately naive re-entrant rebuild that reads the cache while holding `borrow_mut()`, so you know what "justified `RefCell`" feels like when it goes wrong.

## Requirements

### Common model

* **R1 (offsets).** All positions are **byte offsets** into UTF-8 text. An offset is valid for an *edit* only if `offset <= len` and `text.is_char_boundary(offset)`.
* **R2 (trait).** Both engines implement one trait (names are yours; this is the shape). `Rope` implements it by swapping in a new root behind `&mut self` (its persistent API is R12, under different names: an inherent `insert(&self, ..)` would silently shadow the trait's `insert(&mut self, ..)` in method-call syntax, so `rope.insert(..)` would never reach the trait):

```rust
pub trait TextBuf {
    fn len(&self) -> usize;                                   // bytes
    fn is_empty(&self) -> bool { self.len() == 0 }            // keeps clippy::len_without_is_empty quiet
    fn insert(&mut self, at: usize, text: &str) -> Result<(), EditError>;
    fn delete(&mut self, range: std::ops::Range<usize>) -> Result<String, EditError>; // returns removed text
    fn to_string(&self) -> String;                            // test/debug convenience
    fn line_count(&self) -> usize;                            // text "" has 1 line; "a\n" has 2
    fn line_range(&self, line: usize) -> Result<std::ops::Range<usize>, EditError>; // excludes '\n'
}
pub enum EditError { OutOfBounds { at: usize, len: usize }, NotCharBoundary(usize), BadLine(usize) }
```

* **R3 (errors).** A failed edit must leave the buffer **unchanged** (test this: snapshot, fail, compare).
* **R4 (cursor).** `Cursor { offset: usize, goal_col: usize }` is a plain `Copy` value owned by the *editor*, not borrowed from the buffer. Movement: `left/right` (by `char`), `up/down` (by line, keeping `goal_col` measured in chars, clamped to line end), `home/end`, `word_left/word_right` (word = run of alphanumerics).
* **R5 (lines).** A line ends at `\n`. `\r\n` counts as one terminator and `\r` stays out of `line_range`. Decide and document what `\r` alone means. When testing against the `str::lines()` oracle remember that it never yields a trailing empty line: your `line_count` equals `s.lines().count()` plus one when `s` is empty or ends with `\n`. (In the rope a `\r\n` pair can straddle a leaf boundary, so `line_range` needs a way to read the byte before a newline without assuming it is in the same leaf.)

### v1 — `GapBuffer`

* **R6.** Storage is one `Vec<u8>` with a gap `[gap_start, gap_end)`. Invariants: `gap_start <= gap_end <= buf.len()`; bytes outside the gap are valid UTF-8 *when concatenated*.
* **R7.** `insert` moves the gap to `at` (shifting bytes with `copy_within`), grows the buffer only when the gap is too small (grow by at least doubling the gap, never one byte at a time), then writes.
* **R8.** `slice(range) -> Result<Cow<'_, str>, EditError>` (borrowed if the range lies entirely on one side of the gap, owned otherwise). Justify `Cow` versus "always `String`" in DESIGN.md.
* **R9.** In release mode (gate it with `#[ignore]` or `cfg!(miri)`/`--release` so plain `cargo test` and Miri stay fast; Miri is ~1000x slower): typing 1,000,000 chars at the end must finish in well under 1 s and perform O(1) amortised bytes moved per insert (assert via a counter on bytes moved); then 10,000 inserts at random offsets into the resulting 1 MB buffer must finish in under 1 s. (Predict first: each random insert moves the gap by about a third of the buffer on average, so what total byte count does that imply? Why would 1,000,000 random inserts be hopeless for a gap buffer, and what does that say about when a rope wins?)

### v2 — `Rope`

* **R10.** `enum Node { Leaf(String), Branch { left: Rc<Node>, right: Rc<Node>, bytes: usize, newlines: usize, height: u8 } }`. Leaves hold at most 1024 bytes and are built at roughly 256–1024 (tunable constants). Splits and deletes will leave some smaller leaves, so keeping a strict 256-byte minimum is not required; merge two adjacent leaves on `concat` when their combined size fits, so a long editing session does not fragment into tiny leaves. `bytes` is the left+right total (document your choice vs "left-only weight").
* **R11.** `split(&self, at) -> (Rope, Rope)`, `concat(a, b) -> Rope`, from which `insert` and `delete` are derived. Height difference between siblings never exceeds 1 (rebuild or rotate; justify the choice).
* **R12.** Edits are **persistent**: `fn with_insert(&self, at, text) -> Result<Rope, EditError>` (and `with_delete(&self, range)`) return a new `Rope`; the old one is still valid and unchanged. (Do not name these `insert`/`delete`: see R2.) `Rope: Clone` must be O(1). A neat way to get path copying is an in-place `fn insert_mut(&mut self, ..)` that calls `Rc::make_mut` down the path, with `with_insert` = clone the rope, then `insert_mut` on the clone.
* **R13.** After inserting 1 char into a 1 MB rope, the new and old versions share all but O(log n) nodes. Provide `Rope::shared_nodes(&self, other: &Rope) -> usize` (counts nodes reachable from both via `Rc::ptr_eq`) and assert it in a test. Tests in `tests/` can only see your public API, so also expose small inspection helpers (e.g. `Rope::root_strong_count()` and a way to enumerate node pointers/sizes for R16); keep them documented as test/diagnostic aids.
* **R14.** `line_count`/`line_range` in O(log n) using the cached `newlines` counts.

### History

* **R15 (v1, command pattern; call it `CmdHistory` if `History<S>` below is the R16 type).** `enum Command { Insert { at, text: String }, Delete { at, removed: String } }` with `fn inverse(&self) -> Command`. `History` has `do_(cmd)`, `undo()`, `redo()`; a new edit after an undo clears the redo stack. Consecutive single-char inserts at adjacent offsets merge into one undo step. Give `History` a way to switch merging off: the R16 snapshot history never merges, so the differential fuzz (which undoes in all engines in lock-step) must run with merging disabled, or the engines will legitimately disagree after an undo.
* **R16 (v2, snapshot history).** `History<Rope>` stores *roots*, not commands. Undo is "swap to the previous root". Keeping all 10,000 versions of a 1 MB document after 10,000 single-char edits must cost well under 5% of what 10,000 full copies would (derive the expected per-edit cost from leaf size and tree height first, and write it down); test by counting unique nodes with `Rc::as_ptr` in a `HashSet` and summing their sizes.

### Example session (a tiny line editor binary, `textbuf-demo`)

```text
> insert 0 héllo wörld
> cursor right right
> delete 1..3
> show
hllo wörld
> undo
> show
héllo wörld
> delete 2..3        # offset 2 is inside 'é' (bytes 1..3)
error: offset 2 is not a char boundary
```

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `GapBuffer` with insert/delete/len/to_string, ASCII only | Differential test vs `String` (random ops, 10k iterations, seeded by a hand-written LCG) passes |
| M2 | UTF-8 correctness + `EditError`, `slice` with `Cow` | All R1/R3 tests pass; mid-character offsets return `Err`, never panic |
| M3 | Line index (hand-built), cursor movement, lazy cache | R4/R5 tests pass; the `RefCell` panic test exists and is `should_panic` |
| M4 | Command-pattern undo/redo with merge | Undo×N then redo×N restores every intermediate state |
| M5 | `Rope` read side: build from `&str`, `to_string`, `split`, `concat`, balance | Property: `concat(split(r, k)) == r` for every `k` on char boundaries |
| M6 | Persistent `with_insert`/`with_delete`, structural sharing, snapshot history | R13 and R16 tests pass; Miri clean (no `unsafe`, but run it anyway) |
| M7 | Write-up: bench gap vs rope vs `String`, `DESIGN.md` reflection | Table of timings for append / middle insert / random insert at 1 KB, 1 MB, 50 MB |

**Think first / Checkpoint (answer in `DESIGN.md` — three sentences minimum each):**

| # | Think first (before coding) | Checkpoint question (after) |
|---|---|---|
| M1 | Draw the buffer for `"abcde"` with the gap after `b`. What are `gap_start`, `gap_end`, and what exactly does "insert at 4" move? | Why is a run of typing O(1) amortised but a jump-then-type O(distance)? |
| M2 | Where is the *one* function that validates an offset? What would break if each method validated separately? | Which of your operations can be *infallible* once offsets are validated, and how does the type system (or lack of it) record that? |
| M3 | Who owns the cursor? What are its lifetime and type if it were `&str`? What does a `&self` method that wants to cache need? | Show the exact interleaving that makes your `RefCell` panic, and the API change that removes it. |
| M4 | What is the inverse of `Delete`? What must the command *own* to be able to invert itself later? | Why does `Command` own a `String` rather than borrow a `&str` from the buffer? |
| M5 | What is the type of a child pointer, `Box<Node>` or `Rc<Node>`? What do you lose/gain for each? | Why does `Rope::clone` cost one refcount increment, and why is that safe given that edits exist? |
| M6 | Along an insert path of length h, which nodes are fresh and which are shared? Draw it. | What does `Rc::make_mut` do on a leaf with `strong_count == 1` vs `== 2`? Show the numbers from your own test. |
| M7 | Predict the winner for each cell of the table *before* measuring. | Which predictions were wrong and why? |

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs          pub mod gap; pub mod rope; pub mod cursor; pub mod history; pub mod error;
src/error.rs        pub enum EditError { .. }   impl Display + std::error::Error
src/gap.rs          pub struct GapBuffer { buf: Vec<u8>, gap_start: usize, gap_end: usize, .. }
                    fn move_gap(&mut self, to: usize);   fn reserve_gap(&mut self, need: usize);
                    fn left(&self) -> &str;  fn right(&self) -> &str;     // the two halves
src/rope.rs         #[derive(Clone)] pub struct Rope { root: Rc<Node> }
                    fn split_node(n: &Rc<Node>, at: usize) -> (Rc<Node>, Rc<Node>);
                    fn concat_nodes(a: Rc<Node>, b: Rc<Node>) -> Rc<Node>;
src/history.rs      pub struct History<S> { past: Vec<S>, future: Vec<S> }
src/bin/demo.rs
tests/differential.rs  tests/sharing.rs
```

### Design decisions you must make and justify (write the trade-off in DESIGN.md)

1. **Gap buffer element type:** `Vec<u8>` (compact, you validate UTF-8 yourself) vs `Vec<char>` (4 bytes each, boundaries free, but offsets stop being byte offsets and `to_string` allocates per char). Pick one, say what R1 costs you.
2. **Where the gap goes after a delete:** leave it at the deletion point (cheap, lazy) or normalise? Which makes the *next* edit cheaper under typical typing?
3. **`left()`/`right()` as two `&str`:** which `unsafe`-free API produces a `&str` from `&[u8]` and what does it cost? (Hint: `std::str::from_utf8`, a validation scan that returns a `Result`; with the no-`unwrap` rule you must decide what an `Err` that your invariants make unreachable should turn into. Can you avoid scanning on every call by *not* storing bytes?)
4. **Rope balance:** rebuild-on-concat-when-unbalanced, AVL-style rotations, or "balance when height exceeds 2·log2(leaves)". Which has the least code to get right? Which preserves sharing best?
5. **Leaf split policy:** splitting at an arbitrary byte inside a leaf must respect char boundaries. Do you split first and fix up, or find the boundary first?
6. **Weight convention:** store `bytes` of the left subtree only (classic) or the total (simpler `len`)? What does each force you to recompute on `concat`?
7. **History for v1:** merge commands eagerly at `do_` time or lazily? What state do you need to know the previous command was "the same typing run"?

### Compiler errors you WILL hit

| Error | Where | Why the compiler is right | Shape of the fix |
|---|---|---|---|
| **E0502** cannot borrow `*self` as mutable because also borrowed as immutable | `let l = self.left(); self.move_gap(..); use(l)` | `l` points into `buf`, and `move_gap` rewrites `buf`. The bytes you hold may have moved. | End the borrow before the call (compute indices first, or return owned data), or restructure so the mutating method does not need a live view. |
| **E0499** two mutable borrows of `self.buf` | copying one half of the buffer to the other with two `&mut self.buf[..]` | Two live `&mut` to overlapping memory is exactly what aliasing XOR mutation forbids, even if you "know" the ranges are disjoint. | Use `copy_within` (one borrow) or `split_at_mut` (the compiler can see the disjointness). |
| **E0106** missing lifetime specifier | a free function `fn pick(a: &str, b: &str, r: Range<usize>) -> &str` (with a `&self` receiver elision would pick `self`, so no error there: try both) | Two input references and no `&self`: elision cannot pick. | Name the lifetime (`fn pick<'a>(a: &'a str, b: &str, ..) -> &'a str`) so the output is tied to the one input it really borrows from. |
| **E0507** cannot move out of an `Rc` | `let n: Node = *self.root;` | Other `Rc` handles may still point at that `Node`; moving would leave them dangling. | Borrow (`&*self.root`), or `Rc::try_unwrap` when you *need* ownership and can handle `Err`. |
| **E0594** cannot assign to data in an `Rc` (and **E0596** for a `&mut self` method call such as `.push(..)`) | `self.root.bytes += 1` where `root: Rc<..>` | Shared data is read-only by type. | `Rc::make_mut` (needs `Node: Clone`) or build a new node. |
| **E0382** use of moved value | `concat(a, b)` then reusing `a` in a test | `Rc` arguments are moved. | `Rc::clone(&a)` at the call site, deliberately and visibly. |
| **E0308** mismatched types `usize` vs `&usize`/`u8` | summing `newlines` over children via iterators | `.iter()` yields references, `.bytes()` yields `u8`. | `copied()`/`map(|n| n.newlines)`; make the unit of every field a named type alias. |

<details><summary>Hint 1: nudge — moving the gap</summary>

Draw `[left text][gap][right text]`. Moving the gap *left* by `k` means the last `k` bytes of the left text must appear immediately before the (shifted) right text. Moving it *right* is the mirror image. Write both as one `copy_within` each, and write down which direction can overlap itself.
</details>

<details><summary>Hint 2: concept pointer — validating offsets across the gap</summary>

A byte offset `at` in *logical* text maps to a physical index `at` if `at < gap_start`, else `at + gap_size`. `is_char_boundary` lives on `str`, so you need a view of the logical text first. Decide: do you build a view, or do you check that the byte *at that physical index* is not a UTF-8 continuation byte (`0b10xxxxxx`)? Look up the bit pattern and test it yourself against `"é"`.
</details>

<details><summary>Hint 3: shape — split on a tree</summary>

`split(node, at)` is recursive: if `at` falls entirely in the left child, recurse left and `concat` the right part with the untouched right child; mirror for the right; at a leaf, cut the `String` (boundary-checked). Everything you *don't* recurse into is moved as an `Rc` (a pointer copy) — that is the sharing.
</details>

<details><summary>Hint 4: shape — where `make_mut` earns its keep</summary>

Persistent edits rebuild only the spine. At a leaf you can write "`Rc::make_mut(&mut leaf_rc)` then mutate the `String`": if you are the only owner, no copy; if the old version still holds it, exactly one clone. Verify with `Rc::strong_count` before and after in a test instead of trusting this sentence.
</details>

<details><summary>Hint 5: shape — a line index you can trust</summary>

For v1, a `Vec<usize>` of line-start offsets invalidated by any edit is enough. For v2, each `Branch` stores `newlines`; finding line `k`'s start is a descent that subtracts `newlines` of the left child. Test it against `str::lines()` / `match_indices('\n')` as an *oracle* only.
</details>

## Acceptance criteria

* `cargo test` green; `cargo clippy --all-targets -- -D warnings` clean; `cargo fmt --check` clean.
* **Differential fuzz:** 100k random operations (insert/delete/undo/redo; ASCII and a pool including `é`, `日`, `🦀`, `\r\n`) applied to a `String` oracle, `GapBuffer`, and `Rope`; all `to_string()` equal after every step. Seeded, reproducible: print the seed on failure.
* Edge cases each have a named test: empty buffer; insert at 0 / at `len`; delete empty range; delete whole text; `at = len + 1`; mid-character offset; text ending with `\n`; `\r\n`; 1-byte, 2-, 3-, 4-byte characters at leaf boundaries.
* `Rope::clone` test: the root's `Rc::strong_count` (via your public diagnostic accessor) rises by exactly 1.
* `shared_nodes` test: after one-char insert into a rope with ≥ 1,000 leaves, `shared_nodes >= old_total_nodes - 4 * height` (`old_total_nodes` counts the nodes of the *old* rope; explain where the slack of `4 * height` comes from).
* No `unwrap`/`expect`/`panic!`/slice-index in `src/` (grep in CI script; the deliberate `RefCell` panic test lives in a `#[cfg(test)]` module, which is exempt from this grep).
* `cargo +nightly miri test` passes if you have Miri (no `unsafe`, so failures mean a logic bug in a test helper). Miri is very slow: shrink the fuzz (a few thousand ops), the 1 MB rope and the R9 timing tests under `cfg!(miri)` or skip them with `#[cfg_attr(miri, ignore)]`; the 100k-op fuzz does not finish in reasonable time under Miri.
* Release build: M1/R9 timing target met; document your numbers and machine.

## Reflection

Answer in `DESIGN.md`, in your own words, with evidence from your own tests and measurements.

1. Why can your editor not hand the UI a `&str` of the whole document from a gap buffer through `&self`, while a rope cannot either, yet for different reasons?
2. Explain, using your own `strong_count` output, why persistent undo is "free" in v2 and costs memory proportional to *edits*, not *document size*.
3. What would break if you changed `Rc<Node>` to `Box<Node>` in the rope? Which of R12/R13/R16 become impossible and which compiler errors announce it?
4. You used `Rc`, not `Arc`. Write down the exact auto-trait reason a `Rope` cannot be sent to another thread today, and what single type change fixes it (and what it costs).
5. In your first language, you would probably store the buffer as a mutable string/array of "characters" and index by integer. What invariant did that hide, and which Rust feature (type, method, or panic) made you face it?
6. Where did `RefCell` move a compile-time rule to run time in your code? Could you have used `Cell` instead? Why or why not?
7. A rope leaf is a `String`. Why is it fine for `Rc::make_mut` to clone a 1 KB leaf but not a 50 MB `Vec<u8>`, and what does that say about choosing leaf size?

## Stretch goals

1. **`Arc` rope + `Send`:** swap `Rc` for `Arc`, add a test that edits on a background thread while the UI thread reads an older snapshot (preview of [Module 09](../modules/09-concurrency/README.md)).
2. **Grapheme clusters** without crates: handle combining marks `U+0300..U+036F` in cursor movement; explain why `char` is still not "what the user sees".
3. **Byte-offset to line/column index with SIMD-free counting:** count newlines in leaves with `u64` word tricks (`from_ne_bytes`) and measure (preview of [Module 13](../modules/13-performance-engineering/README.md)).
4. **Zero-copy iteration:** implement `Rope::chunks(&self) -> impl Iterator<Item = &str>` using an explicit stack of `&Node` (lifetimes tied to `&self`), then `bytes()` and `chars()` on top without allocating.
5. **Piece table** as a third engine and compare memory behaviour in the benchmark table.
6. **Unsafe gap buffer** over `MaybeUninit<u8>` that never zero-initialises the gap; write the safety argument for each `unsafe` block (preview of [Module 11](../modules/11-unsafe-and-internals/README.md)) and run it under Miri.

## Further reading

* The Rust Book: ch. 4 (ownership, slices), ch. 8.2 (strings and UTF-8), ch. 15 (`Box`, `Rc`, `RefCell`).
* std docs: `str::is_char_boundary`, `slice::copy_within`, `Rc::make_mut`, `Rc::ptr_eq`, `Cow`, `Vec::capacity`.
* Boehm, Atkinson, Plass, *Ropes: an Alternative to Strings* (1995).
* std docs: the "Representation" section of `Option` for why `Option<Rc<T>>` is pointer-sized.
