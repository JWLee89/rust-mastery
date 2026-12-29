# Module 01 — Language Basics: Types, Expressions, Control Flow

> **Time budget:** 7 days at 1.5–3 h/day. **Prerequisite:** Module 00 (toolchain, `cargo test`, `cargo clippy`).
> **Exercises:** `modules/01-basics/exercises` (crate `m01-exercises`, 18 exercises).
> **Broken files:** `modules/01-basics/broken/` (10 "make it compile" files).
> **Also in this module:** [`drills.md`](drills.md) (timed katas), [`project.md`](project.md) (mini-project).

---

## 1. Why this matters

Every system you will ever write by hand, whether a database page cache, a network protocol parser, or an allocator, comes down to moving integers, bytes and floats around under precise rules. Rust's basic types look like C's, but the rules are stricter. There are **no implicit numeric conversions**. **Integer overflow is a bug, not a quirk**, and debug builds catch it. **`char` is not a byte.** **Floats are not totally ordered.** **Almost everything is an expression.** When you know these rules cold, you stop fighting the compiler over trivia and start using it as a proof assistant: the type of every value and the outcome of every arithmetic edge case is something you *decided*, not something that happened to you. That is the foundation the rest of this curriculum stands on. Module 02 (ownership) builds on the stack-value model from this module, and module 13 (performance) builds on the sizes and layouts you learn here.

---

## 2. Mental model: values are boxes of bits with a type that decides what the bits mean

Think of every local variable as a **fixed-size box on the stack**. The type tells the compiler two things: how big the box is (`size_of`) and where it may start in memory (`align_of`). It also says how to read the bits inside. The same 8 bits `1111_1111` mean `255` as a `u8` and `-1` as an `i8`. Nothing in the hardware distinguishes them. Only the type does.

```text
fn main() {                      stack frame of main (grows downward on most targets)
    let a: u8   = 255;           +-------------------------------+
    let b: i8   = -1;            | a: u8    | 1111_1111         |  1 byte, align 1
    let c: u32  = 7;             | b: i8    | 1111_1111         |  1 byte, align 1  (same bits!)
    let d: char = 'é';           | c: u32   | 00 00 00 07       |  4 bytes, align 4
    let e: (u8, u64) = (1, 2);   | d: char  | 00 00 00 E9       |  4 bytes: U+00E9, NOT UTF-8
    let f: [u16; 3] = [1, 2, 3]; | e: (u8,u64) | u64 | u8 | pad7 | 16 bytes, align 8
}                                | f: [u16;3]  | 1 | 2 | 3       |  6 bytes, align 2
                                 +-------------------------------+
```

(The compiler can reorder locals, keep them in registers, or delete them. The diagram shows the *logical* layout of each value, not a guaranteed frame layout.)

Three ideas carry you through this module:

1. **Bindings are names for boxes.** `let` creates a box; `mut` lets you overwrite its contents; *shadowing* creates a **new** box with the same name.
2. **Expressions produce values; statements don't.** A block `{ ... }` is an expression whose value is its last expression. That one rule explains `if`-as-value, `match`-as-value, `loop`-with-value, and the infamous "trailing semicolon" error.
3. **Conversions are explicit and say what they do on failure.** `From` = cannot fail. `TryFrom` = might fail and returns a `Result`. `as` = never fails and silently truncates, wraps or saturates.

---

## 3. Core concepts

### 3.1 `let`, `mut`, shadowing, `const`, `static`

```rust
let x = 5;          // immutable binding; type inferred as i32 (the integer default)
let mut y = 5;      // mutable binding
y += 1;             // OK
// x += 1;          // error[E0384]: cannot assign twice to immutable variable `x`

let input = "42";             // &str
let input: u32 = input.parse().unwrap(); // NEW binding, new type; the old one is shadowed
```

**Shadowing vs `mut`.** `let x = x + 1;` makes a *second* variable that happens to have the same name. The first one still exists until the end of its scope, but you can no longer name it. Shadowing can change the type. `mut` cannot. Idiomatic uses: transforming a value through stages (`let s = s.trim();`) and "freezing" a value after setup (`let mut v = ...; fill(&mut v); let v = v;`).

Shadowing is scoped. That is the subject of the first predict-the-output exercise:

```rust
let x = 6;
{
    let x = x * 2;   // a new x = 12, visible only inside the braces
}
// x is 6 again here: the inner binding died with its block
```

**`const` vs `static`:**

| | `const N: usize = 4;` | `static GREETING: &str = "hi";` |
|---|---|---|
| What it is | A compile-time value, **inlined at every use** | A single memory location with a fixed address for the whole program |
| Type annotation | Required | Required |
| Initializer | Must be const-evaluable (literals, `const fn` calls) | Same |
| Mutable? | Never | `static mut` exists, but every access is `unsafe` |
| Use for | Numbers, array lengths, config constants | Large tables you want exactly once in the binary; globals that need an address |
| Naming | `SCREAMING_SNAKE_CASE` (lint `non_upper_case_globals`) | same |

```rust
const KIB: usize = 1024;
const BUF_LEN: usize = 64 * KIB;          // const arithmetic is fine
static LOOKUP: [u8; 4] = [1, 2, 4, 8];    // one copy in the binary's read-only data

const fn square(x: u32) -> u32 { x * x }  // callable at compile time AND at runtime
const AREA: u32 = square(12);
```

If you call a non-`const` fn in a const initializer you get **E0015** (see `broken/b07_const_needs_const_fn.rs`). In **edition 2024**, taking a reference to a `static mut` (`&COUNTER`) is a hard error by default (`static_mut_refs` lint, deny-by-default). Real code uses atomics or `Mutex` instead (module 09).

### 3.2 Scalar types

| Type | Size (bytes) | Range / meaning |
|---|---|---|
| `i8` / `u8` | 1 | −128..=127 / 0..=255 |
| `i16` / `u16` | 2 | ±32 767 / 0..=65 535 |
| `i32` / `u32` | 4 | ±2.1·10⁹ / 0..=4.29·10⁹ — **`i32` is the default integer type** |
| `i64` / `u64` | 8 | ±9.2·10¹⁸ / 0..=1.8·10¹⁹ |
| `i128` / `u128` | 16 | ±1.7·10³⁸ / 0..=3.4·10³⁸ (align 16 on x86_64 and aarch64) |
| `isize` / `usize` | pointer width (8 on 64-bit) | indices, lengths, memory offsets |
| `f32` / `f64` | 4 / 8 | IEEE 754 binary32/binary64 — **`f64` is the default float** |
| `bool` | 1 | only bit patterns `0x00` and `0x01` are valid |
| `char` | 4 | a Unicode scalar value: `0..=0x10FFFF` minus surrogates `0xD800..=0xDFFF` |
| `()` | 0 | the unit type: "no meaningful value" |

**`usize` is the type of indices and lengths.** `arr[i]` requires `i: usize`. `v.len()` returns `usize`. Indexing with an `i64` is **E0277** ("the type `[i32]` cannot be indexed by `i64`"; see `broken/b10_usize_index.rs`). Choose types like this: `usize` for anything that counts or indexes memory, fixed widths (`u32`, `i64`, `u8`) for data with a domain or a wire format, and `i32` when you truly don't care.

**Integer literals** take their type from context. When there's no context, they fall back to `i32` (or `f64` for floats). You can pin the type with a suffix, and underscores are free separators:

```rust
let a = 1_000_000u64;   // suffix
let b = 0xFF_u8;        // hex
let c = 0o755;          // octal, i32
let d = 0b1010_1010u8;  // binary
let e = b'A';           // byte literal: u8 = 65
let f = 2.5e-3_f32;     // float with exponent and suffix
let g = 1e6 as u32;     // 1_000_000 — floats with exponents are f64
```

A literal that doesn't fit its type is a compile error. `let x: u8 = 256;` fails with "literal out of range for `u8`" (`overflowing_literals`, deny-by-default). Clippy's `unreadable_literal` (pedantic) asks for `_` separators in long literals.

#### Overflow: debug vs release

```rust
let x: u8 = 255;
let y = x + 1;   // what happens?
```

* If the overflow is visible at compile time (constants), it's a **compile error**: "this arithmetic operation will overflow" (`arithmetic_overflow`, deny-by-default).
* In a **debug build** (`cargo build`, `cargo test`) on runtime values it **panics**: `attempt to add with overflow`.
* In a **release build** (`cargo build --release`) it **wraps** silently (two's complement): `255u8 + 1 == 0`.

This is controlled by the `overflow-checks` profile setting, which defaults to the value of `debug-assertions`. Integer overflow is **never undefined behavior** in Rust, unlike signed overflow in C. It is still a **logic bug** unless you said otherwise. You say otherwise with one of four method families:

| Family | `250u8.?_add(10)` | Returns | Use when |
|---|---|---|---|
| `wrapping_add` | `4` | `u8` | Wrap-around **is the spec**: hashes, checksums, RNGs, ring-buffer counters |
| `checked_add` | `None` | `Option<u8>` | Overflow means invalid input: sizes from files/network, user math |
| `saturating_add` | `255` | `u8` | Clamping makes sense: volume, health bars, counters that must not wrap |
| `overflowing_add` | `(4, true)` | `(u8, bool)` | You need the carry/borrow: bignums, emulators |

The same families exist for `sub`, `mul`, `div`, `rem`, `neg`, `shl`, `shr`, `pow`, `abs`. There is also `std::num::Wrapping<T>` and `Saturating<T>`, newtypes whose operators wrap or saturate. Other overflow traps worth memorizing:

* `i32::MIN.abs()` overflows, because +2 147 483 648 doesn't fit. Use `checked_abs`, or `unsigned_abs` (returns `u32`, total).
* `i32::MIN / -1` overflows. `checked_div` returns `None`.
* `(a + b) / 2` overflows for big `a`, `b`. Use `a.midpoint(b)` (stable for unsigned integers and floats since 1.85, for signed integers since 1.87; the signed version rounds toward zero).
* `(a - b).abs()` overflows. `a.abs_diff(b)` returns the unsigned type and never overflows.
* `x - 1` on a `usize` that is `0` panics in debug and becomes `usize::MAX` in release. This is the #1 source of index bugs. Use `checked_sub` or restructure (exercise 17).

**Division semantics:** `/` on integers truncates toward zero, and `%` takes the sign of the dividend, exactly like C and unlike Python: `-7 / 2 == -3`, `-7 % 2 == -1`. For mathematical (floor-like) behavior use `div_euclid` and `rem_euclid`: `(-7i32).div_euclid(2) == -4`, `(-7i32).rem_euclid(2) == 1` (always ≥ 0 for a positive divisor). Division by zero always panics for integers, even in release.

#### Floats: IEEE 754, NaN, and why `f64` is not `Ord`

```text
f64 bit layout (binary64):
 63  62 ........ 52 51 ............................................ 0
+---+--------------+-----------------------------------------------+
| s | exponent (11)|                 fraction (52)                 |
+---+--------------+-----------------------------------------------+
value = (-1)^s * 1.fraction * 2^(exponent - 1023)   (for normal numbers)
```

* `0.1 + 0.2 == 0.30000000000000004`, because 0.1 has no finite binary representation. **Never compare floats with `==` after arithmetic.** Compare with a tolerance (exercise 06). Clippy's `float_cmp` (pedantic) flags `==` on floats.
* `f64` can represent every integer exactly only up to 2⁵³, and `f32` only up to 2²⁴. `16_777_217i32 as f32 == 16_777_216.0`.
* **NaN** ("not a number", e.g. `0.0 / 0.0`) compares unequal to everything, *including itself*. `NAN == NAN` is `false`, and `NAN < 1.0`, `NAN > 1.0` and `NAN >= NAN` are all false too. Only `!=` is true.
* So floats implement `PartialEq` and `PartialOrd`, **not** `Eq` and `Ord`. Equality is not reflexive and comparison can return `None`: `1.0.partial_cmp(&f64::NAN) == None`. Consequences: `[f64]::sort()` does not compile, `.iter().max()` does not compile (E0277: "the trait bound `f64: Ord` is not satisfied"), and `f64` can't be a `BTreeMap` key or a `HashMap` key.
* The fix is **`f64::total_cmp`**, the IEEE 754 *totalOrder* predicate: `-NaN < -inf < … < -0.0 < +0.0 < … < +inf < +NaN`. Sort with `v.sort_by(f64::total_cmp)`.
* `f64::max`/`min` ignore a NaN operand: `f64::NAN.max(1.0) == 1.0`.
* `0.0 == -0.0` is `true`, but they have different bits, and `total_cmp` orders them.

Floats do **not** panic: `1.0 / 0.0 == f64::INFINITY`. NaN propagates through arithmetic silently, so validate at the boundaries (`is_nan`, `is_finite`).

#### `char` vs `u8`

A `char` is a **4-byte Unicode scalar value**, not a byte and not a UTF-8 sequence. `'é'` is the number `0xE9` stored in 4 bytes. In a UTF-8 `String`, the same character occupies 2 bytes (`C3 A9`). Strings are covered in module 02; for now:

```rust
let c: char = '🦀';            // U+1F980
assert_eq!(c as u32, 0x1F980); // char -> integer: always fine, `as` gives the code point
assert_eq!(c.len_utf8(), 4);   // bytes it would occupy inside a String

let b: u8 = b'a';              // a byte literal is a u8, NOT a char
assert_eq!(b as char, 'a');    // u8 -> char: the ONLY integer->char `as` cast allowed

// let bad = 0xD800u32 as char;  // error[E0604]: only `u8` can be cast as `char`, not `u32`
assert_eq!(char::from_u32(0xD800), None);         // checked: surrogates aren't chars
assert_eq!(char::from_digit(7, 10), Some('7'));
assert_eq!('f'.to_digit(16), Some(15));
```

Why is `u8 as char` allowed but `u32 as char` not? Every value 0..=255 is a valid scalar (U+0000..=U+00FF, Latin-1), so the cast cannot produce an invalid `char`. Many `u32`s are not valid scalars, and an invalid `char` would be undefined behavior. Prefer the `u8` methods (`is_ascii_digit`, `to_ascii_lowercase`, `eq_ignore_ascii_case`) when you process bytes. They are faster than decoding to `char`.

`bool` is 1 byte. Converting `bool` to an integer goes through `u8::from(b)` (0 or 1), which is handy for branch-free counting (exercise 17). There is no integer→bool cast: write `x != 0`.

### 3.3 Compound types: tuples and arrays

**Tuples** group a fixed number of values of possibly different types: `let t: (i32, f64, char) = (1, 2.0, 'c');`. Access fields with `t.0`, `t.2`, or destructure them: `let (a, b, c) = t;`. The empty tuple `()` is the unit type. Tuples are `Copy` if all their elements are. Since 1.59 you can destructure in assignments: `(a, b) = (b, a % b);` (Euclid in one line, exercise 04).

**Arrays** `[T; N]` hold exactly `N` values of one type, **inline**. There's no pointer and no heap, so the array *is* the bytes. `N` is part of the type: `[u8; 3]` and `[u8; 4]` are different types.

```rust
let a = [1, 2, 3];          // [i32; 3]
let z = [0u8; 1024];        // repeat expression: 1024 zero bytes, on the stack
let grid = [[false; 8]; 8]; // 2-D: [[bool; 8]; 8], 64 contiguous bytes
let first = a[0];           // bounds-checked: a[10] with a runtime index panics
let b = a;                  // COPIES all 3 elements (arrays of Copy types are Copy)
```

```text
let grid: [[u8; 3]; 2] = [[1, 2, 3], [4, 5, 6]];
memory (row-major, no padding, no pointers):
+---+---+---+---+---+---+
| 1 | 2 | 3 | 4 | 5 | 6 |      size_of = 2 * 3 * 1 = 6 bytes
+---+---+---+---+---+---+
  grid[0]      grid[1]
```

* **Bounds checks:** `a[i]` panics with `index out of bounds: the len is 4 but the index is 10` when `i >= len`. With a constant index the compiler rejects it at compile time (`unconditional_panic` lint). `a.get(i)` returns `Option<&T>` and never panics. The optimizer removes checks it can prove redundant, for example in `for x in a` or `for i in 0..a.len()`.
* **By-value semantics:** passing `[u8; 4096]` to a function copies 4 KiB. Pass `&[u8; N]` or a slice `&[u8]` (module 02) for big arrays.
* **Stack size:** the main thread usually has 8 MiB of stack, and spawned threads get 2 MiB by default. `let big = [0u64; 2_000_000];` (16 MB) will overflow the stack. Use `vec![0u64; 2_000_000]` (heap) for large or runtime-sized buffers.
* **Const generics preview:** `fn sum<const N: usize>(a: [i32; N]) -> i32` works for every array length. The exercises use this. Module 06 explains it properly.
* `for x in arr` iterates **by value** (moving or copying the elements out), and `for x in &arr` iterates by reference. This works in every edition since Rust 1.53; what edition 2021 changed is the *method call* `arr.into_iter()`, which used to resolve to the by-reference slice iterator.

### 3.4 Conversions: `as` vs `From` / `TryFrom`

```rust
let small: u32 = 300;
let wide: u64 = u64::from(small);            // lossless: From exists only where nothing can be lost
let wide2: u64 = small.into();               // same thing, type-directed
let byte = u8::try_from(small);              // Err(TryFromIntError(..)): 300 doesn't fit
let byte_or_max = u8::try_from(small).unwrap_or(u8::MAX);
let truncated = small as u8;                 // 44 — silently keeps the low 8 bits!
```

What `as` does for every numeric pair (memorize this table):

| From → To | Behavior | Example |
|---|---|---|
| int → wider int, same sign | exact | `200u8 as u32 == 200` |
| int → narrower int | **keeps low bits** (truncates) | `300i32 as u8 == 44` |
| signed ↔ unsigned, same width | **reinterprets bits** | `-1i32 as u32 == 4_294_967_295`, `130u8 as i8 == -126` |
| signed → wider unsigned | sign-extends, then reinterprets | `-1i8 as u64 == u64::MAX` |
| float → int | rounds **toward zero**, **saturates**, NaN → 0 | `-7.9 as i32 == -7`, `1e10 as u8 == 255`, `f64::NAN as i32 == 0` |
| int → float | nearest representable (may round) | `16_777_217 as f32 == 16_777_216.0` |
| f64 → f32 | nearest; overflow → ±inf | `1e40 as f32 == inf` |
| `u8` → `char` | exact | `65u8 as char == 'A'` |
| `char` → int | code point, truncated if narrower | `'é' as u8 == 0xE9`, `'🦀' as u8 == 0x80` |
| `bool` → int | 0 or 1 | `true as i32 == 1` |

**Rule of thumb:** `as` never fails, and that is the problem. It turns a bug into a wrong number far from the cause. In new code:

* Widening that can't lose information: **`T::from(x)`** or `x.into()` (clippy `cast_lossless`).
* Narrowing or sign change: **`T::try_from(x)`**, then decide what to do with the error (clippy `cast_possible_truncation`, `cast_sign_loss`, `cast_possible_wrap`, all pedantic).
* `as` is fine when you have **just proven** the value fits. Leave a comment saying why, e.g. `(n % 10) as u8`. It is also fine for float↔int when the saturating semantics are what you want, and for raw pointer casts (module 11).

Why doesn't `From<u64> for usize` exist, even on 64-bit targets? Because `usize` might be 32 bits on another target, and `From` must be lossless everywhere. Use `usize::try_from(x)`.

### 3.5 Expressions vs statements

Rust is an **expression language**. Almost everything produces a value. There are just two kinds of statements:

1. **`let` statements**: `let x = expr;`
2. **Expression statements**: an expression followed by `;`, which **discards its value** and makes the statement have type `()`.

A **block** `{ stmt; stmt; expr }` is an expression. Its value is the final expression (the "tail"), or `()` if there is no tail.

```rust
let y = {
    let a = 3;
    a * 2        // no semicolon: this is the block's value
};               // y == 6

fn area(w: u32, h: u32) -> u32 {
    w * h        // tail expression = return value; `return w * h;` is unidiomatic here
}
```

Add a semicolon to the tail and the block's value becomes `()`. This is real `rustc` output from `broken/b03_trailing_semicolon.rs`:

```text
error[E0308]: mismatched types
 --> broken/b03_trailing_semicolon.rs:5:41
  |
5 | pub fn area(width: u32, height: u32) -> u32 {
  |        ----                             ^^^ expected `u32`, found `()`
  |        |
  |        implicitly returns `()` as its body has no tail or `return` expression
6 |     width * height;
  |                   - help: remove this semicolon to return this value
```

Idiom: use `return` only for **early** exits (guard clauses). Clippy's `needless_return` flags `return x;` as the last statement, and `let_and_return` flags `let r = expr; r`.

### 3.6 `if`, `match`, and loops as expressions

```rust
let parity = if n % 2 == 0 { "even" } else { "odd" };   // both arms: &str
```

Both branches must have the same type (**E0308** "`if` and `else` have incompatible types", in `broken/b02_if_branch_types.rs`). An `if` without `else` has type `()`, so using it as a value is **E0317** "`if` may be missing an `else` clause".

**`match`** compares a value against patterns from top to bottom and must be **exhaustive** (**E0004**). For integers, the compiler checks range coverage:

```rust
fn life_stage(age: u8) -> &'static str {
    match age {
        0..=12 => "child",
        13..=19 => "teen",
        20..=64 => "adult",
        65..=u8::MAX => "senior",   // covers the rest; no `_` needed
    }
}

let fb = match (n % 3, n % 5) {     // match on a tuple
    (0, 0) => "FizzBuzz".to_string(),
    (0, _) => "Fizz".to_string(),
    (_, 0) => "Buzz".to_string(),
    _ => n.to_string(),
};
```

Patterns can be literals, ranges `a..=b`, alternatives `1 | 2`, wildcards `_`, bindings, and tuples. Guards (`x if x > 0`) and the full pattern language are module 03. `matches!(x, pat)` is shorthand for `match x { pat => true, _ => false }`.

**Loops:**

```rust
// `loop`: infinite until `break`. It is the ONLY loop that can produce a value.
let mut k = 0u64;
let first_square_over_50 = loop {
    if k * k > 50 { break k * k; }
    k += 1;
};

// `while`: condition checked before each iteration; its value is always ()
while n > 0 { n /= 10; }

// `for`: iterates over anything IntoIterator — ranges, arrays, collections
for i in 0..5 {}            // 0,1,2,3,4    (half-open Range)
for i in 0..=5 {}           // 0..5 inclusive (RangeInclusive)
for i in (0..5).rev() {}    // 4,3,2,1,0
for i in (0..10).step_by(3) {} // 0,3,6,9
for (i, x) in [10, 20].iter().enumerate() {} // (0, &10), (1, &20)
```

Why can't `while` break with a value? A `while` loop may execute zero times, and then there would be no value. A `loop` can only finish through a `break`, so the compiler knows every exit carries a value. `while ... { break p; }` is **E0571** (`broken/b05_while_break_value.rs`).

**Labeled breaks** exit nested loops without flag variables. **Labeled blocks** (stable since 1.65) turn any block into something you can `break` out of with a value:

```rust
'outer: for r in 0..rows {
    for c in 0..cols {
        if grid[r][c] == target { break 'outer; }
        if grid[r][c] < 0 { continue 'outer; }   // next r
    }
}

let pos: Option<(usize, usize)> = 'search: {
    for r in 0..rows {
        for c in 0..cols {
            if grid[r][c] == target { break 'search Some((r, c)); }
        }
    }
    None
};
```

**What the compiler does with a `for` loop.** It desugars to a `loop` over an iterator (simplified):

```rust
// for x in 0..3 { body(x) }   becomes roughly:
let mut iter = IntoIterator::into_iter(0..3);
loop {
    match iter.next() {
        Some(x) => body(x),
        None => break,
    }
}
```

After inlining, LLVM turns this into the same counted loop you'd write in C. Iterators are covered in depth in module 05; for now, know that `for i in 0..n` costs nothing extra.

### 3.7 Functions, the unit type, and the never type `!`

```rust
fn add(a: i32, b: i32) -> i32 { a + b }      // params MUST be annotated; return type too
fn log(msg: &str) { println!("{msg}"); }     // no `->` means `-> ()`
fn fail(msg: &str) -> ! { panic!("{msg}") }  // never returns
```

Parameter and return types are never inferred. This is a deliberate design choice: signatures are contracts, and type inference stays local to function bodies. Parameters are patterns, so `fn f(mut n: u64)` and `fn g((a, b): (i32, i32))` work.

**`()`** is a real type with exactly one value, also written `()`. It is zero-sized, so it costs nothing at runtime. Functions "without a return value" return `()`.

**`!`** is the **never type**: the type of expressions that never produce a value, such as `panic!()`, `return`, `break`, `continue`, `loop {}` without `break`, and `std::process::exit()`. Because no value of type `!` can exist, `!` **coerces to every type**. That is why this type-checks:

```rust
let n: u32 = match input.parse() {
    Ok(v) => v,           // u32
    Err(_) => return 0,   // type `!`, coerces to u32
};
let base = match c {
    'a'..='z' => b'a',
    'A'..='Z' => b'A',
    _ => return c,         // early exit from the fn inside an expression
};
```

On stable Rust you can write `!` only as a function return type. Using it as a general type (e.g. `let x: !`) is still unstable. Edition 2024 also changed *never-type fallback*: diverging expressions whose type isn't otherwise constrained now fall back to `!` instead of `()`. You will rarely notice this outside `unsafe` code.

---

## 4. Under the hood

### 4.1 Sizes and alignment

**Alignment** is the "address must be a multiple of N" rule. CPUs load a `u64` fastest (and on some architectures only) from 8-byte-aligned addresses. Two invariants hold:

1. `size_of::<T>()` is always a multiple of `align_of::<T>()`. That way an array `[T; N]` is exactly `N * size_of::<T>()` bytes, with every element aligned.
2. A compound type's alignment is the maximum of its fields' alignments.

`size_of`, `align_of` and `size_of_val` are in the prelude since Rust 1.80. Measured on aarch64 and x86_64:

| Type | size | align | Why |
|---|---|---|---|
| `()`, `[u64; 0]` | 0 | 1, 8 | zero-sized types (ZSTs) |
| `bool`, `u8` | 1 | 1 | |
| `char` | 4 | 4 | 21 bits needed, stored as u32 |
| `usize`, `&T` | 8 | 8 | pointer width |
| `u128` | 16 | 16 | matches C `__int128` (x86_64 changed from 8 to 16 in Rust 1.77) |
| `(u8, u32)` | 8 | 4 | 1 + 3 padding + 4 |
| `(u8, u64, u8)` | 16 | 8 | Rust reorders to (u64, u8, u8) = 10, then rounds up to 16 |
| `(u8, u16, u8)` | 4 | 2 | reordered to (u16, u8, u8): zero padding |
| `[u16; 5]` | 10 | 2 | arrays never have inter-element padding |
| `Option<&u64>` | 8 | 8 | **niche**: `None` is stored as the null pointer |
| `Option<u32>` | 8 | 4 | every `u32` bit pattern is valid, so the tag needs room |
| `Option<char>`, `Option<bool>` | 4, 1 | | niches: chars > 0x10FFFF and bools > 1 are invalid patterns |
| `&str` | 16 | 8 | fat pointer: (ptr, len), covered in module 02 |

```text
(u8, u64, u8) — C would lay it out in declaration order:
+----+-------+----------+----+-------+
| u8 | pad 7 |   u64    | u8 | pad 7 |  = 24 bytes
+----+-------+----------+----+-------+

Rust (default repr) reorders:
+----------+----+----+------+
|   u64    | u8 | u8 | pad6 |  = 16 bytes
+----------+----+----+------+
```

The default `repr(Rust)` layout is **unspecified**. The compiler may reorder fields, and it does. `#[repr(C)]` gives C's declaration-order layout for FFI (module 11). Never depend on default field order.

### 4.2 What arithmetic compiles to

* `a + b` on `u32` in debug compiles to `add` plus a branch on the carry/overflow flag that calls a panic routine. In release it's a single `add`. The checks are cheap (a predictable branch) but they inhibit some vectorization, which is why they're off in release by default. You can turn them on for release with `overflow-checks = true` in `[profile.release]` if correctness matters more than the last few percent.
* `checked_add` compiles to `add` plus a flag test, the same instructions as the debug check, but returning `Option` instead of panicking.
* `wrapping_add` compiles to a plain `add`. `saturating_add` becomes `add` plus a conditional select (`csel` on aarch64, `cmov` on x86), and some SIMD units saturate natively.
* `u128::from(a) * u128::from(b)` for two `u64`s becomes a single widening multiply (`mul` + `umulh` on aarch64, `mul` on x86_64). That's how exercise 18 computes `(a*b) % m` without overflow.
* `count_ones`, `leading_zeros`, `trailing_zeros` and `ilog2` compile to single instructions on modern CPUs. `isqrt` (stable since 1.84) is exact, unlike `(n as f64).sqrt() as u64`, which is wrong for large `u64`.
* Integer division is slow (20–40+ cycles for 64-bit). Division by a **constant** is turned into a multiply and shift. `x % 2` on unsigned becomes `x & 1`. Clippy now suggests `x.is_multiple_of(2)` (`manual_is_multiple_of`, unsigned types, stable since 1.87). It compiles to the same code and also handles a zero divisor without panicking.

### 4.3 Where to read the source

* Integer methods: `library/core/src/num/uint_macros.rs` and `int_macros.rs`. Every `checked_*`, `wrapping_*` and friend is defined there once, through macros, for all widths.
* Float methods: `library/core/src/num/f64.rs` (`total_cmp` is a short, clever bit trick that's worth reading).
* `char`: `library/core/src/char/methods.rs`.
* Overflow panics: grep `library/core/src/panicking.rs` for the "attempt to add with overflow" messages.

You can open these with your IDE's "go to definition" on any std method.

---

## 5. Idiomatic Rust

| Don't | Do | Lint |
|---|---|---|
| `let mut r; if c { r = 1 } else { r = 2 }` | `let r = if c { 1 } else { 2 };` | (style; E0381 if you miss a path) |
| `return x;` as the last line | `x` | `clippy::needless_return` |
| `let r = compute(); r` | `compute()` | `clippy::let_and_return` |
| `x >= 2 && x <= 36` | `(2..=36).contains(&x)` | `clippy::manual_range_contains` |
| `n % 2 == 0` (unsigned) | `n.is_multiple_of(2)` | `clippy::manual_is_multiple_of` |
| `small as u64` | `u64::from(small)` | `clippy::cast_lossless` (pedantic) |
| `big as u8` (unchecked) | `u8::try_from(big)?` or a comment proving it fits | `clippy::cast_possible_truncation` (pedantic) |
| `a == b` on computed floats | tolerance compare / `total_cmp` | `clippy::float_cmp` (pedantic) |
| `3.14159` | `std::f64::consts::PI` | `clippy::approx_constant` (deny) |
| `100000000` | `100_000_000` | `clippy::unreadable_literal` (pedantic) |
| `(a + b) / 2` | `a.midpoint(b)` | — |
| `(a - b).abs()` | `a.abs_diff(b)` | — |
| `(n as f64).sqrt() as u64` | `n.isqrt()` | — |
| `while i < arr.len() { arr[i]; i += 1 }` | `for x in arr` / `for x in &arr` | `clippy::needless_range_loop` (for `for i in 0..len`) |
| Flag variables to escape nested loops | labeled `break 'outer` / labeled block | — |
| `static mut` globals | `const`, atomics, `OnceLock`, `Mutex` | `static_mut_refs` (deny in 2024) |

More guidelines:

* **Make wrapping intentional.** If wrap-around is part of the algorithm (hashes), write `wrapping_mul`. Then a reader, and the debug build, can tell intent from accident.
* **Validate at the boundary, compute in the core.** Convert untrusted numbers once with `try_from`/`checked_*`, then do the internal math in types that make overflow impossible (e.g. widen to `u128` for an intermediate).
* **Pick the narrowest honest type.** A port is a `u16`, a byte is a `u8`, and a count of things in memory is a `usize`. Don't use `i64` everywhere "just in case": the types are documentation, and the compiler checks it.
* Run `cargo clippy -- -W clippy::pedantic` occasionally on your exercise solutions to see the cast lints. Don't enable pedantic globally in production without curating it.

---

## 6. Performance notes

* **Scalars, tuples and arrays of Copy types are plain stack values.** No allocation, no indirection, and copying them is a `memcpy` the optimizer often removes entirely. `[T; N]` is the fastest container there is when `N` is small and known.
* **Big arrays are copied on move and when passed by value.** Pass `&[T; N]`/`&[T]` for anything over a few hundred bytes. Huge stack arrays also risk stack overflow (8 MiB main thread, 2 MiB spawned threads by default).
* **Bounds checks** cost a compare and a branch, which is usually negligible. They matter in hot inner loops where they block vectorization. Iterating (`for x in &arr`) or asserting the length once up front (`assert!(n <= a.len())` before a `for i in 0..n` loop) lets LLVM drop them. Don't reach for `get_unchecked` (module 11) until a profiler says so.
* **Debug builds are slow** (often 10–100× slower than release for numeric code). Never benchmark them. `cargo test --release` runs the tests with optimizations, though without overflow checks by default.
* **`checked_*` is nearly free.** The expensive thing is a *wrong answer*.
* **Integer division and `%` are the slowest basic integer ops.** Hoist them out of loops, prefer powers of two (`& (N-1)` for ring buffers), and let the compiler strength-reduce division by constants.
* **`f64` vs `f32`:** the same speed for scalar math on modern CPUs. `f32` halves memory and doubles SIMD width, so it's the faster choice when you have big arrays and the precision is enough.
* **Measure:** `std::time::Instant::now()` / `.elapsed()` in a release build for quick checks, and `std::hint::black_box(x)` to stop the optimizer from deleting the work you're timing. Proper benchmarking and profiling (criterion, samply, flamegraphs) is module 13.

---

## 7. Common compiler errors in this module

All of these are reproduced in `broken/`. Run `rustc --edition 2024 --crate-type lib broken/bNN_*.rs`, fix each file, then compare with `solutions/src/broken_fixed/mod.rs`.

| Code | Message (abridged) | Cause → Fix | File |
|---|---|---|---|
| E0384 | cannot assign twice to immutable variable | mutating a non-`mut` binding → add `mut` (shadowing in a loop body won't work) | b01 |
| E0308 | `if` and `else` have incompatible types | branches yield different types → make them agree | b02 |
| E0308 | expected `u32`, found `()` | trailing `;` on the tail expression → remove it | b03 |
| E0308/E0277 | mismatched types / cannot add `u64` to `u32` | no implicit widening → `u64::from(x)` | b04 |
| E0571 | `break` with value from a `while` loop | only `loop` breaks with a value → use `loop` | b05 |
| E0604 | only `u8` can be cast as `char`, not `u32` | → `char::from_u32(cp)` (returns `Option`) | b06 |
| E0015 | cannot call non-const function in constants | → make it a `const fn` | b07 |
| E0004 | non-exhaustive patterns: `101_u8..=u8::MAX` not covered | → add the missing range | b08 |
| E0381 | used binding is possibly-uninitialized | some path never assigns → bind the value of an `if`/`else` expression | b09 |
| E0277 | the type `[i32]` cannot be indexed by `i64` | indices are `usize` → `usize::try_from`, then `.get()` | b10 |
| E0317 | `if` may be missing an `else` clause | `if` without `else` used as a value → add `else` | — |
| E0277 | the trait bound `f64: Ord` is not satisfied | `.max()`/`.sort()` on floats → `total_cmp` / `f64::max` | — |
| (lint) | this arithmetic operation will overflow | constant overflow detected at compile time → fix the constant or use `wrapping_*` | — |
| (lint) | literal out of range for `u8` | literal too big for its type → bigger type or a correct literal | — |

Here is real output for the most instructive one (b01). Notice that the compiler suggests the fix:

```text
error[E0384]: cannot assign twice to immutable variable `total`
 --> broken/b01_immutable.rs:8:9
  |
6 |     let total = 0;
  |         ----- first assignment to `total`
7 |     for i in 1..=n {
8 |         total += i;
  |         ^^^^^^^^^^ cannot assign twice to immutable variable
  |
help: consider making this binding mutable
  |
6 |     let mut total = 0;
  |         +++
```

Use `rustc --explain E0384` to get the long explanation of any error code offline.

---

## 8. Day-by-day plan (7 days, 1.5–3 h/day)

Each day has four parts: **Read** (30–45 min), **Exercises** (45–60 min), **Drills** (15–30 min, from [`drills.md`](drills.md), timed, from a blank file), and **Project** ([`project.md`](project.md)) when there's time left. "Review" means redoing older drills from memory, the spaced-repetition part.

| Day | Read | Exercises (`cargo test -p m01-exercises exNN`) | Drills | Project / review |
|---|---|---|---|---|
| 1 | §1–3.2 (bindings, scalars, overflow) | ex01, ex02, ex03 | D1, D2 | Review: module 00 drills (new cargo project, test, clippy loop) |
| 2 | §3.2 floats + char, §3.3 | ex04, ex05, ex06; broken b01–b04 | D3, D4; redo D1 | — |
| 3 | §3.4–3.5 (casts, expressions) | ex07, ex08, ex09; broken b05–b07 | D5, D6; redo D2 | Project milestone 1 |
| 4 | §3.6–3.7 (control flow, `!`) | ex10, ex11, ex15 (predict); broken b08–b10 | D7, D8; redo D1, D3 | Project milestone 2 |
| 5 | §4 (under the hood) + §6 | ex12, ex13, ex16 (predict sizes) | D9, D10; redo D4, D5 | Project milestone 3 |
| 6 | §5 (idioms); run clippy pedantic on your solutions | ex14, ex17 | D11, D12; redo D6, D7 | Project milestone 4 |
| 7 | §9 self-check without notes; re-read anything you missed | ex18 (★★★★) | Timed gauntlet: D2, D5, D9, D12 back-to-back | Finish project + one stretch goal |

**After the module:** keep the repetition schedule in `drills.md` (each drill again on day 7, 14 and 30 after you first did it) while you work through module 02. A drill is "owned" when you hit its target time twice in a row with zero compiler errors.

---

## 9. Self-check questions

1. What is the difference between `let x = x + 1;` and `x += 1;`? When can only one of them work?
   <details><summary>Answer</summary>The first is shadowing: it creates a new, possibly differently typed, binding, and needs no <code>mut</code>. The second mutates an existing box and requires <code>let mut x</code>. Only shadowing can change the type (<code>let s = s.len();</code>). Only mutation can carry a value out of a loop iteration, because a shadow created inside a loop body dies at the end of that iteration.</details>

2. `let x: u8 = 255; let y = x + 1;` with `x` from runtime input. What happens in `cargo test`? In `cargo build --release`? Is either one undefined behavior?
   <details><summary>Answer</summary>Debug/test: panic "attempt to add with overflow". Release: wraps to 0 (overflow-checks is off by default). Neither is UB. Rust defines overflow as either a panic or two's-complement wrapping. If the operands are compile-time constants, the code doesn't compile at all (the <code>arithmetic_overflow</code> lint is deny-by-default).</details>

3. Name the four overflow-handling families and give a use case for each.
   <details><summary>Answer</summary><code>wrapping_*</code> for hashes and checksums; <code>checked_*</code> (returns <code>Option</code>) for untrusted sizes; <code>saturating_*</code> for clamped quantities like volume or HP; <code>overflowing_*</code> (returns value + carry bool) for multi-word arithmetic.</details>

4. Why doesn't `vec_of_f64.sort()` compile, and what do you write instead?
   <details><summary>Answer</summary><code>sort</code> requires <code>Ord</code> (a total order). <code>f64</code> is only <code>PartialOrd</code> because NaN is unordered (<code>NaN &lt; x</code>, <code>NaN &gt; x</code> and <code>NaN == x</code> are all false). Use <code>v.sort_by(f64::total_cmp)</code>, the IEEE 754 totalOrder.</details>

5. What are `300i32 as u8`, `-1i32 as u32`, `-7.9f64 as i32`, `f64::NAN as i32`, `1e10 as u8`?
   <details><summary>Answer</summary>44 (low 8 bits), 4294967295 (bit reinterpretation), -7 (truncation toward zero), 0 (NaN maps to 0), 255 (float→int saturates).</details>

6. Why is `u8 as char` allowed but `u32 as char` a compile error?
   <details><summary>Answer</summary>Every <code>u8</code> value (0..=255) is a valid Unicode scalar, so the cast can never produce an invalid <code>char</code>. Many <code>u32</code> values (surrogates 0xD800..=0xDFFF and anything above 0x10FFFF) are not, and an invalid <code>char</code> is UB. Use <code>char::from_u32</code>, which returns <code>Option&lt;char&gt;</code>.</details>

7. What is `size_of::<char>()`? How many bytes does `'é'` occupy inside a `String`?
   <details><summary>Answer</summary>4 bytes as a <code>char</code> (it stores the code point U+00E9). 2 bytes in UTF-8 (<code>C3 A9</code>). <code>'é'.len_utf8() == 2</code>.</details>

8. Why can `loop` break with a value but `while` cannot?
   <details><summary>Answer</summary>A <code>while</code> may run zero times, and then there would be no value to produce, so its type is always <code>()</code>. A <code>loop</code> only exits through <code>break</code> (or by diverging), so every exit path supplies a value of the same type.</details>

9. What is the type of `return 0` inside `match`, and why does `let n: u32 = match r { Ok(v) => v, Err(_) => return 0 };` type-check?
   <details><summary>Answer</summary><code>return</code> has the never type <code>!</code>. Since no value of type <code>!</code> can exist, it coerces to any type, here <code>u32</code>, so both arms agree.</details>

10. `size_of::<(u8, u64, u8)>()` is 16 in Rust but the equivalent C struct is 24. Why? How would you get the C layout?
    <details><summary>Answer</summary>The default Rust layout may reorder fields to (u64, u8, u8) = 10 bytes, rounded up to a multiple of the 8-byte alignment = 16. C must keep declaration order: 1 + 7 padding + 8 + 1 + 7 padding = 24. <code>#[repr(C)]</code> gives the C layout (on a struct; tuples can't take <code>repr</code>).</details>

11. Why does `Option<&u64>` take 8 bytes but `Option<u64>` takes 16?
    <details><summary>Answer</summary>References are never null, so the compiler uses the null bit pattern (a "niche") to represent <code>None</code>. Every bit pattern of a <code>u64</code> is a valid value, so <code>Option&lt;u64&gt;</code> needs a separate tag, and alignment pads that tag to 8 bytes.</details>

12. What's wrong with `let mid = (lo + hi) / 2;` and with `let dist = (a - b).abs();` for `i32`? What do you use instead?
    <details><summary>Answer</summary>Both can overflow intermediates even though the true result fits. Use <code>lo.midpoint(hi)</code> (available on all integer types; signed since 1.87) or <code>lo + (hi - lo) / 2</code> when <code>0 &lt;= lo &lt;= hi</code>, and <code>a.abs_diff(b)</code>, which returns <code>u32</code> and never overflows.</details>

13. When is `as` the right tool?
    <details><summary>Answer</summary>When you have just proven the value fits (and say so in a comment), when you want float→int saturating semantics, for <code>u8</code>↔<code>char</code>/<code>bool</code>→int, and for raw-pointer casts. For lossless integer widening use <code>From</code>; for narrowing use <code>TryFrom</code>.</details>

14. `-7 / 2` and `-7 % 2` in Rust? What gives the "mathematical" answers?
    <details><summary>Answer</summary><code>-3</code> and <code>-1</code> (truncation toward zero; the remainder takes the dividend's sign). <code>div_euclid</code> gives <code>-4</code> and <code>rem_euclid</code> gives <code>1</code>.</details>

---

## 10. Further reading

* *The Rust Programming Language* ("the Book"), chapter 3, "Common Programming Concepts" (variables, data types, functions, control flow): <https://doc.rust-lang.org/book/ch03-00-common-programming-concepts.html>
* *The Rust Reference*: "Expressions", "Statements", "Types" (numeric, textual, never), "Type cast expressions" (the authoritative `as` table), "Type layout": <https://doc.rust-lang.org/reference/>
* std docs for the primitive types: <https://doc.rust-lang.org/std/primitive.u32.html>, <https://doc.rust-lang.org/std/primitive.f64.html> (read `total_cmp`), <https://doc.rust-lang.org/std/primitive.char.html>
* *Rust by Example*: "Primitives", "Types/Casting", "Flow of Control": <https://doc.rust-lang.org/rust-by-example/>
* *The Rustonomicon*, "Data Representation in Rust" (preview for module 11): <https://doc.rust-lang.org/nomicon/data.html>
* Edition guide, Rust 2024 ("Disallow references to static mut", "Never type fallback change"): <https://doc.rust-lang.org/edition-guide/rust-2024/index.html>
* Clippy lint list (search for any lint name above): <https://rust-lang.github.io/rust-clippy/>
* David Goldberg, "What Every Computer Scientist Should Know About Floating-Point Arithmetic" (1991), the classic on IEEE 754.
