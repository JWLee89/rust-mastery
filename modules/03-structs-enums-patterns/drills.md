# Module 03 — Drills (muscle memory)

**How to drill**

1. Open a blank scratch file (`cargo new --lib /tmp/drill && cd /tmp/drill`, write in `src/lib.rs`). No looking at notes, exercises or these solutions.
2. Start a timer. Write the code *and* the listed tests from memory. Run `cargo test` and `cargo clippy -- -D warnings`.
3. Stop the timer when both are green. Record the time next to the drill (a simple table in a notes file).
4. Only then open the reference solution and diff: idioms you missed, unnecessary clones, `_ =>` arms you could have avoided.

**Pass criteria:** under target time, zero clippy warnings, no `.clone()` that the reference doesn't have, no `unwrap()` outside tests.

**Repetition schedule** (spaced repetition): do each drill on the day it is introduced (see the README day plan), then again on **day +2, day +6, day +13 and day +29** (that is, days 1, 3, 7, 14, 30 counting the first as day 1). If you miss the target time, reset that drill's schedule to "tomorrow". After day 30 put it into a monthly rotation with other modules' drills.

| # | drill | target | introduced |
|---|---|---|---|
| D1 | Point & Rect with methods | 8 min | day 1 |
| D2 | Newtype + config with struct update | 8 min | day 1 |
| D3 | Shape enum | 8 min | day 2 |
| D4 | Size table from memory | 5 min | day 2 |
| D5 | Slice-pattern toolkit | 8 min | day 3 |
| D6 | Pattern classifier | 6 min | day 3 |
| D7 | Config-line parser with let-else / let chains | 10 min | day 4 |
| D8 | Six combinator one-liners | 8 min | day 4 |
| D9 | Command parser | 12 min | day 5 |
| D10 | Ladder-to-combinator refactor | 6 min | day 5 |
| D11 | Door state machine, two styles | 12 min | day 6 |
| D12 | Boxed expression tree | 12 min | day 7 |
| D13 | Tiny stack VM | 15 min | day 8 |

---

## D1 — Point & Rect with methods (8 min)

Write `Point { x: f64, y: f64 }` (derive `Debug, Clone, Copy, PartialEq, Default`) with `new`, `distance(&self, other: Point)`, `translate(&mut self, dx, dy)`. Write `Rect { origin: Point, w: f64, h: f64 }` with `new`, `square(origin, side)`, `area(&self)`, `contains(&self, p: Point) -> bool` (edges inclusive), and `into_parts(self) -> (Point, f64, f64)`.
**Tests:** distance 3-4-5; translate; contains on edge and outside; square area.
**Check:** field init shorthand used; correct receivers; `Self` in constructors.

<details><summary>Reference solution</summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    pub fn distance(&self, other: Point) -> f64 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }
    pub fn translate(&mut self, dx: f64, dy: f64) {
        self.x += dx;
        self.y += dy;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub origin: Point,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(origin: Point, w: f64, h: f64) -> Self {
        Self { origin, w, h }
    }
    pub fn square(origin: Point, side: f64) -> Self {
        Self::new(origin, side, side)
    }
    pub fn area(&self) -> f64 {
        self.w * self.h
    }
    pub fn contains(&self, p: Point) -> bool {
        (self.origin.x..=self.origin.x + self.w).contains(&p.x)
            && (self.origin.y..=self.origin.y + self.h).contains(&p.y)
    }
    pub fn into_parts(self) -> (Point, f64, f64) {
        (self.origin, self.w, self.h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert_eq!(Point::new(0.0, 0.0).distance(Point::new(3.0, 4.0)), 5.0);
        let mut p = Point::default();
        p.translate(1.0, 2.0);
        assert_eq!(p, Point::new(1.0, 2.0));
        let r = Rect::square(Point::default(), 2.0);
        assert_eq!(r.area(), 4.0);
        assert!(r.contains(Point::new(2.0, 0.0)));
        assert!(!r.contains(Point::new(2.1, 0.0)));
        assert_eq!(r.into_parts().1, 2.0);
    }
}
```
</details>

## D2 — Newtype + config with struct update (8 min)

Write `UserId(NonZeroU32)` with `new(u32) -> Option<Self>` and `get(self) -> u32`; assert `size_of::<Option<UserId>>() == 4`. Write `Config { name: String, verbose: bool, retries: u32 }` with a hand-written `Default` (`"app"`, `false`, `3`) and `fn loud(base: &Config) -> Config` that sets `verbose: true` and keeps the rest using struct update syntax.
**Check:** `map(UserId)` (constructor as function); `..base.clone()` (why is the clone needed?).

<details><summary>Reference solution</summary>

```rust
use std::num::NonZeroU32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UserId(NonZeroU32);

impl UserId {
    pub fn new(raw: u32) -> Option<Self> {
        NonZeroU32::new(raw).map(UserId)
    }
    pub fn get(self) -> u32 {
        self.0.get()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub name: String,
    pub verbose: bool,
    pub retries: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self { name: "app".to_string(), verbose: false, retries: 3 }
    }
}

// `base` is borrowed, and `..` would MOVE `name` out of it: clone the base.
pub fn loud(base: &Config) -> Config {
    Config { verbose: true, ..base.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert_eq!(std::mem::size_of::<Option<UserId>>(), 4);
        assert_eq!(UserId::new(0), None);
        assert_eq!(UserId::new(7).map(UserId::get), Some(7));
        let c = loud(&Config::default());
        assert!(c.verbose);
        assert_eq!(c.retries, 3);
    }
}
```
</details>

## D3 — Shape enum (8 min)

`enum Shape { Circle { r: f64 }, Rect { w: f64, h: f64 }, Triangle { a: f64, b: f64, c: f64 } }` with `area(&self)` (Heron for triangles), `name(&self) -> &'static str`, `scale(&mut self, k: f64)`, and `fn largest(shapes: &[Shape]) -> Option<&Shape>`.
**Check:** no `_` arms; `scale` mutates through `&mut self` bindings (`*r *= k`); `largest` returns `None` on empty.

<details><summary>Reference solution</summary>

```rust
use std::f64::consts::PI;

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Circle { r: f64 },
    Rect { w: f64, h: f64 },
    Triangle { a: f64, b: f64, c: f64 },
}

impl Shape {
    pub fn area(&self) -> f64 {
        match self {
            Shape::Circle { r } => PI * r * r,
            Shape::Rect { w, h } => w * h,
            Shape::Triangle { a, b, c } => {
                let s = (a + b + c) / 2.0;
                (s * (s - a) * (s - b) * (s - c)).sqrt()
            }
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Shape::Circle { .. } => "circle",
            Shape::Rect { .. } => "rect",
            Shape::Triangle { .. } => "triangle",
        }
    }
    pub fn scale(&mut self, k: f64) {
        match self {
            Shape::Circle { r } => *r *= k,
            Shape::Rect { w, h } => {
                *w *= k;
                *h *= k;
            }
            Shape::Triangle { a, b, c } => {
                *a *= k;
                *b *= k;
                *c *= k;
            }
        }
    }
}

pub fn largest(shapes: &[Shape]) -> Option<&Shape> {
    let mut best: Option<&Shape> = None;
    for s in shapes {
        if best.is_none_or(|b| s.area() > b.area()) {
            best = Some(s);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let mut t = Shape::Triangle { a: 3.0, b: 4.0, c: 5.0 };
        assert_eq!(t.area(), 6.0);
        t.scale(2.0);
        assert_eq!(t.area(), 24.0);
        let v = [Shape::Rect { w: 1.0, h: 1.0 }, Shape::Circle { r: 1.0 }];
        assert_eq!(largest(&v).map(Shape::name), Some("circle"));
        assert_eq!(largest(&[]), None);
    }
}
```
</details>

## D4 — Size table from memory (5 min)

Without running anything, write a test asserting `size_of` for: `Option<u8>`, `Option<u32>`, `Option<u64>`, `Option<bool>`, `Option<char>`, `Option<&u8>`, `Option<Box<u8>>`, `Option<NonZeroU32>`, `Option<String>`, `Option<&str>`, `enum { A(u8), B(u64) }`, `Result<String, String>`. Then run it.
**Check:** for every wrong answer, say out loud which niche you forgot.

<details><summary>Reference solution</summary>

```rust
#[cfg(test)]
mod tests {
    use std::mem::size_of;
    use std::num::NonZeroU32;

    #[allow(dead_code)]
    enum Mixed {
        A(u8),
        B(u64),
    }

    #[test]
    fn sizes() {
        assert_eq!(size_of::<Option<u8>>(), 2);
        assert_eq!(size_of::<Option<u32>>(), 8);
        assert_eq!(size_of::<Option<u64>>(), 16);
        assert_eq!(size_of::<Option<bool>>(), 1);
        assert_eq!(size_of::<Option<char>>(), 4);
        assert_eq!(size_of::<Option<&u8>>(), 8);
        assert_eq!(size_of::<Option<Box<u8>>>(), 8);
        assert_eq!(size_of::<Option<NonZeroU32>>(), 4);
        assert_eq!(size_of::<Option<String>>(), 24);
        assert_eq!(size_of::<Option<&str>>(), 16);
        assert_eq!(size_of::<Mixed>(), 16);
        assert_eq!(size_of::<Result<String, String>>(), 32);
    }
}
```
</details>

## D5 — Slice-pattern toolkit (8 min)

Write, using only slice patterns (no indexing, no `.len()` comparisons): `describe(&[i32]) -> String` (`"empty"`, `"one: x"`, `"two: x y"`, `"many: first..last"`), `is_palindrome<T: PartialEq>(&[T]) -> bool` (recursive), and `sum_pairs(&[i32]) -> Vec<i32>` (sum adjacent non-overlapping pairs; an odd last element stands alone).
**Check:** `[first, .., last]`, `[a, b, rest @ ..]`, recursion on `rest`.

<details><summary>Reference solution</summary>

```rust
pub fn describe(xs: &[i32]) -> String {
    match xs {
        [] => "empty".to_string(),
        [x] => format!("one: {x}"),
        [x, y] => format!("two: {x} {y}"),
        [first, .., last] => format!("many: {first}..{last}"),
    }
}

pub fn is_palindrome<T: PartialEq>(xs: &[T]) -> bool {
    match xs {
        [] | [_] => true,
        [first, middle @ .., last] => first == last && is_palindrome(middle),
    }
}

pub fn sum_pairs(xs: &[i32]) -> Vec<i32> {
    let mut out = Vec::new();
    let mut rest = xs;
    loop {
        match rest {
            [a, b, tail @ ..] => {
                out.push(a + b);
                rest = tail;
            }
            [last] => {
                out.push(*last);
                break;
            }
            [] => break,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert_eq!(describe(&[]), "empty");
        assert_eq!(describe(&[1, 2, 3]), "many: 1..3");
        assert!(is_palindrome(b"racecar"));
        assert!(!is_palindrome(&[1, 2]));
        assert_eq!(sum_pairs(&[1, 2, 3, 4, 5]), vec![3, 7, 5]);
    }
}
```
</details>

## D6 — Pattern classifier (6 min)

`fn classify(n: i64) -> String`: negative -> `"negative"`; 0 -> `"zero"`; 1..=9 -> `"digit N"` (use `@`); even numbers 10..100 (exclusive) -> `"even two-digit"` (guard); others below 100 -> `"two-digit"`; else `"big"`. Also `fn is_ident_start(c: char) -> bool` with `matches!`.
**Check:** no `_` needed for integers if your ranges cover everything (`i64::MIN..0`, `100..`).

<details><summary>Reference solution</summary>

```rust
pub fn classify(n: i64) -> String {
    match n {
        i64::MIN..0 => "negative".to_string(),
        0 => "zero".to_string(),
        d @ 1..=9 => format!("digit {d}"),
        t @ 10..100 if t % 2 == 0 => "even two-digit".to_string(),
        10..100 => "two-digit".to_string(),
        100.. => "big".to_string(),
    }
}

pub fn is_ident_start(c: char) -> bool {
    matches!(c, 'a'..='z' | 'A'..='Z' | '_')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert_eq!(classify(-5), "negative");
        assert_eq!(classify(7), "digit 7");
        assert_eq!(classify(42), "even two-digit");
        assert_eq!(classify(43), "two-digit");
        assert_eq!(classify(100), "big");
        assert!(is_ident_start('_') && !is_ident_start('1'));
    }
}
```
</details>

## D7 — Config-line parser with let-else / let chains (10 min)

`fn parse_config(text: &str) -> Result<Vec<(String, u32)>, String>`: for each line, trim; skip empty lines and lines starting with `#`; split on `=` (missing -> `Err("line N: missing '='")`, N 1-based); key trimmed non-empty; value parsed as `u32` (else `Err("line N: bad number")`). Use `let-else` for both failure cases and one let chain somewhere (e.g. `if let Some(c) = line.chars().next() && c == '#'`).
**Check:** the happy path is never indented more than one level inside the loop.

<details><summary>Reference solution</summary>

```rust
pub fn parse_config(text: &str) -> Result<Vec<(String, u32)>, String> {
    let mut out = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(c) = line.chars().next()
            && c == '#'
        {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("line {n}: missing '='"));
        };
        let key = key.trim();
        let Ok(value) = value.trim().parse::<u32>() else {
            return Err(format!("line {n}: bad number"));
        };
        if key.is_empty() {
            return Err(format!("line {n}: empty key"));
        }
        out.push((key.to_string(), value));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let ok = parse_config("# c\n a = 1\n\nb=2");
        assert_eq!(ok, Ok(vec![("a".into(), 1), ("b".into(), 2)]));
        assert_eq!(parse_config("x"), Err("line 1: missing '='".into()));
        assert_eq!(parse_config("\nx=y"), Err("line 2: bad number".into()));
    }
}
```
</details>

## D8 — Six combinator one-liners (8 min)

Each body must be a single expression:
1. `fn first_even(v: &[u32]) -> Option<u32>` — first element, only if even (`first`, `copied`, `filter`).
2. `fn len_or_zero(s: &Option<String>) -> usize` (`as_deref`, `map_or`).
3. `fn parse_or(s: &str, d: i32) -> i32` (`parse`, `ok`, `unwrap_or`).
4. `fn require(o: Option<u8>) -> Result<u8, String>` with message `"missing"` (`ok_or_else`).
5. `fn both(a: Option<i32>, b: Option<i32>) -> Option<i32>` — sum if both (`zip`, `map`).
6. `fn opt_parse(s: Option<&str>) -> Result<Option<u8>, std::num::ParseIntError>` (`map`, `transpose`).

<details><summary>Reference solution</summary>

```rust
pub fn first_even(v: &[u32]) -> Option<u32> {
    v.first().copied().filter(|n| n % 2 == 0)
}
pub fn len_or_zero(s: &Option<String>) -> usize {
    s.as_deref().map_or(0, str::len)
}
pub fn parse_or(s: &str, d: i32) -> i32 {
    s.parse().ok().unwrap_or(d)
}
pub fn require(o: Option<u8>) -> Result<u8, String> {
    o.ok_or_else(|| "missing".to_string())
}
pub fn both(a: Option<i32>, b: Option<i32>) -> Option<i32> {
    a.zip(b).map(|(x, y)| x + y)
}
pub fn opt_parse(s: Option<&str>) -> Result<Option<u8>, std::num::ParseIntError> {
    s.map(str::parse::<u8>).transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert_eq!(first_even(&[4, 1]), Some(4));
        assert_eq!(first_even(&[3]), None);
        assert_eq!(len_or_zero(&None), 0);
        assert_eq!(parse_or("x", 7), 7);
        assert_eq!(require(None), Err("missing".into()));
        assert_eq!(both(Some(1), Some(2)), Some(3));
        assert_eq!(opt_parse(None), Ok(None));
        assert!(opt_parse(Some("300")).is_err());
    }
}
```
</details>

## D9 — Command parser (12 min)

`enum Command { Push(i64), Pop, Add, Jump { label: String }, Quit }` and `enum ParseError { Empty, UnknownCommand(String), MissingArg, BadNumber(String), TooManyArgs }`. `fn parse(line: &str) -> Result<Command, ParseError>`; command word case-insensitive; split on whitespace.
**Check:** collect words into a `Vec<&str>` and match on the *slice* `(cmd, args)` — e.g. `match (cmd.as_str(), args) { ("push", [n]) => .., ("push", []) => Err(MissingArg), ... }`.

<details><summary>Reference solution</summary>

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Push(i64),
    Pop,
    Add,
    Jump { label: String },
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    UnknownCommand(String),
    MissingArg,
    BadNumber(String),
    TooManyArgs,
}

pub fn parse(line: &str) -> Result<Command, ParseError> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [cmd, args @ ..] = words.as_slice() else {
        return Err(ParseError::Empty);
    };
    let cmd = cmd.to_ascii_lowercase();
    match (cmd.as_str(), args) {
        ("push", [n]) => n
            .parse()
            .map(Command::Push)
            .map_err(|_| ParseError::BadNumber(n.to_string())),
        ("jump", [label]) => Ok(Command::Jump { label: label.to_string() }),
        ("push" | "jump", []) => Err(ParseError::MissingArg),
        ("pop", []) => Ok(Command::Pop),
        ("add", []) => Ok(Command::Add),
        ("quit", []) => Ok(Command::Quit),
        ("push" | "jump" | "pop" | "add" | "quit", _) => Err(ParseError::TooManyArgs),
        (other, _) => Err(ParseError::UnknownCommand(other.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert_eq!(parse(" PUSH  -4 "), Ok(Command::Push(-4)));
        assert_eq!(parse("jump end"), Ok(Command::Jump { label: "end".into() }));
        assert_eq!(parse(""), Err(ParseError::Empty));
        assert_eq!(parse("push"), Err(ParseError::MissingArg));
        assert_eq!(parse("push x"), Err(ParseError::BadNumber("x".into())));
        assert_eq!(parse("pop 1"), Err(ParseError::TooManyArgs));
        assert_eq!(parse("fly"), Err(ParseError::UnknownCommand("fly".into())));
    }
}
```
</details>

## D10 — Ladder-to-combinator refactor (6 min)

Type this ladder first (it is part of the drill), then write `fast` with the same behaviour and no `match`/`if let`:

```rust
pub fn slow(input: Option<&str>) -> u32 {
    match input {
        Some(s) => match s.strip_prefix("id-") {
            Some(rest) => match rest.parse::<u32>() {
                Ok(n) if n != 0 => n,
                _ => 1,
            },
            None => 1,
        },
        None => 1,
    }
}
```

<details><summary>Reference solution</summary>

```rust
pub fn fast(input: Option<&str>) -> u32 {
    input
        .and_then(|s| s.strip_prefix("id-"))
        .and_then(|rest| rest.parse::<u32>().ok())
        .filter(|&n| n != 0)
        .unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_as_slow() {
        // `slow` is the ladder you typed at the start of the drill.
        for c in [None, Some("id-5"), Some("id-0"), Some("id-x"), Some("5")] {
            assert_eq!(fast(c), slow(c), "{c:?}");
        }
        assert_eq!(fast(Some("id-42")), 42);
    }
}
```
</details>

## D11 — Door state machine, two styles (12 min)

`enum Door { Open, Closed, Locked { code: u32 } }`, `enum Action { Open, Close, Lock(u32), Unlock(u32) }`.
Style 1: `fn next(self, a: Action) -> Door` matching on `(self, a)`; unlocking with the wrong code stays locked; nonsensical actions leave the state unchanged — list them explicitly, no `(s, _) => s`.
Style 2: `struct Building { door: Door, log: Vec<String> }` with `fn act(&mut self, a: Action)` that uses `std::mem::replace` to take the old door out, calls `next`, and logs `"open->closed"`-style transitions.

<details><summary>Reference solution</summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Door {
    Open,
    Closed,
    Locked { code: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Open,
    Close,
    Lock(u32),
    Unlock(u32),
}

impl Door {
    pub fn next(self, a: Action) -> Door {
        match (self, a) {
            (Door::Closed, Action::Open) => Door::Open,
            (Door::Open, Action::Close) => Door::Closed,
            (Door::Closed, Action::Lock(code)) => Door::Locked { code },
            (Door::Locked { code }, Action::Unlock(k)) if k == code => Door::Closed,
            (Door::Locked { .. }, Action::Unlock(_))
            | (Door::Locked { .. }, Action::Open | Action::Close | Action::Lock(_))
            | (Door::Open, Action::Open | Action::Lock(_) | Action::Unlock(_))
            | (Door::Closed, Action::Close | Action::Unlock(_)) => self,
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Door::Open => "open",
            Door::Closed => "closed",
            Door::Locked { .. } => "locked",
        }
    }
}

pub struct Building {
    pub door: Door,
    pub log: Vec<String>,
}

impl Building {
    pub fn act(&mut self, a: Action) {
        // Door is Copy so `self.door.next(a)` would do; mem::replace is the
        // pattern you need once a state owns heap data.
        let old = std::mem::replace(&mut self.door, Door::Closed);
        let new = old.next(a);
        if new != old {
            self.log.push(format!("{}->{}", old.name(), new.name()));
        }
        self.door = new;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let d = Door::Closed.next(Action::Lock(42));
        assert_eq!(d.next(Action::Unlock(1)), Door::Locked { code: 42 });
        assert_eq!(d.next(Action::Unlock(42)), Door::Closed);
        let mut b = Building { door: Door::Open, log: vec![] };
        b.act(Action::Close);
        b.act(Action::Close);
        b.act(Action::Lock(1));
        assert_eq!(b.log, ["open->closed", "closed->locked"]);
    }
}
```
</details>

## D12 — Boxed expression tree (12 min)

`enum Expr { Num(f64), Add(Box<Expr>, Box<Expr>), Mul(Box<Expr>, Box<Expr>), Neg(Box<Expr>) }` with `eval(&self) -> f64`, `fn render(&self) -> String` (fully parenthesised: `"(1 + (2 * 3))"`), and `count(&self) -> usize`. Build `(1 + 2) * -3` in a test.
**Check:** or-pattern `Add(a, b) | Mul(a, b)` in `count`; method calls auto-deref through `Box`.

<details><summary>Reference solution</summary>

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f64),
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
}

impl Expr {
    pub fn eval(&self) -> f64 {
        match self {
            Expr::Num(n) => *n,
            Expr::Add(a, b) => a.eval() + b.eval(),
            Expr::Mul(a, b) => a.eval() * b.eval(),
            Expr::Neg(e) => -e.eval(),
        }
    }
    pub fn render(&self) -> String {
        match self {
            Expr::Num(n) => n.to_string(),
            Expr::Add(a, b) => format!("({} + {})", a.render(), b.render()),
            Expr::Mul(a, b) => format!("({} * {})", a.render(), b.render()),
            Expr::Neg(e) => format!("-{}", e.render()),
        }
    }
    pub fn count(&self) -> usize {
        match self {
            Expr::Num(_) => 1,
            Expr::Add(a, b) | Expr::Mul(a, b) => 1 + a.count() + b.count(),
            Expr::Neg(e) => 1 + e.count(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let n = |x| Box::new(Expr::Num(x));
        let e = Expr::Mul(Box::new(Expr::Add(n(1.0), n(2.0))), Box::new(Expr::Neg(n(3.0))));
        assert_eq!(e.eval(), -9.0);
        assert_eq!(e.render(), "((1 + 2) * -3)");
        assert_eq!(e.count(), 6);
    }
}
```
</details>

## D13 — Tiny stack VM (15 min)

`enum Instr { Push(i64), Add, Mul, Dup, Swap, JumpIfZero(usize), Halt }`, `enum VmError { StackUnderflow { pc: usize }, Overflow { pc: usize }, BadJump { pc: usize } }`. `fn run(program: &[Instr]) -> Result<Option<i64>, VmError>` returns the top of the stack at `Halt` or at the end of the program (`None` if the stack is empty). `JumpIfZero(t)` pops; if the popped value is 0 jump to `t` (t must be `<= program.len()`, else `BadJump`).
**Check:** `let Some(x) = stack.pop() else { return Err(..) }`; `checked_add(..).ok_or(..)?`; `while let Some(instr) = program.get(pc)`.

<details><summary>Reference solution</summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instr {
    Push(i64),
    Add,
    Mul,
    Dup,
    Swap,
    JumpIfZero(usize),
    Halt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmError {
    StackUnderflow { pc: usize },
    Overflow { pc: usize },
    BadJump { pc: usize },
}

fn pop(stack: &mut Vec<i64>, pc: usize) -> Result<i64, VmError> {
    stack.pop().ok_or(VmError::StackUnderflow { pc })
}

pub fn run(program: &[Instr]) -> Result<Option<i64>, VmError> {
    let mut stack = Vec::new();
    let mut pc = 0;
    while let Some(&instr) = program.get(pc) {
        let mut next = pc + 1;
        match instr {
            Instr::Push(n) => stack.push(n),
            Instr::Add | Instr::Mul => {
                let (b, a) = (pop(&mut stack, pc)?, pop(&mut stack, pc)?);
                let r = if instr == Instr::Add { a.checked_add(b) } else { a.checked_mul(b) };
                stack.push(r.ok_or(VmError::Overflow { pc })?);
            }
            Instr::Dup => {
                let Some(&top) = stack.last() else {
                    return Err(VmError::StackUnderflow { pc });
                };
                stack.push(top);
            }
            Instr::Swap => {
                let len = stack.len();
                if len < 2 {
                    return Err(VmError::StackUnderflow { pc });
                }
                stack.swap(len - 1, len - 2);
            }
            Instr::JumpIfZero(target) => {
                if target > program.len() {
                    return Err(VmError::BadJump { pc });
                }
                if pop(&mut stack, pc)? == 0 {
                    next = target;
                }
            }
            Instr::Halt => break,
        }
        pc = next;
    }
    Ok(stack.last().copied())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Instr::*;
    #[test]
    fn works() {
        assert_eq!(run(&[Push(2), Push(3), Add, Dup, Mul]), Ok(Some(25)));
        assert_eq!(run(&[]), Ok(None));
        assert_eq!(run(&[Add]), Err(VmError::StackUnderflow { pc: 0 }));
        assert_eq!(run(&[Push(0), JumpIfZero(3), Push(9), Push(1), Halt, Push(5)]), Ok(Some(1)));
        assert_eq!(run(&[Push(i64::MAX), Push(1), Add]), Err(VmError::Overflow { pc: 2 }));
        assert_eq!(run(&[Push(0), JumpIfZero(99)]), Err(VmError::BadJump { pc: 1 }));
    }
}
```
</details>
