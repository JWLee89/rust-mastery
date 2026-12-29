# Module 07 — Lifetimes Deep Dive & Winning Against the Borrow Checker

> Prerequisites: Module 02 (ownership, borrowing, slices), Module 05 (iterators, closures),
> Module 06 (traits, generics, `dyn`). This module turns "the borrow checker is fighting me" into
> "I know exactly which constraint I asked for, and which of ten standard moves fixes it".
>
> **Files:** `exercises/` (15 graded exercises: `cargo test -p m07-exercises ex04`), `broken/`
> (17 "make it compile" files: `rustc --edition 2024 --crate-type lib broken/b09_nll_problem_case_3.rs`,
> with fixed and explained versions in `solutions/broken_fixed/`), [drills.md](drills.md),
> [project.md](project.md).

## 1. Why this matters

Every non-trivial system you will write by hand (a parser, a tokenizer, an in-memory database
index, a cache, a graph, an HTTP router) wants to hand out *views* into data it does not copy.
Lifetimes are how Rust lets you do that with zero runtime cost and zero dangling pointers. Engineers
who never really learn them fall back on `.clone()`, `String` everywhere, and `Rc<RefCell<_>>`
soup. The result is slower, more complicated, and still painful to change. Engineers who do learn
them write zero-copy parsers in an afternoon and can read a borrow-checker error and say "ah,
problem case #3, use the entry API" in five seconds. The goal of this module is to get you there:
a precise mental model, the full rule set (elision, `'static`, bounds, variance, HRTB, capture
rules), and a playbook for turning red squiggles into a better design.

## 2. Mental model: lifetimes are regions and constraints, not object lifespans

The most damaging misconception is "a lifetime is how long a value lives". It is not. A value
lives from its creation until it is dropped or moved, and that is called its *scope*. A
**lifetime** (properly a *region*) is a **set of points in the program during which a borrow must
remain valid**. The compiler collects constraints ("this reference is used here, so its region
must include this point"; "this reference flows into that one, so region A must outlive region
B") and then checks that no borrow's region extends past a point where the borrowed value is moved,
mutated (for shared borrows), or dropped.

An analogy: a borrow is a **library loan slip**. The book (the value) has its own life on the
shelf. The slip says "valid until at least X". Writing `'a` does not make the book last longer.
It only names the slip's validity so that two slips can be related ("the slip you get back from
`longest` is valid only while *both* slips you handed in are").

```text
fn main() {
    let a = String::from("long string");     // a's scope starts ─────────────┐
    let r;                                    //                               │
    {                                         //                               │
        let b = String::from("xyz");          // b's scope starts ──┐          │
        r = longest(&a, &b);                  // loan of a ...  'r  │          │
        println!("{r}");                      // last use of r ─┘   │          │
    }                                         // b dropped ─────────┘          │
}                                             // a dropped ────────────────────┘

The region 'r is just the lines from the call to the last use of r.
It fits inside both scopes, so this compiles. Move the println! below the
inner block and 'r would have to extend past "b dropped": E0597.
```

Three consequences of the "regions" view:

1. **Lifetimes are erased before code generation.** They exist only in the type checker and the
   borrow checker. `&'a str` and `&'static str` have the same machine representation (a 16-byte
   pointer and length), and no lifetime ever costs a single instruction.
2. **Since NLL (non-lexical lifetimes, 2018), regions end at the last use**, not at the closing
   brace. That is why `let r = &x; println!("{r}"); x += 1;` compiles.
3. **Annotations are constraints, not commands.** `fn f<'a>(x: &'a str) -> &'a str` says "the
   output is valid for no longer than the input". It never *extends* anything. You cannot fix
   "returns a reference to a local" (E0515) with annotations, because no region can outlive the
   function's own stack frame.

## 3. Core concepts

### 3.1 Annotations relate inputs to outputs

```rust
fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if b.len() > a.len() { b } else { a }
}
```

Read it as: "for some region `'a` that the *caller* picks, given two strings borrowed for at least
`'a`, I return a string borrowed for `'a`". At each call site the compiler chooses `'a` as large
as needed for the result's uses, and then requires both arguments to be valid for that long. In
effect, `'a` becomes the **intersection** of the two borrows.

Why does the compiler need this at all? It checks each function **in isolation**, using only
signatures. At a call site it never looks at `longest`'s body. The signature is the contract that
lets callers be checked independently (and lets the author change the body without breaking them).
This is the same reason trait bounds exist (Module 06).

Precision matters. Tie the output only to what it really borrows from:

```rust
// Over-constrained: callers must keep `b` alive while using the result.
fn pick_first_bad<'a>(a: &'a str, _b: &'a str) -> &'a str { a }
// Precise: `_b` gets its own anonymous lifetime.
fn pick_first<'a>(a: &'a str, _b: &str) -> &'a str { a }
```

If you get the link wrong, the body fails to compile ("lifetime may not live long enough", or
E0621 "explicit lifetime required in the type of `y`"). See `broken/b04_wrong_link.rs`.

### 3.2 The three elision rules, precisely

Most signatures carry no annotations because of **lifetime elision**, a purely syntactic
shorthand defined in the Rust Reference. For `fn` items, `impl` method signatures and `fn` pointer
types:

1. **Each elided lifetime in the inputs becomes its own fresh lifetime parameter.**
   `fn f(x: &str, y: &str)` means `fn f<'1, '2>(x: &'1 str, y: &'2 str)`.
2. **If there is exactly one input lifetime** (elided or named), it is assigned to every elided
   output lifetime. `fn f(x: &str) -> (&str, &str)` ties both halves to `x`.
3. **If there are several input lifetimes but one is `&self` or `&mut self`**, the lifetime of
   `self` is assigned to every elided output lifetime.

If none of these applies and the output has an elided lifetime, you get E0106. Here is the real
output from rustc 1.100 on `broken/b01_missing_lifetime.rs`:

```text
error[E0106]: missing lifetime specifier
 --> b01_missing_lifetime.rs:9:37
  |
9 | pub fn longest(a: &str, b: &str) -> &str {
  |                   ----     ----     ^ expected named lifetime parameter
  |
  = help: this function's return type contains a borrowed value, but the signature does not say
          whether it is borrowed from `a` or `b`
help: consider introducing a named lifetime parameter
  |
9 | pub fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
```

Some cases that catch people out (all exercised in `ex02`):

| Signature | Result |
|---|---|
| `fn f(x: &str, n: usize) -> &str` | rule 2: `usize` has no lifetime, so there is one input |
| `fn f<'a>(x: &'a str, y: &str) -> &str` | E0106: `'a` plus a fresh one makes two inputs |
| `fn f(x: &mut Vec<u8>, y: &u8) -> &u8` | E0106: `&mut` counts as an input lifetime too |
| `fn f() -> &str` | E0106 (the compiler suggests `'static`) |
| `fn name(&self) -> &str` on `S<'a>` | rule 3: tied to **`&self`**, *not* to `'a` |

The last row is the big one. Rule 3 picks the *borrow of the struct*, which is often shorter than
the data the struct points to. If your method returns data that really lives for `'a`, say so:

```rust
struct Settings<'a> { name: Option<&'a str> }
impl<'a> Settings<'a> {
    fn name_elided(&self) -> &str { self.name.unwrap_or("anon") } // tied to &self
    fn name_long(&self) -> &'a str { self.name.unwrap_or("anon") } // tied to the text
}
```

With `name_long`, a caller can drop the `Settings` and keep the name. With `name_elided` it cannot.

**Elision does not apply to closures** (`|s: &str| -> &str { s }` fails with "lifetime may not
live long enough", see `broken/b12_closure_returns_ref.rs`), nor inside `struct` definitions
(fields always need declared parameters).

### 3.3 Structs that hold references

A struct holding a reference is a **view**: it must not outlive what it views. The lifetime
parameter makes this checkable:

```rust
pub struct Tokenizer<'a> {
    src: &'a str, // 16 bytes: ptr + len
    pos: usize,   // 8 bytes
}

impl<'a> Tokenizer<'a> {          // `impl<'a>` declares 'a; `Tokenizer<'a>` uses it
    pub fn new(src: &'a str) -> Self { Tokenizer { src, pos: 0 } }
    pub fn remaining(&self) -> &'a str { &self.src[self.pos..] }
}

impl<'a> Iterator for Tokenizer<'a> {
    type Item = &'a str;          // items borrow the SOURCE, not the tokenizer
    fn next(&mut self) -> Option<&'a str> { /* ... */ None }
}
```

```text
 stack                                       heap / binary
 ┌──────────────────────────┐                ┌──────────────────────────┐
 │ Tokenizer<'a>            │                │ "let x = 42;"            │
 │   src.ptr ───────────────┼───────────────►│  ▲     ▲                 │
 │   src.len = 11           │                └──┼─────┼─────────────────┘
 │   pos = 4                │                   │     │
 └──────────────────────────┘                   │     │
   token "let": ptr ────────────────────────────┘     │
   token "x":   ptr ──────────────────────────────────┘
 Every token points into the source buffer. Nothing is allocated, and the
 tokens may outlive the Tokenizer because they only depend on 'a.
```

**Why can `next(&mut self)` return `&'a str` when it only has `&mut self`?** Because `self.src`
is a *shared* reference `&'a str`, and shared references are `Copy`. Copying it out of `*self`
gives you the full `&'a str`, independent of how briefly you borrowed `self`. This trick is at
the heart of every borrowing iterator (`RingIter` in `ex10`): `let ring = self.ring;` first, then
index. With a `&'a mut` field you *cannot* do this (you can only reborrow it for the shorter
`&mut self` region), and that is why "iterator over `&mut`" needs `split_first_mut`/`mem::take`
tricks.

### 3.4 Multiple lifetime parameters: when one is not enough

Default to one lifetime. Add a second one only when **some output should depend on one input but
not on another**. The canonical example (from Jon Gjengset's *Crust of Rust: Lifetime
Annotations*) is a string splitter:

```rust
pub struct StrSplit<'h, 'd> {
    remainder: Option<&'h str>,   // haystack: items point here
    delimiter: &'d str,           // only read during `next`
}
impl<'h, 'd> StrSplit<'h, 'd> {
    pub fn new(haystack: &'h str, delimiter: &'d str) -> Self {
        StrSplit { remainder: Some(haystack), delimiter }
    }
}
impl<'h> Iterator for StrSplit<'h, '_> {
    type Item = &'h str;
    fn next(&mut self) -> Option<&'h str> {
        let rest = self.remainder.as_mut()?;          // &mut &'h str
        match rest.find(self.delimiter) {
            Some(i) => {
                let item = &rest[..i];
                *rest = &rest[i + self.delimiter.len()..];
                Some(item)
            }
            None => self.remainder.take(),
        }
    }
}

fn until_char(s: &str, c: char) -> &str {
    let delim = c.to_string();                       // a LOCAL delimiter
    StrSplit::new(s, &delim).next().unwrap()         // OK only with two lifetimes
}
```

With a single `'a`, `StrSplit::new(s, &delim)` forces `'a` to be no longer than `delim`, so the
item cannot be returned (E0515). See `broken/b14_strsplit_one_lifetime.rs`. Rule of thumb:
**count how many independent "sources" the outputs can come from**. That is how many lifetimes
you need.

### 3.5 `'static`: the bound versus the reference

`'static` is the region that includes the whole program. It shows up in two very different
positions:

| You write | Meaning | Examples that satisfy it |
|---|---|---|
| `&'static T` | a reference valid until the program ends | string literals, `static` items, `Box::leak`, `String::leak` |
| `T: 'static` | **T contains no borrows shorter than `'static`** | `String`, `Vec<u8>`, `i32`, `&'static str`, `Box<dyn Fn()>`, `fn(&str) -> usize` |

`T: 'static` **does not mean "lives forever"**. A `String` is `'static` (it owns its data and
borrows nothing) even though it is freed the moment it goes out of scope. The bound says "it would
be *safe* to keep this value around as long as you like", which is exactly what
`thread::spawn` (the thread may outlive the caller), `Box<dyn Any>` and global registries need.

```rust
let v = vec![1, 2, 3];
std::thread::scope(|s| { s.spawn(|| v.len()); }); // scoped threads may borrow (no 'static)
let h = std::thread::spawn(move || v.len());     // Vec<i32>: 'static, so the closure is too
assert_eq!(h.join().unwrap(), 3);
```

Two related rules (`ex08`, `ex09`):

- **Default trait-object lifetimes.** `Box<dyn Trait>` means `Box<dyn Trait + 'static>`.
  `&'a dyn Trait` means `&'a (dyn Trait + 'a)`. To box something that borrows, write
  `Box<dyn Trait + 'a>`. Forgetting this is the source of E0310 ("the parameter type `T` may not
  live long enough... this `dyn Trait` has an implicit `'static` lifetime bound").
- **`fn(&str) -> usize` is `'static`**: it is sugar for `for<'a> fn(&'a str) -> usize`, a pointer
  that works for *every* lifetime and stores none.

Leaking (`String::leak`, `Box::leak`) is a legitimate way to *get* a `&'static` for data built at
runtime and needed for the rest of the program (parsed CLI config, interned names). It is not a
way to silence the borrow checker inside a long-running server: the memory is never returned.

### 3.6 Lifetime bounds: `T: 'a` and `'a: 'b`

- `'a: 'b` reads "`'a` outlives `'b`": every point in `'b` is also in `'a`.
- `T: 'a` reads "every reference inside `T` outlives `'a`", so it is safe to hold a `T` for `'a`.

You need explicit bounds when you **erase** or **store** a generic type in something with a named
region:

```rust
use std::fmt::Display;
pub struct Bag<'a> { items: Vec<Box<dyn Display + 'a>> }
impl<'a> Bag<'a> {
    pub fn push<T: Display + 'a>(&mut self, item: T) {   // drop `+ 'a`: error E0309/E0310
        self.items.push(Box::new(item));
    }
}
```

Many bounds are **implied**: a parameter or field of type `&'a T` already implies `T: 'a`, so since
Rust 2018 you rarely write `struct Ref<'a, T: 'a>(&'a T)`. And `'a: 'r` appears when a result may
come from either of two regions: `fn name_or<'r>(&self, default: &'r str) -> &'r str where 'a: 'r`
(`ex02`) says "the stored data lives at least as long as the default".

### 3.7 Variance: when can a longer lifetime stand in for a shorter one?

Lifetimes have **subtyping**: if `'long: 'short`, then `&'long T` is a subtype of `&'short T`, so
you may pass a longer-lived reference where a shorter one is expected. That is why a `&'static str`
literal can be returned from a function whose output is `&'a str`. **Variance** says how subtyping
of a parameter lifts through a type constructor:

| Type | Variance in `'a` | Variance in `T` |
|---|---|---|
| `&'a T` | covariant | covariant |
| `&'a mut T` | covariant | **invariant** |
| `Box<T>`, `Vec<T>`, `Option<T>` | | covariant |
| `Cell<T>`, `RefCell<T>`, `UnsafeCell<T>` | | **invariant** |
| `*const T` / `*mut T` | | covariant / **invariant** |
| `fn(T) -> U` | | **contra**variant in `T`, covariant in `U` |

The rule of thumb: **anything you can write a `T` through is invariant in `T`**. Here is why
`&mut T` *must* be invariant. If it were covariant, this would compile (it is
`broken/b11_mut_invariance.rs`):

```rust,compile_fail
fn overwrite<'a>(target: &mut &'a str, src: &'a str) { *target = src; }

let mut target: &'static str = "static";
{
    let local = String::from("short-lived");
    overwrite(&mut target, &local); // writes a pointer to `local` into a &'static slot
}                                   // `local` freed
println!("{target}");               // use-after-free!
```

Because `&mut T` is invariant in `T = &'static str`, `'a` must be exactly `'static`, so `&local`
would have to be `&'static str`:

```text
error[E0597]: `local` does not live long enough
  --> b11_mut_invariance.rs:18:32
   |
15 |     let mut target: &'static str = "static";
   |                     ------------ type annotation requires that `local` is borrowed for `'static`
...
18 |         overwrite(&mut target, &local);
   |                                ^^^^^^ borrowed value does not live long enough
19 |     }
   |     - `local` dropped here while still borrowed
```

Variance matters most when you design generic types with `PhantomData` (Module 11) and when you
hold `&'a mut Thing<'a>`. That "same lifetime twice through `&mut`" pattern locks `Thing` as
borrowed for the rest of its life (invariance stops `'a` from shrinking). Give the two positions
different lifetimes: `&'s mut Thing<'a>`.

### 3.8 Higher-ranked trait bounds: `for<'a>`

Sometimes the lifetime cannot be named by the caller because **it does not exist yet**: it
belongs to a local created *inside* your function.

```rust
fn call_on_local<F>(f: F) -> String
where
    F: for<'a> Fn(&'a str) -> &'a str,   // "f works for EVERY 'a"
{
    let local = String::from("  hello  ");
    f(&local).to_owned()                 // 'a = a region inside this body
}
```

If you write `fn bad<'x, F: Fn(&'x str) -> &'x str>` instead, `'x` is chosen by the caller and must
outlive the whole call, so `&local` fails with E0597 ("argument requires that `local` is borrowed for
`'x`"). Good news: **you rarely type `for<'a>`**, because elision inside `Fn` sugar already produces
it. `F: Fn(&str) -> &str` *is* `F: for<'a> Fn(&'a str) -> &'a str`, and `fn(&str) -> &str` is a
higher-ranked fn pointer. You need the explicit form for bounds on non-`Fn` traits
(`for<'a> &'a T: IntoIterator`) and when teaching or reading code.

**Closures and HRTB.** A closure gets a higher-ranked signature only if rustc knows the expected
bound *where the closure is written* (passed directly to a function or to `Box::new` with a `dyn`
type annotation). A closure stored in a plain `let` first has its lifetimes inferred as single,
specific regions. That is why `let trim = |s: &str| -> &str { s.trim() };` fails. Use a `fn` item,
or route the closure through a helper `fn hr<F: for<'a> Fn(&'a str) -> &'a str>(f: F) -> F { f }`.

### 3.9 The anonymous lifetime `'_`

`'_` means "a lifetime is here; infer it / use the elision rules". Use it:

- in type paths, to show that a borrow is present: `fn iter(&self) -> Iter<'_, T>`. Writing a bare
  `Iter<T>` while the input says `&self` triggers the warn-by-default rustc lint
  `mismatched_lifetime_syntaxes` ("hiding a lifetime that's elided elsewhere is confusing").
  The older `elided_lifetimes_in_paths` lint (in the `rust_2018_idioms` group) is stricter;
- in impl headers when the lifetime is not referenced: `impl fmt::Display for ParseError<'_>`,
  `impl<'h> Iterator for StrSplit<'h, '_>`;
- in `dyn` bounds: `Box<dyn Iterator<Item = &T> + '_>` (tied to the elided input lifetime).

### 3.10 Returning iterators that borrow (and edition 2024 capture rules)

Return-position `impl Trait` hides a concrete type that may contain borrows. **In edition 2024,
`impl Trait` in return position captures every generic parameter in scope, including all
lifetimes**, so this just works:

```rust
fn evens(v: &[i32]) -> impl Iterator<Item = &i32> { v.iter().filter(|x| **x % 2 == 0) }
fn words_longer_than(text: &str, n: usize) -> impl Iterator<Item = &str> {
    text.split_whitespace().filter(move |w| w.chars().count() > n)  // `move`: copy n in
}
```

The flip side: if the hidden type does *not* actually borrow, callers are still restricted. rustc
1.100 says so explicitly:

```text
error[E0597]: `v` does not live long enough
note: this call may capture more lifetimes than intended, because Rust 2024 has adjusted
      the `impl Trait` lifetime capture rules
help: use the precise capturing `use<...>` syntax to make the captures explicit
  |
6 | pub fn idx(v: &[u8]) -> impl Iterator<Item = usize> + use<> { 0..v.len() }
```

`+ use<'t>` lists exactly what may be captured (today it must still name every in-scope *type*
parameter, for example `use<T>`). Use it when an iterator must not keep borrowing some argument:

```rust
fn lines_containing<'t>(text: &'t str, needle: &str) -> impl Iterator<Item = &'t str> + use<'t> {
    let needle = needle.to_owned();                 // own it, so we don't borrow the caller's
    text.lines().filter(move |l| l.contains(needle.as_str()))
}
```

Other choices: a named iterator struct (`RingIter<'a, T>`, best for public APIs because callers
can name it, store it, and you can add `ExactSizeIterator`), `Box<dyn Iterator<Item = &'a T> + 'a>`
(when two branches return different iterator types), and `impl<'a, T> IntoIterator for &'a
Coll<T>` so `for x in &coll` works (API guideline C-ITER).

**The `Iterator` trait cannot lend.** `type Item` is fixed for the type and cannot mention the
lifetime of each `&mut self` call, so an iterator cannot yield references into its *own* buffer
(`broken/b15_lending_iterator.rs`). Yield owned items, yield slices of the *input*, or write an
inherent `fn next_line(&mut self) -> Option<&str>` and drive it with `while let`.

### 3.11 Self-referential structs: why they are hard

```rust
struct Document<'a> { text: String, first_line: &'a str }   // first_line points into text
```

There is no lifetime that means "as long as my sibling field". Worse, **moves are memcpys**:
returning a `Document` moves the `String` header (24 bytes) to a new address. For `String` the
heap buffer stays put, but for inline data (`[u8; 64]`) the pointer would dangle, and the type
system cannot tell the two apart. rustc rejects construction (E0505 + E0515,
`broken/b13_self_referential.rs`). Your options, in order of preference:

1. **Store indices** (`Range<usize>`) and slice on demand: 16 bytes, freely movable.
2. **Split owner and view**: `Document` owns the `String`; `DocumentView<'a>` borrows it.
3. **Recompute** when asked (often cheap enough).
4. Crates such as `self_cell` or `ouroboros`, which wrap carefully audited `unsafe`.
5. `Pin` + `unsafe`: this is what async state machines do (Module 10) and what Module 11 builds.

## 4. Under the hood: how the borrow checker actually decides

**Where it runs.** After type checking, rustc lowers each function to **MIR** (a control-flow
graph of simple statements). Borrow checking runs on MIR, one function at a time. It computes, for
every borrow (a "loan"), the region in which it must be live, and then reports any statement that
invalidates a loan while it is live (a write to a shared-borrowed place, any access to a mutably
borrowed place, a move, a drop, a `StorageDead`).

**NLL regions are liveness-based.** A reference's region contains every point from which a later
use is reachable. Regions also flow: `let r2 = r1;` adds `'r1: 'r2`. A function's own lifetime
parameters (`'a` in the signature) are *universal* regions. They include the whole body plus "the
caller's part" (the `'a: end` point), which is why returning a value of type `&'a T` makes the
borrow live until the end of the function on *every* path.

**NLL problem case #3.** That last point is what goes wrong in:

```rust,compile_fail
use std::collections::HashMap;
fn get_default<'m>(map: &'m mut HashMap<u32, String>, key: u32) -> &'m mut String {
    if let Some(v) = map.get_mut(&key) { return v; }   // loan L1 flows into the return
    map.insert(key, String::new());                    // L1 "still live"? NLL: yes
    map.get_mut(&key).unwrap()
}
```

```text
error[E0499]: cannot borrow `*map` as mutable more than once at a time
  --> b09_nll_problem_case_3.rs:16:5
   |
12 | pub fn get_default<'m>(map: &'m mut HashMap<u32, String>, key: u32) -> &'m mut String {
   |                    -- lifetime `'m` defined here
13 |     if let Some(v) = map.get_mut(&key) {
   |                      --- first mutable borrow occurs here
14 |         return v;
   |                - returning this value requires that `*map` is borrowed for `'m`
15 |     }
16 |     map.insert(key, String::new());
   |     ^^^ second mutable borrow occurs here
```

NLL gives the loan *one* region. Because it must outlive `'m` on the returning path, it covers the
rest of the function on *all* paths. **Polonius**, the next-generation borrow checker, models
regions as *sets of loans* flowing along control-flow paths, and sees that on the fall-through path
L1 is dead. I verified that both `b09` and `b17` (the linked-list cursor) compile with
`rustc +nightly -Zpolonius`. Polonius is still nightly-only, so you need the stable workarounds in
section 5.

**Two-phase borrows.** `v.push(v.len())` desugars to `Vec::push(&mut v, Vec::len(&v))`. Taken
literally, the `&mut v` is created before `v.len()` runs. rustc treats such autoref `&mut` as
*reserved* until the call actually happens, so shared reads in the arguments are allowed. This
applies to method-call autorefs and compound assignment (`x += ...`), not to explicit `&mut`
temporaries you create yourself.

**Temporaries.** `let r = &String::from("x");` extends the temporary's lifetime to that of `r`
(temporary lifetime extension). `r = &String::from("x");` in a *later assignment* does not, and
gives E0716 "temporary value dropped while borrowed". When you see E0716, bind the value with `let`.

**Sizes** (64-bit; verified with `size_of`):

| Type | Size | Note |
|---|---|---|
| `&T`, `&mut T` (sized `T`) | 8 | thin pointer |
| `&str`, `&[T]`, `&dyn Trait` | 16 | fat: ptr + len / vtable |
| `Option<&T>` | 8 | null-pointer niche |
| `Box<dyn Fn()>` | 16 | data ptr + vtable |
| `Range<usize>` | 16 | indices instead of a self-reference |
| `Tokenizer<'a>` (`&str` + `usize`) | 24 | the lifetime adds 0 bytes |

Std source pointers worth reading: `library/core/src/str/iter.rs` (`Split`, a production
`StrSplit`), `library/core/src/slice/iter.rs` (`Iter<'a, T>` uses raw pointers plus
`PhantomData<&'a T>` to carry the lifetime and covariance), and the `Entry` types in
`library/std/src/collections/hash/map.rs` (`OccupiedEntry::into_mut` returns `&'a mut V`, tied to
the map, unlike `get_mut`, which is tied to the entry).

## 5. The borrow-checker playbook

When you hit an error, first **read which two accesses conflict and which region connects them**
(rustc's labels: "first borrow occurs here", "borrow later used here"). Then reach for one of these
moves, roughly in order of how often they apply:

1. **Shrink the scope.** Copy out what you need (`let n = v[i];`, `.copied()`, `.len()`) so the
   borrow ends before the mutation. With NLL, often just moving a line up is enough.
2. **Split borrows of struct fields.** The checker tracks borrows per *place path*: `&self.items`
   and `&mut self.log` are disjoint. Method calls hide this (`self.items()` borrows *all* of
   `self`; `broken/b08_getter_borrows_all.rs`). Inside the type, use fields directly, destructure
   (`let Self { items, log, .. } = self;`), or return several borrows at once
   (`fn parts_mut(&mut self) -> (&mut [Item], &mut Vec<String>)`). Closures capture disjoint
   fields too (edition 2021+).
3. **Split borrows of slices.** Indices are not tracked (`&mut v[i]` and `&mut v[j]` give E0499).
   Use `split_at_mut`, `split_first_mut`, `chunks_mut`, `iter_mut`, or `get_disjoint_mut([i, j])`
   (stable since 1.86, checks bounds and overlap at runtime).
4. **Compute, then mutate.** Two passes: read everything you need into a small buffer, end the
   shared borrow, then write (`ex13::absorb_in_neighbors`, `broken/b06`). For "append while
   iterating", iterate by index over the *original length*.
5. **Use the entry API** for "look up or insert" on `HashMap`/`BTreeMap`: one hash, one `&'m mut V`
   back, no problem case #3. `clippy::map_entry` flags the `contains_key` + `insert` shape.
6. **Problem-case-#3 workarounds** (when no entry-like API exists): test with a short borrow first
   (`contains_key`, `position`, `is_some`), then take the long borrow only on the returning path.
   Or find an index, then borrow at the end (`ex15`). The cost is one extra lookup.
7. **Indices instead of references.** For graphs, trees with parent links, ECS and arenas, store
   `Vec<Node>` and pass `NodeId(usize)` handles. No lifetimes on the type, cycles are trivial, and
   handles are `Copy` (`ex13`). Add generation counters (`slotmap`) if nodes get removed.
8. **Own instead of borrow** when the data must outlive its source or cross threads: `move`
   closures, `to_owned()`, `Arc`. Do this deliberately, not as a reflex.
9. **Restructure the API.** Lending iterators become `while let` with an inherent method;
   self-referential types become owner + view; long-lived `&'a mut` fields become method
   parameters.
10. **Last resorts**: `Rc<RefCell<_>>` (Module 08, moves checks to runtime), or a small, documented
    `unsafe` block (Module 11). Prefer moves 1 to 9 first; they usually produce a better design.

## 6. Idiomatic Rust

| Do | Don't |
|---|---|
| Let elision work; name lifetimes only when they relate things | `fn f<'a>(x: &'a str) -> &'a str` (`clippy::needless_lifetimes`) |
| Return `&'a str` from views when data outlives the view | Default to the `&self` lifetime and force callers to keep the view alive |
| Write `Iter<'_, T>` in return types | Hide the lifetime: `Iter<T>` (`mismatched_lifetime_syntaxes`) |
| Accept `&str` / `&[T]` parameters | Accept `&String` / `&Vec<T>` (`clippy::ptr_arg`) |
| Use `'static` bounds only where storage or threads need them | Sprinkle `'static` on references to make errors go away |
| Use indices or handles for graph-like data | Put `&'a Node` inside nodes |
| Use `entry()` for get-or-insert | `contains_key` + `insert` (`clippy::map_entry`) |
| Separate lifetimes for independent inputs (`StrSplit<'h, 'd>`) | One lifetime for everything "to be safe" |
| `impl Trait + use<..>` when the iterator should not hold a borrow | Clone the whole collection to escape a capture |

Related lints: `clippy::extra_unused_lifetimes`, `clippy::redundant_static_lifetimes`
(`const S: &'static str` should be `&str`), `clippy::needless_range_loop` (prefer iterators, except
when you mutate the collection inside the loop), and `clippy::type_complexity` (introduce
`type Stage = Box<dyn for<'a> Fn(&'a str) -> &'a str>;`). Enable `#![warn(rust_2018_idioms)]` in
libraries to get `elided_lifetimes_in_paths`. API guidelines: C-ITER (`iter`, `iter_mut`,
`into_iter`), C-CALLER-CONTROL (take owned values only when you need ownership).

## 7. Performance notes

- **Lifetimes are free.** They are erased before codegen. A zero-copy tokenizer returning `&'a str`
  does no allocation per token. An equivalent returning `String` does one `malloc` + `memcpy` per
  token, which typically dominates parsing time on large inputs.
- **Borrowed error types** (`ParseError<'a>` holding the offending line) cost nothing on the happy
  path. Convert to owned (`into_owned()`) only at a boundary that needs `'static`, such as
  `Box<dyn Error + Send + Sync>`.
- **Clones made to please the borrow checker are real costs.** Prefer moves 1 to 7 of the playbook.
  `Cow<'a, str>` is the middle ground: borrow when you can, allocate only when you must transform.
- **Indices vs `Rc<RefCell<_>>`.** An arena `Vec<Node>` gives contiguous memory, no per-node
  allocation, no refcount traffic and no runtime borrow flags. `Rc<RefCell>` nodes cost one
  allocation each, 16 bytes of counts, a borrow flag, and pointer chasing. The trade-off: index
  access does a bounds check (usually hoisted or predicted) and stale indices are logic bugs, not
  UB.
- **Entry API**: one hash computation for get-or-insert, versus two or three for the
  `get` + `insert` + `get` workaround.
- **`String::leak`** never frees. Use it for once-per-process data only.
- Measure with `cargo bench`/criterion, or `samply` (Module 13). Count allocations with a counting
  global allocator to prove a parser is zero-copy.

## 8. Common compiler errors

| Code | Message (abridged) | Usual cause | Fix |
|---|---|---|---|
| E0106 | missing lifetime specifier | output borrows but elision cannot tell from what; reference in a struct field | add `<'a>` and link the right inputs |
| E0515 | cannot return reference to local / value referencing local | returning a borrow of something your function owns | return owned data, or borrow from a parameter |
| E0597 | `x` does not live long enough | a borrow is used after its referent's scope ends | move the value outward, or the use inward; check over-constrained signatures |
| E0716 | temporary value dropped while borrowed | borrowing a temporary in a non-`let` position | bind the temporary with `let` |
| E0499 | cannot borrow as mutable more than once | two live `&mut`; index aliasing; problem case #3 | split borrows, `get_disjoint_mut`, entry API, check-then-borrow |
| E0502 | cannot borrow as mutable because also borrowed as immutable | mutating while a shared borrow is live (iterating, getter results) | shrink scope, compute-then-mutate, field-level borrows |
| E0505 | cannot move out of `x` because it is borrowed | moving/dropping while a borrow lives (self-referential structs) | end the borrow first; store indices |
| E0506 | cannot assign to `x` because it is borrowed | assignment while a borrow is live | shrink the borrow |
| E0373 | closure may outlive the current function, but it borrows `x` | `thread::spawn` or a returned closure capturing by reference | `move`, or `thread::scope` |
| E0310 / E0309 | the parameter type `T` may not live long enough | storing a generic `T` in `dyn Trait` (implicitly `'static`) or a `'a`-bounded slot | add `T: 'static` / `T: 'a`, or `dyn Trait + 'a` |
| E0621 | explicit lifetime required in the type of `y` | returning a parameter not linked to the output lifetime | annotate that parameter with the output's lifetime |
| E0521 | borrowed data escapes outside of function | passing a borrowed value somewhere requiring `'static` | own it, or relax the bound |
| (none) | lifetime may not live long enough | signature links output to the wrong input; closure returning its input; lending iterator | fix the signature; use a `fn` item / HRTB helper; yield owned data |

## 9. Day-by-day plan (8 days, 1.5 to 3 h/day)

Drill IDs refer to [drills.md](drills.md). "Review" means re-doing katas from earlier modules'
`drills.md` from a blank file.

| Day | Read (30–45 min) | Exercises / broken (45–60 min) | Drills (15–30 min) | Project |
|---|---|---|---|---|
| 1 | §1–3.2 | ex01, ex02; broken b01–b04 | D1, D2 | read project.md |
| 2 | §3.3–3.4 | ex03, ex04, ex05; broken b05, b14 | D3, D4; repeat D1 | M1 |
| 3 | §3.5–3.6 | ex07, ex08; broken b10, b13 | D5, D6; repeat D2; review two Module 02 katas | M2 |
| 4 | §3.7–3.9 | ex09, ex11, ex12; broken b11, b12 | D7, D8; repeat D3, D1 | M2 |
| 5 | §3.10–3.11, §4 | ex10; broken b15 | D9; repeat D4, D5; review two Module 05 katas | M3 |
| 6 | §5 (playbook) | ex06, ex13; broken b06–b08 | D10, D11; repeat D6 | M3 |
| 7 | §5–8 | ex14, ex15; broken b09, b16, b17 | D12; repeat D7, D8, D2 | M4 |
| 8 | §9–10, self-check | redo the three exercises you found hardest from scratch | timed D4, D9, D12; review two Module 06 katas | M5 + stretch |

After this module, keep the drill schedule going (day 14 and day 30 repetitions) while you work on
Modules 08–09. Lifetimes are learned by repetition more than by reading.

## 10. Self-check questions

1. What exactly does `'a` denote in `fn f<'a>(x: &'a str) -> &'a str`, and who picks it?
<details><summary>Answer</summary>A region (set of program points) during which the borrow must be valid. The caller's context picks it at each call site: large enough for the result's uses, which then requires the argument to be borrowed at least that long. It never extends the life of any value.</details>

2. Apply the elision rules to `fn f(&self, key: &str) -> Option<&str>` on `impl<'a> Index<'a>`.
<details><summary>Answer</summary>Rule 1 gives `&'s self` and `key: &'k str`. Rule 3 assigns `'s` (the `&self` borrow) to the output, not `'a` and not `'k`. If the result really points into `'a` data, write `-> Option<&'a str>` so callers can drop the `Index`.</details>

3. Is `String: 'static`? Does that mean a `String` lives forever?
<details><summary>Answer</summary>Yes, it satisfies the bound, because it contains no non-`'static` borrows. No, it is freed when dropped. `T: 'static` means "safe to hold indefinitely", not "held indefinitely".</details>

4. Why does `Box<dyn Display>` in a return type reject a generic `T: Display` argument?
<details><summary>Answer</summary>The default object lifetime for `Box<dyn Trait>` is `'static`, so `T` must be `'static` (E0310). Either add `T: 'static`, or write `Box<dyn Display + 'a>` with `T: 'a`.</details>

5. Why is `&'a mut T` covariant in `'a` but invariant in `T`?
<details><summary>Answer</summary>Shrinking how long you hold the unique borrow is harmless. But if `T` could shrink (say from `&'static str` to `&'short str`), you could write a short-lived reference into a slot that others still believe holds a `'static` one: a use-after-free once the short data dies.</details>

6. When do you need two lifetime parameters on a struct?
<details><summary>Answer</summary>When outputs come from one borrowed input but not another, and callers need them to be independent (for example `StrSplit<'h, 'd>`: items come from the haystack, never from the delimiter, so a temporary delimiter must not limit the items).</details>

7. What does `F: Fn(&str) -> &str` desugar to, and why does `call_on_local` need it?
<details><summary>Answer</summary>`F: for<'a> Fn(&'a str) -> &'a str`. The function calls `f` with a borrow of a local created inside its body. No lifetime parameter of the function can name that region, so `f` must work for every lifetime.</details>

8. Explain NLL problem case #3 in two sentences, and give two stable workarounds.
<details><summary>Answer</summary>A borrow that is returned on one path must outlive the function's output lifetime, and NLL gives a loan one region for all paths, so the borrow is considered live on the fall-through path too, blocking later mutation. Workarounds: an entry-style API that branches internally; checking with a short borrow (`contains_key`, `position`, `is_some`) and then re-borrowing; indices.</details>

9. Why can an `Iterator` over a `&'a str` yield `&'a str` from `next(&mut self)`, but not references into its own `String` buffer?
<details><summary>Answer</summary>Copying the shared `&'a str` field out of `self` yields the full `'a`, which is independent of the `&mut self` borrow. A reference into `self.buf` can only live as long as that `&mut self` borrow, and `type Item` cannot mention a per-call lifetime. Also, the next call would overwrite the buffer while the previous item is still alive.</details>

10. In edition 2024, why might `fn ids(v: &[T]) -> impl Iterator<Item = usize>` be too restrictive, and how do you fix it?
<details><summary>Answer</summary>Return-position `impl Trait` captures all in-scope lifetimes, so callers must keep `v` borrowed while using the iterator, even though `0..v.len()` borrows nothing. Write `+ use<T>` to capture only the type parameter.</details>

11. Give three ways to build a struct that "owns a String and a slice of it".
<details><summary>Answer</summary>Store a `Range<usize>` and slice on demand; split it into an owner type plus a borrowing view type; or recompute the slice. (Advanced: `self_cell`/`ouroboros`, or `Pin` + `unsafe`.)</details>

12. Why does `v.push(v.len())` compile while `let r = &mut v; v.len(); r.push(1);` does not?
<details><summary>Answer</summary>Two-phase borrows: the autoref `&mut v` for the method call is only *reserved* while the arguments are evaluated, and is activated at the call. An explicit `&mut` binding is active immediately, and `r` is used later, so `v.len()` conflicts with it (E0502).</details>

## 11. Further reading

- *The Rust Programming Language*, ch. 10.3 "Validating References with Lifetimes".
- *The Rust Reference*: "Lifetime elision", "Subtyping and Variance", "Trait and lifetime bounds",
  "Temporary lifetime extension".
- *The Rustonomicon*: "Lifetimes", "Limits of Lifetimes", "Lifetime Elision", "Unbounded
  Lifetimes", "Higher-Rank Trait Bounds", "Subtyping and Variance".
- RFC 2094 (non-lexical lifetimes), which lists "problem case #3" and two-phase borrows (RFC 2025).
- *The Edition Guide* (Rust 2024): "RPIT lifetime capture rules" and precise capturing `use<..>`.
- Jon Gjengset, *Rust for Rustaceans*, ch. 1 (lifetimes, variance) and the *Crust of Rust:
  Lifetime Annotations* and *Crust of Rust: Subtyping and Variance* videos.
- Niko Matsakis' blog posts on Polonius, and the Polonius book (rust-lang.github.io/polonius).
- `std` docs for `HashMap::entry`, `slice::split_at_mut`, `slice::get_disjoint_mut`, `thread::scope`,
  `String::leak`, `std::any::Any`.
- pretzelhammer, "Common Rust Lifetime Misconceptions" (GitHub), an excellent companion to §2 and §3.5.
