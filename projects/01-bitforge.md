# Project 01 — `bitforge`: a bit-twiddling and integer-semantics toolkit

You will build a std-only library crate plus a small CLI that implements, **by hand**, the things you
normally take for granted: popcount, rotate, width-parametric overflow arithmetic (wrapping /
checked / saturating), fixed-width integer formatting (`Display`, `Binary`, `LowerHex`), endianness
conversion over `&[u8]`, and a `BitSet` stored in a `Vec<u64>`. The standard library already has all of
this; the point is that writing the slow, explicit version is how you learn what Rust's integer types
*mean*: what `as` does, what overflow does in debug versus release, and why `u8 + u32` is an error.

**Difficulty:** ★★ (small code, but exact semantics). **Time:** 6-8 hours.
**Prerequisites:** [Module 00](../modules/00-toolchain-and-mental-model/README.md),
[Module 01 — basics](../modules/01-basics/README.md). Module 04 (errors and testing) helps but is not required;
you will meet the minimum you need here.

## What you will learn

| Rust concept | Where it bites in this project | The question you must be able to answer afterward |
|---|---|---|
| Integer types and `as` casts | Widening a `u8` to `u64` is lossless; narrowing, sign changes, and float-to-int silently change the value | For each `as` cast in your code, can you state whether it can change the value, and why that is acceptable there? |
| `From` / `TryFrom` vs `as` | Parsing CLI values into a width-limited `Int` | Why does `u32::from(x_u8)` exist but `u8::from(x_u32)` does not? |
| Overflow behaviour | `255u8 + 1` panics in debug, wraps in release; your own `Mode` makes it explicit | What decides debug-vs-release behaviour, and which std methods opt out of it per call? |
| Shifts and masks | `x << 64` is an overflow, not zero; rotate needs a width-aware mask | What does `1u32 << 32` do in debug, in release, and via `checked_shl`? |
| Two's complement | The same bit pattern is `255` as `u8` and `-1` as `i8` | How do you compute the signed value of an N-bit pattern without `as`? |
| Newtypes and `Copy` | `Int`, `Width`, `Bit` wrap raw integers so they cannot be mixed up | What does a newtype cost at runtime and what does it buy at compile time? |
| Formatting traits | `Binary`, `LowerHex`, `Display` for your own type, honouring `#`, `0`, width | Where do format flags live, and what happens to them when you call `write!` inside an impl? |
| Slices and `&mut [u8]` | Endian conversion reads and writes through borrowed byte slices | Why can you not take two `&mut` to the same buffer, and how does `split_at_mut` fix it safely? |
| Operator traits on references | `&a | &b` for `BitSet` without consuming either side | Why is `impl BitOr for &BitSet` different from `impl BitOr for BitSet`? |

## Ground rules

1. **No `unwrap`, `expect`, indexing that can panic, or `as` that can truncate in library code** (`src/` except `main.rs`
   argument handling and tests). Every fallible step returns `Result`. Every `as` that you keep gets a
   one-line `// as: <why lossless>` comment. Tests may use `unwrap`.
2. **No crates.** `Cargo.toml` has an empty `[dependencies]`.
3. `#![forbid(unsafe_code)]` at the top of `lib.rs`.
4. `cargo clippy --all-targets -- -D warnings` is clean before each milestone is "done".
5. Write the **Think first** answers in `DESIGN.md` before the code of that milestone, even if they are two lines.
6. Develop in **debug** mode, and run the full test suite in `--release` once per milestone as well. Several of your bugs
   will only show in one of them, and that is the lesson.

### Forbidden shortcuts (and why)

| Shortcut | Allowed where | Why it is off-limits elsewhere |
|---|---|---|
| `count_ones`, `leading_zeros`, `trailing_zeros`, `rotate_left`, `reverse_bits`, `swap_bytes` | Tests, as the **oracle** you compare against | The point is to derive them. Std is your referee, not your implementation. |
| `wrapping_*`, `checked_*`, `saturating_*`, `overflowing_*` in `int.rs` | Tests (oracle) | The width-generic version cannot call them anyway: you must express the semantics with masks and range checks. |
| `u64::from_str_radix`, `str::parse::<u64>` in your integer parser | Tests | You must write the digit loop and decide where overflow is detected. |
| `to_be_bytes` / `from_le_bytes` family in `endian.rs` | Tests | You are writing exactly these. |
| `format!("{:b}", n)` inside your `Binary` impl | Never | It hides the flag handling that the lab below teaches. Use `Formatter::pad_integral` and your own digit loop. |
| `u128`/`i128` as a "just make it big enough" fix for 64-bit multiplication | Allowed, but you must prove the bound in `DESIGN.md` | A wider type moves the overflow, it does not remove it. Find where it moves to. |

## Concept labs (do these BEFORE the milestone that needs them)

Type each lab by hand into `/tmp` or a scratch crate. Write the **Predict** answer on paper first.

### Lab 1 — `as` is not a conversion, it is a decision (before M2)

```rust
fn main() {
    let x: i32 = -1;
    println!("{}", x as u8);
    println!("{}", 300i32 as u8);
    println!("{}", -1.5f64 as u8);
    println!("{}", 1e10f64 as i32);
    println!("{:?}", u8::try_from(300i32));
    println!("{}", -128i8 as u8);
    println!("{}", 200u8 as i8);
    println!("{}", 0xFFu8 as i8 as i32);
    println!("{}", 0xFFu8 as u32 as i32);
    println!("{:?}", u8::try_from('é'));
}
```

**Predict:** ten lines. For each, name the rule (truncate, saturate, sign-reinterpret, sign-extend, zero-extend).
**Run it.**
**Explain:** integer-to-integer `as` truncates or reinterprets the bits; float-to-int `as` saturates (and NaN becomes 0);
widening a signed type sign-extends, widening an unsigned type zero-extends. The last line is a trap: `char` to `u8`
succeeds for U+0000..=U+00FF, which is **not** the UTF-8 byte of `é`. Decide which of `as`, `From`, `TryFrom` you want
at each of your future call sites.

### Lab 2 — mixing widths (broken on purpose; before M1)

```rust
fn main() {
    let a: u8 = 1;
    let b: u32 = 2;
    println!("{}", a + b);
}
```

**Predict:** which error codes (there are two) and what each one is complaining about.
**Run it.** It fails with `E0308` (mismatched types) and `E0277` (cannot add `u32` to `u8`).
**Fix it two different ways** and write down which one can lose data: (1) widen the small side with `u32::from(a)`;
(2) narrow the big side with `u8::try_from(b)` and handle the `Err`.
**Explain:** Rust has no implicit numeric conversions, and arithmetic operators are trait impls (`Add<u8> for u8`)
that exist only for matching types (plus reference variants). Which of your two fixes would you choose inside `Int::add`?

### Lab 3 — shifts, overflow, and debug versus release (before M1)

```rust
fn main() {
    let n = std::env::args().count() as u32 + 31; // 32 at runtime, so the compiler cannot const-fold it
    println!("{:?}", 1u32.checked_shl(n));
    println!("{}", 1u32.wrapping_shl(n));
    println!("{:?}", 1u32.overflowing_shl(n));
    println!("{}", 1u32 << n);
}
```

**Predict:** the output of `rustc --edition 2024 lab3.rs` first, then of `rustc --edition 2024 -O lab3.rs`.
**Run it** both ways. Debug: `None`, `1`, `(1, true)`, then a panic `attempt to shift left with overflow`. Release: the last line prints `1`.
**Explain:** the shift amount is a *count*, valid in `0..32` for `u32`. `wrapping_shl` masks the count (`n & 31`), which is
why it returns 1 rather than 0. Plain `<<` panics in debug because overflow checks are on, and masks silently in release.
Add `255u8 + x` with a runtime `x` and watch the same split. Your `Mode` enum exists so that behaviour is a *choice you wrote down*,
not a build-profile accident. Where in `Cargo.toml` could you flip `overflow-checks` for release?

### Lab 4 — format flags live in the `Formatter` (before M3)

```rust
use std::fmt;
struct W(u8);
impl fmt::Binary for W {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Binary::fmt(&self.0, f)
    }
}
fn main() {
    println!("{:#010b}", W(5));
}
```

**Predict:** the output. Then change the body to `write!(f, "{:b}", self.0)` and predict the output of the same `println!` again.
**Run it.** First version: `0b00000101`. Second version: `101` (no prefix, no zero padding).
**Explain:** `#`, `0`, width, precision and fill are fields of `Formatter`. Delegating to `fmt::Binary::fmt(&self.0, f)` passes
the same flags along; `write!` creates a *new* format spec and discards them. In your hand-written `Binary` for `Int`
you cannot delegate (rule above), so look up `Formatter::pad_integral` and `Formatter::alternate` and work out how
`#` and `0` should combine with the width.

### Lab 5 — signed semantics you will need to reproduce (before M2)

```rust
fn main() {
    println!("{} {:?} {} {:?}", 200u8.wrapping_add(100), 200u8.checked_add(100), 200u8.saturating_add(100), 200u8.overflowing_add(100));
    println!("{}", i8::MIN.wrapping_abs());
    println!("{}", i8::MIN.unsigned_abs());
    println!("{}", -7i32 >> 1);
    println!("{}", (-7i32 as u32) >> 1);
    println!("{}", -7 / 2);
    println!("{} {}", -7 % 3, (-7i32).rem_euclid(3));
}
```

**Predict:** all seven lines (the first has four values).
**Run it.** `44 None 255 (44, true)`, `-128`, `128`, `-4`, `2147483644`, `-3`, `-1 2`.
**Explain:** `>>` on a signed type is an *arithmetic* shift (sign bit copied); on unsigned it is logical.
Division truncates toward zero, so `%` takes the sign of the dividend. `i8::MIN` has no positive counterpart, so `abs` is the
classic overflow. Keep these tables next to you: they are your oracle for `Mode::Wrapping`, `Mode::Checked`, `Mode::Saturating`.

## Requirements

Crate layout: `src/lib.rs` (modules below), `src/main.rs` (CLI only; thin), `tests/` (integration), `DESIGN.md`.

**R1 — primitives (`prim.rs`).** All operate on `u64` with an explicit logical `width` in `1..=64`; any bits above `width` in the input are ignored.
- `mask(width) -> u64` (careful with `width == 64`).
- `popcount(x) -> u32` (no `width`: it counts all 64 bits; callers mask first) by the loop of your choice, plus a second implementation using the "clear lowest set bit" identity `x & (x - 1)`; both must agree on all `u16` inputs.
- `leading_zeros(x, width)`, `trailing_zeros(x, width)` (for `x == 0` they return `width`).
- `rotate_left(x, n, width)`, `rotate_right(x, n, width)`; `n` may exceed `width` (reduce it).
- `reverse_bits(x, width)`.
- Invalid `width` (0 or > 64) returns `Err(PrimError::BadWidth(w))`; do not panic.

**R2 — `Int` and overflow modes (`int.rs`).** `Int` stores the *bit pattern* (`u64`), a `Width` (`W8|W16|W32|W64`) and a `Sign` (`Signed|Unsigned`).
- `Int::new(value: i128, width, sign) -> Result<Int, RangeError>` rejects out-of-range values; `Int::value() -> i128` gives the mathematical value.
- `apply(op, a, b, mode)` for `Op::{Add, Sub, Mul}` and `Mode::{Wrapping, Checked, Saturating}`. Widths and signs must match, otherwise `ArithError::Mismatch`.
- `Checked` returns `Err(ArithError::Overflow { op, lhs, rhs })` carrying enough context to print a message.
- Results are bit-for-bit identical to std's `wrapping_*`, `checked_*`, `saturating_*` for `u8, i8, u16, i16, u32, i32, u64, i64` (the tests prove it; exhaustively for 8-bit, sampled for the rest).
- `Int::neg(mode) -> Result<Int, ArithError>`: includes the `MIN` edge case. Define it as `0 - x` in the same width and sign, so `Checked` reports `Overflow { op: Op::Sub, lhs: 0, rhs: x }` (there is no `Op::Neg`). For unsigned `Int`s only `0` negates without overflow; `Wrapping` gives `2^width - x` and `Saturating` gives `0`.
- `Int` must implement `Debug` (derive it or write it by hand), because `ArithError` carries `Int`s and tests use `assert_eq!` on `Result`s.

**R3 — parse and format (`parse.rs`, `fmt.rs`).**
- `parse_int(&str) -> Result<i128, ParseError>` accepts optional `-`, then decimal, `0x`, `0b`, or `0o` digits with `_` separators allowed *between* digits (not leading, trailing, or doubled). Errors carry a byte offset measured from the start of the whole input (including any `-` and prefix): the offset of the first offending character (a bad digit, a leading, doubled or trailing `_`), or, when there are no digits at all, the offset one past the end of what was consumed. So `0x` -> 2, `-` -> 1, `1__0` -> 2 (second `_`), `_1` -> 0, `1_` -> 1, `0b102` -> 4, and the empty string -> 0. A value outside `i128` is a separate overflow error without an offset.
- `Int` implements `Display` (signed or unsigned interpretation), `Binary`, `Octal`, `LowerHex`, `UpperHex`. The radix formats print the **bit pattern of the declared width** (so `-1i8` as `Int` prints `11111111`), honour `#`, `0`, and width exactly as std does for the primitive of the same type, and never print more digits than needed unless padded.
- `Int::grouped_binary(&self) -> String` prints nibble groups separated by `_` (`1101_1110`) at the full declared width (no leading `_`).

**R4 — endianness (`endian.rs`).**
- `swap_bytes_in_place(&mut [u8])`, `read_uint(&[u8], Endian) -> Result<u64, EndianError>` for lengths 1..=8, `write_uint(value, Endian, &mut [u8]) -> Result<(), EndianError>` which errors if the value does not fit the buffer. Both functions return a length error for buffers of length 0 or greater than 8 (so `write_uint(0, _, &mut [0; 9])` is an `Err`, even though 0 would fit). `swap_bytes_in_place` reverses the whole slice and cannot fail.
- Round-trip property tests on a hand-written PRNG (xorshift64*, 6 lines).

**R5 — `BitSet` (`bitset.rs`).** Fixed capacity in bits, stored in `Vec<u64>`.
- `insert`, `remove`, `toggle`, `contains`, `count`, `clear`; out-of-range indices return `Err(BitError::OutOfRange { index, capacity })` (except `contains`, which returns `false`).
- **Invariant:** all storage bits at positions `>= capacity` are always zero (state it in a doc comment; check it in a `debug_assert!` helper called from tests after every operation).
- `iter()` yields set indices in ascending order using the trailing-zeros-and-clear trick (with **your** `prim::trailing_zeros`, not the std method, which the grep forbids), one word at a time, borrowing the set.
- `&a | &b`, `&a & &b`, `&a ^ &b`, `!&a`, and `a.difference(&b)` (also provide named `union`, `intersection`, `symmetric_difference` methods that return `Result`, which the CLI uses); operands must have equal capacity or the method returns an error (the operator forms may panic with a documented message; justify that in `DESIGN.md`. Use an explicit `panic!` with a message, since ground rule 1 and the `grep` in the acceptance criteria forbid `unwrap`/`expect` in `src/`).
- `Display` as `{1, 5, 64}`; `FromIterator<usize>` is a stretch.

**R6 — CLI (`main.rs`).** Exit code 0 on success, 2 on usage error, 1 on arithmetic, parse, or range error. Errors go to stderr as `error: <message>`, results to stdout.
- Subcommands: `show <int> [--width 8|16|32|64]`, `op <int> add|sub|mul <int> [--width N] [--signed] [--mode wrap|sat|check]`, `swap <int> [--width N]`, `set <list> <list> --capacity N --op union|intersect|xor|diff`. The default width is 64; `op` is unsigned unless `--signed`; a missing or unknown `--mode`, `--op`, or width is a usage error (2).
- Operands starting with `-` (such as `-128`) are values, not flags; only `--`-prefixed words are options.
- `show` parses the value as unsigned of the given width, falling back to signed if it only fits that way, then prints both interpretations of the same bit pattern. `bin` uses `grouped_binary`. A value that fits neither is a range error (1).
- `op` prints `[checked]` after a successful `--mode check`. The `(0x..)` part is the bit pattern of the result (so `-1` in 8 bits prints `0xff`). The overflow message names `u`/`i` plus the width and the range of that type.
- `swap` zero-pads the output to `width / 4` hex digits (`swap 0x1 --width 32` prints `0x01000000`).

```text
$ bitforge show 0xDEADBEEF --width 32
dec (unsigned) : 3735928559
dec (signed)   : -559038737
hex            : 0xdeadbeef
bin            : 1101_1110_1010_1101_1011_1110_1110_1111
popcount       : 24
leading zeros  : 0
trailing zeros : 0

$ bitforge op 200 add 100 --width 8 --mode wrap
200 + 100 = 44 (0x2c) [wrapped]
$ bitforge op 200 add 100 --width 8 --mode sat
200 + 100 = 255 (0xff) [saturated]
$ bitforge op 200 add 100 --width 8 --mode check ; echo $?
error: overflow: 200 + 100 does not fit in u8 (0..=255)
1
$ bitforge op -128 sub 1 --width 8 --signed --mode wrap
-128 - 1 = 127 (0x7f) [wrapped]
$ bitforge swap 0x12345678 --width 32
0x78563412
$ bitforge set "1,5,64" "5,9" --capacity 128 --op union
{1, 5, 9, 64}
```

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `prim.rs`: R1 | Exhaustive `u8` and `u16` agreement with std for every function and every width 1..=8; PRNG-sampled for 64 |
| M2 | `Int`, `Width`, `Sign`, `apply`, `Mode` (R2) | Exhaustive 8-bit agreement for all three modes, all ops, signed and unsigned (65 536 pairs each) |
| M3 | `parse_int` + radix formatting (R3) | `format!` of `Int` equals `format!` of the std primitive for the 6 format strings listed under Acceptance criteria over all `i8`/`u8` and sampled `i32`/`u64` |
| M4 | `endian.rs` (R4) | Round trips and oracle agreement; empty and 9-byte slices give `Err`, not panics |
| M5 | `BitSet` (R5) | Invariant checker passes after a 10 000-step random operation sequence compared against a `HashSet<usize>` model |
| M6 | CLI + `DESIGN.md` reflection (R6) | The example session above reproduces byte for byte (use `assert_cmd`-free tests that call a `run(args) -> (i32, String, String)` function) |

**Think first / Checkpoint, per milestone.**

- **M1.** *Think first:* what is `mask(64)` and why does the obvious `(1 << width) - 1` fail there? Which operations in R1 need `width` at all, and which do not?
  *Checkpoint:* what does `rotate_left(x, 70, 8)` mean, and how did you reduce `n`?
- **M2.** *Think first:* what is the type of `Int`'s internal storage and why is it *not* an enum of `u8|i8|u16|...`? What is the largest intermediate value of a `W64` multiplication, and what type holds it? Who is allowed to construct an `Int` with garbage high bits?
  *Checkpoint:* explain wrapping, checked, and saturating for `i8::MIN - 1` without running code.
- **M3.** *Think first:* where do format flags live, and which of `Formatter`'s methods will you need for `#`, `0`, and width? What are the error cases in `parse_int` and which carry offsets?
  *Checkpoint:* why must `Binary` for a negative `Int` print the pattern, not `-1`?
- **M4.** *Think first:* what is the signature that makes a wrong-sized buffer unrepresentable, and what do you give up by using `&[u8]` instead (`&[u8; 4]`)?
  *Checkpoint:* which of `swap_bytes_in_place`'s two natural implementations needs `split_at_mut` (or `swap`), and why does the borrow checker insist?
- **M5.** *Think first:* what is the invariant on high bits, which operation (`!`) threatens it, and what is the type of the iterator state?
  *Checkpoint:* why does `BitSet::iter` need a lifetime and what would break if it held a `Vec<u64>` clone instead?
- **M6.** *Think first:* which functions are pure and which touch stdio? What exit code does each error variant map to?
  *Checkpoint:* where did `?` convert one error type into another in `main`, and which `From` impl made that legal?

## Implementation guidance

### Suggested layout (signatures only)

```rust
// src/prim.rs
pub fn mask(width: u32) -> Result<u64, PrimError>;
pub fn popcount(x: u64) -> u32;
pub fn leading_zeros(x: u64, width: u32) -> Result<u32, PrimError>;
pub fn rotate_left(x: u64, n: u32, width: u32) -> Result<u64, PrimError>;

// src/int.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Width { W8, W16, W32, W64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Sign { Unsigned, Signed }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Mode { Wrapping, Checked, Saturating }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Op { Add, Sub, Mul }
#[derive(Clone, Copy, PartialEq, Eq)] pub struct Int { bits: u64, width: Width, sign: Sign }
impl Int {
    pub fn new(value: i128, width: Width, sign: Sign) -> Result<Int, RangeError>;
    pub fn value(self) -> i128;
    pub fn bits(self) -> u64;
}
pub fn apply(op: Op, a: Int, b: Int, mode: Mode) -> Result<Int, ArithError>;

// src/endian.rs
pub enum Endian { Little, Big }
pub fn read_uint(buf: &[u8], endian: Endian) -> Result<u64, EndianError>;
pub fn write_uint(value: u64, endian: Endian, out: &mut [u8]) -> Result<(), EndianError>;

// src/bitset.rs
pub struct BitSet { words: Vec<u64>, capacity: usize }
pub struct Iter<'a> { /* borrowed words + cursor */ }
impl Iterator for Iter<'_> { type Item = usize; /* ... */ }
impl BitOr<&BitSet> for &BitSet { type Output = BitSet; /* ... */ }
```

### Design decisions you must make and justify in DESIGN.md

1. **Store bits or value?** Storing the value as `i128` makes `Display` trivial and `Binary` awkward; storing the pattern as `u64` makes `Binary` trivial and `Display` need sign interpretation. Which operations happen most? What invariant (high bits zero) must every constructor preserve, and how do you make that invariant impossible to violate from outside the module?
2. **Width in the type or in the value?** `Int<const W: u32>` is out of scope (that is Module 06), but think about which mistakes a runtime `Width` allows that a type-level one would not. What does `ArithError::Mismatch` represent?
3. **Wide arithmetic or bit tricks for overflow detection?** Computing in `i128` and range-checking is simple; sign-bit tricks (`((a ^ r) & (b ^ r)) >> (w-1)`) avoid a wide type. Pick one, prove its correctness bound for each width, and note where it stops being enough.
4. **`&[u8]` or `&[u8; N]` for endian functions?** Trade-off: arrays prove the length at compile time, slices are what files and sockets give you. Which one lets you delete an error variant?
5. **Operator impls on `BitSet` vs on `&BitSet`.** Which version forces the caller to give up ownership? Which one allocates? What did you choose for mismatched capacities and why is panicking in an operator defensible (or not)?

### Compiler errors you WILL hit

| Error | Why the compiler is right | Shape of the fix |
|---|---|---|
| `E0308` mismatched types (plus `E0277` cannot add `u8` to `u64`), on `a + b` with different widths | Arithmetic operators are per-type trait impls; no implicit widening exists. (Shifts are the exception: `u64 << u32` compiles, because `Shl` is implemented for every integer right-hand type.) | Choose `u64::from` (lossless) or `try_from` (fallible) at one boundary, and keep the rest of the function in one type |
| `E0369` no implementation for `Int & Int` (older compilers: binary operation `&` cannot be applied to type `Int`) | A newtype inherits *nothing* from its field | Implement the operator trait, or expose a method; decide which reads better |
| `E0277` `Int` doesn't implement `std::fmt::Display` | `{}` requires the trait; there is no default | Implement it; check whether you also want `Debug` derived |
| `E0599` no method named `count_ones` found for struct `Int` | Methods of the field are not methods of the wrapper | You are not allowed to call it in lib code anyway; in tests call it on the primitive |
| `E0384` cannot assign twice to immutable variable | Bindings are immutable by default | Make it `let mut` only where the loop truly mutates it |
| `E0596` cannot borrow `*buf` as mutable, as it is behind a `&` reference | `&[u8]` is read-only | Change the parameter to `&mut [u8]` and the call site to `&mut buf` |
| `E0499` two `&mut` borrows of the same slice in a swap | `buf[i]` and `buf[j]` each borrow all of `buf` mutably for the statement if you try `std::mem::swap(&mut buf[i], &mut buf[j])` | Use `slice::swap`, or `split_at_mut` and swap across the halves |
| `E0716` / `E0515` returning a reference into a local `String` in the formatter helpers | The local dies at function end | Return the owned `String`, or write into a caller-provided `&mut impl fmt::Write` |

Also expect two things the compiler will **not** catch: a `1u64 << 64` that only panics at runtime, and an `i128` product that overflows for `u64::MAX * u64::MAX` (a panic in debug, wrong answer in release). Your exhaustive and sampled tests are the safety net.

<details><summary>Hint 1: M1 rotate (nudge)</summary>

Rotating left by `n` within `width` bits keeps the bits that fall off the top and brings them in at the bottom. Draw 8 boxes, rotate by 3 on paper, and write which source index lands in which destination index. Then ask: which two shifts and one mask produce that picture? What happens when `n` is 0 (is one of your shifts now by `width`)?
</details>

<details><summary>Hint 2: M2 overflow detection (concept pointer)</summary>

Wrapping is "keep the low `width` bits", which is a mask. Checked is "is the exact mathematical result inside `[min, max]` for this width and sign?". Saturating is "clamp to `[min, max]`". All three share one subroutine: the exact result. Write `range(width, sign) -> (i128, i128)` first and everything else becomes short. Then ask what the exact result of `u64::MAX * u64::MAX` is (about 3.4e38) and whether your wide type can hold it (`i128::MAX` is about 1.7e38; what about `u128`, and what do you do about signs then?); if not, choose how to detect that case *before* multiplying (for example by comparing against `max / b`).
</details>

<details><summary>Hint 3: M3 `Binary` for a type with flags (concept pointer)</summary>

Collect digits into a small stack buffer or a `String` (most significant first), then hand them to `f.pad_integral(is_nonnegative, prefix, digits)`. Read its documentation to find out who writes the `0b` prefix, who handles `0` padding, and what `is_nonnegative` should be for a radix format of a negative number (hint: for these formats the pattern is printed, so what sign is there to show?).
</details>

<details><summary>Hint 4: M5 iterator state (shape of solution)</summary>

State: `words: &'a [u64]`, `index: usize` of the next word to load, `current: u64` (remaining set bits of the word being drained). `next` loops: if `current != 0`, take its trailing zero count, clear that bit from `current`, return `index_of_word * 64 + that`. Else load the next word or return `None`. Note that `current` is a *copy* of a word: you never mutate the set while iterating, which is exactly what the borrow guarantees.
</details>

## Acceptance criteria

- `cargo test` and `cargo test --release` both pass; `cargo clippy --all-targets -- -D warnings` is clean; `cargo fmt --check` is clean.
- Tests that must exist: exhaustive 8-bit oracle tests (all ops x all modes x signed/unsigned); `mask(64)`; rotate by 0, by `width`, and by `width + 1`; `i8::MIN` negation in all three modes; `u64::MAX * u64::MAX` in all three modes; `parse_int` rejecting `0x`, `1__0`, `_1`, `1_`, `-`, and `0b102` with the right offsets; formatting equality with std for `{:b} {:#b} {:08b} {:#010b} {:x} {:#X}`; endian round trip for lengths 1..=8; `BitSet` model test against `HashSet<usize>`; `BitSet` `!` keeps the high-bit invariant when capacity is 70.
- No `unwrap`/`expect`/`as` without comment in `src/` (grep for them in CI-style script `scripts/check.sh`).
- `grep -rnE "\.(count_ones|leading_zeros|trailing_zeros|rotate_left|rotate_right|reverse_bits|swap_bytes)\(|from_str_radix|(to|from)_(be|le|ne)_bytes|\.(wrapping|checked|saturating|overflowing)_" src/` finds nothing outside doc comments. (The pattern targets *method calls*: your own `prim::rotate_left` function is of course allowed to exist.)
- Release-build test run of the `Mode::Checked` cases still reports overflow (proves you do not rely on `overflow-checks`).
- `DESIGN.md` contains answers to every Think-first and the Reflection below.

## Reflection (write in DESIGN.md)

1. `x as u8` and `u8::try_from(x)` differ on `300i32`. Give three places in this project where you chose one over the other and defend each in a sentence.
2. Why does Rust make `255u8 + 1` panic in debug builds rather than wrap, given that wrapping is what the hardware does? What would you lose if the default were wrapping, and what would you lose if it were always-checked in release?
3. In Lab 4, what exactly is lost when `write!(f, "{:b}", self.0)` replaces delegation? Where is that state stored, and why is a `&mut Formatter` the right type to pass around?
4. What would break if you changed `Int`'s field from `bits: u64` to `value: i128`? Name two operations that become easier and two that become harder, and one invariant you would no longer need.
5. `impl BitOr for &BitSet` versus `impl BitOr for BitSet`: which one lets `let c = &a | &b; use(&a)` compile, and what does the other one's signature say about ownership?
6. Why can `swap_bytes_in_place` not be written as `std::mem::swap(&mut buf[i], &mut buf[j])`, and what two safe APIs fix it? What does the one with `split_at_mut` prove to the compiler?
7. How would you do this project in C (or your first language), and which of the bugs you hit (`1 << 64`, `INT_MIN` negation, signed shift, implicit widening) would have been silent or undefined there? What does Rust do for each instead?

## Stretch goals

1. **SWAR popcount** (parallel bit counting with masks `0x5555...`, `0x3333...`, `0x0f0f...` and a multiply): benchmark against your loop and against `count_ones` with `std::hint::black_box` and `Instant`. Concept: what the optimizer already does for you (preview of [Module 13](../modules/13-performance-engineering/README.md)).
2. **`Int<const W: u32>`**: replace the runtime `Width` with a const generic and see which of your error variants disappear. Concept: moving checks from runtime to compile time (preview of [Module 06](../modules/06-traits-generics/README.md)).
3. **Auto-growing `BitSet`** with `Extend<usize>` and `FromIterator<usize>`; implement `IntoIterator for &BitSet`. Concept: the three `IntoIterator` impls and why they exist.
4. **Run-length-encoded `BitSet`** behind the same trait, compare memory for sparse sets. Concept: choosing a representation by invariant (preview of Module 06 traits).
5. **Property tests without crates**: write a tiny shrinking harness (halve the failing input). Concept: closures as test generators (Module 05).
6. **Unsafe detour**: write `read_uint` via `ptr::read_unaligned` behind `unsafe`, justify every line with a `SAFETY:` comment, and run it under Miri. Concept: what the safe version already guaranteed (preview of [Module 11](../modules/11-unsafe-and-internals/README.md)).

## Further reading

- The Rust Book: ch. 3.2 "Data Types" (integer overflow section), ch. 5 (structs, newtype), ch. 9 (error handling), ch. 11 (testing).
- The Rust Reference: "Type cast expressions" (numeric cast semantics) and "Operator expressions" (overflow).
- std docs: `core::fmt` (module docs on formatting parameters), `Formatter::pad_integral`, `u32::checked_shl`, `slice::split_at_mut`, `std::ops::BitOr`.
- Rust by Example: "Casting", "Literals and operators".
