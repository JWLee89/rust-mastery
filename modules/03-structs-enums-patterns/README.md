# Module 03 — Structs, Enums, Pattern Matching, Option & Result

> Prerequisites: Modules 00–02 (you should be fluent with ownership, borrowing, `&str` vs `String`, and slices).
> Time: **8 days** at 1.5–3 h/day. Exercises: `cargo test -p m03-exercises exNN`.

## 1. Why this matters

Every system you will ever build by hand — a tokenizer, an HTTP server, a database page cache, a game loop — is a set of **data shapes** plus **transitions between them**. In Rust, structs describe "this AND that", enums describe "this OR that", and `match` makes the compiler check that you handled every case. Together with `Option` (maybe-a-value) and `Result` (value-or-error), these are the tools you use to *design* programs: when the types are right, whole classes of bugs (null dereferences, forgotten error cases, "impossible" states that happen anyway at 3 a.m.) cannot be written at all. Elite Rust engineers spend most of their design time here, in the types, and comparatively little time debugging. This module teaches you to think in algebraic data types, to read and write patterns fluently, and to know what all of it costs in memory.

## 2. Mental model / intuition first

### Structs are AND, enums are OR

```text
struct Point { x: f64, y: f64 }          "a Point is an x AND a y"
                                          possible values = |f64| × |f64|   (product type)

enum Shape {                              "a Shape is a Circle OR a Rect OR a Point"
    Circle { r: f64 },                    possible values = |f64| + |f64|² + 1   (sum type)
    Rect { w: f64, h: f64 },
    Point,
}
```

That is why enums with data are called **sum types** and structs **product types**; combine them freely and you have **algebraic data types (ADTs)**. The arithmetic is a real design tool: count the values your type can hold, count the values that are *legal* in your domain, and try to make the two numbers equal.

```text
// 2 bools + 2 Options = 2 × 2 × (1+N) × (1+M) states, most of them nonsense:
struct Conn { connected: bool, authenticated: bool, session: Option<Id>, error: Option<String> }

// exactly the legal states:
enum Conn { Disconnected, Connected, Authenticated { session: Id }, Failed { error: String } }
```

### A `match` is a sorting machine

Picture the value falling through a series of shaped holes (patterns), top to bottom. The first hole it fits wins, and parts of the value that land in named slots become variables. The compiler checks, *at compile time*, that every possible value fits some hole (exhaustiveness) and warns you about holes nothing can reach (unreachable patterns).

### What an enum looks like in memory

An enum value is a **tag** (the discriminant: which variant is this?) plus enough space for the **largest** variant's fields. All variants share the same bytes, like a C union with a label.

```text
enum Shape { Circle { r: f64 }, Rect { w: f64, h: f64 }, Tri { a: f64, b: f64, c: f64 } }
size_of::<Shape>() == 32

            0       8       16      24      32
Circle      [tag=0 ][ r    ][ ...unused...  ]
Rect        [tag=1 ][ w    ][ h    ][unused ]
Tri         [tag=2 ][ a    ][ b    ][ c     ]
             ^ the tag needs 1 byte, but f64 alignment (8) pads it to 8
```

Sometimes the tag costs **zero** bytes. A reference `&T` can never be null, so `Option<&T>` stores `None` as the all-zero bit pattern — the "null pointer" the type system otherwise forbids. This is the **niche optimization**, and it is why `Option<&T>` is literally as cheap as a nullable C pointer while being impossible to dereference without checking.

```text
Option<&u8>  (8 bytes, same as &u8)
  Some(r) -> [ address of the u8 (never 0) ]
  None    -> [ 0x0000000000000000          ]
```

## 3. Core concepts

### 3.1 Structs: named, tuple, unit

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {          // named-field struct
    pub x: f64,
    pub y: f64,
}

pub struct Meters(pub f64); // tuple struct; a one-field tuple struct is a "newtype"
pub struct Marker;          // unit struct: zero-sized, carries only its type

fn demo() {
    let x = 1.0;
    let p = Point { x, y: 2.0 };   // field init shorthand: `x` means `x: x`
    let Point { x: px, y: py } = p; // destructuring is a pattern too
    let m = Meters(3.5);
    let inner = m.0;               // tuple fields are .0, .1, ...
    let _ = (px, py, inner, Marker);
}
```

**What the compiler does.** A tuple struct's name is *also a function*: `Meters` has type `fn(f64) -> Meters`, so `values.map(Meters)` works. A unit struct's name is *also a constant* of that type. `Marker` has `size_of == 0` — it exists only at compile time (useful as a type-level tag, Module 12). Newtypes such as `Meters(f64)` have exactly the size and alignment of their field: zero runtime cost, but the compiler now refuses to add meters to feet (exercise 02).

Field **visibility** is per field: `pub struct` with private fields means outsiders cannot construct it with a literal and must go through your constructor — that is how you enforce invariants (`UserId::new(0)` returns `None`).

### 3.2 `impl` blocks, methods and the three receivers

```rust
#[derive(Debug, Default)]
pub struct Counter { count: u64, step: u64 }

impl Counter {
    pub const MAX: u64 = 1_000;                 // associated const

    pub fn new() -> Self { Self { count: 0, step: 1 } } // associated fn ("constructor")
    pub fn count(&self) -> u64 { self.count }           // read:     self: &Self
    pub fn tick(&mut self) { self.count += self.step }  // mutate:   self: &mut Self
    pub fn finish(self) -> u64 { self.count }           // consume:  self: Self
}
```

| receiver | sugar for | use when | caller after the call |
|---|---|---|---|
| `&self` | `self: &Self` | reading | still owns it, can keep using it |
| `&mut self` | `self: &mut Self` | mutating in place | still owns it |
| `self` | `self: Self` | converting / consuming (`into_*`, builders, state transitions) | value is moved (unless `Copy`) |

**Desugaring.** `c.tick()` is `Counter::tick(&mut c)`. The `.` operator performs **auto-referencing** (adds `&`/`&mut` to match the receiver) and **auto-dereferencing** (follows `&`, `Box`, etc. via `Deref`), which is why you never write `(&mut c).tick()`. There is no `this` magic: a method is an ordinary function whose first parameter is named `self`, and you can always call it in the fully-qualified form.

**Constructors.** Rust has no constructors in the language; `new` is a naming convention for an associated function. If `new()` takes no arguments, also implement `Default` (clippy: `new_without_default`). Prefer `#[derive(Default)]` when the defaults are the field types' defaults (clippy: `derivable_impls`); otherwise write `impl Default` by hand. For enums, `#[derive(Default)]` plus `#[default]` on a unit variant picks the default variant.

### 3.3 Struct update syntax

```rust
#[derive(Debug, Clone)]
pub struct Config { pub name: String, pub verbose: bool, pub retries: u32 }

impl Default for Config {
    fn default() -> Self { Self { name: "app".into(), verbose: false, retries: 3 } }
}

fn configs(base: Config) -> (Config, Config, bool) {
    let loud = Config { verbose: true, ..base.clone() }; // remaining fields from a clone
    let renamed = Config { name: "svc".into(), ..base }; // only verbose + retries taken:
    let still_ok = base.verbose;                         // both Copy, so `base` is intact
    let moved = Config { retries: 9, ..base };           // takes base.name (a String):
    // println!("{}", base.name);                        // E0382: base.name was moved
    let _ = (renamed, still_ok);
    (loud, moved, base.verbose)                          // Copy fields are still usable
}
```

`..base` is not a spread operator; it means "for each field I did not list, *move or copy* it out of `base`". If any non-`Copy` field is taken, `base` is partially moved afterward. It must come last, and `base` must be the same type. `Config { verbose: false, ..Default::default() }` is the idiomatic way to write configs that keep compiling when fields are added (broken/b09). Clippy's `field_reassign_with_default` flags the longhand `let mut c = Config::default(); c.verbose = true;`.

### 3.4 Derive basics

`#[derive(...)]` generates trait impls (traits are Module 06; for now treat them as capabilities):

| derive | gives you | requires every field to have it |
|---|---|---|
| `Debug` | `{:?}` / `{:#?}` formatting | yes |
| `Clone`, `Copy` | `.clone()`; implicit bitwise copy instead of move | `Copy` only if all fields are `Copy` (no `String`, `Vec`, `Box`) |
| `PartialEq`, `Eq` | `==`; `Eq` promises reflexivity (not for `f64`) | yes |
| `PartialOrd`, `Ord` | `<`, sorting; **lexicographic by field order** (enums: by variant order) | yes |
| `Hash` | usable as `HashMap` key | yes |
| `Default` | `T::default()` | yes (enums: mark a `#[default]` unit variant) |

Rule of thumb: derive `Debug` on everything; derive `Clone, PartialEq` when meaningful; derive `Copy` only for small, plain values (≤ ~16–24 bytes, no ownership) because `Copy` is a promise you cannot take back without breaking users.

### 3.5 Enums with data

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Quit,                         // unit variant
    Move { x: i32, y: i32 },      // struct-like variant
    Write(String),                // tuple-like variant
    ChangeColor(u8, u8, u8),
}

impl Message {
    pub fn describe(&self) -> String {
        match self {
            Message::Quit => "quit".to_string(),
            Message::Move { x, y: 0 } => format!("horizontal move to {x}"),
            Message::Move { x, y } => format!("move to ({x}, {y})"),
            Message::Write(text) => format!("text: {text}"),
            Message::ChangeColor(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        }
    }
}
```

Variant constructors work like the struct forms: `Message::Write` is a `fn(String) -> Message`. Variants are **not types** — you cannot write a function taking `Message::Move`. If you need that, extract a struct: `Move(MoveData)` (a common refactor when a variant grows).

`Option<T>` and `Result<T, E>` are *ordinary* enums from the standard library, imported by the prelude:

```rust
pub enum Option<T> { None, Some(T) }
pub enum Result<T, E> { Ok(T), Err(E) }
```

There is no null in safe Rust: "maybe absent" is `Option<T>`, and the type checker forces you to deal with `None` before you can touch the `T`.

### 3.6 `match` and exhaustiveness

`match` is an expression; all arms must have the same type. Exhaustiveness is checked against the type: for enums every variant, for `bool` both values, for integers *every value* (the compiler reasons about ranges), for `&str` you always need a fallback.

```rust
fn http_class(code: u16) -> &'static str {
    match code {
        100..=199 => "informational",
        200..=299 => "success",
        300..=399 => "redirect",
        400..=499 => "client error",
        500..=599 => "server error",
        0..=99 | 600.. => "invalid",   // without this arm: E0004, the compiler lists the gaps
    }
}
```

Forgetting a case is a hard error (broken/b01):

```text
error[E0004]: non-exhaustive patterns: `&Payment::Refunded { .. }` not covered
  --> broken/b01_non_exhaustive_match.rs:15:11
   |
15 |     match p {
   |           ^ pattern `&Payment::Refunded { .. }` not covered
```

**Wildcards trade safety for brevity.** A `_ =>` arm on your own enum means "and anything added in the future", which silences exactly the error you want when a colleague adds a variant. Prefer listing variants (or-patterns keep it short: `A | B | C => ...`). Clippy's `wildcard_enum_match_arm` (restriction) and `match_wildcard_for_single_variants` (pedantic) lint this. The opposite tool is `#[non_exhaustive]` on a *public* enum: downstream crates are then *forced* to write a wildcard, which lets you add variants without a breaking change (Module 14).

**What the compiler does.** A `match` on a field-less discriminant typically compiles to a jump table or a short chain of compares; on integers with ranges, to a decision tree of comparisons. You do not pay for patterns you do not write, and arms are tested in order only semantically — the optimizer is free to reorder tests when it can prove the result is the same.

### 3.7 Patterns: the full toolbox

Patterns appear in `let`, function parameters, `match`, `if let`, `while let`, `for`, and closures. Two kinds: **irrefutable** (always match: `let (a, b) = pair;`) and **refutable** (may fail: `Some(x)`). `let` and parameters require irrefutable patterns (E0005, broken/b04).

```rust
#[derive(Debug)]
enum Shape { Circle { r: f64 }, Rect { w: f64, h: f64 } }

fn tour(v: &[i32], s: &Shape, c: char, pair: (i32, i32)) {
    // literals, ranges (inclusive ..=, exclusive .., half-open a..), or-patterns
    let _kind = match c {
        'a' | 'e' | 'i' | 'o' | 'u' => "vowel",
        'a'..='z' => "consonant",
        '0'..='9' => "digit",
        _ => "other",
    };

    // destructuring nested structs/enums; `..` ignores remaining fields
    if let Shape::Rect { w, .. } = s {
        println!("width {w}");
    }

    // @ bindings: test a pattern AND keep the value
    match pair.0 {
        n @ 1..=9 => println!("small {n}"),
        n @ (10 | 20 | 30) => println!("round {n}"),
        n => println!("other {n}"),
    }

    // guards: arbitrary boolean conditions after the pattern
    match pair {
        (x, y) if x == y => println!("diagonal"),
        (x, _) if x < 0 => println!("left half"),
        _ => println!("elsewhere"),
    }

    // slice patterns: match on length and positions
    match v {
        [] => println!("empty"),
        [one] => println!("one: {one}"),
        [first, .., last] => println!("{first}..{last}"),
    }
    if let [head, tail @ ..] = v {
        println!("head {head}, {} more", tail.len()); // tail: &[i32]
    }
}
```

Notes that trip people up:

* An identifier in a pattern **binds a new variable**; it does not compare against an existing one. `match x { limit => ... }` matches everything and shadows `limit`. To compare against a value use a guard (`v if v == limit`) or a `const` (constants in patterns compare).
* Guards are not considered for exhaustiveness: `x if x > 0` and `x if x <= 0` still need a final catch-all.
* In an or-pattern every alternative must bind the same names with the same types: `Add(a, b) | Sub(a, b) => ...` is fine (exercise 14).
* `_` does not bind (and does not move); `_name` *does* bind (and moves!). `let _ = s;` leaves `s` usable; `let _s = s;` moves it.
* `matches!(value, pattern)` is a macro for `match value { pattern => true, _ => false }`, guards allowed: `matches!(c, 'a'..='z' | '_')`. Clippy: `match_like_matches_macro`.

### 3.8 Binding modes: `ref`, `ref mut`, and match ergonomics

Matching *moves* by default: `if let Some(s) = opt` moves the `String` out of `opt`. When you match through a **reference**, Rust uses *default binding modes* ("match ergonomics", RFC 2005):

> When a non-reference pattern meets a reference, the compiler dereferences it and switches the binding mode to `ref` (for `&`) or `ref mut` (for `&mut`). Bindings inside then become references.

```rust
fn modes(opt: &Option<String>, pair: &mut (u32, u32)) {
    if let Some(s) = opt { let _: &String = s; }  // s: &String (mode: ref)
    let (a, _) = pair;                             // a: &mut u32 (mode: ref mut)
    *a += 1;
    // pre-2018 spelling (clippy: needless_borrowed_reference):
    if let &Some(ref s) = opt { let _: &String = s; }
}
```

| scrutinee type | pattern | binding type |
|---|---|---|
| `Option<String>` | `Some(s)` | `String` (moves) |
| `&Option<String>` | `Some(s)` | `&String` |
| `&mut Option<String>` | `Some(s)` | `&mut String` |
| `&Option<&u8>` | `Some(x)` | `&&u8` (the inner `&u8` is a value; it is referenced) |
| `&&(u8,)` | `(x,)` | `&u8` (layers of references collapse to one) |

**Edition 2024 change.** Inside a pattern that is *already* implicitly borrowing, you may no longer write `ref`, `ref mut`, `mut` or `&` on bindings (broken/b05). This closed a nasty trap: in edition 2021, `let (mut a, _) = pair;` with `pair: &mut (u32, u32)` silently *reset* the mode to move, made `a` a copied `u32`, and `a += 1` modified nothing.

```text
error: cannot mutably bind by value within an implicitly-borrowing pattern
 --> b05.rs:8:10
  |
8 |     let (mut a, _) = pair;
  |          ^^^ `mut` binding modifier not allowed when implicitly borrowing
```

Idiom: match on references and let the binding mode do the work; write `ref` only when matching an *owned* value you must not move (`match owned { Some(ref s) => ... }`), and even then `match &owned` is usually clearer.

### 3.9 `if let`, `while let`, `let-else`, let chains

```rust
fn control_flow(
    stack: &mut Vec<Option<i32>>,
    user_age: Option<u32>,
    email: &Option<String>,
) -> Result<i32, String> {
    // if let: one interesting pattern, optional else (clippy: single_match)
    if let Some(Some(top)) = stack.last() {
        println!("top is {top}");
    }

    // while let: loop while the pattern matches
    let mut sum = 0;
    while let Some(Some(x)) = stack.pop() {
        sum += x;
    }

    // let-else: bind on success, MUST diverge otherwise (return/break/continue/panic)
    let Some(age) = user_age else {
        return Err("age unknown".to_string());
    };

    // let chains (stable since 1.88, edition 2024 only): && between lets and bools
    if age >= 18
        && let Some(e) = email
        && e.contains('@')
    {
        println!("adult with email {e}");
    }
    Ok(sum)
}
```

**Desugarings.**

```text
if let P = e { A } else { B }      ==>  match e { P => { A }, _ => { B } }
while let P = e { body }           ==>  loop { match e { P => { body }, _ => break } }
let P = e else { D };  rest        ==>  match e { P => { rest }, _ => { D } }   // D: type `!`
for x in iter { body }             ==>  let mut it = IntoIterator::into_iter(iter);
                                        while let Some(x) = it.next() { body }
```

Use **let-else** to keep the happy path flat when the failure branch does something specific (`return Err(..)`, `continue`). If the else branch is just `return None` in a function returning `Option`, use `?` instead (clippy: `question_mark`). Clippy's pedantic `manual_let_else` suggests let-else where you wrote a `match` that diverges in one arm. Edition 2024 also shortened the life of temporaries in an `if let` scrutinee: they are dropped *before* the `else` block runs, which fixes classic "lock still held in else" deadlocks (Module 09).

### 3.10 `Option` and `Result` combinators

Combinators are small methods that encode the common shapes of `match`. Learn the shape, and match ladders collapse into one readable line (exercises 11–12).

```text
match o { Some(x) => Some(f(x)), None => None }      ==  o.map(f)
match o { Some(x) => f(x),       None => None }      ==  o.and_then(f)      (f returns Option)
match o { Some(x) if p(&x) => Some(x), _ => None }   ==  o.filter(p)
match o { Some(x) => x,          None => d }         ==  o.unwrap_or(d)     (d eager!)
match o { Some(x) => x,          None => g() }       ==  o.unwrap_or_else(g)
match o { Some(x) => f(x),       None => d }         ==  o.map_or(d, f)
match o { Some(x) => Ok(x),      None => Err(e) }    ==  o.ok_or(e)  / ok_or_else(|| e)
match r { Ok(x) => Some(x),      Err(_) => None }    ==  r.ok()
match r { Ok(x) => Ok(x),        Err(e) => Err(f(e))}==  r.map_err(f)
match o { Some(x) => x,          None => return None}==  o?
```

The reference-adapters are what make combinators ergonomic without cloning:

| method | type change | why |
|---|---|---|
| `as_ref()` | `&Option<T>` → `Option<&T>` | inspect without moving |
| `as_mut()` | `&mut Option<T>` → `Option<&mut T>` | modify in place |
| `as_deref()` | `&Option<String>` → `Option<&str>` (any `T: Deref`) | the idiomatic accessor |
| `take()` | `&mut Option<T>` → `Option<T>`, leaves `None` | move out of a field behind `&mut` |
| `replace(v)` | `&mut Option<T>` → old `Option<T>`, stores `Some(v)` | swap in |
| `zip(other)` | `Option<A>, Option<B>` → `Option<(A, B)>` | both-or-nothing |
| `transpose()` | `Option<Result<T, E>>` ↔ `Result<Option<T>, E>` | optional field that may fail to parse |
| `is_some_and(p)` / `is_ok_and(p)` | → `bool` | test the inside |
| `copied()` / `cloned()` | `Option<&T>` → `Option<T>` | after a lookup returning a reference |

```rust
use std::num::ParseIntError;

fn port(raw: Option<&str>) -> Result<u16, String> {
    let s = raw.ok_or_else(|| "PORT not set".to_string())?;
    s.parse().map_err(|e| format!("bad PORT {s:?}: {e}"))
}

fn optional_limit(raw: Option<&str>) -> Result<Option<u32>, ParseIntError> {
    raw.map(str::parse::<u32>).transpose()   // None -> Ok(None); Some("x") -> Err(..)
}

fn display_name(nick: &Option<String>, full: &str) -> String {
    nick.as_deref().unwrap_or(full).to_string()
}
```

**`?` desugared.** In a function returning `Result<T, E>`, `expr?` is roughly

```text
match expr {
    Ok(v)  => v,
    Err(e) => return Err(From::from(e)),   // converts the error type!
}
```

and in a function returning `Option<T>`, `None => return None`. (Precisely, `?` goes through the unstable `Try` trait: `Try::branch` and `FromResidual`.) You cannot mix: `?` on an `Option` inside a `Result` function is E0277 — convert with `ok_or`/`ok_or_else` first (broken/b08). Module 04 builds on `From` conversions for error types.

**Eager vs lazy.** Arguments are evaluated before the call: `o.unwrap_or(expensive())` always runs `expensive()`. Use the `_else` variants when the fallback allocates or computes (clippy: `or_fun_call`, in the opt-in nursery group), and the plain variants for cheap constants (clippy warns the other way with `unnecessary_lazy_evaluations`).

**When not to use combinators.** If a closure grows past a line or two, needs early `return`/`break`/`continue`, or the logic is a genuine multi-way decision, a `match`/`if let` is clearer. Combinators are for plumbing, `match` is for decisions.

### 3.11 Making illegal states unrepresentable

The single most valuable design habit from this module. Steps:

1. List the states your thing can be in, and what data exists *in each*.
2. Make one enum variant per state, carrying exactly that data.
3. Make transitions functions from one state to the next. Invalid transitions either do not exist (no method) or return an error that hands the value back.

```rust
pub enum Order {
    Cart     { items: Vec<String> },
    Paid     { items: Vec<String>, paid_at: u64 },
    Shipped  { items: Vec<String>, paid_at: u64, tracking: String }, // always has tracking
    Cancelled{ items: Vec<String>, reason: String },
}
```

With this type, "shipped but no tracking number" and "cart with a payment timestamp" cannot be constructed — no runtime check, no unit test, no code review needed. Related: **parse, don't validate**: convert untrusted input into precise types once, at the boundary (`fn parse(&str) -> Result<Command, ParseError>`), so the rest of the program never re-checks strings (exercise 05). Newtypes with private fields and checked constructors (`Email::parse`, `NonZeroU32::new`) are the struct-level version of the same idea.

### 3.12 State machines with enums

Two idiomatic shapes:

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Light { Red { left: u32 }, Green { left: u32 }, Yellow { left: u32 }, Off }
#[derive(Debug, Clone, Copy)]
pub enum Event { Tick, PowerCut }

impl Light {
    // Shape 1: consume and return (pure, testable, great for Copy or small states)
    pub fn next(self, ev: Event) -> Light {
        match (self, ev) {
            (_, Event::PowerCut) => Light::Off,
            (Light::Red { left: 0 }, Event::Tick) => Light::Green { left: 25 },
            (Light::Red { left }, Event::Tick) => Light::Red { left: left - 1 },
            (Light::Green { left: 0 }, Event::Tick) => Light::Yellow { left: 5 },
            (Light::Green { left }, Event::Tick) => Light::Green { left: left - 1 },
            (Light::Yellow { left: 0 }, Event::Tick) => Light::Red { left: 30 },
            (Light::Yellow { left }, Event::Tick) => Light::Yellow { left: left - 1 },
            (Light::Off, Event::Tick) => Light::Off,
        }
    }
}

pub enum Conn { Idle, Busy { buf: Vec<u8> }, Closed }
pub struct Client { state: Conn }

impl Client {
    // Shape 2: state lives in a struct behind &mut self. Non-Copy states can't be
    // moved out of `&mut self`, so swap a placeholder in with mem::replace.
    pub fn close(&mut self) -> usize {
        let old = std::mem::replace(&mut self.state, Conn::Closed);
        match old {
            Conn::Busy { buf } => buf.len(), // owned buf: no clone
            Conn::Idle | Conn::Closed => 0,
        }
    }
}
```

Matching on the tuple `(state, event)` puts the whole transition table in one place, and exhaustiveness checking makes sure every (state, event) pair has been *decided*. `std::mem::take` is the same trick when the type implements `Default`.

## 4. Under the hood

### 4.1 Struct layout

By default (`repr(Rust)`) the compiler may **reorder fields** to minimize padding; `#[repr(C)]` keeps declaration order (needed for FFI, Module 11).

```text
struct P { a: u8, b: u32, c: u16 }

repr(Rust): size 8, align 4    [b b b b][c c][a][pad]
repr(C):    size 12, align 4   [a][pad pad pad][b b b b][c c][pad pad]
```

Size is always a multiple of alignment; alignment is the max of the fields'. Unit structs and `()` are zero-sized; a `Vec<()>` never allocates.

### 4.2 Enum layout and niches

The general rule: **size = tag + largest payload, rounded up to the alignment**. Measured on a 64-bit target (Rust 1.100):

| type | size | why |
|---|---|---|
| `Option<u8>` | 2 | no invalid `u8` values: separate tag |
| `Option<u32>` | 8 | tag padded to 4-byte alignment |
| `Option<u64>` / `Option<f64>` / `Option<usize>` | 16 | every bit pattern valid |
| `Option<bool>` | 1 | bool uses only 0 and 1; `None` = 2 |
| `Option<Option<bool>>` | 1 | 2 and 3 are both available |
| `Option<char>` | 4 | `char` stops at 0x10FFFF |
| `Option<&T>`, `Option<Box<T>>`, `Option<NonNull<T>>` | 8 | null is the niche |
| `Option<Option<&u8>>` | 16 | a pointer has only *one* niche value (null) |
| `Option<NonZeroU32>` | 4 | 0 is the niche |
| `Option<&str>` / `Option<Box<[u8]>>` | 16 | fat pointer, data pointer non-null |
| `Option<String>` / `Option<Vec<T>>` | 24 | non-null pointer, and capacity ≤ `isize::MAX` |
| `Result<u64, String>` | 24 | `Ok`'s u64 fits alongside String's niche |
| `Result<String, String>` | 32 | two full payloads: a real tag is needed |
| `enum { A(u8), B(u64) }` | 16 | 1-byte tag padded to 8 + 8 |
| `enum { Quit, Move{x:i32,y:i32}, Write(String) }` | 24 | other variants hide in String's niche |
| `std::cmp::Ordering` and `Option<Ordering>` | 1 | `Ordering` is -1/0/1; `None` takes another value |

Guarantees vs observations: the std docs *guarantee* the `Option<&T>`, `Option<Box<T>>`, `Option<NonZero*>`, `Option<NonNull<T>>` and `Option<fn()>` cases (see the "Representation" section of `std::option`). Everything else in the table is the current compiler's choice for `repr(Rust)` enums and may change; never rely on it for `unsafe` code. Exercise 13 makes you predict these before measuring.

Use **`#[repr(u8)]`** (or `u16`, `i32`, ...) on a field-less enum to fix its discriminant type and values: then `Opcode::Add as u8` is meaningful and stable. The reverse direction (`u8 → enum`) must be a `match` (or `TryFrom`): transmuting an invalid discriminant is undefined behaviour. `std::mem::discriminant(&v)` lets you compare variants while ignoring payloads.

### 4.3 Recursive enums need indirection

`enum Expr { Num(i64), Neg(Expr) }` would need `size = 8 + size`, which has no finite solution:

```text
error[E0072]: recursive type `Expr` has infinite size
 --> broken/b03_recursive_enum.rs:7:1
  |
7 | pub enum Expr {
  | ^^^^^^^^^^^^^
8 |     Num(i64),
9 |     Neg(Expr),
  |         ---- recursive without indirection
```

`Box<Expr>` is one 8-byte pointer, so the recursion goes through the heap. `Vec<Expr>` also works (exercise 15's `Value::Array(Vec<Value>)`) because a `Vec` is a fixed-size (ptr, cap, len) header. Exercise 14's `Expr` with `Num(i64)`, `Var(String)`, `Neg(Box<Expr>)`, `Add(Box<Expr>, Box<Expr>)`... is 24 bytes: the `Box` variants fit inside `String`'s niche space.

```text
Add(Box(Num 2), Box(Var "x"))

stack:  [ tag/niche | Box ptr ──┐ | Box ptr ──┐ ]
heap:                           ▼             ▼
                         [Num | 2 ]     [Var | String{ptr,cap,len} ] ─► "x"
```

Moving out of a box is special: `let inner: Expr = *boxed;` works (only `Box` allows moving out through `*`). In patterns you cannot (yet) see through a `Box` on stable Rust; match the box, then deref (`match *b { ... }` or call methods on it, which auto-deref).

### 4.4 Where to read the source

* `library/core/src/option.rs` — every `Option` method is a few lines of `match`; reading `map`, `and_then`, `take` (`mem::replace(self, None)`), `as_deref` is the best way to demystify combinators.
* `library/core/src/result.rs` — same for `Result`.
* `library/core/src/num/nonzero.rs` — how `NonZero` tells the compiler about its niche (internal attributes such as `rustc_layout_scalar_valid_range_start(1)` and `rustc_nonnull_optimization_guaranteed`).

## 5. Idiomatic Rust

| Don't | Do | Lint |
|---|---|---|
| `match o { Some(x) => Some(x + 1), None => None }` | `o.map(\|x\| x + 1)` | `manual_map` |
| `match o { Some(x) => x, None => return None }` | `o?` | `question_mark` |
| `match x { A => true, _ => false }` | `matches!(x, A)` | `match_like_matches_macro` |
| `match o { Some(x) => f(x), _ => {} }` | `if let Some(x) = o { f(x) }` | `single_match` |
| `if let Some(_) = o {` | `if o.is_some() {` | `redundant_pattern_matching` |
| `o.unwrap_or(String::from("x"))` / `.ok_or(format!(..))` | `unwrap_or_else(\|\| ..)` / `ok_or_else` | `or_fun_call` (nursery) |
| `o.as_ref().map(\|s\| s.as_str())` | `o.as_deref()` | `option_as_ref_deref` |
| `o.and_then(\|x\| Some(f(x)))` | `o.map(f)` | `bind_instead_of_map` |
| `fn f(x: &Option<String>)` in a public API | `fn f(x: Option<&str>)` | (API guideline) |
| `let mut c = Cfg::default(); c.a = 1;` | `Cfg { a: 1, ..Default::default() }` | `field_reassign_with_default` |
| `fn new() -> Self` without `Default` | add `impl Default` | `new_without_default` |
| huge variant next to tiny ones | box the payload: `Big(Box<BigData>)` | `large_enum_variant` |
| `_ =>` on your own enum | list variants / or-patterns | `wildcard_enum_match_arm` (restriction) |
| `Option<Option<T>>` field | a dedicated enum with named states | `option_option` (pedantic) |
| `bool` + `Option` combos for state | one enum | — |
| `.unwrap()` on input-derived values | `?`, `let-else`, or `expect("invariant: ...")` | `unwrap_used` (restriction) |

More guidance:

* **Returning references:** return `Option<&T>` (a borrowed maybe), not `&Option<T>`; the former hides your storage choice and composes with combinators.
* **Naming:** `as_*` cheap borrow-to-borrow, `to_*` expensive (allocates/copies), `into_*` consumes `self` (Rust API Guidelines, C-CONV). Enum variant names should not repeat the enum name (`Color::Red`, not `Color::RedColor`; clippy `enum_variant_names`).
* **`expect` messages** state the invariant that makes the panic impossible: `.expect("checked non-empty above")`, not `.expect("failed")`.
* **Prefer exhaustive matches on `(state, event)` tuples** for state machines; put global rules (e.g. "fault from any state") first.

## 6. Performance notes

* **Enums are values, not heap objects.** A `Vec<Shape>` stores shapes inline, contiguously — no per-element allocation, no pointer chasing (compare a `Vec<Box<dyn Shape>>`, Module 06). Every element is as big as the *largest* variant, so one 1 KiB variant makes the whole `Vec` 1 KiB per element. Box the rare big variant (`large_enum_variant`).
* **`Option<Box<T>>`, `Option<&T>`, `Option<NonZeroU32>` are free.** Use `NonZero*` for ids/handles that are never zero and you get `Option<Id>` at no cost — a trick used in arenas and ECS engines.
* **Combinators are zero-cost.** `map`/`and_then` are `#[inline]` generic functions; closures are monomorphized, and the optimizer produces the same code as the hand-written `match`. Pick whichever reads best.
* **`match` compiles to jump tables or compare trees.** Order arms for readability; for dense integer/enum matches the compiler builds a table anyway.
* **Avoid needless clones in patterns.** Matching `&self` gives you references; `take()`, `mem::replace` and `self`-consuming transitions move data instead of copying it. `match self.field.clone()` to "satisfy the borrow checker" is a smell — usually `match &self.field` was meant.
* **Accumulate into one buffer.** Recursive printers (exercise 15) should push into a single `&mut String` instead of returning and concatenating `String`s at every level: O(n) total work and one growing allocation instead of O(depth × n) copies.
* **Measure, don't guess:** `std::mem::size_of::<T>()` in a test; `cargo rustc --release -- --emit asm` (or <https://godbolt.org>) to see what a `match` became; `-Zprint-type-sizes` on nightly prints every type's layout.

## 7. Common compiler errors

| code | message (abridged) | cause | fix |
|---|---|---|---|
| E0004 | non-exhaustive patterns: `X` not covered | `match` misses a variant/value | add the arm (avoid `_` on own enums) — b01 |
| E0005 | refutable pattern in local binding | `let Some(x) = ...;` | `let ... else { .. }`, `if let`, `match` — b04 |
| E0507 | cannot move out of `self` ... behind a shared reference | `match *self { V(s) => ..}` binds by move | `match self` (bind by ref), or take `self` by value — b02 |
| E0382 | use of partially moved value | `if let Some(n) = user.nick` moved the field | match `&user.nick` or `.as_deref()` — b07 |
| E0072 | recursive type has infinite size | enum contains itself inline | `Box<Self>` / `Vec<Self>` — b03 |
| E0308 | `else` clause of `let...else` does not diverge | else block yields a value | `return`, `break`, `continue`, `panic!` — b06 |
| E0277 | the `?` operator can only be used on `Result`s, not `Option`s, in a function that returns `Result` | mixed `?` | `.ok_or(..)?` / `.ok_or_else(..)?` — b08 |
| E0063 | missing fields `a`, `b` in initializer | incomplete struct literal | list them or `..Default::default()` — b09 |
| E0532 / E0164 / E0769 / E0618 | expected tuple variant, found unit variant / struct variant written as tuple / call of a unit variant | pattern shape doesn't match declaration | `V`, `V(..)`, `V { .. }` — b10 |
| (2024) | cannot explicitly borrow / mutably bind by value within an implicitly-borrowing pattern | `ref`/`mut`/`&` inside match-ergonomics pattern | remove the modifier, or write the outer `&`/`&mut` explicitly — b05 |
| E0026 / E0027 | struct has no field named / pattern does not mention field | typo, or missing `..` | add `..` to ignore the rest |
| E0408 | variable not bound in all patterns | `A(x) \| B => ...` | bind the same names in every alternative |

The b07 diagnostic is a good example of reading compiler help critically:

```text
error[E0382]: use of partially moved value: `user`
13 |     let greet = if let Some(nick) = user.nickname {
   |                             ---- value partially moved here
18 |     (greet, user)
   |             ^^^^ value used here after partial move
help: borrow this binding in the pattern to avoid moving the value
13 |     let greet = if let Some(ref nick) = user.nickname {
```

The suggested `ref` works (the scrutinee is a place, not a reference, so it's allowed), but `if let Some(nick) = &user.nickname` says the same thing in the modern style.

## 8. Exercises

| # | file | ★ | topic |
|---|---|---|---|
| 01 | `ex01_structs_basics` | ★ | structs, `impl`, receivers, `new` + `Default` |
| 02 | `ex02_newtypes_and_update` | ★ | tuple/unit structs, newtypes, struct update |
| 03 | `ex03_shapes` | ★★ | shape area enum, exhaustive `match` |
| 04 | `ex04_traffic_light` | ★★ | traffic light state machine |
| 05 | `ex05_parse_commands` | ★★ | parse text commands into enums |
| 06 | `ex06_option_inventory` | ★★ | inventory with `Option` |
| 07 | `ex07_slice_patterns` | ★★ | slice patterns, byte signatures, routing |
| 08 | `ex08_pattern_toolbox` | ★★ | ranges, `@`, guards, nesting, `matches!` |
| 09 | `ex09_binding_modes` | ★★ | predict binding types; match ergonomics |
| 10 | `ex10_let_else_and_chains` | ★★ | let-else, while let, let chains |
| 11 | `ex11_combinators` | ★★ | `Option`/`Result` combinator vocabulary |
| 12 | `ex12_combinator_refactor` | ★★ | replace match ladders with combinators |
| 13 | `ex13_enum_layout` | ★★★ | predict sizes; niches; `NonZero`; `repr(u8)` |
| 14 | `ex14_expr_tree` | ★★★ | expression tree: eval, print, simplify |
| 15 | `ex15_json_value` | ★★★ | JSON-like `Value` + pretty printer |
| 16 | `ex16_vending_machine` | ★★★ | vending machine with typed outcomes |
| 17 | `ex17_illegal_states` | ★★★ | redesign a bag-of-Options as an enum |
| 18 | `ex18_expr_parser` | ★★★★ | tokenizer + recursive descent with slice patterns |

"Make it compile" files live in `broken/` (`rustc --edition 2024 --crate-type lib broken/bNN_*.rs`); fixed versions with explanations are in `solutions/src/broken_fixed/mod.rs`. Do them *before* reading the fixes.

## 9. Day-by-day plan (8 days)

Each day: **review** (spaced repetition, 15 min) → **read** (30–45 min) → **exercises** (45–60 min) → **drills** (15–30 min) → optional project time. Drill IDs refer to `drills.md` in this module; "M02 drills" means two katas of your choice from Module 02's `drills.md` that are due on your schedule.

| day | read | exercises | drills | review / project |
|---|---|---|---|---|
| 1 | §1–§3.4 (structs, methods, update, derive) | ex01, ex02; broken b09 | D1, D2 | M01 + M02 drills (2 each) |
| 2 | §3.5–§3.6, §4.1–§4.2 (enums, match, layout) | ex03, ex13; broken b01, b10 | D3, D4 | D1, D2 (day-3 repetition of day 1); M02 drills |
| 3 | §3.7–§3.8 (patterns, binding modes) | ex07, ex08, ex09; broken b02, b05 | D5, D6 | D3, D4; M02 drills |
| 4 | §3.9–§3.10 (let-else, chains, combinators) | ex06, ex10, ex11; broken b04, b06, b07, b08 | D7, D8 | D5, D6 |
| 5 | §5–§7 (idioms, performance, errors) | ex05, ex12 | D9, D10 | D7, D8; project milestone 1 |
| 6 | §3.11–§3.12 (illegal states, state machines) | ex04, ex16, ex17 | D11 | D1, D2 (day-7 repetition); project milestone 2 |
| 7 | §4.3 (recursive enums) | ex14, ex15; broken b03 | D12 | D3, D4, D9; project milestone 3 |
| 8 | self-check questions (§10) | ex18 | all drills you missed a target on | D5–D8; project milestone 4 |

After the module: keep the drill schedule (day 14 and day 30 repetitions from `drills.md`) while working on Module 04, and finish the project's stretch goals when you want extra practice.

## 10. Self-check questions

1. What is the size of `Option<Box<String>>` on a 64-bit target, and why?
<details><summary>Answer</summary>8 bytes. A Box is a non-null pointer, so None is encoded as null; the guarantee is documented in std::option. The String itself lives on the heap.</details>

2. Why is `size_of::<Option<u64>>()` 16 but `size_of::<Option<String>>()` 24 (the same as `String`)?
<details><summary>Answer</summary>Every bit pattern of a u64 is a valid value, so the tag needs extra space, padded to the 8-byte alignment. String contains a non-null pointer (and a capacity capped at isize::MAX), which gives the compiler unused bit patterns (a niche) to encode None.</details>

3. `match opt { Some(s) => ..., None => ... }` where `opt: &Option<String>` — what is the type of `s`, and why does this compile without moving?
<details><summary>Answer</summary>`&String`. A non-reference pattern matched against a reference makes the compiler dereference and switch the default binding mode to `ref`, so `s` borrows from the option.</details>

4. What does `Config { retries: 5, ..base }` do to `base` if `Config` has a `name: String` field?
<details><summary>Answer</summary>It moves `base.name` (and copies Copy fields) into the new value. `base` is then partially moved: you can't use it as a whole, though fields that were not moved (or are Copy) are still accessible.</details>

5. When should you prefer `ok_or_else` over `ok_or`?
<details><summary>Answer</summary>When building the error value costs something (allocates, formats, calls a function). `ok_or(e)` evaluates `e` even on `Some`. For cheap constants `ok_or` is preferred (clippy `unnecessary_lazy_evaluations`).</details>

6. Why does `enum List { Nil, Cons(i32, List) }` fail to compile, and what are two fixes?
<details><summary>Answer</summary>E0072: the type would contain itself inline, so its size is infinite. Fix with indirection: `Cons(i32, Box<List>)`, or store children in a `Vec`/arena and refer to them by index or by Rc.</details>

7. Rewrite without `match`: `match a { Some(x) => match x.parse::<i32>() { Ok(n) => Some(n), Err(_) => None }, None => None }`.
<details><summary>Answer</summary>`a.and_then(|x| x.parse::<i32>().ok())`</details>

8. Why is a `_ =>` arm on your own enum often a bad idea, and when is it required?
<details><summary>Answer</summary>It swallows variants added later, so the compiler can't point you at code that needs updating. It's required when matching a `#[non_exhaustive]` enum from another crate (and for open-ended types like integers or strings when you don't enumerate all values).</details>

9. What changed in edition 2024 about `let (mut a, _) = pair;` when `pair: &mut (u32, u32)`?
<details><summary>Answer</summary>It's now an error: `mut` (and `ref`, `&`) may not be written inside a pattern that is implicitly borrowing. In 2021 it silently made `a` a by-value copy, so mutations didn't reach `pair`.</details>

10. What does `opt.as_deref()` do when `opt: Option<String>` vs `&Option<String>`? Do you lose ownership?
<details><summary>Answer</summary>`as_deref` takes `&self`, so in both cases it borrows and returns `Option<&str>`; nothing is moved. (Auto-ref makes `opt.as_deref()` work on an owned Option too.)</details>

11. Give the desugaring of `while let Some(x) = stack.pop() { body }`.
<details><summary>Answer</summary>`loop { match stack.pop() { Some(x) => { body } _ => break } }`</details>

12. You have `enum State { Idle, Running { buf: Vec<u8> } }` stored in `self.state` and a `&mut self` method that must move `buf` out. How?
<details><summary>Answer</summary>`let old = std::mem::replace(&mut self.state, State::Idle);` then `match old { State::Running { buf } => ..., State::Idle => ... }`. Or `std::mem::take` if `State: Default`. You can't move out of `&mut self` directly.</details>

13. Is `opt.map(f)` slower than the equivalent `match`?
<details><summary>Answer</summary>No. Option::map is a tiny inline generic function and the closure is monomorphized; after optimization the code is identical.</details>

14. Why can't you write `fn area(c: Shape::Circle)`?
<details><summary>Answer</summary>Enum variants aren't types; only the enum is. Extract the payload into a struct (`Circle(CircleData)`) and take `CircleData`, or take `Shape` and match.</details>

## 11. Further reading

* *The Rust Programming Language* ("The Book"): ch. 5 "Using Structs to Structure Related Data", ch. 6 "Enums and Pattern Matching", ch. 19 "Patterns and Matching".
* *The Rust Reference*: "Patterns" (including binding modes), "Enumerations", "Type layout", "Structs".
* *The Rust Edition Guide*, Rust 2024 chapters: "Match ergonomics reservations", "`if let` temporary scope", "Tail expression temporary scope".
* std docs for `std::option` (read the "Representation" and "Method overview" sections) and `std::result`.
* *The Rustonomicon*: "Data Layout" — `repr(Rust)`, `repr(C)`, `repr(u8)`, and what niches are.
* *Rust for Rustaceans* (Jon Gjengset), ch. 2 "Types": layout, alignment, and how the compiler represents types.
* Rust API Guidelines: naming (C-CONV: `as_`/`to_`/`into_`), "Types" chapter (newtypes, C-NEWTYPE).
* Alexis King, "Parse, don't validate" (blog post, 2019); Yaron Minsky, "Effective ML" talk — origin of "make illegal states unrepresentable".
* Aleksey Kladov (matklad), "Simple but Powerful Pratt Parsing" — for after exercise 18.
