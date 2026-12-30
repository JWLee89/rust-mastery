# Project 12 — `linalg`: a const-generic matrix library where wrong dimensions do not compile

You will build a small linear-algebra library: `Matrix<T, R, C>` with the dimensions in the *type*, a `Numeric` trait you design yourself, operator overloading including `&a + &b`, determinants and inverses for floats, `Display`, and row/column iterators. The library is only ~600 lines, but nearly every line is a trait-design decision: which bounds go on the struct versus the impl, which operator impls to write by hand versus forward, and what the orphan rule forbids. You also measure the price of generics (monomorphization) instead of taking it on faith.

* **Difficulty:** ★★★★☆
* **Estimated time:** 12–16 hours over 1–2 weeks
* **Prerequisites:** [Module 03 — structs, enums, patterns](../modules/03-structs-enums-patterns/README.md), [Module 04 — errors, modules, testing](../modules/04-errors-modules-testing/README.md), [Module 05 — collections, iterators, closures](../modules/05-collections-iterators-closures/README.md), [Module 06 — traits and generics](../modules/06-traits-generics/README.md) (primary).

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must be able to answer afterward |
|---|---|---|
| Trait design with associated consts (`ZERO`, `ONE`) | Generic `identity()`, matrix product accumulators, `sum` of an empty row | Why is an associated const better than a `fn zero() -> Self` here, and what does `-0.0` vs `0.0` teach about "identity"? |
| Supertraits and bound hygiene | `Numeric: Copy + PartialEq + Add<Output = Self> + ...`; `Float: Numeric + Div + PartialOrd + Neg` | Where should each bound live: on the struct, on the impl block, or on a single method? What does a bound on the struct force on every user? |
| Operator traits (`Add`, `Mul`, `Neg`, `AddAssign`, `Index`) | Whole public API | Why is `Output` an associated type of `Add` and `Rhs` a generic parameter? |
| Impls on references (`&a + &b`) | Without them every matrix op moves or clones its operands | Why does `impl Add for P` not give you `&P + &P`? How do you write 4 combos without writing 4 bodies? |
| Const generics | `Matrix<T, R, C>`, `Mul<Matrix<T, K, C>> for Matrix<T, R, K>`, transpose swapping `R` and `C` | What can a const generic parameter do today (equality of dims), and what can it not (arithmetic like `A + B`)? |
| Generic impls with `where` clauses | `impl<T, const R: usize, const K: usize, const C: usize> Mul<..> for ..` | Which impl blocks are `impl<T: Numeric>` and which are `impl<T: Float>`; why split them? |
| Coherence and the orphan rule | `impl Mul<Matrix<T,R,C>> for T` is rejected; `f64 * Matrix` needs a different shape | What exactly do E0117 and E0210 protect, and what are the two standard escapes? |
| `Default`, `From<[[T; C]; R]>`, conversions | Constructors without a million `new_*` functions | Why is `[T; N]: Default` not available for a const `N`? |
| Iterators borrowing from `&self` | `rows()`, `cols()`, `col(c)` with stride | What is the item type of a column iterator, and what lifetime does it carry? |
| Monomorphization | Each `(T, R, K, C)` combination is separate machine code | How would you *measure* generic code bloat, and what are two ways to reduce it? |

## Ground rules

1. **No crates** (no `num-traits`, `nalgebra`, `ndarray`). You are writing the `num-traits` part yourself on purpose.
2. **No `unsafe`.** No `mem::transmute`, no `MaybeUninit`. Use `std::array::from_fn` for construction.
3. **No `Vec` inside `Matrix`.** The storage is `[[T; C]; R]`. (A heap variant is a stretch goal.) This keeps dimension errors in the type system.
4. **No `unwrap()`/`expect()` in `src/`.** Fallible ops return `Result<_, LinAlgError>` with a hand-written error type implementing `Display` and `std::error::Error`.
5. **No `clone()` in operator impls.** `Numeric: Copy` is how you avoid it; if you want to relax that later you must be able to say what breaks.
6. **Every impl block gets the *weakest* bounds that compile.** After finishing a block, try deleting each bound; keep only those the compiler demands.
7. Write DESIGN.md notes *before* each milestone (see the table).

**Forbidden shortcuts:**

* Don't write `macro_rules!` to generate your operator impls in milestones M1–M3. Write them by hand once, forward the other three combos, and only then (stretch) replace the repetition with a macro. The repetition is what shows you the forwarding pattern and the lifetimes in `impl<'a> Add<&'a Matrix> for &'a Matrix`. (A tiny macro for the `Numeric` impls on primitive types, and one for the concrete `f32`/`f64 * Matrix` impls of M2, is allowed from the start.)
* Don't use `Iterator::sum`/`product` for the matrix product accumulator, and don't use `iter().zip().map().sum()` in `Mul` at first. Write the three nested loops. You are practising indexing through const-generic arrays and the `ZERO` constant; you can refactor to iterators once the tests pass, and measure whether it matters.
* Don't implement `Deref<Target=[[T; C]; R]>` to "get all the array methods for free". It is the Rust version of inheritance abuse (see Module 14), and it hides the operations you are supposed to design.
* Don't make dimensions runtime fields "to make it easier". Dimension mismatch being a compile error is the point.

## Concept labs (do these BEFORE the milestone that needs them)

Type each lab from scratch in `/tmp`. Predict first, in writing.

### Lab 1 — before M2: the orphan rule (deliberately broken, twice)

```rust
use std::ops::Add;
impl Add for Vec<i32> {
    type Output = Vec<i32>;
    fn add(self, o: Vec<i32>) -> Vec<i32> { self.into_iter().zip(o).map(|(a, b)| a + b).collect() }
}
fn main() {}
```

**Predict:** error code. Then **fix it two ways:** (a) a newtype `struct V(Vec<i32>);` (b) define your *own* trait `trait VAdd { fn vadd(&self, o: &Self) -> Self; }` and implement it for `Vec<i32>`. State what each costs the caller.
**Run it.** `E0117`. The newtype version should print `[4, 6]` for `[1,2] + [3,4]`.

Second variant, which is the one your library will tempt you with:

```rust
use std::ops::Mul;
struct V<T>(T);
trait Numeric: Copy { const ONE: Self; }
impl Numeric for f64 { const ONE: f64 = 1.0; }
impl<T: Numeric + Mul<Output = T>> Mul<V<T>> for T { type Output = V<T>; fn mul(self, v: V<T>) -> V<T> { V(self * v.0) } }
fn main() {}
```

**Predict:** this is *not* `E0117`. What is the code? (The message says a type parameter "must be covered by another type".) Why would allowing it be unsound for the ecosystem: imagine another crate adding `impl<T> Mul<V<T>> for Foo`.
**Run it.** `E0210`. **Fix:** write `impl Mul<V<f64>> for f64` for each concrete primitive (a small macro is fine here). Why does the concrete form pass while the generic one does not?
**Explain:** coherence ensures two crates can never provide overlapping impls. For `impl<..> ForeignTrait<A> for B`, at least one of `B, A` must be local, and no *uncovered* type parameter may appear before the first local type.

### Lab 2 — before M3: operators on references

```rust
use std::ops::Add;
#[derive(Debug, Clone, Copy)]
struct P(i32, i32);
impl Add for P { type Output = P; fn add(self, o: P) -> P { P(self.0 + o.0, self.1 + o.1) } }
fn main() {
    let (a, b) = (P(1, 2), P(3, 4));
    println!("{:?}", &a + &b);
}
```

**Predict:** error code and the exact wording of the "cannot add" line. `P` is `Copy`; why does that not help?
**Run it.** `E0369`.
**Fix it two ways:** (a) change the call site, (b) add `impl<'a> Add<&'a P> for &'a P` *forwarding to the by-value impl*. After (b), predict whether `a + &b` compiles. (It does not; why? Which impl would make it?) Expected after (b): `P(4, 6)` for `&a + &b` and for `a + b`.
**Explain:** `a + b` desugars to `Add::add(a, b)`; trait impls are looked up on the exact operand types. There is no auto-ref for operators.

### Lab 3 — before M1: const generics and what they can check

```rust
fn dot<const N: usize>(a: [f32; N], b: [f32; N]) -> f32 { a.iter().zip(&b).map(|(x, y)| x * y).sum() }
fn main() { println!("{}", dot([1.0, 2.0, 3.0], [1.0, 2.0, 3.0, 4.0])); }
```

**Predict:** the error code and which two values of `N` the message mentions. Then **fix** by making the lengths equal (expect `14`).
Second experiment: write `fn hstack<T, const R: usize, const A: usize, const B: usize>(a: M<T,R,A>, b: M<T,R,B>) -> M<T, R, { A + B }>` for any struct `M<T, const R: usize, const C: usize>([[T; C]; R])`.
**Predict:** does it compile on stable? **Run it.** You get the error "generic parameters may not be used in const operations" (no error code). **Explain:** stable const generics allow *equality-matching* and concrete expressions, not arithmetic on parameters. Write down what this means for a block-matrix API (hstack), and what you will do instead (a method that takes the concrete result size as an explicit const argument? a macro? give up?). This limitation shapes your API.

### Lab 4 — before M1: what is `ZERO`?

```rust
trait Zero { const ZERO: Self; }
impl Zero for i32 { const ZERO: i32 = 0; }
impl Zero for f64 { const ZERO: f64 = -0.0; }
fn total<T: Zero + Copy + std::ops::Add<Output = T>>(xs: &[T]) -> T {
    let mut acc = T::ZERO;
    for &x in xs { acc = acc + x; }
    acc
}
fn main() {
    println!("{:?} {:?}", total::<f64>(&[]), total::<i32>(&[]));
    println!("{:?}", 0.0_f64 == -0.0_f64);
}
```

**Predict:** both lines. (`-0.0 0` and `true`.) Why do some numerics libraries *choose* `-0.0` as the additive identity for floats? Then: write `impl<T: Default + Copy, const R: usize, const C: usize> Default for M<T, R, C>` using `[[T::default(); C]; R]`, and a second version that tries `Default::default()` for the array `[T; K]` with const `K`. **Predict** which compiles; **run it** (`E0277`: `[T; K]: Default` is only implemented for fixed lengths up to 32). Explain why `Copy`-repeat syntax works where `Default` does not.

### Lab 5 — before M6: measuring monomorphization

```rust
use std::ops::Add;
#[inline(never)]
fn twice<T: Add<Output = T> + Copy>(x: T) -> T { x + x }
fn main() { println!("{} {} {}", twice(1_i32), twice(2.0_f64), twice(3_u8)); }
```

**Predict:** how many machine-code symbols named `twice` will exist? Build with `rustc --edition 2024 -C opt-level=0 lab5.rs` and run `nm lab5 | grep -c twice`. Expect 3. Now write a second program that instantiates `Matrix`-like `M<f64, N, N>` multiplication for N in 2..=8 (copy your finished `Mul`) and compare `ls -l` of the release binary versus a version that calls it for only N=2. **Predict first**: linear growth? Which part of the growth comes from code and which from debug info (`strip` the binary and compare again)? Record the numbers; M6 uses them.
**Explain:** each distinct `(T, R, K, C)` is compiled separately: that is the zero-cost abstraction on the CPU side and the cost on the code-size side.

## Requirements

**R1. `Numeric` and `Float` traits** (you design the exact bounds; justify them in DESIGN.md). Required members: `const ZERO`, `const ONE`. `Float` additionally: `fn abs(self) -> Self`, `const EPSILON: Self`, division, negation, `PartialOrd`, and a `fn sqrt(self) -> Self`. Implemented for `i32`, `i64`, `f32`, `f64` (`Numeric`) and `f32`, `f64` (`Float`). Users of your crate must be able to implement `Numeric` for their own type (e.g. a `Rational` or `Complex`, see stretch).

**R2. `Matrix<T, const R: usize, const C: usize>`** with private `data: [[T; C]; R]`. Derives: `Clone, Copy, Debug, PartialEq` (decide which derive bounds are right and whether `Eq`/`Hash` are sound for floats). Constructors: `Matrix::zeros()`, `Matrix::from_fn(|r, c| ..)`, `Matrix::identity()` (square only; not callable on non-square at compile time), `Default`, `From<[[T; C]; R]> for Matrix` and the reverse `From<Matrix<T, R, C>> for [[T; C]; R]`. Before writing the reverse impl, predict whether the orphan rule allows it (the `Self` type is a foreign array; the trait is foreign; the local type is only a trait parameter). Try it and explain the result in terms of "covered" type parameters.

**R3. Operators.** `Add`, `Sub` (same dims), `Neg` (needs `T: Neg`), `Mul` (matrix-matrix with `R×K · K×C → R×C`; matrix-scalar `M * T`; and `f32`/`f64` `* M`), `AddAssign`, `SubAssign`, `MulAssign<T>`. For `Add`, `Sub`, and matrix `Mul`: all four owned/borrowed combinations (`a+b`, `&a+b`, `a+&b`, `&a+&b`), with the three extra forms *forwarding* to one implementation. `Index<(usize, usize)>` and `IndexMut` (panic with a clear message on out-of-range, document it), and `get(r, c) -> Option<&T>`.

**R4. Shape operations.** `transpose() -> Matrix<T, C, R>`; `trace()` on square; `is_symmetric()`; `row(r) -> &[T; C]`; `col(c) -> impl Iterator<Item = &T>`; `rows() -> impl Iterator<Item = &[T; C]>`; `cols() -> impl Iterator<Item = impl Iterator<Item = &T>>`; `iter()` row-major over all elements; `IntoIterator for Matrix<T,R,C>` (by value, row-major) and for `&Matrix`. (`impl Trait` is not allowed in an associated type on stable, so `type IntoIter` must be a nameable type; think `std::iter::Flatten<..>`.) Also, for `Float` matrices, `approx_eq(&self, other: &Self, tol: T) -> bool` (every entry differs by at most `tol`); the example session uses it.

**R5. Vectors.** `type Vector<T, const N: usize> = Matrix<T, N, 1>;` plus `Index<usize>` for it, `dot`, `norm()` (Float), `normalize()` (returns `Result`; a zero-length vector gives an `Err`, say which variant), and `cross` on `Vector<T, 3>` only (impl block with concrete `3`).

**R6. Float algorithms (square matrices only).** `determinant() -> T` and `inverse() -> Result<Self, LinAlgError>` via Gaussian elimination with partial pivoting. Singular means a pivot with `abs() < EPSILON * scale` (document your tolerance choice). `solve(&self, b: &Vector<T,N>) -> Result<Vector<T,N>, LinAlgError>`. Hard-code *no* special case for 2×2/3×3 in v1; the algorithm must work for any `N` including `N = 0` and `N = 1` (what are `det` of a 0×0 and of `[[x]]`?). Decide and document what `inverse()` of a 0×0 matrix returns (the empty matrix is its own inverse, or `Err(DimensionZero)`; pick one and test it).

**R7. `Display`.** Output for `Matrix::<f64,2,2>::from([[1.0, 2.5], [3.0, 4.0]])`:

```text
[ 1.0  2.5 ]
[ 3.0  4.0 ]
```

Note that `format!("{}", 1.0_f64)` is `1`, not `1.0`, so you cannot just forward to `T`'s `Display`; with no precision given, format cells with `{:?}` (this is why `Numeric: Debug`), which prints `1.0` for floats and `1` for integers.

Columns are right-aligned to the widest cell. Honour precision: `format!("{:.2}", m)` prints `1.00`, `2.50`... Apply the formatter's `precision()` to each cell. Beware: `write!(f, "{:.*}", p, x)` inside your `fmt` silently ignores the caller's `width` (the inner format string has its own, empty, width spec). Decide how you handle width (`f.width()`, or format each cell to a `String` and use `Formatter::pad`), and test it.

**R8. Errors.** `enum LinAlgError { Singular, NotInvertible, DimensionZero }` (adjust names), `Display` + `Error`, `PartialEq` for tests.

**Example session (doc-test material):**

```text
let a = Matrix::from([[1.0, 2.0], [3.0, 4.0]]);
let b = Matrix::<f64, 2, 2>::identity();
assert_eq!(&a * &b, a);
assert_eq!((&a + &a)[(1, 1)], 8.0);
let inv = a.inverse()?;                    // ~[[-2, 1], [1.5, -0.5]] (rounding: compare with approx_eq, not ==)
assert!((&a * &inv).approx_eq(&b, 1e-12));
let c = Matrix::from([[1.0, 2.0, 3.0]]);   // 1x3
let _ = &a * &c;                           // MUST NOT COMPILE  (2x2 * 1x3)
```

## Milestones

| # | What | Done when | Think first (DESIGN.md) | Checkpoint question |
|---|---|---|---|---|
| M1 | `Numeric` trait, impls for primitives, `Matrix` struct, constructors, `Default`, `From<array>` | `zeros/identity/from_fn` tests; `identity` does not compile for 2×3 (doc-test `compile_fail`) | What are the minimal supertraits of `Numeric`? Which bounds on the *struct* (none?) vs. on impls? Is `Copy` a bound on `Numeric` or on each impl? | Why do `Matrix` derives give `Matrix<f64,2,2>: Copy` but `Matrix<String,2,2>: !Copy`? Where in the derive expansion do you see that? |
| M2 | Orphan-rule-aware scalar ops: `Matrix * T`, `f64 * Matrix`, `Neg`, assign-ops | Scalar tests pass | Which ops can be *generic* over `T` and which need concrete primitive impls? Write Lab 1's conclusion into DESIGN.md. | Why is `impl<T: Numeric> Mul<Matrix<T,R,C>> for T` rejected? |
| M3 | Matrix `+`, `-`, `*` with all four ownership combos; `Index<(usize,usize)>` | Example session passes; 2×2·1×3 is a `compile_fail` doc-test (`E0308`; the example uses `&a * &c`: the owned form `a * c` reports `E0277` once `Mul<T>` also exists) | Which of the four impls holds the body? What are the lifetimes in `impl<'a, 'b, ..> Add<&'b Matrix> for &'a Matrix`? Do you need two lifetimes or one? | Does `a + &b` consume `a`? Is that observable when `T: Copy`? |
| M4 | Iterators and shape ops (R4), `Vector` alias with `dot`/`cross` | `col` and `cols` tests; `transpose().transpose() == original` as a property test over a hand-rolled PRNG | What type does `cols()` return? Can you name it without `impl Trait`? Who owns the stride arithmetic? | What lifetime does the `col` iterator carry and what does it borrow? |
| M5 | `Float`, `determinant`, `inverse`, `solve` | Round-trip `a * a.inverse() ≈ I` for 200 random well-conditioned 3×3 and 5×5; singular matrices return `Err` | Which `impl` block holds these (`T: Float`)? Why can't the *integer* matrix have `inverse`? What tolerance, and relative to what? | What is the failure mode of `abs() == 0.0` as the singularity test? |
| M6 | `Display`, `Error`, docs, and the monomorphization study | Display tests (precision, width); size table from Lab 5 re-run on the finished crate and recorded | Which `fmt` traits (`Display`, `Debug`, `LowerExp`) will you support, and does width apply to the whole matrix or to each cell? | Name two ways to reduce monomorphized code without changing the public API (e.g. a non-generic inner function on slices). |

## Implementation guidance

### Suggested layout (signatures only)

```rust
// numeric.rs
pub trait Numeric: Copy + PartialEq + std::fmt::Debug
    + std::ops::Add<Output = Self> + std::ops::Sub<Output = Self> + std::ops::Mul<Output = Self>
{ const ZERO: Self; const ONE: Self; }
pub trait Float: Numeric + PartialOrd + std::ops::Neg<Output = Self> + std::ops::Div<Output = Self> {
    const EPSILON: Self;
    fn abs(self) -> Self;
    fn sqrt(self) -> Self;
}

// matrix.rs
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix<T, const R: usize, const C: usize> { data: [[T; C]; R] }
pub type Vector<T, const N: usize> = Matrix<T, N, 1>;

impl<T, const R: usize, const C: usize> Matrix<T, R, C> {          // NO bounds: what can you do here?
    pub fn from_fn(f: impl FnMut(usize, usize) -> T) -> Self;
    pub fn get(&self, r: usize, c: usize) -> Option<&T>;
    pub fn rows(&self) -> impl Iterator<Item = &[T; C]>;
}
impl<T: Numeric, const R: usize, const C: usize> Matrix<T, R, C> { pub fn zeros() -> Self; pub fn transpose(&self) -> Matrix<T, C, R>; }
impl<T: Numeric, const N: usize> Matrix<T, N, N> { pub fn identity() -> Self; pub fn trace(&self) -> T; }
impl<T: Float, const N: usize> Matrix<T, N, N> { pub fn determinant(&self) -> T; pub fn inverse(&self) -> Result<Self, LinAlgError>; }
impl<T: Numeric> Vector<T, 3> { pub fn cross(&self, other: &Self) -> Self; }

impl<T: Numeric, const R: usize, const K: usize, const C: usize> std::ops::Mul<Matrix<T, K, C>> for Matrix<T, R, K> {
    type Output = Matrix<T, R, C>;
    /* fn mul */
}
```

### Key design decisions (choose, justify)

1. **`Numeric: Copy` vs. a `Clone`-based design.** `Copy` makes every operator body trivially move-free and lets `a + b` compile with plain indexing. A `Clone` design admits big-number types but forces `.clone()` in every inner loop or `&T: Add<&T>` bounds (higher-ranked: `for<'a> &'a T: Add<&'a T, Output = T>`). Pick one; list the user-visible consequence.
2. **Where do bounds live?** On the struct (`struct Matrix<T: Numeric, ..>`) every function that merely *mentions* the type then needs the bound; on impl blocks the type is usable for anything. The community convention is "no bounds on the struct unless the struct itself needs them (e.g. it calls `Drop` or stores a reference)". Argue for or against.
3. **Forwarding the four ownership combos.** The by-reference impl is the "real" one when `T: Copy` since it needs no moves; the by-value impls call it. Alternatively write a private `fn add_impl(&self, o: &Self) -> Self` and call it from four trait impls. Which gives better error messages and fewer lifetimes?
4. **`Vector` as a type alias vs. a newtype.** An alias inherits all matrix operations (including `transpose` of a vector, `Mul` of two vectors with shape errors) but you cannot add inherent methods that conflict, and `Display` looks like a column matrix. A newtype gives a clean API but needs `Deref`-free forwarding for every op. Choose; say what you give up.
5. **`determinant` for integer matrices.** Rejected (needs `Float`) or Bareiss fraction-free algorithm for `Numeric + Div`? Decide scope; note the integer-overflow behaviour for `i32` in debug vs. release builds.
6. **`MulAssign<&Matrix>`.** `a *= &b` only type-checks when `b` is `C×C` (the result must have `a`'s shape). Implementing it as `*self = &*self * rhs` is correct; updating `self` in place while reading it is not. Explain why in-place accumulation reads already-overwritten entries, and why `T: Copy` makes the temporary cheap.

### Compiler errors you WILL hit (why the compiler is right)

* **`E0369` "binary operation `+` cannot be applied to type `T`"** inside generic `add`. The compiler knows nothing about `T` beyond its bounds. Fix shape: add `Add<Output = T>` (or take it from `Numeric`). The `Output = T` part is separate; forgetting it gives `E0308` (expected `T`, found `<T as Add>::Output`).
* **`E0277` "the trait bound `T: Copy` is not satisfied"** on `[[T::ZERO; C]; R]`. Array-repeat requires `Copy` (or a const). Fix shape: put `Copy` under `Numeric`, or build with `std::array::from_fn`.
* **A suspected `E0119` that never comes.** You wrote both `impl Mul<T> for Matrix<T,R,C>` and `impl Mul<Matrix<T,K,C>> for Matrix<T,R,K>`. Predict whether they overlap. (They do not: overlap would need `T = Matrix<T, K, C>`, an infinitely sized type, which the coherence checker rejects via the occurs check.) Now add `impl Numeric for Matrix<..>` (useful for block matrices) and re-check: still no conflict? Explain why, then predict and test what *would* conflict: a blanket `impl<S: Numeric, ..> Mul<S> for Matrix<S,..>` next to `impl<T: Numeric, ..> Mul<f64> for Matrix<T,..>` (`E0119`, but only once `f64: Numeric`; which type makes both apply at once, and why is there no error before that impl exists?).
* **`E0207` "unconstrained const parameter"** on `impl<T, const R: usize, const C: usize> Foo for Matrix<T, R, 1>` when `C` appears nowhere. A parameter on an impl must be determined by the self type or trait ref. Fix shape: delete it.
* **A possible `E0502` inside `IndexMut`-based loops** like `m[(i, j)] += m[(i, k)] * m[(k, j)]` (in generic code `Numeric` has no `AddAssign`, so you first get `E0368`; add `T: AddAssign` and the `E0502` appears; on a concrete `i64` matrix the same line compiles), or when you hold a `&mut` row while reading another (`E0503`/`E0502`). Predict which forms compile (for `Copy` elements, plain `m[a] = m[b] + m[c] * m[d]` does), then test each and explain which borrow is live when. The fix when one fails: copy the element into a local first; `T: Copy` is why that is free.
* **`E0599` "method exists but trait bounds were not satisfied"** when calling `.determinant()` on `Matrix<i32, 2, 2>`. Read the *entire* message; it names the unmet bound. This is the diagnostic users of your library see.
* **No error at all in `transpose`** if you build the result with `from_fn(|r, c| self[(r, c)])`: the result is `C×R`, so the closure's `(r, c)` range over the *result* and are swapped relative to `self`. This compiles, then panics or silently gives wrong answers. The type checker cannot catch an index-order bug; tests will (Hint 3).

### Hints

<details><summary>Hint 1: nudge — what does the `Mul` impl need to be generic over?</summary>

Count the dimensions in `R×K · K×C`: three const parameters plus `T`. Write the impl header first, with an empty body and `todo!()`, and make `let c: Matrix<f64,2,4> = a * b;` type-check before writing any loops.
</details>

<details><summary>Hint 2: concept pointer — references in operator impls</summary>

`impl<'a, T, ...> Add<&'a Matrix<T,R,C>> for &'a Matrix<T,R,C>` ties both operands to the *same* lifetime. Is that too restrictive? Try two lifetimes; try an elided `'_`. Which compile for `&a + &b` when `a` and `b` have different scopes? Variance (Module 07) is why one lifetime usually works.
</details>

<details><summary>Hint 3: concept pointer — test tools for index bugs</summary>

Use *asymmetric* test matrices (e.g. 2×3 with distinct entries `1..=6`), never symmetric ones, and check `transpose` and `Mul` against hand-computed answers written as arrays.
</details>

<details><summary>Hint 4: shape of the solution — Gaussian elimination</summary>

Work on a copy of `self.data` (`Copy`!) and an identity matrix (for `inverse`). For each column: find the row at/below it with the largest `abs()`; if it is below tolerance return `Err`; swap rows (this flips the sign of the determinant: track it); scale the pivot row; eliminate the column from all other rows. Determinant is the product of the pivots times the swap sign.
</details>

<details><summary>Hint 5: shape of the solution — `cols()` without naming the type</summary>

`cols()` is "for each `c` in `0..C`, an iterator over `self.data[r][c]` for `r in 0..R`". Think `(0..C).map(move |c| ...)` returning a closure-captured `&self` and a nested iterator. With `impl Iterator<Item = impl Iterator<Item = &T>>` you must be sure the *inner* `impl` captures the right lifetime; edition 2024 captures all in-scope lifetimes by default.
</details>

## Acceptance criteria

* `cargo test` passes, including doc-tests. At least these doc-tests: ``compile_fail,E0308`` for mismatched `Mul` dimensions; a `compile_fail` for `identity()` on 2×3 (find the error code yourself and record it in the fence); a passing example of each operator combo.
* Named unit tests: `mul_non_square_matches_hand_computation`, `transpose_swaps_dims_and_entries`, `ref_operand_combos_agree`, `inverse_roundtrip_random`, `singular_returns_err`, `det_of_0x0_and_1x1`, `display_precision_and_alignment`, `index_out_of_bounds_panics` (`#[should_panic(expected = "...")]`), `default_is_zeros`.
* `cargo clippy --all-targets -- -D warnings` clean. In particular, resolve `clippy::needless_range_loop` warnings *thoughtfully*: in the matrix product, is an iterator version clearer? Note your decision.
* `cargo doc` has no broken intra-doc links; every public item has a doc comment with a runnable example where sensible.
* Monomorphization study recorded in DESIGN.md: table of release binary size (stripped) for dims {2}, {2..=4}, {2..=8}, and one sentence on the trend.
* Property-style tests with a hand-written xorshift PRNG (no `rand` crate): `(A·B)ᵀ == Bᵀ·Aᵀ` for random integer matrices (use `i64` so equality is exact), and `(A + B) + C == A + (B + C)` for `i64`. Explain in a comment why the same test with `f64` must use a tolerance.
* No `unsafe`; no `unwrap`/`expect` in `src/`.

## Reflection (write in DESIGN.md)

1. Why is `Output` an associated type on `Add` while `Rhs` is a type parameter? Give an example impl set where making `Rhs` associated would be impossible.
2. Explain `E0210` in your own words, using a concrete second crate that could break yours.
3. **What would break if you changed `Numeric: Copy` to `Numeric: Clone`?** List every place in your crate that stops compiling and the idiom you would use in each.
4. Why does `Mul<Matrix<T, K, C>> for Matrix<T, R, K>` reject `2×2 · 1×3` at compile time, and what did the compiler *infer* (name the const parameters and the values it tried to unify)?
5. **How would this look in your first language and why is the Rust version different?** (Dynamic shapes checked at runtime? Templates/generics with duck-typing? Operator overloading as methods on a class?) Which errors does a user of your Rust library get at compile time that they'd get at runtime there, and what do they pay for it (error message quality, code size, API rigidity)?
6. Where did monomorphization help (what got inlined/unrolled?) and where did it hurt (binary size, compile time)?
7. Why is `impl From<Matrix<T, R, C>> for [[T; C]; R]` accepted while `impl<T> From<Matrix<T,R,C>> for T` is not? What does "covered" mean in the orphan rule?
8. Your `Display` ignored `width` at first. What is `Formatter::pad` for, and why is formatting itself a trait-based API instead of a function taking a format string?

## Stretch goals

1. **`Complex<T>` / `Rational`:** implement `Numeric` for your own types, and run `inverse` on a `Matrix<Rational, 3, 3>` for *exact* results. Concept: trait extensibility and why `Float` must not be implemented for it.
2. **Replace the repetition with `macro_rules!`** for the four-combo operator forwarding (preview of [Module 12](../modules/12-macros-and-advanced-types/README.md)). Compare compile errors for a user who misuses the macro versus the hand-written impls.
3. **Heap-backed `DynMatrix<T>`** with runtime dims and a `TryFrom<DynMatrix<T>> for Matrix<T, R, C>`. Concept: fallible conversions and bridging static and dynamic shape.
4. **Blocked/cache-aware multiplication** (loop tiling) and a benchmark with `std::hint::black_box`; compare i-j-k with i-k-j loop order (preview of [Module 13](../modules/13-performance-engineering/README.md)).
5. **`Matrix<T, R, C>: Send + Sync` auto traits:** write a test that fails to compile if `T = Rc<i32>` is sent to a thread (`compile_fail`), then a `scoped thread` parallel `Mul` splitting output rows with `chunks_mut` (preview of [Module 09](../modules/09-concurrency/README.md)).
6. **Nightly-only experiment:** enable `generic_const_exprs` in a scratch crate to write `hstack` from Lab 3, and write a half-page on why it is not stable (soundness and inference concerns).

## Further reading

* The Rust Book: "Generic Types, Traits, and Lifetimes" and the "Advanced Traits" section of the advanced-features chapter (operator overloading, associated types, default type parameters, the newtype pattern). Chapter numbers shift between editions.
* The Rust Reference: "Trait and lifetime bounds", "Implementations" (orphan rules), "Const generics".
* std docs: `std::ops` module (every operator trait), `std::array::from_fn`, `std::fmt::Formatter` (`precision`, `width`, `pad`), `std::hint::black_box`.
* RFC 2451 ("Re-rebalancing coherence") for the orphan rule's precise statement.
* The Rust Performance Book (nnethercote.github.io/perf-book), its sections on compile times and binary size.
