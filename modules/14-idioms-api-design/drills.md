# Module 14 Drills: Idiomatic API Muscle Memory

These are **katas**. For each one, open a blank file (`cargo new --lib kata && cd kata`, or a
scratch `src/lib.rs`), start a timer, and write the whole thing **without looking** at the README,
the exercises or the reference solution. Then run:

```text
cargo test
cargo clippy --all-targets -- -D warnings -W clippy::pedantic
cargo fmt --check
```

A drill counts as done when it compiles, the tests you wrote pass, pedantic clippy is clean (or
every `#[expect]` has a reason), and you have ticked off every item in **Check**. Only then open
the reference solution and diff it against yours. Note every difference in your drill log, even
when yours also works.

## How to schedule them

* **Repetition schedule:** do each drill on the day it is introduced (day 1 for that drill), then
  again on days **3, 7, 14 and 30** after that. The module's day plan (README §8) already contains
  the day-3 and day-7 reps. Days 14 and 30 fall after the module, so put them in your calendar.
* **Target times** are for a rep after the first one. On the first attempt, taking 2-3x longer is
  normal. If you miss the target twice in a row, add one more rep two days later.
* **Spaced review of earlier modules:** on the "Review" days in README §8, pick the earlier-module
  drills that are due according to your log. Rotate through 05 (iterators/closures), 06
  (traits/generics), 07 (lifetimes) and 08 (smart pointers), because this module builds on them.
* **Drill log** (one line per rep): `date | drill | minutes | clean on first compile? | what I forgot`.

| # | Drill | Target |
|---|---|---|
| D1 | Naming conventions: `as_` / `to_` / `into_`, getters, iterators, constructors | 8 min |
| D2 | Generic inputs: `&[T]`, `&str`, `AsRef`, `Into` | 7 min |
| D3 | `Cow`: borrow on the fast path, allocate only when needed | 8 min |
| D4 | Parse, don't validate: `Port` newtype | 10 min |
| D5 | Owned (consuming) builder with validation | 10 min |
| D6 | `&mut` builder (the `std::process::Command` style) | 8 min |
| D7 | RAII: `ScopeGuard` / `defer` | 8 min |
| D8 | Iterator-returning API | 8 min |
| D9 | Library error enum | 12 min |
| D10 | `#[must_use]` on functions and types | 6 min |
| D11 | Table-driven test + hand-rolled property test | 12 min |
| D12 | Repository trait + in-memory adapter | 12 min |
| D13 | Ports & adapters: `Clock` + `FakeClock` + rate limiter | 12 min |
| D14 | Lints and formatting config from memory | 5 min |

---

## D1. Naming conventions: `as_` / `to_` / `into_`, getters, iterators, constructors

**Target:** 8 minutes.

**Task:** From a blank file, write `Celsius(f64)` with `new`, `degrees` (getter), `to_fahrenheit`; and a `Playlist { name, tracks: Vec<String> }` with `new(impl Into<String>)`, `with_capacity`, `name`, `push`, `len`, `is_empty`, `as_slice`, `iter`, `iter_mut`, `into_tracks`, plus all three `IntoIterator` impls (`&Playlist`, `&mut Playlist`, `Playlist`).

**Check:**

- [ ] No `get_` prefix anywhere (C-GETTER).
- [ ] `as_` is free and borrowed, `to_` does work, `into_` consumes `self` (C-CONV).
- [ ] `len` comes with `is_empty` (`clippy::len_without_is_empty`).
- [ ] `for t in &mut p` compiles (`clippy::iter_without_into_iter` / `explicit_iter_loop` are satisfied).

<details><summary>Reference solution</summary>

```rust
/// A temperature in degrees Celsius.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Celsius(f64);

impl Celsius {
    /// C-CTOR: `new` is the primary constructor.
    pub const fn new(degrees: f64) -> Self {
        Self(degrees)
    }
    /// C-GETTER: no `get_` prefix.
    pub const fn degrees(self) -> f64 {
        self.0
    }
    /// `to_`: a conversion that does work (arithmetic) on a Copy type.
    pub fn to_fahrenheit(self) -> f64 {
        self.0 * 9.0 / 5.0 + 32.0
    }
}

/// A playlist of track names.
#[derive(Debug, Default)]
pub struct Playlist {
    name: String,
    tracks: Vec<String>,
}

impl Playlist {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), tracks: Vec::new() }
    }
    /// Secondary constructor: `with_` + what is different.
    pub fn with_capacity(name: impl Into<String>, capacity: usize) -> Self {
        Self { name: name.into(), tracks: Vec::with_capacity(capacity) }
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn push(&mut self, track: impl Into<String>) {
        self.tracks.push(track.into());
    }
    pub fn len(&self) -> usize {
        self.tracks.len()
    }
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }
    /// `as_`: free, borrowed view.
    pub fn as_slice(&self) -> &[String] {
        &self.tracks
    }
    pub fn iter(&self) -> std::slice::Iter<'_, String> {
        self.tracks.iter()
    }
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, String> {
        self.tracks.iter_mut()
    }
    /// `into_`: consumes self, gives back the owned buffer without copying.
    pub fn into_tracks(self) -> Vec<String> {
        self.tracks
    }
}

impl<'a> IntoIterator for &'a Playlist {
    type Item = &'a String;
    type IntoIter = std::slice::Iter<'a, String>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a> IntoIterator for &'a mut Playlist {
    type Item = &'a mut String;
    type IntoIter = std::slice::IterMut<'a, String>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl IntoIterator for Playlist {
    type Item = String;
    type IntoIter = std::vec::IntoIter<String>;
    fn into_iter(self) -> Self::IntoIter {
        self.tracks.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert!((Celsius::new(100.0).to_fahrenheit() - 212.0).abs() < 1e-9);
        let mut p = Playlist::with_capacity("mix", 2);
        p.push("a");
        p.push(String::from("b"));
        for t in &mut p {
            t.make_ascii_uppercase();
        }
        let names: Vec<&String> = (&p).into_iter().collect();
        assert_eq!(names, ["A", "B"]);
        assert_eq!(p.into_tracks(), ["A", "B"]);
    }
}
```

</details>

## D2. Generic inputs: `&[T]`, `&str`, `AsRef`, `Into`

**Target:** 7 minutes.

**Task:** Write `average(&[f64]) -> Option<f64>`, `shout(&str) -> String`, `join_words<S: AsRef<str>>(&[S]) -> String`, `extension_of(impl AsRef<Path>) -> Option<String>`, and `Tag::new(impl Into<String>)`. Test each with at least two caller types (`Vec` and array, `&str` and `String`, `&str` and `PathBuf`).

**Check:**

- [ ] No `&Vec<T>` or `&String` parameters (`clippy::ptr_arg`).
- [ ] `AsRef` where you only read, `Into<String>` where you store.
- [ ] `join_words` does not allocate an intermediate `Vec<&str>`.

<details><summary>Reference solution</summary>

```rust
use std::path::Path;

/// `&[T]` instead of `&Vec<T>`: accepts Vec, array, slice of either.
pub fn average(xs: &[f64]) -> Option<f64> {
    if xs.is_empty() {
        None
    } else {
        #[allow(clippy::cast_precision_loss)] // drills: lengths are small
        Some(xs.iter().sum::<f64>() / xs.len() as f64)
    }
}

/// `&str` instead of `&String`.
pub fn shout(s: &str) -> String {
    s.to_uppercase()
}

/// `impl AsRef<str>` when you only read: works for `&[&str]`, `&[String]`, `Vec<Cow<str>>`...
pub fn join_words<S: AsRef<str>>(words: &[S]) -> String {
    let mut out = String::new();
    for (i, w) in words.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(w.as_ref());
    }
    out
}

/// `impl AsRef<Path>`, exactly like `std::fs::read_to_string`.
pub fn extension_of(path: impl AsRef<Path>) -> Option<String> {
    path.as_ref().extension().and_then(|e| e.to_str()).map(str::to_owned)
}

/// `impl Into<String>` when you *store*: caller with a `String` moves it in (no copy).
pub struct Tag {
    label: String,
}

impl Tag {
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into() }
    }
    pub fn label(&self) -> &str {
        &self.label
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    #[test]
    fn works() {
        assert_eq!(average(&[1.0, 2.0, 3.0]), Some(2.0));
        assert_eq!(average(&Vec::new()), None);
        assert_eq!(shout(&String::from("hi")), "HI");
        assert_eq!(join_words(&["a", "b"]), "a b");
        assert_eq!(join_words(&[String::from("x"), String::from("y")]), "x y");
        assert_eq!(extension_of("a/b.rs").as_deref(), Some("rs"));
        assert_eq!(extension_of(PathBuf::from("c.toml")).as_deref(), Some("toml"));
        assert_eq!(Tag::new(String::from("t")).label(), "t");
    }
}
```

</details>

## D3. `Cow`: borrow on the fast path, allocate only when needed

**Target:** 8 minutes.

**Task:** Write `escape_html(&str) -> Cow<'_, str>` (escapes `&`, `<`, `>`) and `normalize_key(&str) -> Cow<'_, str>` (trim + ASCII lowercase). Inputs that need no change must come back `Cow::Borrowed`. Assert that with `matches!`.

**Check:**

- [ ] The no-change path does zero allocations.
- [ ] The allocating path reserves capacity once (`String::with_capacity`).
- [ ] Callers can use the result as `&str` through `Deref`, or call `.into_owned()`.

<details><summary>Reference solution</summary>

```rust
use std::borrow::Cow;

/// Escape `&`, `<`, `>`. Most inputs contain none of these: return them borrowed, zero allocations.
pub fn escape_html(input: &str) -> Cow<'_, str> {
    // Fast path: scan once; only allocate if there's something to replace.
    let Some(first) = input.find(['&', '<', '>']) else {
        return Cow::Borrowed(input);
    };
    let mut out = String::with_capacity(input.len() + 8);
    out.push_str(&input[..first]);
    for c in input[first..].chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    Cow::Owned(out)
}

/// Normalise whitespace-trimmed lowercase keys; borrow when already normal.
pub fn normalize_key(key: &str) -> Cow<'_, str> {
    let trimmed = key.trim();
    if trimmed.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(trimmed.to_ascii_lowercase())
    } else {
        Cow::Borrowed(trimmed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert!(matches!(escape_html("plain"), Cow::Borrowed("plain")));
        assert_eq!(escape_html("a<b & c>"), "a&lt;b &amp; c&gt;");
        assert!(matches!(normalize_key("  key "), Cow::Borrowed("key")));
        assert_eq!(normalize_key(" Key "), "key");
    }
}
```

</details>

## D4. Parse, don't validate: `Port` newtype

**Target:** 10 minutes.

**Task:** Write `Port(u16)` (private field) that can never be 0. Implement `TryFrom<u16>`, `FromStr` (trims input), `From<Port> for u16`, `Display` (forwarding formatter flags), a `get()` accessor, and a `#[non_exhaustive]` `PortError` with `Display` + `Error::source`.

**Check:**

- [ ] No `pub` field and no unchecked constructor, so the only way to get a `Port` is through validation.
- [ ] `FromStr` reuses `TryFrom` (one validation path).
- [ ] `format!("{:>5}", port)` pads (you forwarded to `Display::fmt`, not `write!(f, "{}", ..)`).
- [ ] `source()` returns the `ParseIntError`.

<details><summary>Reference solution</summary>

```rust
use std::fmt;
use std::num::ParseIntError;
use std::str::FromStr;

/// A TCP port that is never 0. The field is private: the only way in is through validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Port(u16);

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PortError {
    Zero,
    NotANumber(ParseIntError),
}

impl fmt::Display for PortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zero => f.write_str("port must be in 1..=65535"),
            Self::NotANumber(_) => f.write_str("port is not a number in 0..=65535"),
        }
    }
}

impl std::error::Error for PortError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NotANumber(e) => Some(e),
            Self::Zero => None,
        }
    }
}

impl Port {
    pub const fn get(self) -> u16 {
        self.0
    }
}

impl TryFrom<u16> for Port {
    type Error = PortError;
    fn try_from(n: u16) -> Result<Self, Self::Error> {
        if n == 0 { Err(PortError::Zero) } else { Ok(Self(n)) }
    }
}

impl FromStr for Port {
    type Err = PortError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let n: u16 = s.trim().parse().map_err(PortError::NotANumber)?;
        Self::try_from(n)
    }
}

impl From<Port> for u16 {
    fn from(p: Port) -> Self {
        p.0
    }
}

impl fmt::Display for Port {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f) // forwards width/fill flags too
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert_eq!("8080".parse::<Port>().map(Port::get), Ok(8080));
        assert_eq!(Port::try_from(0), Err(PortError::Zero));
        assert!(matches!("70000".parse::<Port>(), Err(PortError::NotANumber(_))));
        assert_eq!(u16::from(Port::try_from(22).unwrap()), 22);
        assert_eq!(format!("{:>5}", Port::try_from(80).unwrap()), "   80");
        assert!(std::error::Error::source(&"x".parse::<Port>().unwrap_err()).is_some());
    }
}
```

</details>

## D5. Owned (consuming) builder with validation

**Target:** 10 minutes.

**Task:** Write `Client` (base_url, timeout, retries, optional user_agent) with `Client::builder(url)` returning a `ClientBuilder` whose setters take and return `self`. `build()` returns `Result<Client, BuildError>`: empty URL and zero timeout are errors. Defaults: 30 s, 3 retries.

**Check:**

- [ ] `#[must_use]` on the builder type.
- [ ] `build(self)` moves fields out, no clones.
- [ ] Show conditional configuration (`b = b.retries(0)`) in a test.
- [ ] Getters return `Option<&str>` via `as_deref`, not `&Option<String>`.

<details><summary>Reference solution</summary>

```rust
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    base_url: String,
    timeout: Duration,
    retries: u32,
    user_agent: Option<String>,
}

impl Client {
    pub fn builder(base_url: impl Into<String>) -> ClientBuilder {
        ClientBuilder::new(base_url)
    }
    pub fn timeout(&self) -> Duration {
        self.timeout
    }
    pub fn retries(&self) -> u32 {
        self.retries
    }
    pub fn base_url(&self) -> &str {
        &self.base_url
    }
    pub fn user_agent(&self) -> Option<&str> {
        self.user_agent.as_deref()
    }
}

/// Owned (consuming) builder: each setter takes and returns `self`, so one-expression chains work
/// and `build` can move the fields out without cloning.
#[derive(Debug, Clone)]
#[must_use = "a builder does nothing until you call `.build()`"]
pub struct ClientBuilder {
    base_url: String,
    timeout: Duration,
    retries: u32,
    user_agent: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BuildError {
    EmptyUrl,
    ZeroTimeout,
}

impl ClientBuilder {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            timeout: Duration::from_secs(30),
            retries: 3,
            user_agent: None,
        }
    }
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
    pub fn retries(mut self, retries: u32) -> Self {
        self.retries = retries;
        self
    }
    pub fn user_agent(mut self, ua: impl Into<String>) -> Self {
        self.user_agent = Some(ua.into());
        self
    }
    /// Validation happens once, here, so a `Client` is always valid.
    pub fn build(self) -> Result<Client, BuildError> {
        if self.base_url.is_empty() {
            return Err(BuildError::EmptyUrl);
        }
        if self.timeout.is_zero() {
            return Err(BuildError::ZeroTimeout);
        }
        Ok(Client {
            base_url: self.base_url,
            timeout: self.timeout,
            retries: self.retries,
            user_agent: self.user_agent,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let c = Client::builder("https://x").retries(5).user_agent("me").build().unwrap();
        assert_eq!(
            (c.retries(), c.timeout(), c.user_agent()),
            (5, Duration::from_secs(30), Some("me"))
        );
        assert_eq!(c.base_url(), "https://x");
        assert_eq!(Client::builder("").build(), Err(BuildError::EmptyUrl));
        assert_eq!(
            Client::builder("u").timeout(Duration::ZERO).build(),
            Err(BuildError::ZeroTimeout)
        );
        // Conditional configuration with an owned builder: rebind.
        let mut b = Client::builder("u");
        if c.retries() > 1 {
            b = b.retries(0);
        }
        assert_eq!(b.build().unwrap().retries(), 0);
    }
}
```

</details>

## D6. `&mut` builder (the `std::process::Command` style)

**Target:** 8 minutes.

**Task:** Write `Query::new(table)` with `filter(&mut self, impl Into<String>) -> &mut Self`, `limit(&mut self, usize) -> &mut Self`, and `to_sql(&self) -> String`. Configure it conditionally inside an `if` without rebinding.

**Check:**

- [ ] Setters return `&mut Self` so chaining works.
- [ ] The terminal method takes `&self` (it cannot move out of a `&mut` chain).
- [ ] You can explain why `let q = Query::new("t").limit(1);` followed by later use fails (temporary dropped, E0716) but `Query::new("t").limit(1).to_sql()` in one statement works.

<details><summary>Reference solution</summary>

```rust
/// `&mut` builder, like `std::process::Command`: setters take `&mut self` and return `&mut Self`,
/// so the builder is reusable and conditional configuration needs no rebinding.
#[derive(Debug, Default, Clone)]
pub struct Query {
    table: String,
    filters: Vec<String>,
    limit: Option<usize>,
}

impl Query {
    pub fn new(table: impl Into<String>) -> Self {
        Self { table: table.into(), ..Self::default() }
    }
    pub fn filter(&mut self, cond: impl Into<String>) -> &mut Self {
        self.filters.push(cond.into());
        self
    }
    pub fn limit(&mut self, n: usize) -> &mut Self {
        self.limit = Some(n);
        self
    }
    /// Terminal method takes `&self`: it can't move fields out, so it builds a new value.
    pub fn to_sql(&self) -> String {
        let mut sql = format!("SELECT * FROM {}", self.table);
        if !self.filters.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&self.filters.join(" AND "));
        }
        if let Some(n) = self.limit {
            use std::fmt::Write;
            let _ = write!(sql, " LIMIT {n}"); // writing to a String cannot fail
        }
        sql
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let mut q = Query::new("users");
        q.filter("age > 18");
        if true {
            q.filter("active").limit(10);
        }
        assert_eq!(q.to_sql(), "SELECT * FROM users WHERE age > 18 AND active LIMIT 10");
        // One-liner works when the temporary lives to the end of the statement.
        let sql = Query::new("t").limit(1).to_sql();
        assert_eq!(sql, "SELECT * FROM t LIMIT 1");
    }
}
```

</details>

## D7. RAII: `ScopeGuard` / `defer`

**Target:** 8 minutes.

**Task:** Write `ScopeGuard<F: FnOnce()>` with a `defer(f)` constructor, a `cancel(self)` method, and a `Drop` impl that runs the closure exactly once. Test drop order (reverse of declaration), cancel, and that it runs during a panic (`catch_unwind`).

**Check:**

- [ ] `Option<F>` + `take()` is how an `FnOnce` gets called from `drop(&mut self)`.
- [ ] `#[must_use]` on the type: `let _ = defer(..)` drops at once (that is the bug the lint message must explain).
- [ ] Guards run in reverse declaration order.

<details><summary>Reference solution</summary>

```rust
/// Runs a closure when dropped (on normal exit, early return, `?`, or unwinding panic).
#[must_use = "the guard runs its closure immediately if not bound to a variable"]
pub struct ScopeGuard<F: FnOnce()> {
    f: Option<F>, // Option so Drop (which gets &mut self) can take the FnOnce out
}

pub fn defer<F: FnOnce()>(f: F) -> ScopeGuard<F> {
    ScopeGuard { f: Some(f) }
}

impl<F: FnOnce()> ScopeGuard<F> {
    /// Disarm: the closure will not run.
    pub fn cancel(mut self) {
        self.f = None;
    }
}

impl<F: FnOnce()> Drop for ScopeGuard<F> {
    fn drop(&mut self) {
        if let Some(f) = self.f.take() {
            f();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    #[test]
    fn works() {
        let log = RefCell::new(Vec::new());
        {
            let _a = defer(|| log.borrow_mut().push("a"));
            let _b = defer(|| log.borrow_mut().push("b"));
            let c = defer(|| log.borrow_mut().push("c"));
            c.cancel();
        }
        assert_eq!(*log.borrow(), ["b", "a"]); // reverse declaration order
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _g = defer(|| log.borrow_mut().push("unwound"));
            panic!("boom");
        }));
        assert!(r.is_err());
        assert_eq!(log.borrow().last(), Some(&"unwound"));
    }
}
```

</details>

## D8. Iterator-returning API

**Target:** 8 minutes.

**Task:** Write a `Roster` of `Student { name, grade }` with `add`, `passing(min) -> impl Iterator<Item = &str> + '_`, `names() -> impl ExactSizeIterator<Item = &str> + '_`, `extend_from(impl IntoIterator<Item = (S, u8)>)`, and `by_grade() -> HashMap<u8, Vec<&str>>`.

**Check:**

- [ ] No intermediate `Vec` in `passing`/`names`.
- [ ] `move` on the closure that captures `min`.
- [ ] Input side takes `IntoIterator`, so arrays, `Vec`s and iterator chains all work.
- [ ] `entry(..).or_default()` instead of `contains_key` + `insert`.

<details><summary>Reference solution</summary>

```rust
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Student {
    pub name: String,
    pub grade: u8,
}

#[derive(Debug, Default)]
pub struct Roster {
    students: Vec<Student>,
}

impl Roster {
    pub fn add(&mut self, name: impl Into<String>, grade: u8) {
        self.students.push(Student { name: name.into(), grade });
    }
    /// Return `impl Iterator` borrowing from `self`: no intermediate Vec, caller decides to
    /// collect, count, take(3), etc. `+ '_` ties the iterator's lifetime to `&self`.
    pub fn passing(&self, min: u8) -> impl Iterator<Item = &str> + '_ {
        self.students.iter().filter(move |s| s.grade >= min).map(|s| s.name.as_str())
    }
    pub fn names(&self) -> impl ExactSizeIterator<Item = &str> + '_ {
        self.students.iter().map(|s| s.name.as_str())
    }
    /// Accept any iterable for input, too.
    pub fn extend_from<I, S>(&mut self, items: I)
    where
        I: IntoIterator<Item = (S, u8)>,
        S: Into<String>,
    {
        self.students.extend(items.into_iter().map(|(n, g)| Student { name: n.into(), grade: g }));
    }
    pub fn by_grade(&self) -> HashMap<u8, Vec<&str>> {
        let mut map: HashMap<u8, Vec<&str>> = HashMap::new();
        for s in &self.students {
            map.entry(s.grade).or_default().push(&s.name);
        }
        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let mut r = Roster::default();
        r.add("ann", 90);
        r.extend_from([("bob", 50), ("cy", 70)]);
        assert_eq!(r.passing(60).collect::<Vec<_>>(), ["ann", "cy"]);
        assert_eq!(r.names().len(), 3);
        assert_eq!(r.by_grade()[&50], ["bob"]);
    }
}
```

</details>

## D9. Library error enum

**Target:** 12 minutes.

**Task:** Write `#[non_exhaustive] enum ConfigError { Io { path, source: io::Error }, Syntax { line }, InvalidNumber { key, source: ParseIntError }, Missing(&'static str) }` with `Display` and `Error::source`, a `parse_workers(&str) -> Result<u32, ConfigError>`, and a `report(&dyn Error) -> String` that walks the `source()` chain.

**Check:**

- [ ] `Display` messages are lowercase, have no trailing period, and do **not** repeat the source (the reporter adds it).
- [ ] `source()` returns the inner error for wrapping variants.
- [ ] Error is `Send + Sync + 'static` (assert it in a test).
- [ ] `?` and `map_err` with struct-variant construction, no `unwrap`.

<details><summary>Reference solution</summary>

```rust
use std::error::Error;
use std::fmt;
use std::num::ParseIntError;

/// Library error: an enum the caller can match on, `#[non_exhaustive]` so adding variants is not
/// a breaking change, carrying context (line number, key), and exposing the cause via `source()`.
#[derive(Debug)]
#[non_exhaustive]
pub enum ConfigError {
    Io { path: String, source: std::io::Error },
    Syntax { line: usize },
    InvalidNumber { key: String, source: ParseIntError },
    Missing(&'static str),
}

impl fmt::Display for ConfigError {
    // Lowercase, no trailing period, and do NOT print the source here (the reporter walks it).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, .. } => write!(f, "failed to read {path}"),
            Self::Syntax { line } => write!(f, "syntax error on line {line}"),
            Self::InvalidNumber { key, .. } => write!(f, "invalid number for key `{key}`"),
            Self::Missing(key) => write!(f, "missing required key `{key}`"),
        }
    }
}

impl Error for ConfigError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::InvalidNumber { source, .. } => Some(source),
            Self::Syntax { .. } | Self::Missing(_) => None,
        }
    }
}

/// Parse `workers = N` lines.
pub fn parse_workers(text: &str) -> Result<u32, ConfigError> {
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (k, v) = line.split_once('=').ok_or(ConfigError::Syntax { line: i + 1 })?;
        if k.trim() == "workers" {
            return v
                .trim()
                .parse()
                .map_err(|source| ConfigError::InvalidNumber { key: "workers".into(), source });
        }
    }
    Err(ConfigError::Missing("workers"))
}

/// Application side: walk the chain.
pub fn report(e: &dyn Error) -> String {
    let mut s = e.to_string();
    let mut cur = e.source();
    while let Some(c) = cur {
        s.push_str(": ");
        s.push_str(&c.to_string());
        cur = c.source();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    fn assert_traits<T: Send + Sync + 'static>() {}

    #[test]
    fn works() {
        assert_eq!(parse_workers("# c\nworkers = 4").unwrap(), 4);
        assert!(matches!(parse_workers("oops"), Err(ConfigError::Syntax { line: 1 })));
        assert!(matches!(parse_workers(""), Err(ConfigError::Missing("workers"))));
        let e = parse_workers("workers = x").unwrap_err();
        assert_eq!(report(&e), "invalid number for key `workers`: invalid digit found in string");
        assert_traits::<ConfigError>();
        let _ = ConfigError::Io { path: "p".into(), source: std::io::Error::other("x") };
    }
}
```

</details>

## D10. `#[must_use]` on functions and types

**Target:** 6 minutes.

**Task:** Write an immutable `Version` with `#[must_use]` `new` and `bump_minor` (with a custom message), and a `#[must_use = "..."]` `Transaction<'a>` guard that logs `begin`, then logs `commit` from `commit(self)` or `rollback` from `Drop`. Then write one line that triggers each warning and read the compiler message.

**Check:**

- [ ] The custom message says *what to do*.
- [ ] `bump_minor` uses struct update (`..self`).
- [ ] Know the difference: `#[must_use]` on a fn warns for that fn; on a type it warns for every fn returning that type (and `Result` already has it).

<details><summary>Reference solution</summary>

```rust
/// An immutable semantic version. Methods return new values, so ignoring the result is a bug:
/// `#[must_use]` turns that bug into a warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    #[must_use]
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }
    #[must_use = "bump_minor returns a new Version; it does not modify self"]
    pub const fn bump_minor(self) -> Self {
        Self { minor: self.minor + 1, patch: 0, ..self }
    }
}

/// On a type: every function returning it is `#[must_use]`.
#[must_use = "dropping a Transaction rolls it back; call `commit()`"]
pub struct Transaction<'a> {
    log: &'a mut Vec<String>,
    committed: bool,
}

impl<'a> Transaction<'a> {
    pub fn begin(log: &'a mut Vec<String>) -> Self {
        log.push("begin".into());
        Self { log, committed: false }
    }
    pub fn commit(mut self) {
        self.log.push("commit".into());
        self.committed = true;
    }
}

impl Drop for Transaction<'_> {
    fn drop(&mut self) {
        if !self.committed {
            self.log.push("rollback".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let v = Version::new(1, 2, 3).bump_minor();
        assert_eq!(v, Version::new(1, 3, 0));
        let mut log = Vec::new();
        Transaction::begin(&mut log).commit();
        let tx = Transaction::begin(&mut log);
        drop(tx); // never committed
        assert_eq!(log, ["begin", "commit", "begin", "rollback"]);
    }
}
```

</details>

## D11. Table-driven test + hand-rolled property test

**Target:** 12 minutes.

**Task:** Write `rle_encode(&str) -> Vec<(char, usize)>` and `rle_decode(&[(char, usize)]) -> String`. Test encode with a table of `(name, input, expected)` rows whose assert message names the failing row. Then write a property test with a tiny xorshift PRNG (std-only, standing in for proptest): 1,000 random strings, check that the roundtrip holds, that adjacent runs have different chars, and that no run is empty.

**Check:**

- [ ] Empty, single, multi-run and non-ASCII rows.
- [ ] The assert message includes the case name and input.
- [ ] The property test is deterministic (fixed seed) so failures can be reproduced.
- [ ] You can say what `proptest` adds: shrinking to a minimal failing input, and a persisted regression file.

<details><summary>Reference solution</summary>

```rust
/// Run-length encode: "aaab" -> [('a',3),('b',1)].
pub fn rle_encode(s: &str) -> Vec<(char, usize)> {
    let mut out: Vec<(char, usize)> = Vec::new();
    for c in s.chars() {
        match out.last_mut() {
            Some((last, n)) if *last == c => *n += 1,
            _ => out.push((c, 1)),
        }
    }
    out
}

pub fn rle_decode(runs: &[(char, usize)]) -> String {
    runs.iter().flat_map(|&(c, n)| std::iter::repeat_n(c, n)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_table() {
        // name, input, expected — one row per case, a failing row names itself.
        type Case = (&'static str, &'static str, &'static [(char, usize)]);
        let cases: &[Case] = &[
            ("empty", "", &[]),
            ("single", "a", &[('a', 1)]),
            ("run", "aaa", &[('a', 3)]),
            ("mixed", "aabccc", &[('a', 2), ('b', 1), ('c', 3)]),
            ("unicode", "ééx", &[('é', 2), ('x', 1)]),
        ];
        for &(name, input, expected) in cases {
            assert_eq!(rle_encode(input), expected, "case `{name}`: input {input:?}");
        }
    }

    /// Tiny xorshift PRNG: std-only stand-in for proptest's generators.
    struct XorShift(u64);
    impl XorShift {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
    }

    #[test]
    fn roundtrip_property() {
        let mut rng = XorShift(0x9E37_79B9_7F4A_7C15);
        let alphabet = ['a', 'b', 'é', ' '];
        for _ in 0..1_000 {
            let len = usize::try_from(rng.next() % 20).unwrap();
            let s: String =
                (0..len).map(|_| alphabet[usize::try_from(rng.next() % 4).unwrap()]).collect();
            let enc = rle_encode(&s);
            assert_eq!(rle_decode(&enc), s, "roundtrip failed for {s:?}");
            // Invariant: adjacent runs never share a char, and no run is empty.
            assert!(enc.windows(2).all(|w| w[0].0 != w[1].0), "{s:?}");
            assert!(enc.iter().all(|&(_, n)| n > 0));
        }
    }
}
```

</details>

## D12. Repository trait + in-memory adapter

**Target:** 12 minutes.

**Task:** Write `UserId` (newtype), `User`, a `#[non_exhaustive] RepoError`, a `UserRepository` trait (`insert`, `get`, `rename`), the forwarding `impl<R: UserRepository + ?Sized> UserRepository for Box<R>`, an `InMemoryRepo`, and a `Signup<R>` service generic over the repo. Test it with the in-memory repo and with `Box<dyn UserRepository>`.

**Check:**

- [ ] The trait mentions no storage types.
- [ ] The trait is dyn-compatible (no generic methods, no `Self` returns).
- [ ] Duplicate names and missing ids are errors, not panics.
- [ ] The forwarding impl lets one generic service accept both static and dynamic repos.

<details><summary>Reference solution</summary>

```rust
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UserId(u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub id: UserId,
    pub name: String,
}

#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RepoError {
    NotFound(UserId),
    DuplicateName(String),
}

/// The port: what the domain needs from storage. No SQL, no `HashMap` in the signature.
pub trait UserRepository {
    fn insert(&mut self, name: &str) -> Result<UserId, RepoError>;
    fn get(&self, id: UserId) -> Result<User, RepoError>;
    fn rename(&mut self, id: UserId, name: &str) -> Result<(), RepoError>;
}

/// Forwarding impl: a service generic over `R: UserRepository` also accepts `Box<dyn ...>`.
impl<R: UserRepository + ?Sized> UserRepository for Box<R> {
    fn insert(&mut self, name: &str) -> Result<UserId, RepoError> {
        (**self).insert(name)
    }
    fn get(&self, id: UserId) -> Result<User, RepoError> {
        (**self).get(id)
    }
    fn rename(&mut self, id: UserId, name: &str) -> Result<(), RepoError> {
        (**self).rename(id, name)
    }
}

/// The adapter for tests.
#[derive(Debug, Default)]
pub struct InMemoryRepo {
    next: u64,
    users: HashMap<UserId, User>,
}

impl InMemoryRepo {
    fn name_taken(&self, name: &str) -> bool {
        self.users.values().any(|u| u.name == name)
    }
}

impl UserRepository for InMemoryRepo {
    fn insert(&mut self, name: &str) -> Result<UserId, RepoError> {
        if self.name_taken(name) {
            return Err(RepoError::DuplicateName(name.to_owned()));
        }
        self.next += 1;
        let id = UserId(self.next);
        self.users.insert(id, User { id, name: name.to_owned() });
        Ok(id)
    }
    fn get(&self, id: UserId) -> Result<User, RepoError> {
        self.users.get(&id).cloned().ok_or(RepoError::NotFound(id))
    }
    fn rename(&mut self, id: UserId, name: &str) -> Result<(), RepoError> {
        if self.name_taken(name) {
            return Err(RepoError::DuplicateName(name.to_owned()));
        }
        let user = self.users.get_mut(&id).ok_or(RepoError::NotFound(id))?;
        name.clone_into(&mut user.name);
        Ok(())
    }
}

/// Domain service, generic (static dispatch) over its port.
pub struct Signup<R> {
    repo: R,
}

impl<R: UserRepository> Signup<R> {
    pub fn new(repo: R) -> Self {
        Self { repo }
    }
    pub fn register(&mut self, raw: &str) -> Result<UserId, RepoError> {
        self.repo.insert(raw.trim())
    }
    pub fn repo(&self) -> &R {
        &self.repo
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let mut s = Signup::new(InMemoryRepo::default());
        let id = s.register("  ann ").unwrap();
        assert_eq!(s.repo().get(id).unwrap().name, "ann");
        assert_eq!(s.register("ann"), Err(RepoError::DuplicateName("ann".into())));
        let mut boxed: Signup<Box<dyn UserRepository>> =
            Signup::new(Box::new(InMemoryRepo::default()));
        assert!(boxed.register("bob").is_ok());
        assert_eq!(s.repo().get(UserId(99)), Err(RepoError::NotFound(UserId(99))));
    }
}
```

</details>

## D13. Ports & adapters: `Clock` + `FakeClock` + rate limiter

**Target:** 12 minutes.

**Task:** Write a `Clock` trait (`now(&self) -> Duration`), the forwarding `impl<T: Clock + ?Sized> Clock for &T`, `SystemClock` (wraps `Instant`), `FakeClock(Cell<Duration>)` with `advance(&self, by)`, and a fixed-window `RateLimiter<C: Clock>` with `try_acquire(&mut self) -> bool`. Test the window boundary exactly (999 ms vs 1000 ms) without sleeping.

**Check:**

- [ ] Tests lend `&clock` to the limiter and keep advancing it, which works because of the `&T` forwarding impl plus `Cell`.
- [ ] `Cell` (not `RefCell`) because `Duration` is `Copy`.
- [ ] `saturating_sub` on `Duration` (`clippy::unchecked_time_subtraction`).
- [ ] `#[must_use]` on `try_acquire`.

<details><summary>Reference solution</summary>

```rust
use std::cell::Cell;
use std::time::Duration;

/// Port for time. The real adapter reads the OS clock; tests use a fake they control.
pub trait Clock {
    fn now(&self) -> Duration; // time since an arbitrary epoch
}

impl<T: Clock + ?Sized> Clock for &T {
    fn now(&self) -> Duration {
        (**self).now()
    }
}

pub struct SystemClock(std::time::Instant);

impl Default for SystemClock {
    fn default() -> Self {
        Self(std::time::Instant::now())
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
}

/// Cell: interior mutability is right here — `now(&self)` must stay `&self`,
/// and tests advance time.
#[derive(Default)]
pub struct FakeClock(Cell<Duration>);

impl FakeClock {
    pub fn advance(&self, by: Duration) {
        self.0.set(self.0.get() + by);
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Duration {
        self.0.get()
    }
}

/// Token bucket rate limiter: `capacity` requests, refilled fully every `window`.
pub struct RateLimiter<C> {
    clock: C,
    capacity: u32,
    window: Duration,
    window_start: Duration,
    used: u32,
}

impl<C: Clock> RateLimiter<C> {
    pub fn new(clock: C, capacity: u32, window: Duration) -> Self {
        let window_start = clock.now();
        Self { clock, capacity, window, window_start, used: 0 }
    }
    #[must_use = "ignoring the decision defeats the limiter"]
    pub fn try_acquire(&mut self) -> bool {
        let now = self.clock.now();
        // saturating_sub: a misbehaving clock can't panic us (clippy::unchecked_time_subtraction).
        if now.saturating_sub(self.window_start) >= self.window {
            self.window_start = now;
            self.used = 0;
        }
        if self.used < self.capacity {
            self.used += 1;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let clock = FakeClock::default();
        let mut rl = RateLimiter::new(&clock, 2, Duration::from_secs(1)); // lend, keep a handle
        assert!(rl.try_acquire());
        assert!(rl.try_acquire());
        assert!(!rl.try_acquire());
        clock.advance(Duration::from_millis(999));
        assert!(!rl.try_acquire());
        clock.advance(Duration::from_millis(1));
        assert!(rl.try_acquire());
        let mut real = RateLimiter::new(SystemClock::default(), 1, Duration::from_secs(60));
        assert!(real.try_acquire());
    }
}
```

</details>

## D14. Lints and formatting config from memory

**Target:** 5 minutes.

**Task:** From a blank file, write the `[workspace.lints.rust]`, `[workspace.lints.clippy]` and member `[lints]` sections and a `rustfmt.toml` for a new library workspace. Then run `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` on a crate (use your D1–D13 file) and fix everything.

**Check:**

- [ ] `pedantic` as a group with `priority = -1` so individual overrides win.
- [ ] Two or three noisy pedantic lints allowed, *with a reason*.
- [ ] Restriction lints enabled one by one, never the whole group.
- [ ] `rustfmt.toml` stays small.

<details><summary>Reference solution</summary>

```toml
# Cargo.toml (workspace root)
[workspace]
members = ["crates/*"]
resolver = "3"

[workspace.package]
edition = "2024"

[workspace.lints.rust]
unsafe_code = "forbid"
missing_docs = "warn"
unreachable_pub = "warn"

[workspace.lints.clippy]
pedantic = { level = "warn", priority = -1 }  # group at lower priority; single lints override it
must_use_candidate = "allow"                  # noisy; apply #[must_use] deliberately instead
module_name_repetitions = "allow"             # `config::ConfigError` is fine
unwrap_used = "warn"                          # restriction lints: opt in one at a time
dbg_macro = "warn"
print_stdout = "warn"

# crates/foo/Cargo.toml
[lints]
workspace = true
```

```toml
# rustfmt.toml
edition = "2024"
max_width = 100
newline_style = "Unix"
use_field_init_shorthand = true
```

To silence one site, use `#[expect(clippy::cast_precision_loss, reason = "lengths < 2^52")]`
instead of `#[allow]`: `expect` warns you when the suppression is no longer needed.

</details>

---

## After the module

You own these drills when D4, D5, D9 and D12 each come out clean, in target time, two reps in a
row. From then on, keep one Module 14 drill in your weekly rotation. The Module 15 capstones use
all of these patterns.
