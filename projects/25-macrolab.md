# Project 25 — `macrolab`: a `macro_rules!` workshop

Seven small macros, each chosen to force one idea about how Rust's declarative macros *actually* work: token trees,
fragment specifiers and their follow-set rules, repetition, hygiene, internal rules, recursion, and `$crate`. You also
build the test harness (`compile_fail` doctests, no `trybuild`) and a **decision rubric**: when is a macro the right tool, and
when is a generic function better? The goal is not to memorise recipes but to be able to predict, before
you press save, how the compiler will tokenise and match your macro.

**Difficulty:** ★★★☆☆ (★★★★ if you do the tt-muncher and nested repetition carefully)  **Estimated time:** 12–18 hours
**Prerequisites:** [Module 06 (traits & generics)](../modules/06-traits-generics/README.md),
[Module 05 (collections, iterators, closures)](../modules/05-collections-iterators-closures/README.md),
[Module 04 (errors, modules, testing)](../modules/04-errors-modules-testing/README.md) (for doctests and `FromStr`),
and [Module 12 (macros & advanced types)](../modules/12-macros-and-advanced-types/README.md) (read its macro chapter first, then use this project to break it).

---

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must be able to answer afterward |
|---|---|---|
| Token trees and **fragment specifiers** (`expr`, `ident`, `ty`, `tt`, `pat`, `literal`, `vis`, `meta`, `block`) | Every macro matcher | What does the parser do *at the moment it commits to a fragment*, and why can it not backtrack? |
| **Follow-set rules** | `$a:expr $b:expr` is rejected | Why may an `expr` only be followed by `=>`, `,` or `;`? What ambiguity would exist otherwise? |
| Repetition `$(...),*` / `+` / `?`, separators, nesting depth | `hashmap!`, `bitflags_lite!`, `string_enum!` | What does "variable `x` is still repeating at this depth" mean and how do you fix it? |
| **Hygiene** (for locals and labels, but *not* items) | A `let` inside a macro that does or does not leak | Which identifiers are resolved at the macro's *definition site* and which at the *call site*? |
| Opaque fragments | Forwarding an `$e:expr` into another macro's literal pattern | Why does `inner!(1)` match a `1` rule but `inner!($e)` with `$e = 1` not? |
| `$crate`, `#[macro_export]`, macro scoping | Macros that call helper functions or types from your crate | How does a macro used from *another* crate find `macrolab::__private::approx_eq`? |
| Recursion, the `recursion_limit` | The counting tt-muncher | What is the default limit and what are three ways to avoid hitting it? |
| Internal rules (`@name`) | `count!`, `string_enum!` | Why put helper rules in the *same* macro rather than a second macro? |
| Compile-fail testing | `compile_fail` doctests with error codes | Why is a macro whose *errors* are untested only half tested? |
| Macro vs generic function | The rubric (M7) | Which of the seven macros could have been plain functions, and what did the macro buy? |

## Ground rules

* **std only; `macro_rules!` only.** No proc-macros, no `paste`, `bitflags`, `maplit`, `static_assertions`, `trybuild`, `cargo-expand`.
* **Write the expansion by hand first.** For every macro, put a comment above it with the *exact* expansion of one nontrivial invocation, written *before* you write the macro. (Optional check on nightly: `cargo +nightly rustc --lib -- -Zunpretty=expanded`, or `RUSTFLAGS=-Zunpretty=expanded` on a scratch file. It is a check, not a crutch.)
* **Every public macro** is `#[macro_export]`, uses `$crate::` for anything it references, and has a doc comment with: syntax grammar (EBNF-ish), an example doctest, and **at least one `compile_fail` doctest** that pins the error you expect (`compile_fail,E0425`...). **Caveat:** on stable, `rustdoc` only checks that the snippet fails to compile; it does *not* verify the `EXXXX` in `compile_fail,EXXXX` (try a wrong code and see; on stable `compile_fail,E9999` passes). **Nightly does check it**: `cargo +nightly-2025-03-07 test --doc` turns a wrong code into a failure, so run the doctests there once as well. Also compile each snippet by hand with `rustc --edition 2024` and confirm the code you wrote, and keep a passing twin so the doctest cannot fail for an unrelated reason.
* **Macros evaluate each argument at most once** (except where documented) and *in order*. Test it with a side-effecting expression.
* **No `unwrap()`/`expect()` in the code a macro generates**, unless the macro's contract says it can panic (like `assert_approx!`).
* **No `tt` where a more specific fragment works.** Use `tt` only for muncher internals. Justify each `tt` with a comment.
* **Forbidden shortcuts:**

| Shortcut | Why not |
|---|---|
| `std::collections::HashMap::from([(k, v), ...])` inside `hashmap!` | It is what the macro is *replacing*; you must see repetition + `insert` yourself. Allowed in tests as the oracle. |
| `matches!` as the body of `matches_all!` | You may use it *once you have written the equivalent `match` expansion by hand* in the comment. Then decide whether `matches!` is better and why (it handles guards, which `$p:pat` does not). |
| The "count by array length" trick (`[$(replace!($x ())),*].len()`) in `count!` v1 | You first write the recursive muncher and *hit the recursion limit*; the trick is hint-level. |
| `#![recursion_limit = "..."]` as the fix for the muncher | It is a workaround, not a fix; try three designs first (Lab E). |
| Copying `bitflags` source from memory | The point is to derive the design from the requirements. |

## Concept labs (do these BEFORE the milestone that needs them)

Run each lab on a scratch file: `rustc --edition 2024 labN.rs`. Prediction first.

### Lab A — hygiene: does the `x` leak? (before M1). Deliberately broken (E0425)

```rust
macro_rules! set_x {
    () => { let x = 10; };
}
fn main() {
    set_x!();
    println!("{x}");
}
```

**Predict:** compiles? error code? **Run.** **E0425** (cannot find value `x` in this scope).
Fix it **two ways**: (a) let the *caller* name the binding: `($name:ident) => { let $name = 10; }`, and call `set_x!(x)`; (b) make the macro an *expression*: `() => { 10 }` and write `let y = make_x!();`.
**Explain:** the `x` in the macro body has the *macro's* syntax context; the `x` in `println!` has the caller's. Same spelling, different identifiers. Which of the two fixes is more flexible? Which is closer to a function call? Now think: why does this protect `vec_of!` from a caller variable called `v` (Extra exercise: write `vec_of!` with an internal `let mut v = Vec::new();` and call it as `vec_of![v, v + 1]` with a local `v = 100`; predict the result, then run).

### Lab B — hygiene does **not** cover items, and order matters (before M3)

```rust
macro_rules! define_helper {
    () => {
        fn helper() -> &'static str { "visible" }
        static COUNT: u8 = 3;
    };
}
define_helper!();
fn main() {
    println!("{} {}", helper(), COUNT);
    let v = 1;
    macro_rules! peek { () => { v } }
    println!("{}", peek!());
}
```

**Predict** whether it compiles and the output. **Run.** (Observed: `visible 3` then `1`.) Then move the `macro_rules! peek` line *above* `let v = 1;`. **Predict** (E0425) and run.
**Explain:** items (functions, statics, types) defined by a macro *are* visible to the caller (so a generator macro can export names such as `ALL`, `Display` impls etc.). Locals are not. And a *local macro* can only capture locals that were already in scope where it was **defined**. Why is this a feature when you write `bitflags_lite!`?

### Lab C — follow-set rules (before M2). Deliberately broken (no error code)

```rust
macro_rules! pair {
    ($a:expr $b:expr) => { ($a, $b) };
}
fn main() { let _ = pair!(1 2); }
```

**Predict** the message. **Run.** You get "`$a:expr` is followed by `$b:expr`, which is not allowed for `expr` fragments". Fix **two ways**: (a) add a separator in the matcher: `$a:expr, $b:expr $(,)?` (b) use `$a:tt $b:tt` and say what you lose (hint: `pair!(1 + 1 2)`).
**Explain:** an `expr` can *continue* in many ways (`1 + ...`, `1 as ...`, `1 .method()`); to stay deterministic the macro parser only allows the follow tokens `=>`, `,`, `;` after it. Write the table for `ty`, `pat`, `ident`, `tt`, `literal`, `block`, `vis` (look them up in the Reference, "Macros By Example", "Follow-set Ambiguity Restrictions"), then note: *pattern guards are not part of `$p:pat`*, so `matches_all!(x; E::A(n) if n > 2)` fails to match. How does the std `matches!` macro work around this?

### Lab D — fragments are opaque once matched (before M4)

```rust
macro_rules! inner {
    (1) => { "one" };
    ($other:tt) => { "other" };
}
macro_rules! outer_expr { ($e:expr) => { inner!($e) }; }
macro_rules! outer_tt   { ($e:tt)   => { inner!($e) }; }
fn main() {
    println!("{} {}", outer_tt!(1), outer_expr!(1));
}
```

**Predict:** the output. **Run.** (`one other`.) **Explain:** an `$e:expr` is parsed into an AST node and forwarded as a *single opaque token*; the literal pattern `1` can no longer see inside it. `tt` and `ident` and `lifetime` fragments stay transparent. Consequence for `string_enum!`: when you forward a variant's `$s:literal` to an internal rule, can that rule still match on the literal `"x"`? Test your answer. (Observed: `literal` is opaque too, so a `("x")` rule does not match a forwarded `$s:literal`; only the `$other:tt` rule does.)

### Lab E — the recursion limit (before M5)

Write the obvious counter:

```rust
macro_rules! count {
    () => { 0usize };
    ($head:tt $($tail:tt)*) => { 1usize + count!($($tail)*) };
}
```

Call it with 5 tokens (works). Then generate files containing `let n = count!(x x x ... );` with 120, 127, 128 and 130 `x` tokens (shell: `printf 'x %.0s' $(seq 130)` or a tiny Rust script). Put the call in a plain `let`, not inside `println!` (the format macros add nesting levels and shift the threshold; try it and see).
**Predict** which of those sizes fail and why the boundary is where it is. **Run.** (Observed on a current stable compiler: 127 compiles, 128 gives `error: recursion limit reached while expanding `count!``.) Adding `#![recursion_limit = "256"]` at the crate root makes 130 work (verify). Now answer on paper: how many macro *expansions* does each token cost? Name three ways to count tokens with *less* recursion: (1) peel several tokens per step (`$a:tt $b:tt $c:tt $d:tt $($rest:tt)*`), (2) a substitution into an array whose `.len()` is const, (3) divide and conquer. Implement (1) in M5 and measure the largest `N` each variant handles at the default limit.

## Requirements

All macros live in `src/lib.rs` (or modules re-exported at the crate root) and are `#[macro_export]`. A hidden module `#[doc(hidden)] pub mod __private { ... }` holds runtime helpers that macros reach via `$crate::__private::...`.

**R1 `vec_of!`** — `vec_of![]`, `vec_of![1, 2, 3]`, `vec_of![1, 2, 3,]` (trailing comma), and `vec_of![0u8; 4]` (repeat form, `Clone`-based, evaluates the element once). Returns `Vec<T>`. Pre-sizes with the *exact* element count in the list form (`Vec::with_capacity`).
**R2 `hashmap!`** — `hashmap!{}`; `hashmap!{ "a" => 1, "b" => 2 }`; trailing comma allowed. Keys/values are arbitrary expressions evaluated **once, left to right**; a duplicate key keeps the *last* value. Also `hashset!{..}` and `btreemap!{..}` (same grammar, shared internal rule).
**R3 `matches_all!(expr; pat, pat, ...)`** — evaluates `expr` once, returns `true` iff **every** pattern matches (borrow the value; do not move out of it). Supports or-patterns `A | B` at top level (on edition 2021+ a plain `$p:pat` already accepts a top-level `|`). Companion `matches_any!`. Document that guards are unsupported and why.
**R4 `bitflags_lite!`** — invocation:

```rust
bitflags_lite! {
    /// Permissions.
    #[derive(Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Perm: u8 {
        const READ  = 0b001;
        const WRITE = 0b010;
        const EXEC  = 0b100;
        const RW    = Self::READ.bits() | Self::WRITE.bits();   // may refer to other consts
    }
}
```

generates a `pub struct Perm(u8)` (attributes and doc comments forwarded; visibility forwarded), associated `const`s, `empty()`, `all()`, `bits()`, `from_bits(u8) -> Option<Self>` (rejects unknown bits). `from_bits_truncate`, `contains(Self)`, `intersects`, `union`, `insert/remove/toggle/set(Self, bool)`, `is_empty`, operators `| & ^ ! -` and their `*Assign` forms, `Debug` printing `Perm(READ | WRITE)` / `Perm(empty)` (names of *single-bit and multi-bit consts* in declaration order, no duplicates for covered bits), and `Default = empty`. Works for `u8`..`u64`. Everything usable from a `const` initialiser or `const` context (`bits`, `empty`, `all`, `from_bits*`, `contains`, `intersects`, `union`, `is_empty`) must be a `const fn`, since `RW` above calls `Self::READ.bits()` inside a `const`.
**R5 `string_enum!`** — invocation `string_enum! { #[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Color { Red = "red", Green = "green", Blue = "blue" } }` generates the `enum`, `impl Display` (the string), `impl FromStr` (exact match; `Err(ParseEnumError { input: String })` implementing `Display + Error`, where `ParseEnumError` is **one shared public struct defined in your crate root** and named as `$crate::ParseEnumError` (without `paste` a `macro_rules!` cannot build a `ParseColorError` name from `Color`; if you want per-enum error names, make the invocation take the error name as an extra `ident`)), `const ALL: [Color; 3]`, `const COUNT: usize`, and `fn as_str(self) -> &'static str`. Variants may carry doc comments/attributes; trailing comma optional; duplicate strings → compile error: emit a `const _: () = assert!(...)` that compares the strings with a small `const fn str_eq(a: &str, b: &str) -> bool` you write yourself (byte loop with `while`; `==` on `&str` is not usable in `const` on stable). The failure surfaces as **E0080**.
**R6 `count!` and `index_of!`** — `count!(a b c)` is a `const`-usable expression of type `usize` (usable as `[0u8; count!(a b c)]`); `count!()` = 0. Handles ≥ 500 tokens at the *default* recursion limit. `index_of!(x; a b x c)` yields `2usize` at compile time or fails to compile if absent (via a `const { assert!(...) }`; the failure surfaces as **E0080**). Trap: a `const { assert!(false) }` (or `const _`) placed in the *not-found arm of a recursive expansion* fires even when the identifier is found, because inline consts are evaluated whether or not the surrounding branch runs. Compute a sentinel result first (e.g. `usize::MAX`), then assert on the final value once. Note: at the default limit, a 4-tokens-per-step `count!` tops out at roughly 504-507 tokens (one level is used by the public entry rule), so the 500-token requirement has almost no slack; peel more tokens per step if you want headroom, and do not wrap the call in extra macro layers.
**R7 `assert_approx!`** — forms: `assert_approx!(a, b)` (abs-or-rel tolerance `1e-9`), `assert_approx!(a, b, abs = 1e-3)`, `assert_approx!(a, b, rel = 1e-6)`, plus optional trailing format args: `assert_approx!(a, b, abs = 1e-3, "while checking {}", name)`. Accepts `f32` and `f64` (and mixed via a helper `trait ApproxFloat`), evaluates arguments once, panic message shows the stringified expressions *and* the values *and* the tolerance, with the **caller's** file/line (`#[track_caller]` on the helper). NaN is never approximately equal to anything.
**R8 Decision rubric** — `RUBRIC.md` (see M7).

## Milestones

| # | Milestone | Done when | Think first (DESIGN.md) | Checkpoint question |
|---|---|---|---|---|
| M1 | `vec_of!` (R1), Lab A | list/repeat/empty/trailing-comma tests; single-evaluation test; capacity test | What are the *rules* of the macro, in the order they must be written? Which rule goes first and why does order matter (the matcher tries rules top-down)? | Why is the repeat form `$x:expr; $n:expr` not ambiguous with the list form? |
| M2 | `hashmap!` family, `matches_all!/any!` (R2, R3), Lab C | Duplicate-key and eval-order tests; matches tests including or-patterns | How do you share one implementation between three collections without copy-paste: a second macro, or an internal rule? What is the type of `$k:expr => $v:expr`: is `=>` allowed after `expr`? (Look at your Lab C table.) | What would `$($k:expr => $v:expr),* $(,)?` do on input `a, b => c`? Where does the parse fail, and what message do you get? |
| M3 | `bitflags_lite!` (R4), Lab B | All operator and `Debug` tests; `const` use in `match` arms and `static`s; a macro-generated `Display`-free API | How do you take `$vis:vis struct $name:ident: $t:ty { $( $(#[$fm:meta])* const $f:ident = $v:expr; )* }`? Which pieces repeat at which depth? How does `Debug` know the names? | Does the *order* of associated `const`s matter when one initialiser refers to another (`RW` using `READ`)? Test both orders, then explain what the compiler is doing and what it would reject (a cycle). |
| M4 | `string_enum!` (R5), Lab D | Round-trip test for all variants; `ALL.len() == COUNT`; error type test | How do you generate the `match` for `FromStr` and the one for `Display` from the same repetition? Where do you put the optional attributes? | Why do `ALL` and `COUNT` need the variant list in a second `$(...)*` group, and how could your M5 `count!` help generate `COUNT`? |
| M5 | `count!`, `index_of!` (R6), Lab E, internal rules | 500-token test at the default limit; `index_of!` compile-fail doctest | How many tokens does each step consume, and what is the depth of recursion as a function of N? | How do `@internal` rules keep the public grammar clean, and why must they come *before* the catch-all public rules? |
| M6 | `assert_approx!` (R7), `$crate` | Consumer crate test (see acceptance); message format test via `std::panic::catch_unwind` | What does the macro expand to *at the call site*, and which part must live in a function (hint: what does `file!()`/`line!()` report inside a macro vs inside a `#[track_caller]` function)? | What breaks, and where, if the macro mentions `approx_eq(...)` instead of `$crate::__private::approx_eq(...)` when called from another crate? |
| M7 | `RUBRIC.md` + compile-fail harness polish (R8) | Every macro has ≥ 1 `compile_fail` doctest; rubric table filled for all seven macros | For each macro: *could this be a function / generic / const fn / derive?* What would the call site look like then? | Which of your macros *cannot* be a function, and what language feature (not just convenience) makes that so? |

## Implementation guidance

### Layout

```text
macrolab/
  Cargo.toml           (lib, edition 2024, no dependencies)
  src/lib.rs           macros + `#[doc(hidden)] pub mod __private`
  src/count.rs ...     one file per macro, `#[macro_use]`-free: declare each with #[macro_export]
  tests/*.rs           integration tests (these are a *different crate*, so $crate paths are exercised)
  RUBRIC.md  DESIGN.md
```

Because `tests/*.rs` is a separate crate, calling `macrolab::vec_of![..]` from there is the real test of `$crate` and of macro visibility.

### Decisions you must make and justify

1. **Rule order.** `macro_rules!` tries arms top to bottom and the first that *parses* wins; a failing fragment parse is a *hard error*, not a fall-through, once the parser committed. For `vec_of!`, put the `$x:expr; $n:expr` form before or after the list form? Try both and explain what changes.
2. **Statement vs expression macros.** `{{ ... }}` (a block expression) versus `{ ... }` (statements spliced into the caller). When does a macro's expansion become part of an expression, when of an item list, and what does a trailing `;` after `m!()` do in each context?
3. **Repetition depth.** In `bitflags_lite!` the same `$f` repeats in the const list, in `all()`, in `Debug`. Can you use it in three separate `$(...)*` groups inside one expansion? What happens if you need `$name` (depth 0) inside a depth-1 group? (It repeats alongside.)
4. **Where do helpers live?** Free functions in `__private`, generic over traits, versus code emitted per call site. Trade-off: compile time and error messages versus monomorphisation and inlining.
5. **Doc comments are attributes.** `/// text` reaches your matcher as `#[doc = "text"]`. How do you match and forward it (`$(#[$m:meta])*`)? Check with `cargo doc`.
6. **How loud should errors be?** For bad input, a plain "no rules expected the token `x`" is cryptic. You may add a final catch-all rule that calls `compile_error!("usage: hashmap!{ k => v, ... }")`. Do it for at least three macros and compare messages.

### Common compiler errors you WILL hit

| Error | Why the compiler is right | Shape of the fix |
|---|---|---|
| *(no code)* "`$a:expr` is followed by `$b:expr`, which is not allowed" | Lab C | Separator tokens, or restructure |
| *(no code)* "no rules expected the token `...`" | No arm matched, and the error points to the **first token that could not continue any arm** | Print your rules' grammar; compare token by token; remember `,` vs `;` vs `=>` |
| *(no code)* "variable 'x' is still repeating at this depth" / "attempted to repeat an expression containing no syntax variables matched as repeating at this depth" | A `$x` bound inside `$(...)*` was used outside, or a repetition group has no repeating variable | Make the transcriber's `$( ... )*` mention a variable bound at the *same* depth |
| *(no code)* "meta-variable `a` repeats N times, but `b` repeats M times" | Two variables in one group repeat different counts | Fix the matcher so they come from the same group |
| **E0425** cannot find value in this scope | Hygiene (Lab A) | Take the identifier as `$name:ident` |
| *(no code)* "recursion limit reached while expanding" | Lab E | Fewer expansions per token |
| **E0308** mismatched types inside the *expansion* | The error points at your macro's body *and* the call site | Add `as`/type annotations in the generated code; re-check which fragment is a `ty` and which an `expr` |
| *(no code)* "local ambiguity when calling macro: multiple parsing options" | Two arms (or `$(..)* $(..)?`) can both start matching | Reorder; use a distinct leading token; or an internal `@rule` |
| *(no code)* "unexpected end of macro invocation" | Missing trailing token your arm expects | Add `$(,)?`, or loosen the arm |
| **E0433** failed to resolve: "cannot find module or crate `__private` in this scope" (older compilers: "use of undeclared crate or module") in a consumer crate | You wrote `__private::f` instead of `$crate::__private::f` | `$crate::` |

### Hints

<details><summary>Hint 1 (nudge): `vec_of!`</summary>

Three arms: empty, `$elem:expr; $n:expr`, and the list. For the list you want the count of elements to pass to `with_capacity`. You will need `count!` for that. Is it acceptable to write `vec_of!` first *without* capacity and come back after M5? (Yes: do that, then note the dependency in DESIGN.md.)
</details>

<details><summary>Hint 2 (concept pointer): the trailing comma</summary>

`$($x:expr),+ $(,)?` is the idiom. Check: does `$(,)?` conflict with the separator of the preceding repetition? Why is `$($x:expr),* $(,)?` accepted when the list is empty but `$($x:expr,)*` is not the same thing?
</details>

<details><summary>Hint 3 (concept pointer): sharing code between `hashmap!`/`hashset!`/`btreemap!`</summary>

An internal rule: `(@build $ctor:path; $($k:expr => $v:expr),* )`. The public arms forward to it with the constructor path (`$crate::__private::HashMap::new`, re-exported from `std`). Why is `$ctor:path` the right fragment and not `expr` or `ty`?
</details>

<details><summary>Hint 4 (concept pointer): bitflags — one repetition, several outputs</summary>

You need the list of flags *three times*: constants, `all()`, `Debug`. The matcher binds it once; the transcriber may mention the same `$( ... )*` group any number of times. For `Debug`, `stringify!($f)` gives the name. For `all()`, fold with `|` over the repetition: `Self::empty() $(| Self::$f)*`. Hmm: what is the *type* of `Self::empty()` inside a `const fn`? Can operator traits be called in `const` on stable? (No. So the generated `const`s and `all()` must use the underlying integers' `|` directly.)
</details>

<details><summary>Hint 5 (shape of solution): `count!` that survives 500 tokens</summary>

Consume several tokens per step (four is enough) into an accumulator carried in an `@acc` internal rule, with short tail rules for the 0-3 leftover tokens and a public catch-all that seeds the accumulator. Test depth: 500 tokens at four per step is 125 steps, plus the entry rule. Why must the `@acc` rules be listed **before** the public catch-all?
</details>

<details><summary>Hint 6 (shape of solution): `assert_approx!` and `track_caller`</summary>

The macro should expand to a *call* to a `#[track_caller]` function taking already-evaluated values and the stringified expressions: `$crate::__private::approx_failed(stringify!($a), &va, ...)`. Check what `file!()`/`line!()` and a `panic!` report when used directly in the expansion versus inside the `#[track_caller]` function (test it, do not assume). Formatting the message in one function keeps the expansion small and the code monomorphised only for floats. Evaluate with `match (&$a, &$b) { (va, vb) => ... }` (why `match` and not two `let`s?)
</details>

## Acceptance criteria

* `cargo test` (unit + integration + doctests) green. `cargo clippy --all-targets -- -D warnings` clean.
* A **consumer** integration test in `tests/consumer.rs` uses every macro via `use macrolab::{...};` *only*; it does not import anything from `__private`, and passes. (This catches missing `$crate::`.)
* `cargo test --doc` contains **≥ 12** `compile_fail` doctests, at least five with explicit error codes (`compile_fail,E0425` etc.) and at least five without (message-only errors). Each documents the user mistake it demonstrates. Examples: `hashmap!{ 1 2 }`; two `string_enum!` variants with the same string (use a duplicate-const trick or `const _: () = assert!(...)`: this one must fail at *compile* time); `bitflags_lite!` with a value that does not fit the repr type; `index_of!(z; a b c)`; `assert_approx!(1.0, "x")`.
* **Single evaluation** test for every macro that takes expressions: a counter closure increments on each evaluation; the count equals the number of arguments.
* **Hygiene tests**: a caller local named `v`, `map`, `acc`, `x`, `bits`, `self_`... never changes the result of any macro.
* `count!` with 500 tokens compiles **without** `#![recursion_limit]`; a test with `const N: usize = count!(...)` used as an array length.
* `bitflags_lite!` flag types are `Copy` and usable in `const` contexts (`const RW: Perm = Perm::READ.union(Perm::WRITE);` style: provide a `const fn union`), and `size_of::<Perm>() == 1` for `u8`.
* `RUBRIC.md` has the completed decision table (below) and each row's "could a function do it?" is argued in one or two sentences.

| Macro | Could a plain generic/const fn do it? | What does the macro uniquely buy? | What does it cost (errors, tooling, compile time)? |
|---|---|---|---|
| `vec_of!` | *you fill in* | | |

## Reflection (write in DESIGN.md)

1. In your own words: what is a *token tree*, and why does the macro parser need the notion rather than just a token stream?
2. Why can't `macro_rules!` backtrack after parsing an `$e:expr`? Show an input where an arm *looks* like it should fall through to the next arm but produces a hard error instead.
3. Explain hygiene to someone who knows C's preprocessor. Give one example where C's `#define SWAP(a, b)` goes wrong and Rust's version cannot, and one thing Rust's hygiene *does not* protect (items; also `$crate`-less paths).
4. **What would break if you changed** `$crate::__private::approx_failed` to `approx_failed`, or marked `__private` as non-`pub`? In which crate does the compile error appear, and what does it say?
5. **How would this look in your first language and why is the Rust version different?** (C/C++ preprocessor text substitution; Lisp/Scheme macros over s-expressions and `syntax-rules`; Python decorators/metaclasses; or Java annotation processors.) Which of your macros would be a runtime feature there?
6. When you forwarded `$s:literal` in `string_enum!`, which fragment types could you still pattern-match on later, and which not? Why does Rust make fragment kinds opaque rather than re-parsing tokens?
7. Why does `count!` at 500 tokens need four-at-a-time but `vec_of![...]` with 500 elements needs *no* recursion at all? What is the cost of each design in compile time?
8. State a rule of thumb for macro vs function vs generic vs derive vs proc-macro, with your own example for each.

## Stretch goals

1. **A tt-muncher parser**: `json!{ "a": [1, 2, {"b": null}], "c": true }` building a `Value` enum (recursion through nested brackets: study `serde_json::json!`'s technique conceptually, then do it yourself). Write the recursion-depth analysis.
2. **A `#[derive]`-like `impl_trait_for!`**: implement a trait for a list of types (`impl_all!(Display for u8, u16, u32)`) and for tuples up to arity 8 with nested repetition. Preview of Module 06's blanket impls vs macro impls.
3. **Aliases:** `Red = "red" | "r"` in `string_enum!` (several accepted spellings for `FromStr`, one canonical for `Display`), keeping the duplicate check across *all* spellings.
4. **A tiny test framework**: `suite! { fn a() { .. } fn b() { .. } }` generating `#[test]`s plus a custom runner; discuss why attribute-generating macros hit `#[test]` visibility.
5. **Macros 2.0 / proc-macro preview**: re-implement `string_enum!` as `#[derive(StringEnum)]` in a proc-macro crate using only `proc_macro` (no `syn`); count the lines and compare with M4. This one *needs* a separate crate with `proc-macro = true`.
6. **A `bitflags_lite!` generic over its repr type through a sealed trait** (so `Perm` can be `u8`..`u128` with one impl); a preview of the sealed-trait pattern in project [26-unitsafe](26-unitsafe.md).

## Further reading

* The Rust Reference, "Macros By Example" (fragment specifiers, follow-set restrictions, hygiene, `$crate`, `#[macro_export]`).
* The Rust Book, ch. 20.5 "Macros" (declarative macros with `macro_rules!`).
* *The Little Book of Rust Macros* (Daniel Keep et al.): tt-munchers, internal rules, callbacks, push-down accumulation.
* `std` source of `vec!`, `matches!`, `assert_eq!`, `write!`, `thread_local!`: read them as worked examples.
* The Rustdoc Book, "Documentation tests" (`compile_fail`, error codes, `ignore`, hidden lines).
