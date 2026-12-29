# Module 04 — Drills (muscle memory)

Katas you write **from a blank file, without looking** at the reference, under a timer. The goal
is not to solve them once, it is to make error types, `?`, module trees and test modules flow out
of your fingers the way `for` loops do.

## How to run a drill

1. `mkdir -p /tmp/drill && cd /tmp/drill`, create `d.rs` (empty).
2. Start a timer. Write the code **and** the tests listed under "Check".
3. Run: `rustc --edition 2024 --test d.rs -o d && ./d` (drills without tests: `rustc --edition 2024 --crate-type lib d.rs`).
4. Stop the timer when everything passes with **zero warnings**. Then compare with the reference
   and note differences (naming, idioms, missed edge cases) in a log.
5. Over target time by more than 50%? Repeat it tomorrow, not just on schedule.

## Repetition schedule

| When | What |
|---|---|
| Day of first contact (see the README day plan) | the drill, untimed if needed |
| +2 days (day 3) | timed |
| +6 days (day 7) | timed, must be within target |
| +13 days (day 14) | timed, aim for 75% of target |
| +29 days (day 30) | timed; if within target, retire to the monthly mixed review |

Mixed review (after day 30): pick 3 random drills from Modules 00–04 once a week.

---

## D1 — `?` by hand (target 5 min)

Write `fn add(a: &str, b: &str) -> Result<i64, AddError>` **twice**: once with `?`, once
fully desugared (explicit `match` + `From::from`). `AddError` wraps `ParseIntError` with a
`From` impl.

**Check:** both versions agree on `("2","40") -> Ok(42)` and on errors for `"x"` in either
position; no `unwrap` outside tests.

<details><summary>Reference</summary>

```rust
use std::num::ParseIntError;

#[derive(Debug, PartialEq)]
pub struct AddError(ParseIntError);

impl From<ParseIntError> for AddError {
    fn from(e: ParseIntError) -> Self {
        AddError(e)
    }
}

pub fn add(a: &str, b: &str) -> Result<i64, AddError> {
    Ok(a.parse::<i64>()? + b.parse::<i64>()?)
}

pub fn add_desugared(a: &str, b: &str) -> Result<i64, AddError> {
    let a: i64 = match a.parse::<i64>() {
        Ok(v) => v,
        Err(e) => return Err(From::from(e)),
    };
    let b: i64 = match b.parse::<i64>() {
        Ok(v) => v,
        Err(e) => return Err(From::from(e)),
    };
    Ok(a + b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agree() {
        for (a, b) in [("2", "40"), ("x", "1"), ("1", "x"), ("", "")] {
            assert_eq!(add(a, b), add_desugared(a, b));
        }
        assert_eq!(add("2", "40"), Ok(42));
        assert!(add("x", "1").is_err());
    }
}
```
</details>

---

## D2 — Leaf error enum (target 6 min)

`enum ParseError { Empty, TooLong { len: usize, max: usize }, BadChar { ch: char, at: usize } }`
with `Debug`, a hand-written `Display` (lowercase, no trailing period) and `impl Error`.
Then `fn validate(s: &str, max: usize) -> Result<&str, ParseError>` (ASCII alphanumerics only;
`at` = byte offset).

**Check:** each variant's message; `validate("", 3)`, `validate("abcd", 3)`, `validate("a-b", 3)`;
`Box<dyn Error>` accepts a `ParseError` via `?`.

<details><summary>Reference</summary>

```rust
use std::error::Error;
use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    TooLong { len: usize, max: usize },
    BadChar { ch: char, at: usize },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Empty => f.write_str("empty input"),
            ParseError::TooLong { len, max } => {
                write!(f, "input has {len} bytes, maximum is {max}")
            }
            ParseError::BadChar { ch, at } => write!(f, "invalid character {ch:?} at byte {at}"),
        }
    }
}

impl Error for ParseError {}

pub fn validate(s: &str, max: usize) -> Result<&str, ParseError> {
    if s.is_empty() {
        return Err(ParseError::Empty);
    }
    if s.len() > max {
        return Err(ParseError::TooLong { len: s.len(), max });
    }
    if let Some((at, ch)) = s.char_indices().find(|(_, c)| !c.is_ascii_alphanumeric()) {
        return Err(ParseError::BadChar { ch, at });
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variants() {
        assert_eq!(validate("", 3), Err(ParseError::Empty));
        assert_eq!(validate("abcd", 3), Err(ParseError::TooLong { len: 4, max: 3 }));
        assert_eq!(validate("a-b", 3), Err(ParseError::BadChar { ch: '-', at: 1 }));
        assert_eq!(validate("ab1", 3), Ok("ab1"));
        let err = ParseError::BadChar { ch: '-', at: 1 };
        assert_eq!(err.to_string(), "invalid character '-' at byte 1");
    }

    #[test]
    fn boxes() -> Result<(), Box<dyn Error>> {
        let ok = validate("ok", 5)?;
        assert_eq!(ok, "ok");
        Ok(())
    }
}
```
</details>

---

## D3 — Wrapping enum: two `From`s and `source()` (target 8 min)

`enum LoadError { Io(io::Error), Parse(ParseIntError) }` with Display messages that do **not**
repeat the inner message, `source()` returning the inner error, `From` for both, and
`fn load(r: impl Read) -> Result<u32, LoadError>` that reads everything and parses the trimmed
text. No `map_err` allowed.

**Check:** `load("42\n".as_bytes())`, `load("x".as_bytes())` has a `ParseIntError` source;
a reader that returns an `io::Error` gives `LoadError::Io`.

<details><summary>Reference</summary>

```rust
use std::error::Error;
use std::fmt;
use std::io::{self, Read};
use std::num::ParseIntError;

#[derive(Debug)]
pub enum LoadError {
    Io(io::Error),
    Parse(ParseIntError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Io(_) => f.write_str("failed to read input"),
            LoadError::Parse(_) => f.write_str("input is not a number"),
        }
    }
}

impl Error for LoadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            LoadError::Io(e) => Some(e),
            LoadError::Parse(e) => Some(e),
        }
    }
}

impl From<io::Error> for LoadError {
    fn from(e: io::Error) -> Self {
        LoadError::Io(e)
    }
}

impl From<ParseIntError> for LoadError {
    fn from(e: ParseIntError) -> Self {
        LoadError::Parse(e)
    }
}

pub fn load(mut r: impl Read) -> Result<u32, LoadError> {
    let mut s = String::new();
    r.read_to_string(&mut s)?;
    Ok(s.trim().parse()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Broken;
    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("disk on fire"))
        }
    }

    #[test]
    fn cases() {
        assert_eq!(load("42\n".as_bytes()).unwrap(), 42);
        let e = load("x".as_bytes()).unwrap_err();
        assert!(e.source().unwrap().is::<ParseIntError>());
        assert!(matches!(load(Broken), Err(LoadError::Io(_))));
    }
}
```
</details>

---

## D4 — Chain walker (target 6 min)

Three free functions over `&(dyn Error + 'static)`: `chain` (iterator, top first, via
`std::iter::successors`), `root_cause`, and `one_line` (`"a: b: c"`). Build a two-level error
to test with (reuse D3's shape or write a tiny `Outer { source: io::Error }`).

**Check:** compiles without lifetime errors on the first try (remember `|&e|` and named
lifetimes); `one_line` output; root cause of a leaf error is itself.

<details><summary>Reference</summary>

```rust
use std::error::Error;
use std::fmt;
use std::io;

pub fn chain<'a>(e: &'a (dyn Error + 'static)) -> impl Iterator<Item = &'a (dyn Error + 'static)> {
    std::iter::successors(Some(e), |&e| e.source())
}

pub fn root_cause<'a>(e: &'a (dyn Error + 'static)) -> &'a (dyn Error + 'static) {
    chain(e).last().unwrap_or(e)
}

pub fn one_line(e: &(dyn Error + 'static)) -> String {
    chain(e).map(|e| e.to_string()).collect::<Vec<_>>().join(": ")
}

#[derive(Debug)]
pub struct Outer {
    pub source: io::Error,
}

impl fmt::Display for Outer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("could not start")
    }
}

impl Error for Outer {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks() {
        let e = Outer { source: io::Error::other("no disk") };
        assert_eq!(one_line(&e), "could not start: no disk");
        assert_eq!(root_cause(&e).to_string(), "no disk");
        assert_eq!(chain(&e).count(), 2);
        let leaf = io::Error::other("leaf");
        assert_eq!(root_cause(&leaf).to_string(), "leaf");
    }
}
```
</details>

---

## D5 — `BoxError` application code + downcast (target 6 min)

`type BoxError = Box<dyn Error + Send + Sync>;` and `fn ratio(a: &str, b: &str) -> Result<f64, BoxError>`
that parses two `u32`s, returns a string error `"division by zero"` for `b == 0`, and
`fn is_parse_error(e: &BoxError) -> bool` using `downcast_ref`/`is`. Send the result through a
`std::thread::spawn` to prove it's `Send`.

**Check:** `ratio("1","4") == 0.25`; parse error detected; zero detected by message; thread
round-trip compiles.

<details><summary>Reference</summary>

```rust
use std::error::Error;
use std::num::ParseIntError;

pub type BoxError = Box<dyn Error + Send + Sync>;

pub fn ratio(a: &str, b: &str) -> Result<f64, BoxError> {
    let a: u32 = a.parse()?;
    let b: u32 = b.parse()?;
    if b == 0 {
        return Err("division by zero".into());
    }
    Ok(f64::from(a) / f64::from(b))
}

pub fn is_parse_error(e: &BoxError) -> bool {
    e.is::<ParseIntError>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases() {
        assert_eq!(ratio("1", "4").unwrap(), 0.25);
        assert!(is_parse_error(&ratio("x", "4").unwrap_err()));
        let zero = ratio("1", "0").unwrap_err();
        assert!(!is_parse_error(&zero));
        assert_eq!(zero.to_string(), "division by zero");
        let r = std::thread::spawn(|| ratio("3", "x")).join().unwrap();
        assert!(r.is_err());
    }
}
```
</details>

---

## D6 — Module tree with every visibility (target 8 min)

In **one file** (inline modules), build: a private module `bank` with a public struct `Account`
(private field `cents: u64`), a `pub fn open() -> Account`, a `pub(crate) fn audit(&Account) -> u64`,
a child module `bank::ledger` with a `pub(super) fn record(..)` used by `Account::deposit`, and a
crate-root `pub use bank::Account;` re-export plus `pub mod prelude`. Write a test module that
uses the prelude. Then, **from memory**, add one line that triggers E0603 and one that triggers
E0451, read the errors, and delete them.

**Check:** compiles warning-free as `--crate-type lib` and as `--test`; you can say out loud
which modules can see `record`.

<details><summary>Reference</summary>

```rust
mod bank {
    #[derive(Debug, Default)]
    pub struct Account {
        cents: u64,
        history: Vec<u64>,
    }

    pub fn open() -> Account {
        Account::default()
    }

    impl Account {
        pub fn deposit(&mut self, cents: u64) {
            self.cents = self.cents.checked_add(cents).expect("balance overflow");
            ledger::record(&mut self.history, cents);
        }

        pub fn balance(&self) -> u64 {
            self.cents
        }
    }

    pub(crate) fn audit(a: &Account) -> u64 {
        a.history.iter().sum()
    }

    mod ledger {
        // visible in `bank` (the parent) only
        pub(super) fn record(history: &mut Vec<u64>, cents: u64) {
            history.push(cents);
        }
    }
}

pub use bank::{Account, open};

pub mod prelude {
    pub use crate::{Account, open};
}

pub fn audited_balance(a: &Account) -> Option<u64> {
    (bank::audit(a) == a.balance()).then_some(a.balance())
}

#[cfg(test)]
mod tests {
    use super::prelude::*;

    #[test]
    fn deposit_and_audit() {
        let mut a = open();
        a.deposit(150);
        a.deposit(50);
        assert_eq!(a.balance(), 200);
        assert_eq!(super::audited_balance(&a), Some(200));
    }
}
// E0603: `bank::ledger::record(...)` from the crate root (module `ledger` is private).
// E0451: `Account { cents: 1, history: vec![] }` outside `bank`.
```
</details>

---

## D7 — A test module that means it (target 8 min)

Given `fn clamp_percent(x: i32) -> u8` (clamps to 0..=100) and
`fn div_exact(a: u32, b: u32) -> u32` (panics with `"division by zero"` or `"{a} is not divisible by {b}"`),
write both functions and a test module containing: a table-driven test, a
`#[should_panic(expected = ..)]` per panic message, a test returning `Result<(), String>`, and a
`catch_unwind` test that inspects the panic payload.

**Check:** every test has a descriptive name; a deliberately broken `clamp_percent` (e.g. `x.min(99)`)
makes at least one test fail.

<details><summary>Reference</summary>

```rust
pub fn clamp_percent(x: i32) -> u8 {
    x.clamp(0, 100) as u8
}

pub fn div_exact(a: u32, b: u32) -> u32 {
    assert!(b != 0, "division by zero");
    assert!(a % b == 0, "{a} is not divisible by {b}");
    a / b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_table() {
        let cases = [
            (-5, 0), (0, 0), (42, 42), (100, 100), (101, 100), (i32::MAX, 100), (i32::MIN, 0),
        ];
        for (input, expected) in cases {
            assert_eq!(clamp_percent(input), expected, "clamp_percent({input})");
        }
    }

    #[test]
    #[should_panic(expected = "division by zero")]
    fn div_by_zero_panics() {
        div_exact(1, 0);
    }

    #[test]
    #[should_panic(expected = "7 is not divisible by 2")]
    fn inexact_panics() {
        div_exact(7, 2);
    }

    #[test]
    fn exact_division() -> Result<(), String> {
        let q = div_exact(12, 4);
        if q != 3 {
            return Err(format!("expected 3, got {q}"));
        }
        Ok(())
    }

    #[test]
    fn panic_payload() {
        let err = std::panic::catch_unwind(|| div_exact(9, 4)).unwrap_err();
        let msg = err.downcast_ref::<String>().map(String::as_str).unwrap_or("");
        assert_eq!(msg, "9 is not divisible by 4");
    }
}
```
</details>

---

## D8 — `.context()` extension trait (target 10 min)

`struct ContextError { msg: String, source: Option<Box<dyn Error + Send + Sync>> }` with
Display = `msg` and `source()`. Trait `Context<T>` with `context(self, impl Display)` and
`with_context(self, FnOnce() -> impl Display)`, implemented for `Result<T, E: Error + Send + Sync + 'static>`
and for `Option<T>`.

**Check:** `"x".parse::<u8>().context("bad byte")` has a source; `None::<u8>.context("missing")`
has none; contexts stack (`.context("a")` on a `Result<_, ContextError>`).

<details><summary>Reference</summary>

```rust
use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub struct ContextError {
    msg: String,
    source: Option<Box<dyn Error + Send + Sync>>,
}

impl fmt::Display for ContextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg)
    }
}

impl Error for ContextError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|e| e as &(dyn Error + 'static))
    }
}

pub trait Context<T> {
    fn context(self, msg: impl fmt::Display) -> Result<T, ContextError>;
    fn with_context<C: fmt::Display>(self, f: impl FnOnce() -> C) -> Result<T, ContextError>;
}

impl<T, E: Error + Send + Sync + 'static> Context<T> for Result<T, E> {
    fn context(self, msg: impl fmt::Display) -> Result<T, ContextError> {
        self.map_err(|e| ContextError { msg: msg.to_string(), source: Some(Box::new(e)) })
    }
    fn with_context<C: fmt::Display>(self, f: impl FnOnce() -> C) -> Result<T, ContextError> {
        self.map_err(|e| ContextError { msg: f().to_string(), source: Some(Box::new(e)) })
    }
}

impl<T> Context<T> for Option<T> {
    fn context(self, msg: impl fmt::Display) -> Result<T, ContextError> {
        self.ok_or_else(|| ContextError { msg: msg.to_string(), source: None })
    }
    fn with_context<C: fmt::Display>(self, f: impl FnOnce() -> C) -> Result<T, ContextError> {
        self.ok_or_else(|| ContextError { msg: f().to_string(), source: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers() {
        let e = "x".parse::<u8>().context("bad byte").unwrap_err();
        assert!(e.source().is_some());
        let e = None::<u8>.context("missing").unwrap_err();
        assert!(e.source().is_none());
        let e = "x".parse::<u8>().context("inner").context("outer").unwrap_err();
        assert_eq!(e.to_string(), "outer");
        assert_eq!(e.source().unwrap().to_string(), "inner");
        let n = 7;
        let e = None::<u8>.with_context(|| format!("no item {n}")).unwrap_err();
        assert_eq!(e.to_string(), "no item 7");
    }
}
```
</details>

---

## D9 — Opaque error, one word wide (target 10 min)

`pub struct DbError { inner: Box<Inner> }` where `Inner { kind: ErrorKind, table: Option<String> }`,
`#[non_exhaustive] pub enum ErrorKind { NotFound, Conflict, Other }`, builder-style
`DbError::new(kind).with_table("users")`, `kind()`, and Display `"not found (table users)"` or just
`"not found"`. Assert the size.

**Check:** `size_of::<DbError>() == size_of::<usize>()`; `size_of::<Result<(), DbError>>()` too
(niche!); Display with and without table.

<details><summary>Reference</summary>

```rust
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    NotFound,
    Conflict,
    Other,
}

#[derive(Debug)]
struct Inner {
    kind: ErrorKind,
    table: Option<String>,
}

#[derive(Debug)]
pub struct DbError {
    inner: Box<Inner>,
}

impl DbError {
    pub fn new(kind: ErrorKind) -> Self {
        DbError { inner: Box::new(Inner { kind, table: None }) }
    }

    #[must_use]
    pub fn with_table(mut self, table: impl Into<String>) -> Self {
        self.inner.table = Some(table.into());
        self
    }

    pub fn kind(&self) -> ErrorKind {
        self.inner.kind
    }
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.inner.kind {
            ErrorKind::NotFound => "not found",
            ErrorKind::Conflict => "conflict",
            ErrorKind::Other => "other error",
        })?;
        if let Some(t) = &self.inner.table {
            write!(f, " (table {t})")?;
        }
        Ok(())
    }
}

impl Error for DbError {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn small_and_formatted() {
        assert_eq!(size_of::<DbError>(), size_of::<usize>());
        assert_eq!(size_of::<Result<(), DbError>>(), size_of::<usize>());
        let e = DbError::new(ErrorKind::NotFound).with_table("users");
        assert_eq!(e.to_string(), "not found (table users)");
        assert_eq!(e.kind(), ErrorKind::NotFound);
        assert_eq!(DbError::new(ErrorKind::Conflict).to_string(), "conflict");
    }
}
```
</details>

---

## D10 — Line-numbered `key=value` parser (target 12 min)

`fn parse(text: &str) -> Result<Vec<(String, i64)>, ParseError>`: skip blank lines and `#`
comments; each other line is `key = <i64>`. Errors carry the 1-based line:
`MissingEquals { line }`, `EmptyKey { line }`, `BadNumber { line, source: ParseIntError }`
(Display `line {n}: ...`; `source()` for `BadNumber`).

**Check:** good input; one test per error variant asserting the line number; `BadNumber` has a
source.

<details><summary>Reference</summary>

```rust
use std::error::Error;
use std::fmt;
use std::num::ParseIntError;

#[derive(Debug, PartialEq)]
pub enum ParseError {
    MissingEquals { line: usize },
    EmptyKey { line: usize },
    BadNumber { line: usize, source: ParseIntError },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::MissingEquals { line } => write!(f, "line {line}: missing '='"),
            ParseError::EmptyKey { line } => write!(f, "line {line}: empty key"),
            ParseError::BadNumber { line, .. } => write!(f, "line {line}: invalid number"),
        }
    }
}

impl Error for ParseError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ParseError::BadNumber { source, .. } => Some(source),
            _ => None,
        }
    }
}

pub fn parse(text: &str) -> Result<Vec<(String, i64)>, ParseError> {
    let mut out = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let l = raw.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let (k, v) = l.split_once('=').ok_or(ParseError::MissingEquals { line })?;
        let k = k.trim();
        if k.is_empty() {
            return Err(ParseError::EmptyKey { line });
        }
        let v = v.trim().parse().map_err(|source| ParseError::BadNumber { line, source })?;
        out.push((k.to_owned(), v));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn good() {
        let v = parse("# c\n\na = 1\n b=-2 ").unwrap();
        assert_eq!(v, vec![("a".into(), 1), ("b".into(), -2)]);
    }

    #[test]
    fn errors_have_lines() {
        assert_eq!(parse("a=1\nnope"), Err(ParseError::MissingEquals { line: 2 }));
        assert_eq!(parse("\n\n = 3"), Err(ParseError::EmptyKey { line: 3 }));
        let e = parse("x = y").unwrap_err();
        assert_eq!(e.to_string(), "line 1: invalid number");
        assert!(e.source().is_some());
    }
}
```
</details>

---

## D11 — The `Report` type (target 12 min)

`pub struct Report(Box<dyn Error + Send + Sync>)` with the blanket
`impl<E: Error + Send + Sync + 'static> From<E> for Report`, `Report::msg`, Display (top only),
and a Debug that prints `msg\n\nCaused by:\n    0: ...\n    1: ...` (no section without causes).
Explain in a comment why `Report` must not implement `Error`.

**Check:** `?` on a `ParseIntError` in a fn returning `Result<_, Report>`; Debug with zero and
with one cause.

<details><summary>Reference</summary>

```rust
use std::error::Error;
use std::fmt;

// Must NOT impl Error: the blanket From below would then overlap with
// core's `impl<T> From<T> for T` (E0119).
pub struct Report(Box<dyn Error + Send + Sync>);

#[derive(Debug)]
struct Msg(String);

impl fmt::Display for Msg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for Msg {}

impl Report {
    pub fn msg(m: impl fmt::Display) -> Self {
        Report(Box::new(Msg(m.to_string())))
    }
}

impl<E: Error + Send + Sync + 'static> From<E> for Report {
    fn from(e: E) -> Self {
        Report(Box::new(e))
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl fmt::Debug for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)?;
        let mut cause = self.0.source();
        let mut i = 0;
        while let Some(c) = cause {
            if i == 0 {
                f.write_str("\n\nCaused by:")?;
            }
            write!(f, "\n    {i}: {c}")?;
            cause = c.source();
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    #[derive(Debug)]
    struct Wrap(io::Error);
    impl fmt::Display for Wrap {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("startup failed")
        }
    }
    impl Error for Wrap {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            Some(&self.0)
        }
    }

    fn parse(s: &str) -> Result<u8, Report> {
        Ok(s.parse::<u8>()?)
    }

    #[test]
    fn report() {
        assert!(parse("x").is_err());
        assert_eq!(format!("{:?}", Report::msg("plain")), "plain");
        let r = Report::from(Wrap(io::Error::other("no disk")));
        assert_eq!(format!("{r:?}"), "startup failed\n\nCaused by:\n    0: no disk");
        assert_eq!(r.to_string(), "startup failed");
    }
}
```
</details>

---

## D12 — Mini argument parser (target 15 min)

`fn parse(args: &[&str]) -> Result<Opts, ArgError>` for `prog [-v] [-n NUM | --num=NUM] FILE`:
`-v`/`--verbose` flag, `-n NUM`/`--num NUM`/`--num=NUM` (`u32`), exactly one positional.
Errors: `Unknown(String)`, `MissingValue(&'static str)`, `BadNumber { value: String, source: ParseIntError }`,
`MissingFile`, `ExtraArgument(String)`, each with Display.

**Check:** all three `num` spellings; `-n` at the end; `--bogus`; two files; no file.

<details><summary>Reference</summary>

```rust
use std::error::Error;
use std::fmt;
use std::num::ParseIntError;

#[derive(Debug, PartialEq, Default)]
pub struct Opts {
    pub verbose: bool,
    pub num: Option<u32>,
    pub file: String,
}

#[derive(Debug, PartialEq)]
pub enum ArgError {
    Unknown(String),
    MissingValue(&'static str),
    BadNumber { value: String, source: ParseIntError },
    MissingFile,
    ExtraArgument(String),
}

impl fmt::Display for ArgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArgError::Unknown(a) => write!(f, "unknown option '{a}'"),
            ArgError::MissingValue(o) => write!(f, "option '{o}' requires a value"),
            ArgError::BadNumber { value, .. } => write!(f, "invalid number '{value}'"),
            ArgError::MissingFile => f.write_str("missing FILE argument"),
            ArgError::ExtraArgument(a) => write!(f, "unexpected extra argument '{a}'"),
        }
    }
}

impl Error for ArgError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ArgError::BadNumber { source, .. } => Some(source),
            _ => None,
        }
    }
}

fn number(value: &str) -> Result<u32, ArgError> {
    value
        .parse()
        .map_err(|source| ArgError::BadNumber { value: value.to_owned(), source })
}

pub fn parse(args: &[&str]) -> Result<Opts, ArgError> {
    let mut opts = Opts::default();
    let mut file = None;
    let mut it = args.iter().copied();
    while let Some(arg) = it.next() {
        match arg {
            "-v" | "--verbose" => opts.verbose = true,
            "-n" | "--num" => {
                let v = it.next().ok_or(ArgError::MissingValue("--num"))?;
                opts.num = Some(number(v)?);
            }
            _ if arg.starts_with("--num=") => opts.num = Some(number(&arg["--num=".len()..])?),
            _ if arg.starts_with('-') => return Err(ArgError::Unknown(arg.to_owned())),
            _ if file.is_none() => file = Some(arg.to_owned()),
            _ => return Err(ArgError::ExtraArgument(arg.to_owned())),
        }
    }
    opts.file = file.ok_or(ArgError::MissingFile)?;
    Ok(opts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spellings() {
        for args in [&["-n", "3", "f"][..], &["--num", "3", "f"], &["f", "--num=3"]] {
            assert_eq!(parse(args).unwrap().num, Some(3));
        }
        assert!(parse(&["-v", "f"]).unwrap().verbose);
    }

    #[test]
    fn errors() {
        assert_eq!(parse(&["f", "-n"]), Err(ArgError::MissingValue("--num")));
        assert_eq!(parse(&["--bogus", "f"]), Err(ArgError::Unknown("--bogus".into())));
        assert_eq!(parse(&["a", "b"]), Err(ArgError::ExtraArgument("b".into())));
        assert_eq!(parse(&["-v"]), Err(ArgError::MissingFile));
        let e = parse(&["-n", "x", "f"]).unwrap_err();
        assert_eq!(e.to_string(), "invalid number 'x'");
        assert!(e.source().is_some());
    }
}
```
</details>
