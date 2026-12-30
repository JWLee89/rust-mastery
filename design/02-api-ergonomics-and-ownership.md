# 02 — Designing function signatures: ownership, borrowing and who allocates

A Rust signature is a contract about ownership: who holds the data, who may change it, who pays for
allocation. Get it right and callers never think about it; get it wrong and every call site sprouts
`.clone()`, `.to_string()` and `&*`. This document is a catalogue of the choices, with measurements. Read it
after [jsonlite](../projects/03-jsonlite.md) and [mdlite](../projects/08-mdlite.md), and use it as a review
lens on [lexkit](../projects/13-lexkit.md) and [csvstream](../projects/15-csvstream.md).

## The problem

A tiny API, written the way it would be in a garbage-collected language, forces allocations that nobody
asked for. Here is a counting allocator that makes the cost visible (we reuse it below):

```rust
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static A: Counting = Counting;

fn allocs<R>(f: impl FnOnce() -> R) -> (R, usize) {
    let before = ALLOCS.load(Relaxed);
    let r = f();
    (r, ALLOCS.load(Relaxed) - before)
}

fn greet_owned(name: String) -> usize {
    name.len() + 7
}
fn greet_borrowed(name: &str) -> usize {
    name.len() + 7
}

fn main() {
    let literal = "ada";
    let (_, a) = allocs(|| greet_owned(literal.to_string())); // caller must allocate
    let (_, b) = allocs(|| greet_borrowed(literal));
    println!("owned-param allocs={a} borrowed-param allocs={b}");
}
```

This prints `owned-param allocs=1 borrowed-param allocs=0`. The function never needed ownership, yet its
signature demanded it, and the cost landed on every caller (a loop over a million `&str`s would do a
million allocations).

## The tempting-but-wrong version

Habits imported from other languages show up as a handful of signature smells:

```rust
// Java/C++ habit: "pass the container type I happen to hold".
fn count_words(text: &String) -> usize {
    text.split_whitespace().count()
}
fn total(xs: &Vec<i32>) -> i32 {
    xs.iter().sum()
}

// Python habit: return a freshly built list even if the caller only iterates.
fn long_words(text: &str) -> Vec<String> {
    text.split_whitespace().filter(|w| w.len() > 4).map(|w| w.to_string()).collect()
}

// Constructor habit: positional soup with booleans.
struct Opts { width: usize, wrap: bool, color: bool }
impl Opts {
    fn new(width: usize, wrap: bool, color: bool) -> Opts {
        Opts { width, wrap, color }
    }
}

fn main() {
    println!("{}", count_words(&String::from("a b c")));
    println!("{}", total(&vec![1, 2, 3]));
    println!("{:?}", long_words("rust makes ownership explicit").len());
    let o = Opts::new(80, true, false); // which bool is which?
    println!("{} {} {}", o.width, o.wrap, o.color);
}
```

It compiles, so what is wrong?

- **`&String` and `&Vec<T>` are strictly less general than `&str` and `&[T]`.** A `&str` literal, a slice of a
  `String`, an array or a sub-slice cannot be passed. Clippy flags this as `ptr_arg`. The failures are
  `E0308`:

```rust,compile_fail
fn count_words(text: &String) -> usize {
    text.split_whitespace().count()
}

fn main() {
    // error[E0308]: mismatched types: expected `&String`, found `&str`
    println!("{}", count_words("a literal"));
}
```

- **`Vec<String>` return forces an allocation per word** even for callers who only want the first match or a
  count. Return an iterator, or let the caller supply the buffer.
- **Positional booleans** read as `new(80, true, false)` at the call site. A struct with named fields plus
  `Default` fixes this without any builder machinery (see below).
- **Consuming when borrowing suffices** (`fn total(xs: Vec<i32>)`) moves the argument away, so the caller
  needs `.clone()` to keep using it, which is `E0382` (use of moved value) on the next line.

## The idiomatic Rust version

Rules of thumb, then code. **Parameters: take the most general borrowed form that does the job** (`&str`,
`&[T]`, `&Path`); take ownership only if you will store or consume the value; use `impl Into<String>` for
constructors that store, `impl AsRef<Path>` for things you only read. **Returns: give back borrowed or lazy
things when you can, owned things when you must.** `Cow` is the middle path for "usually unchanged".

```rust
use std::borrow::Cow;
use std::path::Path;

// 1. Borrowed, general parameters: accept &String, &str, literals, sub-slices.
pub fn count_words(text: &str) -> usize {
    text.split_whitespace().count()
}
pub fn total(xs: &[i32]) -> i32 {
    xs.iter().sum()
}

// 2. Read-only path: AsRef lets callers pass &str, String, &Path, PathBuf, ...
pub fn extension_of(p: impl AsRef<Path>) -> Option<String> {
    p.as_ref().extension().map(|e| e.to_string_lossy().into_owned())
}

// 3. Storing constructor: Into<String> lets the caller hand over an owned
//    String (moved, no copy) or a &str (one allocation, made here, visibly).
#[derive(Debug, Default, Clone)]
pub struct Greeter {
    name: String,
    pub shout: bool,
    pub width: usize,
}
impl Greeter {
    pub fn new(name: impl Into<String>) -> Self {
        Greeter { name: name.into(), ..Self::default() }
    }
    // &self: read-only view, returns a borrow tied to self.
    pub fn name(&self) -> &str {
        &self.name
    }
    // &mut self: modifies in place; no allocation, returns nothing.
    pub fn rename(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }
    // self: consumes; chaining style without a separate Builder type.
    pub fn shouting(mut self) -> Self {
        self.shout = true;
        self
    }
    // self -> T: conversion that gives the owned String back (into_*).
    pub fn into_name(self) -> String {
        self.name
    }
}

// 4. Lazy return: caller decides whether to collect. The `+ '_` ties the
//    iterator to the borrow of `text`.
pub fn long_words(text: &str) -> impl Iterator<Item = &str> + '_ {
    text.split_whitespace().filter(|w| w.len() > 4)
}

// 5. Cow: allocate only when the input actually needs changing.
pub fn collapse_spaces(s: &str) -> Cow<'_, str> {
    if !s.contains("  ") {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    let mut prev_space = false;
    for c in s.chars() {
        if c == ' ' && prev_space {
            continue;
        }
        prev_space = c == ' ';
        out.push(c);
    }
    Cow::Owned(out)
}

// 6. Caller-supplied buffer: the caller decides about allocation and reuse;
//    a convenience wrapper keeps the easy case easy.
pub fn render_into(g: &Greeter, out: &mut String) {
    use std::fmt::Write;
    let _ = write!(out, "hello, {}", g.name());
    if g.shout {
        out.make_ascii_uppercase();
    }
}
pub fn render(g: &Greeter) -> String {
    let mut s = String::new();
    render_into(g, &mut s);
    s
}

fn main() {
    println!("{} {}", count_words(&String::from("a b c")), total(&[1, 2, 3]));
    println!("{:?} {:?}", extension_of("a/b.txt"), extension_of(std::path::PathBuf::from("x")));

    // Struct-update syntax with Default: named, order-independent, extensible.
    let mut g = Greeter { width: 40, ..Greeter::new("ada") }.shouting();
    println!("{} / {}", render(&g), g.width);
    g.rename(String::from("bob")); // moved in, not copied
    let mut buf = String::new();
    for _ in 0..2 {
        render_into(&g, &mut buf); // buffer reused by the caller
        buf.push('\n');
    }
    print!("{buf}");

    println!("{:?}", long_words("rust makes ownership explicit").collect::<Vec<_>>());
    for s in ["one two", "one  two"] {
        let c = collapse_spaces(s);
        println!("{:?} borrowed={}", c, matches!(c, Cow::Borrowed(_)));
    }
    println!("{}", g.into_name());
}
```

The program prints `3 6`, `Some("txt") None`, `HELLO, ADA / 40`, two lines of `HELLO, BOB` (the `shout`
flag survives the rename), the three words longer than four letters, `borrowed=true` for the clean string,
`borrowed=false` for the one that needed collapsing, and `bob`.

Prove the allocation claim instead of trusting it. Using the counting allocator from the first snippet (repeated so it compiles alone):

```rust
use std::alloc::{GlobalAlloc, Layout, System};
use std::borrow::Cow;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static A: Counting = Counting;

fn collapse(s: &str) -> Cow<'_, str> {
    if s.contains("  ") { Cow::Owned(s.split("  ").collect::<Vec<_>>().join(" ")) } else { Cow::Borrowed(s) }
}
fn always_owned(s: &str) -> String {
    s.to_string()
}

fn main() {
    let clean = "no double spaces here";
    let n0 = ALLOCS.load(Relaxed);
    let a = collapse(clean);
    let n1 = ALLOCS.load(Relaxed);
    let b = always_owned(clean);
    let n2 = ALLOCS.load(Relaxed);
    println!("cow allocs={} owned allocs={} {} {}", n1 - n0, n2 - n1, a.len(), b.len());
}
```

It prints `cow allocs=0 owned allocs=1 21 21`. On input where most lines are already clean, that is
one allocation per line versus almost none.

## Why this works in Rust

- **Deref coercion** turns `&String` into `&str`, `&Vec<T>` into `&[T]` and `&Box<T>` into `&T` at call
  sites, so the borrowed general form accepts everything the specific form did, plus more.
- **Ownership is visible in the signature.** `T` means "I take it", `&T` "I look", `&mut T` "I change it, and
  nobody else may look meanwhile". Callers need `clone` only when the callee truly keeps a value.
- **`impl Trait` in argument position** is generic sugar: `fn f(x: impl AsRef<Path>)` is `fn f<P:
  AsRef<Path>>(x: P)`, monomorphised per caller type, so there is no dynamic dispatch. The cost is code
  size: each distinct `P` gets its own copy. For large bodies, write a thin generic wrapper that converts
  once and calls a non-generic inner function (`File::open` does exactly this).
- **`impl Trait` in return position** hides the concrete iterator type but still compiles to static
  dispatch; the optimiser sees the whole chain. In edition 2024 a returned `impl Trait` captures every
  in-scope lifetime by default, so `+ '_` is documentation here, and `+ use<>` opts out.
- **`Cow`** is an enum of `Borrowed(&B)` and `Owned(B::Owned)`, so the "maybe allocated" decision is a
  branch, not a policy. `into_owned()` pays only when needed.
- **`self` by value** moves the receiver. That makes chaining (`.shouting().into_name()`) allocation-free
  and statically prevents using a half-configured value twice.

## Variants and trade-offs

| Parameter shape | Use when | Catch |
|---|---|---|
| `&str`, `&[T]`, `&Path` | Read only; default choice | Cannot keep the data past the call |
| `impl AsRef<str>` / `AsRef<Path>` | Read only, and callers hold many string-ish types | Generic: one copy per type; `&str` alone is often enough |
| `impl Into<String>` | Constructor/setter that stores | Hides an allocation behind `.into()`; document it |
| `String` / `Vec<T>` | You really consume or keep it | Callers with a borrow must allocate |
| `Cow<'a, str>` | Field or return that is usually borrowed, sometimes owned | Lifetime parameter spreads through the type |
| `&mut String` out-param | Hot loops reusing one buffer | Less pretty than returning a value; provide a wrapper |
| `impl IntoIterator<Item = T>` | Accept any collection | Cannot call `len` or iterate twice without bounds |

| Return shape | Use when | Catch |
|---|---|---|
| `&T` / `&str` borrowed from `self` | Data already lives in `self` | Ties the caller to the borrow |
| `impl Iterator` | Streaming, caller may stop early | Cannot be named in a struct field (use a generic or `Box<dyn Iterator>`) |
| `Vec<T>` / `String` | Caller will own and mutate it | Always allocates |
| `Box<dyn Iterator>` | Several concrete iterators behind one function, or recursion | One allocation plus virtual `next` |

Receiver choice: `&self` for queries; `&mut self` for in-place updates; `self` for conversions (`into_*`),
finishing a chain, or when the value is `Copy`-like and tiny (then `self` on a `Copy` type is free).
Naming convention: `as_*` is a cheap borrowed view, `to_*` is an expensive copy, `into_*` consumes.

**When NOT to use these.** Do not make everything generic. `fn f(s: impl Into<String>)` on a private helper
that is always called with a `String` is noise. Do not return `impl Iterator` from a trait method (stable
Rust does allow `-> impl Trait` in traits, but it makes the trait non-object-safe). Do not use `Cow` in
a hot struct whose data is always owned. And do not add a `Builder` type for what struct-update syntax with
`Default` gives you; reserve builders for construction that must validate or has required fields that
`Default` cannot provide (typestate builders are a later document).

## Seen in the standard library

```rust
use std::borrow::Cow;
use std::fs::File;
use std::path::Path;

fn main() {
    // AsRef<Path> in argument position (File::open, Path::new, fs::read, ...).
    assert!(File::open("/definitely/not/here").is_err());
    let p = Path::new(String::from("a/b").as_str()).join("c");
    assert_eq!(p.to_str(), Some("a/b/c"));

    // Cow return: from_utf8_lossy borrows when the bytes are valid.
    assert!(matches!(String::from_utf8_lossy(b"ok"), Cow::Borrowed(_)));
    assert!(matches!(String::from_utf8_lossy(&[0xff]), Cow::Owned(_)));

    // as_/to_/into_ naming: as_str (borrow), into_bytes (consume).
    let owned = String::from("abc");
    assert_eq!(owned.as_str().to_uppercase(), "ABC");
    assert_eq!(owned.into_bytes(), b"abc");

    println!("all std checks passed");
}
```

## Apply it

1. **jsonlite ([03](../projects/03-jsonlite.md)).** Audit every public function: replace `&String`/`&Vec`
   parameters, make `parse(&str)` the only entry point, and return string values as `Cow<'a, str>` (borrowed
   when the JSON string has no escapes). *Self-check:* what fraction of strings in your benchmark file now
   avoid allocation, and how did you measure it?
2. **mdlite ([08](../projects/08-mdlite.md)).** Add `render_into(&mut String)` next to `render() -> String`,
   and expose block/inline stages as `impl Iterator` rather than `Vec`. *Self-check:* convert a 10 MB
   document with a reused buffer and count allocations with the counting allocator above.
3. **lexkit ([13](../projects/13-lexkit.md)).** Give `Token<'src>` borrowed lexemes and make the lexer an
   `Iterator`. Replace any `Lexer::new(a, b, c)` with named options and `..Default::default()`.
   *Self-check:* does any token type own a `String`, and could it be a `&'src str`?
4. **csvstream ([15](../projects/15-csvstream.md)).** The "lending iterator" problem is a signature problem:
   `Iterator::next` cannot return a borrow of the iterator itself. Offer `read_record(&mut self, out: &mut
   Record) -> io::Result<bool>` and compare with an owned-row iterator. *Self-check:* which signature allows
   zero steady-state allocation, and what does it cost the caller?

## Checklist

- For each parameter: do I store it, consume it, or only look at it? Does the type say so?
- Do any public signatures contain `&String`, `&Vec<T>` or `&Box<T>`?
- Is there an allocation the caller cannot avoid, and is it documented or removable?
- Could a returned `Vec` be an iterator, a slice of `self`, or a caller-supplied buffer?
- Does the receiver (`&self`, `&mut self`, `self`) match what the method does?
- Are there two or more `bool` parameters or more than four positional arguments? Use a struct.
- Are generic parameters (`impl AsRef`, `impl Into`) justified, or is `&str` enough?
- Did I name conversions `as_`, `to_`, `into_` consistently with std?
