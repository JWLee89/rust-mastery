# Module 11 — Unsafe Rust, Memory Layout & Building std Types from Scratch

> Prerequisites: modules 02 (ownership), 07 (lifetimes and variance), 08 (smart pointers and
> interior mutability) and 09 (Send/Sync, atomics). This module opens the hood on all of them.
>
> Crates: `m11-exercises` (your work) and `m11-solutions` (reference). Run
> `cargo test -p m11-exercises ex05` to work on one exercise.

## 1. Why this matters

Everything you've used so far (`Vec`, `String`, `Box`, `Rc`, `Arc`, `Mutex`, `HashMap`,
slice iterators, channels) is a small amount of `unsafe` code wrapped in a safe API. To
"code any system by hand from requirements" you have to be able to write that layer yourself:
a custom allocator for a game engine, a lock-free queue, a zero-copy parser over a network
buffer, an FFI binding to a C library, or a data structure the borrow checker can't express
(intrusive lists, graphs, arenas). Unsafe Rust doesn't mean "Rust without rules". It means
**you** enforce the rules the compiler can't check, and then you package your proof inside a
safe API so nobody else has to. After this module you'll know exactly what those rules are,
what memory really looks like (sizes, alignment, padding, niches), and you'll have built
`Vec`, `Box`, `Rc`, an arena and an `ArrayVec` from raw allocations, tested so that they can
run under Miri.

## 2. Mental model: the compiler's trust boundary

Think of the compiler as a very strict building inspector. In safe Rust it checks every
beam. An `unsafe` block is a section of the building where you say: *"I've done the
structural calculations myself; here they are"* (that's the `// SAFETY:` comment). The
inspector still checks everything else in that section (types, borrows, lifetimes). It just
allows five specific operations it can't verify.

```text
              +--------------------------------------------------+
  callers --> |  safe API  (pub fn push(&mut self, x: T))        |  <- can't cause UB,
              |                                                  |     whatever callers do
              |   +------------------------------------------+   |
              |   | unsafe { ptr.add(len).write(x) }         |   |  <- relies on invariants
              |   +------------------------------------------+   |
              |   invariants: len <= cap, [0, len) initialized,  |  <- upheld by EVERY line
              |   ptr from alloc(Layout::array::<T>(cap))        |     in the module
              +--------------------------------------------------+
```

The key insight is that **unsafety is not local to the `unsafe` block**. In `Vec`, the line
`self.len += 1` is "safe" code, but if you write `self.len += 2` the next `unsafe` read
returns uninitialized memory. The unit of trust is the **module** (privacy boundary): every
function that can touch the invariant-carrying fields is part of the proof. This is why
fields of unsafe-backed types are private, and why std's `Vec::set_len` is an `unsafe fn`.

A second mental shift: **memory is not just bytes**. At the level the optimizer reasons
about, a pointer is *(address, provenance)*, where provenance is "which allocation, and which
permission, this pointer came from". And each byte can be *initialized* or *uninitialized*
(not "some random value": truly no value). Undefined behavior (UB) is anything that violates
the rules of this abstract machine. The optimizer assumes UB never happens, so when it does,
"it worked on my machine" means nothing: the next compiler version may compile it into
something completely different.

## 3. Core concepts

### 3.1 The five superpowers

Inside `unsafe { }` (or the body of an `unsafe fn`, see 3.2) you may:

1. **Dereference a raw pointer** (`*p` where `p: *const T` / `*mut T`).
2. **Call an `unsafe fn`**, including foreign (FFI) functions and intrinsics.
3. **Access or modify a `static mut`**.
4. **Implement an `unsafe trait`** (`unsafe impl Send for X {}`).
5. **Read a field of a `union`**.

Edition 2024 adds two places where you write the keyword because you make an unchecked
promise, although they're not new operations: `unsafe extern "C" { ... }` blocks
(you promise the signatures are right) and **unsafe attributes** like
`#[unsafe(no_mangle)]` / `#[unsafe(export_name = "..")]` / `#[unsafe(link_section = "..")]`
(you promise no symbol clash).

What `unsafe` does **not** do: it doesn't turn off the borrow checker, type checking or
lifetime checking. `let a = &mut x; let b = &mut x; *a += 1;` is still E0499 inside
`unsafe`. You only escape the borrow checker by going through raw pointers, which carry no
lifetime.

Creating a raw pointer is safe; using it isn't:

```rust
let x = 5;
let p: *const i32 = &raw const x; // safe: just an address (the &raw syntax is stable since 1.82)
let q = 0xdead_usize as *const i32; // safe to create, too (but see provenance, 3.6)
// let v = *p;                      // error[E0133]: dereference of raw pointer is unsafe
let v = unsafe { *p };              // OK: p points to a live, aligned, initialized i32
```

### 3.2 Unsafe as a contract

There are two directions of `unsafe`, and keeping them apart is the whole discipline:

| Syntax | Meaning | Who proves it |
|---|---|---|
| `unsafe fn f()` | "calling me has preconditions the compiler can't check" | the **caller** |
| `unsafe { ... }` | "I checked the preconditions of what I do in here" | the **author of the block** |
| `unsafe trait T` | "implementing me has requirements the compiler can't check" | the **implementer** |
| `unsafe impl T for X` | "I checked that X meets the requirements" | the **author of the impl** |

Every `unsafe fn` documents its contract in a `# Safety` section (clippy's
`missing_safety_doc` warns by default for public ones), and every `unsafe` block carries a
`// SAFETY:` comment that discharges it (enforce with the `clippy::undocumented_unsafe_blocks`
restriction lint):

```rust
/// Returns the element at `i` without bounds checking.
///
/// # Safety
/// `i` must be less than `xs.len()`.
pub unsafe fn get_unchecked_i32(xs: &[i32], i: usize) -> i32 {
    // SAFETY: the caller guarantees `i < xs.len()`, so `add(i)` stays in bounds and
    // points at an initialized, aligned i32 borrowed from `xs`.
    unsafe { *xs.as_ptr().add(i) }
}
```

Note the inner `unsafe { }` inside an `unsafe fn`. In edition 2024 the lint
`unsafe_op_in_unsafe_fn` **warns by default**: the body of an `unsafe fn` is no longer an
implicit unsafe block. rustc explains it well:

```text
warning[E0133]: dereference of raw pointer is unsafe and requires unsafe block
note: an unsafe function restricts its caller, but its body is safe by default
  = note: `#[warn(unsafe_op_in_unsafe_fn)]` (part of `#[warn(rust_2024_compatibility)]`) on by default
```

**Soundness** is the property that matters. A safe function is *sound* if no sequence of
safe calls, with any inputs, can cause UB. An API with a safe function that can cause UB is
*unsound*, even if "nobody would call it that way". `fn as_bytes_mut(&mut self) -> &mut [u8]`
on a type that promises valid UTF-8 is unsound; that's why `str::as_bytes_mut` is
`unsafe fn`. Exercise 04 makes you design such a type.

**Validity invariants vs safety invariants.** This distinction (from the Unsafe Code
Guidelines) organizes everything:

- A **validity invariant** must hold *at all times*, for every value of the type, even inside
  unsafe code: a `bool` is 0 or 1, a `char` is a Unicode scalar value, a reference is non-null
  and aligned and points to a valid value, an enum has a valid discriminant, a `!` value never
  exists. Breaking one is **immediate UB**, even if you never "use" the value.
- A **safety invariant** is what safe code is allowed to assume, and unsafe code may break it
  *temporarily*, as long as nobody observes it: a `str` holds UTF-8, a `Vec`'s `len <= cap`,
  a `&mut T` is unique for its whole lifetime. `String::from_utf8_unchecked(vec![0xFF])` is
  not instantly UB, but handing that `String` to safe code is, because safe code will do
  things like `chars()` that rely on the invariant.

```rust
let b: bool = unsafe { std::mem::transmute(2u8) };       // UB right here (validity)
let s = unsafe { String::from_utf8_unchecked(vec![0xFF]) }; // broken safety invariant: a
// time bomb that goes off once safe code relies on UTF-8 (e.g. `s.chars()`)
```

### 3.3 The undefined behavior catalog

The Reference's list ("Behavior considered undefined") is short enough to memorize. In
practice these are the ones you'll actually hit:

| UB | Typical way to cause it | Prevention |
|---|---|---|
| **Dangling access** | use after free; returning a pointer to a local; a `CString` temporary's `as_ptr()` | ownership in types; `dangling_pointers_from_temporaries` lint |
| **Out-of-bounds pointer arithmetic** | `p.add(n)` beyond one-past-the-end of the allocation | bounds assertion before `unsafe` |
| **Misaligned access** | `*(bytes.as_ptr() as *const u32)`; `&packed.field` | `read_unaligned`; E0793 |
| **Reading uninitialized memory** | `MaybeUninit::assume_init` too early; `Vec::set_len` before writing | write first, then claim |
| **Invalid values** | `bool` = 2, `char` = 0xD800, enum with bad discriminant, null `&T`/`Box`, `mem::zeroed::<&T>()` | validate, then convert (`TryFrom`) |
| **Aliasing violations** | two live `&mut` to the same place; writing while a `&T` is live (outside `UnsafeCell`) | derive all pointers from one source; Miri |
| **Data races** | unsynchronized write + access from two threads (`static mut`, a wrong `unsafe impl Sync`) | atomics, locks, correct `Send`/`Sync` |
| **Breaking library contracts** | `Vec::from_raw_parts` with the wrong capacity, `dealloc` with a different `Layout` | read every `# Safety` section |
| **Unwinding out of `extern "C"`** | panic inside a callback called by C | the process aborts since 1.81; use `extern "C-unwind"` if you really need to unwind |

Things that are **not** UB (Rust considers them safe): leaking memory (`mem::forget`,
`Box::leak`, `Rc` cycles), deadlocks, integer overflow (it panics in debug and wraps in
release), panicking, and race conditions that aren't data races (logic bugs with atomics).

rustc catches a few of these statically (`invalid_value` for `mem::zeroed::<&u8>()`,
E0793 for packed references), but most UB is only detected **dynamically**, by Miri.

### 3.4 Raw pointers, `NonNull` and pointer arithmetic

```text
  *const T      may be null, dangling, misaligned; covariant in T; Copy; !Send, !Sync
  *mut T        same, but invariant in T; mutation allowed through it
  NonNull<T>    like *mut T but never null (so Option<NonNull<T>> is pointer-sized)
                and COVARIANT. The building block of Box, Vec, Rc and friends.
```

The essential API (all on `*const T` / `*mut T`; most also exist on `NonNull<T>`):

| Operation | Meaning | Unsafe? |
|---|---|---|
| `p.add(n)` / `p.sub(n)` / `p.offset(isize)` | move by `n` **elements** (`n * size_of::<T>()` bytes) | yes: must stay within the allocation or one past its end |
| `p.wrapping_add(n)` | same, wrapping, no in-bounds requirement | no (but dereferencing out of bounds is still UB) |
| `p.byte_add(n)` | move by bytes, keep type | yes |
| `q.offset_from(p)` | distance in elements (same allocation) | yes |
| `p.read()` / `p.write(v)` | move a `T` out / in **without** dropping the old value | yes |
| `p.read_unaligned()` / `write_unaligned` | same, no alignment requirement | yes |
| `ptr::copy(src, dst, n)` | `memmove` (overlap OK) | yes |
| `ptr::copy_nonoverlapping(src, dst, n)` | `memcpy` (must not overlap) | yes |
| `ptr::drop_in_place(p)` | run `T`'s destructor in place | yes |
| `p.cast::<U>()` | change pointee type, same address | no |
| `p.is_null()`, `p.is_aligned()`, `p.addr()` | inspect | no |

`write` vs assignment is a classic trap. `*p = v` **drops the old value first**, which is UB if
the slot is uninitialized (you'd run a destructor on garbage). `p.write(v)` doesn't drop
anything. Similarly `p.read()` makes a bitwise copy; the value now has two owners unless
you make sure the original slot is treated as moved-out (exercise 07's `swap_by_hand`
shows the double-drop you get otherwise).

**`split_at_mut`, the canonical example.** The borrow checker can't see that two index
ranges are disjoint, so std does it with a raw pointer and an assertion (exercise 03):

```rust
use std::slice;

pub fn my_split_at_mut<T>(s: &mut [T], mid: usize) -> (&mut [T], &mut [T]) {
    let len = s.len();
    assert!(mid <= len); // this check is what makes the function safe
    let p = s.as_mut_ptr();
    // SAFETY: [0, mid) and [mid, len) are in bounds and disjoint; both borrow `s`.
    unsafe { (slice::from_raw_parts_mut(p, mid), slice::from_raw_parts_mut(p.add(mid), len - mid)) }
}
```

Remove the `assert!` and the function becomes unsound: safe code could call it with
`mid = len + 1` and get an out-of-bounds slice.

### 3.5 Aliasing: Stacked Borrows, Tree Borrows and Miri

The type system promises: while a `&mut T` is live, nothing else accesses that memory; while
a `&T` is live, nobody writes to it (unless it's inside an `UnsafeCell`). The optimizer
**exploits** these promises (it marks `&mut` arguments `noalias` in LLVM). Raw pointers
can break them in ways that compile perfectly:

```rust
fn main() {
    let mut x = 0u32;
    let r = &mut x as *mut u32;
    let a = unsafe { &mut *r };
    let b = unsafe { &mut *r }; // creating b invalidates a...
    *a += 1;                    // ...so using a here is UB
    *b += 1;
    println!("{x}");            // prints 2 today. Still UB.
}
```

**Stacked Borrows** (Miri's original model) gives the intuition: each memory location has a
*stack* of permissions ("tags"). Creating a reference from another pushes a new tag on top;
using a tag pops everything above it; using a tag that has already been popped is UB.

```text
  let r = &mut x as *mut u32;   stack: [x-owner, r(raw)]
  let a = &mut *r;              stack: [x-owner, r, a]
  let b = &mut *r;              use of r pops a:  [x-owner, r, b]
  *a += 1;                      a is gone from the stack  ==> UB (Miri reports it)
```

**Tree Borrows** (a newer model, available in Miri with `-Zmiri-tree-borrows`) organizes
the tags as a tree instead of a stack and is more permissive in some patterns that real code
uses, but the rules of thumb are the same for both:

1. **Derive all pointers you'll use from one source**, and don't create a fresh `&`/`&mut`
   to the whole object while those pointers are in use. (In `MyVec`, every element pointer
   comes from `buf.ptr`.)
2. A pointer derived from a `&T` is **read-only**. Writing through `&x as *const T as *mut T`
   is UB (use `&raw mut x` or a pointer from a `&mut`).
3. Don't create references to uninitialized or partially initialized data. Use raw pointers
   (`&raw mut (*p).field`, `MaybeUninit::as_mut_ptr`) until it's fully initialized.

**Miri** is an interpreter for Rust's intermediate representation (MIR) that checks every
operation against the abstract machine. It detects use-after-free, out-of-bounds, uninit
reads, invalid values, alignment errors, aliasing violations, data races, and leaks:

```text
rustup +nightly component add miri
cargo +nightly miri test -p m11-solutions               # run the module's tests under Miri
MIRIFLAGS="-Zmiri-tree-borrows" cargo +nightly miri test -p m11-solutions
```

Miri is ~1000x slower than native and can't call most foreign functions, so FFI tests in this
module are marked `#[cfg_attr(miri, ignore)]` (as are the two tests that leak on purpose).
Miri only finds UB on the paths your tests actually run, so write tests that exercise edge
cases: empty, full, ZSTs, panics in the middle. **Every exercise in this module is written
to be Miri-clean; run it after each one.**

### 3.6 Provenance and the strict provenance APIs

Two pointers with the same address are not necessarily the same pointer. A pointer one past
the end of array `a` may have the same address as the start of array `b`, but it can't be
used to access `b`. That "which allocation can I access" information is **provenance**.
Casting `ptr as usize` and back loses it (whether you get it back is murky), so since Rust
1.84 std has **strict provenance** APIs that keep integers and pointers apart:

| API | What it does |
|---|---|
| `p.addr() -> usize` | the address, with no provenance exposed. Use it for comparisons, alignment checks and hashing. |
| `p.with_addr(a)` / `p.map_addr(f)` | a new pointer with a different address **and `p`'s provenance**. Use it for pointer tagging and alignment rounding. |
| `ptr::without_provenance::<T>(a)` | a pointer that may not be dereferenced (except for zero-sized accesses). Use it for sentinels and dangling-but-aligned ZST pointers. |
| `p.expose_provenance()` / `ptr::with_exposed_provenance(a)` | the explicit escape hatch for code that must round-trip through integers (some FFI, some OS APIs) |

Exercise 02 uses `map_addr` to stash a flag in the low bit of an 8-aligned pointer (pointer
tagging, as used by tagged-pointer crates and some lock-free algorithms), and exercise 13 aligns
arena allocations with `addr()` arithmetic plus `add()` so returned pointers keep the
chunk's provenance. Clippy and Miri (`-Zmiri-strict-provenance`) can flag the old `as usize`
round-trips.

### 3.7 Memory layout: size, alignment, padding, `repr`

Every type has a **size** and an **alignment** (a power of two). A value must live at an
address that is a multiple of its alignment, and **size is always a multiple of alignment**
(so that every element of `[T; N]` is aligned). Primitives are aligned to their size on
64-bit targets (`u8`:1, `u16`:2, `u32`/`f32`/`char`:4, `u64`/`f64`/`usize`/pointers:8,
`u128`: 16 on current x86_64 and aarch64).

**`repr(C)`**: fields in declaration order; insert padding before each field to align it;
pad the end to a multiple of the struct's alignment (the max field alignment). This is the
algorithm `Layout::extend` + `pad_to_align` implements (exercise 08).

```rust
#[repr(C)]
struct SC { a: u8, b: u64, c: u16, d: u8 }   // size 24, align 8
```

```text
  repr(C) SC, 24 bytes:
  offset: 0    1                8                16   18   19              24
          +----+----------------+----------------+----+----+----------------+
          | a  |   pad (7)      |       b        | c  | d  |   pad (5)      |
          +----+----------------+----------------+----+----+----------------+
```

**`repr(Rust)`** (the default) gives **no layout guarantees** except that fields are
non-overlapping and aligned. rustc in practice reorders fields by decreasing alignment to
minimize padding, so the same fields take 16 bytes:

```text
  struct S { a: u8, b: u64, c: u16, d: u8 }   // repr(Rust): size 16 (measured)
  offset: 0                8    10   11   12           16
          +----------------+----+----+----+------------+
          |       b        | c  | a  | d  |  pad (4)   |
          +----------------+----+----+----+------------+
          (offset_of!: b=0, c=8, a=10, d=11)
```

Never rely on this: no casting a `repr(Rust)` struct to bytes, no sharing it with C, no
assuming two "identical" structs have the same layout. When layout matters, write `repr(C)`
(and order fields large to small by hand).

The other representations:

| Attribute | Effect | Use for |
|---|---|---|
| `repr(C)` | C layout, declaration order | FFI, binary formats, `transmute`/cast between types |
| `repr(transparent)` | single non-ZST field; **same layout and ABI** as that field | newtypes you cast (`&[u8]` to `&AsciiStr`, ex04), FFI newtypes |
| `repr(u8)` / `repr(i32)` ... on enums | discriminant has that exact integer type | `as u8` conversions, wire formats (ex05) |
| `repr(C, u8)` on data-carrying enums | defined tagged-union layout | FFI with C tagged unions |
| `repr(packed)` / `packed(N)` | remove padding, alignment drops to 1 (or N) | wire formats; references to fields are errors (E0793) |
| `repr(align(N))` | raise alignment to N | cache-line padding (avoid false sharing), SIMD |

**Enums and niches.** A data-carrying enum is (tag + largest payload), unless the compiler
finds a **niche**: a bit pattern the payload can never have. `&T`, `Box<T>`, `NonNull<T>`,
`fn` pointers and `NonZero*` are never zero; `bool` uses only 0 and 1; `char` stops at
0x10FFFF. `Option` (and any enum with one dataless variant) stores `None` in the niche.
Sizes measured with rustc 1.101 on aarch64:

| Type | Size | Why |
|---|---|---|
| `Option<Box<T>>`, `Option<&T>`, `Option<NonNull<T>>`, `Option<fn()>` | 8 | null is the niche |
| `Option<*const T>` | 16 | raw pointers may be null: no niche, separate tag |
| `Option<u64>` | 16 | every u64 bit pattern is valid |
| `Option<NonZeroU32>` | 4 | zero is the niche |
| `Option<Option<bool>>` | 1 | values 2 and 3 are both niches |
| `Option<char>` | 4 | values above 0x10FFFF |
| `Option<Vec<u8>>`, `Option<String>` | 24 | the buffer pointer is a `NonNull` |
| `Result<Box<u8>, ()>` | 8 | same trick for any two-variant enum |
| `Option<MaybeUninit<bool>>` | 2 | `MaybeUninit` has **no** niche (any bits allowed) |
| `Option<UnsafeCell<bool>>` | 2 | `UnsafeCell` hides its contents' niches |
| `&str`, `&[T]`, `Box<dyn Fn()>`, `Arc<str>` | 16 | fat pointers: (ptr, len) or (ptr, vtable) |
| `Vec<T>`, `String` | 24 | (ptr, cap, len) |
| `Rc<T>` | 8 | one pointer to (strong, weak, value) |
| `RefCell<u32>` | 16 | an `isize` borrow flag + the value |
| `()`, `[T; 0]`, `PhantomData<T>`, unit structs, an uninhabited `enum Never {}` | 0 | zero-sized |

`size_of`, `align_of` and `size_of_val` are in the prelude (since 1.80), and
`std::mem::offset_of!(Type, field)` gives field offsets (stable since 1.77). Exercise 01 is
nineteen layout predictions. Do them on paper first.

### 3.8 `MaybeUninit`, `ManuallyDrop`, `mem::forget`

`MaybeUninit<T>` is a `T`-sized, `T`-aligned box of bytes that **may or may not** hold a
valid `T`. It never drops its contents and has no validity requirement, so it's how you
talk about uninitialized memory without UB.

```rust
use std::mem::MaybeUninit;

let mut slot = MaybeUninit::<String>::uninit();
slot.write(String::from("hi"));            // initialize (doesn't drop old garbage)
let s: String = unsafe { slot.assume_init() }; // claim it: you promise it's initialized
```

Patterns you'll use (exercises 06 and 14):

- `[const { MaybeUninit::uninit() }; N]` builds an array of uninit slots for any `T` (the
  inline `const` block makes the repeat expression legal without `T: Copy`).
- Element-by-element initialization with a **drop guard**: if the user closure panics
  half-way, the guard drops exactly the initialized prefix. (That's how `std::array::from_fn`
  works.)
- `Vec::spare_capacity_mut()` gives `&mut [MaybeUninit<T>]` for the capacity past `len`;
  write into it, then `set_len`.
- `mem::uninitialized()` is deprecated and `mem::zeroed()` is only OK for types where
  all-zero is valid (integers, raw pointers, `Option<&T>`): `invalid_value` warns otherwise.

`ManuallyDrop<T>` is the same size as `T` and simply never runs `T`'s destructor. You choose
if and when it runs: `ManuallyDrop::drop(&mut x)` (unsafe: at most once) or
`ManuallyDrop::take(&mut x)` (unsafe: moves it out, don't use `x` again). `mem::forget(x)`
is a safe shorthand for "never drop this".

**Leaks are safe, and that shapes API design.** In 2015 the "leakpocalypse" (the
`thread::scoped` soundness bug) showed that safe code can always leak (via an `Rc` cycle), so
**no unsafe code may rely on a destructor running for soundness**. The consequence is
*leak amplification*: when in doubt, set lengths to 0 *before* doing something that could
panic, so the worst case is a leak, never a double drop. `Vec::drain` does this, and so do
`MyVec::clear` and `ArrayVec::truncate` in the exercises.

### 3.9 `std::alloc`: `Layout`, `alloc`, `dealloc`, `realloc`

```rust
use std::alloc::{self, Layout};

let layout = Layout::array::<u64>(16).expect("overflow");   // 128 bytes, align 8
let p = unsafe { alloc::alloc(layout) };                     // *mut u8, null on failure
if p.is_null() { alloc::handle_alloc_error(layout) }         // aborts, like std does on OOM
let p2 = unsafe { alloc::realloc(p, layout, 256) };          // old layout + new size
let new_layout = Layout::from_size_align(256, 8).unwrap();
unsafe { alloc::dealloc(p2, new_layout) };                   // the exact layout it has now
```

The rules (from `GlobalAlloc`'s docs):

- **Never allocate size 0.** Zero-size allocation through the global allocator is UB. Use a
  dangling, aligned pointer instead (`NonNull::dangling()`, or
  `ptr::without_provenance_mut(align)` for a runtime alignment).
- **Deallocate with the same layout** you allocated (or last reallocated) with.
- `realloc` takes the **old** layout and the **new size**; on failure (null) the old block
  is still valid and still yours.
- No allocation may exceed `isize::MAX` bytes (pointer offsets are signed).
  `Layout::array` checks this for you.
- The memory is **uninitialized** (`alloc_zeroed` gives zeros).

`Layout` itself is safe to compute: `Layout::new::<T>()`, `Layout::array::<T>(n)`,
`Layout::for_value(&x)`, `Layout::from_size_align(size, align)`, `extend` and
`pad_to_align`. Custom global allocators implement the `unsafe trait GlobalAlloc` and are
installed with `#[global_allocator]`. The newer, per-collection `Allocator` trait is still
unstable.

### 3.10 Zero-sized types

`()`, `PhantomData<T>`, unit structs and `[T; 0]` have size 0. Rust handles them specially,
and so must your unsafe code:

- Every pointer to a ZST that is non-null and aligned is valid for reads and writes, so
  `NonNull::dangling()` is a perfectly good "allocation". Never call the allocator for them.
- `p.add(1) == p` for ZSTs. Pointer-based iterators that stop at `ptr == end` never move;
  std special-cases this, and our iterators (ex11, ex15) count with indices instead.
- A `MyVec<()>` can hold `usize::MAX` elements with no memory at all: `RawVec` reports
  capacity `usize::MAX` for ZSTs so it never "grows" (ex10).
- ZST maps: `HashMap<K, ()>` is how `HashSet<K>` is built, at zero cost per value.

### 3.11 `PhantomData`, variance and drop check

A struct holding only raw pointers looks, to the compiler, like it owns nothing and
borrows nothing. `PhantomData<X>` is a zero-sized field that says "treat me as if I contained
an `X`" for three purposes: **variance**, **auto traits** and **drop check**.

| You write | Acts like | Variance in `T` | Use for |
|---|---|---|---|
| `PhantomData<T>` | owns a `T` | covariant | `Box`, `Vec`, `Rc` (with `NonNull<T>`) |
| `PhantomData<&'a T>` | shared borrow | covariant in `'a` and `T` | slice `Iter<'a, T>` (ex15) |
| `PhantomData<&'a mut T>` | unique borrow | covariant in `'a`, **invariant** in `T` | `IterMut<'a, T>` (ex15) |
| `PhantomData<*const T>` | nothing; makes it `!Send + !Sync` | covariant | opt-out of auto traits |
| `PhantomData<fn(T)>` | consumer of `T` | **contravariant** | rare: callback-ish types |
| `PhantomData<fn() -> T>` | producer of `T`, owns nothing | covariant, and `Send + Sync` regardless of `T` | type-level tags |

The raw pointers themselves: `*const T` and `NonNull<T>` are covariant, `*mut T` is
invariant. Getting this wrong is a real soundness bug: an `IterMut` that is covariant in `T`
would let you write a `&'short str` into a slice of `&'static str` (module 07's variance
section). `broken/b09` shows the opposite problem: a `*mut T` field making an owning pointer
needlessly invariant.

**Drop check.** When a type has a `Drop` impl, the compiler must make sure that the data
it might touch in `drop` is still alive. Rule of thumb: a generic type that implements
`Drop` is assumed to *use* every one of its generic parameters in `drop`. Real rustc error:

```rust,compile_fail
struct Inspector<'a>(&'a u8);
impl Drop for Inspector<'_> { fn drop(&mut self) { println!("{}", self.0); } }
fn main() {
    let (inspector, days);
    days = Box::new(1);
    inspector = Inspector(&days); // error[E0597]: `days` does not live long enough
}   // `days` dropped here while still borrowed ... when `inspector` is dropped and runs the `Drop` code
```

For containers there's a subtlety. `Vec<&'a T>` *can* be dropped after the `'a` data dies,
because `Vec::drop` only drops the elements and never reads through them. std tells the
compiler this with the unstable `unsafe impl<#[may_dangle] T> Drop for Vec<T>`. With
`#[may_dangle]` the compiler stops assuming `drop` uses `T`, and then you need
`PhantomData<T>` to say "but I do *drop* `T`s", so that `T`'s own destructor is still
checked. On stable you can't write `#[may_dangle]`, so your `MyVec` is slightly stricter than
`Vec`. Keep the `PhantomData<T>` anyway: it documents ownership and becomes essential if you
ever add `may_dangle` on nightly.

### 3.12 Implementing `Send` and `Sync` by hand

Recall (module 09): `T: Send` means a `T` may be moved to another thread; `T: Sync` means
`&T` may be shared across threads (equivalently, `&T: Send`). They're **auto traits**:
the compiler implements them structurally from the fields. Raw pointers and `NonNull` are
deliberately `!Send + !Sync`, and `UnsafeCell` is `!Sync`, so any type built on them must
make a conscious decision:

```rust
pub struct MyBox<T> { ptr: std::ptr::NonNull<T>, _owns: std::marker::PhantomData<T> }

// SAFETY: MyBox uniquely owns its T (like Box<T>), so sending it sends a T.
unsafe impl<T: Send> Send for MyBox<T> {}
// SAFETY: &MyBox<T> only gives out &T, so sharing it shares &T.
unsafe impl<T: Sync> Sync for MyBox<T> {}
```

Getting the **bounds** right is the actual work. Patterns you'll meet:

| Type | Correct impls | Why |
|---|---|---|
| unique owner (`Box`, `Vec`, `MyVec`) | `Send if T: Send`, `Sync if T: Sync` | behaves like a `T` |
| shared owner, non-atomic count (`Rc`) | **neither** | two threads bumping a `Cell` = data race |
| shared owner, atomic count (`Arc`) | `Send + Sync if T: Send + Sync` | any clone may drop the `T` on any thread (`Send`); all share `&T` (`Sync`) |
| lock (`Mutex<T>`) | `Send if T: Send`, `Sync if T: Send` | the lock hands out `&mut T` to one thread at a time |
| once-cell (`OnceLock<T>`, ex18) | `Sync if T: Send + Sync` | value made on one thread, read via `&T` on all |
| thread-checked wrapper (`ThreadBound<T>`, ex16) | `Send + Sync` for **all** `T` | access is only possible on the owning thread |

Negative impls (`impl !Send for X`) are unstable; to opt out, add a
`PhantomData<*const ()>` field. An important edition-2021+ gotcha (exercise 16):
**closures capture disjoint fields**, so `move || use(p.0)` where `p: SendPtr<T>` captures
only the `*mut T` field, which is `!Send`. Call a method like `p.get()` instead, so the
closure captures the whole wrapper.

### 3.13 `UnsafeCell`, statics, and life without `static mut`

`UnsafeCell<T>` is the **only** sanctioned way to mutate data behind a shared reference.
Every interior-mutability type (`Cell`, `RefCell`, `Mutex`, atomics, `OnceLock`) has one
inside. Without it, writing through a pointer derived from `&T` is UB, full stop.
`UnsafeCell::get(&self) -> *mut T` gives you a raw pointer; using it soundly is your job.
`Cell<T>` (exercise 18) is sound with almost no code because it is `!Sync` (single thread)
and **never hands out a reference to its contents**, so there's never a `&T` alive to be
invalidated by a write.

`static mut` is the legacy hole. In edition 2024, **taking any reference to a `static mut`
is a deny-by-default error** (`static_mut_refs`). Real output for `NAMES.push(..)` on a
`static mut NAMES: Vec<String>`:

```text
error: creating a mutable reference to mutable static
  = note: mutable references to mutable statics are dangerous; it's undefined behavior if any other
          pointer to the static is used or if any other reference is created for the static while
          the mutable reference lives
  = help: use a type that relies on "interior mutability" instead
  = note: `#[deny(static_mut_refs)]` (part of `#[deny(rust_2024_compatibility)]`) on by default
```

Replacements, in order of preference:

```rust
use std::sync::{Mutex, OnceLock, atomic::{AtomicU64, Ordering}};

static HITS: AtomicU64 = AtomicU64::new(0);                 // counters, flags
static NAMES: Mutex<Vec<String>> = Mutex::new(Vec::new());  // Mutex::new is const
static CONFIG: OnceLock<String> = OnceLock::new();          // init once, read forever

fn hit() -> u64 { HITS.fetch_add(1, Ordering::Relaxed) + 1 }
fn config() -> &'static str { CONFIG.get_or_init(|| "default".to_owned()) }
```

`LazyLock` (stable since 1.80) covers "compute on first use". `thread_local!` covers
per-thread state. If you truly need an unsynchronized global (embedded, single-core), nightly
has `SyncUnsafeCell`; on stable you write the same thing yourself (a `#[repr(transparent)]`
wrapper over `UnsafeCell` with an `unsafe impl Sync`), and every access needs its own
`// SAFETY:` comment. Raw access to a `static mut` through `&raw mut STATIC` is still allowed
(it creates no reference), but it's almost never what you want.

### 3.14 FFI basics

```rust
use std::ffi::{CStr, CString, c_char};

unsafe extern "C" {                          // edition 2024: the block must say `unsafe`
    fn strlen(s: *const c_char) -> usize;    // unsafe to call (needs a valid C string)
    safe fn getpid() -> i32;                 // `safe`: callable without `unsafe` (pid_t is i32
                                             // on Linux and macOS)
}

pub fn c_strlen(s: &CStr) -> usize {         // &CStr guarantees NUL-termination
    // SAFETY: s.as_ptr() is a live, NUL-terminated buffer for the duration of the call.
    unsafe { strlen(s.as_ptr()) }
}

#[unsafe(no_mangle)]                         // edition 2024: an unsafe attribute
pub extern "C" fn m11_add(a: i32, b: i32) -> i32 { a.wrapping_add(b) }
```

The essentials:

- **Types**: use `core::ffi::{c_int, c_char, c_void, ...}` (re-exported in `std::ffi`) and
  `repr(C)` structs. `Option<extern "C" fn(..)>` is a nullable C function pointer (niche!).
  `Option<&T>` is a nullable `const T*`.
- **Strings**: Rust's `&str` isn't NUL-terminated. `CString::new(s)?` allocates a
  NUL-terminated copy (it fails on interior NULs). `CStr` is a borrowed C string;
  `c"literal"` makes a `&'static CStr` (since 1.77). From C: `CStr::from_ptr(p)` (unsafe),
  then `.to_str()` or `.to_string_lossy()`.
- **Dangling temporaries**: `let p = CString::new("x")?.as_ptr();` dangles immediately. rustc
  warns (`dangling_pointers_from_temporaries`): "this creates a dangling pointer because
  temporary `CString` is dropped at end of statement".
- **Ownership across the boundary**: memory goes back to whoever allocated it. A string handed
  to C with `CString::into_raw` must come back through `CString::from_raw` (export a
  `free_string` function). Never let C `free()` Rust memory, and never free C memory with
  Rust (exercise 17).
- **Panics**: unwinding out of an `extern "C"` function aborts the process (since 1.81). Use
  `catch_unwind` at the boundary, or `extern "C-unwind"` if both sides support unwinding.
- **Tools** (prose only; exercises are std-only): `bindgen` (C headers to Rust), `cbindgen`
  (Rust to C headers), `cxx` (safe C++ interop), `libc` (all libc declarations).

### 3.15 Building std types from scratch

The capstone of the module is a series of implementations, each one isolating a few unsafe
invariants:

```text
  ex09 MyBox<T>      NonNull<T> + PhantomData<T>; alloc(Layout::new::<T>()) ; ZST: dangling
  ex10 RawVec<T>     (ptr, cap): growth (4, 8, 16, ...), realloc, dealloc, ZST cap = usize::MAX
       MyVec<T>      (RawVec, len): push/pop/insert/remove, Deref<Target=[T]>, drop elements
  ex11 IntoIter<T>   take RawVec out via ManuallyDrop + ptr::read; drop the unconsumed rest
  ex12 MyRc<T>       RcInner { strong, weak, value: ManuallyDrop<T> }; implicit weak
  ex13 Arena         bump pointer in chunks; alloc(&self) -> &mut T; never drops values
  ex14 ArrayVec<T,N> [MaybeUninit<T>; N] + len; Result<(), T> on overflow
  ex15 Iter/IterMut  NonNull + len + PhantomData<&'a T> / <&'a mut T>
  ex18 MyCell/OnceLock  UnsafeCell + (!Sync | atomics + unsafe impl Sync)
```

The `RawVec`/`MyVec` split (straight from the Rustonomicon) is worth internalizing as a
design technique: **one type per invariant**. `RawVec` knows about memory (pointer,
capacity, layout) and nothing about initialization. `MyVec` knows which slots are
initialized (`len`) and nothing about allocation. Drop order comes out right automatically:
`MyVec::drop` drops the elements, then its `buf` field is dropped, which frees the memory.

```text
  MyVec<String> (24 bytes on the stack)        heap: cap * 24 bytes
  +---------------------+                      +--------+--------+--------+--------+
  | buf.ptr  -------------------------------->  | String | String | uninit | uninit |
  | buf.cap = 4         |                      +--------+--------+--------+--------+
  | len     = 2         |                       \_ [0, len) owned _/\__ spare ____/
  +---------------------+
  push:   if len == cap { grow }  ptr.add(len).write(x);  len += 1
  pop:    len -= 1;  Some(ptr.add(len).read())
  insert: ptr::copy(p.add(i), p.add(i+1), len-i);  p.add(i).write(x);  len += 1
  remove: x = p.add(i).read();  ptr::copy(p.add(i+1), p.add(i), len-i-1);  len -= 1
```

The `MyRc` design has one non-obvious trick. std's `Rc` keeps an **implicit weak
reference** owned collectively by all the strong references. Without it, a value whose
destructor drops the last `Weak` pointing to itself would free the allocation *while
`Rc::drop` is still running*, and then `Rc::drop` would free it again. Exercise 12 has a test
that builds exactly that cycle.

## 4. Under the hood

**std source to read** (open them from your toolchain: `rustc --print sysroot`, then
`lib/rustlib/src/rust/library/` if the `rust-src` component is installed):

- `library/alloc/src/vec/mod.rs` (`Vec`) and the `RawVec` type in `library/alloc/src/raw_vec`.
  Note the growth policy: the first allocation reserves 8 elements if `size_of::<T>() == 1`,
  4 if it's at most 1 KiB, otherwise 1; after that the capacity doubles (or jumps to the
  required size if that's larger).
- `library/alloc/src/vec/into_iter.rs`: the production `IntoIter`, with ZST special cases.
- `library/alloc/src/boxed.rs`: `Box` is a lang item. The compiler knows how to move out of
  `*b` and how to drop it, things no user type can do.
- `library/alloc/src/rc.rs`: `RcInner` (strong, weak, value), `new_cyclic`, `make_mut`.
- `library/core/src/cell.rs`: `UnsafeCell`, `Cell`, `RefCell`. Read `Cell::replace`.
- `library/core/src/mem/maybe_uninit.rs`, `library/core/src/mem/manually_drop.rs`.
- `library/core/src/ptr/mod.rs` and `non_null.rs`: the provenance docs at the top of
  `ptr/mod.rs` are the authoritative explanation.
- `library/core/src/slice/iter.rs`: `Iter`/`IterMut` with `PhantomData<&'a T>`.

**How `unsafe` affects codegen: it doesn't.** `unsafe` is purely a compile-time permission.
An `unsafe { *p }` compiles to the same load as safe code. The performance difference
comes from what you *skip* (a bounds check, zero-initialization, a UTF-8 validation), never from
the keyword itself.

**What `noalias` buys.** Because `&mut T` is unique, LLVM can keep `*x` in a register across
writes to other pointers. This optimization is exactly why aliasing violations are UB and not
just "weird": the compiled code may read a stale register value.

**Inspecting layout and codegen**: `size_of`/`align_of`/`offset_of!` in a test; the nightly
flag `-Zprint-type-sizes` prints every type's layout including padding and niches;
`cargo asm` (cargo-show-asm crate) or Compiler Explorer (godbolt.org) shows the machine code.

## 5. Idiomatic Rust

**Do / don't:**

- **Do** keep `unsafe` blocks as small as possible, one obligation per block, each with a
  `// SAFETY:` comment. **Don't** wrap a whole 40-line function in `unsafe {}`.
- **Do** put the check that justifies the unsafe operation *right before it* (`assert!(mid
  <= len)`), or encode it in a type (`&CStr`, `NonNull`, `NonZeroUsize`).
- **Do** make fields private and make the module the unit of trust. **Don't** expose a safe
  setter that can break an invariant (`set_len` must be `unsafe fn`).
- **Do** prefer a safe std API when it exists: `split_at_mut`, `get_disjoint_mut`,
  `chunks_mut`, `array::from_fn`, `f32::to_bits`, `u32::from_le_bytes`, `slice::align_to`
  (unsafe but checked). Reach for unsafe when measurement says so, or when the abstraction
  can't be expressed otherwise.
- **Do** use `ptr.cast::<U>()` and `ptr::from_ref(&x)` instead of `as` casts between pointer
  types (clippy pedantic: `ptr_as_ptr`, `borrow_as_ptr`, `ptr_cast_constness`).
- **Do** use `&raw const x` / `&raw mut x` to get a raw pointer without creating an
  intermediate reference (important for packed fields and uninitialized memory).
- **Do** run Miri in CI for every crate with `unsafe`. **Do** add `#![forbid(unsafe_code)]`
  to crates that don't need it.
- **Don't** transmute when a safer conversion exists: `transmute::<&T, &U>` should be a
  pointer cast (`clippy::transmute_ptr_to_ptr`); `transmute::<u32, f32>` is `f32::from_bits`.
- **Don't** call `Vec::with_capacity(n)` + `set_len(n)` before writing (`clippy::uninit_vec`
  is deny-by-default).

**Lints to know:**

| Lint | Level | Catches |
|---|---|---|
| `unsafe_op_in_unsafe_fn` (rustc) | warn (2024) | unsafe ops in `unsafe fn` without a block |
| `static_mut_refs` (rustc) | deny (2024) | references to `static mut` |
| `invalid_value` (rustc) | warn | `mem::zeroed`/`uninitialized` for types where that's UB |
| `dangling_pointers_from_temporaries` (rustc) | warn | `CString::new(..).unwrap().as_ptr()` |
| `unsafe_code` (rustc) | allow | use `#![forbid(unsafe_code)]` to ban unsafe in a crate |
| `clippy::missing_safety_doc` | warn | public `unsafe fn` without `# Safety` |
| `clippy::undocumented_unsafe_blocks` | restriction | `unsafe {}` without `// SAFETY:` |
| `clippy::multiple_unsafe_ops_per_block` | restriction | blocks doing several unsafe things |
| `clippy::not_unsafe_ptr_arg_deref` | correctness (deny) | a safe `pub fn` dereferencing a raw-pointer argument |
| `clippy::mut_from_ref` | correctness (deny) | `fn f(&self) -> &mut T` (legit only for arenas, with an `#[allow]` and a reason) |
| `clippy::uninit_vec`, `clippy::uninit_assumed_init` | correctness (deny) | the classic uninit mistakes |
| `clippy::transmute_ptr_to_ref`, `transmute_ptr_to_ptr` | complexity | transmutes that should be casts |
| `clippy::cast_ptr_alignment` | pedantic | casting `*const u8` to `*const u32` (alignment!) |

**Crates that remove unsafe from your code** (recommendations, not used in exercises):
`bytemuck` and `zerocopy` (derive-checked "any bit pattern is valid" casts, the safe
replacement for most `transmute`s), `libc`, `bumpalo`, `arrayvec`/`smallvec`/`heapless`, and
`static_assertions`.

## 6. Performance notes

- **Bounds checks** are usually cheaper than you think (a compare and a predictable branch)
  and often eliminated by LLVM when you iterate, or when you `assert!(i < v.len())` once before
  a loop. Measure (module 13) before writing `get_unchecked`. When it does matter (hot inner
  loops with indexing LLVM can't prove), `get_unchecked` plus a debug assertion is the tool.
- **Skipping initialization**: `MaybeUninit` and `spare_capacity_mut` avoid writing memory
  twice. That matters for big buffers (I/O reads, decoders), not for small structs.
- **Allocation is the big one.** A malloc/free pair costs tens of nanoseconds and has poor
  locality. Arenas (ex13) make allocation a pointer bump and freeing a no-op;
  `ArrayVec`/`SmallVec` (ex14) avoid the heap entirely for small sizes. Both are standard
  tools in compilers, parsers and game engines.
- **Layout is performance.** Smaller types mean more per cache line. Order `repr(C)` fields
  large to small; box rarely used large enum variants (`clippy::large_enum_variant`); prefer
  niche-friendly types (`Option<NonZeroU32>` ids, `Option<Box<T>>`); pad hot atomics to
  separate cache lines with `#[repr(align(64))]` (or 128 on Apple silicon and modern x86
  prefetchers) to avoid false sharing (module 09).
- **Zero-cost abstractions are real here**: `MyVec`'s `Deref<Target = [T]>`, `NonNull`,
  `PhantomData`, `ManuallyDrop` and `repr(transparent)` newtypes all compile to nothing.
- **`ptr::copy` vs a loop**: `ptr::copy`/`copy_nonoverlapping` become `memmove`/`memcpy`,
  which are vectorized. `insert`/`remove` in a `Vec` are O(n) memmoves: fast, but still O(n).
  Use `swap_remove` when order doesn't matter.

## 7. Common compiler errors

| Error | Cause | Fix |
|---|---|---|
| **E0133** "dereference of raw pointer is unsafe and requires unsafe block" (also: call to unsafe function, access to union field, use of mutable static) | a superpower used outside `unsafe` | add the smallest `unsafe {}` + `// SAFETY:` (`broken/b01`, `b11`) |
| **warning E0133** inside an `unsafe fn` | `unsafe_op_in_unsafe_fn` (2024) | inner `unsafe {}` block (`b04`) |
| "extern blocks must be unsafe" | edition 2024 | `unsafe extern "C" { ... }` (`b02`) |
| "unsafe attribute used without unsafe" | `#[no_mangle]` in 2024 | `#[unsafe(no_mangle)]` (`b03`) |
| "creating a shared/mutable reference to mutable static" | `static_mut_refs`, deny in 2024 | atomics / `Mutex` / `OnceLock` (`b05`) |
| **E0793** "reference to field of packed struct is unaligned" | `&packed.field` | copy by value or `read_unaligned` (`b06`) |
| **E0512** "cannot transmute between types of different sizes, or dependently-sized types" | `transmute` with generic sizes | pointer cast + `read` (`b07`) |
| **E0277** "`NonNull<u64>` cannot be sent between threads safely" | raw pointer field | justified `unsafe impl Send` (`b08`) |
| **E0277** "`RefCell<..>` cannot be shared between threads safely" in a `static` | statics must be `Sync` | `Mutex`/atomics/`thread_local!` (`b12`) |
| "lifetime may not live long enough ... `Ptr<T>` is invariant over the parameter `T`" | `*mut T` field | `NonNull<T>` + `PhantomData<T>` (`b09`) |
| **E0509** "cannot move out of type `X`, which implements the `Drop` trait" | destructuring a Drop type | `ManuallyDrop` + `ptr::read` (`b10`) |
| **E0597** "... borrow might be used here, when `x` is dropped and runs the `Drop` code" | drop check | reorder declarations / avoid `Drop` on borrowing types |
| **E0658** "use of unstable library feature" | e.g. `SyncUnsafeCell`, `Allocator`, `may_dangle` | find the stable pattern (3.13) |

Each `broken/*.rs` file reproduces one of these. Compile with
`rustc --edition 2024 --crate-type lib broken/bNN_*.rs`, fix it, and compare with
`solutions/broken_fixed/`.

## 8. Day-by-day plan (9 days, 1.5 to 3 h/day)

Each day: **review drills** first (spaced repetition: drills from earlier modules plus this
module's repeats that are due), then reading, exercises, today's new drills, and project time
if any is left. Run Miri on every exercise you finish
(`cargo +nightly miri test -p m11-exercises exNN`). Drill numbers refer to `drills.md`.
"Repeat" means a drill introduced on an earlier day and due again (day +1, +3, +7).

| Day | Read (30–45 min) | Exercises (45–60 min) | Drills (15–30 min) | Review / project |
|---|---|---|---|---|
| 1 | §1–3.3 (superpowers, contracts, UB catalog) | ex02, ex03; `broken/b01`–`b04` | new: D1, D2 | module 02 and 07 drills (borrowing, variance) |
| 2 | §3.4–3.6 (pointers, aliasing, provenance); install Miri | ex04, ex05; `b06`, `b11` | new: D3; repeat: D1, D2 | Miri on ex02–ex05 |
| 3 | §3.7 (layout); run the size table yourself | ex01 (on paper first!), ex08 | new: D4, D5; repeat: D3 | module 08 drills (Rc, RefCell) |
| 4 | §3.8–3.10 (`MaybeUninit`, `ManuallyDrop`, alloc, ZSTs) | ex06, ex07; `b07`, `b10` | new: D6; repeat: D1, D2, D4 | |
| 5 | §3.15 + Rustonomicon "Implementing Vec" | ex09, ex10 | new: D7; repeat: D3, D6 | project milestone 1 |
| 6 | §3.11 (PhantomData, variance, drop check) | ex11, ex15; `b09` | new: D8; repeat: D5, D7 | module 09 drills (Send/Sync) |
| 7 | §3.12–3.13 (Send/Sync, `UnsafeCell`, statics) | ex12, ex16, ex18; `b05`, `b08`, `b12` | new: D9, D10; repeat: D6 | project milestone 2 |
| 8 | §3.14 (FFI), §4–6 | ex13, ex14, ex17 | new: D11, D13; repeat: D1, D2, D8 | project milestone 3 |
| 9 | §7, self-check (§9) | redo your weakest exercise from a blank file | new: D12; repeat: D3, D9, D10 | project milestones 4–5; everything under Miri with Tree Borrows |

If a day's drills exceed 30 minutes, skip repeats whose target time you've already beaten twice.
After the module, D1–D13 continue on the day 14 / day 30 schedule from `drills.md`, mixed into
the review slots of module 12 and later.

## 9. Self-check questions

1. Name the five superpowers. Does `unsafe` disable the borrow checker?

<details><summary>Answer</summary>

Dereference raw pointers, call unsafe functions (including FFI), access/modify `static mut`,
implement unsafe traits, read union fields. No: borrow checking, type checking and lifetimes
all still apply inside `unsafe`. Only raw pointers escape them, because they carry no lifetime.
</details>

2. What's the difference between `unsafe fn` and an `unsafe {}` block, and why does edition
   2024 warn about unsafe operations directly in an `unsafe fn` body?

<details><summary>Answer</summary>

`unsafe fn` *imposes* a contract on callers; `unsafe {}` *discharges* contracts of the
operations inside. Treating the whole body of an `unsafe fn` as an unsafe block conflated the
two, and hid which operations need justification. `unsafe_op_in_unsafe_fn` (warn by default in
2024) forces each operation into its own block with its own `// SAFETY:` argument.
</details>

3. Give one example each of breaking a validity invariant and breaking a safety invariant.
   Which is immediate UB?

<details><summary>Answer</summary>

Validity: `transmute::<u8, bool>(2)`, a null `&T`, an enum with a bad discriminant. Immediate UB.
Safety: a `String` holding non-UTF-8 bytes, a `Vec` with `len > cap`. It becomes UB when
code that relies on the invariant runs (safe code is allowed to rely on it).
</details>

4. Why is it unsound to provide a safe `fn as_bytes_mut(&mut self) -> &mut [u8]` on an
   `AsciiStr` whose `as_str` uses `from_utf8_unchecked`, even though the method body contains
   no `unsafe`?

<details><summary>Answer</summary>

Safe callers could write `0xFF` through the returned slice, breaking the type's invariant;
then `as_str` would produce an invalid `&str`, which is UB reachable from safe code. Soundness is
a property of the whole module's API, not of individual `unsafe` blocks.
</details>

5. Predict `size_of` for: `struct A { a: u8, b: u32, c: u16 }` (default repr), the same
   with `repr(C)`, `Option<Box<u8>>`, `Option<u64>`, `&[u8]`, `Option<MaybeUninit<bool>>`.

<details><summary>Answer</summary>

8 (reordered to b, c, a + 1 padding), 12 (a, 3 pad, b, c, 2 tail pad), 8 (null niche), 16
(no niche), 16 (ptr + len), 2 (`MaybeUninit` has no niche, so a separate tag byte).
</details>

6. In `MyVec::pop`, why decrement `len` *before* reading the element? In `push`, why
   increment `len` *after* writing?

<details><summary>Answer</summary>

The invariant is "slots `[0, len)` are initialized and owned". After `ptr.add(len).read()`
the slot is moved-out, so it must already be outside `[0, len)`. In `push`, the slot only
becomes initialized after `write`. If anything panicked in between (like growing), `len` must not
claim a slot that holds garbage. Ordering updates so the invariant holds at every
possible panic point is the essence of panic safety.
</details>

7. Why must `RawVec` never call `alloc` for a zero-sized `T`, and what does it do instead?

<details><summary>Answer</summary>

Allocating size 0 through `GlobalAlloc` is UB. For ZSTs any non-null aligned pointer is valid,
so it uses `NonNull::dangling()`, sets capacity to `usize::MAX` so it never grows, and never
deallocates.
</details>

8. What does `PhantomData<T>` in `MyBox<T>` do that `NonNull<T>` alone doesn't? What would
   go wrong if `IterMut<'a, T>` used `PhantomData<&'a T>`?

<details><summary>Answer</summary>

`NonNull<T>` already gives covariance, but says nothing about ownership: `PhantomData<T>` tells
drop check that dropping `MyBox<T>` drops a `T` (relevant with `#[may_dangle]`, and good
documentation regardless). With `PhantomData<&'a T>`, `IterMut` would be covariant in `T`,
letting you turn an `IterMut<&'static str>` into an `IterMut<&'short str>` and write a
short-lived string into a slice that expects `'static` ones: a use-after-free from safe code.
</details>

9. Why is `Rc<T>` `!Send` even when `T: Send`? Why does `Arc<T>: Send` need `T: Sync` as
   well as `T: Send`?

<details><summary>Answer</summary>

Clones of an `Rc` on two threads would update the non-atomic count concurrently: a data race.
`Arc` uses atomics, but sending one `Arc` clone to another thread means both threads hold
`&T` access (needs `T: Sync`), and whichever drops last drops the `T` on its thread (needs
`T: Send`).
</details>

10. What is provenance, and why prefer `p.map_addr(|a| a | 1)` over
    `(p as usize | 1) as *const T`?

<details><summary>Answer</summary>

Provenance is the (invisible) permission a pointer carries: which allocation it may access.
`map_addr` keeps the original pointer's provenance, so the tagged pointer (after untagging) can
still be dereferenced. An integer round-trip loses (or at best "exposes") provenance, which
makes the program's validity depend on murky rules and blocks optimizations and Miri checking.
</details>

11. Why does std's `Rc` keep an "implicit weak" reference owned by the strong references?

<details><summary>Answer</summary>

So the allocation can't be freed while `Rc::drop` is still running. If the value's destructor
drops the last real `Weak` to the same allocation, then with a naive "free when strong == 0
and weak == 0" rule that `Weak::drop` would free the memory, and `Rc::drop` would then touch
or free it again. With the implicit weak, weak stays at least 1 until `Rc::drop` releases it
at the very end.
</details>

12. Two ways to get rid of a `static mut COUNTER: u64` in edition 2024, and why `COUNTER += 1`
    compiles but is still wrong.

<details><summary>Answer</summary>

`static COUNTER: AtomicU64` with `fetch_add`, or `static COUNTER: Mutex<u64>`. `COUNTER += 1`
creates no reference so `static_mut_refs` doesn't fire, but if two threads run it concurrently
it's a data race (UB). It also needs `unsafe` precisely because the compiler can't rule that out.
</details>

13. What happens if a Rust callback passed to C's `qsort` panics?

<details><summary>Answer</summary>

Unwinding can't cross an `extern "C"` boundary, so since Rust 1.81 the process aborts with "panic
in a function that cannot unwind". Catch panics at the boundary (`catch_unwind`) or use
`extern "C-unwind"` when the foreign code supports unwinding.
</details>

14. Your arena's `alloc(&self, v: T) -> &mut T` returns many `&mut` from a shared `&self`.
    Why is that sound, and which clippy lint will complain?

<details><summary>Answer</summary>

Every call returns fresh, disjoint memory, so no two `&mut` alias. They borrow `&self`, so the
arena (and its chunks) outlive them. Chunks are only freed in `Drop` or `reset(&mut self)`, both
of which require that no borrows remain. `clippy::mut_from_ref` flags the signature; an `#[allow]`
with a comment is appropriate here.
</details>

## 10. Further reading

- **The Rustonomicon** (doc.rust-lang.org/nomicon): read "Meet Safe and Unsafe", "Data
  Layout", "Ownership and Lifetimes" (incl. subtyping/variance and drop check, `PhantomData`),
  "Uninitialized Memory", and "Implementing Vec", which exercises 10–11 follow.
- **The Rust Reference**: "Unsafety", "Behavior considered undefined", "Type layout", and
  "External blocks".
- **std docs**: the module-level docs of `std::ptr` (safety, provenance), `std::mem::MaybeUninit`,
  `std::alloc::GlobalAlloc`, `std::cell::UnsafeCell`, `std::marker::PhantomData`.
- **The Edition Guide, Rust 2024**: "unsafe extern blocks", "Unsafe attributes",
  "unsafe_op_in_unsafe_fn warning", "Disallow references to static mut".
- **The Book**, ch. 20.1 "Unsafe Rust" (ch. 19 in older printings).
- **Rust for Rustaceans** (Jon Gjengset): ch. 9 "Unsafe Code" and ch. 11 "Foreign Function
  Interfaces".
- **Learn Rust With Entirely Too Many Linked Lists** (rust-unofficial.github.io/too-many-lists):
  linked lists with raw pointers, run under Miri, with Stacked Borrows explained along the way.
- **Crust of Rust** (Jon Gjengset, YouTube): "Smart Pointers and Interior Mutability"
  (implements `Cell`, `RefCell` and `Rc`) and "Subtyping and Variance".
- **Ralf Jung's blog** (ralfj.de/blog): "Pointers Are Complicated" (parts I–III) on provenance,
  and the Stacked Borrows posts. The Tree Borrows paper (Villani et al., PLDI 2025).
- **Miri** (github.com/rust-lang/miri): README for flags (`-Zmiri-tree-borrows`,
  `-Zmiri-strict-provenance`, `-Zmiri-ignore-leaks`).
- **Unsafe Code Guidelines** (rust-lang.github.io/unsafe-code-guidelines): glossary entries for
  validity/safety invariants, layout of enums and niches.
