# Module 02 — Ownership, Borrowing & Slices (the core of Rust)

> Prerequisites: modules 00 and 01 (toolchain, types, expressions, control flow).
> Time: **8 days** at 1.5–3 h/day. This is the module the rest of the curriculum stands on.
> Exercises: `cargo test -p m02-exercises exNN`. Broken files: `rustc --edition 2024 --crate-type lib broken/bNN_*.rs`.

---

## 1. Why this matters

Every system you'll build by hand later (a key-value store, an HTTP server, a parser, a job scheduler) comes down
to *who owns which bytes, who may read them, who may change them, and when they are freed*. In C and C++ the
programmer tracks this in their head and gets use-after-free, double-free, data races and iterator invalidation
when they slip up. Garbage-collected languages track it at runtime, which costs pauses, memory overhead and
unpredictable latency. Rust tracks it **at compile time** with three ideas: *ownership*, *borrowing* and
*lifetimes*. Once these are second nature you stop "fighting the borrow checker" and start using it as a design
tool: the shape of your data and APIs comes out of the ownership story. Elite Rust engineers aren't the ones
who know clever tricks to silence the compiler. They see the ownership graph before they type a line. This
module builds that sight.

---

## 2. Mental model: intuition first

### 2.1 The three rules

1. Every value has exactly **one owner** (a variable, a struct field, a Vec slot, ...).
2. When the owner goes away (scope ends, or it is overwritten), the value is **dropped**: its destructor runs and
   its resources are freed.
3. Ownership can be **moved** to a new owner. After a move the old owner is dead: the compiler won't let you use it.

On top of that comes **borrowing**: you can hand out *references* without giving up ownership, under one rule.

> **Aliasing XOR mutability.** At any moment, a value can have *either* any number of shared references `&T`
> *or* exactly one exclusive reference `&mut T`. Never both.

### 2.2 An analogy that actually holds

Picture a **library book**.

- The *owner* is the library. When the library closes the book's account (scope ends), the book is shredded (drop).
- A *move* is donating the book to another library. The first library's catalog entry is crossed out. It can't
  lend what it no longer has.
- A *shared borrow* `&T` is a reading-room pass. Many people can read at once, but nobody may write in it while
  readers are present.
- An *exclusive borrow* `&mut T` is taking the book home to annotate it. While it's out, nobody else can read it,
  so nobody ever sees a half-written note.
- The borrow checker is the librarian who refuses to shred a book while passes are outstanding (no dangling
  references) and refuses to lend for annotation while readers are present (no data races, no invalidation).

The analogy breaks down in one place: borrowing is free. A reference is just a pointer; the "librarian" runs
entirely at compile time and leaves no trace in the binary.

### 2.3 Stack, heap, and what a `String` really is

```text
let s = String::from("hello");

        STACK (s: String, 24 bytes)            HEAP (5 bytes, allocated by the global allocator)
        +-----------+-----------+-----------+  +---+---+---+---+---+
   s =  | ptr ------|---------> | len = 5   |  | h | e | l | l | o |
        +-----------+-----------+-----------+  +---+---+---+---+---+
        | cap = 5   |                            ^
        +-----------+                            '-- the String OWNS this buffer
```

A `String` is three machine words (`ptr`, `cap`, `len`; the field order in memory is up to the compiler) that
*own* a heap buffer. The heap buffer is what makes ownership matter: if two variables both believed they owned it,
both would free it (double free). If one freed it while the other still pointed at it, you'd have use-after-free.

---

## 3. Core concepts

### 3.1 Moves: a bitwise copy plus invalidation of the source

```rust
let a = String::from("hello");
let b = a;              // MOVE
// println!("{a}");     // error[E0382]: borrow of moved value: `a`
println!("{b}");
```

What the compiler actually does at `let b = a;`: it **copies the 24 bytes** (ptr, cap, len) from `a`'s stack slot
into `b`'s, and marks `a` as *moved-from*. No heap work happens. The 5 bytes `"hello"` are not touched. The
"invalidation" is purely static: `a` still physically contains the old bits, but the compiler won't let you read
them, and it won't run `a`'s destructor.

```text
before:  a = [ptr|cap|len] ---> "hello"
after:   a = [ptr|cap|len]  (dead; compiler forbids use; no drop)
         b = [ptr|cap|len] ---> "hello"   (sole owner, will free it)
```

Moves happen on `let b = a`, on passing by value `f(a)`, on returning `return a`, on `vec.push(a)`, on capturing
by `move` closures, and on pattern destructuring that binds by value. The optimizer often removes the memcpy
entirely, but semantically it's always "copy the bytes, kill the source."

Real compiler output (from `broken/b01_use_after_move.rs`):

```text
error[E0382]: use of moved value: `name`
  --> broken/b01_use_after_move.rs:13:6
   |
11 |     let name = String::from("ferris");
   |         ---- move occurs because `name` has type `String`, which does not implement the
   |              `Copy` trait
12 |     let loud = shout(name);
   |                      ---- value moved here
13 |     (name, loud)
   |      ^^^^ value used here after move
   |
note: consider changing this parameter type in function `shout` to borrow instead if owning the
      value isn't necessary
help: consider cloning the value if the performance cost is acceptable
```

Notice the order of the suggestions: *borrow* first, *clone* second. Follow that order.

### 3.2 `Copy` vs `Clone`

- **`Copy`** is a marker trait: "a bitwise copy is a complete, independent duplicate." For `Copy` types, a move
  does *not* invalidate the source. Integers, floats, `bool`, `char`, `&T` (shared refs!), raw pointers, and
  tuples/arrays of `Copy` types are `Copy`. You can `#[derive(Clone, Copy)]` on your own types when every field is
  `Copy`.
- A type that owns a resource (heap memory, file handle) **cannot** be `Copy`, and a type that implements `Drop`
  cannot be `Copy` (the compiler forbids it: two copies would both run the destructor).
- `&mut T` is **not** `Copy`. Copying it would create two exclusive references, which breaks the core invariant.
- **`Clone`** is an explicit, possibly expensive, deep duplicate: `s.clone()` allocates a new buffer and copies the
  bytes. Seeing `.clone()` in code should mean "I chose to pay for a duplicate."

```rust
let x = 5;        let y = x;            // Copy: both usable
let s = String::from("hi");
let t = s.clone();                      // Clone: new heap buffer, both usable
let r = &s;       let r2 = r;           // &T is Copy: both refs usable
```

Clippy: `clippy::clone_on_copy` flags `.clone()` on `Copy` types (write `x`, not `x.clone()`).

### 3.3 Drop, RAII, and destruction order

**RAII** (Resource Acquisition Is Initialization) means that a resource's lifetime is tied to an owning value: you
acquire in a constructor and release in `Drop::drop`. `Vec`, `String`, `Box`, `File`, `MutexGuard`, `TcpStream`
all free their resources this way. There is no `free`, no `close()` you can forget, and no `finally` block.

```rust
struct Noisy(&'static str);
impl Drop for Noisy {
    fn drop(&mut self) { println!("drop {}", self.0); }
}
```

The rules (each one is tested in `ex01_predict_drop_order`):

| Situation | When it drops |
|---|---|
| Locals in a scope | At the closing `}`, in **reverse** declaration order |
| Shadowing `let x = ...; let x = ...;` | **Not** at the shadow point. The old value lives (unnameable) until scope end |
| Reassignment `x = new;` | The **old** value drops immediately, before the assignment completes |
| `let _ = expr;` | `_` doesn't bind, so a *temporary* (e.g. `let _ = make();`) is dropped at the `;`. But `let _ = x;` with an existing variable `x` moves nothing: `x` still drops at scope end |
| `let _x = expr;` | `_x` is a real binding and lives to scope end |
| Struct / tuple fields | In **declaration** order (top to bottom) after the struct's own `Drop` |
| `Vec<T>` elements | Front to back (index 0 first) |
| Temporaries in a statement | At the end of the enclosing statement (the `;`) |
| Moved-out variable | Not at all. The new owner is responsible |
| Conditionally moved variable | A runtime **drop flag** decides at scope end |

Why reverse order for locals? Later locals may borrow from earlier ones (`let v = vec![..]; let first = &v[0];`),
so the borrower must die first. That's the same reason C++ destroys locals in reverse.

`std::mem::drop(x)` is just `pub fn drop<T>(_x: T) {}`. It takes ownership, and the parameter goes out of scope at
the end of the empty body. There's nothing magic about it, and you can read it in `library/core/src/mem/mod.rs`.

**Drop flags.** When a variable is moved on only some paths, the compiler emits a hidden boolean on the stack:

```rust
let a = Noisy("a");
if flag { drop(a); }
// at scope end the compiler emits: if a_is_still_initialized { drop_in_place(&mut a) }
```

You can't call the destructor method yourself: `x.drop()` on a type with a `Drop` impl is E0040 ("explicit use of
destructor method"). Use `drop(x)`. Values can also be deliberately leaked
(`std::mem::forget`, `Box::leak`). Leaking is *safe* in Rust, so `unsafe` code must never rely on a destructor
running.

### 3.4 References and borrowing

```rust
fn len(s: &String) -> usize { s.len() }      // works, but see 5: prefer &str
let s = String::from("hi");
let n = len(&s);                              // borrow; s is still the owner
```

A reference `&T` is a non-owning pointer with a compile-time guarantee that the referent outlives it. `&mut T` adds
"and nobody else can observe the referent while I exist."

```text
s: String  [ptr|cap|len] ---> "hi"
             ^
r: &String [ addr of s ]        (8 bytes; pointer to the String on the STACK, not to the heap bytes)
```

Dereference with `*r`. Method calls auto-deref (`r.len()`), and comparison operators work through refs.

### 3.5 Aliasing XOR mutability: *why* this rule

This single rule prevents three whole classes of bugs.

1. **Iterator invalidation / use-after-free.** `Vec::push` may reallocate: allocate a bigger buffer, copy, free the
   old one. Any reference into the old buffer would dangle.

   ```text
   let first = &v[0];          v.ptr ---> [1][2][3]      (cap 3)
                               first ----^
   v.push(4);                  v.ptr ---> [1][2][3][4][ ][ ]   (new buffer, cap 6)
                               first ----> freed memory!   <- C++ UB; Rust: E0502
   ```

   `broken/b04_iterator_invalidation.rs` is the canonical C++ bug (`push_back` while iterating). In Rust:

   ```text
   error[E0502]: cannot borrow `*v` as mutable because it is also borrowed as immutable
    8 |       for x in v.iter() {
      |                -------- immutable borrow occurs here / immutable borrow later used here
   10 |             v.push(x * 2);
      |             ^^^^^^^^^^^^^ mutable borrow occurs here
      = help: consider using an index-based loop instead, or collecting modifications into a
              separate collection
   ```

2. **Data races.** A data race needs two accesses to the same location, at least one a write, with no
   synchronization. If a `&mut` is exclusive, no second accessor exists. Module 09 builds `Send`/`Sync` on this.

3. **Optimizer-visible aliasing.** Since a `&mut T` can't alias anything, LLVM receives `noalias` and can keep
   values in registers, vectorize loops and reorder loads. C needs `restrict` and programmer discipline to get the
   same. In Rust it falls out of the type system.

### 3.6 Non-lexical lifetimes (NLL)

A borrow lasts from its creation until its **last use**, not until the end of the lexical scope.

```rust
let mut v = vec![1, 2, 3];
let first = &v[0];
println!("{first}");     // last use of `first`: the shared borrow ends here
v.push(4);               // OK under NLL
```

If you add `println!("{first}")` *after* the push, the borrow is live across the mutation, and you get E0502
(`broken/b05_first_then_push.rs`). Reordering, or copying the `i32` out (`let first = v[0];`, which is `Copy`), fixes
it. Remember that the borrow checker reasons about the **control-flow graph**: a borrow is live at a point if some
path from that point reaches a use.

### 3.7 Reborrowing: `&mut *x`

`&mut T` isn't `Copy`, so how can you pass `v: &mut Vec<i32>` to two functions in a row?

```rust
fn add(v: &mut Vec<i32>) { v.push(1); }
fn twice(v: &mut Vec<i32>) {
    add(v);      // compiler inserts: add(&mut *v)   <- an implicit REBORROW
    add(v);      // v is usable again because the reborrow ended
}
```

`&mut *v` creates a new, **shorter-lived** exclusive reference derived from `v`. While the reborrow lives, `v`
itself is frozen. When the reborrow dies, `v` is usable again. It's a stack of exclusive permissions:

```text
v  ----------------------------[frozen]---------------------->
          r = &mut *v  ----[uses]----x (dies at last use)
```

```rust
let r = &mut *v; r.push(1); v.push(2);   // OK: r's last use precedes v's use
let r = &mut *v; v.push(2); r.push(1);   // E0499: r is still live when v is used
```

Implicit reborrows happen when the target type is *known* to be `&mut T` (function arguments, method receivers).
They don't happen when a generic parameter `T` is inferred as `&mut X`, and then the `&mut` is moved instead. If
you hit "use of moved value" on a `&mut`, write `&mut *x` explicitly. `ex15_raii_guards::Depth::nest` uses an
explicit reborrow to build nested guards.

### 3.8 Two-phase borrows

```rust
let mut v = vec![1, 2];
v.push(v.len());   // compiles! (v == [1, 2, 2])
```

Desugared, that's `Vec::push(&mut v, Vec::len(&v))`: a `&mut v` taken *before* a `&v`. That should be E0502. The
compiler instead treats autoref'd `&mut` receivers in two phases: first *reserved* (it acts like a shared borrow,
so other reads are fine), then *activated* when the call actually happens. This only covers reads in the
arguments. `v.push(v.pop().unwrap())` still fails with E0499, because `pop` needs a second `&mut`.

### 3.9 Borrowing in function signatures: choose the weakest capability

| You need to... | Parameter type | Example |
|---|---|---|
| read | `&T`, `&str`, `&[T]` | `fn count_vowels(s: &str) -> usize` |
| modify in place | `&mut T`, `&mut [T]`, `&mut String` | `fn double_all(xs: &mut [i32])` |
| keep it / transform and hand back / destroy | `T` | `fn into_shouted(s: String) -> String` |

Taking `T` when you only read forces callers to clone or give up their value. Taking `&mut` when you only read
locks callers out unnecessarily. The output-parameter pattern (`fn push_greeting(buf: &mut String, ..)`) lets the
caller reuse one allocation across many calls, which is a real performance tool. `ex02` and `ex14` drill this.

**Elision preview** (module 07 goes deep): if a function has exactly one reference input, an output reference is
assumed to borrow from it. `fn first_word(s: &str) -> &str` means "the result points into `s`." For `&self`
methods, outputs borrow from `self`.

**Named lifetimes, just enough to read them.** When elision can't decide, or when a *struct* holds a reference,
you write the link by hand with a lifetime parameter such as `'a`. It is a name for "some region of code during
which the borrowed data is alive", and it adds no runtime cost.

```rust
pub struct Token<'a> {          // a Token may not outlive the text it points into
    pub text: &'a str,
    pub offset: usize,
}

// Two reference inputs, so elision can't pick one: the result borrows from `src`, not `sep`.
pub fn first_field<'a>(src: &'a str, sep: &str) -> &'a str {
    src.split(sep).next().unwrap_or(src)
}
```

Read `Token<'a>` as "a Token borrowed from something that lives for `'a`". The borrow checker then makes sure no
`Token` is used after its source text is dropped or mutated. `ex01`, `ex17` and the project use exactly this much.
Module 07 covers variance, bounds like `T: 'a`, and `'static` properly.

### 3.10 Slices: fat pointers

A slice `[T]` is a contiguous run of `T` whose length is known only at runtime. It's *unsized*, so you always
handle it behind a pointer: `&[T]`, `&mut [T]`, `Box<[T]>`. That pointer is **fat**: two words, address + length.

```text
let v: Vec<i32> = vec![10, 20, 30, 40, 50];
let s: &[i32]   = &v[1..4];

  v (Vec, 24 B)                         heap
  +-----+-----+-----+                   +----+----+----+----+----+
  | ptr | cap | len |  ---------------> | 10 | 20 | 30 | 40 | 50 |
  +-----+-----+-----+                   +----+----+----+----+----+
                                               ^
  s (&[i32], 16 B)                             |
  +------------+-------+                       |
  | ptr -------|-------|-----------------------'
  | len = 3    |
  +------------+
```

Sub-slicing `&s[a..b]` is O(1): it does a bounds check and makes a new (ptr+a, b-a) pair. Nothing is copied.
That's why slice-based algorithms are fast and allocation-free. `&str` is exactly the same thing over UTF-8 bytes:
`&str` is `&[u8]` with the invariant "these bytes are valid UTF-8."

Because `&[T]` doesn't care where the elements live, one function taking `&[T]` accepts a `Vec<T>`, an array
`[T; N]`, a `Box<[T]>` or a sub-slice. `&Vec<T>` auto-derefs (*deref coercion*) to `&[T]`.

### 3.11 `String` vs `&str` vs `&String`

```text
String        owned, growable, heap UTF-8 buffer          24 B: ptr, cap, len
&str          borrowed view into UTF-8 bytes anywhere     16 B: ptr, len    (fat)
&String       pointer to a String (which points to heap)   8 B: one more indirection
&'static str  string literal, bytes baked into the binary 16 B
Box<str>      owned, fixed-size, no capacity              16 B: ptr, len
```

- Parameters: take **`&str`**, never `&String` (`clippy::ptr_arg`). `&str` accepts literals, `&String` (via deref
  coercion), sub-slices, and anything that derefs to `str`. `&String` costs a double indirection and accepts less.
- Struct fields that own text: `String`. Return values you computed: `String`. Return values that are pieces of an
  input: `&str` (zero-copy, as in `ex03`, `ex04` and `ex17`).
- Same pattern for collections: take `&[T]`, not `&Vec<T>` (`clippy::ptr_arg` again).

### 3.12 String internals: UTF-8 and why `s[i]` doesn't exist

`String` is literally `struct String { vec: Vec<u8> }` (`library/alloc/src/string.rs`), plus the invariant that the
bytes are valid UTF-8. UTF-8 is variable-width: ASCII takes 1 byte, `é` takes 2, most CJK characters take 3, and
emoji take 4.

```text
"héllo🦀"   len() = 10 bytes,  chars().count() = 6

byte:  0    1    2    3    4    5    6    7    8    9
      [h ] [c3 a9 ] [l ] [l ] [o ] [f0 9f a6 80        ]
       h      é      l    l    o          🦀
char_indices(): (0,'h') (1,'é') (3,'l') (4,'l') (5,'o') (6,'🦀')
```

So `s[1]` is ambiguous (byte? char? grapheme?) and can't be O(1) for chars. Rust refuses to compile it:

```text
error[E0277]: the type `str` cannot be indexed by `{integer}`
    = note: you can use `.chars().nth()` or `.bytes().nth()`
```

Range indexing `&s[a..b]` works in **byte** offsets and **panics** if `a` or `b` isn't on a char boundary
(`&"héllo"[0..2]` panics, because byte 2 is inside `é`). Use these tools:

| Need | Tool | Cost |
|---|---|---|
| bytes | `s.as_bytes()`, `s.bytes()` | O(1) / O(n) |
| Unicode scalar values | `s.chars()`, `.rev()` | O(n) decode |
| chars with byte offsets | `s.char_indices()` | lets you slice safely |
| safe slicing | `s.get(a..b)` returns `Option<&str>` | no panic |
| boundary test | `s.is_char_boundary(i)` | O(1) |
| validate bytes | `std::str::from_utf8(&bytes)` | O(n), returns `Result` |

A `char` is a 4-byte Unicode scalar value, not a "character" as a user perceives one. `"é"` may also be written as
`e` + combining accent, which is 2 chars. Grapheme clusters need a crate (`unicode-segmentation`). Within this
module, "palindrome on chars" means on `char`s.

ASCII fast paths are both legitimate and fast: if you split only at ASCII bytes (< 0x80), you are always on a char
boundary, because in UTF-8 every byte of a multi-byte char is >= 0x80. `ex03` and `ex17` rely on this.

### 3.13 Moving out of places you only borrow: `take`, `replace`, `swap`

You can't move out of a `&mut` place, because that would leave a hole the owner later reads or drops:

```rust,compile_fail
fn take_name(slot: &mut Slot) -> String { slot.name }   // E0507: cannot move out of `slot.name`
```

The fix is to **leave something valid behind**:

```rust
use std::mem;
let name    = mem::take(&mut slot.name);              // leaves String::default() (no allocation)
let pending = slot.pending.take();                    // Option::take leaves None
let old     = mem::replace(&mut slot.name, new_name); // leaves the value you supply
mem::swap(&mut a, &mut b);                            // exchanges two places
let third   = v.swap_remove(2);                       // O(1), order not kept; v.remove(2) is O(n)
```

All three `mem` functions are tiny generic functions built on raw-pointer reads and writes (`ptr::read` /
`ptr::write`, and a non-overlapping pointer swap for `mem::swap`; see `library/core/src/mem/mod.rs`): they move 24 bytes around for a `String` and never touch the heap. They are the
standard tool for state machines on `&mut self`:

```rust
// Transition Connecting{host} -> Connected{host, bytes: 0} WITHOUT cloning host:
self.state = match mem::replace(&mut self.state, State::Idle) {
    State::Connecting { host } => State::Connected { host, bytes: 0 },
    other => other,
};
```

Clippy: `clippy::mem_replace_with_default` (use `mem::take`) and `clippy::mem_replace_option_with_none` (use
`.take()`). `ex13` is entirely this.

### 3.14 Partial moves

You can move one field out of a struct you own. The struct becomes *partially moved*: you can still use the
other fields, but not the whole.

```rust
let title = doc.title;          // moves the field out
println!("{}", doc.body);       // OK: other field still owned
word_count(&doc);               // E0382: borrow of partially moved value: `doc`
```

Fixes: borrow the field (`&doc.title`), move it out last, or destructure everything at once:
`let Doc { title, body } = doc;`. You can't partially move out of a type that implements `Drop`
(E0509), because its destructor needs the whole value.

### 3.15 Closures capturing (preview; module 05)

A closure captures each variable in the *least* powerful way its body needs: by `&`, by `&mut`, or by value.
Edition 2021+ captures **disjoint fields** precisely (`|| self.a += 1` captures only `self.a`). A closure that mutates
`count` holds `&mut count` for as long as the closure is alive, so reading `count` between calls conflicts
(`broken/b12`). `move` closures take ownership of what they capture, which is needed for threads (module 09).

### 3.16 Returning references

You can return a reference only to something that outlives the call: data reachable from an input reference, or
`'static` data. You can't return one to a local:

```rust,compile_fail
fn make_greeting(name: &str) -> &str { let s = format!("hello, {name}"); &s }   // E0515
```

The local `s` is freed at the `}`. The fix is almost always **return the owned value** (`-> String`). That isn't a
performance sin: returning a `String` moves 24 bytes, and the buffer is not copied. Related errors: E0597 (the owner
dies while a borrow is still in use, `broken/b10`) and E0716 (a temporary dies at the end of the statement while you
still hold a reference into it, `broken/b11`; fix by binding the temporary to a `let`).

---

## 4. Under the hood

**Sizes on a 64-bit target** (verified with `std::mem::size_of` on rustc 1.100):

```text
String            24     Vec<u8>         24     Box<str>         16
&str              16     &[u8]           16     &mut [i32]       16
&String            8     &T (T: Sized)    8     char              4
Option<&str>      16     Option<String>  24     Option<Box<i32>>  8   <- niche optimization
```

`Option<&T>`, `Option<Box<T>>` and `Option<String>` cost nothing extra: references and `Box` are never null, and a
`String`'s pointer is never null, so `None` is stored as "null pointer" (a *niche*). Module 11 covers layout.

**`Vec`/`String` growth.** Pushing past capacity reallocates. On current std a `String` grows `0 -> 8 -> 16 -> 32 ...`
(the minimum non-zero capacity is 8 for 1-byte elements, then it doubles). That's amortized O(1), but each
reallocation may move the buffer, which is exactly why a live `&v[0]` across a `push` is forbidden. When you know the
size up front, use `with_capacity`.

**`split_at_mut`** (`library/core/src/slice/mod.rs`) is the canonical "safe API over unsafe code": it checks
`mid <= len` and then builds two non-overlapping `&mut [T]` from raw pointers. The borrow checker can't see that
`v[0]` and `v[last]` are disjoint (indices are runtime values), so the library proves it once and hands you two
provably separate views. Related helpers: `split_first_mut`, `split_last_mut`, `chunks_mut`, `swap`, and
`get_disjoint_mut([i, j])` (stable since 1.86), which returns `Result<[&mut T; 2], _>`.

**What a borrow costs at runtime: nothing.** `&T` and `&mut T` compile to plain pointers. All the checking happens in
the MIR borrow checker (`rustc_borrowck`) and leaves no runtime trace. Drop is also static, except for the drop
flags in conditional-move cases.

**Moves of large values** are memcpys that LLVM usually elides. Passing a `[u8; 4096]` by value is a 4 KiB copy
semantically, so pass `&[u8; 4096]` or `&[u8]` when you only read it.

---

## 5. Idiomatic Rust: do / don't

| Don't | Do | Lint |
|---|---|---|
| `fn f(s: &String)` | `fn f(s: &str)` | `clippy::ptr_arg` |
| `fn f(v: &Vec<T>)` | `fn f(v: &[T])` | `clippy::ptr_arg` |
| `fn f(s: String)` that only reads | `fn f(s: &str)` | `clippy::needless_pass_by_value` (pedantic) |
| `mem::replace(&mut x, String::new())` | `mem::take(&mut x)` | `clippy::mem_replace_with_default` |
| `mem::replace(&mut opt, None)` | `opt.take()` | `clippy::mem_replace_option_with_none` |
| `let t = *a; *a = *b; *b = t;` | `mem::swap(a, b)` | `clippy::manual_swap` |
| `takes_str(&s.to_string())` | `takes_str(s)` | `clippy::unnecessary_to_owned` |
| `x.clone()` where `x: i32` | `x` | `clippy::clone_on_copy` |
| `let y = x.clone();` where `x` is never used again | `let y = x;` | `clippy::redundant_clone` (nursery) |
| `*a = b.clone();` | `a.clone_from(&b);` (reuses `a`'s buffer) | `clippy::assigning_clones` (pedantic) |
| `s.chars().nth(i)` in a loop | iterate once with `char_indices` | (O(n^2) otherwise) |

**API guidelines** (rust-lang.github.io/api-guidelines). Conversions follow `as_` (cheap borrow), `to_` (expensive,
usually allocates) and `into_` (consumes self) naming (C-CONV). Constructors that store a string take
`impl Into<String>` so callers can pass a literal or move a `String` in without a copy (`ex14`). Consuming builder
methods take `self` and return `Self`, marked `#[must_use]`.

### The "clone to appease the borrow checker" smell

`.clone()` added only to silence an error is a smell. Sometimes it's correct (you really need two independent
copies), but usually there's a better structure (`ex16`):

1. **Restructure into phases.** Compute what you need with shared borrows, let them end, then mutate. (`b13`: copy the
   total out, or borrow the fields `self.items` and `self.total` separately instead of calling two `&self` / `&mut self`
   methods.)
2. **Use indices instead of references.** Find the *index* of the best player, then `players[idx].rank += 1`. Indices
   are `Copy` and hold no borrow.
3. **Split the borrow.** Use `split_at_mut`, `get_disjoint_mut`, or destructure a struct into its fields (the borrow
   checker tracks fields of a local struct separately, but not through method calls).
4. **Shrink the scope.** Put the borrow in an inner `{ }` block or a helper so it ends before the mutation.
5. **Return borrows, not copies.** `-> Option<&str>` instead of `-> Option<String>`.
6. **Copy the small thing out.** `let n = v.len();` or `let first = v[0];` (for `Copy` elements) instead of holding a
   reference.
7. **Take ownership on purpose.** `mem::take`, `Option::take`, `swap_remove`, `drain`, `retain`.

If none of these work, the problem may be a genuinely shared-ownership design. That's what `Rc`, `Arc` and interior
mutability are for (module 08), and it's still not `clone()` sprinkled everywhere.

---

## 6. Performance notes

- **Moves are cheap and constant-size.** Moving a `Vec` with 1 GB of data copies 24 bytes. Returning owned values is
  fine.
- **Borrowing is free.** Prefer `&str` / `&[T]` APIs. One `&[T]` function serves every container with no
  monomorphization bloat.
- **Clones are real work**: an allocation plus a memcpy of the whole buffer. A hidden `clone()` in a hot loop is one of
  the most common Rust performance bugs. `cargo clippy -- -W clippy::redundant_clone -W clippy::needless_pass_by_value`
  finds many of them.
- **Zero-copy parsing** (`ex17`): tokens as `&'a str` into the source means no allocation per token. That's how
  `serde_json` borrowed deserialization and most fast parsers work.
- **In-place slice algorithms** (`ex08` to `ex11`) are allocation-free and cache-friendly. `slice::rotate_left`,
  `Vec::dedup`, `Vec::retain` and `sort_unstable` are the std versions. Prefer them in production. Implement them by
  hand here for muscle memory.
- **`to_lowercase()` allocates.** `eq_ignore_ascii_case` and `make_ascii_lowercase` don't. Prefer ASCII-specific
  methods when the input is known to be ASCII (protocols, identifiers).
- **Bounds checks**: indexing `xs[i]` checks bounds. Iterators, `split_at`, and slicing once up front let LLVM drop
  checks in loops. Module 13 shows how to confirm with `cargo asm` / godbolt.
- **Measure.** In tests you can detect hidden allocations by comparing `as_ptr()` before and after (as `ex02`, `ex13`
  and `ex16` do). Module 13 introduces counting allocators and benchmarks.

---

## 7. Common compiler errors (all reproduced in `broken/`)

| Code | Message (abridged) | Typical cause | Fix | File |
|---|---|---|---|---|
| E0382 | use of moved value | used after move into fn / `let` / loop | borrow (`&x`), restructure, or `clone` deliberately | b01, b02, b14 |
| E0499 | cannot borrow as mutable more than once | two `&mut` into the same place | `swap`, `split_at_mut`, `get_disjoint_mut`, sequence the borrows | b03 |
| E0502 | cannot borrow as mutable because also borrowed as immutable | mutate while a shared borrow is live (iterator invalidation) | end the borrow first (NLL), use indices, collect then mutate | b04, b05, b12, b13 |
| E0505 | cannot move out because it is borrowed | move while a reference is still used later | use the reference before the move, or compute values first | b06 |
| E0506 | cannot assign because it is borrowed | overwrite while borrowed | `mem::replace` to get the old value out first | b07 |
| E0507 | cannot move out of ... behind a reference / index | moving a field out of `&mut` / `v[i]` | `mem::take`, `Option::take`, `mem::replace`, `swap_remove` | b08 |
| E0515 | cannot return reference to local variable | returning `&local` | return the owned value | b09 |
| E0597 | does not live long enough | owner dies before the borrow's last use | move the owner to an outer scope | b10 |
| E0716 | temporary value dropped while borrowed | borrowing into a temporary | bind the temporary with `let` | b11 |

Workflow for any borrow error: (1) read the labels in the error. Rustc marks where the borrow starts, where the
conflict happens, and where the borrow is used later. (2) Ask "which borrow is still alive, and why?" (3) Pick a
structural fix from 5 before reaching for `clone`. `rustc --explain E0502` gives a longer write-up of any code.

The fixed versions of every broken file, with explanations and tests, are in
`solutions/src/broken_fixed/mod.rs`. Try each one yourself first.

---

## 8. Day-by-day plan (8 days, 1.5–3 h/day)

Drills are in `drills.md` (D1–D12). "Review" means re-doing earlier modules' drills from a blank file.

| Day | Read (30–45m) | Exercises (45–60m) | Drills (15–30m) | Extra |
|---|---|---|---|---|
| 1 | 1–2, 3.1–3.3 (moves, Copy/Clone, Drop) | ex01 (predict drop order: predict *before* running), ex02 | D1, D2 | broken b01, b02, b14. Review: module 01 drills |
| 2 | 3.4–3.6 (borrows, aliasing XOR mutability, NLL) | ex03, ex04 | D3, D4 + D1 (day-3 repeat of day 1) | broken b04, b05, b06, b07 |
| 3 | 3.7–3.9 (reborrow, two-phase, signatures) | ex05, ex06 | D5 + D2 | broken b03, b12, b13. Review: module 00 drills |
| 4 | 3.10–3.12 (slices, String/&str, UTF-8) | ex07, ex08 | D6, D7 + D3, D4 | project milestone 1 |
| 5 | 4 (under the hood) | ex09, ex10 | D8 + D5 | broken b09, b10, b11. Project milestone 2 |
| 6 | 3.13–3.16 (take/replace/swap, partial moves, returns) | ex11, ex12, ex13 | D9, D10 + D6, D7 | broken b08. Review: module 01 drills |
| 7 | 5, 6 (idioms, clone smell, performance) | ex14, ex15, ex16 | D11 + D1, D2 (day-7 repeats) + D8 | project milestone 3 |
| 8 | 7, 9 (errors table, self-check) | ex17 (tokenizer) | D12 + D9, D10 | project milestone 4, then review all `broken/` from memory |

Spaced repetition continues after this module. Repeat D1–D12 on days 14 and 30 relative to when you first did them,
interleaved with module 03+ work (the schedule is in `drills.md`). If a day runs long, cut project time, not drills.

---

## 9. Self-check questions

1. What exactly happens in memory on `let b = a;` when `a: String`? And when `a: i32`?
   <details><summary>Answer</summary>Both are a bitwise copy of the stack value (24 bytes for String: ptr, cap, len; 4 bytes for i32). For String the compiler then marks `a` as moved: any use is a compile error, and `a`'s destructor won't run. The heap buffer isn't touched. For i32, which is `Copy`, `a` stays fully usable.</details>

2. Why can't a type be both `Copy` and `Drop`?
   <details><summary>Answer</summary>Copy means implicit bitwise duplication with no hook, so every copy would be an independent owner and would run the destructor: double free or double release. The compiler rejects `impl Copy` for types with `Drop` (E0184).</details>

3. In `{ let a = N("a"); let a = N("a2"); let _ = N("t"); let _b = N("b"); }`, what's the drop order?
   <details><summary>Answer</summary>`t` first (at its `;`, because `_` doesn't bind), then at scope end in reverse declaration order: `b`, `a2`, `a`. Shadowing doesn't drop the first `a`.</details>

4. Why is `v.push(v.len())` accepted but `v.push(v.pop().unwrap())` rejected?
   <details><summary>Answer</summary>Two-phase borrows: the autoref'd `&mut v` for `push` is only reserved while the arguments are evaluated, and it acts like a shared borrow then, so the shared borrow for `len()` is allowed. `pop()` needs another `&mut v`, which conflicts even with a reserved mutable borrow (E0499).</details>

5. What's the difference between `&String` and `&str` in memory, and which should a parameter use?
   <details><summary>Answer</summary>`&String` is a thin 8-byte pointer to the String struct (which points to the heap). `&str` is a 16-byte fat pointer (ptr, len) directly to the bytes. Parameters should take `&str`: it accepts more inputs (literals, sub-slices, `&String` via deref coercion) and avoids a double indirection. Clippy: `ptr_arg`.</details>

6. Why does `&"héllo"[0..2]` panic, and how do you safely take the first 2 *chars*?
   <details><summary>Answer</summary>Byte offset 2 falls inside the 2-byte encoding of `é` (bytes 1..3), so it isn't a char boundary. Safe version: `match s.char_indices().nth(2) { Some((i, _)) => &s[..i], None => s }`. Or use `s.get(0..2)`, which returns `None` instead of panicking.</details>

7. A function has `slot: &mut Option<String>` and must return the String inside. Why doesn't `*slot` work, and what's the idiom?
   <details><summary>Answer</summary>Moving out of a borrowed place would leave the owner holding a moved-from value it will later read or drop (E0507). `slot.take()` moves the value out and leaves `None` behind. In general use `mem::take` (leaves Default) or `mem::replace` (leaves a value you choose).</details>

8. What does the compiler insert when you call `add(v)` twice with `v: &mut Vec<i32>`?
   <details><summary>Answer</summary>An implicit reborrow, `add(&mut *v)`, each time. It creates a fresh, shorter-lived `&mut` and leaves `v` itself unmoved. `v` is frozen while the reborrow lives and usable again afterwards.</details>

9. Why does Rust drop locals in reverse declaration order?
   <details><summary>Answer</summary>Later locals can borrow from or depend on earlier ones. Destroying in reverse guarantees a borrower or dependent dies before what it depends on, just like stack unwinding.</details>

10. Give three structural alternatives to cloning when you need to read one element of a `Vec` and mutate another.
    <details><summary>Answer</summary>(a) `split_at_mut` or `get_disjoint_mut([i, j])` for two disjoint mutable borrows. (b) Copy the needed small value out first (`let len = v[i].len();`), then mutate `v[j]`. (c) Work with indices and sequence the operations so each borrow ends before the next begins. If the read value must be appended (e.g. a string), split the borrow and use `push_str(&left[i])`.</details>

11. What do E0597 and E0716 have in common, and how do they differ?
    <details><summary>Answer</summary>In both, a value is destroyed while a borrow of it is still needed. E0597 is about a named variable whose scope ends too early. E0716 is about an unnamed temporary (like `raw.to_lowercase()`) that's freed at the end of the statement. Fixes: move the owner to an outer scope (E0597), or bind the temporary with `let` (E0716).</details>

12. How does a `&mut T` enable optimizations that C can't do by default?
    <details><summary>Answer</summary>A `&mut T` is guaranteed unaliased, so rustc emits `noalias` for it. LLVM can then cache values in registers across writes through other pointers, reorder memory operations and vectorize. C needs the `restrict` qualifier, which isn't checked.</details>

13. When is `Option<String>` bigger than `String`?
    <details><summary>Answer</summary>Never on current rustc: both are 24 bytes. The String's internal pointer is non-null, so `None` uses the null niche.</details>

---

## 10. Further reading

- *The Rust Programming Language* ("The Book"), chapter 4 "Understanding Ownership" (4.1 ownership, 4.2 references
  and borrowing, 4.3 the slice type), and chapter 8.2 "Storing UTF-8 Encoded Text with Strings".
- *The Rust Reference*: "Destructors" (drop scopes, temporaries, drop order) and "Temporary lifetime extension".
- *The Rustonomicon*: "Ownership and Lifetimes", "Aliasing", "Drop Flags".
- std docs: `std::mem::{take, replace, swap, drop, forget}`, `slice::split_at_mut`, `slice::get_disjoint_mut`,
  `str::char_indices`, `str::is_char_boundary`, `String` ("UTF-8" and "Representation" sections).
- *Rust for Rustaceans* (Jon Gjengset), chapter 1 "Foundations" (memory, ownership, borrowing, lifetimes).
- Crust of Rust (Jon Gjengset, YouTube): "Lifetime Annotations" (a preview of module 07).
- Niko Matsakis' blog posts on NLL and two-phase borrows (smallcultfollowing.com/babysteps), and RFC 2094 (NLL).
- *Programming Rust* (Blandy, Orendorff, Tindall), chapters 4 "Ownership and Moves" and 5 "References".
