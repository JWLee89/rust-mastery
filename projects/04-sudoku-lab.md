# Project 04 — `sudoku-lab`: a Sudoku parser, validator, and two-generation solver

You will model a Sudoku board with fixed-size arrays and newtypes, validate it with iterators that borrow the board,
and then solve it **four times**: by value with `Copy` snapshots, in place through `&mut` with undo, iteratively with an
explicit undo stack, and finally with bitmask candidates, most-constrained-cell choice, and constraint propagation. Same
puzzle, same answer, four different ownership stories, plus numbers to show what each costs. The lesson is not
Sudoku; it is what `Copy`, `&mut`, reborrowing, and iterator lifetimes *feel like* when the same state is threaded through
millions of recursive calls.

**Difficulty:** ★★★. **Time:** 8-12 hours.
**Prerequisites:** [Module 01](../modules/01-basics/README.md), [Module 02 — ownership and borrowing](../modules/02-ownership-borrowing/README.md),
[Module 03 — structs, enums, patterns](../modules/03-structs-enums-patterns/README.md). A first look at iterator adaptors from
[Module 05](../modules/05-collections-iterators-closures/README.md) helps; this project will teach the rest in context.

## What you will learn

| Rust concept | Where it bites in this project | The question you must be able to answer afterward |
|---|---|---|
| Fixed-size arrays `[[Cell; 9]; 9]` | The board lives on the stack, 81 bytes, no allocation | Why is `[[u8; 9]; 9]` `Copy` while `Vec<Vec<u8>>` is not, and what does `let b2 = b1;` do for each? |
| `Copy` versus `Clone` | By-value backtracking copies the board at every level | When is a "move" a memcpy, and why does `derive(Copy)` require every field to be `Copy`? |
| Newtypes with private fields | `Cell(u8)`, `Candidates(u16)`, `Pos` | What invariants does a newtype protect that a raw `u8` cannot, and what does it cost at runtime? |
| `&mut` through recursion | `fn solve(board: &mut Board, ..)` calling itself | What is an implicit reborrow, and why does passing `board` twice in a loop not "move" it? |
| Exclusive versus shared borrows | Reading peers while writing a cell | Why does `for x in board.row(0) { board[..] = .. }` fail, and what are three restructurings? |
| `impl Iterator` in return position | `row()`, `col()`, `box_()`, `empties()`, `peers()` | What does `+ '_` mean, and why did edition 2024 make it unnecessary? |
| `Option` combinators | `Candidates::single`, `position`, `min_by_key`, `filter`, `zip`, `?` | When is `?` on an `Option` the right tool and what does it return? |
| Bit manipulation as data structure | Candidate sets in a `u16` with `count_ones`, `trailing_zeros`, `x & (x - 1)` | How do you iterate set bits without a loop over all 9 positions? |
| Operator traits | `BitAnd`, `Not`, `Index<Pos>` for your types | Which invariant does `!` threaten on `Candidates`? |
| Undo discipline | Place/unplace, explicit stack of frames | How do you prove "board after undo equals board before"? (Write the test.) |

## Ground rules

1. **No crates; `#![forbid(unsafe_code)]`** in `src/`. (The single exception is the counting allocator in `tests/alloc.rs`, see Acceptance.)
2. **No `unwrap`/`expect`/`panic!`/unchecked indexing in `src/` for anything derived from user input.** Indexing with a `Pos` that your own types guarantee is in range is fine; say why in one comment on the `Index` impl.
3. **Board is `[[Cell; 9]; 9]`, never `Vec`.** Candidate sets are bitmasks, never `HashSet`/`Vec<u8>`.
4. **No `.clone()` on `Board` anywhere.** `Board` derives `Copy`; a copy is spelled `let saved = *board;` or passing by value, so every duplication is visible as an assignment. (If a type is `Copy`, calling `.clone()` on it is a clippy lint for a reason: write down which.)
5. **M4 and M5 solvers must not allocate in their recursive/iterative loop** (pushing a found solution into the result `Vec` of `solutions` is the one exception). Pre-size any `Vec` once.
6. `cargo clippy --all-targets -- -D warnings` clean at every milestone. Write the **Think first** answers in `DESIGN.md` before coding each milestone.

### Forbidden shortcuts (and why)

| Shortcut | Why it is off-limits |
|---|---|
| `Vec<Vec<u8>>` or `Vec<u8>` for the board | Avoids the `Copy`-versus-move lesson and puts an allocation in every snapshot |
| `HashSet<u8>`/`BTreeSet` for candidates | Hides the bit tricks that make propagation cheap; each op becomes a hash lookup |
| `.iter().collect::<Vec<_>>()` to dodge a borrow error | It is the "silencing" move; first write the error code and say what the compiler protects (Lab 2) |
| `RefCell<Board>` or `Rc<RefCell<..>>` to share mutable state | You have not earned interior mutability; exclusive `&mut` threading is the lesson |
| `as usize` on a digit to index an array | Use `Candidates` methods taking `u8` 1..=9 and *one* private conversion with a comment |
| Looking at a published solver's code | You will want the clever structure; derive it from the questions below |

## Concept labs (do these BEFORE the milestone that needs them)

### Lab 1 — moves versus copies of a board (broken on purpose; before M1)

```rust
struct Board { cells: [[u8; 9]; 9] }
fn main() {
    let b1 = Board { cells: [[0; 9]; 9] };
    let mut b2 = b1;
    b2.cells[0][0] = 5;
    println!("{} {}", b1.cells[0][0], b2.cells[0][0]);
}
```

**Predict:** the error code and what the compiler says about `b1`.
**Run it.** `E0382` borrow of moved value: `b1.cells` (a `Board` is not `Copy`, so `let mut b2 = b1;` is a *move*).
**Fix it two ways:** (a) `#[derive(Clone, Copy)]` on `Board`; (b) leave it non-`Copy` and call `.clone()` (derive `Clone` only). After (a) print `std::mem::size_of::<Board>()` (expect `81`) and `size_of_val(&vec![vec![0u8; 9]; 9])` (expect `24`: why is that not 81?).
**Explain:** a `Copy` type is duplicated bitwise on assignment, so both bindings remain valid; a non-`Copy` type is moved and the source is dead. Where would your solver prefer `Copy` semantics and where does it make you nervous (think: a 10 000-byte board)?

### Lab 2 — mutation during iteration (broken on purpose; before M2)

```rust
fn main() {
    let mut v = vec![1u8, 2, 3];
    for x in v.iter() {
        if *x == 2 { v.push(9); }
    }
}
```

**Predict:** the error code, and which two lines the message points at.
**Run it.** `E0502` cannot borrow `v` as mutable because it is also borrowed as immutable.
**Fix it two ways** and note what each costs: (a) iterate by index (`for i in 0..v.len()`, noting that the range was fixed up front); (b) collect the changes into a second `Vec`, then `extend` after the loop. Then explain what *would have happened* in C++: an iterator invalidation. That is the bug E0502 prevents.
**Explain:** an iterator holds a shared borrow of the whole collection for its entire life. In your project the analogue is `for c in board.row(0) { board[pos] = ... }`; you will restructure by *finishing the read first* (copy out a `Cell`, which is `Copy`), then writing.

### Lab 3 — `impl Iterator` and what it captures (before M2)

```rust
struct Board { cells: [[u8; 9]; 9] }
impl Board {
    fn row(&self, r: usize) -> impl Iterator<Item = u8> {
        self.cells[r].iter().copied()
    }
}
fn main() {
    let b = Board { cells: [[1; 9]; 9] };
    println!("{}", b.row(0).map(u32::from).sum::<u32>());
}
```

**Predict:** will it compile under `--edition 2024`? Under `--edition 2021`?
**Run it** with both: 2024 compiles and prints `9`; 2021 fails with `E0700` (hidden type captures a lifetime that does not appear in bounds).
**Fix the 2021 version** by writing `+ '_` after the `Iterator` bound.
**Explain:** the returned iterator borrows `self` (it points into `self.cells`), so its type must say so. Edition 2024 captures all in-scope lifetimes in return-position `impl Trait` by default. Now ask: what does the *caller* lose, for as long as the iterator lives? (Try calling `b.cells[0][0] = 2` between creating and consuming it.)

### Lab 4 — bit tricks and `Option` combinators (before M1)

```rust
fn main() {
    let m: u16 = 0b1_0000_0101;
    println!("{} {} {:#b}", m.count_ones(), m.trailing_zeros(), m & (m - 1));
    println!("{} {}", m.leading_zeros(), m & m.wrapping_neg());
    println!("{:?}", Some(4).filter(|x| x % 2 == 1));
    println!("{:?}", Some(2).zip(Some('a')));
    let mut o = Some(5);
    let t = o.take();
    println!("{:?} {:?}", o, t);
    let r: Result<u8, &str> = None.ok_or("empty");
    println!("{:?}", r);
    println!("{:?}", Some(3u8).and_then(|x| x.checked_sub(5)));
    println!("{:?}", Some(3).xor(None::<i32>));
}
```

**Predict:** every line (eight in total). Think of `m` as the set of digits `{1, 3, 9}`.
**Run it.** `3 0 0b100000100`, `7 1`, `None`, `Some((2, 'a'))`, `None Some(5)`, `Err("empty")`, `None`, `Some(3)`.
**Explain:** `count_ones` is the set's size; `trailing_zeros` is the index of the lowest member; `m & (m - 1)` removes the lowest member; `m & m.wrapping_neg()` isolates it. Those four sentences are your whole candidate-iteration toolkit. `take()` is how you move a value out of an `&mut Option` without breaking the invariant that the place always holds *something*. Which `Option` combinator would replace `if let Some(x) = ... { Some(f(x)) } else { None }`?

### Lab 5 — `&mut` through recursion, and one you break (before M4)

```rust
fn go(v: &mut Vec<u8>, depth: u8) {
    if depth == 0 { println!("{:?}", v); return; }
    for c in 0..2 {
        v.push(depth * 10 + c);
        go(v, depth - 1);
        v.pop();
    }
}
fn main() { let mut v = Vec::new(); go(&mut v, 2); println!("{}", v.len()); }
```

**Predict:** the four lines printed by `go`, then the last line.
**Run it.** `[20, 10]`, `[20, 11]`, `[21, 10]`, `[21, 11]`, then `0`.
**Explain:** `go(v, ...)` does not move `v`: passing a `&mut T` to a parameter of type `&mut T` is an implicit *reborrow*, so `v` is usable after the call. The push-recurse-pop shape is the entire "undo" discipline: every mutation is paired with its inverse on the same path, and the vector ends exactly as it began.
**Now break it:** between `v.push` and `go(v, ..)` add `let first = v.first();`, then use `first` *after* the recursive call. **Predict** the error (`E0502`) and say what bug it prevents. (The recursive call may reallocate `v`; `first` would dangle.) Fix it by copying the byte out (`v.first().copied()`).

## Requirements

**R1 — types.** `Cell(u8)` (0 = empty, 1..=9 digits; the field is private; `Cell::new(u8) -> Option<Cell>`, `Cell::EMPTY`, `Cell::digit(self) -> Option<u8>`). `Pos { row, col }` (both `0..9`), `Pos::box_index()`, `Pos::peers()` (the 20 distinct cells sharing a unit, excluding itself). `Candidates(u16)`: bits 0..9 for digits 1..=9; `ALL`, `EMPTY`, `contains`, `insert`, `remove`, `len`, `is_empty` (required: `len` without `is_empty` fails `clippy::len_without_is_empty` under `-D warnings`), `single() -> Option<u8>`, `iter()` in ascending order, and `BitAnd`, `BitOr`, `Not`. **Invariant:** bits 9..16 are always zero (state it; test it after `!`). `Board { cells: [[Cell; 9]; 9] }` derives `Clone, Copy, PartialEq, Eq, Debug`, with `Index<Pos>` and `IndexMut<Pos>`.

**R2 — parse and print.** `impl FromStr for Board`: ignore whitespace; `.` or `0` is empty; `1`-`9` are digits; anything else is `ParseBoardError::BadChar { ch, index }` (index counts non-whitespace characters); any count other than 81 is `ParseBoardError::Length { found }`. `Display`: nine lines of nine characters using `.` for empty; with the alternate flag (`{:#}`) a grid with `|` and `-` separators between boxes. Round trip: `b.to_string().parse() == Ok(b)`.

**R3 — units and validation.** `Board::row(r)`, `col(c)`, `box_(b)` and a general `unit(Unit)` each return `impl Iterator<Item = Cell>` borrowing the board; `Board::empties()` yields `Pos` of empty cells in row-major order. `Board::conflicts() -> Vec<Conflict>` where `Conflict { unit: Unit, digit: u8, first: Pos, second: Pos }` (derive `Clone, Copy, PartialEq, Eq, Debug` on `Unit` and `Conflict` so tests can compare them) lists every duplicated digit within a unit (a given digit appearing three times in a row yields at least the pairs you can justify; document your rule). `is_valid()` is `conflicts().is_empty()` without allocating (find a way); `is_solved()` is valid and has no empties.

**R4 — three naive solvers.** All try the first empty cell in row-major order and digits ascending, and all return the **same** solution and the **same** `Stats::nodes` (a node = one digit placement attempt that passed the legality check):
- `solve_by_value(board: Board, stats: &mut Stats) -> Option<Board>` (copy a snapshot per level);
- `solve_in_place(board: &mut Board, stats: &mut Stats) -> bool` (place, recurse, unplace);
- `solve_iterative(board: &mut Board, stats: &mut Stats) -> bool` (no recursion; explicit `Vec<Frame>` of `{ pos, next_digit }` pre-sized to 81).

**R5 — fast solver.** `State` holds the board plus `rows`, `cols`, `boxes: [Candidates; 9]` of **used** digits (or free digits; choose and justify). Candidate set of a cell = intersection of the three complements. Strategy: (1) propagate naked singles to a fixed point; (2) pick the empty cell with the fewest candidates (`min_by_key`); (3) recurse over its candidates with a snapshot of `State` (it is `Copy`). API: `solutions(board: &Board, limit: usize) -> Vec<Board>` (stops after `limit`), plus `classify(board) -> Solutions { None, Unique(Board), Multiple(Board, Board) }`. A contradiction found during propagation (a cell with zero candidates) backtracks immediately. Building the `State` from the givens must itself detect duplicate givens (placing a digit already in the row, column, or box mask): such a board has no solutions, so `solutions` returns an empty `Vec` and `classify` returns `Solutions::None`, never a panic.

**R6 — CLI.** `sudoku check FILE`, `sudoku solve [--algo naive|inplace|iterative|fast] FILE` (the flag may appear before or after `FILE`; default `fast`; the `nodes: N` line is printed on stdout after the grid for the three naive algorithms, and `fast` prints no `nodes` line unless you count its nodes too), `sudoku count FILE` (prints 0, 1, or "2+"), `sudoku bench FILE` (runs all algorithms, prints a table). `FILE` may be `-` for stdin. Exit 0 on success/solved, 1 on invalid or unsolvable, 2 on usage or parse error. For `count`, print the count and exit 0 for 1 or "2+", and exit 1 for 0 (unsolvable).

```text
$ cat wiki.txt
53..7....
6..195...
.98....6.
8...6...3
4..8.3..1
7...2...6
.6....28.
...419..5
....8..79
$ sudoku check wiki.txt
valid: 30 givens, 51 empty
$ sudoku solve wiki.txt --algo naive
534678912
672195348
198342567
859761423
426853791
713924856
961537284
287419635
345286179
nodes: 4208
$ sudoku count wiki.txt
1
```

Calibration (hard puzzles; your numbers for `nodes` with the exact search order of R4 should match, and these are the values all three naive solvers must reproduce):

| Puzzle (81 chars, `.` empty) | Naive `nodes` | Solution begins |
|---|---|---|
| `53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79` | 4 208 | `534678912...` |
| `8..........36......7..9.2...5...7.......457.....1...3...1....68..85...1..9....4..` | 49 558 | `812753649...` |
| `..............3.85..1.2.......5.7.....4...1...9.......5......73..2.1........4...9` | 69 175 316 | `987654321...` (needs `--release`) |

The last puzzle is built to defeat row-major brute force (the first row has no givens and the solution starts with `9 8 7 ...`). It takes seconds in release and would take minutes in debug; your fast solver should solve it in milliseconds. That ratio is your M5 result; record it in `DESIGN.md`.

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `Cell`, `Pos`, `Candidates`, `Board`, `FromStr`, `Display` (R1, R2) | Round trip; all error cases; `Candidates` invariant test after `!` |
| M2 | Unit iterators, `conflicts`, `is_valid`, `is_solved` (R3) | Invalid-board corpus (one duplicate in each of row, column, box) detected with the right `Unit`; zero-allocation `is_valid` |
| M3 | `solve_by_value` | Solves the first two calibration puzzles with `nodes` 4 208 and 49 558 |
| M4 | `solve_in_place` and `solve_iterative` | Identical solutions and `nodes` as M3 on 20 puzzles; undo test (board unchanged after a failed search); no allocation in the loop |
| M5 | `State`, propagation, MRV, `solutions`, `classify` (R5) | Third puzzle solved in release in under 100 ms; uniqueness tests (a puzzle with two solutions, an empty board with `limit = 2`) |
| M6 | CLI, `bench` table, `DESIGN.md` (R6) | Example session reproduces; benchmark table with nodes and time for all four algorithms |

**Think first / Checkpoint, per milestone.**

- **M1.** *Think first:* what is `size_of::<Cell>()` and why is `Cell(u8)` better than `u8` or `Option<u8>` for an empty square? Can `Candidates` be `Copy`, and what makes an operation on it infallible? *Checkpoint:* why is `Not` on `Candidates` the dangerous operator?
- **M2.** *Think first:* the return type of `col(c)` versus `row(r)` (one is a slice iterator, one is a mapped range: can they share a signature?). Who borrows whom, and for how long? *Checkpoint:* what exactly does `impl Iterator<Item = Cell>` hide, and what must the compiler still know about it?
- **M3.** *Think first:* the signature `fn solve(board: Board, ..) -> Option<Board>`: what is moved, what is copied, and where does a failed branch's board go? *Checkpoint:* how many bytes does one recursion level copy, and what did that buy you compared to M4?
- **M4.** *Think first:* what is the exact inverse of "place digit d at pos p", and who guarantees it runs on every path out of the loop (including early `return true`)? For the iterative version, what is the type of one `Frame` and when is it popped? *Checkpoint:* show the line where a reborrow happens and say why the board is still usable after the call.
- **M5.** *Think first:* which three arrays change when you place a digit, and what is the cheapest way to restore them on backtrack: a snapshot or an inverse update? What is the stopping condition of propagation? *Checkpoint:* why is the `State` copy per level cheap here, and when would it stop being cheap?
- **M6.** *Think first:* the CLI's error type: which of `ParseBoardError`, `std::io::Error`, and "unsolvable" are errors and which are normal results? *Checkpoint:* where does your code turn a value into an exit code, and why only there?

## Implementation guidance

### Suggested layout (signatures only)

```rust
// src/cell.rs
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub struct Cell(u8);
impl Cell { pub const EMPTY: Cell; pub fn new(d: u8) -> Option<Cell>; pub fn digit(self) -> Option<u8>; }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub struct Candidates(u16);
impl Candidates {
    pub const ALL: Candidates;
    pub fn contains(self, d: u8) -> bool;  pub fn insert(&mut self, d: u8);  pub fn len(self) -> u32;  pub fn is_empty(self) -> bool;
    pub fn single(self) -> Option<u8>;     pub fn iter(self) -> impl Iterator<Item = u8>;
}
impl BitAnd for Candidates { /* Output = Candidates */ }   impl Not for Candidates { /* mask to 9 bits */ }

// src/board.rs
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub struct Pos { pub row: usize, pub col: usize }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub struct Board { cells: [[Cell; 9]; 9] }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Unit { Row(usize), Col(usize), Box(usize) }  // Conflict derives the same
impl Board {
    pub fn unit(&self, u: Unit) -> impl Iterator<Item = Cell>;
    pub fn empties(&self) -> impl Iterator<Item = Pos>;
    pub fn conflicts(&self) -> Vec<Conflict>;
}
impl Index<Pos> for Board { type Output = Cell; /* ... */ }   impl IndexMut<Pos> for Board { /* ... */ }
impl FromStr for Board { type Err = ParseBoardError; /* ... */ }

// src/naive.rs
#[derive(Default)] pub struct Stats { pub nodes: u64, pub backtracks: u64 }  // backtracks = number of un-placements; not part of the cross-solver equality check
pub fn solve_by_value(board: Board, stats: &mut Stats) -> Option<Board>;
pub fn solve_in_place(board: &mut Board, stats: &mut Stats) -> bool;
pub fn solve_iterative(board: &mut Board, stats: &mut Stats) -> bool;

// src/fast.rs
#[derive(Clone, Copy)] struct State { board: Board, rows: [Candidates; 9], cols: [Candidates; 9], boxes: [Candidates; 9] }
pub fn solutions(board: &Board, limit: usize) -> Vec<Board>;
```

### Decisions to make and justify

1. **`Pos { row, col }` or a flat index `0..81`?** Flat makes peers and `[Cell; 81]` easy and kills 2D indexing; 2D makes box math obvious. The spec fixes `[[Cell; 9]; 9]` for the board; does that decide `Pos`?
2. **How do `row`, `col`, `box_` share one return type?** Three different iterator types cannot be returned from one `match` without boxing or a common adaptor. Options: one `unit(Unit)` that maps `0..9` to `Pos`, then to cells (one closure type); an enum iterator; `Box<dyn Iterator>`. Weigh allocation, type complexity, and speed, and pick.
3. **Value, `&mut`, or explicit stack?** You implement all three on purpose. Predict which is fastest *before* measuring; explain any surprise (the copy is 81 bytes; the machine is good at that).
4. **Used-digit masks or free-digit masks in `State`?** Which makes "candidates of a cell" a single `&`, which makes "place a digit" a single `|`?
5. **Undo versus snapshot in the fast solver.** Snapshot: `let saved = state;`, recurse on `&mut state`, `state = saved;`. Undo: reverse every propagation you made, which needs a log. At what board size or per-level state size would you switch?
6. **What does propagation return?** A `bool`? A `Result<(), Contradiction>`? Consider what `?` buys you if contradiction is an error value.

### Compiler errors you WILL hit

| Error | Why the compiler is right | Shape of the fix |
|---|---|---|
| `E0382` use of moved value `board` after passing it by value | `Board` is not `Copy`, so the first call moved it | `#[derive(Clone, Copy)]` on `Board`, after making its parts `Copy` |
| `E0502` cannot borrow `*self` as mutable because it is also borrowed as immutable (reading a row while writing a cell) | The row iterator borrows the entire board | Copy the needed `Cell`s into a local first (`let used: Candidates = ...;`) and finish the read before the write |
| `E0499` cannot borrow `board` as mutable more than once | Two live `&mut` to the same board (e.g. holding `let cell = &mut board[p];` across a recursive call that takes `board`) | Shorten the first borrow: assign through `board[p] = ...` and do not keep the reference |
| `E0700` / hidden type captures lifetime (2021 only) | `impl Iterator` borrows `&self`, and the return type did not say so | Edition 2024 does it for you; in 2021 write `+ '_` |
| `E0308` expected `Cell`, found `u8` (and vice versa) | The newtype is the point; there is no implicit conversion | Convert at the boundary with `Cell::new` or `.digit()`; do not make the field `pub` |
| `E0369` binary operation `&` cannot be applied to type `Candidates` | A newtype inherits no operators | `impl BitAnd for Candidates` (and `BitOr`, `Not`) |
| `E0204` the trait `Copy` cannot be implemented for this type (plus `E0277` for the missing `Clone`) | `derive(Copy)` needs every field type to be `Copy` (and `Clone`) | Derive `Clone, Copy` on `Cell`, `Candidates`, `Pos`, not just `Board` |
| `E0506` cannot assign to `board[p]` because it is borrowed | An outstanding `&board[p]` (e.g. from `peers().map(|q| &board[q])`) is still alive | End the shared borrow first (collect into a `Candidates`), then write |
| `E0599` no method named `iter` found for struct `Candidates` | Methods of the inner integer are not yours | Write `iter()` yourself; it returns `impl Iterator<Item = u8>` and owns a copy of the mask |

<details><summary>Hint 1: M2 sharing one return type (nudge)</summary>

If `unit(Unit)` is a `match` returning `self.cells[r].iter().copied()` in one arm and a mapped range in another, the arms have different types and the compiler rejects it (E0308 "`match` arms have incompatible types"). Instead make the *positions* the varying part: write `fn unit_positions(u: Unit) -> impl Iterator<Item = Pos>` as a single `(0..9).map(move |i| match u { ... })` expression, then map positions to cells in `Board::unit`. One closure type, one iterator type.
</details>

<details><summary>Hint 2: M4 undo (concept pointer)</summary>

The in-place solver has exactly three operations on the board: set a cell to a digit, recurse, set the cell back to `Cell::EMPTY`. If the recursive call returns `true`, you do **not** unset (the board must hold the solution). If it returns `false`, you unset *then* try the next digit. After the loop, when all digits failed, the cell must already be empty: check that your control flow guarantees it on every path. Write the test "a failed search leaves the board bit-for-bit unchanged" before the solver.
</details>

<details><summary>Hint 3: M4 explicit stack (concept pointer)</summary>

A recursive call's locals are a stack frame; an explicit `Frame` is that frame as data. What are the locals of `solve_in_place` at the moment of the recursive call that you need *after* it returns? (the position, and which digit to try next). Loop: look at the top frame; try its next digit; if one fits, place it and push a frame for the next empty cell; if none remain, clear the cell and pop. When the stack is empty, there is no solution; when there is no next empty cell, you are done.
</details>

<details><summary>Hint 4: M5 propagation (shape of solution)</summary>

If the masks hold *used* digits, a cell's candidates are the complement of the union of its three masks (this is why `Not` must mask to 9 bits). Repeat while something changed: for each empty cell compute candidates; none means contradiction (return early); exactly one (`single()`) means place it and update the masks. The `Option` from `single()` drives the control flow. Choosing the branch cell is `empties().min_by_key(|p| candidates(p).len())`: look up what `min_by_key` returns when the iterator is empty and what that means for "solved".
</details>

## Acceptance criteria

- `cargo test` and `cargo test --release` pass; `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean.
- Tests that must exist: parse error cases (80 chars, 82 chars, letter in the middle, with and without embedded newlines); `Display`/`FromStr` round trip; `Candidates` invariant after `!`, `single` on empty/one/many; each `Unit` iterator yields exactly the expected 9 cells for every index (compare against a hand-written table); `conflicts` on a puzzle with a row duplicate, a column duplicate, and a box duplicate; three naive solvers agree on solution and `nodes` for at least 20 puzzles (two calibration puzzles included); in-place failed search leaves the board unchanged; `solutions(&empty_board, 2).len() == 2`; a puzzle with 16 givens classified `Multiple`; an invalid puzzle (duplicate givens) is `None` without panicking.
- **No-alloc check:** `tests/alloc.rs` installs a counting `#[global_allocator]` (wrap `std::alloc::System`; count calls to `alloc`, `alloc_zeroed` and `realloc` in a counter (a `Vec` that grows calls `realloc`, so counting only `alloc` would miss it): this needs a small `unsafe impl GlobalAlloc`, the only `unsafe` in the project, and your `src/` stays `forbid(unsafe_code)`) and asserts that `solve_in_place` on the second calibration puzzle performs zero allocations between start and end of the call, and that `solve_iterative` allocates at most once. **Parallel-test trap:** `cargo test` runs tests on several threads and the harness itself allocates, so a single global counter shared with other tests (or with the harness) races and gives flaky nonzero counts. Keep both assertions in one `#[test]` function in `tests/alloc.rs` (no other tests in that file), or count per thread with a `thread_local!` whose initializer is a `const` `Cell<usize>` (it must not allocate itself).
- In `--release`, the third calibration puzzle is solved by the fast solver in under 100 ms.
- `grep -rn "clone()" src/` returns nothing for `Board`; `grep -rnE "unwrap\(|expect\(" src/` returns nothing outside tests.
- `DESIGN.md` includes the benchmark table (algorithm, nodes, time, allocations) and answers to every Think-first and Reflection question.

## Reflection (write in DESIGN.md)

1. Why is `Board` `Copy` fine at 81 bytes but a bad idea at 10 KB, and where exactly does the trade-off flip? Which of your solvers' costs scale with it?
2. In Lab 5, why does `go(v, depth - 1)` not move `v`? Explain implicit reborrowing in terms of what the compiler creates at the call site, and what would change if the parameter type were `Vec<u8>`.
3. What would break if `Candidates::not` did not mask to 9 bits? Describe one concrete wrong answer you would see from `len()` or `single()`.
4. Explain, using a specific line of your M2 code, why returning `impl Iterator<Item = Cell>` from `&self` ties the result to the board, and what the caller can no longer do while holding it. Which edition-2024 behavior is involved?
5. What would break if you changed `Cell(u8)`'s field from private to `pub`? Name one invariant that stops being guaranteed and one place in the solver that would have to start defending itself.
6. Compare the three naive solvers: which allocates, which copies, which mutates through a reference? Predict their relative speed and then explain what you observed, including any surprise.
7. How would you write the by-value solver in Python or Java (a list of lists, aliasing, deep copies) and what bug class does Rust's `Copy` versus move distinction eliminate (hint: a snapshot that silently shares rows with the original)?

## Stretch goals

1. **Hidden singles and naked pairs** in propagation; measure node counts on the Inkala puzzle before and after. Concept: closing over richer state with the same borrow structure.
2. **Puzzle generator**: remove givens from a solved grid while `classify` stays `Unique`; hand-rolled PRNG (xorshift). Concept: `FnMut` closures and iterators as generators ([Module 05](../modules/05-collections-iterators-closures/README.md)).
3. **`Board<const N: usize>` for 4x4 and 16x16**: replace constants with const generics, and see which types stay `Copy`. Concept: const generics and where array sizes live in types (preview of [Module 06](../modules/06-traits-generics/README.md)).
4. **Parallel search**: split the first branching cell's candidates over `std::thread::scope` threads, each with its own `State` copy, first solution wins via `AtomicBool`. Concept: why `Copy` state makes this embarrassingly safe (preview of [Module 09](../modules/09-concurrency/README.md)).
5. **Bitboard `State` of 27 `u16`s as `[Candidates; 27]`** indexed by unit id, with a lookup table of the three units per cell built in a `const fn`. Concept: `const` evaluation and removing arithmetic from the hot loop (Module 13).
6. **Make `solve` generic over a `Strategy` trait** (`trait Strategy { fn pick(&self, s: &State) -> Option<Pos>; }`) with first-empty and MRV implementations; compare static and dynamic dispatch. Concept: traits and monomorphization (Module 06).

## Further reading

- The Rust Book: ch. 4 (ownership, references), ch. 5 (structs), ch. 6 (`Option`), ch. 10 (generics, lifetimes), ch. 13.2 (iterators).
- The Rust Reference: "Array types", "Copy" (the trait), "Type coercions", "Lifetime elision", and the 2024 edition guide chapter on "RPIT lifetime capture rules".
- std docs: `u16::count_ones`, `u16::trailing_zeros`, `Option::take`, `Iterator::min_by_key`, `std::ops::{Index, IndexMut, BitAnd, Not}`, `std::alloc::GlobalAlloc`.
- Rust by Example: "Operator overloading", "Iterator::any".
- Peter Norvig, "Solving Every Sudoku Puzzle" (the constraint-propagation idea, in Python; read it only *after* M5).
