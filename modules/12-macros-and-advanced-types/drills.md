# Module 12 Drills — Macros, Advanced Types & Type-Level Design

Katas to build muscle memory. Rules:

1. **Blank file, no peeking.** Use a single file compiled with
   `rustc --edition 2024 --crate-type lib --test kata.rs -o /tmp/kata && /tmp/kata`, or a scratch
   crate (`cargo new --lib /tmp/kata12`).
2. **Start a timer.** Stop when it compiles *and* your quick tests pass. Record the time.
3. **Check yourself** against the "What to check" list, then compare with the reference solution.
4. **Repeat on schedule:** on the day the kata is introduced (day 0), then on **day 1, 3, 7, 14
   and 30**. Once you beat the target time twice in a row, keep only the 14- and 30-day reviews.
5. Type every matcher and every `impl<...>` header by hand. The goal is that `$($k:expr =>
   $v:expr),* $(,)?`, `PhantomData`, `impl<const R: usize, ...>` and `type Item<'a> where Self:
   'a` come out without thinking.

| # | Kata | Target | Introduced (day of module) |
|---|---|---|---|
| D1 | `hashmap!` with compile-time capacity | 5 min | 1 |
| D2 | `my_vec!`: three arms like std's `vec!` | 6 min | 1 |
| D3 | `count!` (non-recursive) and `max_of!` (recursive) | 6 min | 2 |
| D4 | `square!`, `my_assert_eq!`, `$crate` helper | 8 min | 2 |
| D5 | `impl_named!`: stamp an impl for many types | 5 min | 3 |
| D6 | `display_enum!` with `ALL`, `Display`, `FromStr` | 12 min | 4 |
| D7 | `Infallible`, `!`, `?Sized`, DST struct | 8 min | 5 |
| D8 | Typestate request builder | 12 min | 6 |
| D9 | Units of measure with `PhantomData` | 10 min | 6 |
| D10 | Const-generic `Matrix<R, C>`: `Mul`, `transpose`, `identity` | 12 min | 7 |
| D11 | `LendingIterator` + `windows_mut` | 10 min | 7 |
| D12 | `TypeMap` with `Any` | 8 min | 8 |
| D13 | Callables: `fn` table, `compose`, `Box<dyn Fn>` pipeline | 6 min | 8 |

---

## D1 — `hashmap!` (5 min)

Write an exported `hashmap!{ k => v, ... }` that accepts zero pairs and a trailing comma, uses
absolute paths, and pre-sizes the map with a compile-time count.

**What to check:** `#[macro_export]`; `::std::collections::HashMap`; `$(,)?`; each key and value
evaluated once; the count does not evaluate `$k` (`stringify!`); `<[()]>::len(&[..])` so that the
empty case type-checks.

<details><summary>Reference solution</summary>

```rust
#[macro_export]
macro_rules! hashmap {
    ($($k:expr => $v:expr),* $(,)?) => {{
        let cap = <[()]>::len(&[$({ let _ = stringify!($k); }),*]);
        let mut map = ::std::collections::HashMap::with_capacity(cap);
        $( map.insert($k, $v); )*
        map
    }};
}

#[test]
fn d1() {
    let m: std::collections::HashMap<&str, i32> = hashmap! { "a" => 1, "b" => 2, };
    assert_eq!(m["b"], 2);
    let e: std::collections::HashMap<u8, u8> = hashmap! {};
    assert!(e.is_empty());
}
```

</details>

---

## D2 — `my_vec!` (6 min)

Three arms: `my_vec![]`, `my_vec![elem; n]` (evaluate `elem` once, clone), `my_vec![a, b, c]`
(one exact allocation, the way std does it).

**What to check:** list arm uses `<[_]>::into_vec(Box::new([..]))`; repeat arm uses
`Vec::with_capacity` + `resize` (or `vec::from_elem` semantics); the `+` repetition in the list arm
so it doesn't overlap the empty arm.

<details><summary>Reference solution</summary>

```rust
macro_rules! my_vec {
    () => { ::std::vec::Vec::new() };
    ($elem:expr; $n:expr) => {{
        let n = $n;
        let mut v = ::std::vec::Vec::with_capacity(n);
        v.resize(n, $elem);
        v
    }};
    ($($x:expr),+ $(,)?) => {
        <[_]>::into_vec(::std::boxed::Box::new([$($x),+]))
    };
}

#[test]
fn d2() {
    let e: Vec<u8> = my_vec![];
    assert!(e.is_empty());
    let v = my_vec![1, 2, 3];
    assert_eq!((v.len(), v.capacity()), (3, 3));
    assert_eq!(my_vec!["x".to_string(); 2], ["x", "x"]);
}
```

</details>

---

## D3 — `count!` and `max_of!` (6 min)

`count!(a b c)` counts token trees **without recursion** and is a const expression.
`max_of!(a, b, c)` is recursive over `expr`s.

**What to check:** internal `@unit` arm *before* the catch-all; `<[()]>::len` (const fn);
`max_of!` base case first; `::core::cmp::max` absolute path.

<details><summary>Reference solution</summary>

```rust
macro_rules! count {
    (@unit $t:tt) => { () };
    ($($t:tt)*) => { <[()]>::len(&[$(count!(@unit $t)),*]) };
}

macro_rules! max_of {
    ($x:expr $(,)?) => { $x };
    ($x:expr, $($rest:expr),+ $(,)?) => { ::core::cmp::max($x, max_of!($($rest),+)) };
}

const N: usize = count!(a b (c d) [e]);

#[test]
fn d3() {
    assert_eq!(N, 4);
    let zero: usize = count!();
    assert_eq!(zero, 0);
    assert_eq!(max_of!(3, 9, 2), 9);
}
```

</details>

---

## D4 — Single evaluation, `assert_eq!`, `$crate` (8 min)

`square!(e)` evaluates `e` once; `my_assert_eq!(l, r)` and `my_assert_eq!(l, r, "fmt", args..)`
compare by reference with the std message format; an exported `checked_div!(a, b)` that calls a
`#[doc(hidden)] pub fn` through `$crate`.

**What to check:** `match $e { v => v * v }`; `match (&$l, &$r) { (l, r) => ... }` (no moves);
`$($arg:tt)+` forwarded to `format_args!`; `$crate::` path; helper is `pub` + `#[doc(hidden)]`.

<details><summary>Reference solution</summary>

```rust
macro_rules! square {
    ($e:expr) => { match $e { v => v * v } };
}

macro_rules! my_assert_eq {
    ($l:expr, $r:expr $(,)?) => {
        match (&$l, &$r) {
            (l, r) => if !(*l == *r) {
                panic!("assertion failed: left == right\n  left: {:?}\n right: {:?}", l, r)
            }
        }
    };
    ($l:expr, $r:expr, $($arg:tt)+) => {
        match (&$l, &$r) {
            (l, r) => if !(*l == *r) {
                panic!("assertion failed: left == right\n  left: {:?}\n right: {:?}\n{}",
                       l, r, format_args!($($arg)+))
            }
        }
    };
}

#[macro_export]
macro_rules! checked_div {
    ($a:expr, $b:expr) => { $crate::checked_div_impl($a, $b) };
}

#[doc(hidden)]
pub fn checked_div_impl(a: i64, b: i64) -> Option<i64> {
    a.checked_div(b)
}

#[test]
fn d4() {
    let mut n = 0;
    let mut next = || { n += 1; n + 2 };
    assert_eq!(square!(next()), 9);
    let v = vec![1];
    my_assert_eq!(v, vec![1], "ctx {}", 1);
    assert_eq!(v.len(), 1);
    assert_eq!(checked_div!(1, 0), None);
}
```

</details>

---

## D5 — `impl_named!` (5 min)

Trait `Named { fn name() -> &'static str; fn zero() -> Self; }`. One macro invocation implements
it for `u8, u16, u32, i32` (name via `stringify!`, zero = `0`) and a second group for `f32, f64`
(zero = `0.0`). Then a generic `fn describe<T: Named>() -> String` returning `"u8 (zero = 0)"`.

**What to check:** two independent repetition groups in one matcher; `$t:ty`; generic consumer
function; you didn't write any impl by hand.

<details><summary>Reference solution</summary>

```rust
use std::fmt::Display;

pub trait Named: Sized {
    fn name() -> &'static str;
    fn zero() -> Self;
}

macro_rules! impl_named {
    (int: $($i:ty),*; float: $($f:ty),* $(;)?) => {
        $( impl Named for $i {
            fn name() -> &'static str { stringify!($i) }
            fn zero() -> Self { 0 }
        } )*
        $( impl Named for $f {
            fn name() -> &'static str { stringify!($f) }
            fn zero() -> Self { 0.0 }
        } )*
    };
}

impl_named!(int: u8, u16, u32, i32; float: f32, f64);

pub fn describe<T: Named + Display>() -> String {
    format!("{} (zero = {})", T::name(), T::zero())
}

#[test]
fn d5() {
    assert_eq!(describe::<u8>(), "u8 (zero = 0)");
    assert_eq!(describe::<f64>(), "f64 (zero = 0)");
}
```

</details>

---

## D6 — `display_enum!` (12 min)

```text
display_enum! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Level { Debug => "debug", Info => "info", Warn }
}
```

Generates the enum, `ALL`, `as_str`, `Display` (via `f.pad`) and `FromStr` (`Err = String`).
Variants without `=> "text"` use their name.

**What to check:** `$(#[$m:meta])*` and `$vis:vis` forwarded; optional `$(=> $text:literal)?`;
internal `@text` rules first; `stringify!($variant)` default; `f.pad` (width works); `ALL` as
`&'static [Self]`.

<details><summary>Reference solution</summary>

```rust
macro_rules! display_enum {
    (@text $v:ident) => { stringify!($v) };
    (@text $v:ident $t:literal) => { $t };
    (
        $(#[$m:meta])*
        $vis:vis enum $name:ident { $($variant:ident $(=> $text:literal)?),* $(,)? }
    ) => {
        $(#[$m])*
        $vis enum $name { $($variant),* }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),*];
            pub fn as_str(&self) -> &'static str {
                match self { $(Self::$variant => display_enum!(@text $variant $($text)?),)* }
            }
        }

        impl ::core::fmt::Display for $name {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.pad(self.as_str())
            }
        }

        impl ::core::str::FromStr for $name {
            type Err = ::std::string::String;
            fn from_str(s: &str) -> ::core::result::Result<Self, Self::Err> {
                Self::ALL.iter().copied().find(|v| v.as_str() == s)
                    .ok_or_else(|| ::std::format!("unknown {}: {s}", stringify!($name)))
            }
        }
    };
}

display_enum! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Level { Debug => "debug", Info => "info", Warn }
}

#[test]
fn d6() {
    assert_eq!(Level::ALL.len(), 3);
    assert_eq!(format!("[{:>6}]", Level::Info), "[  info]");
    assert_eq!("Warn".parse::<Level>(), Ok(Level::Warn));
    assert!("warn".parse::<Level>().is_err());
}
```

</details>

---

## D7 — `!`, `Infallible`, `?Sized`, DST struct (8 min)

Write: `unwrap_infallible<T>(Result<T, Infallible>) -> T` without `unwrap`; `sum_valid(&[&str])
-> u32` with `let ... else { continue }`; `show<T: ?Sized + Debug>(&T) -> String`; a
`Tagged<T: ?Sized> { tag: u32, data: T }` and `checksum(&Tagged<[u8]>) -> u32`, called with a
`&Tagged<[u8; 3]>`.

**What to check:** empty `match never {}`; `?Sized` only behind `&`; the DST field is last;
unsizing coercion happens at the call site with no code.

<details><summary>Reference solution</summary>

```rust
use std::convert::Infallible;
use std::fmt::Debug;

pub fn unwrap_infallible<T>(r: Result<T, Infallible>) -> T {
    match r {
        Ok(t) => t,
        Err(never) => match never {},
    }
}

pub fn sum_valid(lines: &[&str]) -> u32 {
    let mut total = 0;
    for l in lines {
        let Ok(n) = l.parse::<u32>() else { continue };
        total += n;
    }
    total
}

pub fn show<T: ?Sized + Debug>(t: &T) -> String {
    format!("{t:?}")
}

pub struct Tagged<T: ?Sized> {
    pub tag: u32,
    pub data: T,
}

pub fn checksum(t: &Tagged<[u8]>) -> u32 {
    t.tag + t.data.iter().map(|&b| u32::from(b)).sum::<u32>()
}

#[test]
fn d7() {
    assert_eq!(unwrap_infallible("x".parse::<String>()), "x");
    assert_eq!(sum_valid(&["1", "x", "2"]), 3);
    assert_eq!(show("s"), "\"s\"");
    assert_eq!(checksum(&Tagged { tag: 1, data: [1u8, 2, 3] }), 7);
    assert_eq!(std::mem::size_of::<Result<u32, Infallible>>(), 4);
}
```

</details>

---

## D8 — Typestate builder (12 min)

`Builder<U, M>`: `U ∈ {NoUrl, HasUrl(String)}`, `M ∈ {NoMethod, Get, Post}`. `url()` only without
URL, `get()`/`post()` only without method, `body()` only for `Post`, `build()` only with URL and a
method implementing the sealed trait `Method { const NAME: &'static str; }`.

**What to check:** transitions take `self` by value and move every field; state data lives in
`HasUrl`; `build` has no `unwrap`; trait is sealed (`mod sealed { pub trait Sealed {} }`); markers
are ZSTs.

<details><summary>Reference solution</summary>

```rust
pub struct NoUrl;
pub struct HasUrl(String);
pub struct NoMethod;
pub struct Get;
pub struct Post;

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::Get {}
    impl Sealed for super::Post {}
}

pub trait Method: sealed::Sealed {
    const NAME: &'static str;
}
impl Method for Get {
    const NAME: &'static str = "GET";
}
impl Method for Post {
    const NAME: &'static str = "POST";
}

pub struct Builder<U, M> {
    url: U,
    method: M,
    body: Option<String>,
}

impl Builder<NoUrl, NoMethod> {
    pub fn new() -> Self {
        Builder { url: NoUrl, method: NoMethod, body: None }
    }
}

impl<M> Builder<NoUrl, M> {
    pub fn url(self, u: &str) -> Builder<HasUrl, M> {
        Builder { url: HasUrl(u.to_string()), method: self.method, body: self.body }
    }
}

impl<U> Builder<U, NoMethod> {
    pub fn get(self) -> Builder<U, Get> {
        Builder { url: self.url, method: Get, body: self.body }
    }
    pub fn post(self) -> Builder<U, Post> {
        Builder { url: self.url, method: Post, body: self.body }
    }
}

impl<U> Builder<U, Post> {
    pub fn body(mut self, b: &str) -> Self {
        self.body = Some(b.to_string());
        self
    }
}

impl<M: Method> Builder<HasUrl, M> {
    pub fn build(self) -> String {
        match self.body {
            Some(b) => format!("{} {}\n\n{b}", M::NAME, self.url.0),
            None => format!("{} {}", M::NAME, self.url.0),
        }
    }
}

#[test]
fn d8() {
    assert_eq!(Builder::new().get().url("/a").build(), "GET /a");
    assert_eq!(Builder::new().url("/b").post().body("x").build(), "POST /b\n\nx");
    // Builder::new().get().build();            // E0599
    // Builder::new().url("/").get().body("x");  // E0599
}
```

</details>

---

## D9 — Units of measure (10 min)

`Length<U: Unit>` with markers `Meters`, `Feet` (sealed `Unit` with `const TO_METERS: f64`),
`PhantomData`, `new`, `value`, `to::<V>()`, same-unit `Add`, and `PartialEq` by hand.

**What to check:** `PhantomData<U>` field; size equals `f64`; no `#[derive(PartialEq)]` (it would
require `U: PartialEq`); `to` divides by the target factor.

<details><summary>Reference solution</summary>

```rust
use std::marker::PhantomData;
use std::ops::Add;

mod sealed {
    pub trait Sealed {}
}

pub trait Unit: sealed::Sealed {
    const TO_METERS: f64;
}

pub struct Meters;
pub struct Feet;
impl sealed::Sealed for Meters {}
impl sealed::Sealed for Feet {}
impl Unit for Meters {
    const TO_METERS: f64 = 1.0;
}
impl Unit for Feet {
    const TO_METERS: f64 = 0.3048;
}

pub struct Length<U: Unit> {
    value: f64,
    unit: PhantomData<U>,
}

impl<U: Unit> Length<U> {
    pub fn new(value: f64) -> Self {
        Length { value, unit: PhantomData }
    }
    pub fn value(&self) -> f64 {
        self.value
    }
    pub fn to<V: Unit>(&self) -> Length<V> {
        Length::new(self.value * U::TO_METERS / V::TO_METERS)
    }
}

impl<U: Unit> Add for Length<U> {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Length::new(self.value + rhs.value)
    }
}

impl<U: Unit> PartialEq for Length<U> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

#[test]
fn d9() {
    let m = Length::<Meters>::new(0.3048) + Length::new(0.3048);
    assert!((m.to::<Feet>().value() - 2.0).abs() < 1e-12);
    assert_eq!(std::mem::size_of::<Length<Feet>>(), 8);
    // Length::<Meters>::new(1.0) + Length::<Feet>::new(1.0); // E0308
}
```

</details>

---

## D10 — Const-generic `Matrix<R, C>` (12 min)

`Matrix<const R: usize, const C: usize>([[i64; C]; R])` with `transpose() -> Matrix<C, R>`,
`impl Mul<Matrix<C, K>> for Matrix<R, C>` (`Output = Matrix<R, K>`), and `identity()` only for
square matrices.

**What to check:** `std::array::from_fn` (no `Default` bound needed); the three-parameter `Mul`
impl header from memory; `impl<const N: usize> Matrix<N, N>`; dimension inference from literals.

<details><summary>Reference solution</summary>

```rust
use std::ops::Mul;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Matrix<const R: usize, const C: usize>(pub [[i64; C]; R]);

impl<const R: usize, const C: usize> Matrix<R, C> {
    pub fn transpose(&self) -> Matrix<C, R> {
        Matrix(std::array::from_fn(|r| std::array::from_fn(|c| self.0[c][r])))
    }
}

impl<const R: usize, const C: usize, const K: usize> Mul<Matrix<C, K>> for Matrix<R, C> {
    type Output = Matrix<R, K>;
    fn mul(self, rhs: Matrix<C, K>) -> Matrix<R, K> {
        Matrix(std::array::from_fn(|i| {
            std::array::from_fn(|j| (0..C).map(|k| self.0[i][k] * rhs.0[k][j]).sum())
        }))
    }
}

impl<const N: usize> Matrix<N, N> {
    pub fn identity() -> Self {
        Matrix(std::array::from_fn(|r| std::array::from_fn(|c| i64::from(r == c))))
    }
}

#[test]
fn d10() {
    let a = Matrix([[1, 2, 3], [4, 5, 6]]);
    let ata: Matrix<3, 3> = a.transpose() * a;
    assert_eq!(ata.0[0][0], 17);
    assert_eq!(a * Matrix::<3, 3>::identity(), a);
    // a * a; // E0308: expected `3`, found `2`
}
```

</details>

---

## D11 — Lending iterator (10 min)

The `LendingIterator` trait with a GAT, `WindowsMut<'s, T>` implementing it, and a test that
computes prefix sums in place with `while let`.

**What to check:** `type Item<'a> where Self: 'a;` in the trait *and* the impl
(`type Item<'a> = &'a mut [T] where Self: 'a;`); `next` returns `Option<Self::Item<'_>>`;
`get_mut(range)?` instead of manual bounds checks; panic on size 0.

<details><summary>Reference solution</summary>

```rust
pub trait LendingIterator {
    type Item<'a>
    where
        Self: 'a;
    fn next(&mut self) -> Option<Self::Item<'_>>;
}

pub struct WindowsMut<'s, T> {
    slice: &'s mut [T],
    size: usize,
    pos: usize,
}

pub fn windows_mut<T>(slice: &mut [T], size: usize) -> WindowsMut<'_, T> {
    assert!(size > 0, "window size must be non-zero");
    WindowsMut { slice, size, pos: 0 }
}

impl<T> LendingIterator for WindowsMut<'_, T> {
    type Item<'a>
        = &'a mut [T]
    where
        Self: 'a;

    fn next(&mut self) -> Option<&mut [T]> {
        let w = self.slice.get_mut(self.pos..self.pos + self.size)?;
        self.pos += 1;
        Some(w)
    }
}

#[test]
fn d11() {
    let mut v = [1, 1, 1, 1];
    let mut it = windows_mut(&mut v, 2);
    while let Some(w) = it.next() {
        w[1] += w[0];
    }
    assert_eq!(v, [1, 2, 3, 4]);
}
```

</details>

---

## D12 — `TypeMap` (8 min)

`insert<T: Any>(&mut self, T) -> Option<T>`, `get<T>`, `get_mut<T>`, `remove<T>`, keyed by
`TypeId`.

**What to check:** `HashMap<TypeId, Box<dyn Any>>`; `downcast_ref`/`downcast_mut`; old value
recovered with `Box::downcast` then `*b`; you can explain why `T: 'static` is required and the
`&boxed` vs `&*boxed` gotcha.

<details><summary>Reference solution</summary>

```rust
use std::any::{Any, TypeId};
use std::collections::HashMap;

#[derive(Default)]
pub struct TypeMap {
    map: HashMap<TypeId, Box<dyn Any>>,
}

impl TypeMap {
    pub fn insert<T: Any>(&mut self, v: T) -> Option<T> {
        self.map
            .insert(TypeId::of::<T>(), Box::new(v))
            .and_then(|old| old.downcast::<T>().ok())
            .map(|b| *b)
    }
    pub fn get<T: Any>(&self) -> Option<&T> {
        self.map.get(&TypeId::of::<T>())?.downcast_ref()
    }
    pub fn get_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.map.get_mut(&TypeId::of::<T>())?.downcast_mut()
    }
    pub fn remove<T: Any>(&mut self) -> Option<T> {
        self.map.remove(&TypeId::of::<T>())?.downcast().ok().map(|b| *b)
    }
}

#[test]
fn d12() {
    let mut m = TypeMap::default();
    assert_eq!(m.insert(1u32), None);
    assert_eq!(m.insert(2u32), Some(1));
    *m.get_mut::<u32>().unwrap() += 1;
    assert_eq!(m.get::<u32>(), Some(&3));
    assert_eq!(m.remove::<u32>(), Some(3));
    assert_eq!(m.get::<u32>(), None);
}
```

</details>

---

## D13 — Callables (6 min)

An op table `[(&str, fn(i64, i64) -> i64); 3]` from non-capturing closures and `i64::max`;
`compose(f, g) -> impl Fn(A) -> C`; `pipeline(&[(char, i32)]) -> Vec<Box<dyn Fn(i32) -> i32>>`
with capturing closures. Then state from memory the sizes of a fn item, a fn pointer, a closure
capturing one `i32` by `move`, and a `Box<dyn Fn>`.

**What to check:** the array's type annotation makes closures coerce to `fn`; `move` in the
captured closures; return type annotation on the `map` closure (or each `Box::new` arm) so the
arms coerce to `Box<dyn Fn>`; sizes 0, 8, 4, 16.

<details><summary>Reference solution</summary>

```rust
pub type BinOp = fn(i64, i64) -> i64;

pub fn table() -> [(&'static str, BinOp); 3] {
    [("+", |a, b| a + b), ("*", |a, b| a * b), ("max", i64::max)]
}

pub fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |a| g(f(a))
}

pub fn pipeline(ops: &[(char, i32)]) -> Vec<Box<dyn Fn(i32) -> i32>> {
    ops.iter()
        .map(|&(op, n)| -> Box<dyn Fn(i32) -> i32> {
            match op {
                '+' => Box::new(move |x| x + n),
                '*' => Box::new(move |x| x * n),
                _ => Box::new(|x| x),
            }
        })
        .collect()
}

#[test]
fn d13() {
    assert_eq!((table()[2].1)(3, 9), 9);
    assert_eq!(compose(|x: i32| x + 1, |x: i32| x * 10)(1), 20);
    let p = pipeline(&[('+', 1), ('*', 3)]);
    assert_eq!(p.iter().fold(1, |acc, f| f(acc)), 6);
    let a = 1i32;
    assert_eq!(std::mem::size_of_val(&move |x: i32| x + a), 4);
}
```

</details>
