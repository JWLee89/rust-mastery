# Project 26 — `unitsafe`: dimensional analysis and typestate, checked at compile time

Make the compiler reject `metres + seconds`, accept `metres / seconds` as a velocity, and reject `session.send()` before `session.login()`.
You build (1) a **`Quantity`** type whose physical dimension lives in its *type*, with `Mul`/`Div` computing new dimensions through
**associated types**, and (2) a **typestate** client (connection → login → transaction) whose illegal call orders simply do not compile.
Everything interesting happens in the type system; at run time the markers are *zero-sized*. That is the goal: you learn
`PhantomData`, associated types as type-level functions, sealed traits, `#[must_use]`, `#[non_exhaustive]` and the **ergonomics cost** of
all of it, and you learn to decide when it is worth it.

**Difficulty:** ★★★★☆  **Estimated time:** 16–24 hours
**Prerequisites:** [Module 06 (traits & generics)](../modules/06-traits-generics/README.md),
[Module 03 (structs, enums, patterns)](../modules/03-structs-enums-patterns/README.md),
[Module 12 (macros & advanced types)](../modules/12-macros-and-advanced-types/README.md); helpful: project [25-macrolab](25-macrolab.md) (you will generate impl tables with `macro_rules!`).

---

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must be able to answer afterward |
|---|---|---|
| Zero-sized types and `size_of` | Dimension and state markers cost nothing at run time | Why is `size_of::<Quantity<..>>() == 8` regardless of dimension, and what is `size_of::<PhantomData<String>>()`? |
| `PhantomData<T>` vs `PhantomData<fn() -> T>` | Marker fields; `Send`/`Sync`; drop check | When does the *spelling* of the marker change whether your type is `Send`, and what does `PhantomData<T>` tell drop check? |
| Variance (covariance of `fn() -> T`) | Choosing the marker form | Why is `PhantomData<fn(T)>` *contravariant* and `PhantomData<*mut T>` invariant? Which do you want for a marker, and why does it rarely matter for plain ZST markers? |
| Associated types as type-level functions | `Mul` computes `Quantity<L1 + L2, ...>` via `Plus<R>::Out` | How do you "call" a type-level function, and what does an unsatisfied bound look like when you misuse it? |
| Const generics: what they can and cannot do on stable | `Quantity<const M: i8, ...>` | Why can `Add` use const generics but `Mul` cannot? What is the missing language feature called? |
| Sealed traits | `State` and `Exp` must not be implemented downstream | How does a private supertrait in a private module close a public trait, and which error does a downstream crate see? |
| Typestate: consuming `self`, returning a new type | `connect() -> Session<Connected>` | Why does a state transition take `self` by value, and what does Rust's *move semantics* give you here that a GC language does not? |
| `Drop` on generic types | Cleaning up a session in any state | Why can't you write `impl Drop for Session<Connected>` (E0366), and why can't a transition move fields out of a type that implements `Drop` (E0509)? |
| `#[must_use]`, `#[non_exhaustive]` | Transactions, errors, receipts | What does each attribute add to your *public API contract*, and what semver freedom do you get? |
| `compile_fail` doctests as tests | The test-suite for "does not compile" | How does a doctest prove a *negative*, and how do you keep it from failing for the wrong reason? |
| API ergonomics | Type-alias soup, error messages, trait bounds on every impl | When is a runtime check the better design? |

## Ground rules

* **std only.** No `typenum`, `uom`, `dimensioned`, `typestate`, `static_assertions`, `trybuild`, `nightly` features (`generic_const_exprs` is exactly what this project routes around, so it is off limits).
* **No `unsafe`.** `#![forbid(unsafe_code)]`.
* **No runtime checks for anything that the types must prevent.** If a bad sequence can be *run* and then fail with `Err`/panic, it is a bug. (Real runtime failures, e.g. wrong password, are separate and are `Result`s.)
* **Marker types are zero-sized and uninhabitable by users:** the exponent and state markers are unit structs/enums you define; `Quantity` and `Session` have private fields, so a user cannot forge a `Quantity<P1, Z, Nn1>(...)`.
* **No `.clone()`/`as_any`/`downcast` tricks** to get past a state check.
* **Every public item** has a doc comment and every transition has a `compile_fail` doctest that shows the *forbidden* neighbour.
* **Forbidden shortcuts:**

| Shortcut | Why not |
|---|---|
| A single `f64` newtype per unit (`Meters(f64)`, `Seconds(f64)`...) | That is the "newtype per unit" approach: fine in production, but it has no *derived* dimensions (`m/s`). You are here to build the type-level arithmetic. |
| `enum State { Closed, Open }` + runtime checks for the session | That is the thing you are replacing. You *will* build it as `DynSession` (R12) only to compare. |
| `impl Trait for T` blanket impls that make every type a `State` | They defeat the seal. |
| `#[derive(Clone, Copy, PartialEq, ...)]` on `Quantity<L, M, T>` *without checking what bounds the derive adds* | `derive` adds `L: Clone, M: Clone, T: Clone`. Your markers must satisfy that or you must write the impls by hand. Find out which, by reading the error. |
| Public `pub fn new_unchecked(value, ..)` on `Quantity` | A back door that lets anyone forge a dimension. Constructors live in `si` and are one per base unit. |

## Concept labs (do these BEFORE the milestone that needs them)

### Lab A — how big is nothing? (before M1)

```rust
use std::marker::PhantomData;
use std::mem::size_of;
struct Meters; struct Feet;
struct Length<U> { v: f64, _u: PhantomData<U> }
struct Conn<S> { fd: i32, _s: PhantomData<S> }
struct Closed; struct Open;
struct Hold<T>(PhantomData<T>);
fn main() {
    println!("{} {} {}", size_of::<Meters>(), size_of::<PhantomData<String>>(), size_of::<Hold<[u8; 1000]>>());
    println!("{} {}", size_of::<Length<Meters>>(), size_of::<Length<Feet>>());
    println!("{} {}", size_of::<Conn<Closed>>(), size_of::<Conn<Open>>());
    println!("{}", size_of::<Option<Length<Feet>>>());
}
```

**Predict** all eight numbers. **Run.** (Observed: `0 0 0`, `8 8`, `4 4`, `16`; a `field never read` warning is fine.)
**Explain:** why does `Option<Length<Feet>>` need 16 bytes when `Option<&u8>` needs 8? Try replacing `f64` by `NonZeroU64` and by `&'static f64` and re-measure. What does this say about where the compiler finds niches?

### Lab B — the const-generics wall (before M1)

Write the *obvious* const-generic quantity and try to multiply:

```rust
struct Q<const M: i8, const L: i8, const T: i8>(f64);
impl<const M: i8, const L: i8, const T: i8> std::ops::Add for Q<M, L, T> {
    type Output = Self;
    fn add(self, o: Self) -> Self { Q(self.0 + o.0) }
}
impl<const M1: i8, const L1: i8, const T1: i8, const M2: i8, const L2: i8, const T2: i8>
    std::ops::Mul<Q<M2, L2, T2>> for Q<M1, L1, T1>
{
    type Output = Q<{ M1 + M2 }, { L1 + L2 }, { T1 + T2 }>;
    fn mul(self, o: Q<M2, L2, T2>) -> Self::Output { Q(self.0 * o.0) }
}
fn main() {}
```

**Predict:** which of the two `impl`s compiles? **Run.** `Add` is fine; for `Mul` you get "generic parameters may not be used in const operations" (no error code) several times, once per generic expression.
**Explain:** on stable, a const-generic *argument* may be a literal, a bare const parameter or a const-evaluable block *without generics*, not an expression over generic parameters; the unstable feature that would allow it is `generic_const_exprs`. Consequence: const generics give you *same-dimension* arithmetic only. Write down the one-sentence design consequence and the options (type-level integers via traits; limit exponents to a table; nightly). You will take the second one.

### Lab C — types computing types (before M2)

```rust
use std::marker::PhantomData;
struct True; struct False;
trait And<B> { type Out; }
impl<B> And<B> for True  { type Out = B; }
impl<B> And<B> for False { type Out = False; }
trait Name { const NAME: &'static str; }
impl Name for True  { const NAME: &'static str = "True"; }
impl Name for False { const NAME: &'static str = "False"; }
fn name_of<T: Name>(_: PhantomData<T>) -> &'static str { T::NAME }
fn main() {
    println!("{}", name_of(PhantomData::<<True as And<False>>::Out>));
    println!("{}", name_of(PhantomData::<<True as And<True>>::Out>));
    println!("{}", <<False as And<True>>::Out as Name>::NAME);
}
```

**Predict** three lines. **Run.** (`False`, `True`, `False`.) **Explain:** `And` is a *function* from `(Self, B)` to a type; each `impl` is one clause of its definition. Add `Not` and `Or`, then `Xor` built *from* `And`, `Or`, `Not` using bounds like `where A: Not, <A as Not>::Out: And<B>` to see how bounds chain. Then delete the `impl .. for False` and read the error: what does an *undefined case* look like to the user? Keep that error text: it is your future "dimension overflow" message.

### Lab D — typestate and `Drop` (before M4). Two deliberately broken programs

```rust
use std::marker::PhantomData;
struct Closed; struct Open;
struct Conn<S> { _s: PhantomData<S> }
impl Conn<Closed> { fn new() -> Self { Conn { _s: PhantomData } } fn open(self) -> Conn<Open> { Conn { _s: PhantomData } } }
impl Conn<Open>   { fn send(&self, _b: &[u8]) {} }
fn main() {
    let c = Conn::new();
    c.send(b"hi");
}
```

**Predict:** code. **Run.** **E0599** ("no method named `send` found for struct `Conn<Closed>`"). Fix it **two ways**: (a) call `open()` first and use the returned value; (b) add `impl<S> Conn<S> { fn peek(&self) {} }`, and say which methods belong there (those valid in *every* state).
Second program: add `struct Conn<S> { name: String, _s: PhantomData<S> }`, `impl<S> Drop for Conn<S> { fn drop(&mut self) { println!("bye"); } }`, and make `open` build the new `Conn` from `self.name`.
**Predict:** code. **Run.** **E0509** (cannot move out of type `Conn<Closed>`, which implements `Drop`). Next, replace the `Drop` impl by `impl Drop for Conn<Open>` and **predict** the code (**E0366**: `Drop` impls cannot be specialized).
**Explain** both, then fix E0509 with the *inner-struct* pattern: put `Drop` on a private `Inner` that holds the data and let `Conn<S>` hold `Inner` + the marker, so a transition *moves the whole `Inner`*. Why is that the right place for "close on drop"? What would `mem::forget(self)` do instead?

### Lab E — `PhantomData<T>` versus `PhantomData<fn() -> T>` (before M3)

```rust
use std::marker::PhantomData;
use std::rc::Rc;
struct ByValue<T>(PhantomData<T>);
struct ByFn<T>(PhantomData<fn() -> T>);
fn assert_send<X: Send>() {}
fn main() {
    assert_send::<ByFn<Rc<u8>>>();
    assert_send::<ByValue<Rc<u8>>>();
}
```

**Predict:** which line fails and with which code? **Run.** **E0277**: `Rc<u8>` cannot be sent between threads safely, on the second line only. Fix it **two ways**: (a) change the marker spelling of `ByValue`, (b) keep it and add a bound `T: Send` to what you use it with, and say in one sentence when each is the honest answer.
**Explain:** `PhantomData<T>` says "this type *acts as if it owned a `T`*": auto-traits follow `T` and drop check assumes a `T` may be dropped. `PhantomData<fn() -> T>` says "I only *produce* a `T` type-wise": always `Send + Sync`, covariant in `T`, and no drop-check obligation. Which is right for a *dimension marker*? For `Session<S>` whose `S` is a unit struct? For a typed ID `Id<User>` where `User` might not be `Send`?

## Requirements

### Part 1 — `Quantity`

**R1.** Base dimensions Length (L), Mass (M), Time (T). A quantity is `Quantity<L, M, T>` where each parameter is an **exponent marker** from `{Nn2, Nn1, Z, P1, P2}` (extension: `-3..=3`), implementing a sealed `trait Exp { const VALUE: i8; }`. Internally `f64` in SI base units. `size_of::<Quantity<P1, Z, Z>>() == 8`.
**R2.** Type-level arithmetic: `trait Plus<R> { type Out; }` and `trait Neg { type Out; }` for the exponent markers, generated by a small `macro_rules!` table (impls only where the result is in range). Out-of-range sums have no impl, so `Quantity<P2,..> * Quantity<P1,..> * Quantity<P1,..>` must fail to compile with an error mentioning `Plus`. Write the table with a macro; do not hand-write 19 impls.
**R3.** Operators: `Add`, `Sub`, `AddAssign`, `SubAssign` (same dimension only), `Neg`, `Mul<Quantity>`/`Div<Quantity>` (dimension arithmetic), `Mul<f64>`, `Div<f64>`, `f64 * Quantity`, `Sum` for iterators of same dimension, `PartialEq`/`PartialOrd` (same dimension only), `Copy + Clone + Debug`.
**R4.** `sqrt(self)` exists **only** when every exponent is even (`Half` trait; `Quantity<P2, Z, Z>` → `Quantity<P1, Z, Z>`; `Quantity<P1, Z, Z>::sqrt` must not compile).
**R5.** `si` module constructors and getters: `meters(x)`, `seconds(x)`, `kilograms(x)`, `.value()`, aliases `Length`, `Mass`, `Time`, `Area`, `Velocity`, `Acceleration`, `Force`, `Energy`. Derived constructors are *just aliases plus an expression*, e.g. `let f: Force = kilograms(2.0) * meters(3.0) / (seconds(1.0) * seconds(1.0));`. Non-SI units (`km`, `feet`, `hours`, `pounds`) are **constructor functions converting into SI**, plus `.in_feet()` style getters. Record in DESIGN.md why you store SI rather than a per-unit marker (revisit Lab A's `Length<Feet>` design).
**R6.** `Display`: `9.81 m s^-2`, `3 kg m^2 s^-2`, `5` (dimensionless), `2.5 m`; built from `Exp::VALUE` at run time (the dimension is known at compile time, the *formatting* can be run time). Precision flags (`{:.2}`) forwarded to the number.
**R7.** **Example session** (this must compile and print exactly):

```rust
use unitsafe::si::*;
let d = meters(100.0);                       // Length
let t = seconds(9.58);                       // Time
let v: Velocity = d / t;
let a: Acceleration = v / t;
let m = kilograms(94.0);
let ke: Energy = 0.5 * m * v * v;
println!("{v:.2} | {a:.3} | {ke:.0}");       // 10.44 m s^-1 | 1.090 m s^-2 | 5121 kg m^2 s^-2
let _bad = d + t;                            // error[E0308]: mismatched types
```

### Part 2 — typestate `Session`

**R8.** `Session<S: State>` with sealed `State` implemented for `Disconnected`, `Connected`, `LoggedIn`. A `Transport` trait (`send_line(&mut self, &str) -> io::Result<()>`, `recv_line(&mut self) -> io::Result<String>`) is **generic or boxed**, and an in-memory `MockTransport` records traffic for tests (std only; a TCP loopback is a stretch goal).
**R9.** A `Session::new() -> Session<Disconnected>` constructor exists. Transitions **consume `self`**:

```text
Session<Disconnected> --connect(T)--> Session<Connected>     (or Err(ConnectError))
Session<Connected>    --login(&Credentials)--> Result<Session<LoggedIn>, (Session<Connected>, LoginError)>
Session<LoggedIn>     --logout()--> Session<Connected>
Session<Connected|LoggedIn> --close()--> Session<Disconnected>
```

Failed transitions return the *old* session in the `Err` (so the caller keeps their handle; this is "linearity at work").
**R10.** `Session<LoggedIn>::begin(&mut self) -> Tx<'_>`; `Tx::send(&mut self, &str)`; `Tx::commit(self) -> Receipt` (give `Receipt` a pub getter such as `.statements()`: if it is `#[non_exhaustive]` downstream tests cannot build or read it by literal); `Tx::rollback(self)` (both consume a type that has a `Drop` impl: how do you stop `commit` from also sending `ROLLBACK`, given what Lab D taught you about moving out of `Drop` types?). `Tx` is `#[must_use = "dropping a transaction rolls it back"]`; dropping an uncommitted `Tx` rolls back (sends `ROLLBACK`). While a `Tx` is alive the session is mutably borrowed, so `logout()`/`close()` do not compile (E0505 when they take `self` by value as in R9; a second `begin()` is E0499. Check which you get and why).
**R11.** `ClientBuilder<H, P>` (`H`, `P` ∈ `{Missing, Host(String)}`-style data-carrying markers) with `host()`, `port()`, optional `timeout()`, and `build()` **only on `ClientBuilder<Host, Port>`**. `size_of::<ClientBuilder<Missing, Missing>>()` is smaller than `<Host, Port>`; print both.
**R12.** `Error`, `Receipt` and `Credentials` are `#[non_exhaustive]` where it makes sense (a `#[non_exhaustive]` struct cannot be built with a literal even from your own `tests/` directory and doctests, which are downstream crates: E0639, so give `Credentials` a constructor); `Session<S>: Debug` prints the state name via an associated const.
**R13.** `DynSession` (enum of the three typed sessions with *runtime* checks returning `Err(StateError { expected, actual })`) and `From<Session<S>> for DynSession`, plus `TryFrom<DynSession> for Session<S>` (a single `impl<S: State>` cannot `match` on `S` by itself: either write one impl per state with a macro, or give the sealed `State` trait hidden helper methods. Both work on stable; `TryFrom` should hand the `DynSession` back in its `Err`). A test proves: whatever sequence of ops a fuzz loop (hand-written xorshift) throws at `DynSession`, the typed API's invariants hold.

## Milestones

| # | Milestone | Done when | Think first (DESIGN.md) | Checkpoint question |
|---|---|---|---|---|
| M1 | Labs A, B; `Quantity<L,M,T>` skeleton: markers, sealed `Exp`, same-dimension `Add/Sub`, `si` constructors (R1, R3 partly, R5) | `meters(1.0) + seconds(1.0)` rejected (E0308); size test | What is the type of `meters(1.0)`? Who can construct a `Quantity`? Which field is private and why does that matter for soundness of the *idea*? | If `Quantity` had a public tuple field, what could a user do, and does it break memory safety? (Different from the sense of "unsound" in Module 11: say what you give up.) |
| M2 | Lab C; `Plus`, `Neg`, `Mul`/`Div` (R2, R3) | Velocity/acceleration/energy example compiles; out-of-range overflow rejected | What bound list does `Mul` need, and how do you hide it behind aliases? How many impls does your table need? | Show the type of `a * b` as written out with `<_ as Plus<_>>::Out`. How does rustc *normalise* it? |
| M3 | Lab E; `Half`/`sqrt`, `Display`, `Sum`, derive trap (R4, R6) | Exact example output; `sqrt` compile-fail doctests | What does `derive(Clone)` generate for `Quantity<L,M,T>`, and what does that require of the markers? Which `PhantomData` spelling do you use and why? | Why is `Quantity<P1,Z,Z>::sqrt` an error at the *call site* and not at the definition? |
| M4 | Lab D; typestate `Session` (R8, R9) with the `Inner`-owns-`Drop` pattern | Happy-path and failure-path tests; `Debug` shows state; `compile_fail` for each forbidden call | Draw the state machine; for each edge, is the transition `self`-consuming, and what is returned on failure? Where does `Drop` live? | Why return `(Session<Connected>, LoginError)` instead of just `LoginError`? What would a `&mut self` design allow that this forbids (and vice versa)? |
| M5 | `Tx<'_>`, `#[must_use]`, `ClientBuilder` (R10, R11) | Compile-fail tests for "logout during tx", "build without host"; must-use warning test | What does `begin` borrow and for how long? Is `Tx` tied to the session by lifetime or by type? | Why does `rustc` say "borrow later used" when you call `session.logout()` before `tx.commit()`? Read its error message and map it to your own diagram. |
| M6 | Sealing, `non_exhaustive`, `DynSession` (R12, R13) | Downstream-crate compile-fail doctests; fuzz test | Which traits must be sealed, which must stay open (`Transport`)? What does downstream code break on when you add a *variant* or a *field*? | How does a doctest play the role of a "downstream crate", and why does that matter for `non_exhaustive` and sealing? |

## Implementation guidance

### Layout (signatures only)

```rust
// src/exp.rs
mod sealed { pub trait Sealed {} }
pub trait Exp: sealed::Sealed { const VALUE: i8; }
pub struct Nn2; pub struct Nn1; pub struct Z; pub struct P1; pub struct P2;
pub trait Plus<R>: Exp { type Out: Exp; }          // NB: no `R: Exp` bound here, or every `Mul` impl must repeat it (try it: E0277)
pub trait Neg: Exp { type Out: Exp; }             // NB: clashes with `std::ops::Neg` (R3 needs both): `use std::ops::Neg` and a glob import of `exp::*` give E0659 ambiguity; import by path or alias one of them
pub trait Half: Exp { type Out: Exp; }            // only even exponents implement it
// src/quantity.rs
pub struct Quantity<L, M, T> { value: f64, _dim: PhantomData<fn() -> (L, M, T)> }
type Sum<A, B> = <A as Plus<B>>::Out;               // alias to tame the bounds
impl<L1, M1, T1, L2, M2, T2> Mul<Quantity<L2, M2, T2>> for Quantity<L1, M1, T1>
where L1: Plus<L2>, M1: Plus<M2>, T1: Plus<T2> { type Output = Quantity<Sum<L1, L2>, Sum<M1, M2>, Sum<T1, T2>>; /* ... */ }
// src/session.rs
pub struct Session<S: State> { inner: Inner, _s: PhantomData<fn() -> S> }
mod state { pub trait Sealed {} }
pub trait State: state::Sealed { const NAME: &'static str; }
pub trait Online: State {}     // sealed marker: Connected and LoggedIn
```

### Decisions you must make and justify

1. **Exponent range and representation.** (a) Lookup table with `macro_rules!` and range −2..=2 (25 pairs, 19 valid) vs −3..=3 (49 pairs). (b) Peano-style `Succ<N>`/`Pred<N>` with an *inductive* `Plus` (unbounded range, more complex impls, worse error messages). (c) nightly `generic_const_exprs` (forbidden). Compare compile times and error readability for (a) and (b) on the same program if you do both.
2. **Store SI or tag by unit?** `Length<U>` with `U: LengthUnit` makes `feet + metres` an error (good!) but needs conversion traits and does not compose to `m/s`. SI-normalised quantities lose the unit at the type level. Decide, and argue with an example where each loses.
3. **Marker spelling:** `PhantomData<T>`, `PhantomData<fn() -> T>`, `PhantomData<(L, M, T)>`. Check `Send`/`Sync`/`Copy`/drop-check behaviour of each with Lab E before choosing.
4. **Where do `Drop` and the transport live?** The *inner-struct pattern* (Lab D). Alternatively: `Option<Box<dyn Transport>>` with `take()`. Compare the cost: one runtime check per transition vs none.
5. **`login` failure type.** `Result<Session<LoggedIn>, (Session<Connected>, LoginError)>` is unusual; compare with `&mut self` returning `Result<(), LoginError>` (cannot change type) and with an error that embeds the session (`LoginError { session: Session<Connected>, kind }`). Pick one; explain how each interacts with `?`.
6. **Shared methods across states.** `impl<S: State> Session<S>` for universal methods, `impl<S: Online> Session<S>` for the sealed marker trait, versus separate inherent `impl` per state. What error does a user see when they call an `Online` method in `Disconnected`?
7. **Which things are `non_exhaustive`?** Think semver: adding an `Error` variant is allowed; adding a field to a plain public struct is breaking unless `non_exhaustive`. What did you give up for users (struct-literal construction outside the crate)?

### Common compiler errors you WILL hit

| Error | Why the compiler is right | Shape of the fix |
|---|---|---|
| **E0308** mismatched types `Quantity<P1,Z,Z>` vs `Quantity<Z,Z,P1>` | The dimension *is* the type: this is the feature | Nothing to fix: the test is `compile_fail,E0308` |
| **E0277** `the trait bound L1: Plus<L2> is not satisfied` | Out-of-range sum has no impl | Intended for overflow; otherwise add the missing table row or extend the range |
| **E0599** `method clone exists for struct Quantity<..>, but its trait bounds were not satisfied` | `derive(Clone)` added `L: Clone`... and the marker is not `Clone` | `#[derive(Clone, Copy)]` on the *markers*, or hand-write the impl without the bounds |
| **E0599** no method `send` for `Session<Connected>` | State machine working (Lab D) | Call `login` first |
| **E0509** / **E0366** | Lab D | Inner-struct pattern |
| **E0382** use of moved value `session` | Transitions consume `self`; you used the old handle | Rebind: `let session = session.login(..)?` |
| **E0505** cannot move out of `session` because it is borrowed (`logout` while `Tx` alive) | `begin(&mut self)` borrows for the lifetime of the `Tx` | End or drop the `Tx` first |
| **E0603** module `sealed` is private (downstream) / **E0277** trait bound `X: sealed::Sealed` not satisfied | Sealing works: downstream cannot name the supertrait, so it cannot implement the sub-trait | Intended: show it in a `compile_fail` doctest |
| **E0639** cannot create non-exhaustive struct using struct expression (downstream) | `#[non_exhaustive]` | Provide a constructor or builder |
| **E0004** non-exhaustive patterns: `_` not covered (downstream `match` over a `non_exhaustive` enum) | Same | Add a wildcard arm |
| *warning* `unused_must_use` | `#[must_use]` on `Tx`; under `-D warnings` an error | Bind it, use it, or `drop` it consciously |

### Experiment: seal it, then attack it (M6)

In `src/lib.rs` define `mod private { pub trait Sealed {} } pub trait State: private::Sealed {}` and implement it for your three states. In a `compile_fail` doctest (which is compiled as a *separate crate*) try, one per block: (1) `struct Mine; impl unitsafe::State for Mine { const NAME: &'static str = "mine"; }` (observed: **E0277**, `Mine: private::Sealed` not satisfied; if you leave `NAME` out you get an extra **E0046** and the snippet no longer isolates the seal); (2) `impl unitsafe::private::Sealed for Mine {}` (observed: **E0603**, module `private` is private); (3) construct a `#[non_exhaustive]` struct literal (**E0639**); (4) exhaustively `match` a `#[non_exhaustive]` enum (**E0004**). Pin each doctest to its code: ```` ```compile_fail,E0277 ````. Then answer: why must the module be *private* but the trait `pub`? What if the trait were `pub(crate)`? (Hint: private-in-public rules: try it, and read the lint/error. Observed on 1.101: it still compiles, with a `private_bounds` *warning* "trait `Sealed` is more private than the item `State`", not an error. So what does the warning protect, and why is the private-*module* form warning-free?)

### Hints

<details><summary>Hint 1 (nudge): `Mul` returns what, exactly?</summary>

Write the *return type* of `v / t` out on paper for `v: Quantity<P1, Z, Nn1>` and `t: Quantity<Z, Z, P1>`. Divide means "add the negated exponents": so `Div` needs two bounds per dimension. How can you avoid repeating `Neg` and `Plus` on every `impl`? (A helper trait `Minus<R>` with `type Out`, implemented once from `Neg` and `Plus`, or the table generating `Minus` directly.)
</details>

<details><summary>Hint 2 (concept pointer): generating the table</summary>

The macro takes lines like `P1 + Nn1 = Z;` and expands each into `impl Plus<Nn1> for P1 { type Out = Z; }`. Use `$( $a:ident + $b:ident = $c:ident; )*`. To make *missing* rows detectable, write a test that, for every pair in `-2..=2`, checks `A::VALUE + B::VALUE` equals `<A as Plus<B>>::Out::VALUE` **when the impl exists**; and a `compile_fail` doctest for one pair that must not exist. (Which side of `-2..=2` does `P2 + P1` fall off?)
</details>

<details><summary>Hint 3 (concept pointer): the derive trap</summary>

Remove the `Copy`/`Clone` derives from your *markers* and keep them on `Quantity`: read the error. Then choose: derive on markers (simple, a bit leaky), or hand-write `impl<L, M, T> Clone for Quantity<L, M, T> { fn clone(&self) -> Self { *self } }` plus `Copy` (no bounds, so it works for *any* marker). Which is better when the markers are sealed and zero-sized?
</details>

<details><summary>Hint 4 (concept pointer): `Display` from types</summary>

The dimension is available as `L::VALUE`, `M::VALUE`, `T::VALUE` (consts). Build the string at run time from `[("kg", M::VALUE), ("m", L::VALUE), ("s", T::VALUE)]`, skipping zeros, writing `^n` only when `n != 1`. Where do the width/precision flags go? (`f.precision()`.) Check: should `Display` for a dimensionless quantity print a unit at all?
</details>

<details><summary>Hint 5 (shape of solution): typestate transition skeleton</summary>

Each transition has the same shape: destructure `self` into `inner`, do the fallible I/O through `inner`, and on success build the *next* `Session<Next>` with `inner` moved in; on failure return the *previous* `Session<Prev>` (rebuilt from the same `inner`) inside the `Err`. Write one private generic helper `fn cast<N: State>(self) -> Session<N>` that changes only the marker, so each transition is a few lines. Why is this helper not `pub`?
</details>

<details><summary>Hint 6 (shape of solution): `DynSession`</summary>

```rust
pub enum DynSession { Disconnected(Session<Disconnected>), Connected(Session<Connected>), LoggedIn(Session<LoggedIn>) }
```

Each runtime method matches on `self` by value (or `mem::replace` with a sentinel if you use `&mut self`: which one avoids an extra state, and why?) and calls the typed transition. A wrong-state call returns `StateError` *and* leaves the session usable.
</details>

## Acceptance criteria

* `cargo test` green (unit + integration + doctests); `cargo clippy --all-targets -- -D warnings` clean; `#![forbid(unsafe_code)]`.
* **≥ 14 `compile_fail` doctests**, each tied to an error code where one exists (`compile_fail,E0308` etc.) and each with a one-line comment *what mistake it demonstrates*. **Caveat:** on stable, `rustdoc` only checks that the snippet fails to compile; it does *not* verify the `EXXXX` in `compile_fail,EXXXX` (try a wrong code and see). So also compile each snippet by hand with `rustc --edition 2024` and confirm the code you wrote, and keep a passing twin so the doctest cannot fail for an unrelated reason. At least: dimension mismatch on `+`; `sqrt` of odd exponent; exponent overflow; `send` before `login`; `logout` while `Tx` alive; `build()` without host; downstream `impl State`; downstream struct literal of a `non_exhaustive` type; reuse of a consumed `Session` (E0382).
* Each `compile_fail` doctest is paired with a *passing* sibling doctest that differs in exactly the offending line: a negative test is only meaningful if its positive twin compiles.
* `size_of` tests: `Quantity<..> == 8`, `Session<S>` is the same size for all `S`, `size_of::<ClientBuilder<Missing, Missing>>() < size_of::<ClientBuilder<Host, Port>>()`.
* Run the full example session (R7) and the output matches byte-for-byte (a `#[test]` with `format!`).
* `must_use` test: a `build.rs`-free check using `cargo clippy -- -D unused_must_use` over an example that drops a `Tx`; keep the failing output in DESIGN.md.
* DESIGN.md documents error-message quality: paste the compiler's output for (a) `meters(1.0) + seconds(1.0)`, (b) an overflowing `Mul`, (c) calling `send` in the wrong state, and rate each 1–5 for clarity with one concrete idea to improve it (naming, a `#[diagnostic::on_unimplemented]`-style note is a stretch goal).

## Reflection (write in DESIGN.md)

1. Why is `size_of::<Quantity<P1, Z, Nn1>>()` equal to `size_of::<f64>()`? What exactly does the compiler do with a `PhantomData` field, and does `PhantomData` exist at run time at all?
2. Explain, using Lab B, why `Add` can be written with const generics on stable but `Mul` cannot, and what you would have to change in your design when `generic_const_exprs` stabilises.
3. **What would break if you changed** `PhantomData<fn() -> (L, M, T)>` to `PhantomData<(L, M, T)>` in `Quantity`? Say which auto traits and which compiler analysis (drop check) are affected, and construct a marker type where it matters.
4. Why do transitions take `self` and not `&mut self`? Give one thing a `&mut self` design could do that yours cannot, and one bug it would allow.
5. **How would this look in your first language and why is the Rust version different?** (Java/C#/TS: generics are erased or reified without *affine* values; you can keep using the old `Connection` after `login`; Python: runtime `if self.state != ...`. What *specific* Rust feature makes the typestate pattern airtight rather than advisory?)
6. What does sealing buy the library author in terms of semver, and what does it cost downstream users? Give an example of a trait you would *not* seal.
7. Which of your compile errors are *good* and which are cryptic? What design change (not a compiler change) would improve the worst one?
8. When would you replace all of this with a runtime-checked `enum`? State your decision rule in terms of: number of states, who writes the calling code, and whether the state is known at compile time.

## Stretch goals

1. **Peano exponents** (`Succ<N>`, `Pred<N>`, sign normalisation) to remove the range limit; compare error messages and compile time with the table. Preview of Module 12's recursion-in-traits discussion.
2. **Rational exponents** (for `sqrt` of anything and Hz^½), and `powi::<3>()` using a `Times<N>` trait.
3. **`#[diagnostic::on_unimplemented]`** on `Plus`/`Online` to improve messages (stable attribute; check which of its options current stable honours).
4. **Typed IDs** (`Id<User>`, `Id<Order>`) with `PhantomData<fn() -> T>`, `Hash/Eq/Ord` implemented *without* bounds on `T`; discuss why `derive` would be wrong here.
5. **Real transport:** `TcpStream` over loopback with a tiny line server in a thread; typestate across `Read/Write`. Preview of Module 09/15.
6. **Const-generic version for a restricted case:** keep `Quantity<const L: i8, ...>` for same-dimension use *and* generate a table of `Mul` impls over a small explicit range with a macro; measure impl count and compile time against the associated-type design.

## Further reading

* The Rust Reference: "Type layout" (zero-sized types), "Subtyping and Variance", "Destructors"; the Rustonomicon chapters "PhantomData", "Subtyping and Variance", "Drop Check".
* `std::marker::PhantomData` docs (the "Ownership and the drop check" section).
* Rust API Guidelines: "Sealed traits protect against downstream implementations" (C-SEALED), "Future proofing" chapter, "Types eagerly implement common traits".
* The Rust Book, "Object-Oriented Programming Features", the section on encoding state and behaviour as types.
* The Embedded Rust Book, "Static Guarantees" / "Typestate Programming" (the same technique on hardware registers).
* The `typenum` crate documentation, **only as a comparison** after you finish M2.
