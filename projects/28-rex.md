# Project 28 — `rex`: a regex engine from scratch, three ways

You will build a regular-expression engine twice over, then race the two: a **backtracking matcher** (simple, and exponential on adversarial input) and a **Thompson NFA simulation** in the style of Pike's VM (linear time), topped by a **lazily built DFA** that caches state sets. You will watch `(a+)+b` take seconds on about 25 characters in one engine and microseconds in the other, and you will be able to explain why in terms of data structures rather than slogans.

Why this is a good vehicle: a regex engine is a small compiler (text → AST → program) plus two interpreters, so it exercises recursive enums, index-based arenas, set-like `Vec`s, `HashMap` keys built from collections, iterators that borrow from two sources, and an API (`Regex::new -> Result`) that must not panic on user input. It is also the cleanest place to *measure* an algorithmic claim.

**Difficulty:** ★★★★☆  **Estimated time:** 20–30 hours over 2–3 weeks  **Std only.**

**Prerequisites:** [03 structs, enums, patterns](../modules/03-structs-enums-patterns/README.md), [04 errors, modules, testing](../modules/04-errors-modules-testing/README.md), [05 collections, iterators, closures](../modules/05-collections-iterators-closures/README.md), [07 lifetimes](../modules/07-lifetimes/README.md). Module [13 performance](../modules/13-performance-engineering/README.md) is needed for milestones M5–M6 (benchmarking, cache behaviour). Module [14 API design](../modules/14-idioms-api-design/README.md) helps with M1 and M7.

---

## What you will learn

| Rust concept | Where it bites in this project | Question you must answer afterward |
|---|---|---|
| Recursive enums and `Box` | The AST has `Concat(Ast, Ast)`; the compiler refuses it | Why does the compiler need a *size* for every type, and what exactly does `Box` change? |
| Pattern matching through references | Walking `&Ast` binds `&Box<Ast>`, not `Box<Ast>` | What is the type of each binding in `match &node`, and what does default binding mode do? |
| Arenas and indices vs references | NFA program is a `Vec<Inst>` with `usize` jumps, patched after emission | Why can a graph with cycles not be built from `&` or `Box` without `Rc`, and what does an index give up in exchange? |
| Mutable borrow splitting | Patching instruction `i` while reading instruction `j` | Why does `&mut v[0]` plus `&mut v[2]` fail, and what are the three ways out? |
| Hashing and `Borrow` | `HashMap<Vec<usize>, StateId>` queried with `&[usize]` | Why can a `Vec<usize>` key be looked up by a slice, and what must hold for `Hash` and `Eq` to agree? |
| Lifetimes on iterators | `find_iter` borrows the regex *and* the haystack | When two lifetimes are in play, what does elision refuse to guess? |
| `Result`-returning constructors | `Regex::new` must reject `(`, `*a`, `[z-a]` without panicking | What belongs in an error enum, and what in a panic? |
| Performance reasoning | Exponential vs linear vs cached transitions | How do you know a speedup is caused by what you think it is? |
| Determinism in tests | LCG-generated patterns and haystacks, two engines compared | What makes a differential test trustworthy, and what class of bug can it never find? |

---

## Ground rules

1. **No `unwrap()`/`expect()`/indexing-that-can-panic in the library on user-controlled data** (pattern or haystack). Parser and compiler return `Result`. `unwrap` on an invariant you can prove is allowed only with a `// INVARIANT:` comment.
2. **No `clone()` on an AST or program to silence the borrow checker** until you have written, in a comment, which borrow was rejected and why. Cloning a `Copy`-sized `usize` is fine.
3. **No `Rc<RefCell<_>>`** anywhere. Graphs are indices into a `Vec`.
4. **Std only.** No `regex`, `regex-syntax`, `aho-corasick`, `nom`.
5. `cargo clippy --all-targets -- -D warnings` clean from the first commit.

**Forbidden shortcuts (and why):**

- `str::find`, `str::contains`, `str::split` *inside the matcher* — you would be borrowing the answer. They are fine in tests and benchmark harnesses.
- `Vec::contains` for the "already in this state set" check in the NFA simulation — it makes the engine quadratic and hides the reason sparse sets exist. Use a sparse set or a per-step generation-stamped `Vec<usize>` (see Implementation guidance).
- Parsing the pattern with `split`/`replace`/regex-like string surgery. Hand-roll a recursive-descent parser over `Peekable<CharIndices>` so you feel how precedence is encoded as *function call structure*.
- `HashSet<usize>` as the NFA state set in M4. It works, but iteration order is random, and you will need ordered, deterministic sets for priorities and for DFA state keys.
- Deriving `Debug` and calling it "the AST printer". Write `Ast::to_pattern(&self) -> String` (round-trip) so you test the parser against an independent oracle.

---

## Concept labs (do these BEFORE the milestone that needs them)

Type each snippet from scratch, don't paste. Write your prediction down first.

### Lab 1 — before M1: why `Concat(Ast, Ast)` is rejected

```rust
// check: E0072
enum Ast {
    Empty,
    Literal(char),
    Concat(Ast, Ast),
}
fn main() {}
```

**Predict:** which error code? What does the compiler say the type has? **Run it.** Then fix it **two different ways** (hint: one keeps the shape but adds indirection of a *fixed* size; the other changes the representation so a node refers to its children by number). **Explain:** `size_of::<Ast>()` would have to include itself. Write down, for each fix, what `size_of::<Ast>()` becomes and where the children now live.

### Lab 2 — before M1: what do you hold when you match a boxed tree?

```rust
// check: ok
enum Ast {
    Lit(char),
    Cat(Box<Ast>, Box<Ast>),
}
fn type_of<T>(_: &T) -> &'static str {
    std::any::type_name::<T>()
}
fn main() {
    let a = Ast::Cat(Box::new(Ast::Lit('x')), Box::new(Ast::Lit('y')));
    match &a {
        Ast::Cat(l, _) => println!("{}", type_of(&l)),
        Ast::Lit(c) => println!("{}", type_of(&c)),
    }
    match a {
        Ast::Cat(l, _) => println!("{}", type_of(&*l)),
        Ast::Lit(_) => {}
    }
}
```

**Predict:** the two printed lines (module path prefix aside). **Run it.** **Explain:** match ergonomics gives `&Box<Ast>` when you match on a reference; `&**l` or `l.as_ref()` reaches the `&Ast`. Then change `match a` to `match &a` in the second match and predict what `type_of(&*l)` prints now.

### Lab 3 — before M2: two mutable borrows of one `Vec`

```rust
// check: E0499
fn main() {
    let mut states = vec![1usize, 2, 3];
    let a = &mut states[0];
    let b = &mut states[2];
    *a += *b;
}
```

**Predict:** the error code and *which line* the compiler points at as the second borrow. **Run it.** Fix it **two different ways**: one that never holds two borrows (what does `usize: Copy` allow?) and one that proves disjointness to the compiler (`split_at_mut`). **Explain:** the borrow checker reasons about the *variable* `states`, not about indices; indices are runtime values.

### Lab 4 — before M5: keys built from collections

```rust
// check: ok
use std::collections::HashMap;
fn main() {
    let mut m: HashMap<Vec<usize>, u32> = HashMap::new();
    m.insert(vec![1, 2], 7);
    let probe = [1usize, 2];
    println!("{:?}", m.get(&probe[..]));
    println!("{:?}", m.get(&[2usize, 1][..]));
    let mut sorted = vec![2usize, 1];
    sorted.sort();
    println!("{:?}", m.get(&sorted[..]));
}
```

**Predict** three lines. **Run it.** **Explain:** `Vec<T>: Borrow<[T]>`, so lookups take a slice without allocating; `Vec` equality is *ordered*. For a DFA, decide whether state-set order is part of a state's identity (it is, in leftmost-first semantics — find out why in M5's Think first).

### Lab 5 — before M7: an iterator that borrows two things

```rust
// check: E0106
struct Matches<'r, 'h> {
    re: &'r str,
    hay: &'h str,
}
fn find_iter(re: &str, hay: &str) -> Matches {
    Matches { re, hay }
}
fn main() {}
```

**Predict** the code and what the compiler says it cannot do. **Run it.** Fix it **two ways**: name both lifetimes; or use a single `'a` for both and say in a comment what you lost (hint: what must hold for the *regex* if the iterator is returned from a function whose `hay` is a short-lived `String`?). **Explain:** elision only has rules for one input lifetime or for `&self`.

---

## Requirements

**R1 — Syntax.** `Regex::new(pattern: &str) -> Result<Regex, Error>` accepts: literals; `.` (any char except `\n`); concatenation; alternation `a|b`; groups `(...)` (capturing) and `(?:...)`; repetition `*`, `+`, `?` (greedy), and lazy variants `*?`, `+?`, `??`; classes `[abc]`, `[a-z0-9_]`, `[^...]`; escapes `\d \w \s \D \W \S` and `\.` `\\` `\n` `\t` plus any escaped punctuation; anchors `^` and `$` (start/end of *haystack* only). Counted repetition `{n}`, `{n,}`, `{n,m}` is **R1b** (do it in M3 by AST desugaring, not by extending the matchers; keep the count in the AST until then, or `to_pattern` cannot round-trip it).

**Pinned details** (the spec used to leave these open, and your M1 tests need one answer): empty alternatives and empty groups are legal (`a|`, `()`, `(|a)+`); a `]` that is the *first* item of a class is a literal, so `[]` and `[^]` are `UnclosedClass`; a trailing `-` is literal (`[a-]` is fine); `*`, `+`, `?`, `{` where an atom is expected are `NothingToRepeat`; `{` after an atom must start a valid `{n}`/`{n,}`/`{n,m}` (anything else, `n > m`, or a count too large to fit your integer type, is `BadRepeat`); `\` followed by an ASCII letter or digit other than `d w s D W S n t` (for example `\q`, and `\b` since word boundaries are out of scope) is `BadEscape`, so add that kind. `UnclosedGroup` and `UnclosedClass` report the offset of the opening `(` / `[`; `UnexpectedClose` the offset of the `)`; `TrailingBackslash` the offset of the `\`; `BadClassRange` the offset of the range's low end; `BadRepeat` the offset of the `{`.

**R2 — Errors.** Every malformed pattern returns `Err(Error)` carrying the *byte offset* and a kind: `UnclosedGroup`, `UnexpectedClose`, `NothingToRepeat`, `BadClassRange`, `UnclosedClass`, `TrailingBackslash`, `BadEscape`, `BadRepeat`, `TooBig` (nesting depth or program size exceeds a limit you pick; a pattern like `(a{1000}){1000}` must be rejected before it allocates a million instructions). `Error: std::error::Error + Display`. Nothing in the library panics on any `&str` input; R9 checks this.

**R3 — API.**
```rust
impl Regex {
    pub fn new(pattern: &str) -> Result<Regex, Error>;
    pub fn is_match(&self, haystack: &str) -> bool;
    pub fn find<'h>(&self, haystack: &'h str) -> Option<Match<'h>>;
    pub fn find_iter<'r, 'h>(&'r self, haystack: &'h str) -> FindIter<'r, 'h>;
}
impl<'h> Match<'h> { pub fn start(&self) -> usize; pub fn end(&self) -> usize; pub fn as_str(&self) -> &'h str; }
```
Spans are **byte offsets on `char` boundaries**; `as_str` is a zero-copy slice of the haystack (its lifetime is the haystack's, not the match's).

**R4 — Semantics (leftmost-first, Perl-style).** The match returned is the one that starts earliest; among those starting there, the one a backtracker would find first (alternatives left to right, greedy quantifiers prefer more). Examples: `a|ab` on `ab` → `a`; `a*?` on `aaa` → empty match at 0; `(a|ab)(c|bcd)` on `abcd` → `abcd`.

**R5 — Three engines behind one trait-free seam.** `Engine::Backtrack`, `Engine::Pike`, `Engine::Dfa`, selectable by `Regex::with_engine(pattern, engine)`; `Regex::new` picks the best. All three must return identical `find` results (R9). A forward DFA only reports match *ends*: for `find`, run it anchored at each candidate start in turn (quadratic worst case; the reverse-DFA stretch goal removes that).

**R6 — `find_iter` rule for empty matches.** After a match ending at `e`: the next search starts at `e`; an empty match whose start equals the previous match's end is skipped; after an empty match, advance by one *char* (not one byte). `a*` on `baaac` yields spans `0..0, 1..4, 5..5`. `\b`-style lookaround is out of scope.

**R7 — Catastrophic backtracking demo.** A binary `rex-bench` prints a table for `(a+)+b` against `"a"*n` for n = 10, 12, … until the backtracker exceeds 2 s (give the *backtracker module's* entry point a step budget and an `Err(Exhausted)`/`BudgetExceeded`; the other engines have none), with all three engines in columns. The Pike column must be flat-ish (linear in n·|program|). `Regex::find` returns `Option`, so a budget cannot surface through it: let the bench call the backtracker directly, and have `Engine::Backtrack` through `Regex` run unbudgeted. Reference numbers (release, Apple silicon, one start position's worth of work times the start positions): about 15M steps at n = 20, 235M at n = 24, 4x per +2. **Pitfall:** `(a*)*b` is *not* exponential under the path guard of Hint 3 (about 4.5·n² steps total, because re-entering the inner loop at the position it just exited is cut as an empty cycle). It is exponential only under a Perl-style guard that cuts a loop iteration which consumed nothing (see Hint 3 and R9). Measure both and explain the difference.

**R8 — Program dump.** `rex --dump 'a(b|c)*d'` prints the NFA program one instruction per line with its index, e.g. `3: split 4, 7`. Format is yours; it is tested for *stability* by one golden test.

**R9 — Differential fuzzing with a hand-rolled LCG.** A test generates ≥ 20,000 `(pattern, haystack)` pairs from a grammar over alphabet `{a,b,c}` (haystacks of length 0..8; give the backtracker a step budget and count, rather than fail on, exhausted cases) using an LCG (`x = x * 6364136223846793005 + 1442695040888963407`, wrapping; use the high bits, the low bits of an LCG are poor), runs all engines, and asserts equal `is_match` and `find`. Include nullable loops in the grammar (`(a*)*`, `(|a)+`, `(a|)*?`, anchors under `*`): that is where engines disagree. **Empty-loop semantics must be identical across engines.** The Hint 3 path guard agreed with Pike and the DFA on all 30,000 generated cases in the reference run; a Perl-style "iteration consumed nothing" guard disagreed on about 17 of 30,000 (for example `((([ab]+))|.*?)+|\w{1,2}` on `accbbb`: 0..1 versus 0..2). Pick one guard, say so in `DESIGN.md`, and restrict the generator if you pick the Perl one. Failures print the seed, pattern and haystack. Also: 20,000 *random byte strings decoded with `String::from_utf8_lossy`* as patterns must return `Ok` or `Err`, never panic.

**Example session** (plain `rex PATTERN HAYSTACK` prints one line, `no match` when there is none; the `--all-engines` flag and its report format are yours to define, this is the shape)
```text
$ rex 'a(b|c)*d' 'xxabcbdyy'
2..7 "abcbd"
$ rex --all-engines '(a+)+b' "$(printf 'a%.0s' {1..40})"
backtrack: BudgetExceeded after 50000000 steps
pike:      no match (0.04 ms)
dfa:       no match (0.01 ms)
```

---

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | Parser to AST + `to_pattern` round-trip + `Error` | 40+ valid patterns round-trip; 30+ malformed patterns each give the *specific* error kind and offset |
| M2 | Compile AST to an NFA program (`Vec<Inst>`) | R8 dump works; hand-checked programs for 6 patterns match your whiteboard drawing |
| M3 | Backtracking matcher (the oracle) | all R4 examples pass; step budget works; empty-loop guard proven by `(a*)*` and `(|a)+` tests |
| M4 | Pike NFA simulation, leftmost-first, linear | same test-suite as M3 passes; `(a*)*b` on 10 000 `a`s finishes in milliseconds |
| M5 | Lazy DFA with cached states | `is_match` and anchored-end search agree with M4; cache hit rate printed; state limit with flush |
| M6 | `find_iter`, benchmarks, differential fuzz | R6, R7, R9 green |
| M7 | Public API pass | docs on every public item with a doctest; `Regex: Send + Sync` asserted by a compile-time test |

*Rough effort per milestone:* M1 4h, M2 3h, M3 4h, M4 4h, M5 4h, M6 3h, M7 2h (about 24 h).

**Think first / Checkpoint** (answer the first in `DESIGN.md` *before* coding the milestone; answer the second aloud or in writing *after*):

- **M1.** *Think first:* Write the grammar as EBNF with one rule per precedence level (alternation < concatenation < repetition < atom). What does each rule become as a function, and what does each function return on `Err`? *Checkpoint:* why does `ab*` parse as `a(b*)`, and where in your code is that decided?
- **M2.** *Think first:* Draw the program for `a*b` by hand using `Char`, `Split(x,y)`, `Jmp`, `Match`. Which instructions need an address that is not known when you emit them? How will you patch them without holding two `&mut`? *Checkpoint:* what are the invariants of a finished program (all targets in range, exactly one `Match`)? Can you check them in a `debug_assert`-ed `validate()`?
- **M3.** *Think first:* What is the type of the matcher's recursion state (pc, position)? Is the recursion depth bounded by pattern size, haystack size, or both? What happens to the stack on `a*` over a 1 MB string? *Checkpoint:* why does `(a*)*` loop forever on a naïve backtracker and what is the minimal guard?
- **M4.** *Think first:* A "thread" is `(pc, captures?)`. Why do you need *two* lists (current, next) and why must their order be preserved? How do you add a state to a list at most once per step in O(1) without clearing an O(n) array each step? *Checkpoint:* why is Pike O(|haystack| × |program|) even for `(a*)*b`?
- **M5.** *Think first:* What is a DFA state *here* — a set, a list, or a list plus a flag? How does leftmost-first priority survive determinisation? What is the memory ceiling, and what do you do when the cache is full? *Checkpoint:* give an input that makes the lazy DFA build a new state at every byte, and say what your engine does then.
- **M6.** *Think first:* What does `FindIter` own and what does it borrow? Which type holds the "last match end"? *Checkpoint:* explain the `a*` on `baaac` result span by span.
- **M7.** *Think first:* Which parts of `Regex` are immutable after `new`, and where would a *mutable* cache (the DFA states) live if `is_match` takes `&self`? *Checkpoint:* what did you choose (`RefCell`, `Mutex`, per-call scratch passed in, `&mut self`) and what does it cost the caller? (`RefCell<Dfa>` inside `Regex` makes `Regex: !Sync`, so it fails the `Send + Sync` acceptance test: find the error. If you use `Mutex`, `lock()` can return a poison error: handle it, do not `unwrap` it.)

---

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs        pub use; Regex, Match, FindIter, Error
src/ast.rs        enum Ast, ClassItem; fn to_pattern(&self) -> String
src/parse.rs      struct Parser<'p>; fn parse(pattern: &str) -> Result<Ast, Error>
src/compile.rs    enum Inst; struct Program { insts: Vec<Inst>, ncaps: usize, classes: Vec<Class> }
src/backtrack.rs  fn run(prog: &Program, hay: &str, start: usize, budget: &mut u64) -> Result<Option<usize>, Exhausted>
src/pike.rs       struct SparseSet; fn run(prog: &Program, hay: &str, start: usize) -> Option<(usize, usize)>
src/dfa.rs        struct Dfa; struct State { next: HashMap<char, StateId>, is_match: bool }
src/bin/rex.rs, src/bin/rex-bench.rs
tests/{parse,engines,fuzz}.rs
```
```rust
pub struct Parser<'p> { src: &'p str, chars: std::iter::Peekable<std::str::CharIndices<'p>> }
impl<'p> Parser<'p> {
    fn alternation(&mut self) -> Result<Ast, Error>;
    fn concat(&mut self) -> Result<Ast, Error>;
    fn repeat(&mut self) -> Result<Ast, Error>;
    fn atom(&mut self) -> Result<Ast, Error>;
}
pub enum Inst { Char(char), Any, Class(usize), Split(usize, usize), Jmp(usize), Save(usize), AssertStart, AssertEnd, Match }
```

### Decisions you must make and justify in `DESIGN.md`

- **`Box` tree or arena for the AST?** Box: pattern-matching is pleasant, `Drop` recursion is bounded by pattern depth (what if the pattern is `((((…` 100 000 deep? parse recursion overflows the *stack* first — decide a nesting limit and return `TooBig`). Arena: indices are `Copy`, no deep drop, but every access is `ast[i]`. Pick one; write what you gave up.
- **NFA state type:** `usize`, a `u32` newtype `StateId(u32)`, or `NonZeroU32`? Trade-off: memory per transition and the `Option<StateId>` niche versus ergonomics. Measure `size_of::<Option<_>>()` for each and record it.
- **Where does `Save`/capture bookkeeping live** if you do the capture stretch: per-thread `Vec<Option<usize>>` (allocation per thread) or a shared slot table with copy-on-write? Decide before M4 even if you implement it later.
- **DFA transition table:** `HashMap<char, StateId>` per state, `Vec<(char, StateId)>` sorted, or byte classes? Estimate memory for the pattern `[a-z]+` before choosing.
- **Who owns the mutable DFA cache** (M7 question above).

### Compiler errors you WILL hit

- **E0072 recursive type has infinite size** (Lab 1): the compiler is right that no finite layout exists. Shape of fix: indirection with fixed size.
- **E0507 cannot move out of `*self`/borrowed content** when you `match self.ast { Ast::Cat(l, r) => … }` on a `&self`: matching by value tries to move the `Box`es out of a borrow. Shape: match on `&self.ast` (default binding modes) or on `*self` with `ref`.
- **E0499/E0502 in the compiler pass:** `let slot = &mut self.insts[i]; … self.insts.push(…)` — the `push` may reallocate and invalidate `slot`; the compiler is rejecting a would-be dangling pointer. Shape: keep indices, not references, across emissions; patch with a short-lived `self.insts[i] = …` assignment.
- **E0382 borrow of moved value** when you pass the `Program` by value into a matcher struct then use it again. Shape: matcher holds `&'p Program`; give it a lifetime parameter, or let `Regex` own the program and have engines take `&Program` per call.
- **E0106 missing lifetime specifier** on `FindIter` (Lab 5). **E0597 `haystack` does not live long enough** if you stash a `&str` of a local `String` in a long-lived `FindIter`: that one is *your* bug, not the compiler's.
- **E0308 `usize` vs `u32`** when you adopt a `StateId`: resist `as` casts everywhere; add `StateId::index(self) -> usize` and `TryFrom<usize>` (returning `TooBig`).

### Hints

<details><summary>Hint 1 (nudge): the parser is four functions</summary>
Each precedence level is one function that calls the next-tighter one in a loop. The only lookahead you need is `peek()`. If you find yourself needing to un-read a char, your function boundaries are wrong.
</details>

<details><summary>Hint 2 (concept): how a loop becomes a graph</summary>
`x*` is a `Split` whose first target is the start of `x` (greedy) and second is "after"; the end of `x` jumps back to the `Split`. `x*?` swaps the two targets of the same instruction. Priority is nothing more than *which target comes first*. Everything else about greediness follows from visiting targets in that order.
</details>

<details><summary>Hint 3 (concept): the empty-loop guard</summary>
In the backtracker, remember the input position at which you last *entered* a given loop instruction on the current path; if you come back to the same `(pc, pos)` without consuming, cut that path. A `visited: Vec<bool>` of size `prog.len() * (hay.len()+1)` does it and also *memoizes* (ask yourself: what does that do to the complexity, and why is it not what real backtrackers do?). Careful, even the path-only version is stronger than it looks: with `Split` re-entry cut at the same position, `(a*)*b` stops being exponential (the outer loop re-enters the inner `Split` at the position where it just left it). Use `(a+)+b` or `(a|aa)+b` for R7, and predict before measuring whether `(a*)*b` blows up.
</details>

<details><summary>Hint 4 (shape): the Pike step</summary>
`clist` and `nlist` are `SparseSet`s holding `pc`s in insertion order. A sparse set is `dense: Vec<usize>` + `sparse: Vec<usize>` where `i` is a member iff `sparse[i] < dense.len() && dense[sparse[i]] == i`. Clearing is `dense.clear()`. `addthread(list, pc)` follows `Jmp`/`Split`/`Save`/`Assert` (the epsilon closure; an explicit stack avoids deep recursion) and only appends "consuming" instructions and `Match` to the thread list. The *set* must record **every** pc you visit, including `Split` and `Jmp`, or an empty loop such as `(|a)*` never terminates and `(a*)*` goes exponential again. Each thread also needs the position where it started, or the engine cannot report the match start for an unanchored search. When you see `Match` in `clist`, stop processing lower-priority threads in that step: that single `break` implements leftmost-first.
</details>

<details><summary>Hint 5 (shape): a DFA state is the *ordered* closure</summary>
Key = the ordered `Vec<usize>` of consuming-instruction pcs (plus whether `Match` is in it). Transition on char `c`: step each pc in order, collect the next pcs through `addthread`, truncating after the first `Match` encountered in order. Two traps the reference run hit: a pending `AssertEnd` must stay in the state (resolve it in a separate end-of-input step, and cache that answer in the state), and the end-of-input closure must know whether the position is 0, or `$^` and `$+(\w?){2}^+?` on the empty haystack disagree with Pike (keep an at-start marker in the start state's key). Intern with `HashMap<Vec<usize>, StateId>`; store states in `Vec<State>`. Do the lookup with a reusable scratch `Vec` and `get(&scratch[..])` so a cache *hit* never allocates (Lab 4).
</details>

---

## Acceptance criteria

- `cargo test` green; ≥ 120 unit tests in parser/compiler/engines plus the R9 fuzz test running in under 10 s in release.
- `cargo clippy --all-targets -- -D warnings` clean.
- **Edge cases tested:** empty pattern; empty haystack; `^$` on `""`; `(|a)+`; `(a*)*`; `a**` is `Err(NothingToRepeat)` or accepted — your choice, documented; `[]`, `[^]`, `[a-]`, `[z-a]`; multi-byte haystack (`"héllo"` with `.`, spans on char boundaries, `as_str` never panics); pattern `\` ; 5000-deep nested groups returns `Err(TooBig)` without stack overflow.
- **Complexity checks as tests:** Pike on `(a*)*b` with n = 20 000 completes under 1 s in debug; the DFA state count after matching `[a-z]+` over 1 MB of letters is ≤ 3.
- **Allocation check:** wrap `GlobalAlloc` in a counting allocator in a test; after warm-up, `Regex::is_match` through the DFA path performs **0 allocations** per call (or document the exact number and why).
- `fn _assert_send_sync<T: Send + Sync>() {}` instantiated with `Regex`.
- `rex-bench` output pasted in `DESIGN.md` with the command and machine, plus the DFA cache hit rate on a 10 MB synthetic input.

---

## Reflection (write in DESIGN.md)

1. Why is `Concat(Box<Ast>, Box<Ast>)` allowed but `Concat(Ast, Ast)` not, and what would `size_of::<Ast>()` be for each representation? Why did you choose yours?
2. In `match &node { Ast::Cat(l, r) => … }`, what are the types of `l` and `r`, and which language rule produced them?
3. Your NFA is a graph with cycles. Why is it not a `Box` structure, and what correctness guarantees did you lose by using `usize` instead of references? How did you recover them (validation, newtype)?
4. **What would break if** the DFA state key were a `BTreeSet<usize>` instead of an ordered `Vec<usize>`? Construct a pattern/haystack pair where the results differ, and run it.
5. Why does a DFA cache hit let you avoid allocating, and what API of `HashMap`/`Borrow` made that possible?
6. `Regex::is_match(&self, …)` mutates a cache. Defend your choice of interior mutability or scratch passing in terms of `Sync`, contention, and API ergonomics.
7. **How would this look in your first language and why is the Rust version different?** Consider who owns the AST, how recursion over it is typed, and what stops you from returning a slice of the haystack that outlives it.
8. What bug class can your LCG differential test *not* find, and what would you add to cover it?

---

## Stretch goals

1. **Captures** (`Regex::captures -> Option<Captures<'h>>`, `get(i) -> Option<Match<'h>>`): Pike threads carry slot arrays; explore copy-on-write with `Rc<[Option<usize>]>` and compare it with a slot arena (preview of module 08 trade-offs).
2. **Unanchored lazy DFA + reverse DFA** to find match *start* without trying every start position (what is `find` worst-case today?).
3. **Byte-class compression:** partition the alphabet into equivalence classes so transitions are `[StateId; NCLASSES]`; measure cache misses with `perf stat`/Instruments (module 13).
4. **Literal prefix optimisation:** extract a required literal prefix and skip with a hand-written memchr-style loop using `u64` word tricks (unsafe optional, module 11).
5. **`Send + Sync` search with a pool of scratch caches** (`Mutex<Vec<Cache>>` vs thread-local) and a parallel `find_iter` over chunks of a large file (module 09).
6. **A `regex!`-style macro** that compiles the pattern to a `const` program at build time (module 12 preview: `macro_rules!` cannot run your parser — what can?).

---

## Further reading

- Russ Cox, "Regular Expression Matching Can Be Simple And Fast" and the follow-up articles on the Pike VM and on DFA caching (swtch.com/~rsc/regexp/).
- Rust Book: ch. 15.1 (`Box`), ch. 10.3 (lifetime syntax and elision), and the chapter "Patterns and Matching".
- std docs: `std::collections::HashMap`, `std::borrow::Borrow`, `std::str::CharIndices`, `std::iter::Peekable`.
- Rust Reference, "Type layout" and "Lifetime elision".
- Ken Thompson, "Regular expression search algorithm" (CACM 1968), for the history.
