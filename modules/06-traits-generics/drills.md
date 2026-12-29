# Module 06 — Drills (muscle memory)

Rules:
* Write each drill **from a blank file** (`cargo new --lib drill` or a scratch file, then
  `rustc --edition 2024 --test drill.rs && ./drill`). No looking at notes, exercises, or earlier attempts.
* Start a timer. "Target" is the time a fluent Rust engineer needs. If you go over, finish anyway, then
  redo the drill the next day.
* Each drill lists **what to check**. Check it honestly, then compare with the reference solution
  (collapsed). Don't open the reference until you're done.
* Keep `cargo clippy -- -D warnings` clean (for a single file:
  `clippy-driver --edition 2024 --test drill.rs -D warnings`).

## Repetition schedule

Do each drill on the day it's introduced (see the README day plan), then again on **day +2, day +6, day +13 and day +29**
(that is, days 1, 3, 7, 14, 30 counting the first attempt as day 1). Log your times:

| Drill | Target | 1st | +2 | +6 | +13 | +29 |
|---|---|---|---|---|---|---|
| D1 Shape trait, generic + dyn | 8 min | | | | | |
| D2 Display + FromStr round trip | 10 min | | | | | |
| D3 `impl Trait` + 2024 captures | 6 min | | | | | |
| D4 Plugin registry skeleton | 12 min | | | | | |
| D5 Manual Ord for a priority | 8 min | | | | | |
| D6 Hash/Eq-consistent key | 8 min | | | | | |
| D7 From / TryFrom / `?` | 10 min | | | | | |
| D8 Vector2 operators | 10 min | | | | | |
| D9 Iterator + extension trait | 10 min | | | | | |
| D10 `clone_box` for `dyn Trait` | 8 min | | | | | |
| D11 Sealed trait + PhantomData units | 10 min | | | | | |
| D12 Borrow-aware newtype key | 8 min | | | | | |

---

## D1 — Shape trait, generic and dyn (target 8 min)

Write a `Shape` trait (`area`, `name`, default `describe` = `"<name>: <area:.1>"`), two shapes, then
`total_generic<S: Shape>(&[S])`, `total_dyn(&[Box<dyn Shape>])`, and `describe_any<S: Shape + ?Sized>(&S)`
callable with both `&Circle` and `&dyn Shape`. Add tests.

**Check:** default method uses required methods. `?Sized` present. A test mixes shapes in one `Vec<Box<dyn Shape>>`.
You can say aloud which function is monomorphized.

<details><summary>Reference solution</summary>

```rust
pub trait Shape {
    fn area(&self) -> f64;
    fn name(&self) -> &'static str;
    fn describe(&self) -> String {
        format!("{}: {:.1}", self.name(), self.area())
    }
}

pub struct Circle(pub f64);
pub struct Square(pub f64);

impl Shape for Circle {
    fn area(&self) -> f64 { std::f64::consts::PI * self.0 * self.0 }
    fn name(&self) -> &'static str { "circle" }
}
impl Shape for Square {
    fn area(&self) -> f64 { self.0 * self.0 }
    fn name(&self) -> &'static str { "square" }
}

pub fn total_generic<S: Shape>(v: &[S]) -> f64 { v.iter().map(Shape::area).sum() }
pub fn total_dyn(v: &[Box<dyn Shape>]) -> f64 { v.iter().map(|s| s.area()).sum() }
pub fn describe_any<S: Shape + ?Sized>(s: &S) -> String { s.describe() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert_eq!(total_generic(&[Square(1.0), Square(2.0)]), 5.0);
        let v: Vec<Box<dyn Shape>> = vec![Box::new(Square(2.0)), Box::new(Circle(1.0))];
        assert!((total_dyn(&v) - (4.0 + std::f64::consts::PI)).abs() < 1e-9);
        let d: &dyn Shape = &Square(3.0);
        assert_eq!(describe_any(d), "square: 9.0");
        assert_eq!(describe_any(&Square(3.0)), "square: 9.0");
    }
}
```
</details>

---

## D2 — `Display` + `FromStr` round trip (target 10 min)

`struct Point { x: i32, y: i32 }` displays as `(x, y)` and parses from the same format (allow spaces
around numbers). The error is an enum with `Display` + `std::error::Error`. Test the round trip.

**Check:** you implemented `Display`, not `ToString`. `"(1,2)".parse::<Point>()` works. Errors are
distinguishable (`Format` vs `Int(ParseIntError)`). There's `impl From<ParseIntError>` so `?` works.

<details><summary>Reference solution</summary>

```rust
use std::fmt;
use std::num::ParseIntError;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point { pub x: i32, pub y: i32 }

#[derive(Debug, PartialEq)]
pub enum ParsePointError { Format, Int(ParseIntError) }

impl fmt::Display for ParsePointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Format => f.write_str("expected `(x, y)`"),
            Self::Int(e) => write!(f, "bad integer: {e}"),
        }
    }
}
impl std::error::Error for ParsePointError {}
impl From<ParseIntError> for ParsePointError {
    fn from(e: ParseIntError) -> Self { Self::Int(e) }
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

impl FromStr for Point {
    type Err = ParsePointError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let inner = s.trim().strip_prefix('(').and_then(|r| r.strip_suffix(')'))
            .ok_or(ParsePointError::Format)?;
        let (a, b) = inner.split_once(',').ok_or(ParsePointError::Format)?;
        Ok(Point { x: a.trim().parse()?, y: b.trim().parse()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let p = Point { x: -3, y: 7 };
        assert_eq!(p.to_string().parse::<Point>(), Ok(p));
        assert_eq!("( 1 ,2 )".parse::<Point>(), Ok(Point { x: 1, y: 2 }));
        assert_eq!("1,2".parse::<Point>(), Err(ParsePointError::Format));
        assert!(matches!("(a,2)".parse::<Point>(), Err(ParsePointError::Int(_))));
    }
}
```
</details>

---

## D3 — `impl Trait` and edition-2024 captures (target 6 min)

Write: (a) `fn evens(limit: u32) -> impl Iterator<Item = u32>`; (b) `fn words(s: &str) -> impl Iterator<Item = &str>`;
(c) `fn counter(v: &[i32]) -> impl Fn() -> usize + use<>`, which returns a closure reporting `v.len()`, then a test
that pushes to the Vec while the closure is alive. Finally, write a comment explaining why (c) needs `use<>`
in edition 2024.

**Check:** (b) doesn't need `use<'_>`. In 2024 the elided lifetime is captured automatically. (c) compiles
only with `use<>`. Your comment mentions "captures all in-scope generic parameters including lifetimes".

<details><summary>Reference solution</summary>

```rust
pub fn evens(limit: u32) -> impl Iterator<Item = u32> {
    (0..limit).filter(|n| n % 2 == 0)
}

// Edition 2024: RPIT captures the elided lifetime of `s` automatically, so borrowing is fine.
pub fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split_whitespace()
}

// Edition 2024 RPIT captures all in-scope generic parameters *including lifetimes*, so without
// `use<>` the closure would be assumed to borrow `v`, and the caller couldn't mutate the Vec.
pub fn counter(v: &[i32]) -> impl Fn() -> usize + use<> {
    let n = v.len();
    move || n
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert_eq!(evens(7).collect::<Vec<_>>(), [0, 2, 4, 6]);
        assert_eq!(words(" a bc ").collect::<Vec<_>>(), ["a", "bc"]);
        let mut v = vec![1, 2];
        let c = counter(&v);
        v.push(3);
        assert_eq!(c() + v.len(), 5);
    }
}
```
</details>

---

## D4 — Plugin registry skeleton (target 12 min)

`trait Plugin { fn name(&self) -> &str; fn run(&mut self, input: &str) -> String; }`, a `Registry` holding
`HashMap<String, Box<dyn Plugin>>` plus registration order, with `register` (reject duplicates), `run(name, input)`,
and `names()`. Two plugins, one of them stateful. Tests.

**Check:** `get_mut(name)` with a `&str` (no `to_string()` for lookup). `entry` API for duplicate check.
Order is kept in a `Vec`, not relying on `HashMap` order.

<details><summary>Reference solution</summary>

```rust
use std::collections::hash_map::{Entry, HashMap};

pub trait Plugin {
    fn name(&self) -> &str;
    fn run(&mut self, input: &str) -> String;
}

pub struct Upper;
impl Plugin for Upper {
    fn name(&self) -> &str { "upper" }
    fn run(&mut self, input: &str) -> String { input.to_uppercase() }
}

#[derive(Default)]
pub struct Count(u32);
impl Plugin for Count {
    fn name(&self) -> &str { "count" }
    fn run(&mut self, input: &str) -> String { self.0 += 1; format!("{}:{input}", self.0) }
}

#[derive(Default)]
pub struct Registry {
    map: HashMap<String, Box<dyn Plugin>>,
    order: Vec<String>,
}

impl Registry {
    pub fn register(&mut self, p: Box<dyn Plugin>) -> Result<(), String> {
        match self.map.entry(p.name().to_string()) {
            Entry::Occupied(e) => Err(format!("duplicate: {}", e.key())),
            Entry::Vacant(e) => {
                self.order.push(e.key().clone());
                e.insert(p);
                Ok(())
            }
        }
    }
    pub fn run(&mut self, name: &str, input: &str) -> Option<String> {
        self.map.get_mut(name).map(|p| p.run(input))
    }
    pub fn names(&self) -> Vec<&str> { self.order.iter().map(String::as_str).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let mut r = Registry::default();
        r.register(Box::new(Upper)).unwrap();
        r.register(Box::new(Count::default())).unwrap();
        assert!(r.register(Box::new(Upper)).is_err());
        assert_eq!(r.names(), ["upper", "count"]);
        assert_eq!(r.run("upper", "hi").as_deref(), Some("HI"));
        assert_eq!(r.run("count", "a").as_deref(), Some("1:a"));
        assert_eq!(r.run("count", "b").as_deref(), Some("2:b"));
        assert_eq!(r.run("nope", "x"), None);
    }
}
```
</details>

---

## D5 — Manual `Ord` for a priority + `BinaryHeap` (target 8 min)

`struct Task { pri: u8, seq: u64, name: String }`. Highest `pri` pops first; ties pop in FIFO order (lowest `seq`).
`name` doesn't participate. Implement `Ord`, `PartialOrd`, `PartialEq`, `Eq` consistently; test with a `BinaryHeap`.

**Check:** `partial_cmp` returns `Some(self.cmp(other))`. `eq` is defined via `cmp`. `seq` comparison is swapped.
No `derive(PartialOrd)`.

<details><summary>Reference solution</summary>

```rust
use std::cmp::Ordering;
use std::collections::BinaryHeap;

pub struct Task { pub pri: u8, pub seq: u64, pub name: String }

impl Ord for Task {
    fn cmp(&self, o: &Self) -> Ordering {
        self.pri.cmp(&o.pri).then_with(|| o.seq.cmp(&self.seq))
    }
}
impl PartialOrd for Task {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) }
}
impl PartialEq for Task {
    fn eq(&self, o: &Self) -> bool { self.cmp(o) == Ordering::Equal }
}
impl Eq for Task {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pops_priority_then_fifo() {
        let mut h = BinaryHeap::new();
        let tasks = [(1, "low"), (9, "a"), (9, "b"), (5, "mid")];
        for (seq, (pri, name)) in tasks.into_iter().enumerate() {
            h.push(Task { pri, seq: seq as u64, name: name.into() });
        }
        let order: Vec<String> = std::iter::from_fn(|| h.pop().map(|t| t.name)).collect();
        assert_eq!(order, ["a", "b", "mid", "low"]);
    }
}
```
</details>

---

## D6 — Hash/Eq-consistent case-insensitive key (target 8 min)

`struct Key(String)` with ASCII-case-insensitive `PartialEq`/`Eq` and a matching `Hash` that doesn't allocate.
Test that a `HashSet<Key>` deduplicates `"Rust"`, `"RUST"`, `"rust"`.

**Check:** no `#[derive(Hash)]`. No `to_lowercase()` allocation in `hash`. You wrote the `0xff` terminator (or can
explain why `str`'s `Hash` has one).

<details><summary>Reference solution</summary>

```rust
use std::hash::{Hash, Hasher};

#[derive(Debug, Clone)]
pub struct Key(pub String);

impl PartialEq for Key {
    fn eq(&self, o: &Self) -> bool { self.0.eq_ignore_ascii_case(&o.0) }
}
impl Eq for Key {}

impl Hash for Key {
    fn hash<H: Hasher>(&self, h: &mut H) {
        for b in self.0.bytes() {
            h.write_u8(b.to_ascii_lowercase());
        }
        h.write_u8(0xff); // prefix-freedom, like `impl Hash for str`
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    #[test]
    fn dedups() {
        let s: HashSet<Key> =
            ["Rust", "RUST", "rust", "Go"].map(|w| Key(w.into())).into_iter().collect();
        assert_eq!(s.len(), 2);
        assert!(s.contains(&Key("gO".into())));
    }
}
```
</details>

---

## D7 — `From`, `TryFrom`, and `?` (target 10 min)

`struct Port(u16)` with `TryFrom<i64>` (valid range 1..=65535), `From<Port> for u16`, and
`fn parse_port(s: &str) -> Result<Port, AppError>` where `AppError` has `From<ParseIntError>` and `From<PortError>`
so the body is two `?`s. Also `fn connect(p: impl Into<u16>) -> u16`.

**Check:** no `impl Into`. You can say where `TryInto` comes from (blanket impl). `parse_port` has no `map_err`.

<details><summary>Reference solution</summary>

```rust
use std::num::ParseIntError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Port(u16);

#[derive(Debug, PartialEq)]
pub struct PortError(pub i64);

impl TryFrom<i64> for Port {
    type Error = PortError;
    fn try_from(v: i64) -> Result<Self, Self::Error> {
        match u16::try_from(v) {
            Ok(p) if p != 0 => Ok(Port(p)),
            _ => Err(PortError(v)),
        }
    }
}

impl From<Port> for u16 {
    fn from(p: Port) -> u16 { p.0 }
}

#[derive(Debug, PartialEq)]
pub enum AppError { Parse(ParseIntError), Port(PortError) }
impl From<ParseIntError> for AppError { fn from(e: ParseIntError) -> Self { Self::Parse(e) } }
impl From<PortError> for AppError { fn from(e: PortError) -> Self { Self::Port(e) } }

pub fn parse_port(s: &str) -> Result<Port, AppError> {
    let n: i64 = s.trim().parse()?;
    Ok(Port::try_from(n)?)
}

pub fn connect(p: impl Into<u16>) -> u16 { p.into() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert_eq!(parse_port(" 8080 ").map(u16::from), Ok(8080));
        assert_eq!(parse_port("0"), Err(AppError::Port(PortError(0))));
        assert_eq!(parse_port("70000"), Err(AppError::Port(PortError(70000))));
        assert!(matches!(parse_port("x"), Err(AppError::Parse(_))));
        let p: Result<Port, _> = 443_i64.try_into();
        assert_eq!(connect(p.unwrap()), 443);
        assert_eq!(connect(22_u8), 22); // u16: From<u8>
    }
}
```
</details>

---

## D8 — `Vector2` operators (target 10 min)

`Vector2 { x: f64, y: f64 }`: `Add`, `Sub`, `Neg`, `Mul<f64>`, `Mul<Vector2> for f64`, `AddAssign`, `Index<usize>`,
and `Sum` (owned and `&'a`). One test expression combining everything.

**Check:** `#[derive(Clone, Copy, PartialEq, Debug, Default)]`. `k * v` works. `vs.iter().sum::<Vector2>()` works.
Index panics on 2.

<details><summary>Reference solution</summary>

```rust
use std::iter::Sum;
use std::ops::{Add, AddAssign, Index, Mul, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vector2 { pub x: f64, pub y: f64 }

impl Add for Vector2 {
    type Output = Self;
    fn add(self, o: Self) -> Self { Self { x: self.x + o.x, y: self.y + o.y } }
}
impl Sub for Vector2 {
    type Output = Self;
    fn sub(self, o: Self) -> Self { Self { x: self.x - o.x, y: self.y - o.y } }
}
impl Neg for Vector2 {
    type Output = Self;
    fn neg(self) -> Self { Self { x: -self.x, y: -self.y } }
}
impl Mul<f64> for Vector2 {
    type Output = Self;
    fn mul(self, k: f64) -> Self { Self { x: self.x * k, y: self.y * k } }
}
impl Mul<Vector2> for f64 {
    type Output = Vector2;
    fn mul(self, v: Vector2) -> Vector2 { v * self }
}
impl AddAssign for Vector2 { fn add_assign(&mut self, o: Self) { self.x += o.x; self.y += o.y; } }
impl Index<usize> for Vector2 {
    type Output = f64;
    fn index(&self, i: usize) -> &f64 {
        match i { 0 => &self.x, 1 => &self.y, _ => panic!("index {i} out of range") }
    }
}
impl Sum for Vector2 {
    fn sum<I: Iterator<Item = Self>>(it: I) -> Self { it.fold(Self::default(), Add::add) }
}
impl<'a> Sum<&'a Vector2> for Vector2 {
    fn sum<I: Iterator<Item = &'a Vector2>>(it: I) -> Self { it.copied().sum() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ops() {
        let a = Vector2 { x: 1.0, y: 2.0 };
        let b = Vector2 { x: 3.0, y: 4.0 };
        let mut c = -(2.0 * a) + b * 0.5 - a;
        c += a;
        assert_eq!(c, Vector2 { x: -0.5, y: -2.0 });
        assert_eq!(c[1], -2.0);
        assert_eq!([a, b].iter().sum::<Vector2>(), Vector2 { x: 4.0, y: 6.0 });
    }
}
```
</details>

---

## D9 — Implement `Iterator` + an extension trait (target 10 min)

`struct Countdown(u32)` yields `n, n-1, ..., 1`. Override `size_hint` exactly and implement `ExactSizeIterator`.
Then `trait EveryOther: Iterator + Sized { fn every_other(self) -> StepBy<Self> }` with a blanket impl.

**Check:** `type Item = u32`. `size_hint` returns `(n, Some(n))`. `.len()` works. Blanket impl body is `{}`.

<details><summary>Reference solution</summary>

```rust
use std::iter::StepBy;

pub struct Countdown(pub u32);

impl Iterator for Countdown {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.0 == 0 { return None; }
        let v = self.0;
        self.0 -= 1;
        Some(v)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.0 as usize;
        (n, Some(n))
    }
}
impl ExactSizeIterator for Countdown {}

pub trait EveryOther: Iterator + Sized {
    fn every_other(self) -> StepBy<Self> { self.step_by(2) }
}
impl<I: Iterator> EveryOther for I {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert_eq!(Countdown(3).collect::<Vec<_>>(), [3, 2, 1]);
        assert_eq!(Countdown(5).len(), 5);
        assert_eq!(Countdown(5).every_other().collect::<Vec<_>>(), [5, 3, 1]);
        assert_eq!(Countdown(0).next(), None);
    }
}
```
</details>

---

## D10 — `clone_box`: cloneable `Box<dyn Trait>` (target 8 min)

`trait Widget: WidgetClone { fn draw(&self) -> String; fn new(label: &str) -> Self where Self: Sized; }`. Make
`Vec<Box<dyn Widget>>` cloneable (deep) using a helper trait with a blanket impl. Test that the clone is independent.

**Check:** `where Self: Sized` on `new`. Blanket `impl<T: Widget + Clone + 'static> WidgetClone for T`.
`impl Clone for Box<dyn Widget>` uses `(**self).clone_box()`.

<details><summary>Reference solution</summary>

```rust
pub trait WidgetClone {
    fn clone_box(&self) -> Box<dyn Widget>;
}
impl<T: Widget + Clone + 'static> WidgetClone for T {
    fn clone_box(&self) -> Box<dyn Widget> { Box::new(self.clone()) }
}

pub trait Widget: WidgetClone {
    fn draw(&self) -> String;
    fn set_label(&mut self, l: &str);
    fn new(label: &str) -> Self where Self: Sized;
}

impl Clone for Box<dyn Widget> {
    fn clone(&self) -> Self { (**self).clone_box() }
}

#[derive(Clone)]
pub struct Button(String);
impl Widget for Button {
    fn draw(&self) -> String { format!("[{}]", self.0) }
    fn set_label(&mut self, l: &str) { self.0 = l.to_string(); }
    fn new(label: &str) -> Self { Button(label.to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deep_clone() {
        let mut v: Vec<Box<dyn Widget>> = vec![Box::new(Button::new("ok"))];
        let snap = v.clone();
        v[0].set_label("cancel");
        assert_eq!(v[0].draw(), "[cancel]");
        assert_eq!(snap[0].draw(), "[ok]");
    }
}
```
</details>

---

## D11 — Sealed trait + `PhantomData` units (target 10 min)

Sealed `trait Currency { const CODE: &'static str; const CENTS_PER_UNIT: i64; }` with `Usd` and `Jpy` (0 decimals:
`CENTS_PER_UNIT = 1`). `Money<C>` stores `i64` minor units with `PhantomData<C>`. Implement `Add` (same currency
only) and `Display` (`"12.34 USD"`, `"500 JPY"`). Manual `Clone`/`Copy` (no bound on `C`).

**Check:** the `Sealed` trait sits in a private module. `size_of::<Money<Usd>>() == 8`. `Money<Usd> + Money<Jpy>`
doesn't compile (try it, then delete the line).

<details><summary>Reference solution</summary>

```rust
use std::fmt;
use std::marker::PhantomData;
use std::ops::Add;

mod private { pub trait Sealed {} }

pub trait Currency: private::Sealed {
    const CODE: &'static str;
    const CENTS_PER_UNIT: i64;
}

pub struct Usd;
pub struct Jpy;
impl private::Sealed for Usd {}
impl private::Sealed for Jpy {}
impl Currency for Usd { const CODE: &'static str = "USD"; const CENTS_PER_UNIT: i64 = 100; }
impl Currency for Jpy { const CODE: &'static str = "JPY"; const CENTS_PER_UNIT: i64 = 1; }

pub struct Money<C: Currency> { minor: i64, _c: PhantomData<C> }

impl<C: Currency> Money<C> {
    pub fn from_minor(minor: i64) -> Self { Money { minor, _c: PhantomData } }
}
impl<C: Currency> Clone for Money<C> { fn clone(&self) -> Self { *self } }
impl<C: Currency> Copy for Money<C> {}

impl<C: Currency> Add for Money<C> {
    type Output = Self;
    fn add(self, o: Self) -> Self { Self::from_minor(self.minor + o.minor) }
}

impl<C: Currency> fmt::Display for Money<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if C::CENTS_PER_UNIT == 1 {
            write!(f, "{} {}", self.minor, C::CODE)
        } else {
            let (u, c) = (self.minor / C::CENTS_PER_UNIT, (self.minor % C::CENTS_PER_UNIT).abs());
            write!(f, "{u}.{c:02} {}", C::CODE)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let a = Money::<Usd>::from_minor(1200);
        let b = Money::<Usd>::from_minor(34);
        assert_eq!((a + b).to_string(), "12.34 USD");
        assert_eq!(Money::<Jpy>::from_minor(500).to_string(), "500 JPY");
        assert_eq!(size_of::<Money<Usd>>(), 8);
        let c = a; // Copy
        assert_eq!((a + c).to_string(), "24.00 USD");
    }
}
```

Note the simple formatting is wrong for negative amounts between -1 and 0 (`-0.50` prints as `0.50`). Fixing it is
a good 2-minute extension.
</details>

---

## D12 — `Borrow`-aware newtype key (target 8 min)

`struct Sku(String)` (validated: non-empty, uppercase ASCII letters/digits). Use it as a `HashMap<Sku, u32>` key
looked up by `&str`. Write the generic `fn lookup<'m, K, V, Q>(m: &'m HashMap<K, V>, k: &Q) -> Option<&'m V>`
with std's exact bounds.

**Check:** `impl Borrow<str> for Sku`. The derived `Hash`/`Eq` on the single field make the contract hold (say
why). `Q: ?Sized`. No allocation in lookups.

<details><summary>Reference solution</summary>

```rust
use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Sku(String);

impl Sku {
    pub fn new(s: &str) -> Option<Sku> {
        let ok = !s.is_empty() && s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
        ok.then(|| Sku(s.to_string()))
    }
}

// Sound: derived Hash/Eq of a single-field struct are exactly the inner String's, which equal str's.
impl Borrow<str> for Sku {
    fn borrow(&self) -> &str { &self.0 }
}

pub fn lookup<'m, K, V, Q>(m: &'m HashMap<K, V>, k: &Q) -> Option<&'m V>
where
    K: Borrow<Q> + Hash + Eq,
    Q: Hash + Eq + ?Sized,
{
    m.get(k)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let mut stock = HashMap::new();
        stock.insert(Sku::new("AB12").unwrap(), 5);
        assert_eq!(stock.get("AB12"), Some(&5));
        assert_eq!(lookup(&stock, "AB12"), Some(&5));
        assert_eq!(lookup(&stock, "ZZ"), None);
        assert!(Sku::new("ab").is_none());
    }
}
```
</details>
