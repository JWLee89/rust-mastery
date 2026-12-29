# Module 12 — Macros, Advanced Types & Type-Level Design

> Prerequisites: Module 03 (enums, patterns), Module 05 (closures), Module 06 (traits, generics,
> `dyn`), Module 07 (lifetimes, HRTBs), Module 11 (layout, `size_of`). This module teaches two
> tools for removing whole classes of bugs and boilerplate: **macros** generate code you would
> otherwise copy and paste, and **type-level design** turns runtime checks into compile errors.
>
> **Files:** `exercises/` (17 graded exercises: `cargo test -p m12-exercises ex08`), `broken/`
> (10 "make it compile" files: `rustc --edition 2024 --crate-type lib broken/b04_typestate.rs`,
> with fixed and explained versions in `solutions/src/broken_fixed/`), [drills.md](drills.md),
> [project.md](project.md).

## 1. Why this matters

When you write a system by hand from requirements, two kinds of bugs show up again and again:
*copy-paste drift* (twelve near-identical `impl` blocks, one of them subtly wrong) and *protocol
violations* (sending a request before the URL is set, adding meters to feet, multiplying a 2×3
matrix by a 2×3 matrix). Rust gives you a tool for each. `macro_rules!` generates repetitive code
from one source of truth. The type system, used deliberately through newtypes, `PhantomData`
markers, typestate, const generics and GATs, makes invalid states *unrepresentable*, so the
compiler rejects the bug before a test could catch it. std itself is built this way: every integer
type's methods come from one macro (`library/core/src/num/mod.rs`), `Vec<T>` is two words plus a
length thanks to `PhantomData`, and `[T; N]` APIs are const generic. Senior Rust engineers reach for
these tools *sparingly and precisely*. This module teaches both the mechanics and the judgment.

## 2. Mental model / intuition first

### 2.1 Macros are functions from tokens to tokens, run inside the compiler

A `macro_rules!` macro is a `match` expression the compiler runs **before type checking**. Its
input is a stream of *token trees*, it pattern-matches them against its arms from top to bottom,
and the first arm that matches is *transcribed* into new tokens, which are parsed as if you had
typed them.

```text
 source text ──lex──▶ token trees ──macro expansion (repeat until no macros left)──▶ AST
                                     │
                                     ▼
              hashmap!{ "a" => 1 }   matches arm ($($k:expr => $v:expr),*)
                                     transcribes {{ let mut map = ...; map.insert("a", 1); map }}
                                     │
                                     ▼
                     name resolution ─▶ type checking ─▶ borrow checking ─▶ codegen
```

Three consequences fall out of this picture:

1. Macros know **nothing about types**. `$e:expr` means "something that parses as an expression",
   not "an `i32`". Type errors in a macro's output show up *after* expansion, pointing into it.
2. Macros can do what functions can't: take a **variable number** of arguments of **different
   types**, accept **custom syntax** (`key => value`), and generate **items** (structs, impls,
   functions).
3. Macros run at compile time, so their "runtime cost" is zero. Their real cost is compile time
   and readability.

A **token tree** (`tt`) is either a single token (`foo`, `+`, `42`, `"s"`, `'a`) or a group
delimited by `()`, `[]` or `{}` together with everything inside it. `(a b) [c]` is two token
trees. Delimiters always come in balanced pairs, which is why a macro can never receive "half a
block".

### 2.2 Types as compile-time facts

The second half of the module is about encoding facts in types:

```text
   runtime check                          type-level fact
   ─────────────                          ───────────────
   if url.is_none() { panic!() }    ──▶   RequestBuilder<HasUrl, M>::build()
   assert_eq!(a.cols, b.rows)       ──▶   impl Mul<Matrix<C, K>> for Matrix<R, C>
   assert!(unit_a == unit_b)        ──▶   impl Add for Length<U>   (same U on both sides)
   let id: u64 // user or order?    ──▶   struct UserId(u64);  struct OrderId(u64);
```

The key insight: **a type parameter that has no runtime data costs nothing**. `Length<Meters>`
is exactly an `f64` in memory; the `Meters` lives only in the compiler's head. Zero-sized types
(ZSTs) and `PhantomData` let you attach arbitrarily rich information to values for free.

```text
 Length<Meters> in memory:            RequestBuilder<HasUrl, Get> in memory:
 ┌────────────────┐                   ┌──────────────────────────────┐
 │ value: f64 (8) │                   │ url: HasUrl(String)    (24)  │
 └────────────────┘                   │ method: Get             (0)  │  ← ZST: no bytes
 unit: PhantomData<Meters> (0 bytes)  │ headers: Vec<..>       (24)  │
                                      │ body: Option<String>   (24)  │
                                      └──────────────────────────────┘
```

## 3. Core concepts

### 3.1 `macro_rules!` anatomy

```rust
macro_rules! hashmap {
    //   matcher                              transcriber
    ($($k:expr => $v:expr),* $(,)?) => {{
        let mut map = ::std::collections::HashMap::new();
        $( map.insert($k, $v); )*
        map
    }};
}

fn main() {
    let m = hashmap! { "a" => 1, "b" => 2, };
    assert_eq!(m["b"], 2);
}
```

* `$k:expr` captures a *metavariable* `k` with *fragment specifier* `expr`.
* `$( ... ),*` is a **repetition**: zero or more, separated by `,`. Other operators: `+` (one or
  more) and `?` (zero or one, no separator allowed). `$(,)?` is the idiom for an optional trailing
  comma.
* In the transcriber, `$( map.insert($k, $v); )*` repeats once per captured pair. Every
  metavariable used inside a repetition must have been captured at the **same depth** (see
  `broken/b01`: "variable `v` is still repeating at this depth").
* Double braces `{{ ... }}`: the outer pair delimits the transcriber, the inner pair is a block
  expression, so the whole expansion is *one* expression with its own scope.
* You can invoke a macro with `()`, `[]` or `{}`. Convention: `vec![...]` for lists, `println!(...)`
  for function-like calls, `macro! { ... }` for item-generating macros. Item position requires
  `;` after `()`/`[]` invocations but not after `{}`.

**What the compiler actually does:** run `cargo expand` (crate `cargo-expand`, needs nightly
internally) or `rustc -Zunpretty=expanded` on nightly to see the output. The example above expands
to plain code with no trace of the macro:

```rust,ignore
let m = {
    let mut map = ::std::collections::HashMap::new();
    map.insert("a", 1);
    map.insert("b", 2);
    map
};
```

### 3.2 Fragment specifiers

| Specifier | Matches | Typical use |
|---|---|---|
| `expr` | an expression (edition 2024: also `const { }` blocks and `_`) | values |
| `expr_2021` | an expression with the edition-2021 rules (no `const {}`/`_`) | compatibility |
| `ident` | an identifier or keyword-like name (`foo`, `self`) | names of generated items |
| `ty` | a type (`Vec<u8>`, `&'a str`) | impl targets |
| `tt` | one token tree | forwarding anything, munchers |
| `pat` | a pattern, including top-level `A \| B` (edition 2021+) | `matches!`-like macros |
| `pat_param` | a pattern without top-level `\|` | closures-like syntax |
| `literal` | a literal, optionally preceded by `-` (`-2` is one literal) | numbers, strings |
| `block` | a `{ ... }` block | bodies |
| `path` | a path (`std::fmt::Display`, `Vec::<u8>::new`) | trait names |
| `item`, `stmt` | an item / a statement | wrapping definitions |
| `meta` | the inside of an attribute (`derive(Debug)`, `doc = ".."`) | forwarding `#[...]` |
| `vis` | a visibility, possibly empty (`pub`, `pub(crate)`, nothing) | generated structs |
| `lifetime` | `'a` | generic code generation |

Two rules you will hit immediately:

**Captured fragments are opaque.** Once `2 + 3` is captured as `$e:expr`, it is a single AST node;
transcribing `$e * $e` produces `(2 + 3) * (2 + 3)`, not `2 + 3 * 2 + 3` as a C preprocessor
would. You also can't re-match a captured `expr` against literal tokens later (only `tt`, `ident`
and `lifetime` captures can be inspected again by another macro).

**Follow-set restrictions.** To stay forward compatible, some fragments may only be followed by
certain tokens. An `expr` or `stmt` may only be followed by `=>`, `,` or `;`:

```text
error: `$e:expr` is followed by `+`, which is not allowed for `expr` fragments
 --> d.rs:1:29
  |
1 | macro_rules! bad { ($e:expr + 1) => { $e }; }
  |                             ^ not allowed after `expr` fragments
  |
  = note: allowed there are: `=>`, `,` or `;`
```

`ty` and `path` may be followed by `=>`, `,`, `=`, `|`, `;`, `:`, `>`, `>>`, `[`, `{`, `as`,
`where`, or a `block` fragment. `tt`, `ident`, `literal` and `lifetime` may be followed by anything.

When nothing matches, the error tells you exactly where matching stopped:

```text
error: no rules expected `;`
 --> a.rs:2:27
  |
1 | macro_rules! two { ($a:expr, $b:expr) => { $a + $b }; }
  | ---------------- when calling this macro
2 | pub fn f() -> i32 { two!(1; 2) }
  |                           ^ no rules expected this token in macro call
  |
note: while trying to match `,`
```

### 3.3 Multiple arms, recursion and internal rules

Arms are tried **top to bottom; the first match wins**, with no backtracking inside an arm once a
fragment parser has committed. Put specific arms first:

```rust
macro_rules! max_of {
    ($x:expr $(,)?) => { $x };
    ($x:expr, $($rest:expr),+ $(,)?) => { ::core::cmp::max($x, max_of!($($rest),+)) };
}

fn main() {
    assert_eq!(max_of!(3, 9, 2), 9);
}
```

Macros may call themselves. Each recursive call is one more level of expansion depth, limited by
`#![recursion_limit = "128"]` (the default). A naive token counter blows it on long inputs:

```text
error: recursion limit reached while expanding `count_tts!`
 --> b.rs:3:43
  |
3 |       ($head:tt $($tail:tt)*) => { 1usize + count_tts!($($tail)*) };
  |                                             ^^^^^^^^^^^^^^^^^^^^^
```

**Internal rules** are arms only the macro itself is meant to call. By convention they start with
`@name`, a token sequence no reasonable user input begins with. They must come **before** catch-all
arms, or the catch-all would swallow them:

```rust
macro_rules! count {
    (@unit $t:tt) => { () };
    ($($t:tt)*) => { <[()]>::len(&[$(count!(@unit $t)),*]) };
}

const N: usize = count!(a b c d); // no recursion depth problem, and a const expression
fn main() { assert_eq!(N, 4); }
```

`<[()]>::len` is a `const fn`, and an array of `()` occupies zero bytes, so this costs nothing at
runtime and works for thousands of tokens (exercise ex03).

### 3.4 The tt muncher

A **tt muncher** processes its input a few tokens at a time: match a prefix, emit or accumulate
something, recurse on the rest. Combined with an **accumulator** (state carried in a delimited
group through the recursion), it can parse surprisingly rich syntax. Exercise ex08 builds an RPN
calculator that compiles `rpn!(2 3 + 4 *)` into `((2 + 3) * 4)`:

```text
rpn!(@go [] 2 3 + 4 *)            stack is carried in [...], top first
rpn!(@go [2] 3 + 4 *)             literal: push
rpn!(@go [3, 2] + 4 *)            literal: push
rpn!(@go [(2 + 3)] 4 *)           operator: pop b=3, a=2, push (a + b)
rpn!(@go [4, (2 + 3)] *)
rpn!(@go [((2 + 3) * 4)])         one value left, no tokens: done
```

Munchers are powerful but **quadratic**: every step re-matches the remaining input against every
arm. Keep inputs short, keep arms few, and prefer "one repetition pass" designs (like `count!`
above) when possible. Emit `compile_error!("...")` from a fallback arm to give users a real
message instead of "no rules expected".

### 3.5 Hygiene: whose `x` is it?

`macro_rules!` is **partially hygienic** ("mixed-site hygiene"): *local variables and labels*
created inside a macro live in the macro's own syntax context, so they never clash with the
caller's names, and the macro can't see the caller's locals unless they are passed in.

```rust
macro_rules! with_a {
    ($e:expr) => {{
        let a = 10;
        $e + a // this `a` is the macro's
    }};
}

fn main() {
    let a = 1;
    assert_eq!(with_a!(a * 2), 12); // caller's a (1*2) + macro's a (10). C would give 30.
}
```

Conversely, `broken/b02` shows a macro that tries to touch `count` without being given it: E0425,
because the `count` written inside the macro resolves in the macro's context. The fix is to pass
the identifier in (`bump!(count)`), which makes it a call-site token.

What is **not** hygienic: items (functions, structs, `impl`s), paths, and macro names resolve at
the *call site*. A macro that defines `fn helper()` puts `helper` into the caller's module. That's
why exported macros refer to everything by absolute path:

* `::std::vec::Vec`, `::core::result::Result`, never bare `Vec` (the caller may have shadowed it);
* `$crate::path::to::helper` for items in the defining crate. `$crate` expands to the defining
  crate's root path whether the macro is used in that crate or downstream;
* fully qualified trait calls like `::std::string::ToString::to_string(&$e)`, because method syntax
  `$e.to_string()` can be hijacked by an inherent method on the caller's type (exercise ex02).

### 3.6 Scoping and export

`macro_rules!` macros are **textually scoped** by default: a macro exists only *after* its
definition in source order, including inside child modules declared after it (`broken/b03`). Two
ways to make one usable elsewhere:

```rust
// 1. Crate-internal, path-based: re-export the macro like an item (since 2018).
macro_rules! sq { ($e:expr) => { $e * $e }; }
pub(crate) use sq;               // now `crate::sq!(3)` works from any module

// 2. Public: `#[macro_export]` places the macro at the CRATE ROOT, regardless of the module it is
//    written in. Downstream: `use my_crate::hashmap;` or `my_crate::hashmap!{...}`.
#[macro_export]
macro_rules! hashmap { () => { ::std::collections::HashMap::new() }; }

fn main() {
    let _m: std::collections::HashMap<u8, u8> = crate::hashmap!();
    let _ = crate::sq!(3);
}
```

An exported macro's helper functions must be `pub` (the expansion lives in the *caller's* crate)
but are implementation details: mark them `#[doc(hidden)]` and call them through `$crate`. That's
what std, serde and tokio do (exercise ex05).

### 3.7 Common std macros, dissected

Reading std's macros (`library/core/src/macros/mod.rs`, `library/alloc/src/macros.rs`,
`library/std/src/macros.rs`) is the fastest way to learn idiomatic macro writing.

**`vec!`** has three arms. The list form builds the array directly in a box and converts it, so
there is exactly one allocation and no growth:

```rust,ignore
// library/alloc/src/macros.rs (simplified)
macro_rules! vec {
    () => ( $crate::vec::Vec::new() );
    ($elem:expr; $n:expr) => ( $crate::vec::from_elem($elem, $n) ); // clones elem n-1 times
    ($($x:expr),+ $(,)?) => ( <[_]>::into_vec($crate::boxed::box_new([$($x),+])) );
}
```

`vec![x; n]` evaluates `x` once and needs `T: Clone`. Since `Box<[T]> -> Vec<T>` is free, the list
form yields `len == capacity`.

**`println!` / `format_args!`:** `println!("{} {x}", a)` expands to
`$crate::io::_print($crate::format_args_nl!("{} {x}", a))`. `format_args!` is a *compiler
built-in*: it parses the format string at compile time (that's why a wrong placeholder is a compile
error) and produces a `fmt::Arguments<'_>`, a struct of borrowed pieces and argument references.
It allocates nothing. Every formatting macro (`format!`, `write!`, `panic!`, `assert!` messages,
`log`/`tracing` macros) funnels through it. `format!` is the one that allocates a `String`.

**`write!`** is duck-typed: `write!(dst, ...)` expands to `dst.write_fmt(format_args!(...))`. No
trait is named, so it works with `fmt::Write` (String, `Formatter`) and `io::Write` (files,
`Vec<u8>`), whichever `write_fmt` method resolves; you must import the trait.

**`matches!`** is three lines:

```rust,ignore
macro_rules! matches {
    ($expression:expr, $pattern:pat $(if $guard:expr)? $(,)?) => {
        match $expression {
            $pattern $(if $guard)? => true,
            _ => false
        }
    };
}
```

**`assert!` / `assert_eq!`:** `assert!` is built into the compiler (it stringifies the condition
for the message: `assertion failed: x > 10`). `assert_eq!` is a `macro_rules!` macro that
evaluates each side once by matching on references, `match (&$left, &$right) { (left_val,
right_val) => if !(*left_val == *right_val) { ... } }`. Matching on references means the
arguments are not moved, and using `match` instead of `let` keeps temporaries in the scrutinee
alive for the whole comparison. You rebuild both in ex05 and ex09.

Other built-ins worth knowing: `stringify!` (tokens to a string literal, at compile time),
`concat!` (literals to one literal), `include_str!`/`include_bytes!` (embed a file), `env!`
(compile-time environment variable), `cfg!` (a `bool` from a `cfg` predicate), `compile_error!`,
`file!`/`line!`/`column!`, `todo!`/`unimplemented!`/`unreachable!`, `dbg!` (returns its
argument, prints to stderr with file and line).

### 3.8 Procedural macros (overview)

Procedural macros are Rust functions, compiled as a separate crate with `proc-macro = true`, that
the compiler loads and calls during expansion. They receive and return a
`proc_macro::TokenStream`. Three kinds:

```rust,ignore
// 1. Derive: adds items next to a struct/enum. Cannot modify the input.
#[proc_macro_derive(Builder, attributes(builder))]
pub fn derive_builder(input: TokenStream) -> TokenStream { /* ... */ }
// use: #[derive(Builder)] struct Command { ... }

// 2. Attribute: receives the attribute args and the item, returns a replacement item.
#[proc_macro_attribute]
pub fn route(attr: TokenStream, item: TokenStream) -> TokenStream { /* ... */ }
// use: #[route(GET, "/")] fn index() {}

// 3. Function-like: looks like macro_rules! at the call site, but arbitrary Rust code inside.
#[proc_macro]
pub fn sql(input: TokenStream) -> TokenStream { /* ... */ }
// use: sql!(SELECT * FROM users)
```

In practice nobody manipulates raw `TokenStream`s. The ecosystem standard is **`syn`** (parses
tokens into a typed Rust AST: `DeriveInput`, `ItemFn`, `Expr`...) and **`quote`** (a `quote!`
macro that turns Rust-like templates with `#var` interpolation back into tokens), plus
`proc-macro2` (a wrapper usable outside the compiler, which makes proc-macro logic unit-testable).
A derive typically does: `let input = syn::parse_macro_input!(input as DeriveInput);` → walk
`input.data` → `quote! { impl #name { ... } }.into()`. Report errors with `syn::Error::new_spanned
(tokens, "msg").to_compile_error()` so they point at the user's code.

Costs: a proc-macro crate and `syn` must be compiled before your crate (a noticeable clean-build
cost), and the compiler runs arbitrary code at build time. Use `macro_rules!` when it suffices;
reach for proc macros when you need to inspect a type definition (derives), rewrite functions
(attributes), or parse a non-Rust grammar. David Tolnay's `proc-macro-workshop` repository is the
canonical hands-on path; this module's exercises stay std-only, so proc macros are covered in
prose.

### 3.9 Macros vs generics vs functions

Use the least powerful tool that works:

1. **A function.** Type-checked, debuggable, documented, IDE-friendly.
2. **A generic function or trait.** When the same logic applies to many types.
3. **`macro_rules!`.** When you need: variadic or heterogeneous arguments (`strings!["a", 'b',
   3]`); new syntax (`key => value`); generating items that generics can't express (an `impl` per
   primitive type, as in ex04; a type plus its `Display`/`FromStr`, as in ex07); capturing source
   text (`stringify!`), file/line, or control flow in the caller (`?`-like early returns).
4. **A proc macro.** When you must inspect a type's fields or rewrite an item.

A common, healthy split: **macros produce impls, generics consume them.** `impl_zero!` stamps out
`Zero` for twelve numeric types; `fn sum<T: Zero + Add>` works for all of them.

### 3.10 Newtypes and type aliases

A **newtype** is a one-field tuple struct: `struct UserId(u64);`. It is a *distinct* type (you
can't pass an `OrderId` where a `UserId` is expected), it lets you implement foreign traits for
foreign types (orphan rule, E0117: `impl Display for Vec<String>` is illegal,
`impl Display for CommaList` is fine), and it lets you restrict an API (an `Email` that can only
be built through validation). With `#[repr(transparent)]` it has exactly the inner type's layout
and ABI. Cost: zero bytes, zero instructions; the boilerplate is what ex06's `newtype!` removes.

A **type alias** is only a new *name*: `type Kilometers = f64;` does not stop you adding it to a
`Meters` alias of `f64`. Use aliases to shorten long types and to fix a parameter:

```rust
use std::convert::Infallible;

#[derive(Debug)]
pub enum ParseError { Empty }

// The std::io::Result pattern, with a default that callers may override.
pub type Result<T, E = ParseError> = std::result::Result<T, E>;

pub type Callback = Box<dyn Fn(&str) -> usize + Send + Sync>;

pub fn parse(s: &str) -> Result<u8> { s.parse().map_err(|_| ParseError::Empty) }
pub fn never_fails() -> Result<u8, Infallible> { Ok(1) }
fn main() {}
```

Don't use an alias where you wanted a newtype (clippy can't help you; the type checker treats the
alias and the original as the same type).

### 3.11 The never type `!` and uninhabited types

`!` is the type of expressions that never produce a value: `panic!()`, `loop {}` without `break`,
`return`, `continue`, `break`, `std::process::exit()`. Because no value of type `!` exists, `!`
**coerces to every type**, which is why this type-checks:

```rust
fn parse_all(lines: &[&str]) -> u32 {
    let mut total = 0;
    for line in lines {
        let Ok(n) = line.parse::<u32>() else { continue }; // `continue: !` coerces to u32
        total += n;
    }
    total
}

fn fatal(msg: &str) -> ! { panic!("fatal: {msg}") }

fn main() {
    let d: u32 = match "7".parse() { Ok(n) => n, Err(_) => fatal("bad") };
    assert_eq!(parse_all(&["1", "x", "2"]) + d, 10);
}
```

Writing `!` as a type is stable in function return position; using it everywhere (e.g. `Result<T,
!>`) still needs the unstable `never_type` feature, so stable code uses
`std::convert::Infallible`, an enum with **no variants**. An uninhabited type takes part in
layout optimization: `Result<u32, Infallible>` is 4 bytes (no tag needed, `Err` can't exist) and
`Option<Infallible>` is 0 bytes. You can eliminate the impossible case with an empty match:
`Err(never) => match never {}`, and since Rust 1.82 you can simply omit arms for uninhabited
variants: `let Ok(x) = r;`. Edition 2024 also changed the *never type fallback*: an unconstrained
diverging expression now falls back to `!` rather than `()`.

### 3.12 Dynamically sized types and `?Sized`

Most types have a size known at compile time. **DSTs** don't: `str`, `[T]`, `dyn Trait`, and any
struct whose *last* field is a DST. You can only handle them behind a pointer, and that pointer is
**fat**: data address plus metadata (a length for slices and `str`, a vtable pointer for `dyn`).

```text
&u8            ┌──────┐                       8 bytes
               │ ptr  │
               └──────┘
&[u8] / &str   ┌──────┬──────┐                16 bytes
               │ ptr  │ len  │
               └──────┴──────┘
&dyn Debug     ┌──────┬────────┐              16 bytes      vtable: drop_in_place, size, align,
               │ ptr  │ vtable │───────────▶                       Debug::fmt, ...
               └──────┴────────┘
Box<str>       ptr + len (16)   vs   String: ptr + cap + len (24)
```

Every generic parameter has an implicit `Sized` bound. `T: ?Sized` removes it ("T may or may not
be sized"), which is required to accept `str` or `dyn Trait` through `&T`:

```rust
use std::fmt::Debug;

fn show<T: ?Sized + Debug>(t: &T) -> String { format!("{t:?}") }

// A custom DST: the last field is unsized when T = [u8].
struct Tagged<T: ?Sized> { tag: u32, data: T }

fn main() {
    assert_eq!(show("hi"), "\"hi\"");          // T = str
    assert_eq!(show(&[1, 2][..]), "[1, 2]");   // T = [i32]
    let t = Tagged { tag: 1, data: [1u8, 2, 3] };
    let u: &Tagged<[u8]> = &t;                // unsizing coercion: pointer gains len = 3
    assert_eq!(u.tag as usize + u.data.len(), 4);
}
```

Without `?Sized`, `shout(s)` with `s: &str` fails with E0277, "the size for values of type `str`
cannot be known at compilation time" (`broken/b06`). The idiomatic owned forms of DSTs are
`Box<str>`, `Box<[T]>`, `Rc<str>`, `Arc<[T]>`: one allocation, no spare capacity, ideal for data
that never changes after construction (ex11).

### 3.13 Const generics

A const parameter makes a *value* part of a type: `struct Matrix<const R: usize, const C: usize>`.
On stable, const parameters may be integers, `bool` or `char`, and inside generic code they can
only appear as **standalone arguments**:

```text
error: generic parameters may not be used in const operations
 --> j.rs:6:45
  |
6 | pub fn grow<const N: usize>(_: W<N>) -> W<{ N + 1 }> { W }
  |                                             ^ cannot perform const operation using `N`
  |
  = help: const parameters may only be used as standalone arguments here, i.e. `N`
```

(`{ N + 1 }` in types needs the unstable `generic_const_exprs`.) Expressions are fine in *values*:
`const ELEMS: usize = R * C;` as an associated const, `[0; N]`, `N * 2` in a function body. Design
around the restriction by letting types carry each dimension separately:

```rust
use std::ops::Mul;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Matrix<const R: usize, const C: usize>([[i64; C]; R]);

impl<const R: usize, const C: usize, const K: usize> Mul<Matrix<C, K>> for Matrix<R, C> {
    type Output = Matrix<R, K>;
    fn mul(self, rhs: Matrix<C, K>) -> Matrix<R, K> {
        Matrix(std::array::from_fn(|i| {
            std::array::from_fn(|j| (0..C).map(|k| self.0[i][k] * rhs.0[k][j]).sum())
        }))
    }
}

fn main() {
    let a = Matrix([[1, 2, 3], [4, 5, 6]]);          // Matrix<2, 3>, inferred from the literal
    let b = Matrix([[1], [1], [1]]);                 // Matrix<3, 1>
    assert_eq!(a * b, Matrix([[6], [15]]));          // Matrix<2, 1>
}
```

`a * a` is rejected with E0308, "expected `3`, found `2`" (`broken/b07`). Static assertions on
const parameters are possible with inline `const { assert!(N > 0) }` blocks (stable since 1.79):
they are evaluated per instantiation, *after* monomorphization, so the error appears only when
someone actually uses `Buf<0>`.

Useful std pieces: `std::array::from_fn`, `<[T; N]>::map`, `TryFrom<&[T]> for [T; N]` (runtime
length to compile-time length), `<[T]>::as_chunks` / `split_first_chunk` for fixed-size views.

### 3.14 Generic associated types and lending iterators

`Iterator::next(&mut self) -> Option<Self::Item>` can't express "the item borrows from the
iterator", because `Item` has no lifetime parameter: all items may be alive at once. A **GAT**
gives the associated type its own generic parameters:

```rust
pub trait LendingIterator {
    type Item<'a> where Self: 'a;
    fn next(&mut self) -> Option<Self::Item<'_>>;
}

pub struct WindowsMut<'s, T> { slice: &'s mut [T], size: usize, pos: usize }

impl<T> LendingIterator for WindowsMut<'_, T> {
    type Item<'a> = &'a mut [T] where Self: 'a;
    fn next(&mut self) -> Option<&mut [T]> {
        let w = self.slice.get_mut(self.pos..self.pos + self.size)?; // reborrow of *self
        self.pos += 1;
        Some(w)
    }
}

fn main() {
    let mut v = [1, 1, 1, 1];
    let mut it = WindowsMut { slice: &mut v, size: 2, pos: 0 };
    while let Some(w) = it.next() { w[1] += w[0]; } // each window dies before the next call
    assert_eq!(v, [1, 2, 3, 4]);
}
```

`where Self: 'a` is *required* (`broken/b08`: "missing required bound on `Item`"): the item for
lifetime `'a` borrows from `&'a mut Self`, which only exists if `Self: 'a`. The price of lending:
no `collect()`, no `for` loops (they desugar to `Iterator`), and a sharp edge: a provided method
with bound `F: FnMut(Self::Item<'_>)` means `for<'a> FnMut(Self::Item<'a>)`, which together with
`Self: 'a` silently demands `Self: 'static`. Exercise ex15 meets this limitation and works around
it with inherent methods. Other GAT uses: `type Pointer<T>: Deref<Target = T>` (abstracting over
`Rc`/`Arc`), and associated types that borrow (`type Iter<'a>: Iterator<Item = &'a T> where Self:
'a` for collection traits).

### 3.15 `PhantomData`, ZST markers and units of measure

If a struct declares a type parameter but no field uses it, the compiler rejects it (E0392,
"type parameter `U` is never used", `broken/b05`), because it can't compute variance, auto traits
or drop-check obligations for `U`. `PhantomData<U>` is a zero-sized field that says "act as if I
contain a `U`":

```rust
use std::marker::PhantomData;
use std::ops::Add;

#[derive(Debug, Clone, Copy)] struct Meters;
#[derive(Debug, Clone, Copy)] struct Feet;

#[derive(Debug, Clone, Copy)]
struct Length<U> { value: f64, unit: PhantomData<U> }

impl<U> Add for Length<U> {                       // only same-unit addition exists
    type Output = Length<U>;
    fn add(self, rhs: Self) -> Self { Length { value: self.value + rhs.value, unit: PhantomData } }
}

fn main() {
    let a: Length<Meters> = Length { value: 1.0, unit: PhantomData };
    let _f: Length<Feet> = Length { value: 3.0, unit: PhantomData };
    let b = a + a;          // ok
    // let c = a + _f;      // E0308: expected `Length<Meters>`, found `Length<Feet>`
    assert_eq!(std::mem::size_of_val(&b), 8);
}
```

Choosing the phantom type matters for advanced cases:

| Field | Variance in `T` | Auto traits (`Send`/`Sync`) | Drop check |
|---|---|---|---|
| `PhantomData<T>` | covariant | as if it owns a `T` | owns a `T` |
| `PhantomData<fn() -> T>` | covariant | always `Send + Sync` | no ownership |
| `PhantomData<fn(T)>` | contravariant | always `Send + Sync` | no ownership |
| `PhantomData<*const T>` | covariant | neither `Send` nor `Sync` | no ownership |
| `PhantomData<&'a T>` | covariant in `'a` and `T` | like `&T` | borrows |

For unit/state markers, `PhantomData<U>` with ZST `U` is fine; for a raw-pointer container that
owns `T`s (Module 11's `MyVec<T>`), `PhantomData<T>` is what tells drop check you own them.

Beware `#[derive]` on phantom-generic structs: `#[derive(PartialEq)]` generates `impl<U:
PartialEq> PartialEq for Length<U>`, a bound on the *marker*. Either make markers derive
everything, or write the impls by hand (ex13 does the latter).

### 3.16 Typestate

Typestate encodes a protocol's state in a type parameter. Transitions consume `self` and return a
value of a different type; methods exist only in the states where they are valid:

```rust
pub struct NoUrl;
pub struct HasUrl(String);   // the state can carry data: no Option, no unwrap

pub struct Builder<U> { url: U, headers: Vec<(String, String)> }

impl Builder<NoUrl> {
    pub fn new() -> Self { Builder { url: NoUrl, headers: Vec::new() } }
    pub fn url(self, u: &str) -> Builder<HasUrl> {
        Builder { url: HasUrl(u.into()), headers: self.headers }
    }
}

impl<U> Builder<U> {                     // valid in every state
    pub fn header(mut self, k: &str, v: &str) -> Self {
        self.headers.push((k.into(), v.into()));
        self
    }
}

impl Builder<HasUrl> {
    pub fn send(self) -> String { format!("GET {} ({} headers)", self.url.0, self.headers.len()) }
}

fn main() {
    let r = Builder::new().header("A", "1").url("http://x").send();
    assert_eq!(r, "GET http://x (1 headers)");
}
```

Calling `send` too early is E0599, and the compiler even tells you where the method lives:

```text
error[E0599]: no method named `send` found for struct `Request<NoUrl>` in the current scope
  --> broken/b04_typestate.rs:32:20
   |
32 |     Request::new().send()
   |                    ^^^^ method not found in `Request<NoUrl>`
   |
   = note: the method was found for `Request<HasUrl>`
```

Costs: more types, longer signatures, and builders in different states can't share a `Vec`
without an enum. Use typestate where misuse is a programming error you want to make impossible
(connection handshakes, builders with required fields, file handles that must be opened before
read); use runtime `Result` checks where validity depends on data. Exercise ex12 has two state
dimensions (URL and method) plus a `body()` that exists only for POST.

### 3.17 Sealed traits, revisited

A sealed trait is public but can't be implemented outside its crate, because it has a supertrait
nobody else can name:

```rust
mod sealed { pub trait Sealed {} }          // pub trait, private module

pub trait Unit: sealed::Sealed { const SYMBOL: &'static str; }

pub struct Meters;
impl sealed::Sealed for Meters {}
impl Unit for Meters { const SYMBOL: &'static str = "m"; }
fn main() { assert_eq!(Meters::SYMBOL, "m"); }
```

Sealing is how you keep a closed set of marker types (units, HTTP methods, typestates) closed, and
it lets you add trait methods later without a breaking change, because no downstream impls can
exist. std uses it widely (e.g. the private `SliceIndex` sealing). Module 14 covers it as an API
design tool.

### 3.18 Trait objects with generics, `Any` and downcasting

A trait can be generic *and* used as a trait object: `Box<dyn Handler<E>>` is a perfectly good
type; `dyn Handler<String>` and `dyn Handler<u32>` are different traits with different vtables
(ex17's `EventBus<E>`). What you can't put in a vtable is a *generic method* (`fn handle<T>(&self,
t: T)`), because the vtable would need one entry per `T`; such a method makes the trait
non-dyn-compatible unless it has `where Self: Sized`.

`std::any::Any` is the escape hatch for runtime type identity. Every `'static` type implements it;
it has one method, `type_id()`, and `dyn Any` offers `is::<T>()`, `downcast_ref::<T>()`,
`downcast_mut::<T>()`, and `Box<dyn Any>::downcast::<T>()`. A downcast is one `TypeId` comparison
(a 128-bit hash) and a pointer cast: cheap, fully safe.

```rust
use std::any::{Any, TypeId};
use std::collections::HashMap;

#[derive(Default)]
struct TypeMap(HashMap<TypeId, Box<dyn Any>>);

impl TypeMap {
    fn insert<T: Any>(&mut self, v: T) { self.0.insert(TypeId::of::<T>(), Box::new(v)); }
    fn get<T: Any>(&self) -> Option<&T> { self.0.get(&TypeId::of::<T>())?.downcast_ref() }
}

fn main() {
    let mut m = TypeMap::default();
    m.insert(42u32);
    m.insert("config");
    assert_eq!(m.get::<u32>(), Some(&42));
    assert_eq!(m.get::<u64>(), None);
}
```

Why `'static`? `TypeId` can't distinguish lifetimes (`&'a str` and `&'static str` would get the
same id), so downcasting borrowed data could forge a longer lifetime. Hence E0310 in `broken/b10`
when `T` lacks `'static`. The classic gotcha: `&boxed` where `boxed: Box<dyn Any>` coerces to
`&dyn Any` whose concrete type is *the box itself*; write `&*boxed`. Since Rust 1.86, trait
upcasting lets a `&dyn Plugin` (with `trait Plugin: Any`) coerce to `&dyn Any` directly. Reach
for `Any` only for genuinely open sets of types (framework extensions, ECS components, plugin
state); if you know the set, use an `enum`.

### 3.19 `fn` items, `fn` pointers and closures

Every function has its own unique, **zero-sized** *fn item type*; the function's identity is in
the type, so calls are direct and inlinable. A **fn pointer** `fn(i32) -> i32` is a code address
(8 bytes), called indirectly. Every closure is an anonymous struct of its captures, implementing
`Fn`/`FnMut`/`FnOnce`:

```text
expression                                  type                          size_of_val
fn double(x: i32) -> i32                    fn item {double}              0
double as fn(i32) -> i32                    fn pointer                    8
|x: i32| x + 1                              closure, no captures          0
|x: i32| x + a     (a: i32, by ref)         closure { a: &i32 }           8
move |x: i32| x + a                         closure { a: i32 }            4
move |x| x + a + b as i32 (a: i32, b: u8)   closure { a: i32, b: u8 }     8 (padding)
Box<dyn Fn(i32) -> i32>                     fat pointer                   16
```

Fn items and **non-capturing** closures coerce to fn pointers; capturing closures can't (E0308
with the note "closures can only be coerced to `fn` types if they do not capture any variables",
`broken/b09`). Choosing:

* `impl Fn(..)` / generic `F: Fn(..)`: static dispatch, zero-cost, inlined. Default choice.
* `fn(..)` pointers: `Copy`, `'static`, no captures; great for dispatch tables and FFI callbacks.
* `Box<dyn Fn(..)>`: heterogeneous closures chosen at runtime (pipelines, event handlers); one
  allocation per capturing closure (none for ZST closures) plus an indirect call.

**`impl Trait` in associated types** (`type Iter = impl Iterator<Item = u32>;`) would let trait
impls name closure and iterator types; it is still unstable (`impl_trait_in_assoc_type`, E0658 on
stable). Today, use `Box<dyn Iterator>` or a hand-written iterator struct, or return-position
`impl Trait` in trait methods (stable since 1.75, Module 06).

## 4. Under the hood

* **Expansion order.** The compiler expands macros outside-in, iterating with name resolution
  until a fixed point. Eager exceptions are built-ins like `concat!` and `include_str!`, which
  expand their arguments first. Each expansion carries **span** and **syntax context** info: that's
  how hygiene and good error locations work.
* **Fragment parsing is committed.** When a matcher reaches `$e:expr`, the real Rust parser
  parses an expression; if it then fails, the arm fails, and some parse errors are fatal rather
  than "try the next arm". Put arms with literal tokens (`@internal`) and narrow fragments first.
* **Where std's macros live:** `library/core/src/macros/mod.rs` (`matches!`, `assert_eq!`,
  `write!`, `todo!`, and the declarations of built-ins like `format_args!` marked
  `#[rustc_builtin_macro]`), `library/alloc/src/macros.rs` (`vec!`, `format!`),
  `library/std/src/macros.rs` (`println!`, `dbg!`), `library/core/src/num/mod.rs` (integer
  methods via `int_impl!`/`uint_impl!`).
* **ZSTs in codegen.** A ZST has size 0 and alignment 1 (or more); loads and stores of it compile
  to nothing; `Vec<()>` never allocates; `Box::new(zst)` doesn't allocate either. Marker fields
  disappear entirely from the generated code.
* **Monomorphization of const generics.** `Matrix<2, 3>` and `Matrix<3, 2>` are distinct types
  with separately generated code, like `Vec<u8>` and `Vec<u16>`. The loops over `R`, `C`, `K`
  have constant trip counts, so LLVM fully unrolls small ones and removes bounds checks. Many
  distinct sizes means more code (binary bloat), the same trade-off as type generics.
* **Fat pointer metadata** is formalized as `core::ptr::Pointee::Metadata`: `()` for sized
  types, `usize` for slices and `str`, `DynMetadata<dyn Trait>` for trait objects. A struct with
  a DST tail takes the tail's metadata (that's why `&Tagged<[u8]>` is 16 bytes).
* **`TypeId`** is a 128-bit hash of the type (size 16 bytes on current compilers); never persist it
  or compare across compiler versions.
* **Layout of uninhabited types.** Variants containing an uninhabited type are removed from layout
  computation: `Result<T, Infallible>` has `T`'s layout.

## 5. Idiomatic Rust

| Do | Don't | Why / lint |
|---|---|---|
| Absolute paths in exported macros: `::std::...`, `$crate::...` | Bare `Vec`, `HashMap`, `helper()` | Caller may not import or may shadow them |
| Evaluate each `$e:expr` exactly once (`match $e { v => ... }`) | Transcribe `$e` twice | Side effects run twice, perf |
| Accept a trailing comma with `$(,)?` | Force users to remove it | Consistency with `vec!` |
| `@internal` arms first, catch-alls last | Catch-all first | It would swallow internal calls |
| `compile_error!` in fallback arms | Let users read "no rules expected" | Better diagnostics |
| Document macro syntax with examples; doctests | Undocumented DSLs | Macros are opaque to IDEs |
| A function or generic when it suffices | A macro for everything | Debuggability, compile time |
| `#[repr(transparent)]` newtypes | Aliases for type safety | Aliases are not new types |
| `impl From<Newtype> for Inner` | `impl Into<Inner> for Newtype` | `clippy::from_over_into` |
| `TryFrom` for validated construction | `From` that panics | `From` must not fail (API guidelines C-CONV) |
| `f.pad(s)` or delegate `Display::fmt(&self.0, f)` | `write!(f, "{}", ..)` in wrappers | Honors width/alignment flags |
| `Infallible` / empty `match` for impossible errors | `.unwrap()` on infallible results | No panic path |
| Store state data in state types (`HasUrl(String)`) | `Option` + `unwrap` in `build()` | Invalid states unrepresentable |
| Sealed traits for closed marker sets | Public implementable marker traits | Future-proof, invariants hold |
| `enum` for a known set of types | `Box<dyn Any>` | Exhaustiveness, speed |
| `T: ?Sized` on functions taking `&T` generically | `T` (implicitly `Sized`) | Accept `str`, `[T]`, `dyn Trait` |
| `Box<str>` / `Arc<str>` for immutable text | `String` everywhere | 16 vs 24 bytes, no spare capacity |
| `fn` pointers for static dispatch tables | `Vec<Box<dyn Fn>>` for non-capturing ops | No allocation, `Copy` |

Relevant clippy lints: `from_over_into`, `new_without_default` (typestate builders with
`new()`), `type_complexity` (suggests an alias for `[(&str, fn(i64, i64) -> i64); 4]`),
`modulo_one` (fires inside macro expansions when a generated constant is 1),
`inherent_to_string_shadow_display`, `useless_vec`, `crate_in_macro_def` (warns when an exported
macro uses `crate::` instead of `$crate::`), `missing_safety_doc`. For macro *output*, clippy
lints the expanded code at the user's site only partially; test your macros under
`cargo clippy --all-targets` in a crate that uses them.

## 6. Performance notes

* **Macros:** zero runtime cost by themselves; what matters is the code they generate. A macro
  that evaluates an argument twice is a hidden performance bug as well as a correctness bug.
  Pre-size collections from compile-time counts (`<[()]>::len(&[...])`) as `hashmap!` does.
* **Compile time:** tt munchers are O(n²) in input length; deep recursion makes expansion slow
  and can hit the recursion limit. Proc macros add a dependency build (`syn` with `full` features
  is a few seconds of clean build) and run on every incremental rebuild of the crate using them.
  Measure with `cargo build --timings` and `-Zmacro-stats` (nightly).
* **Newtypes, markers, typestate, units:** truly zero-cost: same layout, same instructions. Check
  with `size_of` assertions in tests (every exercise in this module does) and, if in doubt, look
  at the assembly (`cargo asm` or Compiler Explorer).
* **Const generics:** stack-allocated, no heap, constant loop bounds, unrolling and bounds-check
  elision. But large `[T; N]` values are moved by `memcpy`; pass big matrices by reference, and
  remember each distinct `N` is a separate copy of the code.
* **DSTs:** fat pointers are two words, so `Vec<&str>` is 16 bytes per element vs 8 for `Vec<&u8>`.
  `Box<str>` saves 8 bytes per string over `String`; `Arc<str>` shares one allocation among owners.
* **Dispatch:** `impl Fn` < `fn` pointer ≈ `dyn Fn` call cost (the latter two are indirect calls
  that block inlining). `Box<dyn Fn>` also costs an allocation per capturing closure at creation.
* **`Any`:** a downcast is a 16-byte comparison plus a cast: cheap. The real costs are the `Box`
  per value and the `HashMap` lookup in a type map; a typed struct field is always faster.
* **Lending iterators:** their whole point is performance: reuse one buffer (ex15's `LineReader`
  allocates once instead of once per line, unlike `BufRead::lines`).

## 7. Common compiler errors

| Error | Typical cause in this module | Fix |
|---|---|---|
| `no rules expected <token>` | Input does not match any arm | Read the "while trying to match" note; fix the matcher or the call |
| `variable 'x' is still repeating at this depth` | Metavariable used outside its repetition | Wrap the use in `$( ... )*` of the same depth (b01) |
| `` `$e:expr` is followed by `+` `` | Follow-set restriction | Use a separator from the allowed set, or `tt` |
| `recursion limit reached while expanding` | Deep recursive macro | Non-recursive design, or `#![recursion_limit = "256"]` |
| `cannot find macro `m` in this scope` | Used before textual definition, or not exported | Move the definition up, `pub(crate) use m;`, or `#[macro_export]` (b03) |
| E0425 cannot find value | Hygiene: macro refers to caller's local | Pass the identifier as an argument (b02) |
| E0392 parameter is never used | Phantom type parameter without a field | Add `PhantomData<U>` (b05) |
| E0277 size cannot be known | Generic `T` used with `str`/`[T]`/`dyn` | Add `T: ?Sized` and keep `T` behind a pointer (b06) |
| E0308 expected `3`, found `2` | Const-generic dimension mismatch | Fix the math (transpose), the type system is right (b07) |
| `missing required bound on Item` | GAT without `where Self: 'a` | Add the bound (b08) |
| E0308 closures can only be coerced to `fn` types if they do not capture | Capturing closure as `fn` pointer | `Box<dyn Fn>`, or pass the data as an argument (b09) |
| E0310 `T` may not live long enough | `Box<dyn Any>` from non-`'static` `T` | `T: 'static` / `T: Any` (b10) |
| E0599 no method found for `X<State>` | Typestate: wrong state | Call the transition first (b04) |
| E0117 only traits defined in the current crate... | Orphan rule | Newtype wrapper |
| E0658 `impl Trait` in associated types is unstable | TAIT on stable | Box it or write a named type |
| `generic parameters may not be used in const operations` | `{ N + 1 }` in a type | Carry each dimension as its own parameter |

## 8. Day-by-day plan (9 days, 1.5 to 3 h/day)

Drill IDs refer to [drills.md](drills.md). "Review" means re-doing katas from earlier modules'
`drills.md` from a blank file, timed.

| Day | Read (30–45 min) | Exercises / broken (45–60 min) | Drills (15–30 min) | Project |
|---|---|---|---|---|
| 1 | §1–3.2 | ex01, ex02; broken b01 | D1, D2 | read project.md |
| 2 | §3.3–3.6 | ex03, ex05; broken b02, b03 | D3, D4; repeat D1 | — |
| 3 | §3.7–3.9 | ex04, ex09 | D5; repeat D2; review two Module 06 katas | M1 |
| 4 | §3.4 again, §3.8 | ex06, ex07, ex08 | D6; repeat D3, D1 | M1 |
| 5 | §3.10–3.12 | ex10, ex11; broken b06 | D7; repeat D4, D5; review two Module 07 katas | M2 |
| 6 | §3.15–3.17 | ex12, ex13; broken b04, b05 | D8, D9; repeat D6 | M2 |
| 7 | §3.13–3.14 | ex14, ex15; broken b07, b08 | D10, D11; repeat D7, D3 | M3 |
| 8 | §3.18–3.19, §4 | ex16, ex17; broken b09, b10 | D12; repeat D8, D9, D1; review two Module 08 katas | M4 |
| 9 | §5–7, self-check | redo your two hardest exercises from scratch | timed D6, D10, D12; review two Module 11 katas | M5 + stretch |

Keep the drill schedule going after the module (day 14 and day 30 repetitions) while you work on
Module 13. The macro katas in particular decay fast if you stop writing them.

## 9. Self-check questions

1. Why does `square!(2 + 3)` with transcriber `$e * $e` give 25 and not 11?
<details><summary>Answer</summary>A captured <code>expr</code> fragment is an opaque AST node, not a token sequence, so it behaves as if parenthesized: <code>(2 + 3) * (2 + 3)</code>. It still evaluates the expression twice, which is why the idiomatic transcriber is <code>match $e { v => v * v }</code>.</details>

2. What does `#[macro_export]` change about a macro's path, and why should its expansion use `$crate`?
<details><summary>Answer</summary>It makes the macro public and places it at the crate root (<code>my_crate::m!</code>) regardless of which module defines it. The expansion is pasted into the caller's crate, where <code>crate::</code> means the caller's crate; <code>$crate</code> always resolves to the defining crate.</details>

3. Which names in a `macro_rules!` expansion are hygienic, and which are not?
<details><summary>Answer</summary>Local variables and labels are hygienic (resolved in the macro definition's syntax context). Items (functions, types, impls), paths, macro names and fields are resolved at the call site, so a macro that defines <code>fn helper</code> adds it to the caller's module, and a macro that writes <code>Vec</code> gets whatever <code>Vec</code> means at the call site.</details>

4. Why must internal rules like `(@unit $t:tt)` come before a catch-all `($($t:tt)*)`?
<details><summary>Answer</summary>Arms are tried top to bottom and the first match wins. <code>@unit x</code> is two token trees, which the catch-all happily matches, so the internal arm would never be reached.</details>

5. Why does `vec![1, 2, 3]` have capacity exactly 3, and what does `vec![x; n]` require of `x`?
<details><summary>Answer</summary>The list form builds a boxed array <code>Box<[T; 3]></code> and converts <code>Box<[T]></code> into <code>Vec<T></code> for free, so len == capacity. The repeat form evaluates <code>x</code> once and clones it n-1 times, so <code>T: Clone</code>.</details>

6. When would you choose a proc macro over `macro_rules!`?
<details><summary>Answer</summary>When you need to inspect a type definition's fields or variants (derives), rewrite an annotated item (attributes), or parse a grammar that token-tree matching can't express well. Otherwise <code>macro_rules!</code> is cheaper to compile and easier to maintain.</details>

7. What is the difference between `type Meters = f64;` and `struct Meters(f64);`?
<details><summary>Answer</summary>The alias is only a new name: <code>Meters</code> and <code>f64</code> are the same type and mix freely. The newtype is a distinct type with the same layout (guaranteed with <code>#[repr(transparent)]</code>): it can't be confused with other <code>f64</code>s, can have its own trait impls (orphan rule), and can restrict construction.</details>

8. Why does `let Ok(n) = s.parse::<u32>() else { continue };` type-check?
<details><summary>Answer</summary>The <code>else</code> block must diverge; <code>continue</code> has type <code>!</code>, which coerces to any type, so the block is compatible with the binding's type.</details>

9. What are `size_of::<Result<u32, Infallible>>()` and `size_of::<Option<Infallible>>()`?
<details><summary>Answer</summary>4 and 0. Variants containing an uninhabited type are dropped from the layout: the <code>Result</code> is just a <code>u32</code>, and <code>Option<Infallible></code> has a single possible value (<code>None</code>).</details>

10. Why is `&dyn Debug` 16 bytes and `&u8` 8 bytes? What is the metadata of `&Tagged<[u8]>`?
<details><summary>Answer</summary><code>dyn Debug</code> is unsized, so references to it are fat: data pointer + vtable pointer. <code>u8</code> is sized: thin pointer. A struct with a slice tail takes the tail's metadata, a length (<code>usize</code>), so <code>&Tagged<[u8]></code> is pointer + length.</details>

11. Why can't you write `fn grow<const N: usize>() -> [u8; N + 1]` on stable, and how do you design around it?
<details><summary>Answer</summary>In generic contexts, const parameters may only be used as standalone arguments; arithmetic on them in types needs the unstable <code>generic_const_exprs</code>. Design so each dimension is its own parameter (e.g. <code>Mul<Matrix<C, K>> for Matrix<R, C></code>), compute values (not types) from them with associated consts, and convert at the runtime boundary with <code>TryFrom<&[T]></code>.</details>

12. Why can't `Iterator` express `windows_mut`, and what does a GAT add?
<details><summary>Answer</summary><code>Iterator::Item</code> has no lifetime tied to the <code>&mut self</code> borrow in <code>next</code>, so callers may hold every item at once; overlapping <code>&mut</code> windows held at once would alias. A GAT <code>type Item<'a> where Self: 'a</code> lets each item borrow from the iterator for the duration of one <code>next</code> borrow, so the borrow checker forces the previous item to be dropped first.</details>

13. What does `PhantomData<T>` tell the compiler, and when would you prefer `PhantomData<fn() -> T>`?
<details><summary>Answer</summary>That the struct logically contains a <code>T</code>: it affects variance (covariant), auto traits (<code>Send</code>/<code>Sync</code> follow <code>T</code>) and drop check (the struct may drop <code>T</code>s). <code>PhantomData<fn() -> T></code> keeps covariance but is always <code>Send + Sync</code> and implies no ownership: appropriate for pure type-level tags whose <code>T</code> is never stored.</details>

14. In a typestate builder, why store the URL in `HasUrl(String)` rather than an `Option<String>` field?
<details><summary>Answer</summary>Then <code>build()</code> on <code>Builder<HasUrl, _></code> can read the URL without <code>unwrap</code>: the type guarantees it exists. The invalid state (no URL at build time) is unrepresentable rather than checked.</details>

15. Why does `Any` require `'static`, and what's wrong with `describe(&boxed)` for `boxed: Box<dyn Any>`?
<details><summary>Answer</summary><code>TypeId</code> ignores lifetimes, so downcasting non-<code>'static</code> data could turn a short borrow into a longer one. <code>&boxed</code> is a <code>&Box<dyn Any></code>; since <code>Box<dyn Any></code> is itself <code>'static</code>, it coerces to a <code>&dyn Any</code> whose concrete type is the Box, so every downcast to the inner type fails. Use <code>&*boxed</code>.</details>

16. What is `size_of_val` of `double` (a fn item), `double as fn(i32) -> i32`, and `move |x| x + a` with `a: i32`?
<details><summary>Answer</summary>0, 8 and 4. A fn item's identity is its type (ZST); a fn pointer is an address; a closure is a struct of its captures.</details>

17. Can `dyn Handler<E>` be a trait object if `Handler` is generic over `E`? What makes a trait not dyn-compatible?
<details><summary>Answer</summary>Yes: each <code>Handler<E></code> instantiation is its own trait with its own vtable. Generic <em>methods</em> (without <code>where Self: Sized</code>), methods returning <code>Self</code> by value, associated consts, and <code>Self: Sized</code> supertraits are what break dyn compatibility.</details>

## 10. Further reading

* *The Rust Programming Language*, ch. 19.5 "Macros" and ch. 19.3 "Advanced Types" (titles vary
  slightly by edition of the book; the "Advanced Features" chapter).
* *The Rust Reference*: "Macros By Example" (fragment specifiers, follow-sets, hygiene),
  "Procedural Macros", "Dynamically Sized Types", "Never type", "Generic parameters" (const
  generics), "Type layout".
* *The Little Book of Rust Macros* (Lukas Wirth's updated edition, veykril.github.io/tlborm):
  tt munchers, internal rules, counting, push-down accumulation.
* *The Rustonomicon*: "Exotically Sized Types" (DSTs, ZSTs, empty types) and "PhantomData".
* David Tolnay, `proc-macro-workshop` (GitHub) and the `syn`/`quote` documentation.
* Jon Gjengset, *Rust for Rustaceans*, ch. 3 (types: layout, `?Sized`, `PhantomData`) and ch. 7
  (macros); Crust of Rust: "Declarative Macros" (video).
* Rust blog: "Generic associated types to be stable in Rust 1.65" (2022) and Sabrina Jewson, "The
  Better Alternative to Lifetime GATs".
* std docs: `std::any`, `std::marker::PhantomData`, `std::convert::Infallible`,
  `std::array::from_fn`, `core::ptr::Pointee`.
* Rust API Guidelines: C-NEWTYPE, C-SEALED, C-CONV, C-BUILDER.
