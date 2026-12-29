# Module 06 — Traits & Generics (static and dynamic dispatch)

> **Prerequisites:** modules 00–05. You should be fluent with ownership, borrowing, `Option`/`Result`,
> `Vec`/`HashMap`, iterators and closures.
> **Time:** 9 days at 1.5–3 h/day.
> **Crates:** `m06-exercises` (your work), `m06-solutions` (reference). Run `cargo test -p m06-exercises ex05`.

---

## 1. Why this matters

Traits are how Rust does abstraction. Generics let you write code once for many types, and trait objects
let you choose types at runtime. Every serious Rust codebase depends on this machinery: `Iterator`,
`Read`/`Write`, `serde::Serialize`, `tower::Service`, `Future`, and every `impl From<io::Error> for MyError`.
If you want to build a system by hand from requirements, you will keep facing one design question: *what is
the contract here, and is the set of types behind it known at compile time or only at runtime?* That
question decides between generics (static dispatch, monomorphized, zero-cost, inlinable) and `dyn Trait`
(dynamic dispatch, one copy of the code, a vtable call per method). Get it wrong and you pay for it in
compile times, binary size, API pain, or speed. This module gives you the mental model, the mechanics down to
the vtable layout, and the standard traits you'll implement for the rest of your career.

---

## 2. Mental model: intuition first

### 2.1 A trait is a contract, not a class

A trait lists capabilities: "anything that is `Shape` can tell you its `area()`". Types *opt in*
with an `impl` block, and they can do it after the fact, even for types they didn't define (with limits:
see the orphan rule). There is no inheritance of data and no base class. A trait is closer to a Java
interface or a Haskell type class than to a C++ base class.

### 2.2 Two ways to call through a contract: the stamp and the switchboard

```text
STATIC DISPATCH (generics)                    DYNAMIC DISPATCH (dyn Trait)
"a rubber stamp per type"                     "one switchboard, look up the number"

fn total<S: Shape>(v: &[S]) -> f64            fn total(v: &[Box<dyn Shape>]) -> f64

compiler stamps out:                          compiler emits ONE function:
  total::<Circle>  -> calls Circle::area        total  -> for each element:
  total::<Rect>    -> calls Rect::area                     load vtable ptr
  (direct calls, inlinable)                                load vtable[area]
                                                           indirect call
+ fastest, inlining, no allocation            + one copy of code, small binary
+ type known at compile time                  + mix types in one collection
- one copy per type: code bloat, compile time + types chosen at runtime (plugins)
- every element must be the SAME type         - indirect call, blocks inlining
                                              - usually needs a pointer (Box/&/Arc)
```

### 2.3 What a `&dyn Trait` actually is

A reference to a sized type is one pointer. A reference to a `dyn Trait` is a **fat pointer**: a data pointer
plus a pointer to a **vtable**, a static table that rustc generates once per (concrete type, trait) pair.

```text
let c = Circle { r: 2.0 };
let s: &dyn Shape = &c;

 stack                                   static memory (read-only)
 +-----------------------+               vtable for <Circle as Shape>
 | s.data   ---------------------+       +------------------------------+
 | s.vtable ----------------+    |       | drop_in_place::<Circle>      |
 +-----------------------+  |    |       | size  = 8                    |
     16 bytes               +----------->| align = 8                    |
                                 |       | Shape::area      (Circle's)  |
 +-----------------------+       |       | Shape::perimeter (Circle's)  |
 | c: Circle { r: 2.0 }  |<------+       | Shape::name      (Circle's)  |
 +-----------------------+               | Shape::describe  (default)   |
                                         +------------------------------+
s.area()  ==>  (s.vtable.area)(s.data)      // load + indirect call
```

The order shown (drop, size, align, then methods) is what rustc does today. It is **not** a stable,
guaranteed layout, so never depend on it in `unsafe` code. Note what's not there: no type name, no
"class pointer" inside `c` itself. `Circle` is still 8 bytes. The type information lives in the
*pointer*, not the object. That's the opposite of C++ (vptr inside the object) and it's why you can make a
`&dyn Shape` out of any `&Circle` after the fact.

---

## 3. Core concepts

### 3.1 Defining and implementing traits; default methods

```rust
pub trait Shape {
    fn area(&self) -> f64;                 // required
    fn name(&self) -> &'static str;        // required
    fn describe(&self) -> String {         // provided (default); may call required methods
        format!("{} with area {:.2}", self.name(), self.area())
    }
}

pub struct Circle { pub r: f64 }

impl Shape for Circle {
    fn area(&self) -> f64 { std::f64::consts::PI * self.r * self.r }
    fn name(&self) -> &'static str { "circle" }
    // describe() inherited; could be overridden here
}
```

Calling forms, all equivalent here:

```rust
let c = Circle { r: 1.0 };         // (Shape and Circle as defined above)
c.area();                          // method syntax (needs the trait in scope!)
Shape::area(&c);                   // path syntax
<Circle as Shape>::area(&c);       // fully qualified: disambiguates two traits' same-named methods
```

**What the compiler does:** a method call `c.area()` is resolved at compile time to the function
`<Circle as Shape>::area`, then called with `&c`. Nothing is looked up at runtime. A trait's methods are only
callable if the trait is **in scope** (`use some::Trait;`): that's why `use std::io::Write;` is
needed before `write!` on a `File`, and why the error E0599 says "items from traits can only be used if the
trait is in scope".

### 3.2 Generics and trait bounds

```rust
use std::fmt::Display;

fn largest<T: PartialOrd>(items: &[T]) -> Option<&T> { // bound: T must support `>`
    let mut best = items.first()?;
    for x in items { if x > best { best = x; } }
    Some(best)
}

fn report<T, U>(label: T, items: &[U]) -> String
where                                   // `where` clause: same meaning, easier to read
    T: Display,
    U: PartialOrd + Display,
{
    match largest(items) { Some(x) => format!("{label}: {x}"), None => format!("{label}: -") }
}
```

Three key facts:

1. **Bounds are checked in the generic body**, before any concrete type exists. Inside `largest`, `T` can do
   only what `PartialOrd` (plus implicit `Sized`) promises. This is the big difference from C++ templates,
   where errors show up at instantiation. Rust errors point at the generic code (`broken/b01`).
2. **Every type parameter has an implicit `T: Sized` bound.** Opt out with `T: ?Sized` when you only use `T`
   behind a pointer (section 3.13).
3. **Choose the weakest bound that works.** `PartialOrd` instead of `Ord` accepts `f64`. Returning `&T`
   instead of `T` avoids needing `Clone`/`Copy`. Taking `F: FnMut` instead of `Fn` accepts more closures.
   Each extra bound is a requirement you put on every caller.

`where` clauses can also say things the inline syntax can't: bounds on associated types
(`where I::Item: Clone`), bounds on other types (`where Vec<T>: Debug`), and higher-ranked bounds
(`where F: for<'a> Fn(&'a str) -> &'a str`, which is module 07 material).

### 3.3 `impl Trait`: argument position vs return position

**Argument position (APIT)** is sugar for an anonymous generic parameter:

```rust
fn print_all(items: impl IntoIterator<Item = impl std::fmt::Display>) {
    for i in items { println!("{i}"); }
}
// == fn print_all<I, D>(items: I) where I: IntoIterator<Item = D>, D: Display
```

Two differences from a named parameter. The caller can't use turbofish (`print_all::<Vec<u8>>` is E0107).
And you can't add `?Sized` (so `&impl Shape` rejects `&dyn Shape`; that's `broken/b02`).

**Return position (RPIT)** is different. It means "the *callee* picks one concrete type and hides its name":

```rust
fn evens(limit: u32) -> impl Iterator<Item = u32> {
    (0..limit).filter(|n| n % 2 == 0)   // real type: Filter<Range<u32>, {closure}>, unnameable
}
```

It's still static dispatch. The compiler knows the real type and monomorphizes through it. But it is **one**
type: `if c { Circle(..) } else { Square(..) }` doesn't compile (E0308, `broken/b07`). Use `Box<dyn Shape>`
or an enum for that.

**Edition 2024 lifetime capture rules.** The hidden type might borrow from the inputs. Which generic
parameters is it allowed to mention ("capture")? In edition 2024, **RPIT captures every generic parameter in
scope, including all lifetimes, elided ones too.** (Edition 2021 captured only type parameters for free
functions and inherent methods, and you needed `+ 'a` or a `Captures` trick to borrow.)

```rust
// 2024: the return type is treated as possibly borrowing from `v` ...
fn len_reporter(v: &[i32]) -> impl Fn() -> usize {
    let n = v.len();
    move || n
}
// ... so this caller fails: `report` keeps `v` borrowed (E0502, broken/b08):
//   let report = len_reporter(&v);  v.push(4);  report();
```

The fix is **precise capturing** syntax `use<..>` (stable since 1.82): list exactly what the hidden type may
capture.

```rust
fn len_reporter(v: &[i32]) -> impl Fn() -> usize + use<> {   // captures nothing
    let n = v.len();
    move || n
}
fn first_word<'a>(s: &'a str) -> impl Iterator<Item = char> + use<'a> { // borrows from s
    s.chars().take_while(|c| !c.is_whitespace())
}
```

Here's the real rustc 1.100 diagnostic for the failing caller. It even suggests the fix:

```text
error[E0502]: cannot borrow `v` as mutable because it is also borrowed as immutable
note: this call may capture more lifetimes than intended, because Rust 2024 has adjusted
      the `impl Trait` lifetime capture rules
help: use the precise capturing `use<...>` syntax to make the captures explicit
   |
 8 | pub fn len_reporter(v: &[i32]) -> impl Fn() -> usize + use<> {
```

### 3.4 Monomorphization: what the compiler turns generics into

```rust
fn total_area<S: Shape>(shapes: &[S]) -> f64 { shapes.iter().map(|s| s.area()).sum() }
```

When the program calls `total_area(&circles)` and `total_area(&rects)`, rustc generates (conceptually):

```text
fn total_area__Circle(shapes: &[Circle]) -> f64 { /* Circle::area inlined: PI*r*r */ }
fn total_area__Rect  (shapes: &[Rect])   -> f64 { /* Rect::area inlined: w*h   */ }
```

Each copy is optimized separately: calls become direct, then get inlined, then auto-vectorized. That's why
iterator chains are as fast as hand-written loops. The cost: **one copy per distinct type argument
combination**, in *every crate that instantiates it*. Heavy generic code means bigger binaries, more LLVM work,
and slower builds. `cargo llvm-lines` (a third-party cargo subcommand) shows which generic functions produce
the most LLVM IR.

**The inner-function trick** (std uses it in many places, e.g. `std::fs`) keeps the generic part thin:

```rust
use std::path::Path;
pub fn read_config<P: AsRef<Path>>(path: P) -> std::io::Result<String> {
    fn inner(path: &Path) -> std::io::Result<String> {  // compiled ONCE
        std::fs::read_to_string(path)
    }
    inner(path.as_ref())                                // only this line is per-type
}
```

### 3.5 Trait objects: `dyn Trait`

`dyn Shape` is a type: "some type implementing `Shape`, erased". It is **unsized** (`!Sized`), since a
`dyn Shape` could be 8 bytes or 8 KB. So you always use it behind a pointer, which becomes fat:

| Pointer | Size (64-bit) | Notes |
|---|---|---|
| `&Circle`, `Box<Circle>` | 8 | thin |
| `&dyn Shape`, `&mut dyn Shape` | 16 | data ptr + vtable ptr |
| `Box<dyn Shape>` | 16 | owning; drop calls `vtable.drop_in_place` then frees `size`/`align` |
| `Rc<dyn Shape>`, `Arc<dyn Shape>` | 16 | shared ownership |
| `Option<Box<dyn Shape>>` | 16 | null-pointer niche: `None` is a null data ptr |
| `&[u8]`, `&str` | 16 | fat too, but metadata is a *length*, not a vtable |
| `&&dyn Shape` | 8 | points at a (sized) fat pointer |

(Every number is checked by exercise ex16 against `size_of`.)

```rust
// Circle and Rect both implement Shape
let shapes: Vec<Box<dyn Shape>> =
    vec![Box::new(Circle { r: 1.0 }), Box::new(Rect { w: 2.0, h: 1.0 })];
let total: f64 = shapes.iter().map(|s| s.area()).sum();   // vtable call per element
```

`Box::new(Circle {..})` has type `Box<Circle>`. It becomes `Box<dyn Shape>` through an **unsizing
coercion**: the compiler attaches the `<Circle as Shape>` vtable pointer. The same coercion turns
`&[T; N]` into `&[T]` (attaching the length).

**Default object lifetimes.** A trait object type always has a lifetime bound, and it's usually elided:
`Box<dyn Trait>` means `Box<dyn Trait + 'static>`, and `&'a dyn Trait` means `&'a (dyn Trait + 'a)`. So a
`Box<dyn Fn()>` can't hold a closure that borrows locals. Write `Box<dyn Fn() + 'a>` (`broken/b09`).

**Combining traits:** `dyn Trait + Send + Sync` is fine (auto traits can be added). `dyn Read + Write`
is not (only one non-auto trait). Make a supertrait `trait ReadWrite: Read + Write {}` with a blanket impl.

### 3.6 Dyn compatibility (formerly "object safety")

The compiler must be able to build a vtable: one function pointer per method, each callable with a
type-erased `self`. A trait is **dyn compatible** only if all of these hold. Each row below was checked with
rustc 1.100.

| Rule | Violating example | Why |
|---|---|---|
| No `Sized` supertrait | `trait A: Clone`, `trait A: Sized` | `dyn A` is unsized, so it could never implement `A` |
| No associated consts | `const N: u32;` | no per-type const slot in a vtable |
| No generic associated types | `type Item<'a> where Self: 'a;` | — |
| Methods: no type parameters | `fn eat<F: Food>(&mut self, f: F)` | infinitely many monomorphized versions, finite vtable |
| Methods: `Self` only as receiver | `fn eq2(&self, o: &Self)`, `fn new() -> Self` | the concrete `Self` is unknown behind `dyn` |
| Methods: no `impl Trait` return, no `async fn` | `fn it(&self) -> impl Iterator` | the hidden return type differs per impl |
| Receiver must be dispatchable | `&self`, `&mut self`, `self: Box<Self>`, `Rc<Self>`, `Arc<Self>`, `Pin<&mut Self>` | — |

**The escape hatch:** `where Self: Sized` on a method removes it from the vtable. The trait stays dyn
compatible, and the method still exists for concrete types:

```rust
trait Animal {
    fn new(name: &str) -> Self where Self: Sized;             // constructor, concrete types only
    fn name(&self) -> String;
    fn boxed(self) -> Box<dyn Animal> where Self: Sized + 'static { Box::new(self) }
}
```

A by-value `fn consume(self);` **without** `where Self: Sized` is allowed and keeps the trait dyn compatible
(verified). It just can't be called on a `dyn` value. Generic methods can be replaced with `&dyn` parameters
(`fn eat(&mut self, food: &dyn Food)`). For cloning, use the `clone_box` pattern (exercise ex18):

```rust
pub trait CloneAnimal { fn clone_box(&self) -> Box<dyn Animal>; }
impl<T: Animal + Clone + 'static> CloneAnimal for T {
    fn clone_box(&self) -> Box<dyn Animal> { Box::new(self.clone()) }
}
pub trait Animal: CloneAnimal { fn name(&self) -> String; }
impl Clone for Box<dyn Animal> {
    fn clone(&self) -> Self { (**self).clone_box() }   // NOT self.clone(): infinite recursion
}
```

### 3.7 Static vs dynamic: how to choose

| Situation | Choose |
|---|---|
| Hot loop, small set of types known at compile time | generics |
| Heterogeneous collection, open set of types (plugins, user callbacks, middleware) | `Box<dyn Trait>` / `Arc<dyn Trait>` |
| Closed set of types you own, need speed, no heap | **enum** with a `match` (enum dispatch) |
| Library API taking a callback | generic `F: FnMut(..)`; store it as `Box<dyn FnMut>` only if you must keep it in a non-generic struct |
| Reducing compile time / binary size of a cold path | `&dyn Trait` parameter |
| Return "some iterator" | `impl Iterator` (static); `Box<dyn Iterator>` only when branches differ |

Rule of thumb from experienced Rust engineers: **default to generics in leaf functions, `dyn` at architectural
boundaries** (where types are chosen from config or plugins), and enums when you own the whole set.

### 3.8 Associated types vs generic parameters; associated consts

```rust
pub trait Iterator { type Item; fn next(&mut self) -> Option<Self::Item>; /* ... */ }
pub trait From<T>: Sized { fn from(value: T) -> Self; }
```

* **Associated type** (`Iterator::Item`): *for a given implementing type there is exactly one*. A `Vec`
  iterator has one `Item`. Callers don't specify it, they get it: `I::Item`. Bounds read naturally:
  `I: Iterator<Item = u32>`.
* **Generic parameter** (`From<T>`): *a type may implement the trait many times*. `String` is
  `From<&str>`, `From<char>`, `From<Box<str>>`, ... The **caller** picks, sometimes needing annotation
  (`<Money as Scale<f64>>::scale(..)`).

The question to ask is: "could one type sensibly implement this trait for several `X`s?" If yes, use a generic
parameter. If the implementing type determines `X`, use an associated type. Operators use both:
`Add<Rhs = Self>` has a generic `Rhs` (you can add `Vector2 + Vector2` and `Instant + Duration`), but
`type Output` is associated, because for a given `(Self, Rhs)` pair the result is determined.

**Associated consts** attach compile-time values to an impl: `trait Unit { const SYMBOL: &'static str; }`,
used as `U::SYMBOL`. They are resolved during monomorphization, so `U::METERS / V::METERS` constant-folds.
They make a trait dyn-incompatible.

### 3.9 Supertraits, trait upcasting, `Any`

`trait Greeter: Named` means "to implement `Greeter` you must also implement `Named`". Inside `Greeter`'s
default methods, `self.name()` is available. A `dyn Greeter` vtable also contains `Named`'s methods.

It is **not** inheritance of data, and it doesn't make `Named` methods "override" anything. It is an
obligation plus access.

**Trait upcasting (stable since Rust 1.86):** `&dyn Greeter` coerces to `&dyn Named`, `Box<dyn Greeter>` to
`Box<dyn Named>`. The compiler swaps the vtable pointer for one for the supertrait. How it finds that vtable
(a prefix of the subtrait's vtable, or a pointer stored inside it) is an unspecified implementation detail.

```rust
use std::any::Any;
trait Component: Any { fn tick(&mut self); }
fn find<T: Component>(items: &[Box<dyn Component>]) -> Option<&T> {
    items.iter().find_map(|c| {
        let any: &dyn Any = c.as_ref();    // upcast &dyn Component -> &dyn Any (1.86+)
        any.downcast_ref::<T>()            // compares TypeId (a vtable call), then casts
    })
}
```

Pitfall: with `c: &Box<dyn Component>`, writing `c as &dyn Any` makes an `Any` *of the Box*, and every
downcast fails. Go through `c.as_ref()` or `&**c`.

### 3.10 Blanket impls, coherence, the orphan rule, newtypes

A **blanket impl** implements a trait for every type meeting a bound:

```rust
// in std (library/alloc/src/string.rs):   impl<T: fmt::Display + ?Sized> ToString for T { .. }
// in std (library/core/src/convert/mod.rs): impl<T, U: From<T>> Into<U> for T { .. }
trait Describe { fn describe(&self) -> String; }
impl<T: std::fmt::Debug + ?Sized> Describe for T {
    fn describe(&self) -> String { format!("<{self:?}>") }
}
```

**Coherence:** for any (trait, type) there must be at most one impl in the whole program. With the blanket
impl above, `impl Describe for i32` is a conflict (E0119, `broken/b05`). Stable Rust has no specialization.

**The orphan rule** enforces coherence across crates. You may write `impl Trait for Type` only if the trait or
the type is local to your crate. (More precisely: a local type must appear in a permitted position. For
example, `impl Mul<Vector2> for f64` is allowed because the local `Vector2` appears as a type parameter of
the trait, as long as no uncovered type parameter comes before it.) Otherwise two crates could provide
conflicting impls, and adding a dependency could break your build.

| Impl | Allowed? |
|---|---|
| `impl Display for MyType` | yes (local type) |
| `impl MyTrait for Vec<String>` | yes (local trait): this is the **extension trait** pattern |
| `impl Display for Vec<String>` | **no**, E0117 |
| `impl From<MyType> for String` | yes (`MyType` is a local type param of the trait) |
| `impl<T> From<T> for MyType<T>` | yes (`MyType<T>` is local and covers `T`; it does not overlap `impl<T> From<T> for T`) |
| `impl<T> Display for T` | **no**, E0210 (uncovered type parameter) |

**The newtype pattern** gets around it: `struct Tags(Vec<String>); impl Display for Tags`. It's zero cost
(`size_of::<Tags>() == size_of::<Vec<String>>()`), and it's a good thing in itself: newtypes carry invariants
(`Username`, `SortedVec`), units (`Meters`), and identities (`Id<User>`).

### 3.11 Generic structs, impls by bounds, derive bounds, `PhantomData`

```rust
pub struct Stack<T> { items: Vec<T> }

impl<T> Stack<T> { pub fn push(&mut self, x: T) { self.items.push(x) } }   // all T

impl<T: PartialOrd> Stack<T> {                                             // only some T
    pub fn max(&self) -> Option<&T> { /* ... */ None }
}

impl<T: std::fmt::Display> std::fmt::Display for Stack<T> {                // conditional trait impl
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { Ok(()) }
}
```

This is sometimes loosely called "specialization by bounds". It isn't specialization, though, since the impls
don't overlap. It's conditional availability: `Stack<Vec<u8>>` simply has no `max` and no `to_string`. std
uses it everywhere: `Vec<T>: Clone` only if `T: Clone`, `Option<T>: Copy` only if `T: Copy`.

Prefer bounds on **impls**, not on the struct definition. `struct Stack<T: Display>` forces every mention of
`Stack<T>` everywhere to repeat the bound, for no benefit.

**`#[derive]` adds bounds on every type parameter.** `#[derive(Clone)] struct Id<T> { raw: u64, _m:
PhantomData<T> }` generates `impl<T: Clone> Clone for Id<T>`. Then `Id<User>` isn't `Clone` unless `User` is,
even though no `User` is stored (`broken/b04`). Write the impl by hand when the parameter is phantom.
The same goes for `#[derive(Default)]` on `Stack<T>`, which needlessly requires `T: Default` (ex04).

**`PhantomData<T>`** is a zero-sized field that says "act as if I contain/relate to a `T`". You need it
because an unused type parameter is an error (E0392). Which form you pick changes variance and auto traits
(modules 07 and 11 go deep):

| Marker | Meaning |
|---|---|
| `PhantomData<T>` | "owns a `T`": inherits `T`'s `Send`/`Sync`, affects drop check |
| `PhantomData<fn() -> T>` | "produces `T`": covariant, always `Send + Sync`. Good for typed IDs |
| `PhantomData<&'a T>` | "borrows a `T` for `'a`" |

### 3.12 Extension traits and sealed traits

**Extension trait:** add methods to a foreign type by defining a local trait and implementing it for that type.

```rust
pub trait StrExt { fn is_alnum_palindrome(&self) -> bool; }
// impl for `str`, not `&str`: autoref/deref then covers &str, String and Box<str>
impl StrExt for str {
    fn is_alnum_palindrome(&self) -> bool {
        let mut it = self.bytes().filter(u8::is_ascii_alphanumeric).map(|b| b.to_ascii_lowercase());
        while let (Some(a), Some(b)) = (it.next(), it.next_back()) { if a != b { return false; } }
        true
    }
}
// Blanket extension, like itertools:
pub trait StatsExt: Iterator<Item = f64> + Sized {
    fn mean(self) -> Option<f64> {
        let (s, n) = self.fold((0.0, 0u32), |(s, n), x| (s + x, n + 1));
        (n > 0).then_some(s / f64::from(n)) // cheap and can't panic: no closure needed
    }
}
impl<I: Iterator<Item = f64>> StatsExt for I {}
```

Naming convention: `FooExt`. Users must `use crate::StrExt;` to see the methods.

**Sealed trait:** a public trait that downstream crates may *use* (as a bound, or call its methods) but not
*implement*. This lets you add methods later without a breaking change, or rely on a closed set of impls.

```rust
mod private { pub trait Sealed {} } // private module: `Sealed` can't be named outside
pub trait Unit: private::Sealed { const SYMBOL: &'static str; }
pub struct Meters;
impl private::Sealed for Meters {}
impl Unit for Meters { const SYMBOL: &'static str = "m"; }
```

std and many major crates use this pattern for traits they want to keep closed.

### 3.13 Marker traits, auto traits, `?Sized`

| Trait | Meaning | Implemented |
|---|---|---|
| `Sized` | size known at compile time | automatically. Implicit bound on all type params |
| `Copy` | duplicate by `memcpy`, source stays valid | opt-in (`derive`), requires `Clone`, forbidden with `Drop` (E0184) |
| `Send` | safe to **move** to another thread | auto trait: yes if all fields are |
| `Sync` | safe to **share** `&T` across threads (`T: Sync` iff `&T: Send`) | auto trait |
| `Unpin` | safe to move even after being pinned | auto trait. Matters for async (module 10) |

Auto traits are implemented structurally. `Rc<T>` is `!Send`, so a struct containing an `Rc` is `!Send`
(module 09).

**`?Sized`** removes the implicit `Sized` bound, so `T` may be `str`, `[u8]`, or `dyn Trait`. You can only
handle such a `T` behind a pointer:

```rust
fn show<T: std::fmt::Display + ?Sized>(t: &T) -> String { t.to_string() }
// show("literal") works: T = str. Without ?Sized, T = str would be rejected.
```

Std is full of these: `impl<T: ?Sized> Deref for Box<T>`, `HashMap::get<Q: ?Sized>`, `ToString for T: ?Sized`.
Inside a trait definition, `Self` is `?Sized` by default (that's why `trait Animal: Sized` is an explicit,
dyn-breaking choice).

### 3.14 Standard traits tour I: formatting, cloning, defaults, comparison

**`Debug` vs `Display`.** `Debug` (`{:?}`, `{:#?}`) is for programmers: derive it on nearly every type
(the `missing_debug_implementations` rustc lint can enforce it for public types). `Display` (`{}`) is for
users: never derivable, you choose the text. Implement `Display`, never `ToString`
(clippy `to_string_trait_impl`). `to_string()` comes free from the blanket impl. If you want width/alignment
flags to work, use `f.pad(..)`. To forward precision to an inner number, call `fmt::Display::fmt(&self.0, f)`
(ex02, ex11).

**`Clone` vs `Copy`.** `Clone` is an explicit, possibly expensive `.clone()`. `Copy` is an implicit bitwise
copy. It's a marker with `Clone` as supertrait, and the canonical manual `Clone` for a `Copy` type is
`*self` (clippy `non_canonical_clone_impl`). Make small, plain-data types `Copy` (`Vector2`, `Id<T>`). Don't
make a type `Copy` if you might add a `String` field later: removing `Copy` is a breaking change.

**`Default`.** Gives you `T::default()`, `..Default::default()` in struct literals, and `unwrap_or_default`.
If you have a no-arg `new()`, also implement `Default` (clippy `new_without_default`).

**`PartialEq`/`Eq`, `PartialOrd`/`Ord`.**

```text
PartialEq   a == b, not necessarily reflexive (NaN != NaN)        f64: PartialEq only
Eq          marker: a == a always (equivalence relation)          needed for HashMap keys
PartialOrd  partial_cmp -> Option<Ordering> (None = unordered)    f64: PartialOrd only
Ord         cmp -> Ordering, total order                          needed for BTreeMap, sort()
            supertraits: Ord: Eq + PartialOrd
```

The laws matter more than the syntax: `a == b` ⇔ `a.cmp(b) == Equal`, and `partial_cmp == Some(cmp)`.
`#[derive(PartialOrd, Ord)]` compares fields **lexicographically in declaration order** (enum variants by
declaration order). When that's not what you want (ex06: "higher priority first, then FIFO"), implement `Ord`
by hand and delegate:

```rust
use std::cmp::Ordering;
struct Job { priority: u8, seq: u64 }
impl Ord for Job {
    fn cmp(&self, o: &Self) -> Ordering {
        self.priority.cmp(&o.priority).then_with(|| o.seq.cmp(&self.seq))  // note swapped seq
    }
}
impl PartialOrd for Job {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) }
}
impl PartialEq for Job { fn eq(&self, o: &Self) -> bool { self.cmp(o) == Ordering::Equal } }
impl Eq for Job {}
```

Clippy lints: `non_canonical_partial_ord_impl`, `derive_ord_xor_partial_ord`. For floats, sort with
`v.sort_by(f64::total_cmp)`. For "reverse order" in a `BinaryHeap`, use `std::cmp::Reverse`.

**`Hash`, and Eq/Hash consistency.** The contract: `a == b` ⇒ `hash(a) == hash(b)`. If you hand-write
`PartialEq` (say, case-insensitive) but `#[derive(Hash)]`, equal keys land in different buckets and
`HashSet` silently stores duplicates (clippy `derived_hash_with_manual_eq`). Hash exactly what you compare
(ex07). The converse need not hold: collisions are fine.

### 3.15 Standard traits tour II: conversions

| Trait | Signature | Use |
|---|---|---|
| `From<T>` / `Into<T>` | `fn from(T) -> Self` | infallible, value-to-value. Implement `From`, get `Into` (clippy `from_over_into`) |
| `TryFrom<T>` / `TryInto<T>` | `fn try_from(T) -> Result<Self, Self::Error>` | fallible/validated (`u8::try_from(300i32)` is `Err`) |
| `AsRef<T>` / `AsMut<T>` | `fn as_ref(&self) -> &T` | cheap reference-to-reference, for flexible **arguments**: `P: AsRef<Path>` |
| `Borrow<T>` | `fn borrow(&self) -> &T` | like `AsRef`, **plus** a contract: `Hash`/`Eq`/`Ord` agree |
| `FromStr` | `fn from_str(&str) -> Result<Self, Self::Err>` | powers `"42".parse::<T>()` |
| `ToOwned` | `fn to_owned(&self) -> Self::Owned` | `&str → String`, `&[T] → Vec<T>`. Generalizes `Clone` to unsized types |

`?` calls `From::from` on the error: `Err(e)?` turns into `return Err(From::from(e))`. That's why
`impl From<io::Error> for AppError` lets `?` convert errors (module 04).
`impl<T, U: Into<T>> TryFrom<U> for T` (with `Error = Infallible`) means every `From` also gives you
`TryFrom`.

**Why does `HashMap<String, V>::get` accept a `&str`?** Look at the real signature:

```rust,ignore
impl<K, V, S> HashMap<K, V, S> {
    pub fn get<Q: ?Sized>(&self, k: &Q) -> Option<&V>
    where K: Borrow<Q>, Q: Hash + Eq { /* ... */ }
}
```

`String: Borrow<str>`, so `Q = str`. The map hashes the `&str` you pass, and compares it with each candidate
key's `borrow()` view. That's only correct if `String` and `str` hash and compare identically, which is
exactly the `Borrow` contract. `AsRef` has no such contract, so collections can't use it. Consequences:

* Lookups with `&str` don't allocate. Never write `map.get(&name.to_string())`.
* Your own key newtype can opt in: `impl Borrow<str> for Username` (ex12). It's sound only if its
  `Hash`/`Eq`/`Ord` equal the inner `str`'s. A case-insensitive key must **not** implement `Borrow<str>`.
* `Vec<u8>: Borrow<[u8]>`, `Box<T>: Borrow<T>`, and reflexively `T: Borrow<T>`.

### 3.16 Standard traits tour III: `Deref`, `Drop`, iteration, operators

**`Deref`/`DerefMut` and deref coercion.** `impl Deref for W { type Target = U; }` makes `*w` mean
`*Deref::deref(&w)`, and enables **deref coercion**: the compiler inserts derefs to make types match.

```text
&W      -> &U       when W: Deref<Target = U>
&mut W  -> &mut U   when W: DerefMut<Target = U>
&mut W  -> &U       when W: Deref<Target = U>
(applied repeatedly: &Box<String> -> &String -> &str)
```

Method calls also auto-deref: `sorted_vec.len()` finds `<[T]>::len` through `Deref<Target = [T]>`.
Inherent methods are found **before** deref'd ones, so a `SortedVec::contains` with binary search shadows the
slice's linear `contains` (ex13).

*Use* `Deref` for smart pointers and wrappers whose target is their natural content (`Box`, `String → str`,
`Vec → [T]`, a `SortedVec → [T]`). **Don't** use it to emulate inheritance (`struct Dog { animal: Animal }` +
`Deref<Target = Animal>`). It's confusing (methods appear from nowhere), it doesn't work with generics
(`Dog` doesn't implement `Animal`'s traits), and it breaks encapsulation. Also, don't add `DerefMut` to an
invariant-keeping wrapper: `sorted[0] = 99` would break sortedness.

**`Drop`.** `fn drop(&mut self)` runs when the owner goes out of scope (module 02). You can't call it
directly (use `drop(x)`). A type can't be both `Copy` and `Drop` (E0184). Drop is how RAII guards (`MutexGuard`,
`File`) release resources.

**`Iterator`/`IntoIterator`.** Implement `next()`, get 70+ adapters for free (default methods!). Implement
`IntoIterator` for `T`, `&T`, `&mut T` so `for x in coll`, `for x in &coll`, `for x in &mut coll` all work
(ex04). Also implement `FromIterator` (powers `collect`) and `Extend`. Advertise extra guarantees with
`FusedIterator`, `ExactSizeIterator`, and `DoubleEndedIterator` where true, and override `size_hint` so
`collect` can preallocate.

**Operator overloading** (`std::ops`): `a + b` is `Add::add(a, b)`, `-a` is `Neg::neg(a)`, `a += b` is
`AddAssign::add_assign(&mut a, b)`, and `a[i]` is `*Index::index(&a, i)`. Only the listed operators can be
overloaded (no custom operators). `&&`/`||` and `=` can't be overloaded. Comparison operators come from
`PartialEq`/`PartialOrd`.

```rust
use std::ops::{Add, Mul};
#[derive(Clone, Copy, Debug, PartialEq)] pub struct V2 { x: f64, y: f64 }
impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 { V2 { x: self.x + o.x, y: self.y + o.y } }
}
impl Mul<f64> for V2 {
    type Output = V2;
    fn mul(self, k: f64) -> V2 { V2 { x: self.x * k, y: self.y * k } }
}
impl Mul<V2> for f64 { type Output = V2; fn mul(self, v: V2) -> V2 { v * self } }  // 2.0 * v
```

For non-`Copy` types (big matrices, bignums), also implement the reference forms
`impl Add<&BigInt> for &BigInt` so users can write `&a + &b` without moving or cloning. Operators should be
unsurprising: `Add` should behave like addition, and `Index` should panic out of range, like slices.
Don't name a method `add` when you mean `Add` (clippy `should_implement_trait`).

---

## 4. Under the hood

**Method resolution.** For `recv.method()`, the compiler builds a list of candidate receiver types by
repeatedly dereferencing `recv` (`T`, `*T`, `**T`, ..., then an unsizing step such as `[T; N] → [T]`). For each
candidate `U` it tries `U`, then `&U`, then `&mut U`. At each step, inherent methods are tried before trait
methods. The first match wins. If two traits supply the same method at the same step, you get E0034 and must
use `<Type as Trait>::method(..)`. This is why `impl StrExt for str` works on `String` (deref) and `&str`
(autoref).

**Static dispatch codegen.** A generic call `s.area()` with `S = Circle` becomes `call
<Circle as Shape>::area`, usually inlined away entirely. `rustc` mangles each instance separately. You can
see them with `cargo asm` / `cargo show-asm` (third-party), or on the Compiler Explorer (godbolt.org) with
`-C opt-level=3`.

**Dynamic dispatch codegen.** `s.area()` with `s: &dyn Shape` compiles to roughly
`load fnptr = [vtable + 24]; call fnptr(data)`. The data pointer is passed as `self`. The callee is the
ordinary `<Circle as Shape>::area`. Vtables are generated per (type, trait) pair, and the same
logical vtable may be emitted more than once (per codegen unit or crate), so vtable addresses are not unique.
LLVM can sometimes *devirtualize* when it can prove the concrete type, but don't count on it.

**Dropping a `Box<dyn Trait>`.** Calls `vtable.drop_in_place(data)`, then deallocates using
`vtable.size` and `vtable.align`. That's why those entries exist even if the trait has no methods.

**Comparing fat pointers.** `std::ptr::eq(a, b)` on `&dyn Trait` compares data *and* vtable pointers, and
(see above) the same type can have different vtable addresses, so two pointers to the same object may
compare unequal. `==` on wide raw pointers triggers the rustc lint `ambiguous_wide_pointer_comparisons`.
To ask "same object?", compare addresses only: `std::ptr::addr_eq(a, b)` (stable since 1.76) or cast to
`*const ()` (ex16).

**std source pointers** (paths in the `rust-lang/rust` repo):
* `library/core/src/ops/deref.rs`: `Deref`, `DerefMut`, and the docs on when to implement them.
* `library/core/src/cmp.rs`: `PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Reverse`, and the documented laws.
* `library/core/src/hash/mod.rs`: `Hash`, `Hasher` (`write_str` appends `0xff`).
* `library/core/src/borrow.rs`: `Borrow`. `library/alloc/src/borrow.rs`: `ToOwned`, `Cow`.
* `library/core/src/convert/mod.rs`: `From`/`Into`/`TryFrom`/`AsRef` and their blanket impls.
* `library/alloc/src/string.rs`: `impl<T: fmt::Display + ?Sized> ToString for T`.
* `library/core/src/iter/traits/iterator.rs`: `Iterator`, with ~75 provided methods built on `next`.
* `library/core/src/any.rs`: `Any`, `TypeId`, `downcast_ref`.

---

## 5. Idiomatic Rust: do / don't

| Don't | Do | Enforced by |
|---|---|---|
| `impl Into<Celsius> for Fahrenheit` | `impl From<Fahrenheit> for Celsius` | `clippy::from_over_into` |
| `impl ToString for T` | `impl Display for T` | `clippy::to_string_trait_impl` |
| `fn to_string(&self) -> String` inherent | `impl Display` | `clippy::inherent_to_string` |
| `fn new() -> Self` without `Default` | add `impl Default` | `clippy::new_without_default` |
| `len()` without `is_empty()` | add `is_empty` | `clippy::len_without_is_empty` |
| manual `PartialOrd` disagreeing with `Ord` | `Some(self.cmp(other))` | `clippy::non_canonical_partial_ord_impl` |
| `derive(Hash)` + manual `PartialEq` | hash what you compare | `clippy::derived_hash_with_manual_eq` |
| `derive(PartialEq)` without `Eq` when `Eq` holds | also derive `Eq` | `clippy::derive_partial_eq_without_eq` (nursery) |
| `fn f(v: &Vec<T>)`, `&String`, `&Box<T>` | `&[T]`, `&str`, `&T` | `clippy::ptr_arg`, `clippy::borrowed_box` |
| bounds both inline and in `where` for one param | pick one place | `clippy::multiple_bound_locations` |
| `T: Clone + Clone`, repeated bounds | deduplicate | `clippy::trait_duplication_in_bounds` (nursery) |
| `struct S<T: Trait>` bounds on the type | bounds on impls/functions | API guidelines (C-STRUCT-BOUNDS) |
| `Deref` to fake inheritance | composition + explicit delegation, or a trait | std docs on `Deref` |
| `Box<dyn Trait>` param when you don't store it | `&dyn Trait` or `impl Trait` | — |
| `map.get(&key.to_string())` | `map.get(key)` via `Borrow` | — |

API-guideline items worth knowing by name (rust-lang.github.io/api-guidelines):
**C-COMMON-TRAITS** (eagerly implement `Debug`, `Clone`, `Eq`, `Hash`, `Default`, ... where they make sense),
**C-CONV-TRAITS** (use `From`/`AsRef`/...), **C-SEALED** (sealed traits),
**C-OBJECT** (traits that may be used as objects should be dyn compatible), **C-GENERIC** (minimize
assumptions with generics), **C-DEREF** (only smart pointers implement `Deref`), **C-SEND-SYNC**.

---

## 6. Performance notes

* **Generics are zero-cost at runtime** and cost at compile time: code size grows with the number of
  instantiations. Watch `cargo build --timings` and `cargo llvm-lines`. Use the inner-function trick and
  `&dyn` on cold paths.
* **A vtable call** is an indirect call: typically a few cycles when predicted, but it **prevents inlining**,
  which is the real cost. No inlining means no constant propagation or vectorization across the call. In a
  tight loop over `Vec<Box<dyn Shape>>`, that can be 2–10x slower than a monomorphized loop over `Vec<Circle>`.
  Measure (module 13 covers criterion and `std::hint::black_box`).
* **`Box<dyn Trait>` = heap allocation + pointer chasing.** A `Vec<Box<dyn T>>` scatters objects across the heap
  (cache misses). Alternatives: enum dispatch (`Vec<AnyShape>`, contiguous, no vtable), or one `Vec` per
  concrete type ("struct of arrays"), which is how ECS game engines do it.
* **Fat pointers are 16 bytes.** A `Vec<&dyn T>` is twice the size of a `Vec<&T>`. `Option<Box<dyn T>>` is free
  (niche).
* **Dyn calls on a `&dyn` param** are a reasonable way to cut monomorphization of big functions while
  keeping a generic front-end: `pub fn run<W: Write>(mut w: W) { run_dyn(&mut w) }` with `fn run_dyn(w: &mut dyn Write)`.
* **Hashing**: implementing `Hash` by hashing a normalized form *without allocating* (ex07) matters in hot maps.
  `Borrow` lookups avoid allocating a key per query.
* **Operators on `Copy` types** pass by value. For a 16-byte `Vector2` that's in registers: free.
  For a 4 KB matrix, use references (`&a * &b`) or `*=`-style in-place ops.

---

## 7. Common compiler errors (reproduced in `broken/`)

| Code | Message (rustc 1.100) | Typical cause | Fix | File |
|---|---|---|---|---|
| E0369 | binary operation `>` cannot be applied to type `&T` | generic used without bound | add `T: PartialOrd` | b01 |
| E0277 | the size for values of type `dyn Shape` cannot be known | implicit `Sized` on `impl Trait`/`T` | `T: ?Sized` | b02 |
| E0277 | `P` doesn't implement `std::fmt::Display` | missing trait impl for a bound | implement or derive the trait | — |
| E0117 | only traits defined in the current crate can be implemented for types defined outside of the crate | orphan rule | newtype | b03 |
| E0599 | the method `clone` exists for struct `Id<User>`, but its trait bounds were not satisfied | derive added `T: Clone` | manual impl | b04 |
| E0599 | no method named `shout` found ... items from traits can only be used if the trait is in scope | trait not imported | `use path::Trait;` | — |
| E0119 | conflicting implementations of trait `Describe` for type `i32` | overlaps a blanket impl | newtype / redesign | b05 |
| E0038 | the trait `Animal` is not dyn compatible | `Sized` supertrait, generic method, `Self` return | `where Self: Sized`, `&dyn` params, `clone_box` | b06 |
| E0308 | `if` and `else` have incompatible types | RPIT with two concrete types | `Box<dyn>` or enum | b07 |
| E0502 | cannot borrow `v` as mutable ... (note: Rust 2024 adjusted the `impl Trait` lifetime capture rules) | RPIT captures the input lifetime | `+ use<>` | b08 |
| — | lifetime may not live long enough | `Box<dyn Trait>` is `+ 'static` by default | `Box<dyn Trait + 'a>` | b09 |
| E0034 | multiple applicable items in scope | two traits, same method name | `<T as Trait>::m(&x)` | — |
| E0283 | type annotations needed | `let x = 5u8.into();` (many `From` impls) | annotate `let x: u32 = ...` | — |
| E0184 | the trait `Copy` cannot be implemented for this type; the type has a destructor | `Copy` + `Drop` | pick one | — |
| E0207 | the type parameter `U` is not constrained by the impl trait, self type, or predicates | `impl<T, U> W<T>` | remove `U` or use it | — |
| E0107 | function takes 0 generic arguments but 1 generic argument was supplied | turbofish on `impl Trait` arg | use a named generic | — |

Run each broken file with `rustc --edition 2024 --crate-type lib broken/bNN_*.rs`. Fix it, then compare with
`solutions/src/broken_fixed/bNN_*.rs`, which explains *why*.

---

## 8. Day-by-day plan (9 days, 1.5–3 h/day)

Drills are in `drills.md` (D1–D12). "Review" means redoing earlier modules' drills from a blank file, timed.

| Day | Read (30–45m) | Exercises (45–60m) | Drills (15–30m) | Extra |
|---|---|---|---|---|
| 1 | 1, 2, 3.1–3.2 | ex01 (shapes), ex05 (bounds) | D1, D2 | broken b01, b02. Review: M05 drills |
| 2 | 3.3–3.4 (impl Trait, 2024 capture, monomorphization) | ex04 (Stack), ex16 (predict sizes: predict **before** running) | D3 + D1 | broken b07, b08 |
| 3 | 3.5–3.7 (dyn, vtables, dyn compatibility, choosing) | ex09 (plugin registry) | D4 + D2 | broken b06, b09. Review: M04 drills |
| 4 | 3.14 (Debug/Display/Clone/Default/Eq/Ord/Hash) | ex02 (Display/FromStr), ex06 (Ord), ex07 (Hash) | D5, D6 + D3 | project milestone 1 |
| 5 | 3.15 (conversions, Borrow) | ex08 (conversions), ex12 (Borrow) | D7 + D1, D4 (day-3 and day-5 repeats) | broken b04 |
| 6 | 3.16 (Deref, Drop, Iterator, operators) | ex03 (Vector2 ops), ex13 (newtypes) | D8 + D5, D6 | project milestone 2. Review: M03 drills |
| 7 | 3.8–3.10 (assoc types, supertraits, upcasting, coherence) | ex14 (assoc types), ex15 (upcasting) | D9, D10 + D2, D7 | broken b03, b05 |
| 8 | 3.11–3.13 (generic structs, PhantomData, ext/sealed, markers) | ex10 (extension traits), ex11 (sealed units) | D11 + D1, D3 (day-7 repeats) + D8 | project milestone 3 |
| 9 | 4–7 (under the hood, idioms, perf, errors), 9 | ex17 (const matrix), ex18 (dyn surgery) | D12 + D9, D10 | project milestone 4, redo all `broken/` from memory |

Spaced repetition continues after this module: repeat each drill on days 14 and 30 after you first did it,
interleaved with module 07+ work (`drills.md` has the schedule). If a day runs long, cut project time, not
drills.

---

## 9. Self-check questions

1. What is the size of `&dyn Display` on a 64-bit target, and what are its two halves?
   <details><summary>Answer</summary>16 bytes: a pointer to the data and a pointer to the vtable for (concrete type, `Display`). The vtable holds drop glue, size, align, and the method pointers (current rustc layout, unspecified).</details>

2. `fn f(x: &impl Shape)` rejects `&dyn Shape`. Why, and what's the fix?
   <details><summary>Answer</summary>`impl Shape` in argument position is an anonymous type parameter with an implicit `Sized` bound, and `dyn Shape` is unsized. Write `fn f<S: Shape + ?Sized>(x: &S)`.</details>

3. Name four things that make a trait dyn-incompatible, and the escape hatch for methods.
   <details><summary>Answer</summary>A `Sized` supertrait (e.g. `Clone`), generic methods, `Self` in argument/return position (other than the receiver), associated consts, GATs, `impl Trait` returns / `async fn`, methods without a dispatchable receiver. Adding `where Self: Sized` to a method excludes it from the vtable.</details>

4. When do you choose an associated type over a generic trait parameter?
   <details><summary>Answer</summary>When the implementing type determines the other type uniquely (one `Item` per iterator). Use a generic parameter when one type can implement the trait for many types (`From<T>`, `Add<Rhs>`), and the caller chooses.</details>

5. Why does `HashMap<String, V>` let you `get("key")` with a `&str`, and why couldn't it use `AsRef`?
   <details><summary>Answer</summary>`get<Q: ?Sized>(&self, k: &Q) where K: Borrow<Q>, Q: Hash + Eq`. `String: Borrow<str>`. `Borrow` promises that the borrowed form has identical `Hash`/`Eq`/`Ord`, so hashing the `&str` finds the `String` key. `AsRef` makes no such promise.</details>

6. You derive `Hash` and hand-write a case-insensitive `PartialEq`. What breaks?
   <details><summary>Answer</summary>`"A" == "a"` but they hash differently, so `HashSet`/`HashMap` place them in different buckets: duplicates, failed lookups. Equal values must hash equal. Clippy: `derived_hash_with_manual_eq`.</details>

7. In edition 2024, what does `fn f(x: &str) -> impl Iterator<Item = char>` capture, and how do you say it captures nothing?
   <details><summary>Answer</summary>It captures all generic parameters in scope, including the elided lifetime of `x`, so the result is treated as borrowing `x`. `-> impl Iterator<Item = char> + use<>` declares it captures nothing (the compiler verifies).</details>

8. Why is `impl Display for Vec<String>` illegal but `impl Mul<Vector2> for f64` legal?
   <details><summary>Answer</summary>Orphan rule: an impl needs a local trait or a local type in an allowed position. The first has neither. In the second, the local `Vector2` appears as the trait's type parameter, which counts.</details>

9. Why can't you write `impl Describe for i32` next to `impl<T: Debug> Describe for T`?
   <details><summary>Answer</summary>Overlap: `i32: Debug`, so both apply. Coherence demands one impl per (trait, type). Stable Rust has no specialization (E0119).</details>

10. `#[derive(Clone, Copy)] struct Id<T> { raw: u64, _m: PhantomData<T> }`: is `Id<String>` `Copy`?
    <details><summary>Answer</summary>No. The derive generated `impl<T: Copy> Copy for Id<T>`, and `String` isn't `Copy`. Write `impl<T> Clone for Id<T> { fn clone(&self) -> Self { *self } }` and `impl<T> Copy for Id<T> {}` by hand.</details>

11. When is `Deref` appropriate, and why is "Deref for inheritance" an anti-pattern?
    <details><summary>Answer</summary>For smart pointers/wrappers whose target is their natural contents (`Box<T>`, `String`, `SortedVec → [T]`). As inheritance, it surprises readers, doesn't make the wrapper implement the inner type's traits (generic code won't accept it), and leaks the inner API. Use composition with explicit delegation or a trait.</details>

12. You have `Vec<Box<dyn Shape>>` in a hot loop and profiling shows it's slow. Give two redesigns.
    <details><summary>Answer</summary>(1) Enum dispatch: `enum AnyShape { Circle(..), Rect(..) }` implementing `Shape` with `match`: contiguous, no heap, inlinable. (2) Separate homogeneous vectors per type (`Vec<Circle>`, `Vec<Rect>`) processed with generic code. Both remove the vtable call and pointer chasing.</details>

13. What is trait upcasting, and since which Rust version is it stable?
    <details><summary>Answer</summary>Coercing `&dyn Sub` to `&dyn Super` (also `Box`, `Rc`, `Arc`) when `trait Sub: Super`. Stable since 1.86. It enables `&dyn MyTrait → &dyn Any` for downcasting when `MyTrait: Any`.</details>

14. Why should `Box<dyn Animal>`'s `Clone` impl call `(**self).clone_box()` and not `self.clone_box()`?
    <details><summary>Answer</summary>`self` is `&Box<dyn Animal>`. Today `self.clone_box()` also works: `Box<dyn Animal>` is not `Animal`, so method lookup auto-derefs to `dyn Animal` and uses its vtable. But codebases often add a forwarding `impl Animal for Box<dyn Animal>` later. Then the blanket impl makes `Box<dyn Animal>: CloneAnimal` (it is `Animal + Clone + 'static`), `self.clone_box()` resolves to the Box's own impl, which calls `Box::clone`, which calls `self.clone_box()`... infinite recursion. `(**self)` pins the call to the inner `dyn Animal`. Calling `self.clone()` inside `clone` is the same bug in its most direct form.</details>

---

## 10. Further reading

* *The Rust Programming Language* ("the Book"): ch. 10 (Generic Types, Traits, and Lifetimes), ch. 18
  (Object-Oriented Programming Features: trait objects), ch. 20 "Advanced Traits" / "Advanced Types".
* *The Rust Reference*: "Traits" (including the dyn-compatibility section), "Trait objects",
  "Implementations" (orphan rules / coherence), "Method call expressions", "Type coercions".
* *Rust API Guidelines*: chapters on Interoperability (C-COMMON-TRAITS, C-CONV-TRAITS), Future proofing
  (C-SEALED, C-STRUCT-BOUNDS), Flexibility (C-GENERIC, C-OBJECT).
* *The Rust Edition Guide*: "Rust 2024 → RPIT lifetime capture rules".
* std docs: `std::cmp`, `std::ops`, `std::convert`, `std::borrow::Borrow`, `std::ops::Deref`, `std::any`,
  `std::marker::PhantomData`.
* Jon Gjengset, *Rust for Rustaceans*, ch. 2 (Types: layout, traits and trait bounds, dispatch) and ch. 3
  (Designing Interfaces).
* Jon Gjengset, *Crust of Rust: Dispatch and Fat Pointers* (YouTube).
* *The Rustonomicon*: "Exotically Sized Types" (DSTs, ZSTs), "PhantomData".
* Next: module 07 (lifetimes: `+ 'a` on trait objects, HRTBs), module 08 (smart pointers: `Rc<dyn T>`,
  `Deref` in practice), module 12 (advanced trait and type-level design, const generics in depth).
