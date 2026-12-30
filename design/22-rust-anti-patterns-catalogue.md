# 22 — A catalogue of Rust anti-patterns, with before and after

Most Rust anti-patterns are not wrong in the sense of failing to compile. They are ways of making the compiler stop complaining while giving up the thing the compiler was protecting: aliasing discipline, valid states, or cheap code. Read this after any three or four projects, when you start to notice `.clone()`, `Rc<RefCell<_>>` and `Box<dyn _>` creeping into your own code. Each entry gives a before, an after, and the reason. Every snippet compiles with `rustc --edition 2024` (add `--crate-type lib` for the ones without `main`).

## The problem

You hit a borrow-checker error, you do the thing that makes it disappear, and the program works. Three projects later the program is full of copies, runtime borrow panics, strings that should be types and public fields that anyone can corrupt. The compiler error was information about your design; silencing it discards the information.

## The tempting-but-wrong version

The prototypical case: a reference is alive while you mutate the thing it points into.

```rust,compile_fail,E0502
fn main() {
    let mut names = vec![String::from("ann"), String::from("bob")];
    let first = &names[0];        // shared borrow of the whole Vec
    names.push(String::from("cy")); // may reallocate: `first` would dangle
    println!("{first}");
}
```

This is `E0502`, and it is a correct rejection: `push` can move the buffer, leaving `first` pointing at freed memory. The tempting fixes are `names[0].clone()` (a copy to dodge the problem), `Rc<RefCell<_>>` (turn the compile error into a runtime panic) or `unsafe`. The entries below show the better fix for each of the common shapes of this mistake.

## The idiomatic Rust version

### 1. Cloning to silence the borrow checker

Before: clone the whole collection so you can iterate it while mutating the original.

```rust
fn bump_all_before(scores: &mut Vec<u32>) {
    for s in scores.clone().iter() { // full copy to appease borrowck
        scores.push(*s + 1);
    }
}

// ---- After ----
fn bump_all_after(scores: &mut Vec<u32>) {
    let n = scores.len();
    for i in 0..n {
        let v = scores[i] + 1; // `u32` is Copy: read, then push (the borrow ended)
        scores.push(v);
    }
}
```

Clone when another owner is needed (a snapshot to send to a thread), not when code only needs to look.

### 2. `Rc<RefCell<_>>` everywhere

Before: a tree whose children point back to parents, every access guarded at runtime.

```rust
use std::cell::RefCell;
use std::rc::{Rc, Weak};

struct NodeBefore { val: i32, parent: Option<Weak<RefCell<NodeBefore>>>, kids: Vec<Rc<RefCell<NodeBefore>>> }

fn total_before(n: &Rc<RefCell<NodeBefore>>) -> i32 {
    let n = n.borrow(); // panics at runtime if anyone holds a borrow_mut
    n.val + n.kids.iter().map(total_before).sum::<i32>()
}

// ---- After ----
#[derive(Clone, Copy)]
struct Id(usize);
struct Node { val: i32, parent: Option<Id>, kids: Vec<Id> }
struct Tree { nodes: Vec<Node> }

impl Tree {
    fn add(&mut self, val: i32, parent: Option<Id>) -> Id {
        let id = Id(self.nodes.len());
        self.nodes.push(Node { val, parent, kids: vec![] });
        if let Some(p) = parent { self.nodes[p.0].kids.push(id); }
        id
    }
    fn total(&self, n: Id) -> i32 {
        let node = &self.nodes[n.0];
        node.val + node.kids.iter().map(|&k| self.total(k)).sum::<i32>()
    }
}
```

Keep `Rc<RefCell<_>>` for truly shared, dynamically-lived data (observers), not as the default graph. See [design 20](20-data-oriented-design-and-ecs.md) and [project 17](../projects/17-domtree.md).

### 3. Stringly-typed APIs

Before: the set of valid values lives in documentation and a typo is a runtime bug.

```rust
fn open_before(mode: &str) -> Result<(), String> {
    match mode {
        "read" => Ok(()),
        "write" => Ok(()),
        other => Err(format!("bad mode {other}")),
    }
}

// ---- After ----
use std::str::FromStr;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode { Read, Write }

impl FromStr for Mode {
    type Err = String;
    fn from_str(s: &str) -> Result<Mode, String> {
        match s { "read" => Ok(Mode::Read), "write" => Ok(Mode::Write), o => Err(format!("bad mode {o}")) }
    }
}

fn open_after(mode: Mode) -> &'static str {
    match mode { Mode::Read => "r", Mode::Write => "w" } // adding a variant breaks this line, on purpose
}
```

### 4. Boolean parameters

Before: `render(true, false, true)` reads as noise and the arguments can be swapped silently.

```rust
fn render_before(text: &str, bold: bool, wrap: bool) -> String {
    let t = if wrap { format!("[{text}]") } else { text.to_string() };
    if bold { format!("**{t}**") } else { t }
}
// render_before("x", true, false) or render_before("x", false, true)? Both compile.

// ---- After: two-valued enums make call sites self-documenting and un-swappable. ----
#[derive(Clone, Copy, PartialEq)] enum Weight { Normal, Bold }
#[derive(Clone, Copy, PartialEq)] enum Wrap { Off, Brackets }

fn render_after(text: &str, weight: Weight, wrap: Wrap) -> String {
    let t = if wrap == Wrap::Brackets { format!("[{text}]") } else { text.to_string() };
    if weight == Weight::Bold { format!("**{t}**") } else { t }
}
// render_after("x", Weight::Bold, Wrap::Off): and passing them in the wrong order is E0308.
```

With more than two or three options, use a small options struct with `Default`.

### 5. `Deref` for fake inheritance

Before: make `Dog` deref to `Animal` so methods "inherit".

```rust
use std::ops::Deref;

struct AnimalB { name: String }
impl AnimalB { fn name(&self) -> &str { &self.name } }
struct DogB { animal: AnimalB }
impl Deref for DogB { type Target = AnimalB; fn deref(&self) -> &AnimalB { &self.animal } }
// dog.name() works, but Dog is not an Animal: `fn feed(a: &AnimalB)` takes `&*dog`,
// and trait bounds, `Clone`, `Debug` and method resolution all surprise readers.

// ---- After: composition plus a trait for the shared behavior. ----
trait Named { fn name(&self) -> &str; }
struct Animal { name: String }
struct Dog { animal: Animal, tricks: u32 }

impl Named for Animal { fn name(&self) -> &str { &self.name } }
impl Named for Dog { fn name(&self) -> &str { self.animal.name() } } // delegate explicitly

fn feed(n: &impl Named) -> String { format!("feeding {}", n.name()) } // works for both
```

`Deref` is for pointer-like wrappers (`Box`, `Rc`, `String` to `str`), not for "is-a".

### 6. God structs

Before: one struct owns everything, so any method taking `&mut self` locks out every field. The `E0502` below is the same error as the introduction, caused by design.

```rust,compile_fail,E0502
struct AppBefore { items: Vec<String>, cursor: usize, log: Vec<String> }

impl AppBefore {
    fn log(&mut self, m: &str) { self.log.push(m.into()); }
    fn show(&mut self) {
        for it in &self.items {
            self.log(it); // &mut self while self.items is borrowed
        }
    }
}
```

After: split state by who uses it, so each part can be borrowed independently.

```rust
struct Doc { items: Vec<String>, cursor: usize }
struct Log { lines: Vec<String> }
impl Log { fn add(&mut self, m: &str) { self.lines.push(m.into()); } }
struct App { doc: Doc, log: Log }

impl App {
    fn show(&mut self) {
        for it in &self.doc.items { // borrows `doc`
            self.log.add(it);        // borrows `log`: disjoint fields, no conflict
        }
        self.doc.cursor = self.doc.items.len();
    }
}
```

### 7. Over-generic functions

Before: three type parameters for a function called with `&str` and `Vec<String>` in two places.

```rust
fn join_before<I, S, D>(parts: I, sep: D) -> String
where I: IntoIterator<Item = S>, S: AsRef<str>, D: AsRef<str> {
    let mut out = String::new();
    for (i, p) in parts.into_iter().enumerate() {
        if i > 0 { out.push_str(sep.as_ref()); }
        out.push_str(p.as_ref());
    }
    out
}

// ---- After ----
fn join_after(parts: &[&str], sep: &str) -> String { parts.join(sep) }
// If a second shape appears, add ONE bound: `impl IntoIterator<Item = impl AsRef<str>>`.
```

### 8. `unwrap` and `expect` in libraries

Before: the library decides that bad input kills the caller's process.

```rust
fn port_before(s: &str) -> u16 { s.parse().unwrap() }

// ---- After: return the error and let the caller choose. ----
use std::num::ParseIntError;

#[derive(Debug)]
enum ConfigError { BadPort(ParseIntError), Zero }

fn port_after(s: &str) -> Result<u16, ConfigError> {
    let p: u16 = s.trim().parse().map_err(ConfigError::BadPort)?;
    if p == 0 { Err(ConfigError::Zero) } else { Ok(p) }
}
```

### 9. Premature `Box<dyn Trait>`

Before: a closed set of three shapes behind trait objects.

```rust
trait ShapeBefore { fn area(&self) -> f64; }
struct Sq(f64); struct Circ(f64);
impl ShapeBefore for Sq { fn area(&self) -> f64 { self.0 * self.0 } }
impl ShapeBefore for Circ { fn area(&self) -> f64 { std::f64::consts::PI * self.0 * self.0 } }
fn total_before(v: &[Box<dyn ShapeBefore>]) -> f64 { v.iter().map(|s| s.area()).sum() }

// ---- After: a closed set is an `enum`: no allocation per item, no vtable, exhaustive matching. ----
enum Shape { Sq(f64), Circ(f64) }
impl Shape {
    fn area(&self) -> f64 {
        match self { Shape::Sq(s) => s * s, Shape::Circ(r) => std::f64::consts::PI * r * r }
    }
}
fn total_after(v: &[Shape]) -> f64 { v.iter().map(Shape::area).sum() }
```

Keep `dyn` when third parties add types you cannot list ([project 14](../projects/14-plugin-bus.md)). See [design 23](23-choosing-abstractions-decision-guide.md).

### 10. Needless lifetimes and borrowed structs

Before: a struct borrowing its input forces a lifetime on everything that touches it.

```rust
struct TokenBefore<'a> { text: &'a str, line: u32 }
struct LexerBefore<'a> { toks: Vec<TokenBefore<'a>> }
fn first_before<'a, 'b>(l: &'b LexerBefore<'a>) -> &'b str { l.toks[0].text }

// ---- After ----
struct Token { text: String, line: u32 }
struct Lexer { toks: Vec<Token> }
fn first_after(l: &Lexer) -> &str { &l.toks[0].text } // elision handles the one lifetime
```

Owned tokens cost an allocation each; if profiling says it matters, keep the borrow ([project 13](../projects/13-lexkit.md)). Also delete lifetimes elision infers: `fn f<'a>(s: &'a str) -> &'a str` is `fn f(s: &str) -> &str`.

### 11. Returning `&String` or `&Vec<T>`

Before: the return type leaks the storage choice and demands a specific container from callers.

```rust
struct Person { name: String, tags: Vec<String> }
impl Person {
    fn name_before(&self) -> &String { &self.name }
    fn tags_before(&self) -> &Vec<String> { &self.tags }
}

// ---- After ----
struct Person2 { name: String, tags: Vec<String> }
impl Person2 {
    fn name(&self) -> &str { &self.name }
    fn tags(&self) -> &[String] { &self.tags }
}
// The same applies to parameters: take `&str` and `&[T]`, never `&String` or `&Vec<T>`.
```

### 12. Public fields that break invariants

Before: anyone can build or mutate an invalid value.

```rust
pub struct RangeBefore { pub lo: i32, pub hi: i32 } // invariant: lo <= hi
// RangeBefore { lo: 9, hi: 1 } compiles; width() would underflow.

// ---- After: private fields, a validating constructor, and read-only accessors. ----
pub struct Range { lo: i32, hi: i32 }

impl Range {
    pub fn new(lo: i32, hi: i32) -> Option<Range> { (lo <= hi).then_some(Range { lo, hi }) }
    pub fn width(&self) -> u32 { (self.hi - self.lo) as u32 } // cannot underflow
    pub fn lo(&self) -> i32 { self.lo }
}
```

## Why this works in Rust

- **The borrow checker tracks fields, not objects.** Splitting a god struct turns a conflict into two independent borrows, as in entry 6.
- **Enums are cheap sum types.** A closed set costs a tag and `match` is checked for exhaustiveness (entries 3, 4, 9).
- **Unsized borrows (`&str`, `&[T]`) are the universal read-only view,** and deref coercion converts `&String` and `&Vec<T>` to them automatically (entry 11).

## Variants and trade-offs

| Smell | First thing to try | When the "bad" version is right |
|---|---|---|
| `.clone()` to satisfy borrowck | restructure borrows, indices, `mem::take` | the clone is a real snapshot, or the data is tiny and `Copy`-like |
| `Rc<RefCell<_>>` | arena + index, or plain ownership | shared mutable graph with unknown lifetimes, observers |
| `bool` parameter | two-variant enum | a single obvious flag in a private helper |
| `Deref` to a "parent" | composition + trait | smart-pointer-like wrappers |
| God struct | split by access pattern | tiny programs |
| `unwrap` | `Result` | tests, `main`, proven invariants |
| `Box<dyn _>` | enum | open extension, plugins, heterogeneous callbacks |
| `pub` fields | private + constructor | plain data, no invariant |

A smell is a prompt to ask a design question, not a ban: measure first, and comment why when you keep the "smelly" version.

## Seen in the standard library

std follows these rules, which makes it a good model:

```rust
use std::path::Path;
use std::str::FromStr;

fn main() {
    // &str / &[T] parameters, not &String / &Vec: `Path::new` takes `&S where S: AsRef<OsStr>`
    let p = Path::new("a/b.txt");
    assert_eq!(p.extension().and_then(|e| e.to_str()), Some("txt"));
    // FromStr parses strings into real types
    assert_eq!(bool::from_str("true"), Ok(true));
    // mem::take instead of clone to move a value out of &mut
    let mut v = vec![1, 2, 3];
    let taken = std::mem::take(&mut v);
    assert!(v.is_empty() && taken.len() == 3);
    // Option::as_deref gives &str from Option<String> without cloning
    let name: Option<String> = Some("ann".into());
    assert_eq!(name.as_deref(), Some("ann"));
    println!("ok");
}
```

## Apply it

1. **Strings to types** ([project 3](../projects/03-jsonlite.md), [project 6](../projects/06-tomlite.md)). Find every place your parser compares to a literal like `"true"` or `"null"` more than once and replace the repeated strings with an enum. Self-check: what does the compiler now tell you when you add a variant?
2. **Arena the tree** ([project 17](../projects/17-domtree.md)). If your DOM uses `Rc<RefCell<_>>`, port it to `Vec<Node>` with ids. Self-check: can you still remove a subtree safely, and what must you do about the stale ids?
3. **Enum dispatch** ([project 31](../projects/31-raytrace.md), [project 14](../projects/14-plugin-bus.md)). Replace the `dyn Hittable` scene with an enum and compare timings; keep `dyn` in the plugin bus. Self-check: why is one a good fit for each?
4. **Invariants and errors** ([project 12](../projects/12-linalg.md)). Make matrix dimensions private and return `Result` instead of `unwrap`. Self-check: which function can no longer produce an invalid value?

## Checklist

- Does each `.clone()` have a reason I can state in a sentence?
- Do I hold `Rc<RefCell<_>>` for sharing, or only to avoid thinking about ownership?
- Is every string that must be one of a fixed set parsed into an enum at the boundary?
- Can any call site pass two bools or two same-typed arguments in the wrong order?
- Does a public type with an invariant have private fields?
- Do library functions return `Result` instead of panicking on bad input?
